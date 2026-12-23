pub mod color;
#[cfg(target_os = "windows")]
mod windows_obs;

use serde::{Deserialize, Serialize};
use stagecam_schema::VCamBackendKind;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum VCamError {
    #[error("virtual camera driver is not installed: {0}")]
    DriverMissing(String),
    #[error("failed to initialize virtual camera sink: {0}")]
    InitFailed(String),
    #[error("virtual camera sink has not been started")]
    NotStarted,
    #[error("frame buffer size mismatch: expected {expected} bytes, got {actual}")]
    FrameSizeMismatch { expected: usize, actual: usize },
    #[error("failed to write virtual camera frame: {0}")]
    WriteFailed(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum SinkStatus {
    Available,
    PreviewOnly,
    DriverNotInstalled { instructions: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SinkDiagnostic {
    pub backend: VCamBackendKind,
    pub name: String,
    pub status: SinkStatus,
}

/// Pluggable Virtual Camera output sink trait.
///
/// Ships with OBS Virtual Camera (macOS CoreMediaIO sink & Windows shared memory) and `MemorySink`
/// out of the box, while keeping a clean seam to plug in custom signed native OS camera extensions
/// later with zero compositor changes.
pub trait VirtualCamSink: Send {
    fn name(&self) -> &'static str;
    fn start(&mut self, width: u32, height: u32, fps: u32) -> Result<(), VCamError>;
    fn send_frame_rgba(&mut self, rgba: &[u8], timestamp_ns: u64) -> Result<(), VCamError>;
    fn stop(&mut self) -> Result<(), VCamError>;
    fn is_available(&self) -> SinkStatus;
}

/// Always-available in-memory sink used for preview-only mode, headless CI, and unit tests.
pub struct MemorySink {
    width: u32,
    height: u32,
    started: bool,
    frames_sent: u64,
    last_frame: Vec<u8>,
}

impl Default for MemorySink {
    fn default() -> Self {
        Self::new()
    }
}

impl MemorySink {
    pub fn new() -> Self {
        Self {
            width: 0,
            height: 0,
            started: false,
            frames_sent: 0,
            last_frame: Vec::new(),
        }
    }

    pub fn frames_sent(&self) -> u64 {
        self.frames_sent
    }

    pub fn last_frame(&self) -> &[u8] {
        &self.last_frame
    }
}

impl VirtualCamSink for MemorySink {
    fn name(&self) -> &'static str {
        "Preview / Memory Sink"
    }

    fn start(&mut self, width: u32, height: u32, _fps: u32) -> Result<(), VCamError> {
        self.width = width;
        self.height = height;
        self.started = true;
        self.frames_sent = 0;
        self.last_frame.clear();
        Ok(())
    }

    fn send_frame_rgba(&mut self, rgba: &[u8], _timestamp_ns: u64) -> Result<(), VCamError> {
        if !self.started {
            return Err(VCamError::NotStarted);
        }
        let expected = (self.width as usize) * (self.height as usize) * 4;
        if rgba.len() != expected {
            return Err(VCamError::FrameSizeMismatch {
                expected,
                actual: rgba.len(),
            });
        }
        self.last_frame.clear();
        self.last_frame.extend_from_slice(rgba);
        self.frames_sent += 1;
        Ok(())
    }

    fn stop(&mut self) -> Result<(), VCamError> {
        self.started = false;
        Ok(())
    }

    fn is_available(&self) -> SinkStatus {
        SinkStatus::PreviewOnly
    }
}

#[cfg(target_os = "macos")]
mod macos_obs {
    use crate::color::rgba_to_nv12;
    use crate::{SinkStatus, VCamError, VirtualCamSink};
    use std::ffi::c_void;

    extern "C" {
        fn stagecam_mac_obs_is_available() -> i32;
        fn stagecam_mac_obs_start(width: u32, height: u32, fps: u32) -> *mut c_void;
        fn stagecam_mac_obs_send_nv12(ptr: *mut c_void, nv12: *const u8, timestamp_ns: u64) -> i32;
        fn stagecam_mac_obs_stop(ptr: *mut c_void);
    }

    pub struct ObsMacSink {
        handle: *mut c_void,
        width: u32,
        height: u32,
        nv12_buf: Vec<u8>,
    }

    // SAFETY: CoreMediaIO handle is exclusively accessed by the compositor thread.
    unsafe impl Send for ObsMacSink {}

    impl Default for ObsMacSink {
        fn default() -> Self {
            Self::new()
        }
    }

    impl ObsMacSink {
        pub fn new() -> Self {
            Self {
                handle: std::ptr::null_mut(),
                width: 0,
                height: 0,
                nv12_buf: Vec::new(),
            }
        }
    }

    impl VirtualCamSink for ObsMacSink {
        fn name(&self) -> &'static str {
            "OBS Virtual Camera (macOS CoreMediaIO)"
        }

        fn is_available(&self) -> SinkStatus {
            if unsafe { stagecam_mac_obs_is_available() } != 0 {
                SinkStatus::Available
            } else {
                SinkStatus::DriverNotInstalled {
                    instructions: "Install OBS Studio 30+ once, click 'Start Virtual Camera' then 'Stop Virtual Camera' to register its signed macOS Camera Extension, then quit OBS.".to_string(),
                }
            }
        }

        fn start(&mut self, width: u32, height: u32, fps: u32) -> Result<(), VCamError> {
            self.stop()?;
            let ptr = unsafe { stagecam_mac_obs_start(width, height, fps) };
            if ptr.is_null() {
                return Err(VCamError::DriverMissing(
                    "OBS Virtual Camera extension not found on macOS".into(),
                ));
            }
            self.handle = ptr;
            self.width = width;
            self.height = height;
            Ok(())
        }

        fn send_frame_rgba(&mut self, rgba: &[u8], timestamp_ns: u64) -> Result<(), VCamError> {
            if self.handle.is_null() {
                return Err(VCamError::NotStarted);
            }
            rgba_to_nv12(rgba, self.width, self.height, &mut self.nv12_buf);
            let rc = unsafe {
                stagecam_mac_obs_send_nv12(self.handle, self.nv12_buf.as_ptr(), timestamp_ns)
            };
            if rc != 0 {
                return Err(VCamError::WriteFailed(format!(
                    "CoreMediaIO enqueue failed with code {rc}"
                )));
            }
            Ok(())
        }

        fn stop(&mut self) -> Result<(), VCamError> {
            if !self.handle.is_null() {
                unsafe { stagecam_mac_obs_stop(self.handle) };
                self.handle = std::ptr::null_mut();
            }
            Ok(())
        }
    }

    impl Drop for ObsMacSink {
        fn drop(&mut self) {
            let _ = self.stop();
        }
    }
}

/// Returns diagnostics for the configured/detected virtual camera sinks on the current OS.
pub fn diagnose_sinks() -> Vec<SinkDiagnostic> {
    let mut out = Vec::new();

    #[cfg(target_os = "macos")]
    {
        let obs = macos_obs::ObsMacSink::new();
        out.push(SinkDiagnostic {
            backend: VCamBackendKind::ObsVirtualCam,
            name: obs.name().to_string(),
            status: obs.is_available(),
        });
    }

    #[cfg(target_os = "windows")]
    {
        let obs = windows_obs::imp::ObsWinSink::new();
        out.push(SinkDiagnostic {
            backend: VCamBackendKind::ObsVirtualCam,
            name: obs.name().to_string(),
            status: obs.is_available(),
        });
    }

    #[cfg(target_os = "linux")]
    {
        let v4l_available = std::path::Path::new("/dev/video10").exists();
        out.push(SinkDiagnostic {
            backend: VCamBackendKind::V4l2Loopback,
            name: "Linux v4l2loopback".to_string(),
            status: if v4l_available {
                SinkStatus::Available
            } else {
                SinkStatus::DriverNotInstalled {
                    instructions: "Load v4l2loopback kernel module (sudo modprobe v4l2loopback video_nr=10 card_label=\"StageCam\") or run in Preview Only mode.".to_string(),
                }
            },
        });
    }

    out.push(SinkDiagnostic {
        backend: VCamBackendKind::PreviewOnly,
        name: "Preview Only (In-App Monitor)".to_string(),
        status: SinkStatus::PreviewOnly,
    });

    out
}

/// Instantiates the requested virtual camera sink (falling back safely to `MemorySink` in `Auto`
/// mode when no OS driver is installed yet).
pub fn create_sink(kind: VCamBackendKind) -> Box<dyn VirtualCamSink> {
    match kind {
        VCamBackendKind::PreviewOnly => Box::new(MemorySink::new()),
        VCamBackendKind::ObsVirtualCam | VCamBackendKind::Auto => {
            #[cfg(target_os = "macos")]
            {
                let sink = macos_obs::ObsMacSink::new();
                if matches!(sink.is_available(), SinkStatus::Available)
                    || kind == VCamBackendKind::ObsVirtualCam
                {
                    return Box::new(sink);
                }
            }
            #[cfg(target_os = "windows")]
            {
                let sink = windows_obs::imp::ObsWinSink::new();
                if matches!(sink.is_available(), SinkStatus::Available)
                    || kind == VCamBackendKind::ObsVirtualCam
                {
                    return Box::new(sink);
                }
            }
            Box::new(MemorySink::new())
        }
        VCamBackendKind::UnityCapture | VCamBackendKind::V4l2Loopback => {
            // Pluggable seam for UnityCapture / v4l2loopback sinks; falls back to MemorySink when unavailable
            Box::new(MemorySink::new())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_sink_validates_frame_dimensions_and_counts_frames() {
        let mut sink = MemorySink::new();
        assert!(sink.send_frame_rgba(&[0u8; 16], 0).is_err());

        sink.start(4, 4, 30).unwrap();
        assert!(sink.send_frame_rgba(&[0u8; 8], 100).is_err());

        let frame = vec![42u8; 4 * 4 * 4];
        sink.send_frame_rgba(&frame, 200).unwrap();
        assert_eq!(sink.frames_sent(), 1);
        assert_eq!(sink.last_frame(), frame.as_slice());

        sink.stop().unwrap();
        assert!(sink.send_frame_rgba(&frame, 300).is_err());
    }
}
