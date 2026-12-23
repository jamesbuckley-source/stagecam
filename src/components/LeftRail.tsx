import {
  Camera,
  ChevronDown,
  ChevronUp,
  Clock,
  Copy,
  Download,
  Eye,
  EyeOff,
  Film,
  Image as ImageIcon,
  Layers,
  Plus,
  Sparkles,
  Trash2,
  Type,
  Upload,
} from "lucide-react";
import { useState } from "react";
import { formatShortcutLabel } from "../lib/layout";
import type { OverlayLayer, ScenePreset, SelectedTarget } from "../types";

interface LeftRailProps {
  presets: ScenePreset[];
  activePreset: ScenePreset;
  selected: SelectedTarget;
  onSelectPreset: (id: string) => void;
  onCreatePreset: () => void;
  onDuplicatePreset: (preset: ScenePreset) => void;
  onDeletePreset: (id: string) => void;
  onExportBundle: () => void;
  onImportBundle: () => void;
  onSelectTarget: (target: SelectedTarget) => void;
  onToggleCameraVisible: () => void;
  onToggleOverlayVisible: (id: string) => void;
  onMoveOverlay: (id: string, dir: "up" | "down") => void;
  onDeleteOverlay: (id: string) => void;
  onAddOverlay: (kind: "lowerThird" | "logoBug" | "animatedGraphic" | "clock" | "countdown" | "statusBanner") => void;
}

export function LeftRail({
  presets,
  activePreset,
  selected,
  onSelectPreset,
  onCreatePreset,
  onDuplicatePreset,
  onDeletePreset,
  onExportBundle,
  onImportBundle,
  onSelectTarget,
  onToggleCameraVisible,
  onToggleOverlayVisible,
  onMoveOverlay,
  onDeleteOverlay,
  onAddOverlay,
}: LeftRailProps) {
  const [addMenuOpen, setAddMenuOpen] = useState(false);

  return (
    <aside className="flex w-72 shrink-0 flex-col border-r border-slate-800/80 bg-[#0c111e]">
      {/* Scene Presets */}
      <div className="flex flex-col border-b border-slate-800/80 p-3">
        <div className="mb-2 flex items-center justify-between">
          <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
            Scene Presets
          </span>
          <div className="flex items-center gap-1">
            <button
              type="button"
              title="Import .stagecam.zip"
              onClick={onImportBundle}
              className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-slate-100"
            >
              <Upload className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              title="Export .stagecam.zip"
              onClick={onExportBundle}
              className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-slate-100"
            >
              <Download className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              title="New Preset"
              onClick={onCreatePreset}
              className="flex items-center gap-1 rounded bg-sky-500/15 px-2 py-0.5 text-xs font-medium text-sky-300 hover:bg-sky-500/25"
            >
              <Plus className="h-3 w-3" /> New
            </button>
          </div>
        </div>

        <div className="max-h-64 space-y-1.5 overflow-y-auto pr-0.5">
          {presets.map((p) => {
            const active = p.id === activePreset.id;
            return (
              <div
                key={p.id}
                onClick={() => onSelectPreset(p.id)}
                className={`group flex cursor-pointer items-center justify-between rounded-lg border px-2.5 py-2 transition ${
                  active
                    ? "border-sky-500/60 bg-sky-500/12 text-white"
                    : "border-slate-800/80 bg-slate-900/50 text-slate-300 hover:border-slate-700 hover:bg-slate-900"
                }`}
              >
                <div className="min-w-0">
                  <div className="flex items-center gap-1.5">
                    <span
                      className={`h-1.5 w-1.5 rounded-full ${
                        active ? "bg-sky-400" : "bg-slate-600"
                      }`}
                    />
                    <span className="truncate text-xs font-medium">{p.name}</span>
                  </div>
                  {p.shortcut && (
                    <span className="ml-3 text-[10px] text-slate-500">
                      {formatShortcutLabel(p.shortcut)}
                    </span>
                  )}
                </div>

                <div className="flex items-center gap-0.5 opacity-0 transition group-hover:opacity-100">
                  <button
                    type="button"
                    title="Duplicate preset"
                    onClick={(e) => {
                      e.stopPropagation();
                      onDuplicatePreset(p);
                    }}
                    className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-slate-100"
                  >
                    <Copy className="h-3 w-3" />
                  </button>
                  {presets.length > 1 && (
                    <button
                      type="button"
                      title="Delete preset"
                      onClick={(e) => {
                        e.stopPropagation();
                        onDeletePreset(p.id);
                      }}
                      className="rounded p-1 text-slate-400 hover:bg-red-500/20 hover:text-red-300"
                    >
                      <Trash2 className="h-3 w-3" />
                    </button>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </div>

      {/* Live Layer Stack */}
      <div className="flex flex-1 flex-col overflow-hidden p-3">
        <div className="relative mb-2 flex items-center justify-between">
          <div className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-slate-400">
            <Layers className="h-3.5 w-3.5" />
            <span>Live Layers</span>
          </div>
          <button
            type="button"
            onClick={() => setAddMenuOpen((v) => !v)}
            className="flex items-center gap-1 rounded bg-slate-800 px-2 py-0.5 text-xs font-medium text-slate-200 hover:bg-slate-700"
          >
            <Plus className="h-3 w-3" /> Add
          </button>

          {addMenuOpen && (
            <div className="absolute right-0 top-7 z-30 w-48 rounded-lg border border-slate-700 bg-slate-900 p-1 shadow-xl">
              {[
                { id: "lowerThird", label: "Lower-Third Name/Title", icon: Type },
                { id: "logoBug", label: "Logo Bug (PNG/SVG)", icon: ImageIcon },
                { id: "animatedGraphic", label: "Animated Graphic (WebM/GIF)", icon: Film },
                { id: "clock", label: "Live Clock Widget", icon: Clock },
                { id: "countdown", label: "Countdown Timer", icon: Clock },
                { id: "statusBanner", label: "Status Banner", icon: Sparkles },
              ].map((item) => (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => {
                    onAddOverlay(item.id as Parameters<typeof onAddOverlay>[0]);
                    setAddMenuOpen(false);
                  }}
                  className="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-xs text-slate-200 hover:bg-sky-500/20 hover:text-sky-200"
                >
                  <item.icon className="h-3.5 w-3.5 text-sky-400" />
                  <span>{item.label}</span>
                </button>
              ))}
            </div>
          )}
        </div>

        <div className="flex-1 space-y-1.5 overflow-y-auto pr-0.5">
          {/* Foreground Overlays (displayed top-most first) */}
          {[...activePreset.overlays].reverse().map((ov, revIdx) => {
            const isSel = selected.kind === "overlay" && selected.id === ov.id;
            return (
              <OverlayRow
                key={ov.id}
                overlay={ov}
                selected={isSel}
                canMoveUp={revIdx > 0}
                canMoveDown={revIdx < activePreset.overlays.length - 1}
                onSelect={() => onSelectTarget({ kind: "overlay", id: ov.id })}
                onToggleVisible={() => onToggleOverlayVisible(ov.id)}
                onMove={(dir) => onMoveOverlay(ov.id, dir)}
                onDelete={() => onDeleteOverlay(ov.id)}
              />
            );
          })}

          {/* Camera Layer */}
          <div
            onClick={() => onSelectTarget({ kind: "camera" })}
            className={`flex cursor-pointer items-center justify-between rounded-lg border px-2.5 py-2 text-xs transition ${
              selected.kind === "camera"
                ? "border-sky-500/60 bg-sky-500/15 text-white"
                : "border-slate-800/80 bg-slate-900/40 text-slate-300 hover:border-slate-700"
            }`}
          >
            <div className="flex items-center gap-2">
              <Camera className="h-3.5 w-3.5 text-sky-400" />
              <span className="font-medium">Camera Feed</span>
            </div>
            <button
              type="button"
              aria-label="Toggle Camera visibility"
              onClick={(e) => {
                e.stopPropagation();
                onToggleCameraVisible();
              }}
              className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-white"
            >
              {activePreset.camera.visible ? (
                <Eye className="h-3.5 w-3.5" />
              ) : (
                <EyeOff className="h-3.5 w-3.5 text-slate-600" />
              )}
            </button>
          </div>

          {/* Background Layer */}
          <div
            onClick={() => onSelectTarget({ kind: "background" })}
            className={`flex cursor-pointer items-center justify-between rounded-lg border px-2.5 py-2 text-xs transition ${
              selected.kind === "background"
                ? "border-sky-500/60 bg-sky-500/15 text-white"
                : "border-slate-800/80 bg-slate-900/40 text-slate-300 hover:border-slate-700"
            }`}
          >
            <div className="flex items-center gap-2">
              <Film className="h-3.5 w-3.5 text-indigo-400" />
              <div>
                <div className="font-medium">Background</div>
                <div className="text-[10px] text-slate-500">
                  {activePreset.background.source.type === "solidColor"
                    ? "Solid Color"
                    : activePreset.background.source.type === "image"
                      ? "Static Image"
                      : `Video · ${activePreset.background.source.endBehavior.type}`}
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </aside>
  );
}

function OverlayRow({
  overlay,
  selected,
  canMoveUp,
  canMoveDown,
  onSelect,
  onToggleVisible,
  onMove,
  onDelete,
}: {
  overlay: OverlayLayer;
  selected: boolean;
  canMoveUp: boolean;
  canMoveDown: boolean;
  onSelect: () => void;
  onToggleVisible: () => void;
  onMove: (dir: "up" | "down") => void;
  onDelete: () => void;
}) {
  return (
    <div
      onClick={onSelect}
      className={`group flex cursor-pointer items-center justify-between rounded-lg border px-2.5 py-2 text-xs transition ${
        selected
          ? "border-amber-400/60 bg-amber-400/12 text-white"
          : "border-slate-800/80 bg-slate-900/40 text-slate-300 hover:border-slate-700"
      }`}
    >
      <div className="min-w-0 pr-1">
        <div className="truncate font-medium">{overlay.name}</div>
        <div className="text-[10px] text-slate-500">
          {overlay.kind.type} · {Math.round(overlay.opacity * 100)}%
        </div>
      </div>
      <div className="flex items-center gap-0.5">
        <div className="hidden items-center group-hover:flex">
          {canMoveUp && (
            <button
              type="button"
              title="Move up"
              onClick={(e) => {
                e.stopPropagation();
                onMove("up");
              }}
              className="rounded p-0.5 text-slate-400 hover:text-white"
            >
              <ChevronUp className="h-3.5 w-3.5" />
            </button>
          )}
          {canMoveDown && (
            <button
              type="button"
              title="Move down"
              onClick={(e) => {
                e.stopPropagation();
                onMove("down");
              }}
              className="rounded p-0.5 text-slate-400 hover:text-white"
            >
              <ChevronDown className="h-3.5 w-3.5" />
            </button>
          )}
          <button
            type="button"
            title="Remove layer"
            onClick={(e) => {
              e.stopPropagation();
              onDelete();
            }}
            className="rounded p-0.5 text-slate-400 hover:text-red-300"
          >
            <Trash2 className="h-3.5 w-3.5" />
          </button>
        </div>
        <button
          type="button"
          aria-label={`Toggle ${overlay.name}`}
          onClick={(e) => {
            e.stopPropagation();
            onToggleVisible();
          }}
          className="rounded p-1 text-slate-300 hover:bg-slate-800"
        >
          {overlay.visible ? (
            <Eye className="h-3.5 w-3.5 text-sky-400" />
          ) : (
            <EyeOff className="h-3.5 w-3.5 text-slate-600" />
          )}
        </button>
      </div>
    </div>
  );
}
