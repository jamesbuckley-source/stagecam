mod commands;
mod engine;
mod hotkeys;
mod preview_server;
mod tray;
mod updater;

use anyhow::Result;
use engine::StudioEngine;
use parking_lot::RwLock;
use preview_server::{PreviewFrameSlot, PreviewServer};
use stagecam_media::AssetCache;
use stagecam_schema::WorkspaceState;
use stagecam_vision::ModelManager;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{Manager, WindowEvent};
use updater::UpdaterCoordinator;

pub struct AppState {
    pub workspace: Arc<RwLock<WorkspaceState>>,
    pub workspace_file: PathBuf,
    pub imported_assets_dir: PathBuf,
    pub asset_cache: AssetCache,
    pub model_manager: ModelManager,
    pub preview_server: PreviewServer,
    pub engine: StudioEngine,
    pub updater: UpdaterCoordinator,
}

impl AppState {
    pub fn persist_workspace(&self) -> Result<()> {
        if let Some(parent) = self.workspace_file.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(&*self.workspace.read())?;
        fs::write(&self.workspace_file, json)?;
        Ok(())
    }
}

fn load_or_default_workspace(path: &PathBuf) -> WorkspaceState {
    if let Ok(bytes) = fs::read(path) {
        if let Ok(state) = serde_json::from_slice::<WorkspaceState>(&bytes) {
            if !state.presets.is_empty() {
                return state;
            }
        }
    }
    WorkspaceState::default()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,stagecam=debug".into()),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let app_data = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("stagecam"));
            fs::create_dir_all(&app_data)?;

            let workspace_file = app_data.join("workspace.json");
            let imported_assets_dir = app_data.join("imported_assets");
            let cache_dir = app_data.join("remote_cache");
            let models_dir = app_data.join("models");

            let workspace = Arc::new(RwLock::new(load_or_default_workspace(&workspace_file)));
            let asset_cache = AssetCache::new(cache_dir)?;
            let model_manager = ModelManager::new(models_dir)?;

            let preview_slot = Arc::new(RwLock::new(PreviewFrameSlot::default()));
            let preview_server = PreviewServer::start(preview_slot.clone())?;
            let engine = StudioEngine::start(
                workspace.clone(),
                preview_slot,
                asset_cache.clone(),
                model_manager.clone(),
            );
            let updater = UpdaterCoordinator::new(app.package_info().version.to_string());

            app.manage(AppState {
                workspace,
                workspace_file,
                imported_assets_dir,
                asset_cache,
                model_manager,
                preview_server,
                engine,
                updater,
            });

            if let Err(err) = tray::setup_tray(app.handle()) {
                tracing::warn!("System tray unavailable in this environment: {err}");
            }
            let warnings = hotkeys::sync_global_shortcuts(app.handle());
            for w in warnings {
                tracing::warn!("{w}");
            }

            // Minimize to menu bar / system tray on window close while virtual camera is live
            if let Some(main_win) = app.get_webview_window("main") {
                let handle = app.handle().clone();
                main_win.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        let state = handle.state::<AppState>();
                        if state.engine.is_vcam_live() {
                            api.prevent_close();
                            if let Some(win) = handle.get_webview_window("main") {
                                let _ = win.hide();
                            }
                        }
                    }
                });
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_bootstrap,
            commands::get_telemetry,
            commands::set_active_preset,
            commands::upsert_preset,
            commands::delete_preset,
            commands::update_config,
            commands::set_vcam_live,
            commands::list_cameras,
            commands::list_sinks,
            commands::setup_ffmpeg,
            commands::download_ai_model,
            commands::cache_remote_asset,
            commands::export_presets_zip,
            commands::import_presets_zip,
            commands::check_for_updates,
            commands::download_and_install_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running StageCam");
}
