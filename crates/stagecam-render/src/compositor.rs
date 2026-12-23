use crate::overlays::{OverlayRasterizer, RasterizedBuffer};
use anyhow::Result;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{ColorType, RgbaImage};
use stagecam_media::{load_rgba_image, AssetCache, ResolvedAsset, VideoPlayer};
use stagecam_schema::{
    parse_hex_color, BackgroundSource, CameraLayer, CutoutMode, FitMode, LayerAnimation,
    LiveWidgetConfig, OverlayKind, OverlayLayer, ScenePreset, SceneTransition,
};
use stagecam_vision::{apply_chroma_key, ChromaKeyParams, PersonSegmenter, RawFrame};
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct CompositorFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub frame_time_ms: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct LayerAnimationState {
    pub progress: f32, // 0.0 (hidden) .. 1.0 (fully shown)
    pub target_visible: bool,
}

struct CachedOverlay {
    fingerprint: String,
    buffer: RasterizedBuffer,
}

struct ActiveTransition {
    from_frame: Vec<u8>,
    started_at: Instant,
    duration: Duration,
}

/// Real-time multi-layer video compositor handling backgrounds (static + streaming long videos),
/// person cutout / chroma key, camera framing & rounded PiP, animated overlays, and scene transitions.
pub struct Compositor {
    width: u32,
    height: u32,
    fps: u32,
    rasterizer: OverlayRasterizer,
    segmenter: PersonSegmenter,
    asset_cache: AssetCache,
    bg_video: Option<(String, VideoPlayer)>,
    bg_image_cache: HashMap<String, Vec<u8>>,
    anim_overlay_players: HashMap<String, (String, VideoPlayer)>,
    overlay_cache: HashMap<String, CachedOverlay>,
    layer_anim: HashMap<String, LayerAnimationState>,
    transition: Option<ActiveTransition>,
    last_output: Vec<u8>,
    last_preset_id: String,
    started_at: Instant,
    last_tick: Instant,
}

impl Compositor {
    pub fn new(
        width: u32,
        height: u32,
        fps: u32,
        asset_cache: AssetCache,
        segmenter: PersonSegmenter,
    ) -> Self {
        let len = (width * height * 4) as usize;
        Self {
            width,
            height,
            fps: fps.max(1),
            rasterizer: OverlayRasterizer::new(),
            segmenter,
            asset_cache,
            bg_video: None,
            bg_image_cache: HashMap::new(),
            anim_overlay_players: HashMap::new(),
            overlay_cache: HashMap::new(),
            layer_anim: HashMap::new(),
            transition: None,
            last_output: vec![0u8; len],
            last_preset_id: String::new(),
            started_at: Instant::now(),
            last_tick: Instant::now(),
        }
    }

    pub fn resize(&mut self, width: u32, height: u32, fps: u32) {
        if self.width == width && self.height == height && self.fps == fps {
            return;
        }
        self.width = width;
        self.height = height;
        self.fps = fps.max(1);
        self.bg_video = None;
        self.bg_image_cache.clear();
        self.anim_overlay_players.clear();
        self.overlay_cache.clear();
        self.last_output = vec![0u8; (width * height * 4) as usize];
    }

    pub fn segmenter_mut(&mut self) -> &mut PersonSegmenter {
        &mut self.segmenter
    }

    /// Triggers a smooth crossfade transition from the previous composited frame when switching scenes.
    pub fn begin_scene_transition(&mut self, preset: &ScenePreset) {
        if self.last_preset_id == preset.id {
            return;
        }
        if !self.last_preset_id.is_empty() {
            if let SceneTransition::Crossfade { duration_ms } = preset.transition {
                if duration_ms > 0 && self.last_output.len() == (self.width * self.height * 4) as usize
                {
                    self.transition = Some(ActiveTransition {
                        from_frame: self.last_output.clone(),
                        started_at: Instant::now(),
                        duration: Duration::from_millis(duration_ms as u64),
                    });
                }
            }
        }
        self.last_preset_id = preset.id.clone();
    }

    /// Composes one output frame for `preset` given the latest webcam `camera_frame`.
    pub fn compose_frame(
        &mut self,
        preset: &ScenePreset,
        camera_frame: Option<&RawFrame>,
    ) -> Result<CompositorFrame> {
        let frame_start = Instant::now();
        let dt_ms = frame_start.duration_since(self.last_tick).as_secs_f32() * 1000.0;
        self.last_tick = frame_start;
        let pulse_phase = frame_start.duration_since(self.started_at).as_secs_f32() * 3.5;

        self.begin_scene_transition(preset);

        // 1. Background layer
        let mut canvas = self.render_background(preset);

        // 2. Camera layer with cutout + framing + rounded PiP mask
        if preset.camera.visible {
            if let Some(cam) = camera_frame {
                self.composite_camera(&mut canvas, &preset.camera, cam);
            }
        }

        // 3. Foreground overlay layers in z-order
        for layer in &preset.overlays {
            let anim_state = self.update_layer_animation(layer, dt_ms);
            if anim_state.progress <= 0.001 || layer.opacity <= 0.001 {
                continue;
            }
            if let Some(buf) = self.resolve_overlay_buffer(layer, pulse_phase) {
                self.composite_overlay(&mut canvas, layer, &buf, anim_state.progress);
            }
        }

        // 4. Scene-to-scene crossfade
        if let Some(ref trans) = self.transition {
            let elapsed = frame_start.duration_since(trans.started_at).as_secs_f32();
            let dur = trans.duration.as_secs_f32().max(0.001);
            let t = (elapsed / dur).clamp(0.0, 1.0);
            if t < 1.0 {
                let smooth_t = t * t * (3.0 - 2.0 * t);
                let inv = 1.0 - smooth_t;
                for i in 0..canvas.len() {
                    let v = trans.from_frame[i] as f32 * inv + canvas[i] as f32 * smooth_t;
                    canvas[i] = v.round().clamp(0.0, 255.0) as u8;
                }
            } else {
                self.transition = None;
            }
        }

        self.last_output.copy_from_slice(&canvas);

        Ok(CompositorFrame {
            width: self.width,
            height: self.height,
            rgba: canvas,
            frame_time_ms: frame_start.elapsed().as_secs_f32() * 1000.0,
        })
    }

    fn render_background(&mut self, preset: &ScenePreset) -> Vec<u8> {
        let w = self.width;
        let h = self.height;
        let len = (w * h * 4) as usize;
        let mut out = match &preset.background.source {
            BackgroundSource::SolidColor { color } => {
                let [r, g, b, _] = parse_hex_color(color);
                let mut buf = vec![0u8; len];
                for px in buf.chunks_exact_mut(4) {
                    px[0] = r;
                    px[1] = g;
                    px[2] = b;
                    px[3] = 255;
                }
                buf
            }
            BackgroundSource::Image { asset } => {
                self.bg_video = None;
                let resolved = self.asset_cache.resolve_sync(asset);
                match resolved {
                    ResolvedAsset::LocalFile(path) => {
                        let key = format!("{}|{}x{}|{:?}", path.display(), w, h, preset.background.fit);
                        if let Some(cached) = self.bg_image_cache.get(&key) {
                            cached.clone()
                        } else if let Ok(img) = load_rgba_image(&path, w, h, preset.background.fit)
                        {
                            self.bg_image_cache.insert(key, img.clone());
                            img
                        } else {
                            solid_rgba(w, h, [15, 23, 42, 255])
                        }
                    }
                    ResolvedAsset::RemoteStream(_) => solid_rgba(w, h, [15, 23, 42, 255]),
                }
            }
            BackgroundSource::Video {
                asset,
                end_behavior,
                fallback_image,
            } => {
                let resolved = self.asset_cache.resolve_sync(asset);
                let uri = match resolved {
                    ResolvedAsset::LocalFile(p) => p.to_string_lossy().to_string(),
                    ResolvedAsset::RemoteStream(u) => u,
                };
                let key = format!(
                    "{uri}|{}x{}|{}|{:?}|{:?}|{:?}",
                    w, h, self.fps, preset.background.fit, end_behavior, fallback_image
                );

                let needs_open = self
                    .bg_video
                    .as_ref()
                    .map(|(k, _)| k != &key)
                    .unwrap_or(true);
                if needs_open {
                    let fb_rgba = fallback_image.as_ref().and_then(|fb| {
                        if let ResolvedAsset::LocalFile(p) = self.asset_cache.resolve_sync(fb) {
                            load_rgba_image(&p, w, h, preset.background.fit).ok()
                        } else {
                            None
                        }
                    });
                    match VideoPlayer::open(
                        uri,
                        w,
                        h,
                        self.fps,
                        preset.background.fit,
                        *end_behavior,
                        fb_rgba,
                        false,
                    ) {
                        Ok(player) => self.bg_video = Some((key, player)),
                        Err(_) => self.bg_video = None,
                    }
                }

                if let Some((_, ref mut player)) = self.bg_video {
                    player
                        .next_frame()
                        .map(|f| f.rgba)
                        .unwrap_or_else(|_| solid_rgba(w, h, [15, 23, 42, 255]))
                } else {
                    solid_rgba(w, h, [15, 23, 42, 255])
                }
            }
        };

        // Optional background dim
        let dim = preset.background.dim.clamp(0.0, 0.9);
        if dim > 0.005 {
            let keep = 1.0 - dim;
            for px in out.chunks_exact_mut(4) {
                px[0] = (px[0] as f32 * keep) as u8;
                px[1] = (px[1] as f32 * keep) as u8;
                px[2] = (px[2] as f32 * keep) as u8;
            }
        }

        // Optional lightweight background blur (downscale + upscale fast blur)
        let blur = preset.background.blur.clamp(0.0, 1.0);
        if blur > 0.02 {
            if let Some(img) = RgbaImage::from_raw(w, h, out.clone()) {
                let factor = (1.0 + blur * 18.0).round() as u32;
                let sw = (w / factor).max(16);
                let sh = (h / factor).max(9);
                let small = image::imageops::resize(&img, sw, sh, FilterType::Triangle);
                out = image::imageops::resize(&small, w, h, FilterType::Triangle).into_raw();
            }
        }

        out
    }

    fn composite_camera(&mut self, canvas: &mut [u8], cam_cfg: &CameraLayer, raw: &RawFrame) {
        let mut cam_rgba = raw.rgba.clone();
        match &cam_cfg.cutout {
            CutoutMode::FullFrame => {}
            CutoutMode::ChromaKey {
                key_color,
                similarity,
                smoothness,
                spill_suppression,
            } => {
                let params = ChromaKeyParams::from_hex(
                    key_color,
                    *similarity,
                    *smoothness,
                    *spill_suppression,
                );
                apply_chroma_key(&mut cam_rgba, params);
            }
            CutoutMode::AiPerson {
                edge_softness,
                threshold,
            } => {
                self.segmenter.apply_cutout(
                    &mut cam_rgba,
                    raw.width,
                    raw.height,
                    *threshold,
                    *edge_softness,
                );
            }
        }

        let rect = cam_cfg.framing.rect.clamped();
        let dst_x0 = (rect.x * self.width as f32).round() as i32;
        let dst_y0 = (rect.y * self.height as f32).round() as i32;
        let dst_w = (rect.width * self.width as f32).round().max(1.0) as i32;
        let dst_h = (rect.height * self.height as f32).round().max(1.0) as i32;

        let crop = cam_cfg.framing.crop;
        let crop_l = crop.left.clamp(0.0, 0.45);
        let crop_r = crop.right.clamp(0.0, 0.45);
        let crop_t = crop.top.clamp(0.0, 0.45);
        let crop_b = crop.bottom.clamp(0.0, 0.45);
        let src_u_span = (1.0 - crop_l - crop_r).max(0.05);
        let src_v_span = (1.0 - crop_t - crop_b).max(0.05);

        let corner_r = cam_cfg.framing.corner_radius.clamp(0.0, 0.5) * (dst_w.min(dst_h) as f32);

        let cw = self.width as i32;
        let ch = self.height as i32;
        let sw = raw.width as f32;
        let sh = raw.height as f32;

        for dy in 0..dst_h {
            let py = dst_y0 + dy;
            if py < 0 || py >= ch {
                continue;
            }
            let v_local = (dy as f32 + 0.5) / dst_h as f32;
            let sv = ((crop_t + v_local * src_v_span) * sh)
                .floor()
                .clamp(0.0, (raw.height.saturating_sub(1)) as f32) as u32;

            for dx in 0..dst_w {
                let px = dst_x0 + dx;
                if px < 0 || px >= cw {
                    continue;
                }
                let mask_a = if corner_r > 0.5 {
                    rounded_rect_alpha(dx as f32 + 0.5, dy as f32 + 0.5, dst_w as f32, dst_h as f32, corner_r)
                } else {
                    1.0
                };
                if mask_a <= 0.001 {
                    continue;
                }

                let mut u_local = (dx as f32 + 0.5) / dst_w as f32;
                if cam_cfg.framing.mirror {
                    u_local = 1.0 - u_local;
                }
                let su = ((crop_l + u_local * src_u_span) * sw)
                    .floor()
                    .clamp(0.0, (raw.width.saturating_sub(1)) as f32) as u32;

                let s_idx = ((sv * raw.width + su) * 4) as usize;
                let a = (cam_rgba[s_idx + 3] as f32 / 255.0) * mask_a;
                if a <= 0.001 {
                    continue;
                }

                let d_idx = ((py * cw + px) * 4) as usize;
                blend_pixel(
                    &mut canvas[d_idx..d_idx + 4],
                    [cam_rgba[s_idx], cam_rgba[s_idx + 1], cam_rgba[s_idx + 2]],
                    a,
                );
            }
        }
    }

    fn update_layer_animation(&mut self, layer: &OverlayLayer, dt_ms: f32) -> LayerAnimationState {
        let entry = self
            .layer_anim
            .entry(layer.id.clone())
            .or_insert(LayerAnimationState {
                progress: if layer.visible { 1.0 } else { 0.0 },
                target_visible: layer.visible,
            });
        entry.target_visible = layer.visible;

        let duration_ms = match layer.animation {
            LayerAnimation::None => 0,
            LayerAnimation::Fade { duration_ms }
            | LayerAnimation::SlideUp { duration_ms }
            | LayerAnimation::SlideLeft { duration_ms } => duration_ms,
        };

        if duration_ms == 0 || dt_ms <= 0.0 {
            entry.progress = if layer.visible { 1.0 } else { 0.0 };
        } else {
            let step = (dt_ms / duration_ms as f32).clamp(0.0, 1.0);
            if layer.visible {
                entry.progress = (entry.progress + step).min(1.0);
            } else {
                entry.progress = (entry.progress - step).max(0.0);
            }
        }
        *entry
    }

    fn resolve_overlay_buffer(
        &mut self,
        layer: &OverlayLayer,
        pulse_phase: f32,
    ) -> Option<RasterizedBuffer> {
        let rect = layer.rect.clamped();
        let w = (rect.width * self.width as f32).round().max(16.0) as u32;
        let h = (rect.height * self.height as f32).round().max(16.0) as u32;

        match &layer.kind {
            OverlayKind::LowerThird(cfg) => {
                let fp = format!(
                    "lt|{w}x{h}|{}",
                    serde_json::to_string(cfg).unwrap_or_default()
                );
                if let Some(c) = self.overlay_cache.get(&layer.id) {
                    if c.fingerprint == fp {
                        return Some(c.buffer.clone());
                    }
                }
                let buf = self.rasterizer.rasterize_lower_third(cfg, w, h).ok()?;
                self.overlay_cache.insert(
                    layer.id.clone(),
                    CachedOverlay {
                        fingerprint: fp,
                        buffer: buf.clone(),
                    },
                );
                Some(buf)
            }
            OverlayKind::LogoBug {
                asset,
                preserve_aspect,
            } => {
                let ResolvedAsset::LocalFile(path) = self.asset_cache.resolve_sync(asset) else {
                    return None;
                };
                if !Path::new(&path).is_file() {
                    return None;
                }
                let fp = format!("logo|{w}x{h}|{preserve_aspect}|{}", path.display());
                if let Some(c) = self.overlay_cache.get(&layer.id) {
                    if c.fingerprint == fp {
                        return Some(c.buffer.clone());
                    }
                }
                let buf = self
                    .rasterizer
                    .rasterize_logo_file(&path, w, h, *preserve_aspect)
                    .ok()?;
                self.overlay_cache.insert(
                    layer.id.clone(),
                    CachedOverlay {
                        fingerprint: fp,
                        buffer: buf.clone(),
                    },
                );
                Some(buf)
            }
            OverlayKind::AnimatedGraphic {
                asset,
                loop_playback,
            } => {
                let uri = match self.asset_cache.resolve_sync(asset) {
                    ResolvedAsset::LocalFile(p) => p.to_string_lossy().to_string(),
                    ResolvedAsset::RemoteStream(u) => u,
                };
                let key = format!("{uri}|{w}x{h}|{loop_playback}");
                let needs_open = self
                    .anim_overlay_players
                    .get(&layer.id)
                    .map(|(k, _)| k != &key)
                    .unwrap_or(true);
                if needs_open {
                    let end_behavior = if *loop_playback {
                        stagecam_schema::VideoEndBehavior::Loop
                    } else {
                        stagecam_schema::VideoEndBehavior::FreezeLastFrame
                    };
                    if let Ok(player) = VideoPlayer::open(
                        uri,
                        w,
                        h,
                        self.fps,
                        FitMode::Contain,
                        end_behavior,
                        None,
                        true,
                    ) {
                        self.anim_overlay_players
                            .insert(layer.id.clone(), (key, player));
                    } else {
                        self.anim_overlay_players.remove(&layer.id);
                    }
                }
                if let Some((_, player)) = self.anim_overlay_players.get_mut(&layer.id) {
                    if let Ok(frame) = player.next_frame() {
                        return Some(RasterizedBuffer {
                            width: frame.width,
                            height: frame.height,
                            rgba: frame.rgba,
                        });
                    }
                }
                None
            }
            OverlayKind::LiveWidget(widget) => {
                let second_bucket = chrono::Local::now().timestamp();
                let is_pulsing = matches!(
                    widget,
                    LiveWidgetConfig::StatusBanner { pulse: true, .. }
                );
                if !is_pulsing {
                    let fp = format!(
                        "widget|{w}x{h}|{second_bucket}|{}",
                        serde_json::to_string(widget).unwrap_or_default()
                    );
                    if let Some(c) = self.overlay_cache.get(&layer.id) {
                        if c.fingerprint == fp {
                            return Some(c.buffer.clone());
                        }
                    }
                    let buf = self
                        .rasterizer
                        .rasterize_live_widget(widget, w, h, pulse_phase)
                        .ok()?;
                    self.overlay_cache.insert(
                        layer.id.clone(),
                        CachedOverlay {
                            fingerprint: fp,
                            buffer: buf.clone(),
                        },
                    );
                    Some(buf)
                } else {
                    self.rasterizer
                        .rasterize_live_widget(widget, w, h, pulse_phase)
                        .ok()
                }
            }
        }
    }

    fn composite_overlay(
        &self,
        canvas: &mut [u8],
        layer: &OverlayLayer,
        buf: &RasterizedBuffer,
        anim_progress: f32,
    ) {
        let eased = 1.0 - (1.0 - anim_progress.clamp(0.0, 1.0)).powi(3);
        let effective_opacity = (layer.opacity.clamp(0.0, 1.0)) * eased;
        if effective_opacity <= 0.001 {
            return;
        }

        let rect = layer.rect.clamped();
        let mut x0 = (rect.x * self.width as f32).round() as i32;
        let mut y0 = (rect.y * self.height as f32).round() as i32;

        let slide_inv = 1.0 - eased;
        match layer.animation {
            LayerAnimation::SlideUp { .. } => {
                y0 += (slide_inv * (buf.height as f32 * 0.45)).round() as i32;
            }
            LayerAnimation::SlideLeft { .. } => {
                x0 -= (slide_inv * (buf.width as f32 * 0.35)).round() as i32;
            }
            LayerAnimation::None | LayerAnimation::Fade { .. } => {}
        }

        let cw = self.width as i32;
        let ch = self.height as i32;

        for sy in 0..buf.height as i32 {
            let py = y0 + sy;
            if py < 0 || py >= ch {
                continue;
            }
            for sx in 0..buf.width as i32 {
                let px = x0 + sx;
                if px < 0 || px >= cw {
                    continue;
                }
                let s_idx = ((sy as u32 * buf.width + sx as u32) * 4) as usize;
                let sa = (buf.rgba[s_idx + 3] as f32 / 255.0) * effective_opacity;
                if sa <= 0.001 {
                    continue;
                }
                let d_idx = ((py * cw + px) * 4) as usize;
                blend_pixel(
                    &mut canvas[d_idx..d_idx + 4],
                    [buf.rgba[s_idx], buf.rgba[s_idx + 1], buf.rgba[s_idx + 2]],
                    sa,
                );
            }
        }
    }
}

/// Encodes an RGBA8 frame downscaled to `(preview_w, preview_h)` as a fast JPEG for the live UI preview.
pub fn encode_preview_jpeg(
    rgba: &[u8],
    src_w: u32,
    src_h: u32,
    preview_w: u32,
    preview_h: u32,
    quality: u8,
) -> Result<Vec<u8>> {
    let img = RgbaImage::from_raw(src_w, src_h, rgba.to_vec())
        .ok_or_else(|| anyhow::anyhow!("invalid RGBA frame dimensions"))?;
    let resized = if src_w != preview_w || src_h != preview_h {
        image::imageops::resize(&img, preview_w, preview_h, FilterType::Nearest)
    } else {
        img
    };
    let mut rgb = Vec::with_capacity((preview_w * preview_h * 3) as usize);
    for px in resized.as_raw().chunks_exact(4) {
        rgb.push(px[0]);
        rgb.push(px[1]);
        rgb.push(px[2]);
    }
    let mut jpeg_bytes = Vec::with_capacity(32 * 1024);
    let mut enc = JpegEncoder::new_with_quality(&mut jpeg_bytes, quality);
    enc.encode(&rgb, preview_w, preview_h, ColorType::Rgb8.into())?;
    Ok(jpeg_bytes)
}

#[inline]
fn blend_pixel(dst: &mut [u8], src_rgb: [u8; 3], alpha: f32) {
    let inv = 1.0 - alpha;
    dst[0] = (src_rgb[0] as f32 * alpha + dst[0] as f32 * inv).clamp(0.0, 255.0) as u8;
    dst[1] = (src_rgb[1] as f32 * alpha + dst[1] as f32 * inv).clamp(0.0, 255.0) as u8;
    dst[2] = (src_rgb[2] as f32 * alpha + dst[2] as f32 * inv).clamp(0.0, 255.0) as u8;
    dst[3] = 255;
}

/// Anti-aliased SDF alpha for a rounded rectangle (0.0 outside, 1.0 inside, smooth 1px feather).
#[inline]
fn rounded_rect_alpha(x: f32, y: f32, w: f32, h: f32, radius: f32) -> f32 {
    let hx = w * 0.5;
    let hy = h * 0.5;
    let qx = (x - hx).abs() - (hx - radius);
    let qy = (y - hy).abs() - (hy - radius);
    let outside = qx.max(0.0).hypot(qy.max(0.0));
    let inside = qx.max(qy).min(0.0);
    let dist = outside + inside - radius;
    (0.5 - dist).clamp(0.0, 1.0)
}

fn solid_rgba(w: u32, h: u32, color: [u8; 4]) -> Vec<u8> {
    let mut buf = vec![0u8; (w * h * 4) as usize];
    for px in buf.chunks_exact_mut(4) {
        px.copy_from_slice(&color);
    }
    buf
}

#[cfg(test)]
mod tests {
    use super::*;
    use stagecam_schema::presets::default_starter_presets;
    use stagecam_schema::{AiModelTier, AssetRef, CornerSnap, RectNorm};
    use stagecam_vision::{FrameSource, SyntheticCamera, SyntheticMode};
    use tempfile::tempdir;

    #[test]
    fn compositor_renders_preset_with_camera_lower_third_and_transparent_svg_bug() {
        let dir = tempdir().unwrap();
        let cache = AssetCache::new(dir.path().join("cache")).unwrap();
        let seg = PersonSegmenter::new(AiModelTier::Fast, None);
        let mut comp = Compositor::new(640, 360, 30, cache, seg);

        let svg_path = dir.path().join("bug.svg");
        std::fs::write(
            &svg_path,
            br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><rect width="100" height="100" fill="#ff0000"/></svg>"##,
        )
        .unwrap();

        let mut preset = default_starter_presets().remove(0);
        preset.overlays.push(OverlayLayer {
            id: "bug-test".into(),
            name: "Bug".into(),
            visible: true,
            opacity: 0.5,
            rect: RectNorm {
                x: 0.0,
                y: 0.0,
                width: 0.1,
                height: 0.1,
            },
            anchor: CornerSnap::TopLeft,
            animation: LayerAnimation::None,
            kind: OverlayKind::LogoBug {
                asset: AssetRef::Local {
                    path: svg_path.to_string_lossy().to_string(),
                },
                preserve_aspect: false,
            },
        });

        let mut cam = SyntheticCamera::new(320, 180, SyntheticMode::StudioGradient);
        let raw = cam.next_frame().unwrap();
        let frame = comp.compose_frame(&preset, Some(&raw)).unwrap();

        assert_eq!(frame.rgba.len(), 640 * 360 * 4);
        // Top-left pixel has red bug at 50% opacity over dark background (#0b1120 -> R=11)
        // Expected blended R ≈ 0.5 * 255 + 0.5 * 11 ≈ 133
        assert!(
            (115..=155).contains(&frame.rgba[0]),
            "expected ~50% blended red bug at (0,0), got {:?}",
            &frame.rgba[0..4]
        );

        let jpeg = encode_preview_jpeg(&frame.rgba, 640, 360, 320, 180, 75).unwrap();
        assert!(jpeg.starts_with(&[0xFF, 0xD8]));
    }
}
