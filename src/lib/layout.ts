import type { CameraFraming, CornerSnap, RectNorm } from "../types";

export const SAFE_MARGIN = 0.04;
export const SNAP_THRESHOLD = 0.022;

/** Computes snapped rectangle coordinates for corner-snap presets with broadcast safe margins. */
export function applyCornerSnap(
  rect: RectNorm,
  anchor: CornerSnap,
  margin = SAFE_MARGIN,
): RectNorm {
  switch (anchor) {
    case "topLeft":
      return { ...rect, x: margin, y: margin };
    case "topRight":
      return { ...rect, x: Math.max(0, 1 - rect.width - margin), y: margin };
    case "bottomLeft":
      return { ...rect, x: margin, y: Math.max(0, 1 - rect.height - margin) };
    case "bottomRight":
      return {
        ...rect,
        x: Math.max(0, 1 - rect.width - margin),
        y: Math.max(0, 1 - rect.height - margin),
      };
    case "center":
      return {
        ...rect,
        x: (1 - rect.width) * 0.5,
        y: (1 - rect.height) * 0.5,
      };
    case "free":
    default:
      return rect;
  }
}

export interface SnapGuides {
  vertical: number[];
  horizontal: number[];
  snapped: RectNorm;
}

/** Magnetic snapping while dragging layers on the 16:9 stage canvas. */
export function snapRectOnStage(rect: RectNorm, margin = SAFE_MARGIN): SnapGuides {
  let { x, y } = rect;
  const { width, height } = rect;
  const vertical: number[] = [];
  const horizontal: number[] = [];

  const xTargets = [
    { val: margin, guide: margin },
    { val: 1 - margin - width, guide: 1 - margin },
    { val: (1 - width) * 0.5, guide: 0.5 },
  ];
  for (const t of xTargets) {
    if (Math.abs(x - t.val) <= SNAP_THRESHOLD) {
      x = t.val;
      vertical.push(t.guide);
      break;
    }
  }

  const yTargets = [
    { val: margin, guide: margin },
    { val: 1 - margin - height, guide: 1 - margin },
    { val: (1 - height) * 0.5, guide: 0.5 },
  ];
  for (const t of yTargets) {
    if (Math.abs(y - t.val) <= SNAP_THRESHOLD) {
      y = t.val;
      horizontal.push(t.guide);
      break;
    }
  }

  return {
    vertical,
    horizontal,
    snapped: {
      x: Math.max(-0.25, Math.min(1 - 0.04, x)),
      y: Math.max(-0.25, Math.min(1 - 0.04, y)),
      width: Math.max(0.04, Math.min(1, width)),
      height: Math.max(0.04, Math.min(1, height)),
    },
  };
}

export type CameraFramingPresetId =
  | "full"
  | "offsetLeft"
  | "offsetRight"
  | "roundedPipBR"
  | "circlePipBR";

export function cameraFramingPreset(
  preset: CameraFramingPresetId,
  mirror: boolean,
): CameraFraming {
  const zeroCrop = { top: 0, right: 0, bottom: 0, left: 0 };
  switch (preset) {
    case "full":
      return {
        rect: { x: 0, y: 0, width: 1, height: 1 },
        crop: zeroCrop,
        cornerRadius: 0,
        mirror,
      };
    case "offsetLeft":
      return {
        rect: { x: 0, y: 0, width: 0.78, height: 1 },
        crop: zeroCrop,
        cornerRadius: 0,
        mirror,
      };
    case "offsetRight":
      return {
        rect: { x: 0.22, y: 0, width: 0.78, height: 1 },
        crop: zeroCrop,
        cornerRadius: 0,
        mirror,
      };
    case "roundedPipBR":
      return {
        rect: { x: 0.68, y: 0.56, width: 0.28, height: 0.38 },
        crop: zeroCrop,
        cornerRadius: 0.16,
        mirror,
      };
    case "circlePipBR":
      return {
        rect: { x: 0.72, y: 0.54, width: 0.24, height: 0.426 },
        crop: { top: 0.04, right: 0.16, bottom: 0.04, left: 0.16 },
        cornerRadius: 0.5,
        mirror,
      };
  }
}

export function formatShortcutLabel(shortcut: string | null): string {
  if (!shortcut) return "";
  return shortcut
    .replace(/CommandOrControl/g, "⌘/Ctrl")
    .replace(/Shift/g, "⇧")
    .replace(/\+/g, " ");
}
