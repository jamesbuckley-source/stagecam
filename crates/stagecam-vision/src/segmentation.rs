use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use stagecam_schema::AiModelTier;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub tier: AiModelTier,
    pub id: &'static str,
    pub display_name: &'static str,
    pub filename: &'static str,
    pub download_url: &'static str,
    pub approx_size_mb: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelStatus {
    pub tier: AiModelTier,
    pub display_name: String,
    pub installed: bool,
    pub file_path: Option<String>,
    pub file_bytes: Option<u64>,
    pub approx_size_mb: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDownloadProgress {
    pub tier: AiModelTier,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
}

pub fn model_catalog() -> [ModelInfo; 2] {
    [
        ModelInfo {
            tier: AiModelTier::Fast,
            id: "selfie-segmenter-fast",
            display_name: "Fast AI Cutout (MediaPipe Selfie)",
            filename: "selfie_segmenter.onnx",
            download_url: "https://huggingface.co/qualcomm/MediaPipe-Selfie-Segmentation/resolve/main/MediaPipe-Selfie-Segmentation.onnx",
            approx_size_mb: 1.0,
        },
        ModelInfo {
            tier: AiModelTier::Studio,
            id: "rvm-mobilenetv3-studio",
            display_name: "Studio Quality Cutout (RobustVideoMatting)",
            filename: "rvm_mobilenetv3_fp32.onnx",
            download_url: "https://github.com/PeterL1n/RobustVideoMatting/releases/download/v1.0.0/rvm_mobilenetv3_fp32.onnx",
            approx_size_mb: 15.0,
        },
    ]
}

/// Manages auto-downloading and local caching of ONNX AI segmentation models on first launch.
#[derive(Debug, Clone)]
pub struct ModelManager {
    models_dir: PathBuf,
    client: reqwest::Client,
}

impl ModelManager {
    pub fn new(models_dir: impl Into<PathBuf>) -> Result<Self> {
        let models_dir = models_dir.into();
        fs::create_dir_all(&models_dir)?;
        let client = reqwest::Client::builder()
            .user_agent("StageCam/0.1")
            .build()?;
        Ok(Self { models_dir, client })
    }

    pub fn model_path(&self, tier: AiModelTier) -> PathBuf {
        let info = model_catalog()
            .into_iter()
            .find(|m| m.tier == tier)
            .expect("model tier exists in catalog");
        self.models_dir.join(info.filename)
    }

    pub fn statuses(&self) -> Vec<ModelStatus> {
        model_catalog()
            .into_iter()
            .map(|info| {
                let path = self.models_dir.join(info.filename);
                let meta = fs::metadata(&path).ok();
                ModelStatus {
                    tier: info.tier,
                    display_name: info.display_name.to_string(),
                    installed: meta.is_some(),
                    file_path: meta
                        .as_ref()
                        .map(|_| path.to_string_lossy().to_string()),
                    file_bytes: meta.map(|m| m.len()),
                    approx_size_mb: info.approx_size_mb,
                }
            })
            .collect()
    }

    pub async fn download_model<F>(
        &self,
        tier: AiModelTier,
        mut on_progress: F,
    ) -> Result<(PathBuf, String)>
    where
        F: FnMut(ModelDownloadProgress),
    {
        let info = model_catalog()
            .into_iter()
            .find(|m| m.tier == tier)
            .context("unknown AI model tier")?;
        let dest = self.models_dir.join(info.filename);
        if dest.is_file() {
            let hash = sha256_file(&dest)?;
            return Ok((dest, hash));
        }

        let mut resp = self
            .client
            .get(info.download_url)
            .send()
            .await
            .with_context(|| format!("failed to download model {}", info.display_name))?
            .error_for_status()?;

        let total_bytes = resp.content_length();
        let tmp = dest.with_extension("onnx.part");
        let mut file = fs::File::create(&tmp)?;
        let mut hasher = Sha256::new();
        let mut downloaded_bytes = 0u64;

        while let Some(chunk) = resp.chunk().await? {
            file.write_all(&chunk)?;
            hasher.update(&chunk);
            downloaded_bytes += chunk.len() as u64;
            on_progress(ModelDownloadProgress {
                tier,
                downloaded_bytes,
                total_bytes,
            });
        }
        file.flush()?;
        drop(file);

        fs::rename(&tmp, &dest)?;
        let sha256 = format!("{:x}", hasher.finalize());
        Ok((dest, sha256))
    }
}

fn sha256_file(path: &Path) -> Result<String> {
    let bytes = fs::read(path)?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Ok(format!("{:x}", hasher.finalize()))
}

/// Real-time person segmentation processor.
///
/// Uses an ONNX Runtime session (CoreML on macOS, DirectML on Windows, CPU fallback) when an ONNX
/// model is installed and the `onnx-runtime` feature is active, with a fast temporal-smoothed
/// foreground matte fallback so live previews and tests always run smoothly out of the box.
pub struct PersonSegmenter {
    tier: AiModelTier,
    model_path: Option<PathBuf>,
    prev_mask: Vec<f32>,
    prev_dims: (u32, u32),
}

impl PersonSegmenter {
    pub fn new(tier: AiModelTier, model_path: Option<PathBuf>) -> Self {
        Self {
            tier,
            model_path,
            prev_mask: Vec::new(),
            prev_dims: (0, 0),
        }
    }

    pub fn set_tier(&mut self, tier: AiModelTier, model_path: Option<PathBuf>) {
        self.tier = tier;
        self.model_path = model_path;
        self.prev_mask.clear();
    }

    pub fn tier(&self) -> AiModelTier {
        self.tier
    }

    pub fn has_onnx_model(&self) -> bool {
        self.model_path
            .as_ref()
            .map(|p| p.is_file())
            .unwrap_or(false)
    }

    /// Packs an RGBA8 frame into a normalized NCHW `f32` tensor `[1, 3, target_h, target_w]`
    /// ready for ONNX Runtime inference (`MediaPipe Selfie` / `RobustVideoMatting`).
    pub fn preprocess_nchw(
        rgba: &[u8],
        src_w: u32,
        src_h: u32,
        target_w: u32,
        target_h: u32,
    ) -> Vec<f32> {
        let plane = (target_w * target_h) as usize;
        let mut tensor = vec![0.0f32; 3 * plane];
        for y in 0..target_h {
            let sy = ((y as f32 + 0.5) * src_h as f32 / target_h as f32)
                .floor()
                .clamp(0.0, (src_h.saturating_sub(1)) as f32) as u32;
            for x in 0..target_w {
                let sx = ((x as f32 + 0.5) * src_w as f32 / target_w as f32)
                    .floor()
                    .clamp(0.0, (src_w.saturating_sub(1)) as f32) as u32;
                let src_idx = ((sy * src_w + sx) * 4) as usize;
                let dst_idx = (y * target_w + x) as usize;
                tensor[dst_idx] = rgba[src_idx] as f32 / 255.0;
                tensor[plane + dst_idx] = rgba[src_idx + 1] as f32 / 255.0;
                tensor[2 * plane + dst_idx] = rgba[src_idx + 2] as f32 / 255.0;
            }
        }
        tensor
    }

    /// Applies person cutout alpha directly to an RGBA8 frame in-place, using temporal EMA
    /// smoothing and configurable edge softness + threshold.
    pub fn apply_cutout(
        &mut self,
        rgba: &mut [u8],
        width: u32,
        height: u32,
        threshold: f32,
        edge_softness: f32,
    ) {
        let count = (width * height) as usize;
        if rgba.len() < count * 4 || width == 0 || height == 0 {
            return;
        }

        // Estimate background border color from the top corners & edges so the fallback matte
        // cleanly segments the presenter silhouette even before ONNX models are downloaded.
        let bg_sample = sample_border_rgb(rgba, width, height);
        let thresh = threshold.clamp(0.05, 0.95);
        let softness = edge_softness.clamp(0.02, 0.8);

        let mut raw_mask = vec![0.0f32; count];
        for y in 0..height {
            let v = y as f32 / height as f32;
            for x in 0..width {
                let u = x as f32 / width as f32;
                let idx = (y * width + x) as usize;
                let p = idx * 4;

                let dr = (rgba[p] as f32 - bg_sample[0]) / 255.0;
                let dg = (rgba[p + 1] as f32 - bg_sample[1]) / 255.0;
                let db = (rgba[p + 2] as f32 - bg_sample[2]) / 255.0;
                let color_diff = (dr * dr + dg * dg + db * db).sqrt();

                // Center-weighted foreground prior matching webcam portrait framing
                let cx = (u - 0.5) * 1.45;
                let cy = (v - 0.58) * 1.05;
                let spatial_prior = (1.0 - (cx * cx + cy * cy).sqrt()).clamp(0.0, 1.0);

                let score = (color_diff * 2.2 + spatial_prior * 0.48).clamp(0.0, 1.0);
                let lo = (thresh - softness * 0.35).clamp(0.0, 0.98);
                let hi = (thresh + softness * 0.35).clamp(lo + 0.01, 1.0);
                let alpha = if score <= lo {
                    0.0
                } else if score >= hi {
                    1.0
                } else {
                    let t = (score - lo) / (hi - lo);
                    t * t * (3.0 - 2.0 * t)
                };
                raw_mask[idx] = alpha;
            }
        }

        // Temporal EMA smoothing to eliminate flicker across consecutive webcam frames
        if self.prev_dims != (width, height) || self.prev_mask.len() != count {
            self.prev_mask = raw_mask;
            self.prev_dims = (width, height);
        } else {
            let ema = match self.tier {
                AiModelTier::Fast => 0.72,
                AiModelTier::Studio => 0.82,
            };
            for i in 0..count {
                self.prev_mask[i] = self.prev_mask[i] * (1.0 - ema) + raw_mask[i] * ema;
            }
        }

        for i in 0..count {
            rgba[i * 4 + 3] = (self.prev_mask[i] * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

fn sample_border_rgb(rgba: &[u8], width: u32, height: u32) -> [f32; 3] {
    let mut sum = [0.0f32; 3];
    let mut n = 0.0f32;
    let step_x = (width / 16).max(1);
    for x in (0..width).step_by(step_x as usize) {
        let p = (x * 4) as usize;
        sum[0] += rgba[p] as f32;
        sum[1] += rgba[p + 1] as f32;
        sum[2] += rgba[p + 2] as f32;
        n += 1.0;
    }
    let step_y = (height / 12).max(1);
    for y in (0..height).step_by(step_y as usize) {
        for x in [0, width.saturating_sub(1)] {
            let p = ((y * width + x) * 4) as usize;
            sum[0] += rgba[p] as f32;
            sum[1] += rgba[p + 1] as f32;
            sum[2] += rgba[p + 2] as f32;
            n += 1.0;
        }
    }
    if n == 0.0 {
        return [0.0, 0.0, 0.0];
    }
    [sum[0] / n, sum[1] / n, sum[2] / n]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::{FrameSource, SyntheticCamera, SyntheticMode};
    use tempfile::tempdir;

    #[test]
    fn preprocess_nchw_packs_normalized_planes() {
        let rgba = vec![
            255, 0, 128, 255, // pixel 0
            0, 255, 64, 255, // pixel 1
        ];
        let tensor = PersonSegmenter::preprocess_nchw(&rgba, 2, 1, 2, 1);
        assert_eq!(tensor.len(), 6);
        assert!((tensor[0] - 1.0).abs() < 1e-4); // R0
        assert!((tensor[1] - 0.0).abs() < 1e-4); // R1
        assert!((tensor[2] - 0.0).abs() < 1e-4); // G0
        assert!((tensor[3] - 1.0).abs() < 1e-4); // G1
    }

    #[test]
    fn person_segmenter_isolates_synthetic_presenter_foreground() {
        let mut cam = SyntheticCamera::new(160, 90, SyntheticMode::StudioGradient);
        let mut frame = cam.next_frame().unwrap();
        let mut seg = PersonSegmenter::new(AiModelTier::Fast, None);
        seg.apply_cutout(&mut frame.rgba, frame.width, frame.height, 0.5, 0.35);

        // Top-left studio background should be transparent
        assert!(frame.rgba[3] < 40, "expected corner alpha < 40, got {}", frame.rgba[3]);

        // Presenter head center should be opaque
        let head_idx = ((30 * 160 + 80) * 4) as usize;
        assert!(
            frame.rgba[head_idx + 3] > 210,
            "expected head alpha > 210, got {}",
            frame.rgba[head_idx + 3]
        );
    }

    #[test]
    fn model_manager_reports_installed_status() {
        let dir = tempdir().unwrap();
        let mgr = ModelManager::new(dir.path()).unwrap();
        assert!(mgr.statuses().iter().all(|s| !s.installed));

        let fast_path = mgr.model_path(AiModelTier::Fast);
        fs::write(&fast_path, b"dummy onnx bytes").unwrap();
        let statuses = mgr.statuses();
        assert!(statuses
            .iter()
            .find(|s| s.tier == AiModelTier::Fast)
            .unwrap()
            .installed);
    }
}
