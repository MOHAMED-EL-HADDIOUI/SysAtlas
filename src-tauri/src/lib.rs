//! SysAtlas Tauri application entry point.
//!
//! The heavy lifting lives in the `sysatlas-core` crate; this layer only wires
//! commands to the webview, manages long-lived sampler engines, and keeps the
//! capability surface minimal (see `capabilities/default.json`).

mod commands;
mod state;

use state::AppState;
use sysatlas_core::snapshots::SnapshotStore;
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // A second launch focuses the existing window instead of opening
            // another instance.
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("could not resolve the app data directory: {e}"))?;
            std::fs::create_dir_all(&data_dir)
                .map_err(|e| format!("could not create the app data directory: {e}"))?;
            let store = SnapshotStore::new(data_dir.join("snapshots"));
            app.manage(AppState::new(
                store,
                data_dir.to_string_lossy().into_owned(),
                env!("CARGO_PKG_VERSION").to_string(),
            ));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::system_snapshot,
            commands::live_metrics,
            commands::process_list,
            commands::run_diagnostics,
            commands::export_report,
            commands::save_snapshot,
            commands::list_snapshots,
            commands::load_snapshot,
            commands::delete_snapshot,
            commands::compare_snapshots,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SysAtlas");
}
