use crate::engine::EngineTelemetry;
use crate::hotkeys::sync_global_shortcuts;
use crate::tray::refresh_tray_menu;
use crate::updater::{UpdateStatus, UpdaterCoordinator};
use crate::AppState;
use serde::{Deserialize, Serialize};
use stagecam_media::{ensure_ffmpeg_available, find_ffmpeg_binary, FfmpegStatus};
use stagecam_schema::bundle::{export_presets_bundle, import_presets_bundle, ExportOptions};
use stagecam_schema::{AiModelTier, AppConfig, ScenePreset, WorkspaceState};
use stagecam_vcam::{diagnose_sinks, SinkDiagnostic};
use stagecam_vision::{list_camera_devices, CameraDeviceInfo, ModelStatus};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_updater::UpdaterExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapPayload {
    pub workspace: WorkspaceState,
    pub preview_url: String,
    pub telemetry: EngineTelemetry,
    pub cameras: Vec<CameraDeviceInfo>,
    pub sinks: Vec<SinkDiagnostic>,
    pub ffmpeg: FfmpegStatus,
    pub models: Vec<ModelStatus>,
    pub update_status: UpdateStatus,
    pub app_version: String,
}

#[tauri::command]
pub fn get_bootstrap(state: State<'_, AppState>) -> BootstrapPayload {
    let ff = find_ffmpeg_binary();
    BootstrapPayload {
        workspace: state.workspace.read().clone(),
        preview_url: state.preview_server.snapshot_url(),
        telemetry: state.engine.telemetry(),
        cameras: list_camera_devices(),
        sinks: diagnose_sinks(),
        ffmpeg: FfmpegStatus {
            available: ff.is_some(),
            path: ff.map(|p| p.to_string_lossy().to_string()),
        },
        models: state.model_manager.statuses(),
        update_status: state.updater.status(),
        app_version: state.updater.current_version().to_string(),
    }
}

#[tauri::command]
pub fn get_telemetry(state: State<'_, AppState>) -> EngineTelemetry {
    state.engine.telemetry()
}

#[tauri::command]
pub fn set_active_preset(
    app: AppHandle,
    state: State<'_, AppState>,
    preset_id: String,
) -> Result<WorkspaceState, String> {
    let next = {
        let mut ws = state.workspace.write();
        if !ws.presets.iter().any(|p| p.id == preset_id) {
            return Err(format!("preset '{preset_id}' not found"));
        }
        ws.config.active_preset_id = preset_id;
        ws.clone()
    };
    state.persist_workspace().map_err(|e| e.to_string())?;
    let _ = refresh_tray_menu(&app);
    Ok(next)
}

#[tauri::command]
pub fn upsert_preset(
    app: AppHandle,
    state: State<'_, AppState>,
    preset: ScenePreset,
) -> Result<WorkspaceState, String> {
    let next = {
        let mut ws = state.workspace.write();
        if let Some(existing) = ws.presets.iter_mut().find(|p| p.id == preset.id) {
            *existing = preset;
        } else {
            ws.config.active_preset_id = preset.id.clone();
            ws.presets.push(preset);
        }
        ws.clone()
    };
    state.persist_workspace().map_err(|e| e.to_string())?;
    let _ = refresh_tray_menu(&app);
    let _ = sync_global_shortcuts(&app);
    Ok(next)
}

#[tauri::command]
pub fn delete_preset(
    app: AppHandle,
    state: State<'_, AppState>,
    preset_id: String,
) -> Result<WorkspaceState, String> {
    let next = {
        let mut ws = state.workspace.write();
        if ws.presets.len() <= 1 {
            return Err("cannot delete the last remaining preset".into());
        }
        ws.presets.retain(|p| p.id != preset_id);
        if ws.config.active_preset_id == preset_id {
            if let Some(first) = ws.presets.first() {
                ws.config.active_preset_id = first.id.clone();
            }
        }
        ws.clone()
    };
    state.persist_workspace().map_err(|e| e.to_string())?;
    let _ = refresh_tray_menu(&app);
    let _ = sync_global_shortcuts(&app);
    Ok(next)
}

#[tauri::command]
pub fn update_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: AppConfig,
) -> Result<(WorkspaceState, Vec<String>), String> {
    let (cam_changed, sink_changed, next) = {
        let mut ws = state.workspace.write();
        let cam_changed = ws.config.camera_device_id != config.camera_device_id;
        let sink_changed = ws.config.vcam_backend != config.vcam_backend;
        ws.config = config;
        (cam_changed, sink_changed, ws.clone())
    };
    if cam_changed {
        state.engine.mark_camera_dirty();
    }
    if sink_changed {
        state.engine.mark_sink_dirty();
    }
    state.persist_workspace().map_err(|e| e.to_string())?;
    let warnings = sync_global_shortcuts(&app);
    Ok((next, warnings))
}

#[tauri::command]
pub fn set_vcam_live(
    app: AppHandle,
    state: State<'_, AppState>,
    live: bool,
) -> Result<EngineTelemetry, String> {
    state.engine.set_vcam_live(live);
    let _ = refresh_tray_menu(&app);
    // If user went offline and had a deferred update waiting, emit prompt to restart cleanly
    if !live && state.updater.should_restart_on_offline() {
        let _ = app.emit("stagecam://deferred-update-ready", ());
    }
    Ok(state.engine.telemetry())
}

#[tauri::command]
pub fn list_cameras() -> Vec<CameraDeviceInfo> {
    list_camera_devices()
}

#[tauri::command]
pub fn list_sinks() -> Vec<SinkDiagnostic> {
    diagnose_sinks()
}

#[tauri::command]
pub async fn setup_ffmpeg() -> Result<FfmpegStatus, String> {
    let path = tokio::task::spawn_blocking(ensure_ffmpeg_available)
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    Ok(FfmpegStatus {
        available: true,
        path: Some(path.to_string_lossy().to_string()),
    })
}

#[tauri::command]
pub async fn download_ai_model(
    app: AppHandle,
    state: State<'_, AppState>,
    tier: AiModelTier,
) -> Result<Vec<ModelStatus>, String> {
    let mgr = state.model_manager.clone();
    let app_clone = app.clone();
    mgr.download_model(tier, move |progress| {
        let _ = app_clone.emit("stagecam://model-download-progress", progress);
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(mgr.statuses())
}

#[tauri::command]
pub async fn cache_remote_asset(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
) -> Result<String, String> {
    let cache = state.asset_cache.clone();
    let app_clone = app.clone();
    let path = cache
        .fetch_to_cache(&url, move |progress| {
            let _ = app_clone.emit("stagecam://asset-cache-progress", &progress.url);
        })
        .await
        .map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn export_presets_zip(
    state: State<'_, AppState>,
    output_path: String,
    include_large_videos: bool,
) -> Result<usize, String> {
    let presets = state.workspace.read().presets.clone();
    let manifest = export_presets_bundle(
        &presets,
        &PathBuf::from(output_path),
        ExportOptions {
            include_large_videos,
            ..ExportOptions::default()
        },
    )
    .map_err(|e| e.to_string())?;
    Ok(manifest.presets.len())
}

#[tauri::command]
pub fn import_presets_zip(
    app: AppHandle,
    state: State<'_, AppState>,
    input_path: String,
) -> Result<WorkspaceState, String> {
    let imported = import_presets_bundle(&PathBuf::from(input_path), &state.imported_assets_dir)
        .map_err(|e| e.to_string())?;
    let next = {
        let mut ws = state.workspace.write();
        for preset in imported.presets {
            if let Some(existing) = ws.presets.iter_mut().find(|p| p.id == preset.id) {
                *existing = preset;
            } else {
                ws.presets.push(preset);
            }
        }
        ws.clone()
    };
    state.persist_workspace().map_err(|e| e.to_string())?;
    let _ = refresh_tray_menu(&app);
    let _ = sync_global_shortcuts(&app);
    Ok(next)
}

#[tauri::command]
pub async fn check_for_updates(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<UpdateStatus, String> {
    // Check if the configured updater pubkey is still the placeholder before hitting GitHub
    let pubkey_opt = app
        .config()
        .plugins
        .0
        .get("updater")
        .and_then(|v| v.get("pubkey"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if UpdaterCoordinator::is_placeholder_pubkey(pubkey_opt) {
        let st = UpdateStatus::NotConfigured {
            reason: "Auto-update signing key not configured yet. Follow docs/RELEASE_SETUP.md to generate a free Ed25519 keypair and publish your first GitHub Release.".into(),
        };
        state.updater.set_status(st.clone());
        return Ok(st);
    }

    state.updater.set_status(UpdateStatus::Checking);
    let _ = app.emit("stagecam://update-status", state.updater.status());

    let updater = match app.updater() {
        Ok(u) => u,
        Err(e) => {
            let st = UpdateStatus::Error {
                message: e.to_string(),
            };
            state.updater.set_status(st.clone());
            return Ok(st);
        }
    };

    match updater.check().await {
        Ok(Some(update)) => {
            let st = UpdateStatus::Available {
                current_version: state.updater.current_version().to_string(),
                version: update.version,
                notes: update.body,
                pub_date: update.date.map(|d| d.to_string()),
            };
            state.updater.set_status(st.clone());
            let _ = app.emit("stagecam://update-status", st.clone());
            Ok(st)
        }
        Ok(None) => {
            let st = UpdateStatus::UpToDate {
                current_version: state.updater.current_version().to_string(),
            };
            state.updater.set_status(st.clone());
            let _ = app.emit("stagecam://update-status", st.clone());
            Ok(st)
        }
        Err(e) => {
            let st = UpdateStatus::Error {
                message: e.to_string(),
            };
            state.updater.set_status(st.clone());
            let _ = app.emit("stagecam://update-status", st.clone());
            Ok(st)
        }
    }
}

#[tauri::command]
pub async fn download_and_install_update(
    app: AppHandle,
    state: State<'_, AppState>,
    defer_if_on_air: bool,
) -> Result<UpdateStatus, String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
        let st = UpdateStatus::UpToDate {
            current_version: state.updater.current_version().to_string(),
        };
        state.updater.set_status(st.clone());
        return Ok(st);
    };

    let target_version = update.version.clone();
    let app_prog = app.clone();
    let mut downloaded = 0u64;

    update
        .download_and_install(
            move |chunk_len, total_bytes| {
                downloaded += chunk_len as u64;
                let _ = app_prog.emit(
                    "stagecam://update-status",
                    UpdateStatus::Downloading {
                        version: target_version.clone(),
                        downloaded_bytes: downloaded,
                        total_bytes,
                    },
                );
            },
            || {},
        )
        .await
        .map_err(|e| e.to_string())?;

    if defer_if_on_air && state.engine.is_vcam_live() {
        state
            .updater
            .mark_deferred_until_offline(update.version.clone());
        let st = state.updater.status();
        let _ = app.emit("stagecam://update-status", st.clone());
        return Ok(st);
    }

    // Gracefully stop the virtual camera sink before restarting into the updated app
    state.engine.set_vcam_live(false);
    state.updater.clear_deferred_restart();
    app.restart();
}
