use anyhow::{Context, Result};
use image::imageops::FilterType;
use stagecam_schema::FitMode;
use std::path::Path;

/// Loads a static image (PNG, JPEG, WebP, GIF first frame) into a tightly packed RGBA8 buffer,
/// resized to `(target_w, target_h)` according to `fit`.
pub fn load_rgba_image(
    path: &Path,
    target_w: u32,
    target_h: u32,
    fit: FitMode,
) -> Result<Vec<u8>> {
    let img = image::open(path)
        .with_context(|| format!("failed to decode image {}", path.display()))?
        .to_rgba8();
    Ok(resize_rgba(&img, target_w, target_h, fit))
}

/// Resizes an RGBA image buffer to `(target_w, target_h)` using Cover, Contain, or Stretch.
pub fn resize_rgba(
    src: &image::RgbaImage,
    target_w: u32,
    target_h: u32,
    fit: FitMode,
) -> Vec<u8> {
    if src.width() == target_w && src.height() == target_h {
        return src.as_raw().clone();
    }

    match fit {
        FitMode::Stretch => {
            image::imageops::resize(src, target_w, target_h, FilterType::Triangle).into_raw()
        }
        FitMode::Cover => {
            let src_ratio = src.width() as f32 / src.height().max(1) as f32;
            let dst_ratio = target_w as f32 / target_h.max(1) as f32;
            let (scaled_w, scaled_h) = if src_ratio > dst_ratio {
                let h = target_h;
                let w = ((h as f32) * src_ratio).round().max(target_w as f32) as u32;
                (w, h)
            } else {
                let w = target_w;
                let h = ((w as f32) / src_ratio).round().max(target_h as f32) as u32;
                (w, h)
            };
            let resized = image::imageops::resize(src, scaled_w, scaled_h, FilterType::Triangle);
            let crop_x = (scaled_w.saturating_sub(target_w)) / 2;
            let crop_y = (scaled_h.saturating_sub(target_h)) / 2;
            image::imageops::crop_imm(&resized, crop_x, crop_y, target_w, target_h)
                .to_image()
                .into_raw()
        }
        FitMode::Contain => {
            let src_ratio = src.width() as f32 / src.height().max(1) as f32;
            let dst_ratio = target_w as f32 / target_h.max(1) as f32;
            let (scaled_w, scaled_h) = if src_ratio > dst_ratio {
                let w = target_w;
                let h = ((w as f32) / src_ratio).round().clamp(1.0, target_h as f32) as u32;
                (w, h)
            } else {
                let h = target_h;
                let w = ((h as f32) * src_ratio).round().clamp(1.0, target_w as f32) as u32;
                (w, h)
            };
            let resized = image::imageops::resize(src, scaled_w, scaled_h, FilterType::Triangle);
            let mut canvas = vec![0u8; (target_w * target_h * 4) as usize];
            let offset_x = (target_w.saturating_sub(scaled_w)) / 2;
            let offset_y = (target_h.saturating_sub(scaled_h)) / 2;
            let src_raw = resized.as_raw();
            for y in 0..scaled_h {
                let src_row = (y * scaled_w * 4) as usize;
                let dst_row = (((y + offset_y) * target_w + offset_x) * 4) as usize;
                let row_bytes = (scaled_w * 4) as usize;
                canvas[dst_row..dst_row + row_bytes]
                    .copy_from_slice(&src_raw[src_row..src_row + row_bytes]);
            }
            canvas
        }
    }
}
