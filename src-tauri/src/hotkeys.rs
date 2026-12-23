use crate::tray::refresh_tray_menu;
use crate::AppState;
use stagecam_schema::OverlayKind;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

/// Registers all configured global keyboard shortcuts (preset switches, lower-third toggle, and
/// virtual camera toggle) safely, unregistering stale shortcuts first to prevent double-binding.
pub fn sync_global_shortcuts(app: &AppHandle) -> Vec<String> {
    let mut warnings = Vec::new();
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();

    let (toggle_lt, toggle_vcam, preset_bindings) = {
        let state = app.state::<AppState>();
        let ws = state.workspace.read();
        let bindings: Vec<(String, String)> = ws
            .presets
            .iter()
            .filter_map(|p| {
                p.shortcut
                    .as_ref()
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| (p.id.clone(), s.clone()))
            })
            .collect();
        (
            ws.config.global_shortcuts.toggle_lower_third.clone(),
            ws.config.global_shortcuts.toggle_vcam.clone(),
            bindings,
        )
    };

    if !toggle_lt.trim().is_empty() {
        let shortcut_str = toggle_lt.clone();
        if let Err(err) = gs.on_shortcut(shortcut_str.as_str(), |app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                let state = app.state::<AppState>();
                {
                    let mut ws = state.workspace.write();
                    let active_id = ws.config.active_preset_id.clone();
                    if let Some(p) = ws.presets.iter_mut().find(|p| p.id == active_id) {
                        for ov in &mut p.overlays {
                            if matches!(ov.kind, OverlayKind::LowerThird(_)) {
                                ov.visible = !ov.visible;
                            }
                        }
                    }
                }
                let _ = state.persist_workspace();
                let _ = app.emit("stagecam://state-changed", ());
            }
        }) {
            warnings.push(format!(
                "Could not register Lower-Third shortcut '{shortcut_str}': {err}"
            ));
        }
    }

    if !toggle_vcam.trim().is_empty() {
        let shortcut_str = toggle_vcam.clone();
        if let Err(err) = gs.on_shortcut(shortcut_str.as_str(), |app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                let state = app.state::<AppState>();
                let next = !state.engine.is_vcam_live();
                state.engine.set_vcam_live(next);
                let _ = app.emit("stagecam://state-changed", ());
                let _ = refresh_tray_menu(app);
            }
        }) {
            warnings.push(format!(
                "Could not register Virtual Camera shortcut '{shortcut_str}': {err}"
            ));
        }
    }

    for (preset_id, shortcut_str) in preset_bindings {
        let pid = preset_id.clone();
        if let Err(err) = gs.on_shortcut(shortcut_str.as_str(), move |app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                let state = app.state::<AppState>();
                {
                    let mut ws = state.workspace.write();
                    if ws.presets.iter().any(|p| p.id == pid) {
                        ws.config.active_preset_id = pid.clone();
                    }
                }
                let _ = state.persist_workspace();
                let _ = app.emit("stagecam://state-changed", ());
                let _ = refresh_tray_menu(app);
            }
        }) {
            warnings.push(format!(
                "Could not register preset shortcut '{shortcut_str}': {err}"
            ));
        }
    }

    warnings
}
