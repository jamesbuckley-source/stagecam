# StageCam Studio

**StageCam** is a standalone cross-platform Virtual Camera studio for **macOS** and **Windows** built with **Tauri v2 (Rust + React/TypeScript)** so you can brand your Zoom (or Meet/Teams/Slack) video feed with OBS-style layered control and 1-click presets.

## Key Features
- **Custom Backgrounds (Static & Very Long Videos)**: Solid color, static images, or arbitrary-length local/remote videos streamed with constant RAM via FFmpeg. Per-video end behaviors: **Loop seamlessly**, **Freeze on last frame**, or **Fade to a fallback static image**.
- **Person Cutout & Camera Framing**: On-device AI person cutout (auto-downloadable Fast MediaPipe Selfie + Studio Quality RobustVideoMatting models), optional **Green Screen (Chroma Key)** with spill suppression, and **Full-Frame** mode. Flexible per-preset framing: full-frame, offset left/right, rounded PiP, or circle PiP.
- **Hybrid Lower-Thirds & Foreground Overlays**:
  - 4 starter lower-third styles (*Broadcast Bar*, *Glass Pill*, *Minimal Editorial*, *Bold Accent*) + drag-to-position, resize, custom colors/fonts, and extra lines.
  - Multiple simultaneous **Logo Bugs** (PNG/SVG/WebP) with 0–100% transparency & magnetic corner-snap.
  - **Animated Foregrounds** (transparent WebM / GIF / APNG) and **Live Dynamic Widgets** (Clock, Countdown Timer, pulsing Status Banner).
- **Live-Call Ergonomics**: Full scene presets + live per-layer visibility toggles, smooth crossfade & slide/fade animations, global keyboard shortcuts, menu-bar / system-tray quick-switcher, portable `.stagecam.zip` export/import between macOS & Windows, and **GitHub Releases auto-updates** with an `ON AIR` safety guard.

## One-Time Virtual Camera Setup (Zoom)
StageCam uses a pluggable `VirtualCamSink` trait supporting OBS Studio's already-signed Virtual Camera driver out of the box (OBS does **not** need to stay open):
- **macOS (13+)**: Install OBS Studio 30+ once, click *Start Virtual Camera* → *Stop Virtual Camera* once to register its signed CoreMediaIO Camera Extension, then quit OBS. Select **OBS Virtual Camera** in Zoom.
- **Windows (10/11)**: Install OBS Studio once (no need to run it), then select **OBS Virtual Camera** in Zoom.

## Development
```bash
npm install
npm test
cargo test --workspace
npm run tauri dev
```

For automated macOS (`.dmg`) & Windows (`.msi`/`.exe`) builds and GitHub Releases auto-updates, see [docs/RELEASE_SETUP.md](docs/RELEASE_SETUP.md).
