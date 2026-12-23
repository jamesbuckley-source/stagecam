import React, { useEffect, useRef, useState } from "react";
import { snapRectOnStage } from "../lib/layout";
import type {
  LowerThirdConfig,
  OverlayLayer,
  RectNorm,
  ScenePreset,
  SelectedTarget,
} from "../types";

interface StageCanvasProps {
  preset: ScenePreset;
  previewUrl: string;
  selected: SelectedTarget;
  onSelect: (target: SelectedTarget) => void;
  onUpdateCameraRect: (rect: RectNorm) => void;
  onUpdateOverlayRect: (overlayId: string, rect: RectNorm) => void;
}

type DragMode =
  | {
      kind: "move" | "resize";
      target: { type: "camera" } | { type: "overlay"; id: string };
      startClientX: number;
      startClientY: number;
      initialRect: RectNorm;
    }
  | null;

export function StageCanvas({
  preset,
  previewUrl,
  selected,
  onSelect,
  onUpdateCameraRect,
  onUpdateOverlayRect,
}: StageCanvasProps) {
  const stageRef = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<DragMode>(null);
  const [guides, setGuides] = useState<{ vertical: number[]; horizontal: number[] }>({
    vertical: [],
    horizontal: [],
  });
  const [frameSrc, setFrameSrc] = useState<string>("");

  // Poll authenticated localhost JPEG snapshot when running inside Tauri
  useEffect(() => {
    if (!previewUrl) return;
    let cancelled = false;
    const interval = window.setInterval(() => {
      if (!cancelled) {
        setFrameSrc(`${previewUrl}&ts=${Date.now()}`);
      }
    }, 66);
    return () => {
      cancelled = true;
      window.clearInterval(interval);
    };
  }, [previewUrl]);

  useEffect(() => {
    if (!drag) return;
    const handleMove = (e: PointerEvent) => {
      const box = stageRef.current?.getBoundingClientRect();
      if (!box || box.width <= 0 || box.height <= 0) return;

      const dx = (e.clientX - drag.startClientX) / box.width;
      const dy = (e.clientY - drag.startClientY) / box.height;

      let next: RectNorm;
      if (drag.kind === "move") {
        const res = snapRectOnStage({
          ...drag.initialRect,
          x: drag.initialRect.x + dx,
          y: drag.initialRect.y + dy,
        });
        next = res.snapped;
        setGuides({ vertical: res.vertical, horizontal: res.horizontal });
      } else {
        next = {
          ...drag.initialRect,
          width: Math.max(0.06, Math.min(1, drag.initialRect.width + dx)),
          height: Math.max(0.04, Math.min(1, drag.initialRect.height + dy)),
        };
        setGuides({ vertical: [], horizontal: [] });
      }

      if (drag.target.type === "camera") {
        onUpdateCameraRect(next);
      } else {
        onUpdateOverlayRect(drag.target.id, next);
      }
    };

    const handleUp = () => {
      setDrag(null);
      setGuides({ vertical: [], horizontal: [] });
    };

    window.addEventListener("pointermove", handleMove);
    window.addEventListener("pointerup", handleUp);
    return () => {
      window.removeEventListener("pointermove", handleMove);
      window.removeEventListener("pointerup", handleUp);
    };
  }, [drag, onUpdateCameraRect, onUpdateOverlayRect]);

  const startDrag = (
    e: React.PointerEvent,
    kind: "move" | "resize",
    target: { type: "camera" } | { type: "overlay"; id: string },
    initialRect: RectNorm,
  ) => {
    e.stopPropagation();
    if (target.type === "camera") {
      onSelect({ kind: "camera" });
    } else {
      onSelect({ kind: "overlay", id: target.id });
    }
    setDrag({
      kind,
      target,
      startClientX: e.clientX,
      startClientY: e.clientY,
      initialRect,
    });
  };

  const bgColor =
    preset.background.source.type === "solidColor"
      ? preset.background.source.color
      : "#0b1120";

  return (
    <div className="flex flex-1 flex-col items-center justify-center bg-[#060911] p-5">
      <div className="mb-2.5 flex w-full max-w-4xl items-center justify-between text-xs text-slate-400">
        <div className="flex items-center gap-2">
          <span className="font-medium text-slate-200">{preset.name}</span>
          <span className="rounded bg-slate-800/80 px-1.5 py-0.5 text-[10px] uppercase tracking-wider text-slate-400">
            {preset.transition.type === "cut"
              ? "Cut"
              : `Crossfade ${preset.transition.durationMs}ms`}
          </span>
        </div>
        <span>Drag layers to reposition · Corner handles resize · Snaps to safe margins</span>
      </div>

      <div
        ref={stageRef}
        onClick={() => onSelect({ kind: "background" })}
        className="relative aspect-video w-full max-w-4xl select-none overflow-hidden rounded-xl border border-slate-800 shadow-2xl shadow-black/70 ring-1 ring-white/5"
        style={{ backgroundColor: bgColor }}
      >
        {/* Live Rust preview image when running inside Tauri */}
        {frameSrc ? (
          <img
            src={frameSrc}
            alt="Live StageCam Output"
            draggable={false}
            className="pointer-events-none h-full w-full object-cover"
          />
        ) : (
          /* High-fidelity client preview for browser dev / visual testing */
          <BrowserStageReplica preset={preset} />
        )}

        {/* Magnetic safe-margin & center alignment guides */}
        {guides.vertical.map((gx, i) => (
          <div
            key={`v-${i}`}
            className="pointer-events-none absolute bottom-0 top-0 w-px bg-sky-400/80"
            style={{ left: `${gx * 100}%` }}
          />
        ))}
        {guides.horizontal.map((gy, i) => (
          <div
            key={`h-${i}`}
            className="pointer-events-none absolute left-0 right-0 h-px bg-sky-400/80"
            style={{ top: `${gy * 100}%` }}
          />
        ))}

        {/* Interactive Camera Framing bounding box */}
        {preset.camera.visible && (
          <div
            onPointerDown={(e) =>
              startDrag(e, "move", { type: "camera" }, preset.camera.framing.rect)
            }
            className={`absolute cursor-move transition-colors ${
              selected.kind === "camera"
                ? "ring-2 ring-sky-400"
                : "hover:ring-1 hover:ring-sky-400/50"
            }`}
            style={{
              left: `${preset.camera.framing.rect.x * 100}%`,
              top: `${preset.camera.framing.rect.y * 100}%`,
              width: `${preset.camera.framing.rect.width * 100}%`,
              height: `${preset.camera.framing.rect.height * 100}%`,
              borderRadius: `${preset.camera.framing.cornerRadius * 100}%`,
            }}
          >
            {selected.kind === "camera" && (
              <>
                <span className="pointer-events-none absolute left-1.5 top-1.5 rounded bg-sky-500 px-1.5 py-0.5 text-[10px] font-semibold text-slate-950">
                  Camera ({preset.camera.cutout.type})
                </span>
                <div
                  onPointerDown={(e) =>
                    startDrag(e, "resize", { type: "camera" }, preset.camera.framing.rect)
                  }
                  className="absolute -bottom-1.5 -right-1.5 h-3.5 w-3.5 cursor-nwse-resize rounded-sm border border-slate-950 bg-sky-400"
                />
              </>
            )}
          </div>
        )}

        {/* Interactive Foreground Overlay bounding boxes */}
        {preset.overlays
          .filter((o) => o.visible)
          .map((overlay) => {
            const isSelected =
              selected.kind === "overlay" && selected.id === overlay.id;
            return (
              <div
                key={overlay.id}
                onPointerDown={(e) =>
                  startDrag(
                    e,
                    "move",
                    { type: "overlay", id: overlay.id },
                    overlay.rect,
                  )
                }
                className={`absolute cursor-move ${
                  isSelected
                    ? "ring-2 ring-amber-400"
                    : "hover:ring-1 hover:ring-amber-300/60"
                }`}
                style={{
                  left: `${overlay.rect.x * 100}%`,
                  top: `${overlay.rect.y * 100}%`,
                  width: `${overlay.rect.width * 100}%`,
                  height: `${overlay.rect.height * 100}%`,
                }}
              >
                {isSelected && (
                  <>
                    <span className="pointer-events-none absolute -top-5 left-0 rounded bg-amber-400 px-1.5 py-0.5 text-[10px] font-semibold text-slate-950">
                      {overlay.name} · {Math.round(overlay.opacity * 100)}%
                    </span>
                    <div
                      onPointerDown={(e) =>
                        startDrag(
                          e,
                          "resize",
                          { type: "overlay", id: overlay.id },
                          overlay.rect,
                        )
                      }
                      className="absolute -bottom-1.5 -right-1.5 h-3.5 w-3.5 cursor-nwse-resize rounded-sm border border-slate-950 bg-amber-400"
                    />
                  </>
                )}
              </div>
            );
          })}
      </div>
    </div>
  );
}

/** High-fidelity visual preview rendered in pure browser dev mode (outside native Tauri). */
function BrowserStageReplica({ preset }: { preset: ScenePreset }) {
  const { background, camera, overlays } = preset;
  const bgStyle: React.CSSProperties = {
    filter: `blur(${background.blur * 14}px) brightness(${1 - background.dim * 0.75})`,
  };

  return (
    <div className="pointer-events-none relative h-full w-full overflow-hidden">
      {/* Background visual */}
      <div
        className="absolute inset-0"
        style={{
          ...bgStyle,
          background:
            background.source.type === "solidColor"
              ? `radial-gradient(circle at 70% 25%, ${background.source.color}dd, #04070f)`
              : "linear-gradient(135deg, #0f172a 0%, #1e1b4b 55%, #0c4a6e 100%)",
        }}
      >
        {background.source.type === "video" && (
          <div className="absolute right-3 bottom-3 rounded bg-black/50 px-2 py-0.5 font-mono text-[10px] text-sky-300">
            VIDEO · {background.source.endBehavior.type}
          </div>
        )}
      </div>

      {/* Presenter camera layer */}
      {camera.visible && (
        <div
          className="absolute overflow-hidden"
          style={{
            left: `${camera.framing.rect.x * 100}%`,
            top: `${camera.framing.rect.y * 100}%`,
            width: `${camera.framing.rect.width * 100}%`,
            height: `${camera.framing.rect.height * 100}%`,
            borderRadius: `${camera.framing.cornerRadius * 100}%`,
            background:
              camera.cutout.type === "fullFrame"
                ? "radial-gradient(circle at 50% 35%, #334155, #1e293b 70%)"
                : "transparent",
          }}
        >
          <svg
            viewBox="0 0 400 225"
            className="h-full w-full"
            style={{ transform: camera.framing.mirror ? "scaleX(-1)" : undefined }}
          >
            <ellipse cx="200" cy="78" rx="34" ry="38" fill="#deb092" />
            <rect x="186" y="106" width="28" height="26" rx="10" fill="#d3a081" />
            <ellipse cx="200" cy="208" rx="98" ry="86" fill="#23324d" />
          </svg>
        </div>
      )}

      {/* Overlays */}
      {overlays
        .filter((o) => o.visible)
        .map((overlay) => (
          <ReplicaOverlay key={overlay.id} overlay={overlay} />
        ))}
    </div>
  );
}

function ReplicaOverlay({ overlay }: { overlay: OverlayLayer }) {
  const style: React.CSSProperties = {
    left: `${overlay.rect.x * 100}%`,
    top: `${overlay.rect.y * 100}%`,
    width: `${overlay.rect.width * 100}%`,
    height: `${overlay.rect.height * 100}%`,
    opacity: overlay.opacity,
  };

  if (overlay.kind.type === "lowerThird") {
    return (
      <div className="absolute flex items-center" style={style}>
        <LowerThirdPreview cfg={overlay.kind} />
      </div>
    );
  }

  if (overlay.kind.type === "liveWidget") {
    const w = overlay.kind;
    if (w.widgetType === "statusBanner") {
      return (
        <div
          className="absolute flex items-center gap-2 rounded-full border border-white/15 px-3 text-xs font-bold tracking-wider"
          style={{ ...style, backgroundColor: w.bgColor, color: w.textColor }}
        >
          <span
            className={`h-2.5 w-2.5 rounded-full ${w.pulse ? "animate-pulse" : ""}`}
            style={{ backgroundColor: w.dotColor }}
          />
          <span className="truncate">{w.text}</span>
        </div>
      );
    }
    if (w.widgetType === "clock") {
      return (
        <div
          className="absolute flex items-center justify-center gap-1.5 rounded-lg border px-2.5 text-xs font-semibold"
          style={{
            ...style,
            backgroundColor: w.bgColor,
            color: w.textColor,
            borderColor: `${w.accentColor}66`,
          }}
        >
          {w.label && (
            <span className="text-[10px] opacity-75">{w.label}</span>
          )}
          <span className="font-mono">12:00 PM</span>
        </div>
      );
    }
    const mins = Math.floor(w.remainingSeconds / 60)
      .toString()
      .padStart(2, "0");
    const secs = (w.remainingSeconds % 60).toString().padStart(2, "0");
    const pct =
      w.durationSeconds > 0
        ? Math.min(100, (w.remainingSeconds / w.durationSeconds) * 100)
        : 0;
    return (
      <div
        className="absolute flex flex-col justify-between rounded-lg px-3 py-1.5"
        style={{ ...style, backgroundColor: w.bgColor, color: w.textColor }}
      >
        <span
          className="text-[10px] font-bold tracking-wider"
          style={{ color: w.accentColor }}
        >
          {w.label}
        </span>
        <span className="font-mono text-lg font-bold leading-none">
          {mins}:{secs}
        </span>
        <div className="h-1 w-full overflow-hidden rounded-full bg-white/10">
          <div
            className="h-full rounded-full"
            style={{ width: `${pct}%`, backgroundColor: w.accentColor }}
          />
        </div>
      </div>
    );
  }

  return (
    <div
      className="absolute flex items-center justify-center rounded-md border border-dashed border-sky-400/50 bg-sky-500/15 text-[11px] font-medium text-sky-200"
      style={style}
    >
      {overlay.name}
    </div>
  );
}

function LowerThirdPreview({ cfg }: { cfg: LowerThirdConfig }) {
  if (cfg.template === "glassPill") {
    return (
      <div
        className="flex h-full w-full items-center gap-3 rounded-full border border-white/20 px-5 backdrop-blur-md"
        style={{ backgroundColor: cfg.bgColor, color: cfg.textColor }}
      >
        <span
          className="h-3 w-3 shrink-0 rounded-full"
          style={{ backgroundColor: cfg.accentColor }}
        />
        <div className="min-w-0">
          <div className="truncate text-base font-bold leading-tight">
            {cfg.primaryName}
          </div>
          <div
            className="truncate text-xs font-medium"
            style={{ color: cfg.accentColor }}
          >
            {cfg.subtitleTitle}
          </div>
        </div>
      </div>
    );
  }
  if (cfg.template === "minimalEditorial") {
    return (
      <div
        className="flex h-full w-full flex-col justify-center rounded-md px-4"
        style={{ backgroundColor: cfg.bgColor, color: cfg.textColor }}
      >
        <div className="truncate text-base font-bold leading-tight">
          {cfg.primaryName}
        </div>
        <div
          className="my-1 h-0.5 w-2/3 rounded-full"
          style={{ backgroundColor: cfg.accentColor }}
        />
        <div className="truncate text-xs opacity-90">{cfg.subtitleTitle}</div>
        {cfg.extraLines[0] && (
          <div className="truncate text-[10px] opacity-70">{cfg.extraLines[0]}</div>
        )}
      </div>
    );
  }
  if (cfg.template === "boldAccent") {
    return (
      <div className="flex h-full w-full flex-col justify-center">
        <div
          className="w-5/6 truncate rounded-t-md px-3.5 py-1 text-base font-extrabold text-slate-950"
          style={{ backgroundColor: cfg.accentColor }}
        >
          {cfg.primaryName}
        </div>
        <div
          className="w-full truncate rounded-b-md rounded-tr-md px-3.5 py-1 text-xs font-medium"
          style={{ backgroundColor: cfg.bgColor, color: cfg.textColor }}
        >
          {[cfg.subtitleTitle, ...cfg.extraLines.filter(Boolean)].join(" · ")}
        </div>
      </div>
    );
  }
  return (
    <div
      className="relative flex h-full w-full flex-col justify-center overflow-hidden rounded-lg border border-white/10 pl-5 pr-4"
      style={{ backgroundColor: cfg.bgColor, color: cfg.textColor }}
    >
      <div
        className="absolute bottom-0 left-0 top-0 w-2"
        style={{ backgroundColor: cfg.accentColor }}
      />
      <div className="truncate text-base font-bold leading-tight">
        {cfg.primaryName}
      </div>
      <div
        className="truncate text-xs font-medium"
        style={{ color: cfg.accentColor }}
      >
        {cfg.subtitleTitle}
      </div>
      {cfg.extraLines[0] && (
        <div className="truncate text-[11px] opacity-75">{cfg.extraLines[0]}</div>
      )}
    </div>
  );
}
