import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import {
  applyCornerSnap,
  cameraFramingPreset,
  formatShortcutLabel,
  SAFE_MARGIN,
  snapRectOnStage,
} from "../lib/layout";
import { UpdateModal } from "../components/Modals";

describe("StageCam layout helpers", () => {
  it("snaps overlay corners to broadcast safe margins", () => {
    const base = { x: 0.2, y: 0.2, width: 0.3, height: 0.12 };
    const br = applyCornerSnap(base, "bottomRight");
    expect(br.x).toBeCloseTo(1 - 0.3 - SAFE_MARGIN);
    expect(br.y).toBeCloseTo(1 - 0.12 - SAFE_MARGIN);

    const center = applyCornerSnap(base, "center");
    expect(center.x).toBeCloseTo(0.35);
    expect(center.y).toBeCloseTo(0.44);
  });

  it("produces magnetic alignment guides near center and safe edges", () => {
    const res = snapRectOnStage({ x: 0.048, y: 0.435, width: 0.2, height: 0.12 });
    expect(res.vertical).toContain(SAFE_MARGIN);
    expect(res.snapped.x).toBeCloseTo(SAFE_MARGIN);
    expect(res.horizontal).toContain(0.5);
  });

  it("generates full-frame, offset, and circular PiP framing presets", () => {
    const full = cameraFramingPreset("full", true);
    expect(full.rect).toEqual({ x: 0, y: 0, width: 1, height: 1 });
    expect(full.cornerRadius).toBe(0);

    const circle = cameraFramingPreset("circlePipBR", false);
    expect(circle.cornerRadius).toBe(0.5);
    expect(circle.mirror).toBe(false);
  });

  it("formats global shortcuts cleanly for UI display", () => {
    expect(formatShortcutLabel("CommandOrControl+Shift+1")).toBe("⌘/Ctrl ⇧ 1");
    expect(formatShortcutLabel(null)).toBe("");
  });
});

describe("Live-call-safe UpdateModal", () => {
  it("warns when virtual camera is ON AIR and offers deferred installation", () => {
    render(
      <UpdateModal
        open={true}
        vcamLive={true}
        updateStatus={{
          state: "available",
          currentVersion: "0.1.0",
          version: "0.2.0",
          notes: "- Crisp hair matting",
          pubDate: "2026-12-23T00:00:00Z",
        }}
        onClose={() => {}}
        onInstallNow={() => {}}
        onInstallAfterOffline={() => {}}
      />,
    );

    expect(screen.getByText(/StageCam v0.2.0 Available/i)).toBeInTheDocument();
    expect(screen.getByText(/ON AIR/i)).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: /Download & Install After Call/i }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: /Stop Camera & Update Now/i }),
    ).toBeInTheDocument();
  });
});
