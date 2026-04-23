#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod daemon_client;
mod tray;
mod window_modes;

use tauri::Manager;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_positioner::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .setup(|app| {
            let tray = tray::build_tray(app.handle())?;
            // Store tray handle in app state so commands can update the label
            app.manage(std::sync::Arc::new(tokio::sync::Mutex::new(tray)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::subscribe_metrics,
            commands::set_display_mode,
            commands::build_graph,
            commands::read_artifact_file,
            commands::update_tray_pct,
        ])
        .run(tauri::generate_context!())
        .expect("error running vibe-hud");
}
