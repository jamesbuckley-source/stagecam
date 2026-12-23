use stagecam_schema::parse_hex_color;

#[derive(Debug, Clone, Copy)]
pub struct ChromaKeyParams {
    pub key_rgb: [u8; 3],
    /// Distance threshold in YCbCr chroma space (`0.01..=0.8`).
    pub similarity: f32,
    /// Feather ramp width beyond `similarity` (`0.001..=0.5`).
    pub smoothness: f32,
    /// Desaturation strength on green/blue fringe spill (`0.0..=1.0`).
    pub spill_suppression: f32,
}

impl ChromaKeyParams {
    pub fn from_hex(
        key_hex: &str,
        similarity: f32,
        smoothness: f32,
        spill_suppression: f32,
    ) -> Self {
        let [r, g, b, _] = parse_hex_color(key_hex);
        Self {
            key_rgb: [r, g, b],
            similarity: similarity.clamp(0.01, 0.8),
            smoothness: smoothness.clamp(0.001, 0.5),
            spill_suppression: spill_suppression.clamp(0.0, 1.0),
        }
    }
}

#[inline]
fn rgb_to_cbcr(r: f32, g: f32, b: f32) -> (f32, f32) {
    // BT.601 normalized Cb / Cr in [-0.5, 0.5]
    let cb = -0.168736 * r - 0.331264 * g + 0.5 * b;
    let cr = 0.5 * r - 0.418688 * g - 0.081312 * b;
    (cb, cr)
}

/// Applies broadcast-style YCbCr chroma key and color spill suppression in-place on an RGBA8 buffer.
pub fn apply_chroma_key(rgba: &mut [u8], params: ChromaKeyParams) {
    let kr = params.key_rgb[0] as f32 / 255.0;
    let kg = params.key_rgb[1] as f32 / 255.0;
    let kb = params.key_rgb[2] as f32 / 255.0;
    let (key_cb, key_cr) = rgb_to_cbcr(kr, kg, kb);

    let sim = params.similarity;
    let smooth = params.smoothness.max(0.001);
    let spill_str = params.spill_suppression;

    for px in rgba.chunks_exact_mut(4) {
        let r = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let b = px[2] as f32 / 255.0;

        let (cb, cr) = rgb_to_cbcr(r, g, b);
        let dist = (cb - key_cb).hypot(cr - key_cr);

        let alpha = if dist <= sim {
            0.0
        } else if dist >= sim + smooth {
            1.0
        } else {
            let t = (dist - sim) / smooth;
            // Smoothstep for cleaner edge falloff
            t * t * (3.0 - 2.0 * t)
        };

        px[3] = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;

        // Spill suppression near the key chroma boundary
        if spill_str > 0.0 && alpha > 0.0 && dist < sim + smooth * 2.2 {
            let spill_factor = (1.0 - (dist - sim).max(0.0) / (smooth * 2.2)).clamp(0.0, 1.0)
                * spill_str;
            let luma = 0.299 * r + 0.587 * g + 0.114 * b;
            let nr = r + (luma - r) * spill_factor;
            let ng = g + (luma - g) * spill_factor;
            let nb = b + (luma - b) * spill_factor;
            px[0] = (nr * 255.0).round().clamp(0.0, 255.0) as u8;
            px[1] = (ng * 255.0).round().clamp(0.0, 255.0) as u8;
            px[2] = (nb * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::{FrameSource, SyntheticCamera, SyntheticMode};

    #[test]
    fn chroma_key_removes_green_background_and_preserves_presenter() {
        let mut cam = SyntheticCamera::new(160, 90, SyntheticMode::GreenScreen);
        let mut frame = cam.next_frame().unwrap();

        let params = ChromaKeyParams::from_hex("#12cc44", 0.18, 0.08, 0.5);
        apply_chroma_key(&mut frame.rgba, params);

        // Top-left corner is pure green screen -> alpha should be 0
        assert_eq!(frame.rgba[3], 0);

        // Center of head (x=80, y=30) is skin tone -> alpha should be opaque (255)
        let center_idx = ((30 * 160 + 80) * 4) as usize;
        assert_eq!(frame.rgba[center_idx + 3], 255);
    }
}
