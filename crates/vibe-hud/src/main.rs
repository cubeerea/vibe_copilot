#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod daemon_client;
mod tray;
mod window_modes;

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::subscribe_metrics,
            commands::set_display_mode,
            commands::build_graph,
            commands::read_artifact_file,
        ])
        .run(tauri::generate_context!())
        .expect("error running vibe-hud");
}
