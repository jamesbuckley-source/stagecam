pub mod bundle;
pub mod presets;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceState {
    pub schema_version: u32,
    pub config: AppConfig,
    pub presets: Vec<ScenePreset>,
}

impl Default for WorkspaceState {
    fn default() -> Self {
        let starter_presets = presets::default_starter_presets();
        let active_id = starter_presets
            .first()
            .map(|p| p.id.clone())
            .unwrap_or_default();
        Self {
            schema_version: SCHEMA_VERSION,
            config: AppConfig {
                active_preset_id: active_id,
                ..AppConfig::default()
            },
            presets: starter_presets,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub output_width: u32,
    pub output_height: u32,
    pub output_fps: u32,
    pub camera_device_id: Option<String>,
    pub vcam_backend: VCamBackendKind,
    pub ai_model_tier: AiModelTier,
    pub auto_check_updates: bool,
    pub active_preset_id: String,
    pub global_shortcuts: ShortcutConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            output_width: 1920,
            output_height: 1080,
            output_fps: 30,
            camera_device_id: None,
            vcam_backend: VCamBackendKind::Auto,
            ai_model_tier: AiModelTier::Fast,
            auto_check_updates: true,
            active_preset_id: String::new(),
            global_shortcuts: ShortcutConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum VCamBackendKind {
    Auto,
    ObsVirtualCam,
    UnityCapture,
    V4l2Loopback,
    PreviewOnly,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AiModelTier {
    Fast,
    Studio,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutConfig {
    pub toggle_lower_third: String,
    pub toggle_vcam: String,
    pub preset_shortcuts: HashMap<String, String>,
}

impl Default for ShortcutConfig {
    fn default() -> Self {
        Self {
            toggle_lower_third: "CommandOrControl+Shift+L".to_string(),
            toggle_vcam: "CommandOrControl+Shift+V".to_string(),
            preset_shortcuts: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScenePreset {
    pub id: String,
    pub name: String,
    pub shortcut: Option<String>,
    pub transition: SceneTransition,
    pub background: BackgroundLayer,
    pub camera: CameraLayer,
    pub overlays: Vec<OverlayLayer>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SceneTransition {
    Cut,
    Crossfade {
        #[serde(rename = "durationMs")]
        duration_ms: u32,
    },
}

impl Default for SceneTransition {
    fn default() -> Self {
        Self::Crossfade { duration_ms: 350 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundLayer {
    pub source: BackgroundSource,
    pub fit: FitMode,
    pub blur: f32,
    pub dim: f32,
}

impl Default for BackgroundLayer {
    fn default() -> Self {
        Self {
            source: BackgroundSource::SolidColor {
                color: "#0f172a".to_string(),
            },
            fit: FitMode::Cover,
            blur: 0.0,
            dim: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum BackgroundSource {
    SolidColor {
        color: String,
    },
    Image {
        asset: AssetRef,
    },
    Video {
        asset: AssetRef,
        #[serde(rename = "endBehavior")]
        end_behavior: VideoEndBehavior,
        #[serde(rename = "fallbackImage")]
        fallback_image: Option<AssetRef>,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum VideoEndBehavior {
    Loop,
    FreezeLastFrame,
    FadeToFallback {
        #[serde(rename = "durationMs")]
        duration_ms: u32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AssetRef {
    Local {
        path: String,
    },
    Remote {
        url: String,
        #[serde(rename = "cacheOffline")]
        cache_offline: bool,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum FitMode {
    Cover,
    Contain,
    Stretch,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CameraLayer {
    pub visible: bool,
    pub cutout: CutoutMode,
    pub framing: CameraFraming,
}

impl Default for CameraLayer {
    fn default() -> Self {
        Self {
            visible: true,
            cutout: CutoutMode::AiPerson {
                edge_softness: 0.35,
                threshold: 0.5,
            },
            framing: CameraFraming::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum CutoutMode {
    AiPerson {
        #[serde(rename = "edgeSoftness")]
        edge_softness: f32,
        threshold: f32,
    },
    ChromaKey {
        #[serde(rename = "keyColor")]
        key_color: String,
        similarity: f32,
        smoothness: f32,
        #[serde(rename = "spillSuppression")]
        spill_suppression: f32,
    },
    FullFrame,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CameraFraming {
    pub rect: RectNorm,
    pub crop: CropInsets,
    pub corner_radius: f32,
    pub mirror: bool,
}

impl Default for CameraFraming {
    fn default() -> Self {
        Self {
            rect: RectNorm::full(),
            crop: CropInsets::default(),
            corner_radius: 0.0,
            mirror: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RectNorm {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl RectNorm {
    pub const fn full() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        }
    }

    pub fn clamped(self) -> Self {
        let width = self.width.clamp(0.02, 1.0);
        let height = self.height.clamp(0.02, 1.0);
        let x = self.x.clamp(-0.5, 1.0 - 0.02);
        let y = self.y.clamp(-0.5, 1.0 - 0.02);
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CropInsets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OverlayLayer {
    pub id: String,
    pub name: String,
    pub visible: bool,
    pub opacity: f32,
    pub rect: RectNorm,
    pub anchor: CornerSnap,
    pub animation: LayerAnimation,
    pub kind: OverlayKind,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CornerSnap {
    Free,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum LayerAnimation {
    None,
    Fade {
        #[serde(rename = "durationMs")]
        duration_ms: u32,
    },
    SlideUp {
        #[serde(rename = "durationMs")]
        duration_ms: u32,
    },
    SlideLeft {
        #[serde(rename = "durationMs")]
        duration_ms: u32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum OverlayKind {
    LowerThird(LowerThirdConfig),
    LogoBug {
        asset: AssetRef,
        #[serde(rename = "preserveAspect")]
        preserve_aspect: bool,
    },
    AnimatedGraphic {
        asset: AssetRef,
        #[serde(rename = "loopPlayback")]
        loop_playback: bool,
    },
    LiveWidget(LiveWidgetConfig),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum LowerThirdTemplate {
    BroadcastBar,
    GlassPill,
    MinimalEditorial,
    BoldAccent,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LowerThirdConfig {
    pub template: LowerThirdTemplate,
    pub primary_name: String,
    pub subtitle_title: String,
    pub extra_lines: Vec<String>,
    pub font_family: String,
    pub accent_color: String,
    pub bg_color: String,
    pub text_color: String,
    pub scale: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "widgetType", rename_all = "camelCase")]
pub enum LiveWidgetConfig {
    Clock {
        #[serde(rename = "format24h")]
        format_24h: bool,
        #[serde(rename = "showSeconds")]
        show_seconds: bool,
        label: String,
        #[serde(rename = "accentColor")]
        accent_color: String,
        #[serde(rename = "bgColor")]
        bg_color: String,
        #[serde(rename = "textColor")]
        text_color: String,
    },
    Countdown {
        #[serde(rename = "durationSeconds")]
        duration_seconds: u32,
        #[serde(rename = "remainingSeconds")]
        remaining_seconds: u32,
        running: bool,
        label: String,
        #[serde(rename = "accentColor")]
        accent_color: String,
        #[serde(rename = "bgColor")]
        bg_color: String,
        #[serde(rename = "textColor")]
        text_color: String,
    },
    StatusBanner {
        text: String,
        #[serde(rename = "dotColor")]
        dot_color: String,
        #[serde(rename = "bgColor")]
        bg_color: String,
        #[serde(rename = "textColor")]
        text_color: String,
        pulse: bool,
    },
}

/// Parses a `#RRGGBB` or `#RRGGBBAA` hex string into RGBA bytes.
pub fn parse_hex_color(hex: &str) -> [u8; 4] {
    let trimmed = hex.trim().trim_start_matches('#');
    match trimmed.len() {
        6 => {
            let r = u8::from_str_radix(&trimmed[0..2], 16).unwrap_or(0);
            let g = u8::from_str_radix(&trimmed[2..4], 16).unwrap_or(0);
            let b = u8::from_str_radix(&trimmed[4..6], 16).unwrap_or(0);
            [r, g, b, 255]
        }
        8 => {
            let r = u8::from_str_radix(&trimmed[0..2], 16).unwrap_or(0);
            let g = u8::from_str_radix(&trimmed[2..4], 16).unwrap_or(0);
            let b = u8::from_str_radix(&trimmed[4..6], 16).unwrap_or(0);
            let a = u8::from_str_radix(&trimmed[6..8], 16).unwrap_or(255);
            [r, g, b, a]
        }
        _ => [15, 23, 42, 255],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_round_trip_json() {
        let state = WorkspaceState::default();
        assert!(state.presets.len() >= 3);
        let json = serde_json::to_string_pretty(&state).expect("serialize workspace");
        let parsed: WorkspaceState = serde_json::from_str(&json).expect("deserialize workspace");
        assert_eq!(state, parsed);
    }

    #[test]
    fn parse_hex_color_handles_rgb_and_rgba() {
        assert_eq!(parse_hex_color("#38bdf8"), [56, 189, 248, 255]);
        assert_eq!(parse_hex_color("#0f172acc"), [15, 23, 42, 204]);
        assert_eq!(parse_hex_color("invalid"), [15, 23, 42, 255]);
    }
}
