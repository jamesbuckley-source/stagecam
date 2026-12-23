import type {
  AiModelTier,
  AppConfig,
  BootstrapPayload,
  EngineTelemetry,
  FfmpegStatus,
  ModelStatus,
  ScenePreset,
  UpdateStatus,
  WorkspaceState,
} from "../types";

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    Boolean((window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__)
  );
}

async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

/** Browser-mode mock workspace so Vite dev & automated visual verification run cleanly outside Tauri. */
const mockWorkspace: WorkspaceState = {
  schemaVersion: 1,
  config: {
    outputWidth: 1920,
    outputHeight: 1080,
    outputFps: 30,
    cameraDeviceId: "synthetic:studio",
    vcamBackend: "auto",
    aiModelTier: "fast",
    autoCheckUpdates: true,
    activePresetId: "preset-executive",
    globalShortcuts: {
      toggleLowerThird: "CommandOrControl+Shift+L",
      toggleVcam: "CommandOrControl+Shift+V",
      presetShortcuts: {},
    },
  },
  presets: [
    {
      id: "preset-executive",
      name: "Executive Studio",
      shortcut: "CommandOrControl+Shift+1",
      transition: { type: "crossfade", durationMs: 350 },
      background: {
        source: { type: "solidColor", color: "#0b1120" },
        fit: "cover",
        blur: 0,
        dim: 0,
      },
      camera: {
        visible: true,
        cutout: { type: "aiPerson", edgeSoftness: 0.35, threshold: 0.5 },
        framing: {
          rect: { x: 0, y: 0, width: 1, height: 1 },
          crop: { top: 0, right: 0, bottom: 0, left: 0 },
          cornerRadius: 0,
          mirror: true,
        },
      },
      overlays: [
        {
          id: "layer-lt-exec",
          name: "Name & Title",
          visible: true,
          opacity: 1,
          rect: { x: 0.04, y: 0.77, width: 0.44, height: 0.16 },
          anchor: "bottomLeft",
          animation: { type: "slideUp", durationMs: 280 },
          kind: {
            type: "lowerThird",
            template: "broadcastBar",
            primaryName: "Alex Rivera",
            subtitleTitle: "Principal Product Architect",
            extraLines: ["Acme Labs · @alexrivera"],
            fontFamily: "sans-serif",
            accentColor: "#38bdf8",
            bgColor: "#0f172ae0",
            textColor: "#f8fafc",
            scale: 1,
          },
        },
        {
          id: "layer-status-exec",
          name: "Live Status",
          visible: true,
          opacity: 0.92,
          rect: { x: 0.75, y: 0.04, width: 0.21, height: 0.06 },
          anchor: "topRight",
          animation: { type: "fade", durationMs: 220 },
          kind: {
            type: "liveWidget",
            widgetType: "statusBanner",
            text: "LIVE · STUDIO",
            dotColor: "#ef4444",
            bgColor: "#0f172ad9",
            textColor: "#f8fafc",
            pulse: true,
          },
        },
      ],
    },
    {
      id: "preset-minimal",
      name: "Glass Call",
      shortcut: "CommandOrControl+Shift+2",
      transition: { type: "crossfade", durationMs: 300 },
      background: {
        source: { type: "solidColor", color: "#111827" },
        fit: "cover",
        blur: 0.15,
        dim: 0.1,
      },
      camera: {
        visible: true,
        cutout: { type: "aiPerson", edgeSoftness: 0.4, threshold: 0.5 },
        framing: {
          rect: { x: 0, y: 0, width: 1, height: 1 },
          crop: { top: 0, right: 0, bottom: 0, left: 0 },
          cornerRadius: 0,
          mirror: true,
        },
      },
      overlays: [
        {
          id: "layer-lt-glass",
          name: "Glass Pill Lower-Third",
          visible: true,
          opacity: 0.96,
          rect: { x: 0.04, y: 0.8, width: 0.38, height: 0.13 },
          anchor: "bottomLeft",
          animation: { type: "fade", durationMs: 240 },
          kind: {
            type: "lowerThird",
            template: "glassPill",
            primaryName: "Alex Rivera",
            subtitleTitle: "Design Review · Q1",
            extraLines: [],
            fontFamily: "sans-serif",
            accentColor: "#a78bfa",
            bgColor: "#1e293bcc",
            textColor: "#f8fafc",
            scale: 1,
          },
        },
        {
          id: "layer-clock-glass",
          name: "Live Clock",
          visible: true,
          opacity: 0.88,
          rect: { x: 0.81, y: 0.04, width: 0.15, height: 0.065 },
          anchor: "topRight",
          animation: { type: "fade", durationMs: 200 },
          kind: {
            type: "liveWidget",
            widgetType: "clock",
            format24h: false,
            showSeconds: false,
            label: "LOCAL",
            accentColor: "#a78bfa",
            bgColor: "#0f172acc",
            textColor: "#f8fafc",
          },
        },
      ],
    },
    {
      id: "preset-pip",
      name: "Corner PiP Briefing",
      shortcut: "CommandOrControl+Shift+3",
      transition: { type: "crossfade", durationMs: 400 },
      background: {
        source: { type: "solidColor", color: "#090d16" },
        fit: "cover",
        blur: 0,
        dim: 0,
      },
      camera: {
        visible: true,
        cutout: { type: "fullFrame" },
        framing: {
          rect: { x: 0.68, y: 0.56, width: 0.28, height: 0.38 },
          crop: { top: 0, right: 0, bottom: 0, left: 0 },
          cornerRadius: 0.18,
          mirror: true,
        },
      },
      overlays: [
        {
          id: "layer-lt-editorial",
          name: "Editorial Title",
          visible: true,
          opacity: 1,
          rect: { x: 0.05, y: 0.76, width: 0.48, height: 0.16 },
          anchor: "bottomLeft",
          animation: { type: "slideLeft", durationMs: 300 },
          kind: {
            type: "lowerThird",
            template: "minimalEditorial",
            primaryName: "Alex Rivera",
            subtitleTitle: "Keynote Walkthrough",
            extraLines: ["Q&A opens at the end"],
            fontFamily: "sans-serif",
            accentColor: "#f59e0b",
            bgColor: "#090d16cc",
            textColor: "#f8fafc",
            scale: 1,
          },
        },
        {
          id: "layer-countdown-pip",
          name: "Session Timer",
          visible: true,
          opacity: 0.95,
          rect: { x: 0.05, y: 0.05, width: 0.21, height: 0.08 },
          anchor: "topLeft",
          animation: { type: "fade", durationMs: 200 },
          kind: {
            type: "liveWidget",
            widgetType: "countdown",
            durationSeconds: 300,
            remainingSeconds: 245,
            running: false,
            label: "STARTING IN",
            accentColor: "#f59e0b",
            bgColor: "#111827d9",
            textColor: "#f8fafc",
          },
        },
      ],
    },
    {
      id: "preset-bold",
      name: "Bold Keynote",
      shortcut: "CommandOrControl+Shift+4",
      transition: { type: "cut" },
      background: {
        source: { type: "solidColor", color: "#171717" },
        fit: "cover",
        blur: 0,
        dim: 0,
      },
      camera: {
        visible: true,
        cutout: { type: "aiPerson", edgeSoftness: 0.35, threshold: 0.5 },
        framing: {
          rect: { x: 0.16, y: 0, width: 0.84, height: 1 },
          crop: { top: 0, right: 0, bottom: 0, left: 0 },
          cornerRadius: 0,
          mirror: true,
        },
      },
      overlays: [
        {
          id: "layer-lt-bold",
          name: "Bold Accent Lower-Third",
          visible: true,
          opacity: 1,
          rect: { x: 0.04, y: 0.75, width: 0.42, height: 0.17 },
          anchor: "bottomLeft",
          animation: { type: "slideUp", durationMs: 250 },
          kind: {
            type: "lowerThird",
            template: "boldAccent",
            primaryName: "Alex Rivera",
            subtitleTitle: "Live Town Hall",
            extraLines: ["stagecam.app"],
            fontFamily: "sans-serif",
            accentColor: "#10b981",
            bgColor: "#09090be6",
            textColor: "#fafafa",
            scale: 1,
          },
        },
      ],
    },
  ],
};

let mockState: WorkspaceState = structuredClone(mockWorkspace);
let mockLive = false;

export const studioBridge = {
  async getBootstrap(): Promise<BootstrapPayload> {
    if (isTauriRuntime()) {
      return tauriInvoke<BootstrapPayload>("get_bootstrap");
    }
    return {
      workspace: structuredClone(mockState),
      previewUrl: "",
      telemetry: {
        vcamLive: mockLive,
        activeSinkName: "OBS Virtual Camera (Demo Preview)",
        activeCameraName: "Synthetic Studio Presenter (Demo)",
        fps: 30,
        frameTimeMs: 6.4,
        outputWidth: mockState.config.outputWidth,
        outputHeight: mockState.config.outputHeight,
        targetFps: mockState.config.outputFps,
      },
      cameras: [
        {
          id: "synthetic:studio",
          name: "Synthetic Studio Presenter (Demo)",
          isSynthetic: true,
        },
        {
          id: "synthetic:greenscreen",
          name: "Synthetic Green Screen Presenter (Demo)",
          isSynthetic: true,
        },
      ],
      sinks: [
        {
          backend: "obsVirtualCam",
          name: "OBS Virtual Camera",
          status: { status: "available" },
        },
        {
          backend: "previewOnly",
          name: "Preview Only (In-App Monitor)",
          status: { status: "previewOnly" },
        },
      ],
      ffmpeg: { available: true, path: "/usr/bin/ffmpeg" },
      models: [
        {
          tier: "fast",
          displayName: "Fast AI Cutout (MediaPipe Selfie)",
          installed: true,
          filePath: "~/.stagecam/models/selfie_segmenter.onnx",
          fileBytes: 1024 * 1024,
          approxSizeMb: 1.0,
        },
        {
          tier: "studio",
          displayName: "Studio Quality Cutout (RobustVideoMatting)",
          installed: false,
          filePath: null,
          fileBytes: null,
          approxSizeMb: 15.0,
        },
      ],
      updateStatus: {
        state: "available",
        currentVersion: "0.1.0",
        version: "0.2.0",
        notes:
          "- Improved RobustVideoMatting hair edge matting\n- Added transparent WebM animated foreground caching",
        pubDate: "2026-12-23T00:00:00Z",
      },
      appVersion: "0.1.0",
    };
  },

  async getTelemetry(): Promise<EngineTelemetry> {
    if (isTauriRuntime()) {
      return tauriInvoke<EngineTelemetry>("get_telemetry");
    }
    return {
      vcamLive: mockLive,
      activeSinkName: "OBS Virtual Camera (Demo Preview)",
      activeCameraName:
        mockState.config.cameraDeviceId === "synthetic:greenscreen"
          ? "Synthetic Green Screen Presenter (Demo)"
          : "Synthetic Studio Presenter (Demo)",
      fps: 30,
      frameTimeMs: 6.2,
      outputWidth: mockState.config.outputWidth,
      outputHeight: mockState.config.outputHeight,
      targetFps: mockState.config.outputFps,
    };
  },

  async setActivePreset(presetId: string): Promise<WorkspaceState> {
    if (isTauriRuntime()) {
      return tauriInvoke<WorkspaceState>("set_active_preset", { presetId });
    }
    mockState = {
      ...mockState,
      config: { ...mockState.config, activePresetId: presetId },
    };
    return structuredClone(mockState);
  },

  async upsertPreset(preset: ScenePreset): Promise<WorkspaceState> {
    if (isTauriRuntime()) {
      return tauriInvoke<WorkspaceState>("upsert_preset", { preset });
    }
    const idx = mockState.presets.findIndex((p) => p.id === preset.id);
    if (idx >= 0) {
      mockState.presets[idx] = structuredClone(preset);
    } else {
      mockState.presets.push(structuredClone(preset));
      mockState.config.activePresetId = preset.id;
    }
    return structuredClone(mockState);
  },

  async deletePreset(presetId: string): Promise<WorkspaceState> {
    if (isTauriRuntime()) {
      return tauriInvoke<WorkspaceState>("delete_preset", { presetId });
    }
    if (mockState.presets.length <= 1) return structuredClone(mockState);
    mockState.presets = mockState.presets.filter((p) => p.id !== presetId);
    if (mockState.config.activePresetId === presetId) {
      mockState.config.activePresetId = mockState.presets[0].id;
    }
    return structuredClone(mockState);
  },

  async updateConfig(config: AppConfig): Promise<[WorkspaceState, string[]]> {
    if (isTauriRuntime()) {
      return tauriInvoke<[WorkspaceState, string[]]>("update_config", { config });
    }
    mockState = { ...mockState, config: structuredClone(config) };
    return [structuredClone(mockState), []];
  },

  async setVcamLive(live: boolean): Promise<EngineTelemetry> {
    if (isTauriRuntime()) {
      return tauriInvoke<EngineTelemetry>("set_vcam_live", { live });
    }
    mockLive = live;
    return this.getTelemetry();
  },

  async setupFfmpeg(): Promise<FfmpegStatus> {
    if (isTauriRuntime()) {
      return tauriInvoke<FfmpegStatus>("setup_ffmpeg");
    }
    return { available: true, path: "/usr/bin/ffmpeg" };
  },

  async downloadAiModel(tier: AiModelTier): Promise<ModelStatus[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<ModelStatus[]>("download_ai_model", { tier });
    }
    return [
      {
        tier: "fast",
        displayName: "Fast AI Cutout (MediaPipe Selfie)",
        installed: true,
        filePath: "~/.stagecam/models/selfie_segmenter.onnx",
        fileBytes: 1024 * 1024,
        approxSizeMb: 1.0,
      },
      {
        tier: "studio",
        displayName: "Studio Quality Cutout (RobustVideoMatting)",
        installed: tier === "studio",
        filePath:
          tier === "studio" ? "~/.stagecam/models/rvm_mobilenetv3_fp32.onnx" : null,
        fileBytes: tier === "studio" ? 15 * 1024 * 1024 : null,
        approxSizeMb: 15.0,
      },
    ];
  },

  async cacheRemoteAsset(url: string): Promise<string> {
    if (isTauriRuntime()) {
      return tauriInvoke<string>("cache_remote_asset", { url });
    }
    return url;
  },

  async pickFile(filters: { name: string; extensions: string[] }[]): Promise<string | null> {
    if (isTauriRuntime()) {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const res = await open({ multiple: false, filters });
      return typeof res === "string" ? res : null;
    }
    return null;
  },

  async exportPresetsZip(includeLargeVideos: boolean): Promise<number | null> {
    if (isTauriRuntime()) {
      const { save } = await import("@tauri-apps/plugin-dialog");
      const outputPath = await save({
        defaultPath: "stagecam-presets.stagecam.zip",
        filters: [{ name: "StageCam Bundle", extensions: ["zip"] }],
      });
      if (!outputPath) return null;
      return tauriInvoke<number>("export_presets_zip", {
        outputPath,
        includeLargeVideos,
      });
    }
    return mockState.presets.length;
  },

  async importPresetsZip(): Promise<WorkspaceState | null> {
    if (isTauriRuntime()) {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const inputPath = await open({
        multiple: false,
        filters: [{ name: "StageCam Bundle", extensions: ["zip"] }],
      });
      if (typeof inputPath !== "string") return null;
      return tauriInvoke<WorkspaceState>("import_presets_zip", { inputPath });
    }
    return structuredClone(mockState);
  },

  async checkForUpdates(): Promise<UpdateStatus> {
    if (isTauriRuntime()) {
      return tauriInvoke<UpdateStatus>("check_for_updates");
    }
    return {
      state: "available",
      currentVersion: "0.1.0",
      version: "0.2.0",
      notes:
        "- Improved RobustVideoMatting hair edge matting\n- Added transparent WebM animated foreground caching",
      pubDate: "2026-12-23T00:00:00Z",
    };
  },

  async downloadAndInstallUpdate(deferIfOnAir: boolean): Promise<UpdateStatus> {
    if (isTauriRuntime()) {
      return tauriInvoke<UpdateStatus>("download_and_install_update", { deferIfOnAir });
    }
    if (deferIfOnAir && mockLive) {
      return {
        state: "readyToRestart",
        version: "0.2.0",
        deferredUntilOffline: true,
      };
    }
    return {
      state: "readyToRestart",
      version: "0.2.0",
      deferredUntilOffline: false,
    };
  },
};
