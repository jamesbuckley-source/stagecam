export type VCamBackendKind =
  | "auto"
  | "obsVirtualCam"
  | "unityCapture"
  | "v4l2Loopback"
  | "previewOnly";

export type AiModelTier = "fast" | "studio";
export type FitMode = "cover" | "contain" | "stretch";
export type CornerSnap =
  | "free"
  | "topLeft"
  | "topRight"
  | "bottomLeft"
  | "bottomRight"
  | "center";

export type LowerThirdTemplate =
  | "broadcastBar"
  | "glassPill"
  | "minimalEditorial"
  | "boldAccent";

export interface ShortcutConfig {
  toggleLowerThird: string;
  toggleVcam: string;
  presetShortcuts: Record<string, string>;
}

export interface AppConfig {
  outputWidth: number;
  outputHeight: number;
  outputFps: number;
  cameraDeviceId: string | null;
  vcamBackend: VCamBackendKind;
  aiModelTier: AiModelTier;
  autoCheckUpdates: boolean;
  activePresetId: string;
  globalShortcuts: ShortcutConfig;
}

export type SceneTransition =
  | { type: "cut" }
  | { type: "crossfade"; durationMs: number };

export type AssetRef =
  | { type: "local"; path: string }
  | { type: "remote"; url: string; cacheOffline: boolean };

export type VideoEndBehavior =
  | { type: "loop" }
  | { type: "freezeLastFrame" }
  | { type: "fadeToFallback"; durationMs: number };

export type BackgroundSource =
  | { type: "solidColor"; color: string }
  | { type: "image"; asset: AssetRef }
  | {
      type: "video";
      asset: AssetRef;
      endBehavior: VideoEndBehavior;
      fallbackImage: AssetRef | null;
    };

export interface BackgroundLayer {
  source: BackgroundSource;
  fit: FitMode;
  blur: number;
  dim: number;
}

export type CutoutMode =
  | { type: "aiPerson"; edgeSoftness: number; threshold: number }
  | {
      type: "chromaKey";
      keyColor: string;
      similarity: number;
      smoothness: number;
      spillSuppression: number;
    }
  | { type: "fullFrame" };

export interface RectNorm {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface CropInsets {
  top: number;
  right: number;
  bottom: number;
  left: number;
}

export interface CameraFraming {
  rect: RectNorm;
  crop: CropInsets;
  cornerRadius: number;
  mirror: boolean;
}

export interface CameraLayer {
  visible: boolean;
  cutout: CutoutMode;
  framing: CameraFraming;
}

export type LayerAnimation =
  | { type: "none" }
  | { type: "fade"; durationMs: number }
  | { type: "slideUp"; durationMs: number }
  | { type: "slideLeft"; durationMs: number };

export interface LowerThirdConfig {
  template: LowerThirdTemplate;
  primaryName: string;
  subtitleTitle: string;
  extraLines: string[];
  fontFamily: string;
  accentColor: string;
  bgColor: string;
  textColor: string;
  scale: number;
}

export type LiveWidgetConfig =
  | {
      widgetType: "clock";
      format24h: boolean;
      showSeconds: boolean;
      label: string;
      accentColor: string;
      bgColor: string;
      textColor: string;
    }
  | {
      widgetType: "countdown";
      durationSeconds: number;
      remainingSeconds: number;
      running: boolean;
      label: string;
      accentColor: string;
      bgColor: string;
      textColor: string;
    }
  | {
      widgetType: "statusBanner";
      text: string;
      dotColor: string;
      bgColor: string;
      textColor: string;
      pulse: boolean;
    };

export type OverlayKind =
  | ({ type: "lowerThird" } & LowerThirdConfig)
  | { type: "logoBug"; asset: AssetRef; preserveAspect: boolean }
  | { type: "animatedGraphic"; asset: AssetRef; loopPlayback: boolean }
  | ({ type: "liveWidget" } & LiveWidgetConfig);

export interface OverlayLayer {
  id: string;
  name: string;
  visible: boolean;
  opacity: number;
  rect: RectNorm;
  anchor: CornerSnap;
  animation: LayerAnimation;
  kind: OverlayKind;
}

export interface ScenePreset {
  id: string;
  name: string;
  shortcut: string | null;
  transition: SceneTransition;
  background: BackgroundLayer;
  camera: CameraLayer;
  overlays: OverlayLayer[];
}

export interface WorkspaceState {
  schemaVersion: number;
  config: AppConfig;
  presets: ScenePreset[];
}

export interface EngineTelemetry {
  vcamLive: boolean;
  activeSinkName: string;
  activeCameraName: string;
  fps: number;
  frameTimeMs: number;
  outputWidth: number;
  outputHeight: number;
  targetFps: number;
}

export interface CameraDeviceInfo {
  id: string;
  name: string;
  isSynthetic: boolean;
}

export type SinkStatus =
  | { status: "available" }
  | { status: "previewOnly" }
  | { status: "driverNotInstalled"; instructions: string };

export interface SinkDiagnostic {
  backend: VCamBackendKind;
  name: string;
  status: SinkStatus;
}

export interface FfmpegStatus {
  available: boolean;
  path: string | null;
}

export interface ModelStatus {
  tier: AiModelTier;
  displayName: string;
  installed: boolean;
  filePath: string | null;
  fileBytes: number | null;
  approxSizeMb: number;
}

export type UpdateStatus =
  | { state: "idle" }
  | { state: "checking" }
  | { state: "upToDate"; currentVersion: string }
  | {
      state: "available";
      currentVersion: string;
      version: string;
      notes: string | null;
      pubDate: string | null;
    }
  | {
      state: "downloading";
      version: string;
      downloadedBytes: number;
      totalBytes: number | null;
    }
  | {
      state: "readyToRestart";
      version: string;
      deferredUntilOffline: boolean;
    }
  | { state: "notConfigured"; reason: string }
  | { state: "error"; message: string };

export interface BootstrapPayload {
  workspace: WorkspaceState;
  previewUrl: string;
  telemetry: EngineTelemetry;
  cameras: CameraDeviceInfo[];
  sinks: SinkDiagnostic[];
  ffmpeg: FfmpegStatus;
  models: ModelStatus[];
  updateStatus: UpdateStatus;
  appVersion: string;
}

export type SelectedTarget =
  | { kind: "background" }
  | { kind: "camera" }
  | { kind: "overlay"; id: string };
