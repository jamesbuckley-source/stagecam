use crate::AppState;
use stagecam_schema::OverlayKind;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

pub const TRAY_ID: &str = "stagecam-tray";

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_tray_menu(app)?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip("StageCam Studio")
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            let state = app.state::<AppState>();

            if id == "show_studio" {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            } else if id == "toggle_vcam" {
                let next = !state.engine.is_vcam_live();
                state.engine.set_vcam_live(next);
                let _ = app.emit("stagecam://state-changed", ());
                let _ = refresh_tray_menu(app);
            } else if id == "toggle_lower_third" {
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
            } else if id == "check_updates" {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.set_focus();
                }
                let _ = app.emit("stagecam://check-updates-requested", ());
            } else if id == "quit" {
                state.engine.set_vcam_live(false);
                app.exit(0);
            } else if let Some(preset_id) = id.strip_prefix("preset:") {
                {
                    let mut ws = state.workspace.write();
                    if ws.presets.iter().any(|p| p.id == preset_id) {
                        ws.config.active_preset_id = preset_id.to_string();
                    }
                }
                let _ = state.persist_workspace();
                let _ = app.emit("stagecam://state-changed", ());
                let _ = refresh_tray_menu(app);
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    let _tray = builder.build(app)?;
    Ok(())
}

pub fn refresh_tray_menu(app: &AppHandle) -> tauri::Result<()> {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let menu = build_tray_menu(app)?;
        tray.set_menu(Some(menu))?;
    }
    Ok(())
}

fn build_tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let state = app.state::<AppState>();
    let is_live = state.engine.is_vcam_live();
    let (active_id, preset_entries): (String, Vec<(String, String)>) = {
        let ws = state.workspace.read();
        (
            ws.config.active_preset_id.clone(),
            ws.presets
                .iter()
                .map(|p| (p.id.clone(), p.name.clone()))
                .collect(),
        )
    };

    let mut preset_items: Vec<MenuItem<tauri::Wry>> = Vec::new();
    for (id, name) in preset_entries {
        let label = if id == active_id {
            format!("● {name}")
        } else {
            format!("   {name}")
        };
        preset_items.push(MenuItem::with_id(
            app,
            format!("preset:{id}"),
            label,
            true,
            None::<&str>,
        )?);
    }

    let preset_refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> = preset_items
        .iter()
        .map(|i| i as &dyn tauri::menu::IsMenuItem<tauri::Wry>)
        .collect();
    let presets_submenu = Submenu::with_items(app, "Switch Preset", true, &preset_refs)?;

    let vcam_label = if is_live {
        "Stop Virtual Camera (ON AIR)"
    } else {
        "Start Virtual Camera"
    };
    let toggle_vcam = MenuItem::with_id(app, "toggle_vcam", vcam_label, true, None::<&str>)?;
    let toggle_lt = MenuItem::with_id(
        app,
        "toggle_lower_third",
        "Toggle Lower-Third",
        true,
        None::<&str>,
    )?;
    let show_studio = MenuItem::with_id(
        app,
        "show_studio",
        "Open StageCam Studio",
        true,
        None::<&str>,
    )?;
    let check_updates = MenuItem::with_id(
        app,
        "check_updates",
        "Check for Updates…",
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", "Quit StageCam", true, None::<&str>)?;

    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;

    Menu::with_items(
        app,
        &[
            &toggle_vcam,
            &toggle_lt,
            &presets_submenu,
            &sep1,
            &show_studio,
            &check_updates,
            &sep2,
            &quit,
        ],
    )
}
