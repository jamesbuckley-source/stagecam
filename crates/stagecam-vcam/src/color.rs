/// Converts a tightly packed RGBA8 buffer (`width * height * 4`) to BT.601 NV12
/// (`width * height * 3 / 2`: full-resolution Y plane followed by interleaved UV plane).
pub fn rgba_to_nv12(rgba: &[u8], width: u32, height: u32, out_nv12: &mut Vec<u8>) {
    let w = width as usize;
    let h = height as usize;
    let y_len = w * h;
    let uv_len = (w / 2) * (h / 2) * 2;
    out_nv12.resize(y_len + uv_len, 128);

    let (y_plane, uv_plane) = out_nv12.split_at_mut(y_len);

    for row in 0..h {
        let row_offset = row * w;
        for col in 0..w {
            let p = (row_offset + col) * 4;
            let r = rgba[p] as i32;
            let g = rgba[p + 1] as i32;
            let b = rgba[p + 2] as i32;
            let y = ((66 * r + 129 * g + 25 * b + 128) >> 8) + 16;
            y_plane[row_offset + col] = y.clamp(16, 235) as u8;
        }
    }

    for row in (0..h.saturating_sub(1)).step_by(2) {
        let uv_row = (row / 2) * w;
        for col in (0..w.saturating_sub(1)).step_by(2) {
            let mut r_sum = 0i32;
            let mut g_sum = 0i32;
            let mut b_sum = 0i32;
            for dy in 0..2 {
                for dx in 0..2 {
                    let p = ((row + dy) * w + (col + dx)) * 4;
                    r_sum += rgba[p] as i32;
                    g_sum += rgba[p + 1] as i32;
                    b_sum += rgba[p + 2] as i32;
                }
            }
            let r = r_sum >> 2;
            let g = g_sum >> 2;
            let b = b_sum >> 2;
            let u = ((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128;
            let v = ((112 * r - 94 * g - 18 * b + 128) >> 8) + 128;
            let dst = uv_row + col;
            if dst + 1 < uv_plane.len() {
                uv_plane[dst] = u.clamp(16, 240) as u8;
                uv_plane[dst + 1] = v.clamp(16, 240) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgba_to_nv12_produces_expected_luma_and_chroma_size() {
        let w = 16;
        let h = 16;
        let mut white = vec![255u8; (w * h * 4) as usize];
        let mut nv12 = Vec::new();
        rgba_to_nv12(&white, w, h, &mut nv12);
        assert_eq!(nv12.len(), (w * h * 3 / 2) as usize);
        assert_eq!(nv12[0], 235); // White video-range Y
        assert!((126..=130).contains(&nv12[(w * h) as usize])); // Neutral U

        white.fill(0);
        rgba_to_nv12(&white, w, h, &mut nv12);
        assert_eq!(nv12[0], 16); // Black video-range Y
    }
}
