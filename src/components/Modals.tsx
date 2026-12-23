import {
  AlertTriangle,
  ArrowUpCircle,
  CheckCircle2,
  Download,
  RefreshCw,
  X,
} from "lucide-react";
import type {
  AiModelTier,
  AppConfig,
  FfmpegStatus,
  ModelStatus,
  SinkDiagnostic,
  UpdateStatus,
} from "../types";

export function SettingsModal({
  open,
  config,
  sinks,
  ffmpeg,
  models,
  appVersion,
  updateStatus,
  onClose,
  onSaveConfig,
  onSetupFfmpeg,
  onDownloadModel,
  onCheckUpdates,
  onOpenUpdateModal,
}: {
  open: boolean;
  config: AppConfig;
  sinks: SinkDiagnostic[];
  ffmpeg: FfmpegStatus;
  models: ModelStatus[];
  appVersion: string;
  updateStatus: UpdateStatus;
  onClose: () => void;
  onSaveConfig: (next: AppConfig) => void;
  onSetupFfmpeg: () => void;
  onDownloadModel: (tier: AiModelTier) => void;
  onCheckUpdates: () => void;
  onOpenUpdateModal: () => void;
}) {
  if (!open) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm">
      <div className="flex max-h-[86vh] w-full max-w-2xl flex-col overflow-hidden rounded-2xl border border-slate-800 bg-[#0d1322] shadow-2xl">
        <div className="flex items-center justify-between border-b border-slate-800 px-5 py-3.5">
          <div>
            <h2 className="text-sm font-semibold text-white">Studio Settings</h2>
            <p className="text-xs text-slate-400">
              Virtual camera drivers, AI models, hotkeys, and GitHub auto-updates
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg p-1.5 text-slate-400 hover:bg-slate-800 hover:text-white"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 space-y-5 overflow-y-auto p-5 text-xs">
          {/* Virtual Camera Diagnostics */}
          <section className="space-y-2">
            <h3 className="text-[11px] font-semibold uppercase tracking-wider text-sky-400">
              Virtual Camera Driver Status
            </h3>
            <div className="space-y-2">
              {sinks.map((s) => (
                <div
                  key={s.name}
                  className="rounded-lg border border-slate-800 bg-slate-900/60 p-3"
                >
                  <div className="flex items-center justify-between">
                    <span className="font-medium text-slate-100">{s.name}</span>
                    <span
                      className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                        s.status.status === "available"
                          ? "bg-emerald-500/20 text-emerald-300"
                          : s.status.status === "previewOnly"
                            ? "bg-slate-700 text-slate-300"
                            : "bg-amber-500/20 text-amber-300"
                      }`}
                    >
                      {s.status.status === "available"
                        ? "Ready"
                        : s.status.status === "previewOnly"
                          ? "Fallback"
                          : "Setup Needed"}
                    </span>
                  </div>
                  {s.status.status === "driverNotInstalled" && (
                    <p className="mt-1.5 text-[11px] text-slate-400">
                      {s.status.instructions}
                    </p>
                  )}
                </div>
              ))}
            </div>
          </section>

          {/* FFmpeg & AI Models */}
          <section className="space-y-2.5">
            <h3 className="text-[11px] font-semibold uppercase tracking-wider text-sky-400">
              Media Engine & On-Device AI Cutout Models
            </h3>
            <div className="flex items-center justify-between rounded-lg border border-slate-800 bg-slate-900/60 p-3">
              <div>
                <div className="font-medium text-slate-100">
                  FFmpeg Video Engine
                </div>
                <div className="text-[11px] text-slate-400">
                  {ffmpeg.available
                    ? `Detected: ${ffmpeg.path}`
                    : "Required for streaming long MP4/MOV/WebM backgrounds"}
                </div>
              </div>
              {ffmpeg.available ? (
                <CheckCircle2 className="h-4 w-4 text-emerald-400" />
              ) : (
                <button
                  type="button"
                  onClick={onSetupFfmpeg}
                  className="flex items-center gap-1.5 rounded-md bg-sky-500 px-3 py-1.5 font-semibold text-slate-950 hover:bg-sky-400"
                >
                  <Download className="h-3.5 w-3.5" /> Auto-Install
                </button>
              )}
            </div>

            {models.map((m) => (
              <div
                key={m.tier}
                className="flex items-center justify-between rounded-lg border border-slate-800 bg-slate-900/60 p-3"
              >
                <div>
                  <div className="flex items-center gap-2 font-medium text-slate-100">
                    <span>{m.displayName}</span>
                    <span className="rounded bg-slate-800 px-1.5 py-0.5 text-[10px] text-slate-400">
                      ~{m.approxSizeMb} MB
                    </span>
                  </div>
                  <div className="text-[11px] text-slate-400">
                    {m.installed ? "Downloaded & ready offline" : "Auto-downloads on first use"}
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() => onSaveConfig({ ...config, aiModelTier: m.tier })}
                    className={`rounded-md px-2.5 py-1 text-[11px] font-medium ${
                      config.aiModelTier === m.tier
                        ? "bg-sky-500/20 text-sky-300 ring-1 ring-sky-400/50"
                        : "bg-slate-800 text-slate-300 hover:bg-slate-700"
                    }`}
                  >
                    {config.aiModelTier === m.tier ? "Active" : "Use"}
                  </button>
                  {!m.installed && (
                    <button
                      type="button"
                      onClick={() => onDownloadModel(m.tier)}
                      className="flex items-center gap-1 rounded-md border border-slate-700 bg-slate-800 px-2.5 py-1 text-[11px] text-slate-200 hover:bg-slate-700"
                    >
                      <Download className="h-3 w-3" /> Download
                    </button>
                  )}
                </div>
              </div>
            ))}
          </section>

          {/* Global Shortcuts */}
          <section className="space-y-2">
            <h3 className="text-[11px] font-semibold uppercase tracking-wider text-sky-400">
              Global Keyboard Shortcuts
            </h3>
            <div className="grid grid-cols-2 gap-2.5">
              <label className="block rounded-lg border border-slate-800 bg-slate-900/50 p-2.5">
                <span className="text-[11px] text-slate-400">
                  Toggle Lower-Third
                </span>
                <input
                  type="text"
                  value={config.globalShortcuts.toggleLowerThird}
                  onChange={(e) =>
                    onSaveConfig({
                      ...config,
                      globalShortcuts: {
                        ...config.globalShortcuts,
                        toggleLowerThird: e.target.value,
                      },
                    })
                  }
                  className="mt-1 w-full rounded border border-slate-700 bg-slate-950 px-2 py-1 font-mono text-[11px] text-slate-200"
                />
              </label>
              <label className="block rounded-lg border border-slate-800 bg-slate-900/50 p-2.5">
                <span className="text-[11px] text-slate-400">
                  Start / Stop Virtual Camera
                </span>
                <input
                  type="text"
                  value={config.globalShortcuts.toggleVcam}
                  onChange={(e) =>
                    onSaveConfig({
                      ...config,
                      globalShortcuts: {
                        ...config.globalShortcuts,
                        toggleVcam: e.target.value,
                      },
                    })
                  }
                  className="mt-1 w-full rounded border border-slate-700 bg-slate-950 px-2 py-1 font-mono text-[11px] text-slate-200"
                />
              </label>
            </div>
          </section>

          {/* GitHub Auto-Updates */}
          <section className="space-y-2.5">
            <h3 className="text-[11px] font-semibold uppercase tracking-wider text-sky-400">
              GitHub Releases Auto-Update
            </h3>
            <div className="flex items-center justify-between rounded-lg border border-slate-800 bg-slate-900/60 p-3">
              <div>
                <div className="font-medium text-slate-100">
                  StageCam v{appVersion}
                </div>
                <div className="text-[11px] text-slate-400">
                  {updateStatus.state === "available"
                    ? `Version v${updateStatus.version} is available on GitHub Releases.`
                    : updateStatus.state === "upToDate"
                      ? "You are on the latest version."
                      : updateStatus.state === "notConfigured"
                        ? updateStatus.reason
                        : "Checks signed GitHub Releases manifests automatically."}
                </div>
              </div>
              <div className="flex items-center gap-2">
                {updateStatus.state === "available" && (
                  <button
                    type="button"
                    onClick={() => {
                      onClose();
                      onOpenUpdateModal();
                    }}
                    className="rounded-md bg-sky-500 px-3 py-1.5 font-semibold text-slate-950 hover:bg-sky-400"
                  >
                    Install v{updateStatus.version}
                  </button>
                )}
                <button
                  type="button"
                  onClick={onCheckUpdates}
                  className="flex items-center gap-1.5 rounded-md border border-slate-700 bg-slate-800 px-3 py-1.5 text-slate-200 hover:bg-slate-700"
                >
                  <RefreshCw className="h-3.5 w-3.5" /> Check Now
                </button>
              </div>
            </div>
            <label className="flex items-center justify-between text-slate-300">
              <span>Automatically check GitHub Releases on launch</span>
              <input
                type="checkbox"
                checked={config.autoCheckUpdates}
                onChange={(e) =>
                  onSaveConfig({
                    ...config,
                    autoCheckUpdates: e.target.checked,
                  })
                }
                className="h-4 w-4 accent-sky-500"
              />
            </label>
          </section>
        </div>
      </div>
    </div>
  );
}

export function UpdateModal({
  open,
  updateStatus,
  vcamLive,
  onClose,
  onInstallNow,
  onInstallAfterOffline,
}: {
  open: boolean;
  updateStatus: UpdateStatus;
  vcamLive: boolean;
  onClose: () => void;
  onInstallNow: () => void;
  onInstallAfterOffline: () => void;
}) {
  if (!open) return null;

  const pct =
    updateStatus.state === "downloading" && updateStatus.totalBytes
      ? Math.round((updateStatus.downloadedBytes / updateStatus.totalBytes) * 100)
      : null;

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Software Update"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm"
    >
      <div className="w-full max-w-md rounded-2xl border border-slate-800 bg-[#0d1322] p-5 shadow-2xl">
        <div className="mb-3 flex items-start justify-between">
          <div className="flex items-center gap-2.5">
            <ArrowUpCircle className="h-5 w-5 text-sky-400" />
            <div>
              <h2 className="text-sm font-semibold text-white">
                {updateStatus.state === "available"
                  ? `StageCam v${updateStatus.version} Available`
                  : updateStatus.state === "readyToRestart"
                    ? `Update v${updateStatus.version} Ready`
                    : "Software Update"}
              </h2>
              {updateStatus.state === "available" && (
                <p className="text-[11px] text-slate-400">
                  Current: v{updateStatus.currentVersion} → New: v
                  {updateStatus.version}
                </p>
              )}
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-white"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {updateStatus.state === "available" && updateStatus.notes && (
          <pre className="mb-4 max-h-40 overflow-y-auto whitespace-pre-wrap rounded-lg border border-slate-800 bg-slate-950/70 p-3 font-sans text-xs text-slate-300">
            {updateStatus.notes}
          </pre>
        )}

        {updateStatus.state === "downloading" && (
          <div className="mb-4 space-y-1.5">
            <div className="flex justify-between text-xs text-slate-300">
              <span>Downloading verified GitHub release…</span>
              <span>{pct !== null ? `${pct}%` : "..."}</span>
            </div>
            <div className="h-2 w-full overflow-hidden rounded-full bg-slate-800">
              <div
                className="h-full bg-sky-500 transition-all"
                style={{ width: `${pct ?? 40}%` }}
              />
            </div>
          </div>
        )}

        {vcamLive && updateStatus.state === "available" && (
          <div className="mb-4 flex items-start gap-2 rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-xs text-amber-200">
            <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
            <span>
              Your Virtual Camera is currently <strong>ON AIR</strong>. Installing
              now will briefly restart StageCam and interrupt your active Zoom
              video feed.
            </span>
          </div>
        )}

        {updateStatus.state === "readyToRestart" &&
          updateStatus.deferredUntilOffline && (
            <p className="mb-4 text-xs text-emerald-300">
              Update downloaded and verified. StageCam will prompt to restart as
              soon as you stop the Virtual Camera.
            </p>
          )}

        <div className="flex flex-wrap justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg border border-slate-700 px-3 py-1.5 text-xs text-slate-300 hover:bg-slate-800"
          >
            Later
          </button>
          {vcamLive && updateStatus.state === "available" && (
            <button
              type="button"
              onClick={onInstallAfterOffline}
              className="rounded-lg border border-sky-500/50 bg-sky-500/15 px-3 py-1.5 text-xs font-semibold text-sky-300 hover:bg-sky-500/25"
            >
              Download &amp; Install After Call
            </button>
          )}
          {(updateStatus.state === "available" ||
            updateStatus.state === "readyToRestart") && (
            <button
              type="button"
              onClick={onInstallNow}
              className="rounded-lg bg-sky-500 px-3.5 py-1.5 text-xs font-semibold text-slate-950 hover:bg-sky-400"
            >
              {vcamLive ? "Stop Camera & Update Now" : "Download & Restart"}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
