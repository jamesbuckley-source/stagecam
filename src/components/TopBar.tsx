import {
  ArrowUpCircle,
  Camera,
  Radio,
  Settings,
  SlidersHorizontal,
  Video,
} from "lucide-react";
import type {
  AppConfig,
  CameraDeviceInfo,
  EngineTelemetry,
  SinkDiagnostic,
  UpdateStatus,
} from "../types";

interface TopBarProps {
  config: AppConfig;
  telemetry: EngineTelemetry;
  cameras: CameraDeviceInfo[];
  sinks: SinkDiagnostic[];
  updateStatus: UpdateStatus;
  onToggleLive: () => void;
  onChangeCamera: (deviceId: string) => void;
  onChangeOutput: (width: number, height: number, fps: number) => void;
  onOpenSettings: () => void;
  onOpenUpdateModal: () => void;
}

export function TopBar({
  config,
  telemetry,
  cameras,
  sinks,
  updateStatus,
  onToggleLive,
  onChangeCamera,
  onChangeOutput,
  onOpenSettings,
  onOpenUpdateModal,
}: TopBarProps) {
  const primarySink = sinks[0];
  const driverReady = primarySink?.status.status === "available";
  const updateAvailable =
    updateStatus.state === "available" ||
    updateStatus.state === "readyToRestart" ||
    updateStatus.state === "downloading";

  return (
    <header className="flex h-14 shrink-0 items-center justify-between border-b border-slate-800/80 bg-[#0d1322] px-4">
      <div className="flex items-center gap-3">
        <div className="flex items-center gap-2.5">
          <div className="relative flex h-8 w-8 items-center justify-center rounded-lg bg-gradient-to-br from-sky-500/25 to-indigo-500/25 ring-1 ring-sky-400/40">
            <Video className="h-4 w-4 text-sky-400" />
            <span
              className={`absolute -right-0.5 -top-0.5 h-2.5 w-2.5 rounded-full ring-2 ring-[#0d1322] ${
                telemetry.vcamLive ? "animate-pulse bg-red-500" : "bg-slate-600"
              }`}
            />
          </div>
          <div>
            <h1 className="text-sm font-semibold tracking-tight text-slate-100">
              StageCam
            </h1>
            <p className="text-[11px] text-slate-400">Virtual Camera Studio</p>
          </div>
        </div>

        <div className="mx-2 h-6 w-px bg-slate-800" />

        <div className="flex items-center gap-2">
          <Camera className="h-3.5 w-3.5 text-slate-400" />
          <select
            aria-label="Webcam Input"
            value={config.cameraDeviceId ?? "synthetic:studio"}
            onChange={(e) => onChangeCamera(e.target.value)}
            className="max-w-[210px] truncate rounded-md border border-slate-700/80 bg-slate-900/90 px-2.5 py-1 text-xs text-slate-200 focus:border-sky-500 focus:outline-none"
          >
            {cameras.map((cam) => (
              <option key={cam.id} value={cam.id}>
                {cam.name}
              </option>
            ))}
          </select>
        </div>

        <div className="hidden items-center gap-1.5 rounded-md border border-slate-800 bg-slate-900/60 px-2 py-1 text-xs text-slate-300 md:flex">
          <SlidersHorizontal className="h-3 w-3 text-slate-400" />
          <select
            aria-label="Output Resolution"
            value={`${config.outputWidth}x${config.outputHeight}`}
            onChange={(e) => {
              const [w, h] = e.target.value.split("x").map(Number);
              onChangeOutput(w, h, config.outputFps);
            }}
            className="bg-transparent text-xs text-slate-200 focus:outline-none"
          >
            <option value="1920x1080" className="bg-slate-900">
              1080p
            </option>
            <option value="1280x720" className="bg-slate-900">
              720p
            </option>
          </select>
          <span className="text-slate-600">@</span>
          <select
            aria-label="Output Frame Rate"
            value={config.outputFps}
            onChange={(e) =>
              onChangeOutput(
                config.outputWidth,
                config.outputHeight,
                Number(e.target.value),
              )
            }
            className="bg-transparent text-xs text-slate-200 focus:outline-none"
          >
            <option value={24} className="bg-slate-900">
              24 fps
            </option>
            <option value={30} className="bg-slate-900">
              30 fps
            </option>
            <option value={60} className="bg-slate-900">
              60 fps
            </option>
          </select>
        </div>
      </div>

      <div className="flex items-center gap-2.5">
        <div className="hidden items-center gap-2 rounded-md border border-slate-800/90 bg-slate-950/60 px-2.5 py-1 text-[11px] text-slate-400 lg:flex">
          <span
            className={`h-2 w-2 rounded-full ${
              driverReady ? "bg-emerald-400" : "bg-amber-400"
            }`}
          />
          <span className="max-w-[160px] truncate">{telemetry.activeSinkName}</span>
          <span className="text-slate-600">|</span>
          <span className="font-mono text-slate-300">
            {telemetry.fps.toFixed(0)} fps · {telemetry.frameTimeMs.toFixed(1)}ms
          </span>
        </div>

        {updateAvailable && (
          <button
            type="button"
            onClick={onOpenUpdateModal}
            className="flex items-center gap-1.5 rounded-full border border-sky-500/40 bg-sky-500/15 px-2.5 py-1 text-xs font-medium text-sky-300 transition hover:bg-sky-500/25"
          >
            <ArrowUpCircle className="h-3.5 w-3.5" />
            <span>
              {updateStatus.state === "readyToRestart"
                ? "Restart to Update"
                : `Update v${updateStatus.version}`}
            </span>
          </button>
        )}

        <button
          type="button"
          onClick={onToggleLive}
          className={`flex items-center gap-2 rounded-full px-3.5 py-1.5 text-xs font-semibold tracking-wide transition ${
            telemetry.vcamLive
              ? "bg-red-500 text-white shadow-lg shadow-red-500/25 hover:bg-red-400"
              : "bg-sky-500 text-slate-950 hover:bg-sky-400"
          }`}
        >
          <Radio
            className={`h-3.5 w-3.5 ${telemetry.vcamLive ? "animate-pulse" : ""}`}
          />
          <span>{telemetry.vcamLive ? "ON AIR · STOP" : "START VIRTUAL CAM"}</span>
        </button>

        <button
          type="button"
          aria-label="Open Studio Settings"
          onClick={onOpenSettings}
          className="rounded-lg border border-slate-800 bg-slate-900/80 p-2 text-slate-300 transition hover:border-slate-700 hover:text-white"
        >
          <Settings className="h-4 w-4" />
        </button>
      </div>
    </header>
  );
}
