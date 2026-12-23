use anyhow::{Context, Result};
use chrono::Local;
use cosmic_text::{
    Attrs, Buffer as TextBuffer, Color as TextColor, Family, FontSystem, Metrics, Shaping,
    SwashCache, Weight,
};
use resvg::tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};
use stagecam_schema::{
    parse_hex_color, LiveWidgetConfig, LowerThirdConfig, LowerThirdTemplate,
};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct RasterizedBuffer {
    pub width: u32,
    pub height: u32,
    /// Straight (un-premultiplied) RGBA8 pixel buffer (`width * height * 4`).
    pub rgba: Vec<u8>,
}

/// Pure-Rust 2D graphics & typography rasterizer for lower-thirds, SVG/PNG/WebP logos, and live widgets.
pub struct OverlayRasterizer {
    font_system: FontSystem,
    swash_cache: SwashCache,
}

impl Default for OverlayRasterizer {
    fn default() -> Self {
        Self::new()
    }
}

impl OverlayRasterizer {
    pub fn new() -> Self {
        Self {
            font_system: FontSystem::new(),
            swash_cache: SwashCache::new(),
        }
    }

    /// Rasterizes one of the 4 starter lower-third styles (with custom colors, fonts, and extra lines).
    pub fn rasterize_lower_third(
        &mut self,
        cfg: &LowerThirdConfig,
        width: u32,
        height: u32,
    ) -> Result<RasterizedBuffer> {
        let w = width.max(64);
        let h = height.max(32);
        let mut pixmap = Pixmap::new(w, h).context("failed to allocate lower-third pixmap")?;

        let accent = parse_hex_color(&cfg.accent_color);
        let bg = parse_hex_color(&cfg.bg_color);
        let text = parse_hex_color(&cfg.text_color);
        let scale = cfg.scale.clamp(0.5, 2.0);

        match cfg.template {
            LowerThirdTemplate::BroadcastBar => {
                // Dark broadcast card with crisp vertical accent bar on left
                let radius = (h as f32 * 0.08).clamp(4.0, 14.0);
                fill_rounded_rect(&mut pixmap, 0.0, 0.0, w as f32, h as f32, radius, bg);

                let bar_w = (w as f32 * 0.018).clamp(5.0, 14.0);
                fill_rounded_rect(
                    &mut pixmap,
                    0.0,
                    0.0,
                    bar_w,
                    h as f32,
                    radius.min(bar_w * 0.5),
                    accent,
                );

                // Subtle top hairline
                stroke_rounded_rect(
                    &mut pixmap,
                    1.0,
                    1.0,
                    (w as f32) - 2.0,
                    (h as f32) - 2.0,
                    radius,
                    [255, 255, 255, 28],
                    1.5,
                );

                let pad_x = bar_w + (h as f32 * 0.16);
                self.draw_lower_third_text(
                    &mut pixmap,
                    cfg,
                    pad_x,
                    h as f32 * 0.14,
                    (w as f32) - pad_x - 16.0,
                    h as f32,
                    text,
                    accent,
                    scale,
                );
            }
            LowerThirdTemplate::GlassPill => {
                let radius = (h as f32 * 0.45).min(w as f32 * 0.25);
                fill_rounded_rect(&mut pixmap, 1.0, 1.0, w as f32 - 2.0, h as f32 - 2.0, radius, bg);
                stroke_rounded_rect(
                    &mut pixmap,
                    1.5,
                    1.5,
                    w as f32 - 3.0,
                    h as f32 - 3.0,
                    radius,
                    [255, 255, 255, 64],
                    2.0,
                );

                // Accent glowing indicator pip
                let dot_r = (h as f32 * 0.09).clamp(5.0, 12.0);
                let dot_cx = radius.max(24.0) * 0.72;
                let dot_cy = h as f32 * 0.38;
                fill_circle(&mut pixmap, dot_cx, dot_cy, dot_r, accent);

                let pad_x = dot_cx + dot_r + 14.0;
                self.draw_lower_third_text(
                    &mut pixmap,
                    cfg,
                    pad_x,
                    h as f32 * 0.14,
                    (w as f32) - pad_x - 24.0,
                    h as f32,
                    text,
                    accent,
                    scale,
                );
            }
            LowerThirdTemplate::MinimalEditorial => {
                // Soft translucent scrim with sharp architectural accent rule
                fill_rounded_rect(&mut pixmap, 0.0, 0.0, w as f32, h as f32, 6.0, [bg[0], bg[1], bg[2], (bg[3] as f32 * 0.65) as u8]);

                let rule_y = h as f32 * 0.50;
                let rule_h = (h as f32 * 0.028).clamp(2.5, 5.0);
                fill_rounded_rect(
                    &mut pixmap,
                    18.0,
                    rule_y,
                    (w as f32 - 36.0) * 0.65,
                    rule_h,
                    rule_h * 0.5,
                    accent,
                );

                let name_size = (h as f32 * 0.28 * scale).clamp(14.0, 64.0);
                self.draw_text_line(
                    &mut pixmap,
                    &cfg.primary_name,
                    &cfg.font_family,
                    name_size,
                    Weight::BOLD,
                    text,
                    18.0,
                    h as f32 * 0.11,
                    w as f32 - 36.0,
                );

                let sub_size = (h as f32 * 0.17 * scale).clamp(11.0, 40.0);
                let sub_color = [text[0], text[1], text[2], 220];
                let mut sub_y = rule_y + rule_h + (h as f32 * 0.06);
                if !cfg.subtitle_title.is_empty() {
                    self.draw_text_line(
                        &mut pixmap,
                        &cfg.subtitle_title,
                        &cfg.font_family,
                        sub_size,
                        Weight::MEDIUM,
                        sub_color,
                        18.0,
                        sub_y,
                        w as f32 - 36.0,
                    );
                    sub_y += sub_size * 1.25;
                }
                if let Some(extra) = cfg.extra_lines.first().filter(|s| !s.is_empty()) {
                    self.draw_text_line(
                        &mut pixmap,
                        extra,
                        &cfg.font_family,
                        (sub_size * 0.85).max(10.0),
                        Weight::NORMAL,
                        [text[0], text[1], text[2], 175],
                        18.0,
                        sub_y,
                        w as f32 - 36.0,
                    );
                }
            }
            LowerThirdTemplate::BoldAccent => {
                // Top vibrant accent name block + bottom dark subtitle strip
                let split_y = h as f32 * 0.52;
                fill_rounded_rect(&mut pixmap, 0.0, 0.0, w as f32 * 0.86, split_y, 8.0, accent);
                fill_rounded_rect(
                    &mut pixmap,
                    0.0,
                    split_y - 4.0,
                    w as f32,
                    h as f32 - split_y + 4.0,
                    8.0,
                    bg,
                );
                // Re-fill top accent block cleanly over join
                fill_rounded_rect(&mut pixmap, 0.0, 0.0, w as f32 * 0.86, split_y, 8.0, accent);

                // Pick dark or light text on accent based on perceived luminance
                let luma = 0.299 * accent[0] as f32 + 0.587 * accent[1] as f32 + 0.114 * accent[2] as f32;
                let name_color = if luma > 155.0 {
                    [15, 23, 42, 255]
                } else {
                    [255, 255, 255, 255]
                };

                let name_size = (h as f32 * 0.27 * scale).clamp(14.0, 62.0);
                self.draw_text_line(
                    &mut pixmap,
                    &cfg.primary_name,
                    &cfg.font_family,
                    name_size,
                    Weight::EXTRA_BOLD,
                    name_color,
                    18.0,
                    split_y * 0.20,
                    w as f32 * 0.86 - 32.0,
                );

                let sub_size = (h as f32 * 0.165 * scale).clamp(11.0, 38.0);
                let mut combined = cfg.subtitle_title.clone();
                for line in &cfg.extra_lines {
                    if !line.trim().is_empty() {
                        if !combined.is_empty() {
                            combined.push_str("  ·  ");
                        }
                        combined.push_str(line.trim());
                    }
                }
                self.draw_text_line(
                    &mut pixmap,
                    &combined,
                    &cfg.font_family,
                    sub_size,
                    Weight::MEDIUM,
                    text,
                    18.0,
                    split_y + (h as f32 - split_y) * 0.24,
                    w as f32 - 36.0,
                );
            }
        }

        Ok(pixmap_to_straight_rgba(pixmap))
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_lower_third_text(
        &mut self,
        pixmap: &mut Pixmap,
        cfg: &LowerThirdConfig,
        x: f32,
        mut y: f32,
        max_w: f32,
        total_h: f32,
        text: [u8; 4],
        accent: [u8; 4],
        scale: f32,
    ) {
        let has_extra = cfg.extra_lines.iter().any(|l| !l.trim().is_empty());
        let name_size = (total_h * if has_extra { 0.25 } else { 0.30 } * scale).clamp(13.0, 64.0);
        let sub_size = (total_h * if has_extra { 0.165 } else { 0.19 } * scale).clamp(11.0, 42.0);

        self.draw_text_line(
            pixmap,
            &cfg.primary_name,
            &cfg.font_family,
            name_size,
            Weight::BOLD,
            text,
            x,
            y,
            max_w,
        );
        y += name_size * 1.24;

        if !cfg.subtitle_title.is_empty() {
            self.draw_text_line(
                pixmap,
                &cfg.subtitle_title,
                &cfg.font_family,
                sub_size,
                Weight::MEDIUM,
                [accent[0], accent[1], accent[2], 245],
                x,
                y,
                max_w,
            );
            y += sub_size * 1.28;
        }

        for extra in cfg.extra_lines.iter().filter(|l| !l.trim().is_empty()).take(2) {
            let extra_size = (sub_size * 0.82).max(10.0);
            self.draw_text_line(
                pixmap,
                extra,
                &cfg.font_family,
                extra_size,
                Weight::NORMAL,
                [text[0], text[1], text[2], 190],
                x,
                y,
                max_w,
            );
            y += extra_size * 1.25;
        }
    }

    /// Rasterizes a live dynamic widget (Clock, Countdown Timer, or Status Banner).
    pub fn rasterize_live_widget(
        &mut self,
        widget: &LiveWidgetConfig,
        width: u32,
        height: u32,
        pulse_phase: f32,
    ) -> Result<RasterizedBuffer> {
        let w = width.max(64);
        let h = height.max(28);
        let mut pixmap = Pixmap::new(w, h).context("failed to allocate widget pixmap")?;

        match widget {
            LiveWidgetConfig::Clock {
                format_24h,
                show_seconds,
                label,
                accent_color,
                bg_color,
                text_color,
            } => {
                let bg = parse_hex_color(bg_color);
                let accent = parse_hex_color(accent_color);
                let text = parse_hex_color(text_color);
                let radius = (h as f32 * 0.35).clamp(6.0, 22.0);
                fill_rounded_rect(&mut pixmap, 1.0, 1.0, w as f32 - 2.0, h as f32 - 2.0, radius, bg);
                stroke_rounded_rect(
                    &mut pixmap,
                    1.5,
                    1.5,
                    w as f32 - 3.0,
                    h as f32 - 3.0,
                    radius,
                    [accent[0], accent[1], accent[2], 120],
                    1.5,
                );

                let now = Local::now();
                let time_str = match (*format_24h, *show_seconds) {
                    (true, true) => now.format("%H:%M:%S").to_string(),
                    (true, false) => now.format("%H:%M").to_string(),
                    (false, true) => now.format("%I:%M:%S %p").to_string(),
                    (false, false) => now.format("%I:%M %p").to_string(),
                };

                let text_line = if label.trim().is_empty() {
                    time_str
                } else {
                    format!("{}  {}", label.trim(), time_str)
                };
                let font_size = (h as f32 * 0.42).clamp(12.0, 44.0);
                self.draw_text_line(
                    &mut pixmap,
                    &text_line,
                    "sans-serif",
                    font_size,
                    Weight::SEMIBOLD,
                    text,
                    16.0,
                    (h as f32 - font_size * 1.15) * 0.5,
                    w as f32 - 32.0,
                );
            }
            LiveWidgetConfig::Countdown {
                duration_seconds,
                remaining_seconds,
                label,
                accent_color,
                bg_color,
                text_color,
                ..
            } => {
                let bg = parse_hex_color(bg_color);
                let accent = parse_hex_color(accent_color);
                let text = parse_hex_color(text_color);
                let radius = (h as f32 * 0.22).clamp(6.0, 18.0);
                fill_rounded_rect(&mut pixmap, 0.0, 0.0, w as f32, h as f32, radius, bg);

                let frac = if *duration_seconds > 0 {
                    (*remaining_seconds as f32 / *duration_seconds as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let bar_h = (h as f32 * 0.10).clamp(3.0, 7.0);
                fill_rounded_rect(
                    &mut pixmap,
                    12.0,
                    h as f32 - bar_h - 6.0,
                    (w as f32 - 24.0) * frac,
                    bar_h,
                    bar_h * 0.5,
                    accent,
                );

                let mins = remaining_seconds / 60;
                let secs = remaining_seconds % 60;
                let timer_str = format!("{mins:02}:{secs:02}");
                let label_size = (h as f32 * 0.22).clamp(10.0, 22.0);
                let timer_size = (h as f32 * 0.42).clamp(14.0, 46.0);

                if !label.trim().is_empty() {
                    self.draw_text_line(
                        &mut pixmap,
                        label,
                        "sans-serif",
                        label_size,
                        Weight::BOLD,
                        accent,
                        16.0,
                        h as f32 * 0.10,
                        w as f32 - 32.0,
                    );
                }
                self.draw_text_line(
                    &mut pixmap,
                    &timer_str,
                    "monospace",
                    timer_size,
                    Weight::BOLD,
                    text,
                    16.0,
                    h as f32 * 0.34,
                    w as f32 - 32.0,
                );
            }
            LiveWidgetConfig::StatusBanner {
                text: banner_text,
                dot_color,
                bg_color,
                text_color,
                pulse,
            } => {
                let bg = parse_hex_color(bg_color);
                let mut dot = parse_hex_color(dot_color);
                let text = parse_hex_color(text_color);
                let radius = h as f32 * 0.48;
                fill_rounded_rect(&mut pixmap, 1.0, 1.0, w as f32 - 2.0, h as f32 - 2.0, radius, bg);
                stroke_rounded_rect(
                    &mut pixmap,
                    1.5,
                    1.5,
                    w as f32 - 3.0,
                    h as f32 - 3.0,
                    radius,
                    [255, 255, 255, 48],
                    1.5,
                );

                if *pulse {
                    let s = 0.55 + 0.45 * (pulse_phase.sin() * 0.5 + 0.5);
                    dot[3] = (dot[3] as f32 * s) as u8;
                }
                let dot_r = (h as f32 * 0.17).clamp(4.0, 11.0);
                let dot_cx = h as f32 * 0.52;
                let dot_cy = h as f32 * 0.50;
                fill_circle(&mut pixmap, dot_cx, dot_cy, dot_r, dot);

                let font_size = (h as f32 * 0.38).clamp(11.0, 38.0);
                self.draw_text_line(
                    &mut pixmap,
                    banner_text,
                    "sans-serif",
                    font_size,
                    Weight::BOLD,
                    text,
                    dot_cx + dot_r + 12.0,
                    (h as f32 - font_size * 1.15) * 0.5,
                    (w as f32) - (dot_cx + dot_r + 24.0),
                );
            }
        }

        Ok(pixmap_to_straight_rgba(pixmap))
    }

    /// Rasterizes a local SVG, PNG, WebP, or JPEG logo bug at `(width, height)`.
    pub fn rasterize_logo_file(
        &self,
        path: &Path,
        width: u32,
        height: u32,
        preserve_aspect: bool,
    ) -> Result<RasterizedBuffer> {
        let w = width.max(8);
        let h = height.max(8);

        let is_svg = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("svg"))
            .unwrap_or(false);

        if is_svg {
            let bytes = std::fs::read(path)
                .with_context(|| format!("failed to read SVG logo {}", path.display()))?;
            return self.rasterize_svg_bytes(&bytes, w, h, preserve_aspect);
        }

        let img = image::open(path)
            .with_context(|| format!("failed to decode logo image {}", path.display()))?
            .to_rgba8();
        let fit = if preserve_aspect {
            stagecam_schema::FitMode::Contain
        } else {
            stagecam_schema::FitMode::Stretch
        };
        let rgba = stagecam_media::image_loader::resize_rgba(&img, w, h, fit);
        Ok(RasterizedBuffer {
            width: w,
            height: h,
            rgba,
        })
    }

    /// Rasterizes raw SVG bytes cleanly into an RGBA8 buffer at `(width, height)`.
    pub fn rasterize_svg_bytes(
        &self,
        svg_bytes: &[u8],
        width: u32,
        height: u32,
        preserve_aspect: bool,
    ) -> Result<RasterizedBuffer> {
        let opts = resvg::usvg::Options::default();
        let tree = resvg::usvg::Tree::from_data(svg_bytes, &opts)
            .context("failed to parse SVG markup")?;
        let svg_size = tree.size();
        let sx = width as f32 / svg_size.width().max(1.0);
        let sy = height as f32 / svg_size.height().max(1.0);

        let transform = if preserve_aspect {
            let s = sx.min(sy);
            let tx = (width as f32 - svg_size.width() * s) * 0.5;
            let ty = (height as f32 - svg_size.height() * s) * 0.5;
            Transform::from_scale(s, s).post_translate(tx, ty)
        } else {
            Transform::from_scale(sx, sy)
        };

        let mut pixmap = Pixmap::new(width, height).context("failed to allocate SVG pixmap")?;
        resvg::render(&tree, transform, &mut pixmap.as_mut());
        Ok(pixmap_to_straight_rgba(pixmap))
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text_line(
        &mut self,
        pixmap: &mut Pixmap,
        text: &str,
        font_family: &str,
        font_size: f32,
        weight: Weight,
        color: [u8; 4],
        origin_x: f32,
        origin_y: f32,
        max_width: f32,
    ) {
        if text.is_empty() || max_width <= 4.0 {
            return;
        }
        let metrics = Metrics::new(font_size, font_size * 1.25);
        let mut buffer = TextBuffer::new(&mut self.font_system, metrics);
        buffer.set_size(&mut self.font_system, Some(max_width), Some(font_size * 2.0));

        let family_lower = font_family.to_ascii_lowercase();
        let family = match family_lower.as_str() {
            "serif" => Family::Serif,
            "monospace" | "mono" => Family::Monospace,
            "sans-serif" | "sans" | "" => Family::SansSerif,
            _ => Family::Name(font_family),
        };
        let attrs = Attrs::new().family(family).weight(weight);
        buffer.set_text(&mut self.font_system, text, &attrs, Shaping::Advanced);
        buffer.shape_until_scroll(&mut self.font_system, false);

        let tc = TextColor::rgba(color[0], color[1], color[2], color[3]);
        let pw = pixmap.width() as i32;
        let ph = pixmap.height() as i32;
        let pixels = pixmap.pixels_mut();

        buffer.draw(
            &mut self.font_system,
            &mut self.swash_cache,
            tc,
            |gx, gy, gw, gh, c| {
                let a = c.a();
                if a == 0 {
                    return;
                }
                let src_a = a as f32 / 255.0;
                let src_r = c.r() as f32 * src_a;
                let src_g = c.g() as f32 * src_a;
                let src_b = c.b() as f32 * src_a;

                for dy in 0..gh as i32 {
                    let py = origin_y as i32 + gy + dy;
                    if py < 0 || py >= ph {
                        continue;
                    }
                    for dx in 0..gw as i32 {
                        let px = origin_x as i32 + gx + dx;
                        if px < 0 || px >= pw {
                            continue;
                        }
                        let idx = (py * pw + px) as usize;
                        let dst = pixels[idx];
                        let inv_a = 1.0 - src_a;
                        let out_r = (src_r + dst.red() as f32 * inv_a).clamp(0.0, 255.0) as u8;
                        let out_g = (src_g + dst.green() as f32 * inv_a).clamp(0.0, 255.0) as u8;
                        let out_b = (src_b + dst.blue() as f32 * inv_a).clamp(0.0, 255.0) as u8;
                        let out_a = ((src_a * 255.0) + dst.alpha() as f32 * inv_a)
                            .clamp(0.0, 255.0) as u8;
                        if let Some(p) =
                            resvg::tiny_skia::PremultipliedColorU8::from_rgba(out_r, out_g, out_b, out_a)
                        {
                            pixels[idx] = p;
                        }
                    }
                }
            },
        );
    }
}

fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<resvg::tiny_skia::Path> {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    if r <= 0.1 {
        let rect = Rect::from_xywh(x, y, w, h)?;
        return Some(PathBuilder::from_rect(rect));
    }
    let k = 0.5522848 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

fn fill_rounded_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, rgba: [u8; 4]) {
    if let Some(path) = rounded_rect_path(x, y, w, h, r) {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(rgba[0], rgba[1], rgba[2], rgba[3]));
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

fn stroke_rounded_rect(
    pixmap: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    rgba: [u8; 4],
    stroke_w: f32,
) {
    if let Some(path) = rounded_rect_path(x, y, w, h, r) {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(rgba[0], rgba[1], rgba[2], rgba[3]));
        paint.anti_alias = true;
        let stroke = Stroke {
            width: stroke_w,
            ..Stroke::default()
        };
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

fn fill_circle(pixmap: &mut Pixmap, cx: f32, cy: f32, radius: f32, rgba: [u8; 4]) {
    if let Some(path) = PathBuilder::from_circle(cx, cy, radius) {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(rgba[0], rgba[1], rgba[2], rgba[3]));
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

/// Converts tiny-skia's premultiplied RGBA buffer back to straight RGBA8.
fn pixmap_to_straight_rgba(pixmap: Pixmap) -> RasterizedBuffer {
    let width = pixmap.width();
    let height = pixmap.height();
    let mut out = vec![0u8; (width * height * 4) as usize];
    for (i, px) in pixmap.pixels().iter().enumerate() {
        let a = px.alpha();
        let o = i * 4;
        if a == 0 {
            continue;
        } else if a == 255 {
            out[o] = px.red();
            out[o + 1] = px.green();
            out[o + 2] = px.blue();
            out[o + 3] = 255;
        } else {
            let af = a as f32 / 255.0;
            out[o] = (px.red() as f32 / af).clamp(0.0, 255.0) as u8;
            out[o + 1] = (px.green() as f32 / af).clamp(0.0, 255.0) as u8;
            out[o + 2] = (px.blue() as f32 / af).clamp(0.0, 255.0) as u8;
            out[o + 3] = a;
        }
    }
    RasterizedBuffer {
        width,
        height,
        rgba: out,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rasterizes_all_four_lower_third_templates() {
        let mut r = OverlayRasterizer::new();
        for template in [
            LowerThirdTemplate::BroadcastBar,
            LowerThirdTemplate::GlassPill,
            LowerThirdTemplate::MinimalEditorial,
            LowerThirdTemplate::BoldAccent,
        ] {
            let cfg = LowerThirdConfig {
                template,
                primary_name: "Jordan Taylor".into(),
                subtitle_title: "Staff Engineer".into(),
                extra_lines: vec!["StageCam Live".into()],
                font_family: "sans-serif".into(),
                accent_color: "#38bdf8".into(),
                bg_color: "#0f172ae0".into(),
                text_color: "#ffffff".into(),
                scale: 1.0,
            };
            let buf = r.rasterize_lower_third(&cfg, 600, 140).unwrap();
            assert_eq!(buf.rgba.len(), 600 * 140 * 4);
            let non_transparent = buf.rgba.chunks_exact(4).filter(|p| p[3] > 0).count();
            assert!(
                non_transparent > 10_000,
                "template {:?} produced too few visible pixels ({non_transparent})",
                template
            );
        }
    }

    #[test]
    fn rasterizes_svg_logo_and_live_widgets() {
        let mut r = OverlayRasterizer::new();
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><circle cx="50" cy="50" r="40" fill="#38bdf8"/></svg>"##;
        let logo = r.rasterize_svg_bytes(svg, 128, 128, true).unwrap();
        let center = ((64 * 128 + 64) * 4) as usize;
        assert_eq!(logo.rgba[center + 3], 255);
        assert!(logo.rgba[center + 2] > 200);

        let clock = r
            .rasterize_live_widget(
                &LiveWidgetConfig::Countdown {
                    duration_seconds: 120,
                    remaining_seconds: 75,
                    running: true,
                    label: "STARTING".into(),
                    accent_color: "#f59e0b".into(),
                    bg_color: "#111827dd".into(),
                    text_color: "#ffffff".into(),
                },
                320,
                96,
                0.0,
            )
            .unwrap();
        assert!(clock.rgba.chunks_exact(4).filter(|p| p[3] > 0).count() > 5_000);
    }
}
