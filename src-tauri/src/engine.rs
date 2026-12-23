use crate::preview_server::PreviewFrameSlot;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use stagecam_media::AssetCache;
use stagecam_render::compositor::encode_preview_jpeg;
use stagecam_render::Compositor;
use stagecam_schema::{LiveWidgetConfig, OverlayKind, ScenePreset, WorkspaceState};
use stagecam_vcam::{create_sink, VirtualCamSink};
use stagecam_vision::{
    FrameSource, LiveCamera, ModelManager, PersonSegmenter, SyntheticCamera, SyntheticMode,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineTelemetry {
    pub vcam_live: bool,
    pub active_sink_name: String,
    pub active_camera_name: String,
    pub fps: f32,
    pub frame_time_ms: f32,
    pub output_width: u32,
    pub output_height: u32,
    pub target_fps: u32,
}

/// Manages the background real-time capture -> segmentation -> compositor -> virtual-camera loop.
pub struct StudioEngine {
    workspace: Arc<RwLock<WorkspaceState>>,
    vcam_live: Arc<AtomicBool>,
    telemetry: Arc<RwLock<EngineTelemetry>>,
    running: Arc<AtomicBool>,
    camera_dirty: Arc<AtomicBool>,
    sink_dirty: Arc<AtomicBool>,
}

impl StudioEngine {
    pub fn start(
        workspace: Arc<RwLock<WorkspaceState>>,
        preview_slot: Arc<RwLock<PreviewFrameSlot>>,
        asset_cache: AssetCache,
        model_manager: ModelManager,
    ) -> Self {
        let vcam_live = Arc::new(AtomicBool::new(false));
        let running = Arc::new(AtomicBool::new(true));
        let camera_dirty = Arc::new(AtomicBool::new(true));
        let sink_dirty = Arc::new(AtomicBool::new(true));

        let (init_w, init_h, init_fps) = {
            let ws = workspace.read();
            (
                ws.config.output_width,
                ws.config.output_height,
                ws.config.output_fps,
            )
        };

        let telemetry = Arc::new(RwLock::new(EngineTelemetry {
            vcam_live: false,
            active_sink_name: "Preview / Memory Sink".into(),
            active_camera_name: "Synthetic Studio Presenter (Demo)".into(),
            fps: 0.0,
            frame_time_ms: 0.0,
            output_width: init_w,
            output_height: init_h,
            target_fps: init_fps,
        }));

        let ws_bg = workspace.clone();
        let live_bg = vcam_live.clone();
        let tel_bg = telemetry.clone();
        let run_bg = running.clone();
        let cam_dirty_bg = camera_dirty.clone();
        let sink_dirty_bg = sink_dirty.clone();

        thread::Builder::new()
            .name("stagecam-compositor".into())
            .spawn(move || {
                let tier = ws_bg.read().config.ai_model_tier;
                let model_path = model_manager.model_path(tier);
                let segmenter = PersonSegmenter::new(
                    tier,
                    if model_path.is_file() {
                        Some(model_path)
                    } else {
                        None
                    },
                );
                let mut compositor =
                    Compositor::new(init_w, init_h, init_fps, asset_cache, segmenter);
                let mut camera: Box<dyn FrameSource> =
                    Box::new(SyntheticCamera::new(640, 360, SyntheticMode::StudioGradient));
                let mut sink: Box<dyn VirtualCamSink> =
                    create_sink(ws_bg.read().config.vcam_backend);
                let mut sink_started = false;
                let mut last_countdown_tick = Instant::now();
                let mut fps_window_start = Instant::now();
                let mut fps_frames = 0u32;
                let mut measured_fps = 0.0f32;
                let epoch = Instant::now();

                while run_bg.load(Ordering::Relaxed) {
                    let tick_start = Instant::now();

                    // Tick any active countdown timers once per second
                    if last_countdown_tick.elapsed() >= Duration::from_secs(1) {
                        last_countdown_tick = Instant::now();
                        let mut ws = ws_bg.write();
                        for preset in &mut ws.presets {
                            for overlay in &mut preset.overlays {
                                if let OverlayKind::LiveWidget(LiveWidgetConfig::Countdown {
                                    remaining_seconds,
                                    running,
                                    ..
                                }) = &mut overlay.kind
                                {
                                    if *running && *remaining_seconds > 0 {
                                        *remaining_seconds -= 1;
                                        if *remaining_seconds == 0 {
                                            *running = false;
                                        }
                                    }
                                }
                            }
                        }
                    }

                    let (cfg, active_preset): (_, Option<ScenePreset>) = {
                        let ws = ws_bg.read();
                        let preset = ws
                            .presets
                            .iter()
                            .find(|p| p.id == ws.config.active_preset_id)
                            .or_else(|| ws.presets.first())
                            .cloned();
                        (ws.config.clone(), preset)
                    };

                    compositor.resize(cfg.output_width, cfg.output_height, cfg.output_fps);

                    if compositor.segmenter_mut().tier() != cfg.ai_model_tier {
                        let mp = model_manager.model_path(cfg.ai_model_tier);
                        compositor.segmenter_mut().set_tier(
                            cfg.ai_model_tier,
                            if mp.is_file() { Some(mp) } else { None },
                        );
                    }

                    if cam_dirty_bg.swap(false, Ordering::AcqRel) {
                        camera = open_camera_source(cfg.camera_device_id.as_deref());
                    }

                    let want_live = live_bg.load(Ordering::Acquire);
                    if sink_dirty_bg.swap(false, Ordering::AcqRel) {
                        if sink_started {
                            let _ = sink.stop();
                            sink_started = false;
                        }
                        sink = create_sink(cfg.vcam_backend);
                    }

                    if want_live && !sink_started {
                        if sink
                            .start(cfg.output_width, cfg.output_height, cfg.output_fps)
                            .is_ok()
                        {
                            sink_started = true;
                        } else {
                            live_bg.store(false, Ordering::Release);
                        }
                    } else if !want_live && sink_started {
                        let _ = sink.stop();
                        sink_started = false;
                    }

                    let raw_cam = camera.next_frame().ok();

                    if let Some(ref preset) = active_preset {
                        if let Ok(frame) = compositor.compose_frame(preset, raw_cam.as_ref()) {
                            if sink_started {
                                let ts_ns = epoch.elapsed().as_nanos() as u64;
                                let _ = sink.send_frame_rgba(&frame.rgba, ts_ns);
                            }

                            if let Ok(jpeg) = encode_preview_jpeg(
                                &frame.rgba,
                                frame.width,
                                frame.height,
                                854,
                                480,
                                78,
                            ) {
                                let mut slot = preview_slot.write();
                                slot.jpeg = jpeg;
                                slot.seq = slot.seq.wrapping_add(1);
                            }

                            fps_frames += 1;
                            if fps_window_start.elapsed() >= Duration::from_secs(1) {
                                measured_fps =
                                    fps_frames as f32 / fps_window_start.elapsed().as_secs_f32();
                                fps_frames = 0;
                                fps_window_start = Instant::now();
                            }

                            let mut tel = tel_bg.write();
                            tel.vcam_live = sink_started;
                            tel.active_sink_name = sink.name().to_string();
                            tel.active_camera_name = camera.device_name().to_string();
                            tel.fps = measured_fps;
                            tel.frame_time_ms = frame.frame_time_ms;
                            tel.output_width = cfg.output_width;
                            tel.output_height = cfg.output_height;
                            tel.target_fps = cfg.output_fps;
                        }
                    }

                    let frame_budget =
                        Duration::from_secs_f64(1.0 / (cfg.output_fps.max(1) as f64));
                    let spent = tick_start.elapsed();
                    if spent < frame_budget {
                        thread::sleep(frame_budget - spent);
                    }
                }

                if sink_started {
                    let _ = sink.stop();
                }
            })
            .expect("spawn compositor thread");

        Self {
            workspace,
            vcam_live,
            telemetry,
            running,
            camera_dirty,
            sink_dirty,
        }
    }

    pub fn set_vcam_live(&self, live: bool) {
        self.vcam_live.store(live, Ordering::Release);
    }

    pub fn is_vcam_live(&self) -> bool {
        self.vcam_live.load(Ordering::Acquire)
    }

    pub fn mark_camera_dirty(&self) {
        self.camera_dirty.store(true, Ordering::Release);
    }

    pub fn mark_sink_dirty(&self) {
        self.sink_dirty.store(true, Ordering::Release);
    }

    pub fn telemetry(&self) -> EngineTelemetry {
        self.telemetry.read().clone()
    }

    pub fn workspace(&self) -> &Arc<RwLock<WorkspaceState>> {
        &self.workspace
    }
}

impl Drop for StudioEngine {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

fn open_camera_source(device_id: Option<&str>) -> Box<dyn FrameSource> {
    match device_id {
        Some("synthetic:greenscreen") => {
            Box::new(SyntheticCamera::new(640, 360, SyntheticMode::GreenScreen))
        }
        Some("synthetic:studio") | None => {
            Box::new(SyntheticCamera::new(640, 360, SyntheticMode::StudioGradient))
        }
        Some(id) => match LiveCamera::open(id) {
            Ok(cam) => Box::new(cam),
            Err(_) => Box::new(SyntheticCamera::new(640, 360, SyntheticMode::StudioGradient)),
        },
    }
}
