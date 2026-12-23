use anyhow::{Context, Result};
use nokhwa::pixel_format::RgbAFormat;
use nokhwa::utils::{CameraIndex, RequestedFormat, RequestedFormatType};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CameraDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_synthetic: bool,
}

#[derive(Debug, Clone)]
pub struct RawFrame {
    pub width: u32,
    pub height: u32,
    /// Tightly packed RGBA8 pixel data (`width * height * 4`).
    pub rgba: Vec<u8>,
}

pub trait FrameSource {
    fn next_frame(&mut self) -> Result<RawFrame>;
    fn device_name(&self) -> &str;
}

/// Enumerates physical OS webcams via `nokhwa`, always appending the built-in Synthetic Studio Test
/// Camera so users and CI can preview/verify presets without a physical camera attached.
pub fn list_camera_devices() -> Vec<CameraDeviceInfo> {
    let mut devices = Vec::new();
    if let Ok(cams) = nokhwa::query(nokhwa::utils::ApiBackend::Auto) {
        for cam in cams {
            let id = match cam.index() {
                CameraIndex::Index(i) => format!("cam:{i}"),
                CameraIndex::String(s) => format!("cam:{s}"),
            };
            devices.push(CameraDeviceInfo {
                id,
                name: cam.human_name(),
                is_synthetic: false,
            });
        }
    }
    devices.push(CameraDeviceInfo {
        id: "synthetic:studio".to_string(),
        name: "Synthetic Studio Presenter (Demo)".to_string(),
        is_synthetic: true,
    });
    devices.push(CameraDeviceInfo {
        id: "synthetic:greenscreen".to_string(),
        name: "Synthetic Green Screen Presenter (Demo)".to_string(),
        is_synthetic: true,
    });
    devices
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntheticMode {
    StudioGradient,
    GreenScreen,
}

/// Deterministic animated test webcam producing a realistic presenter silhouette over either a
/// soft studio room gradient or a chroma-key green screen.
pub struct SyntheticCamera {
    width: u32,
    height: u32,
    frame_idx: u64,
    mode: SyntheticMode,
    name: String,
}

impl SyntheticCamera {
    pub fn new(width: u32, height: u32, mode: SyntheticMode) -> Self {
        let name = match mode {
            SyntheticMode::StudioGradient => "Synthetic Studio Presenter (Demo)".to_string(),
            SyntheticMode::GreenScreen => "Synthetic Green Screen Presenter (Demo)".to_string(),
        };
        Self {
            width,
            height,
            frame_idx: 0,
            mode,
            name,
        }
    }
}

impl FrameSource for SyntheticCamera {
    fn next_frame(&mut self) -> Result<RawFrame> {
        let w = self.width;
        let h = self.height;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        let t = self.frame_idx as f32 * 0.04;
        self.frame_idx = self.frame_idx.wrapping_add(1);

        let sway_x = (t.sin() * 0.018) * w as f32;
        let head_cx = w as f32 * 0.50 + sway_x;
        let head_cy = h as f32 * 0.34;
        let head_rx = w as f32 * 0.085;
        let head_ry = h as f32 * 0.165;

        let torso_cx = w as f32 * 0.50 + sway_x * 0.6;
        let torso_cy = h as f32 * 0.88;
        let torso_rx = w as f32 * 0.24;
        let torso_ry = h as f32 * 0.42;

        for y in 0..h {
            let yf = y as f32;
            let v = yf / h.max(1) as f32;
            for x in 0..w {
                let xf = x as f32;
                let u = xf / w.max(1) as f32;

                // Head & shoulder silhouette test
                let dx_h = (xf - head_cx) / head_rx;
                let dy_h = (yf - head_cy) / head_ry;
                let in_head = dx_h * dx_h + dy_h * dy_h <= 1.0;

                let dx_t = (xf - torso_cx) / torso_rx;
                let dy_t = (yf - torso_cy) / torso_ry;
                let in_torso = dx_t * dx_t + dy_t * dy_t <= 1.0 && yf >= head_cy + head_ry * 0.55;

                // Neck bridge
                let in_neck = (xf - head_cx).abs() <= head_rx * 0.38
                    && yf >= head_cy + head_ry * 0.65
                    && yf <= head_cy + head_ry * 1.45;

                let idx = ((y * w + x) * 4) as usize;
                if in_head || in_neck {
                    // Warm lit skin tone gradient
                    let shade = (1.0 - (dx_h * 0.25 + dy_h * 0.2)).clamp(0.75, 1.1);
                    rgba[idx] = (224.0 * shade).clamp(0.0, 255.0) as u8;
                    rgba[idx + 1] = (176.0 * shade).clamp(0.0, 255.0) as u8;
                    rgba[idx + 2] = (146.0 * shade).clamp(0.0, 255.0) as u8;
                    rgba[idx + 3] = 255;
                } else if in_torso {
                    // Dark navy blazer silhouette
                    let shade = (0.85 + 0.15 * (1.0 - dx_t.abs())).clamp(0.7, 1.0);
                    rgba[idx] = (34.0 * shade) as u8;
                    rgba[idx + 1] = (46.0 * shade) as u8;
                    rgba[idx + 2] = (72.0 * shade) as u8;
                    rgba[idx + 3] = 255;
                } else {
                    match self.mode {
                        SyntheticMode::GreenScreen => {
                            rgba[idx] = 18;
                            rgba[idx + 1] = 204;
                            rgba[idx + 2] = 68;
                            rgba[idx + 3] = 255;
                        }
                        SyntheticMode::StudioGradient => {
                            let glow = ((u - 0.5).hypot(v - 0.35)).clamp(0.0, 1.0);
                            rgba[idx] = (38.0 + (1.0 - glow) * 28.0) as u8;
                            rgba[idx + 1] = (44.0 + (1.0 - glow) * 32.0) as u8;
                            rgba[idx + 2] = (62.0 + (1.0 - glow) * 44.0) as u8;
                            rgba[idx + 3] = 255;
                        }
                    }
                }
            }
        }

        Ok(RawFrame {
            width: w,
            height: h,
            rgba,
        })
    }

    fn device_name(&self) -> &str {
        &self.name
    }
}

/// Physical webcam backed by `nokhwa`.
pub struct LiveCamera {
    camera: nokhwa::Camera,
    name: String,
}

impl LiveCamera {
    pub fn open(device_id: &str) -> Result<Self> {
        let index = if let Some(rest) = device_id.strip_prefix("cam:") {
            if let Ok(i) = rest.parse::<u32>() {
                CameraIndex::Index(i)
            } else {
                CameraIndex::String(rest.to_string())
            }
        } else {
            CameraIndex::Index(0)
        };

        let requested =
            RequestedFormat::new::<RgbAFormat>(RequestedFormatType::AbsoluteHighestFrameRate);
        let mut camera = nokhwa::Camera::new(index, requested)
            .with_context(|| format!("failed to open camera device {device_id}"))?;
        let name = camera.info().human_name();
        camera.open_stream()?;
        Ok(Self { camera, name })
    }
}

impl FrameSource for LiveCamera {
    fn next_frame(&mut self) -> Result<RawFrame> {
        let frame = self.camera.frame()?;
        let decoded = frame.decode_image::<RgbAFormat>()?;
        Ok(RawFrame {
            width: decoded.width(),
            height: decoded.height(),
            rgba: decoded.into_raw(),
        })
    }

    fn device_name(&self) -> &str {
        &self.name
    }
}
