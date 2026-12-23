#[cfg(target_os = "windows")]
pub mod imp {
    use crate::color::rgba_to_nv12;
    use crate::{SinkStatus, VCamError, VirtualCamSink};
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, MapViewOfFile, UnmapViewOfFile, FILE_MAP_ALL_ACCESS,
        MEMORY_MAPPED_VIEW_ADDRESS, PAGE_READWRITE,
    };

    const OBS_QUEUE_NAME: &str = "OBSVirtualCamVideo";
    const OBS_QUEUE_FRAMES: usize = 3;
    const ALIGN_BYTES: usize = 32;

    fn align_size(size: usize) -> usize {
        (size + ALIGN_BYTES - 1) & !(ALIGN_BYTES - 1)
    }

    #[repr(C)]
    struct QueueHeader {
        write_idx: u32,
        read_idx: u32,
        state: u32,
        offsets: [u32; OBS_QUEUE_FRAMES],
        queue_type: u32,
        cx: u32,
        cy: u32,
        interval: u64,
        reserved: [u32; 8],
    }

    /// Writes NV12 frames directly to the OBS Virtual Camera DirectShow shared-memory queue on Windows.
    /// OBS Studio does NOT need to be running — only its virtual camera driver must be registered once.
    pub struct ObsWinSink {
        handle: HANDLE,
        view: *mut u8,
        width: u32,
        height: u32,
        fps: u32,
        nv12_buf: Vec<u8>,
        write_idx: u32,
    }

    // SAFETY: HANDLE and mapped view are exclusively owned by this sink on the compositor thread.
    unsafe impl Send for ObsWinSink {}

    impl ObsWinSink {
        pub fn new() -> Self {
            Self {
                handle: ptr::null_mut(),
                view: ptr::null_mut(),
                width: 0,
                height: 0,
                fps: 30,
                nv12_buf: Vec::new(),
                write_idx: 0,
            }
        }
    }

    impl Default for ObsWinSink {
        fn default() -> Self {
            Self::new()
        }
    }

    impl VirtualCamSink for ObsWinSink {
        fn name(&self) -> &'static str {
            "OBS Virtual Camera (Windows)"
        }

        fn is_available(&self) -> SinkStatus {
            // Check whether the OBS Virtual Camera DLL is installed in standard OBS paths
            let obs_paths = [
                r"C:\Program Files\obs-studio\data\obs-plugins\win-dshow\obs-virtualcam-module64.dll",
                r"C:\Program Files (x86)\obs-studio\data\obs-plugins\win-dshow\obs-virtualcam-module64.dll",
            ];
            if obs_paths.iter().any(|p| std::path::Path::new(p).is_file()) {
                SinkStatus::Available
            } else {
                SinkStatus::DriverNotInstalled {
                    instructions: "Install OBS Studio once on Windows to register the OBS Virtual Camera driver (OBS does not need to stay open).".to_string(),
                }
            }
        }

        fn start(&mut self, width: u32, height: u32, fps: u32) -> Result<(), VCamError> {
            self.stop()?;
            let frame_size = (width as usize * height as usize * 3) / 2;
            let header_size = align_size(std::mem::size_of::<QueueHeader>());
            let slot_size = align_size(frame_size + std::mem::size_of::<u64>());
            let total_size = header_size + slot_size * OBS_QUEUE_FRAMES;

            let wide_name: Vec<u16> = OsStr::new(OBS_QUEUE_NAME)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();

            unsafe {
                let handle = CreateFileMappingW(
                    -1isize as HANDLE,
                    ptr::null(),
                    PAGE_READWRITE,
                    0,
                    total_size as u32,
                    wide_name.as_ptr(),
                );
                if handle.is_null() {
                    return Err(VCamError::InitFailed(
                        "CreateFileMappingW for OBSVirtualCamVideo failed".into(),
                    ));
                }

                let view = MapViewOfFile(handle, FILE_MAP_ALL_ACCESS, 0, 0, total_size);
                if view.Value.is_null() {
                    CloseHandle(handle);
                    return Err(VCamError::InitFailed(
                        "MapViewOfFile for OBSVirtualCamVideo failed".into(),
                    ));
                }

                let hdr = view.Value as *mut QueueHeader;
                (*hdr).write_idx = 0;
                (*hdr).read_idx = 0;
                (*hdr).state = 1; // SHARED_QUEUE_STATE_STARTING
                (*hdr).queue_type = 0;
                (*hdr).cx = width;
                (*hdr).cy = height;
                (*hdr).interval = 10_000_000u64 / (fps.max(1) as u64);
                for i in 0..OBS_QUEUE_FRAMES {
                    (*hdr).offsets[i] = (header_size + i * slot_size) as u32;
                }
                (*hdr).state = 2; // SHARED_QUEUE_STATE_READY

                self.handle = handle;
                self.view = view.Value as *mut u8;
            }

            self.width = width;
            self.height = height;
            self.fps = fps.max(1);
            self.write_idx = 0;
            Ok(())
        }

        fn send_frame_rgba(&mut self, rgba: &[u8], timestamp_ns: u64) -> Result<(), VCamError> {
            if self.view.is_null() {
                return Err(VCamError::NotStarted);
            }
            rgba_to_nv12(rgba, self.width, self.height, &mut self.nv12_buf);

            unsafe {
                let hdr = self.view as *mut QueueHeader;
                let idx = (self.write_idx as usize) % OBS_QUEUE_FRAMES;
                let offset = (*hdr).offsets[idx] as usize;
                let slot_ptr = self.view.add(offset);
                let ts_100ns = timestamp_ns / 100;
                ptr::write_unaligned(slot_ptr as *mut u64, ts_100ns);
                ptr::copy_nonoverlapping(
                    self.nv12_buf.as_ptr(),
                    slot_ptr.add(std::mem::size_of::<u64>()),
                    self.nv12_buf.len(),
                );
                self.write_idx = self.write_idx.wrapping_add(1);
                (*hdr).write_idx = self.write_idx;
            }
            Ok(())
        }

        fn stop(&mut self) -> Result<(), VCamError> {
            unsafe {
                if !self.view.is_null() {
                    let hdr = self.view as *mut QueueHeader;
                    (*hdr).state = 3; // SHARED_QUEUE_STATE_STOPPING
                    UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                        Value: self.view as *mut _,
                    });
                    self.view = ptr::null_mut();
                }
                if !self.handle.is_null() {
                    CloseHandle(self.handle);
                    self.handle = ptr::null_mut();
                }
            }
            Ok(())
        }
    }

    impl Drop for ObsWinSink {
        fn drop(&mut self) {
            let _ = self.stop();
        }
    }
}
