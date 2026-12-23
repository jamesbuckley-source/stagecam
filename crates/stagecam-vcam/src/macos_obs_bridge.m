#import <CoreFoundation/CoreFoundation.h>
#import <CoreMedia/CoreMedia.h>
#import <CoreMediaIO/CoreMediaIO.h>
#import <CoreVideo/CoreVideo.h>
#import <Foundation/Foundation.h>
#include <stdint.h>
#include <string.h>

typedef struct {
    CMIODeviceID device_id;
    CMIOStreamID sink_stream_id;
    CMSimpleQueueRef queue;
    CMVideoFormatDescriptionRef format_desc;
    uint32_t width;
    uint32_t height;
    uint32_t fps;
    int started;
} StageCamMacObsHandle;

static void queue_altered_proc(CMIOStreamID streamID, void *token, void *refCon) {
    (void)streamID;
    (void)token;
    (void)refCon;
}

static int find_obs_camera_device(CMIODeviceID *out_device, CMIOStreamID *out_sink_stream) {
    CMIOObjectPropertyAddress prop = {
        kCMIOHardwarePropertyDevices,
        kCMIOObjectPropertyScopeGlobal,
        kCMIOObjectPropertyElementMain
    };

    UInt32 data_size = 0;
    if (CMIOObjectGetPropertyDataSize(kCMIOObjectSystemObject, &prop, 0, NULL, &data_size) != kCMIOHardwareNoError || data_size == 0) {
        return 0;
    }

    UInt32 count = data_size / sizeof(CMIODeviceID);
    CMIODeviceID *devices = (CMIODeviceID *)calloc(count, sizeof(CMIODeviceID));
    if (!devices) return 0;

    UInt32 data_used = 0;
    int found = 0;
    if (CMIOObjectGetPropertyData(kCMIOObjectSystemObject, &prop, 0, NULL, data_size, &data_used, devices) == kCMIOHardwareNoError) {
        for (UInt32 i = 0; i < count && !found; i++) {
            CMIOObjectPropertyAddress name_prop = {
                kCMIOObjectPropertyName,
                kCMIOObjectPropertyScopeGlobal,
                kCMIOObjectPropertyElementMain
            };
            CFStringRef name_ref = NULL;
            UInt32 name_used = 0;
            if (CMIOObjectGetPropertyData(devices[i], &name_prop, 0, NULL, sizeof(CFStringRef), &name_used, &name_ref) != kCMIOHardwareNoError || !name_ref) {
                continue;
            }
            NSString *name = (__bridge_transfer NSString *)name_ref;
            if (![name containsString:@"OBS Virtual Camera"]) {
                continue;
            }

            // Locate the CoreMediaIO sink stream (direction == 0)
            CMIOObjectPropertyAddress streams_prop = {
                kCMIODevicePropertyStreams,
                kCMIOObjectPropertyScopeGlobal,
                kCMIOObjectPropertyElementMain
            };
            UInt32 streams_size = 0;
            if (CMIOObjectGetPropertyDataSize(devices[i], &streams_prop, 0, NULL, &streams_size) != kCMIOHardwareNoError || streams_size == 0) {
                continue;
            }
            UInt32 stream_count = streams_size / sizeof(CMIOStreamID);
            CMIOStreamID *streams = (CMIOStreamID *)calloc(stream_count, sizeof(CMIOStreamID));
            if (!streams) continue;

            UInt32 streams_used = 0;
            if (CMIOObjectGetPropertyData(devices[i], &streams_prop, 0, NULL, streams_size, &streams_used, streams) == kCMIOHardwareNoError) {
                for (UInt32 s = 0; s < stream_count; s++) {
                    CMIOObjectPropertyAddress dir_prop = {
                        kCMIOStreamPropertyDirection,
                        kCMIOObjectPropertyScopeGlobal,
                        kCMIOObjectPropertyElementMain
                    };
                    UInt32 direction = 1;
                    UInt32 dir_used = 0;
                    if (CMIOObjectGetPropertyData(streams[s], &dir_prop, 0, NULL, sizeof(UInt32), &dir_used, &direction) == kCMIOHardwareNoError && direction == 0) {
                        *out_device = devices[i];
                        *out_sink_stream = streams[s];
                        found = 1;
                        break;
                    }
                }
            }
            free(streams);
        }
    }

    free(devices);
    return found;
}

int stagecam_mac_obs_is_available(void) {
    CMIODeviceID dev = 0;
    CMIOStreamID stream = 0;
    return find_obs_camera_device(&dev, &stream);
}

void *stagecam_mac_obs_start(uint32_t width, uint32_t height, uint32_t fps) {
    CMIODeviceID dev = 0;
    CMIOStreamID stream = 0;
    if (!find_obs_camera_device(&dev, &stream)) {
        return NULL;
    }

    StageCamMacObsHandle *h = (StageCamMacObsHandle *)calloc(1, sizeof(StageCamMacObsHandle));
    if (!h) return NULL;
    h->device_id = dev;
    h->sink_stream_id = stream;
    h->width = width;
    h->height = height;
    h->fps = fps > 0 ? fps : 30;

    if (CMIOStreamCopyBufferQueue(stream, queue_altered_proc, h, &h->queue) != kCMIOHardwareNoError || !h->queue) {
        free(h);
        return NULL;
    }

    if (CMIODeviceStartStream(dev, stream) != kCMIOHardwareNoError) {
        CFRelease(h->queue);
        free(h);
        return NULL;
    }
    h->started = 1;
    return h;
}

int stagecam_mac_obs_send_nv12(void *ptr, const uint8_t *nv12, uint64_t timestamp_ns) {
    if (!ptr || !nv12) return -1;
    StageCamMacObsHandle *h = (StageCamMacObsHandle *)ptr;
    if (!h->started || !h->queue) return -2;

    if (CMSimpleQueueGetFullness(h->queue) >= 1.0f) {
        return 0; // Drop cleanly if downstream queue is momentarily full
    }

    CVPixelBufferRef pixel_buf = NULL;
    NSDictionary *attrs = @{
        (id)kCVPixelBufferIOSurfacePropertiesKey: @{}
    };
    CVReturn cv_err = CVPixelBufferCreate(
        kCFAllocatorDefault,
        h->width,
        h->height,
        kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
        (__bridge CFDictionaryRef)attrs,
        &pixel_buf
    );
    if (cv_err != kCVReturnSuccess || !pixel_buf) {
        return -3;
    }

    CVPixelBufferLockBaseAddress(pixel_buf, 0);
    uint8_t *y_dst = (uint8_t *)CVPixelBufferGetBaseAddressOfPlane(pixel_buf, 0);
    size_t y_stride = CVPixelBufferGetBytesPerRowOfPlane(pixel_buf, 0);
    for (uint32_t row = 0; row < h->height; row++) {
        memcpy(y_dst + row * y_stride, nv12 + row * h->width, h->width);
    }

    const uint8_t *uv_src = nv12 + (size_t)h->width * (size_t)h->height;
    uint8_t *uv_dst = (uint8_t *)CVPixelBufferGetBaseAddressOfPlane(pixel_buf, 1);
    size_t uv_stride = CVPixelBufferGetBytesPerRowOfPlane(pixel_buf, 1);
    for (uint32_t row = 0; row < h->height / 2; row++) {
        memcpy(uv_dst + row * uv_stride, uv_src + row * h->width, h->width);
    }
    CVPixelBufferUnlockBaseAddress(pixel_buf, 0);

    if (!h->format_desc) {
        CMVideoFormatDescriptionCreateForImageBuffer(kCFAllocatorDefault, pixel_buf, &h->format_desc);
    }

    CMSampleTimingInfo timing;
    timing.duration = CMTimeMake(1, (int32_t)h->fps);
    timing.presentationTimeStamp = CMTimeMake((int64_t)(timestamp_ns / 1000), 1000000);
    timing.decodeTimeStamp = kCMTimeInvalid;

    CMSampleBufferRef sample = NULL;
    OSStatus err = CMSampleBufferCreateForImageBuffer(
        kCFAllocatorDefault,
        pixel_buf,
        true,
        NULL,
        NULL,
        h->format_desc,
        &timing,
        &sample
    );
    CVPixelBufferRelease(pixel_buf);

    if (err != noErr || !sample) {
        return -4;
    }

    OSStatus q_err = CMSimpleQueueEnqueue(h->queue, sample);
    if (q_err != noErr) {
        CFRelease(sample);
        return -5;
    }
    return 0;
}

void stagecam_mac_obs_stop(void *ptr) {
    if (!ptr) return;
    StageCamMacObsHandle *h = (StageCamMacObsHandle *)ptr;
    if (h->started) {
        CMIODeviceStopStream(h->device_id, h->sink_stream_id);
        h->started = 0;
    }
    if (h->format_desc) {
        CFRelease(h->format_desc);
    }
    if (h->queue) {
        CFRelease(h->queue);
    }
    free(h);
}
