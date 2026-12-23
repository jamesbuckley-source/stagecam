import { FolderOpen, Globe, Pause, Play, RotateCcw } from "lucide-react";
import { studioBridge } from "../lib/bridge";
import {
  applyCornerSnap,
  cameraFramingPreset,
  type CameraFramingPresetId,
} from "../lib/layout";
import type {
  AssetRef,
  BackgroundSource,
  CornerSnap,
  LowerThirdTemplate,
  OverlayLayer,
  ScenePreset,
  SelectedTarget,
  VideoEndBehavior,
} from "../types";

interface InspectorPanelProps {
  preset: ScenePreset;
  selected: SelectedTarget;
  onUpdatePreset: (next: ScenePreset) => void;
  onNotify: (msg: string) => void;
}

const TEMPLATES: { id: LowerThirdTemplate; label: string; desc: string }[] = [
  { id: "broadcastBar", label: "Broadcast Bar", desc: "Accent bar + dark slate" },
  { id: "glassPill", label: "Glass Pill", desc: "Rounded frosted badge" },
  { id: "minimalEditorial", label: "Minimal Editorial", desc: "Clean typographic rule" },
  { id: "boldAccent", label: "Bold Accent", desc: "High-contrast header" },
];

export function InspectorPanel({
  preset,
  selected,
  onUpdatePreset,
  onNotify,
}: InspectorPanelProps) {
  const selectedOverlay =
    selected.kind === "overlay"
      ? preset.overlays.find((o) => o.id === selected.id) ?? null
      : null;

  const updateOverlay = (id: string, patch: (o: OverlayLayer) => OverlayLayer) => {
    onUpdatePreset({
      ...preset,
      overlays: preset.overlays.map((o) => (o.id === id ? patch(o) : o)),
    });
  };

  return (
    <aside className="flex w-80 shrink-0 flex-col border-l border-slate-800/80 bg-[#0c111e]">
      {/* Preset Metadata Header */}
      <div className="border-b border-slate-800/80 p-3">
        <label className="mb-1 block text-[10px] font-semibold uppercase tracking-wider text-slate-400">
          Preset Name & Transition
        </label>
        <div className="flex gap-2">
          <input
            type="text"
            value={preset.name}
            onChange={(e) => onUpdatePreset({ ...preset, name: e.target.value })}
            className="w-full rounded-md border border-slate-700/80 bg-slate-900 px-2.5 py-1.5 text-xs text-slate-100 focus:border-sky-500 focus:outline-none"
          />
          <select
            value={preset.transition.type}
            onChange={(e) =>
              onUpdatePreset({
                ...preset,
                transition:
                  e.target.value === "cut"
                    ? { type: "cut" }
                    : { type: "crossfade", durationMs: 350 },
              })
            }
            className="rounded-md border border-slate-700/80 bg-slate-900 px-2 text-xs text-slate-200 focus:outline-none"
          >
            <option value="crossfade">Fade</option>
            <option value="cut">Cut</option>
          </select>
        </div>
        <div className="mt-2 flex items-center gap-2">
          <span className="text-[11px] text-slate-400">Hotkey:</span>
          <input
            type="text"
            placeholder="CommandOrControl+Shift+1"
            value={preset.shortcut ?? ""}
            onChange={(e) =>
              onUpdatePreset({
                ...preset,
                shortcut: e.target.value.trim() || null,
              })
            }
            className="flex-1 rounded border border-slate-800 bg-slate-950 px-2 py-1 font-mono text-[11px] text-slate-300 focus:border-sky-500 focus:outline-none"
          />
        </div>
      </div>

      <div className="flex-1 space-y-4 overflow-y-auto p-3.5 text-xs">
        {selected.kind === "background" && (
          <BackgroundInspector
            preset={preset}
            onUpdatePreset={onUpdatePreset}
            onNotify={onNotify}
          />
        )}

        {selected.kind === "camera" && (
          <CameraInspector preset={preset} onUpdatePreset={onUpdatePreset} />
        )}

        {selectedOverlay && (
          <OverlayInspector
            overlay={selectedOverlay}
            onChange={(patch) => updateOverlay(selectedOverlay.id, patch)}
            onNotify={onNotify}
          />
        )}
      </div>
    </aside>
  );
}

function BackgroundInspector({
  preset,
  onUpdatePreset,
  onNotify,
}: {
  preset: ScenePreset;
  onUpdatePreset: (next: ScenePreset) => void;
  onNotify: (msg: string) => void;
}) {
  const { background } = preset;

  const setSource = (source: BackgroundSource) =>
    onUpdatePreset({ ...preset, background: { ...background, source } });

  return (
    <div className="space-y-4">
      <h2 className="text-[11px] font-semibold uppercase tracking-wider text-sky-400">
        Background Source
      </h2>

      <div className="grid grid-cols-3 gap-1 rounded-lg bg-slate-900 p-1">
        {(["solidColor", "image", "video"] as const).map((t) => (
          <button
            key={t}
            type="button"
            onClick={() => {
              if (t === "solidColor") {
                setSource({ type: "solidColor", color: "#0b1120" });
              } else if (t === "image") {
                setSource({
                  type: "image",
                  asset: { type: "local", path: "" },
                });
              } else {
                setSource({
                  type: "video",
                  asset: { type: "local", path: "" },
                  endBehavior: { type: "loop" },
                  fallbackImage: null,
                });
              }
            }}
            className={`rounded-md py-1.5 text-xs font-medium transition ${
              background.source.type === t
                ? "bg-sky-500 text-slate-950"
                : "text-slate-400 hover:text-slate-200"
            }`}
          >
            {t === "solidColor" ? "Color" : t === "image" ? "Image" : "Video"}
          </button>
        ))}
      </div>

      {background.source.type === "solidColor" && (
        <div className="flex items-center justify-between rounded-lg border border-slate-800 bg-slate-900/50 p-2.5">
          <span className="text-slate-300">Background Color</span>
          <input
            type="color"
            value={background.source.color.slice(0, 7)}
            onChange={(e) =>
              setSource({ type: "solidColor", color: e.target.value })
            }
            className="h-7 w-12 cursor-pointer rounded border border-slate-700 bg-transparent"
          />
        </div>
      )}

      {background.source.type === "image" && (
        <AssetPicker
          label="Background Image (PNG/JPG/WebP)"
          asset={background.source.asset}
          isVideo={false}
          extensions={["png", "jpg", "jpeg", "webp"]}
          onChange={(asset) => setSource({ type: "image", asset })}
          onNotify={onNotify}
        />
      )}

      {background.source.type === "video" && (
        <div className="space-y-3">
          <AssetPicker
            label="Background Video (MP4/MOV/MKV/WebM)"
            asset={background.source.asset}
            isVideo
            extensions={["mp4", "mov", "mkv", "webm"]}
            onChange={(asset) =>
              setSource({ ...background.source, asset } as BackgroundSource)
            }
            onNotify={onNotify}
          />

          <div className="space-y-1.5">
            <label className="text-[11px] font-medium text-slate-300">
              End-of-Video Behavior (Long / Non-Repeating)
            </label>
            <select
              value={background.source.endBehavior.type}
              onChange={(e) => {
                const v = e.target.value;
                const endBehavior: VideoEndBehavior =
                  v === "loop"
                    ? { type: "loop" }
                    : v === "freezeLastFrame"
                      ? { type: "freezeLastFrame" }
                      : { type: "fadeToFallback", durationMs: 900 };
                setSource({
                  ...(background.source as Extract<BackgroundSource, { type: "video" }>),
                  endBehavior,
                });
              }}
              className="w-full rounded-md border border-slate-700 bg-slate-900 px-2.5 py-1.5 text-xs text-slate-100"
            >
              <option value="loop">Loop Seamlessly</option>
              <option value="freezeLastFrame">Freeze on Last Frame</option>
              <option value="fadeToFallback">Fade to Fallback Static Image</option>
            </select>
          </div>

          {background.source.endBehavior.type === "fadeToFallback" && (
            <div className="space-y-2 rounded-lg border border-slate-800 bg-slate-900/50 p-2.5">
              <div className="flex items-center justify-between">
                <span className="text-slate-300">Fade Duration (ms)</span>
                <input
                  type="number"
                  min={100}
                  max={5000}
                  step={100}
                  value={background.source.endBehavior.durationMs}
                  onChange={(e) =>
                    setSource({
                      ...(background.source as Extract<BackgroundSource, { type: "video" }>),
                      endBehavior: {
                        type: "fadeToFallback",
                        durationMs: Number(e.target.value) || 800,
                      },
                    })
                  }
                  className="w-20 rounded border border-slate-700 bg-slate-950 px-2 py-1 text-right text-slate-100"
                />
              </div>
              <AssetPicker
                label="Fallback Static Image"
                asset={
                  background.source.fallbackImage ?? { type: "local", path: "" }
                }
                isVideo={false}
                extensions={["png", "jpg", "jpeg", "webp"]}
                onChange={(fallbackImage) =>
                  setSource({
                    ...(background.source as Extract<BackgroundSource, { type: "video" }>),
                    fallbackImage,
                  })
                }
                onNotify={onNotify}
              />
            </div>
          )}
        </div>
      )}

      <div className="space-y-2.5 border-t border-slate-800/80 pt-3">
        <SliderField
          label="Background Blur"
          value={background.blur}
          min={0}
          max={1}
          step={0.05}
          display={`${Math.round(background.blur * 100)}%`}
          onChange={(blur) =>
            onUpdatePreset({ ...preset, background: { ...background, blur } })
          }
        />
        <SliderField
          label="Background Dim"
          value={background.dim}
          min={0}
          max={0.85}
          step={0.05}
          display={`${Math.round(background.dim * 100)}%`}
          onChange={(dim) =>
            onUpdatePreset({ ...preset, background: { ...background, dim } })
          }
        />
      </div>
    </div>
  );
}

function CameraInspector({
  preset,
  onUpdatePreset,
}: {
  preset: ScenePreset;
  onUpdatePreset: (next: ScenePreset) => void;
}) {
  const { camera } = preset;

  const setCamera = (next: typeof camera) =>
    onUpdatePreset({ ...preset, camera: next });

  return (
    <div className="space-y-4">
      <h2 className="text-[11px] font-semibold uppercase tracking-wider text-sky-400">
        Camera Cutout & Framing
      </h2>

      <div className="grid grid-cols-3 gap-1 rounded-lg bg-slate-900 p-1">
        {(["aiPerson", "chromaKey", "fullFrame"] as const).map((mode) => (
          <button
            key={mode}
            type="button"
            onClick={() => {
              if (mode === "aiPerson") {
                setCamera({
                  ...camera,
                  cutout: { type: "aiPerson", edgeSoftness: 0.35, threshold: 0.5 },
                });
              } else if (mode === "chromaKey") {
                setCamera({
                  ...camera,
                  cutout: {
                    type: "chromaKey",
                    keyColor: "#12cc44",
                    similarity: 0.2,
                    smoothness: 0.08,
                    spillSuppression: 0.5,
                  },
                });
              } else {
                setCamera({ ...camera, cutout: { type: "fullFrame" } });
              }
            }}
            className={`rounded-md py-1.5 text-xs font-medium transition ${
              camera.cutout.type === mode
                ? "bg-sky-500 text-slate-950"
                : "text-slate-400 hover:text-slate-200"
            }`}
          >
            {mode === "aiPerson"
              ? "AI Cutout"
              : mode === "chromaKey"
                ? "Green Screen"
                : "Full Frame"}
          </button>
        ))}
      </div>

      {camera.cutout.type === "aiPerson" && (
        <div className="space-y-2.5 rounded-lg border border-slate-800 bg-slate-900/50 p-2.5">
          <SliderField
            label="Edge Softness"
            value={camera.cutout.edgeSoftness}
            min={0.05}
            max={0.8}
            step={0.05}
            display={`${Math.round(camera.cutout.edgeSoftness * 100)}%`}
            onChange={(edgeSoftness) =>
              setCamera({
                ...camera,
                cutout: {
                  type: "aiPerson",
                  edgeSoftness,
                  threshold:
                    camera.cutout.type === "aiPerson" ? camera.cutout.threshold : 0.5,
                },
              })
            }
          />
          <SliderField
            label="Matte Threshold"
            value={camera.cutout.threshold}
            min={0.2}
            max={0.85}
            step={0.05}
            display={`${Math.round(camera.cutout.threshold * 100)}%`}
            onChange={(threshold) =>
              setCamera({
                ...camera,
                cutout: {
                  type: "aiPerson",
                  edgeSoftness:
                    camera.cutout.type === "aiPerson"
                      ? camera.cutout.edgeSoftness
                      : 0.35,
                  threshold,
                },
              })
            }
          />
        </div>
      )}

      {camera.cutout.type === "chromaKey" && (
        <div className="space-y-2.5 rounded-lg border border-slate-800 bg-slate-900/50 p-2.5">
          <div className="flex items-center justify-between">
            <span className="text-slate-300">Key Color</span>
            <input
              type="color"
              value={camera.cutout.keyColor.slice(0, 7)}
              onChange={(e) =>
                setCamera({
                  ...camera,
                  cutout: {
                    ...(camera.cutout as Extract<typeof camera.cutout, { type: "chromaKey" }>),
                    keyColor: e.target.value,
                  },
                })
              }
              className="h-7 w-12 cursor-pointer rounded border border-slate-700 bg-transparent"
            />
          </div>
          <SliderField
            label="Similarity"
            value={camera.cutout.similarity}
            min={0.05}
            max={0.6}
            step={0.01}
            display={camera.cutout.similarity.toFixed(2)}
            onChange={(similarity) =>
              setCamera({
                ...camera,
                cutout: {
                  ...(camera.cutout as Extract<typeof camera.cutout, { type: "chromaKey" }>),
                  similarity,
                },
              })
            }
          />
          <SliderField
            label="Smoothness"
            value={camera.cutout.smoothness}
            min={0.01}
            max={0.3}
            step={0.01}
            display={camera.cutout.smoothness.toFixed(2)}
            onChange={(smoothness) =>
              setCamera({
                ...camera,
                cutout: {
                  ...(camera.cutout as Extract<typeof camera.cutout, { type: "chromaKey" }>),
                  smoothness,
                },
              })
            }
          />
          <SliderField
            label="Spill Suppression"
            value={camera.cutout.spillSuppression}
            min={0}
            max={1}
            step={0.05}
            display={`${Math.round(camera.cutout.spillSuppression * 100)}%`}
            onChange={(spillSuppression) =>
              setCamera({
                ...camera,
                cutout: {
                  ...(camera.cutout as Extract<typeof camera.cutout, { type: "chromaKey" }>),
                  spillSuppression,
                },
              })
            }
          />
        </div>
      )}

      <div className="space-y-2 border-t border-slate-800/80 pt-3">
        <span className="text-[11px] font-medium text-slate-300">
          Quick Framing Presets
        </span>
        <div className="grid grid-cols-2 gap-1.5">
          {(
            [
              ["full", "Full Frame"],
              ["offsetLeft", "Offset Left"],
              ["offsetRight", "Offset Right"],
              ["roundedPipBR", "Rounded PiP"],
              ["circlePipBR", "Circle PiP"],
            ] as [CameraFramingPresetId, string][]
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              onClick={() =>
                setCamera({
                  ...camera,
                  framing: cameraFramingPreset(id, camera.framing.mirror),
                })
              }
              className="rounded-md border border-slate-800 bg-slate-900/70 px-2 py-1.5 text-left text-xs text-slate-300 hover:border-sky-500/60 hover:text-white"
            >
              {label}
            </button>
          ))}
        </div>

        <SliderField
          label="Corner Radius (PiP)"
          value={camera.framing.cornerRadius}
          min={0}
          max={0.5}
          step={0.02}
          display={`${Math.round(camera.framing.cornerRadius * 200)}%`}
          onChange={(cornerRadius) =>
            setCamera({
              ...camera,
              framing: { ...camera.framing, cornerRadius },
            })
          }
        />

        <label className="flex items-center justify-between pt-1 text-slate-300">
          <span>Mirror Camera Horizontally</span>
          <input
            type="checkbox"
            checked={camera.framing.mirror}
            onChange={(e) =>
              setCamera({
                ...camera,
                framing: { ...camera.framing, mirror: e.target.checked },
              })
            }
            className="h-4 w-4 accent-sky-500"
          />
        </label>
      </div>
    </div>
  );
}

function OverlayInspector({
  overlay,
  onChange,
  onNotify,
}: {
  overlay: OverlayLayer;
  onChange: (patch: (o: OverlayLayer) => OverlayLayer) => void;
  onNotify: (msg: string) => void;
}) {
  const snapButtons: { id: CornerSnap; label: string }[] = [
    { id: "topLeft", label: "TL" },
    { id: "topRight", label: "TR" },
    { id: "center", label: "Center" },
    { id: "bottomLeft", label: "BL" },
    { id: "bottomRight", label: "BR" },
  ];

  return (
    <div className="space-y-4">
      <div className="space-y-2">
        <h2 className="text-[11px] font-semibold uppercase tracking-wider text-amber-400">
          Layer Properties
        </h2>
        <input
          type="text"
          value={overlay.name}
          onChange={(e) => onChange((o) => ({ ...o, name: e.target.value }))}
          className="w-full rounded-md border border-slate-700 bg-slate-900 px-2.5 py-1.5 text-xs text-slate-100"
        />

        <SliderField
          label="Opacity / Transparency"
          value={overlay.opacity}
          min={0}
          max={1}
          step={0.01}
          display={`${Math.round(overlay.opacity * 100)}%`}
          onChange={(opacity) => onChange((o) => ({ ...o, opacity }))}
        />

        <div>
          <span className="mb-1 block text-[11px] text-slate-400">
            Corner Snap
          </span>
          <div className="grid grid-cols-5 gap-1">
            {snapButtons.map((b) => (
              <button
                key={b.id}
                type="button"
                onClick={() =>
                  onChange((o) => ({
                    ...o,
                    anchor: b.id,
                    rect: applyCornerSnap(o.rect, b.id),
                  }))
                }
                className={`rounded border py-1 text-[11px] font-medium ${
                  overlay.anchor === b.id
                    ? "border-amber-400 bg-amber-400/20 text-amber-200"
                    : "border-slate-800 bg-slate-900 text-slate-400 hover:text-slate-200"
                }`}
              >
                {b.label}
              </button>
            ))}
          </div>
        </div>

        <div className="flex items-center justify-between">
          <span className="text-slate-400">Toggle Animation</span>
          <select
            value={overlay.animation.type}
            onChange={(e) => {
              const t = e.target.value;
              onChange((o) => ({
                ...o,
                animation:
                  t === "none"
                    ? { type: "none" }
                    : t === "fade"
                      ? { type: "fade", durationMs: 240 }
                      : t === "slideUp"
                        ? { type: "slideUp", durationMs: 280 }
                        : { type: "slideLeft", durationMs: 280 },
              }));
            }}
            className="rounded border border-slate-700 bg-slate-900 px-2 py-1 text-xs text-slate-200"
          >
            <option value="none">Instant</option>
            <option value="fade">Fade</option>
            <option value="slideUp">Slide Up</option>
            <option value="slideLeft">Slide Left</option>
          </select>
        </div>
      </div>

      {/* Lower-Third Editor */}
      {overlay.kind.type === "lowerThird" && (
        <div className="space-y-3 border-t border-slate-800/80 pt-3">
          <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
            Lower-Third Style
          </span>
          <div className="grid grid-cols-2 gap-1.5">
            {TEMPLATES.map((t) => (
              <button
                key={t.id}
                type="button"
                onClick={() =>
                  onChange((o) =>
                    o.kind.type === "lowerThird"
                      ? { ...o, kind: { ...o.kind, template: t.id } }
                      : o,
                  )
                }
                className={`rounded-lg border p-2 text-left transition ${
                  overlay.kind.type === "lowerThird" &&
                  overlay.kind.template === t.id
                    ? "border-sky-400 bg-sky-500/15 text-white"
                    : "border-slate-800 bg-slate-900/50 text-slate-300 hover:border-slate-700"
                }`}
              >
                <div className="text-xs font-semibold">{t.label}</div>
                <div className="text-[10px] text-slate-400">{t.desc}</div>
              </button>
            ))}
          </div>

          <div className="space-y-2">
            <label className="block">
              <span className="text-[11px] text-slate-400">Name</span>
              <input
                type="text"
                value={overlay.kind.primaryName}
                onChange={(e) =>
                  onChange((o) =>
                    o.kind.type === "lowerThird"
                      ? { ...o, kind: { ...o.kind, primaryName: e.target.value } }
                      : o,
                  )
                }
                className="mt-0.5 w-full rounded border border-slate-700 bg-slate-900 px-2.5 py-1.5 text-slate-100"
              />
            </label>
            <label className="block">
              <span className="text-[11px] text-slate-400">Title / Role</span>
              <input
                type="text"
                value={overlay.kind.subtitleTitle}
                onChange={(e) =>
                  onChange((o) =>
                    o.kind.type === "lowerThird"
                      ? {
                          ...o,
                          kind: { ...o.kind, subtitleTitle: e.target.value },
                        }
                      : o,
                  )
                }
                className="mt-0.5 w-full rounded border border-slate-700 bg-slate-900 px-2.5 py-1.5 text-slate-100"
              />
            </label>
            <label className="block">
              <span className="text-[11px] text-slate-400">
                Extra Line (Company, Handle, Topic)
              </span>
              <input
                type="text"
                value={overlay.kind.extraLines[0] ?? ""}
                onChange={(e) =>
                  onChange((o) =>
                    o.kind.type === "lowerThird"
                      ? {
                          ...o,
                          kind: {
                            ...o.kind,
                            extraLines: e.target.value ? [e.target.value] : [],
                          },
                        }
                      : o,
                  )
                }
                className="mt-0.5 w-full rounded border border-slate-700 bg-slate-900 px-2.5 py-1.5 text-slate-100"
              />
            </label>
          </div>

          <div className="grid grid-cols-3 gap-2">
            <ColorChip
              label="Accent"
              value={overlay.kind.accentColor}
              onChange={(accentColor) =>
                onChange((o) =>
                  o.kind.type === "lowerThird"
                    ? { ...o, kind: { ...o.kind, accentColor } }
                    : o,
                )
              }
            />
            <ColorChip
              label="Card BG"
              value={overlay.kind.bgColor}
              onChange={(hex) =>
                onChange((o) =>
                  o.kind.type === "lowerThird"
                    ? { ...o, kind: { ...o.kind, bgColor: `${hex}e0` } }
                    : o,
                )
              }
            />
            <ColorChip
              label="Text"
              value={overlay.kind.textColor}
              onChange={(textColor) =>
                onChange((o) =>
                  o.kind.type === "lowerThird"
                    ? { ...o, kind: { ...o.kind, textColor } }
                    : o,
                )
              }
            />
          </div>
        </div>
      )}

      {/* Logo Bug */}
      {overlay.kind.type === "logoBug" && (
        <div className="space-y-3 border-t border-slate-800/80 pt-3">
          <AssetPicker
            label="Logo Image (PNG / SVG / WebP)"
            asset={overlay.kind.asset}
            isVideo={false}
            extensions={["png", "svg", "webp", "jpg"]}
            onChange={(asset) =>
              onChange((o) =>
                o.kind.type === "logoBug"
                  ? { ...o, kind: { ...o.kind, asset } }
                  : o,
              )
            }
            onNotify={onNotify}
          />
          <label className="flex items-center justify-between text-slate-300">
            <span>Preserve Aspect Ratio</span>
            <input
              type="checkbox"
              checked={overlay.kind.preserveAspect}
              onChange={(e) =>
                onChange((o) =>
                  o.kind.type === "logoBug"
                    ? {
                        ...o,
                        kind: { ...o.kind, preserveAspect: e.target.checked },
                      }
                    : o,
                )
              }
              className="h-4 w-4 accent-sky-500"
            />
          </label>
        </div>
      )}

      {/* Animated Graphic */}
      {overlay.kind.type === "animatedGraphic" && (
        <div className="space-y-3 border-t border-slate-800/80 pt-3">
          <AssetPicker
            label="Animated Foreground (WebM / GIF / APNG)"
            asset={overlay.kind.asset}
            isVideo
            extensions={["webm", "gif", "apng", "png"]}
            onChange={(asset) =>
              onChange((o) =>
                o.kind.type === "animatedGraphic"
                  ? { ...o, kind: { ...o.kind, asset } }
                  : o,
              )
            }
            onNotify={onNotify}
          />
          <label className="flex items-center justify-between text-slate-300">
            <span>Loop Playback</span>
            <input
              type="checkbox"
              checked={overlay.kind.loopPlayback}
              onChange={(e) =>
                onChange((o) =>
                  o.kind.type === "animatedGraphic"
                    ? {
                        ...o,
                        kind: { ...o.kind, loopPlayback: e.target.checked },
                      }
                    : o,
                )
              }
              className="h-4 w-4 accent-sky-500"
            />
          </label>
        </div>
      )}

      {/* Live Widgets */}
      {overlay.kind.type === "liveWidget" && (
        <div className="space-y-3 border-t border-slate-800/80 pt-3">
          {overlay.kind.widgetType === "countdown" && (
            <>
              <label className="block">
                <span className="text-[11px] text-slate-400">Timer Label</span>
                <input
                  type="text"
                  value={overlay.kind.label}
                  onChange={(e) =>
                    onChange((o) =>
                      o.kind.type === "liveWidget" &&
                      o.kind.widgetType === "countdown"
                        ? { ...o, kind: { ...o.kind, label: e.target.value } }
                        : o,
                    )
                  }
                  className="mt-0.5 w-full rounded border border-slate-700 bg-slate-900 px-2.5 py-1.5 text-slate-100"
                />
              </label>
              <label className="block">
                <span className="text-[11px] text-slate-400">
                  Duration (seconds)
                </span>
                <input
                  type="number"
                  min={10}
                  max={7200}
                  value={overlay.kind.durationSeconds}
                  onChange={(e) => {
                    const sec = Math.max(10, Number(e.target.value) || 60);
                    onChange((o) =>
                      o.kind.type === "liveWidget" &&
                      o.kind.widgetType === "countdown"
                        ? {
                            ...o,
                            kind: {
                              ...o.kind,
                              durationSeconds: sec,
                              remainingSeconds: sec,
                            },
                          }
                        : o,
                    );
                  }}
                  className="mt-0.5 w-full rounded border border-slate-700 bg-slate-900 px-2.5 py-1.5 text-slate-100"
                />
              </label>
              <div className="flex gap-2">
                <button
                  type="button"
                  onClick={() =>
                    onChange((o) =>
                      o.kind.type === "liveWidget" &&
                      o.kind.widgetType === "countdown"
                        ? {
                            ...o,
                            kind: { ...o.kind, running: !o.kind.running },
                          }
                        : o,
                    )
                  }
                  className="flex flex-1 items-center justify-center gap-1.5 rounded-md bg-sky-500 py-1.5 font-semibold text-slate-950 hover:bg-sky-400"
                >
                  {overlay.kind.running ? (
                    <>
                      <Pause className="h-3.5 w-3.5" /> Pause
                    </>
                  ) : (
                    <>
                      <Play className="h-3.5 w-3.5" /> Start
                    </>
                  )}
                </button>
                <button
                  type="button"
                  onClick={() =>
                    onChange((o) =>
                      o.kind.type === "liveWidget" &&
                      o.kind.widgetType === "countdown"
                        ? {
                            ...o,
                            kind: {
                              ...o.kind,
                              running: false,
                              remainingSeconds: o.kind.durationSeconds,
                            },
                          }
                        : o,
                    )
                  }
                  className="flex items-center justify-center rounded-md border border-slate-700 bg-slate-900 px-3 text-slate-200 hover:bg-slate-800"
                >
                  <RotateCcw className="h-3.5 w-3.5" />
                </button>
              </div>
            </>
          )}

          {overlay.kind.widgetType === "statusBanner" && (
            <>
              <label className="block">
                <span className="text-[11px] text-slate-400">Banner Text</span>
                <input
                  type="text"
                  value={overlay.kind.text}
                  onChange={(e) =>
                    onChange((o) =>
                      o.kind.type === "liveWidget" &&
                      o.kind.widgetType === "statusBanner"
                        ? { ...o, kind: { ...o.kind, text: e.target.value } }
                        : o,
                    )
                  }
                  className="mt-0.5 w-full rounded border border-slate-700 bg-slate-900 px-2.5 py-1.5 text-slate-100"
                />
              </label>
              <label className="flex items-center justify-between text-slate-300">
                <span>Pulse Live Indicator Dot</span>
                <input
                  type="checkbox"
                  checked={overlay.kind.pulse}
                  onChange={(e) =>
                    onChange((o) =>
                      o.kind.type === "liveWidget" &&
                      o.kind.widgetType === "statusBanner"
                        ? { ...o, kind: { ...o.kind, pulse: e.target.checked } }
                        : o,
                    )
                  }
                  className="h-4 w-4 accent-sky-500"
                />
              </label>
            </>
          )}

          {overlay.kind.widgetType === "clock" && (
            <>
              <label className="block">
                <span className="text-[11px] text-slate-400">Prefix Label</span>
                <input
                  type="text"
                  value={overlay.kind.label}
                  onChange={(e) =>
                    onChange((o) =>
                      o.kind.type === "liveWidget" &&
                      o.kind.widgetType === "clock"
                        ? { ...o, kind: { ...o.kind, label: e.target.value } }
                        : o,
                    )
                  }
                  className="mt-0.5 w-full rounded border border-slate-700 bg-slate-900 px-2.5 py-1.5 text-slate-100"
                />
              </label>
              <label className="flex items-center justify-between text-slate-300">
                <span>24-Hour Format</span>
                <input
                  type="checkbox"
                  checked={overlay.kind.format24h}
                  onChange={(e) =>
                    onChange((o) =>
                      o.kind.type === "liveWidget" &&
                      o.kind.widgetType === "clock"
                        ? {
                            ...o,
                            kind: { ...o.kind, format24h: e.target.checked },
                          }
                        : o,
                    )
                  }
                  className="h-4 w-4 accent-sky-500"
                />
              </label>
              <label className="flex items-center justify-between text-slate-300">
                <span>Show Seconds</span>
                <input
                  type="checkbox"
                  checked={overlay.kind.showSeconds}
                  onChange={(e) =>
                    onChange((o) =>
                      o.kind.type === "liveWidget" &&
                      o.kind.widgetType === "clock"
                        ? {
                            ...o,
                            kind: { ...o.kind, showSeconds: e.target.checked },
                          }
                        : o,
                    )
                  }
                  className="h-4 w-4 accent-sky-500"
                />
              </label>
            </>
          )}
        </div>
      )}
    </div>
  );
}

function AssetPicker({
  label,
  asset,
  isVideo,
  extensions,
  onChange,
  onNotify,
}: {
  label: string;
  asset: AssetRef;
  isVideo: boolean;
  extensions: string[];
  onChange: (next: AssetRef) => void;
  onNotify: (msg: string) => void;
}) {
  const isRemote = asset.type === "remote";

  return (
    <div className="space-y-2 rounded-lg border border-slate-800 bg-slate-900/40 p-2.5">
      <div className="flex items-center justify-between">
        <span className="text-[11px] font-medium text-slate-300">{label}</span>
        <div className="flex rounded bg-slate-950 p-0.5 text-[10px]">
          <button
            type="button"
            onClick={() => onChange({ type: "local", path: "" })}
            className={`flex items-center gap-1 rounded px-1.5 py-0.5 ${
              !isRemote ? "bg-slate-800 text-white" : "text-slate-400"
            }`}
          >
            <FolderOpen className="h-3 w-3" /> File
          </button>
          <button
            type="button"
            onClick={() =>
              onChange({ type: "remote", url: "", cacheOffline: !isVideo })
            }
            className={`flex items-center gap-1 rounded px-1.5 py-0.5 ${
              isRemote ? "bg-slate-800 text-white" : "text-slate-400"
            }`}
          >
            <Globe className="h-3 w-3" /> URL
          </button>
        </div>
      </div>

      {asset.type === "local" ? (
        <div className="flex gap-1.5">
          <input
            type="text"
            placeholder="/path/to/media..."
            value={asset.path}
            onChange={(e) => onChange({ type: "local", path: e.target.value })}
            className="min-w-0 flex-1 rounded border border-slate-700 bg-slate-950 px-2 py-1 text-[11px] text-slate-200"
          />
          <button
            type="button"
            onClick={async () => {
              const picked = await studioBridge.pickFile([
                { name: label, extensions },
              ]);
              if (picked) {
                onChange({ type: "local", path: picked });
              }
            }}
            className="rounded border border-slate-700 bg-slate-800 px-2 py-1 text-[11px] text-slate-200 hover:bg-slate-700"
          >
            Browse
          </button>
        </div>
      ) : (
        <div className="space-y-2">
          <input
            type="url"
            placeholder="https://example.com/media..."
            value={asset.url}
            onChange={(e) =>
              onChange({
                type: "remote",
                url: e.target.value,
                cacheOffline: asset.cacheOffline,
              })
            }
            className="w-full rounded border border-slate-700 bg-slate-950 px-2 py-1 text-[11px] text-slate-200"
          />
          {isVideo ? (
            <label className="flex items-center justify-between text-[11px] text-slate-400">
              <span>Cache video offline locally</span>
              <input
                type="checkbox"
                checked={asset.cacheOffline}
                onChange={async (e) => {
                  const cacheOffline = e.target.checked;
                  onChange({ type: "remote", url: asset.url, cacheOffline });
                  if (cacheOffline && asset.url.startsWith("http")) {
                    try {
                      await studioBridge.cacheRemoteAsset(asset.url);
                      onNotify("Cached remote video offline");
                    } catch (err) {
                      onNotify(`Cache failed: ${String(err)}`);
                    }
                  }
                }}
                className="h-3.5 w-3.5 accent-sky-500"
              />
            </label>
          ) : (
            <p className="text-[10px] text-slate-500">
              Remote images & logos are automatically cached locally.
            </p>
          )}
        </div>
      )}
    </div>
  );
}

function SliderField({
  label,
  value,
  min,
  max,
  step,
  display,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  display: string;
  onChange: (val: number) => void;
}) {
  return (
    <div className="space-y-1">
      <div className="flex items-center justify-between text-[11px]">
        <span className="text-slate-400">{label}</span>
        <span className="font-mono text-slate-200">{display}</span>
      </div>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
        className="w-full accent-sky-500"
      />
    </div>
  );
}

function ColorChip({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (hex: string) => void;
}) {
  return (
    <label className="flex flex-col items-center gap-1 rounded-md border border-slate-800 bg-slate-900/60 p-1.5 text-[10px] text-slate-400">
      <span>{label}</span>
      <input
        type="color"
        value={value.slice(0, 7)}
        onChange={(e) => onChange(e.target.value)}
        className="h-6 w-full cursor-pointer rounded bg-transparent"
      />
    </label>
  );
}
