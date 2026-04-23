#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod daemon_client;
mod tray;
mod window_modes;

use tauri::Manager;
use tauri_plugin_store::StoreExt;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_positioner::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .setup(|app| {
            let tray = tray::build_tray(app.handle())?;
            // Store tray handle in app state so commands can update the label
            app.manage(std::sync::Arc::new(tokio::sync::Mutex::new(tray)));

            // Restore persisted display mode on startup
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Ok(store) = handle.store("settings.json") {
                    let mode = store
                        .get("display_mode")
                        .and_then(|v| v.as_str().map(String::from))
                        .unwrap_or_else(|| "menubar".to_string());
                    if let Some(win) = handle.get_webview_window("hud") {
                        match mode.as_str() {
                            "sidebar" => {
                                let _ = window_modes::apply_sidebar(&win);
                            }
                            "overlay" => {
                                let _ = window_modes::apply_overlay(&win);
                            }
                            _ => {
                                let _ = window_modes::apply_menubar(&win);
                            }
                        }
                    }
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::subscribe_metrics,
            commands::set_display_mode,
            commands::get_display_mode,
            commands::build_graph,
            commands::read_artifact_file,
            commands::update_tray_pct,
            commands::get_planning_dir,
        ])
        .run(tauri::generate_context!())
        .expect("error running vibe-hud");
}
