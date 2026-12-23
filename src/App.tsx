import { useCallback, useEffect, useState } from "react";
import { InspectorPanel } from "./components/InspectorPanel";
import { LeftRail } from "./components/LeftRail";
import { SettingsModal, UpdateModal } from "./components/Modals";
import { StageCanvas } from "./components/StageCanvas";
import { TopBar } from "./components/TopBar";
import { isTauriRuntime, studioBridge } from "./lib/bridge";
import type {
  AiModelTier,
  AppConfig,
  BootstrapPayload,
  OverlayLayer,
  RectNorm,
  ScenePreset,
  SelectedTarget,
  UpdateStatus,
} from "./types";

export default function App() {
  const [boot, setBoot] = useState<BootstrapPayload | null>(null);
  const [selected, setSelected] = useState<SelectedTarget>({ kind: "camera" });
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [updateOpen, setUpdateOpen] = useState(false);
  const [toast, setToast] = useState<string | null>(null);

  const notify = useCallback((msg: string) => {
    setToast(msg);
    window.setTimeout(() => {
      setToast((cur) => (cur === msg ? null : cur));
    }, 3200);
  }, []);

  const reloadBootstrap = useCallback(async () => {
    const data = await studioBridge.getBootstrap();
    setBoot(data);
    return data;
  }, []);

  useEffect(() => {
    void reloadBootstrap().then((data) => {
      if (isTauriRuntime() && data.workspace.config.autoCheckUpdates) {
        void studioBridge.checkForUpdates().then((st) => {
          setBoot((prev) => (prev ? { ...prev, updateStatus: st } : prev));
        });
      }
    });
  }, [reloadBootstrap]);

  // Poll live telemetry (FPS, frame time, ON AIR status)
  useEffect(() => {
    const timer = window.setInterval(() => {
      void studioBridge.getTelemetry().then((telemetry) => {
        setBoot((prev) => (prev ? { ...prev, telemetry } : prev));
      });
    }, 1000);
    return () => window.clearInterval(timer);
  }, []);

  // Listen to native Tauri events (global hotkeys, tray switches, updater progress)
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let cleanups: (() => void)[] = [];
    void (async () => {
      const { listen } = await import("@tauri-apps/api/event");
      const u1 = await listen("stagecam://state-changed", () => {
        void reloadBootstrap();
      });
      const u2 = await listen<UpdateStatus>("stagecam://update-status", (ev) => {
        setBoot((prev) => (prev ? { ...prev, updateStatus: ev.payload } : prev));
      });
      const u3 = await listen("stagecam://check-updates-requested", () => {
        setUpdateOpen(true);
        void studioBridge.checkForUpdates().then((st) => {
          setBoot((prev) => (prev ? { ...prev, updateStatus: st } : prev));
        });
      });
      const u4 = await listen("stagecam://deferred-update-ready", () => {
        setUpdateOpen(true);
        notify("Virtual Camera stopped — your downloaded update is ready to restart.");
      });
      cleanups = [u1, u2, u3, u4];
    })();
    return () => {
      cleanups.forEach((fn) => fn());
    };
  }, [notify, reloadBootstrap]);

  if (!boot) {
    return (
      <div className="flex h-full items-center justify-center bg-[#090d16] text-sm text-slate-400">
        Starting StageCam Studio…
      </div>
    );
  }

  const { workspace, telemetry } = boot;
  const activePreset =
    workspace.presets.find((p) => p.id === workspace.config.activePresetId) ??
    workspace.presets[0];

  const commitPreset = async (next: ScenePreset) => {
    setBoot((prev) => {
      if (!prev) return prev;
      return {
        ...prev,
        workspace: {
          ...prev.workspace,
          presets: prev.workspace.presets.map((p) =>
            p.id === next.id ? next : p,
          ),
        },
      };
    });
    await studioBridge.upsertPreset(next);
  };

  const commitConfig = async (nextCfg: AppConfig) => {
    const [nextWs, warnings] = await studioBridge.updateConfig(nextCfg);
    setBoot((prev) => (prev ? { ...prev, workspace: nextWs } : prev));
    if (warnings.length > 0) {
      notify(warnings[0]);
    }
  };

  const handleAddOverlay = (
    kind:
      | "lowerThird"
      | "logoBug"
      | "animatedGraphic"
      | "clock"
      | "countdown"
      | "statusBanner",
  ) => {
    const id = `layer-${Date.now()}`;
    let layer: OverlayLayer;
    if (kind === "lowerThird") {
      layer = {
        id,
        name: "Name & Title",
        visible: true,
        opacity: 1,
        rect: { x: 0.04, y: 0.77, width: 0.44, height: 0.16 },
        anchor: "bottomLeft",
        animation: { type: "slideUp", durationMs: 280 },
        kind: {
          type: "lowerThird",
          template: "broadcastBar",
          primaryName: "Your Name",
          subtitleTitle: "Your Title",
          extraLines: [],
          fontFamily: "sans-serif",
          accentColor: "#38bdf8",
          bgColor: "#0f172ae0",
          textColor: "#f8fafc",
          scale: 1,
        },
      };
    } else if (kind === "logoBug") {
      layer = {
        id,
        name: "Logo Bug",
        visible: true,
        opacity: 0.75,
        rect: { x: 0.84, y: 0.05, width: 0.12, height: 0.12 },
        anchor: "topRight",
        animation: { type: "fade", durationMs: 200 },
        kind: {
          type: "logoBug",
          asset: { type: "local", path: "" },
          preserveAspect: true,
        },
      };
    } else if (kind === "animatedGraphic") {
      layer = {
        id,
        name: "Animated Graphic",
        visible: true,
        opacity: 0.9,
        rect: { x: 0.04, y: 0.05, width: 0.2, height: 0.2 },
        anchor: "topLeft",
        animation: { type: "fade", durationMs: 200 },
        kind: {
          type: "animatedGraphic",
          asset: { type: "local", path: "" },
          loopPlayback: true,
        },
      };
    } else if (kind === "clock") {
      layer = {
        id,
        name: "Live Clock",
        visible: true,
        opacity: 0.9,
        rect: { x: 0.81, y: 0.04, width: 0.15, height: 0.065 },
        anchor: "topRight",
        animation: { type: "fade", durationMs: 200 },
        kind: {
          type: "liveWidget",
          widgetType: "clock",
          format24h: false,
          showSeconds: false,
          label: "LOCAL",
          accentColor: "#38bdf8",
          bgColor: "#0f172ad9",
          textColor: "#f8fafc",
        },
      };
    } else if (kind === "countdown") {
      layer = {
        id,
        name: "Countdown Timer",
        visible: true,
        opacity: 0.95,
        rect: { x: 0.04, y: 0.05, width: 0.21, height: 0.085 },
        anchor: "topLeft",
        animation: { type: "fade", durationMs: 200 },
        kind: {
          type: "liveWidget",
          widgetType: "countdown",
          durationSeconds: 300,
          remainingSeconds: 300,
          running: false,
          label: "STARTING IN",
          accentColor: "#f59e0b",
          bgColor: "#111827d9",
          textColor: "#f8fafc",
        },
      };
    } else {
      layer = {
        id,
        name: "Status Banner",
        visible: true,
        opacity: 0.92,
        rect: { x: 0.78, y: 0.04, width: 0.18, height: 0.06 },
        anchor: "topRight",
        animation: { type: "fade", durationMs: 200 },
        kind: {
          type: "liveWidget",
          widgetType: "statusBanner",
          text: "ON AIR",
          dotColor: "#ef4444",
          bgColor: "#0f172ad9",
          textColor: "#f8fafc",
          pulse: true,
        },
      };
    }

    void commitPreset({
      ...activePreset,
      overlays: [...activePreset.overlays, layer],
    });
    setSelected({ kind: "overlay", id });
  };

  return (
    <div className="flex h-full flex-col bg-[#090d16] text-slate-100">
      <TopBar
        config={workspace.config}
        telemetry={telemetry}
        cameras={boot.cameras}
        sinks={boot.sinks}
        updateStatus={boot.updateStatus}
        onToggleLive={async () => {
          const next = await studioBridge.setVcamLive(!telemetry.vcamLive);
          setBoot((prev) => (prev ? { ...prev, telemetry: next } : prev));
        }}
        onChangeCamera={(cameraDeviceId) =>
          void commitConfig({ ...workspace.config, cameraDeviceId })
        }
        onChangeOutput={(outputWidth, outputHeight, outputFps) =>
          void commitConfig({
            ...workspace.config,
            outputWidth,
            outputHeight,
            outputFps,
          })
        }
        onOpenSettings={() => setSettingsOpen(true)}
        onOpenUpdateModal={() => setUpdateOpen(true)}
      />

      <main className="flex min-h-0 flex-1 overflow-hidden">
        <LeftRail
          presets={workspace.presets}
          activePreset={activePreset}
          selected={selected}
          onSelectPreset={async (id) => {
            const ws = await studioBridge.setActivePreset(id);
            setBoot((prev) => (prev ? { ...prev, workspace: ws } : prev));
            setSelected({ kind: "camera" });
          }}
          onCreatePreset={async () => {
            const created: ScenePreset = {
              ...structuredClone(activePreset),
              id: `preset-${Date.now()}`,
              name: `Scene ${workspace.presets.length + 1}`,
              shortcut: null,
            };
            const ws = await studioBridge.upsertPreset(created);
            setBoot((prev) => (prev ? { ...prev, workspace: ws } : prev));
          }}
          onDuplicatePreset={async (p) => {
            const dup: ScenePreset = {
              ...structuredClone(p),
              id: `preset-${Date.now()}`,
              name: `${p.name} Copy`,
              shortcut: null,
            };
            const ws = await studioBridge.upsertPreset(dup);
            setBoot((prev) => (prev ? { ...prev, workspace: ws } : prev));
          }}
          onDeletePreset={async (id) => {
            const ws = await studioBridge.deletePreset(id);
            setBoot((prev) => (prev ? { ...prev, workspace: ws } : prev));
          }}
          onExportBundle={async () => {
            const count = await studioBridge.exportPresetsZip(false);
            if (count !== null) {
              notify(`Exported ${count} presets to portable .stagecam.zip`);
            }
          }}
          onImportBundle={async () => {
            const ws = await studioBridge.importPresetsZip();
            if (ws) {
              setBoot((prev) => (prev ? { ...prev, workspace: ws } : prev));
              notify("Imported presets bundle cleanly");
            }
          }}
          onSelectTarget={setSelected}
          onToggleCameraVisible={() =>
            void commitPreset({
              ...activePreset,
              camera: {
                ...activePreset.camera,
                visible: !activePreset.camera.visible,
              },
            })
          }
          onToggleOverlayVisible={(id) =>
            void commitPreset({
              ...activePreset,
              overlays: activePreset.overlays.map((o) =>
                o.id === id ? { ...o, visible: !o.visible } : o,
              ),
            })
          }
          onMoveOverlay={(id, dir) => {
            const list = [...activePreset.overlays];
            const idx = list.findIndex((o) => o.id === id);
            if (idx < 0) return;
            const targetIdx = dir === "up" ? idx + 1 : idx - 1;
            if (targetIdx < 0 || targetIdx >= list.length) return;
            [list[idx], list[targetIdx]] = [list[targetIdx], list[idx]];
            void commitPreset({ ...activePreset, overlays: list });
          }}
          onDeleteOverlay={(id) => {
            void commitPreset({
              ...activePreset,
              overlays: activePreset.overlays.filter((o) => o.id !== id),
            });
            if (selected.kind === "overlay" && selected.id === id) {
              setSelected({ kind: "camera" });
            }
          }}
          onAddOverlay={handleAddOverlay}
        />

        <StageCanvas
          preset={activePreset}
          previewUrl={boot.previewUrl}
          selected={selected}
          onSelect={setSelected}
          onUpdateCameraRect={(rect: RectNorm) =>
            void commitPreset({
              ...activePreset,
              camera: {
                ...activePreset.camera,
                framing: { ...activePreset.camera.framing, rect },
              },
            })
          }
          onUpdateOverlayRect={(id: string, rect: RectNorm) =>
            void commitPreset({
              ...activePreset,
              overlays: activePreset.overlays.map((o) =>
                o.id === id ? { ...o, anchor: "free", rect } : o,
              ),
            })
          }
        />

        <InspectorPanel
          preset={activePreset}
          selected={selected}
          onUpdatePreset={(next) => void commitPreset(next)}
          onNotify={notify}
        />
      </main>

      <SettingsModal
        open={settingsOpen}
        config={workspace.config}
        sinks={boot.sinks}
        ffmpeg={boot.ffmpeg}
        models={boot.models}
        appVersion={boot.appVersion}
        updateStatus={boot.updateStatus}
        onClose={() => setSettingsOpen(false)}
        onSaveConfig={(next) => void commitConfig(next)}
        onSetupFfmpeg={async () => {
          notify("Setting up FFmpeg…");
          const ffmpeg = await studioBridge.setupFfmpeg();
          setBoot((prev) => (prev ? { ...prev, ffmpeg } : prev));
          notify("FFmpeg is ready");
        }}
        onDownloadModel={async (tier: AiModelTier) => {
          notify(`Downloading ${tier} AI cutout model…`);
          const models = await studioBridge.downloadAiModel(tier);
          setBoot((prev) => (prev ? { ...prev, models } : prev));
          notify(`Downloaded ${tier} AI cutout model`);
        }}
        onCheckUpdates={async () => {
          const updateStatus = await studioBridge.checkForUpdates();
          setBoot((prev) => (prev ? { ...prev, updateStatus } : prev));
        }}
        onOpenUpdateModal={() => setUpdateOpen(true)}
      />

      <UpdateModal
        open={updateOpen}
        updateStatus={boot.updateStatus}
        vcamLive={telemetry.vcamLive}
        onClose={() => setUpdateOpen(false)}
        onInstallNow={async () => {
          const st = await studioBridge.downloadAndInstallUpdate(false);
          setBoot((prev) => (prev ? { ...prev, updateStatus: st } : prev));
          notify("Update installed — restarting StageCam");
        }}
        onInstallAfterOffline={async () => {
          const st = await studioBridge.downloadAndInstallUpdate(true);
          setBoot((prev) => (prev ? { ...prev, updateStatus: st } : prev));
          notify("Update downloaded; will restart once Virtual Camera stops");
        }}
      />

      {toast && (
        <div className="fixed bottom-4 left-1/2 z-50 -translate-x-1/2 rounded-full border border-sky-500/40 bg-slate-900/95 px-4 py-2 text-xs font-medium text-sky-200 shadow-xl">
          {toast}
        </div>
      )}
    </div>
  );
}
