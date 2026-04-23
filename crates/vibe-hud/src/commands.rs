use std::time::Duration;

use tauri::ipc::Channel;
use tauri::Manager;
use tauri_plugin_store::StoreExt;
use vibe_core::SessionSnapshot;
use vibe_ipc::{DaemonRequest, DaemonResponse};

use crate::daemon_client::DaemonClient;
use crate::window_modes;

/// Stream live `SessionSnapshot` frames to the frontend over a Tauri Channel.
///
/// Returns immediately — the polling loop runs in a background task spawned via
/// `tauri::async_runtime::spawn` (NOT `tokio::spawn` — Tauri owns the runtime).
/// Reconnects automatically when the daemon is unavailable, with 2-second backoff.
#[tauri::command]
pub async fn subscribe_metrics(
    channel: Channel<SessionSnapshot>,
    _app: tauri::AppHandle,
) -> Result<(), String> {
    tauri::async_runtime::spawn(async move {
        loop {
            match DaemonClient::connect().await {
                Ok(mut client) => {
                    // Get the most recently active session ID
                    if client.send(DaemonRequest::GetSnapshot).await.is_err() {
                        tokio::time::sleep(Duration::from_secs(2)).await;
                        continue;
                    }
                    let session_id = match client.recv().await {
                        Ok(DaemonResponse::Snapshot(snap)) => snap.session_id,
                        _ => {
                            tokio::time::sleep(Duration::from_secs(2)).await;
                            continue;
                        }
                    };

                    // Subscribe to live snapshot dump for this session
                    if client
                        .send(DaemonRequest::SubscribeDump { session_id })
                        .await
                        .is_err()
                    {
                        tokio::time::sleep(Duration::from_secs(2)).await;
                        continue;
                    }

                    // Forward each snapshot frame to the frontend channel
                    loop {
                        match client.recv().await {
                            Ok(DaemonResponse::Snapshot(snap)) => {
                                let _ = channel.send(*snap);
                            }
                            Ok(_) => {}
                            Err(_) => break, // Connection lost — reconnect via outer loop
                        }
                    }
                }
                Err(_) => {
                    // Daemon not running — retry after backoff
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            }
        }
    });
    Ok(()) // Returns immediately; loop runs in background
}

#[tauri::command]
pub async fn set_display_mode(
    mode: String,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let window = app
        .get_webview_window("hud")
        .ok_or_else(|| "HUD window not found".to_string())?;

    match mode.as_str() {
        "menubar" => window_modes::apply_menubar(&window).map_err(|e| e.to_string())?,
        "sidebar" => window_modes::apply_sidebar(&window).map_err(|e| e.to_string())?,
        "overlay" => window_modes::apply_overlay(&window).map_err(|e| e.to_string())?,
        other => return Err(format!("Unknown display mode: {other}")),
    }

    // Persist to store so the mode survives app restart
    let store = app
        .store("settings.json")
        .map_err(|e| e.to_string())?;
    store.set("display_mode", serde_json::json!(mode));
    store.save().map_err(|e| e.to_string())?;

    Ok(())
}

#[tauri::command]
pub async fn get_display_mode(app: tauri::AppHandle) -> Result<String, String> {
    let store = app.store("settings.json").map_err(|e| e.to_string())?;
    let mode = store
        .get("display_mode")
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_else(|| "menubar".to_string());
    Ok(mode)
}

#[tauri::command]
pub async fn build_graph(
    _planning_dir: String,
) -> Result<serde_json::Value, String> {
    // TODO: implement in Plan 06
    Ok(serde_json::json!({"nodes":[],"edges":[]}))
}

#[tauri::command]
pub async fn read_artifact_file(
    _path: String,
) -> Result<String, String> {
    // TODO: implement in Plan 06
    Ok(String::new())
}

/// Update the tray icon label with the current session usage percentage.
///
/// Called from the frontend after each channel snapshot arrives.
#[tauri::command]
pub fn update_tray_pct(pct: Option<f32>, app: tauri::AppHandle) {
    if let Some(tray) = app.tray_by_id("main") {
        crate::tray::update_tray_label(&tray, pct);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_set_display_mode_stub() {
        // Integration test requires a running Tauri app with the "hud" WebviewWindow.
        // In a real integration test:
        //   1. invoke set_display_mode("sidebar") → window snaps to left edge
        //   2. invoke get_display_mode() → returns "sidebar"
        //   3. invoke set_display_mode("unknown") → returns Err("Unknown display mode: unknown")
        //   4. invoke set_display_mode("menubar") → get_display_mode() returns "menubar"
        // Cannot be tested in unit context; verified manually in running app.
    }

    #[tokio::test]
    async fn test_build_graph_empty_dir() {
        let tmp = TempDir::new().unwrap();
        let phases = tmp.path().join("phases");
        std::fs::create_dir_all(&phases).unwrap();
        let result = build_graph(tmp.path().to_string_lossy().to_string()).await.unwrap();
        assert_eq!(result["nodes"].as_array().unwrap().len(), 0);
    }

    #[tokio::test]
    async fn test_build_graph_nonexistent_planning_dir() {
        let result = build_graph("/nonexistent/planning".to_string()).await.unwrap();
        assert_eq!(result["nodes"].as_array().unwrap().len(), 0);
    }

    #[tokio::test]
    async fn test_build_graph_single_phase_with_artifacts() {
        let tmp = TempDir::new().unwrap();
        let phase_dir = tmp.path().join("phases").join("01-daemon-foundation");
        std::fs::create_dir_all(&phase_dir).unwrap();
        std::fs::write(phase_dir.join("01-PLAN.md"), "# Plan").unwrap();
        std::fs::write(phase_dir.join("01-RESEARCH.md"), "# Research").unwrap();

        let result = build_graph(tmp.path().to_string_lossy().to_string()).await.unwrap();
        let nodes = result["nodes"].as_array().unwrap();

        // 1 phase node + 2 artifact nodes = 3
        assert_eq!(nodes.len(), 3);

        let phase_node = nodes.iter().find(|n| n["type"] == "phaseGroup").unwrap();
        assert_eq!(phase_node["id"], "phase-01-daemon-foundation");

        let artifact_nodes: Vec<_> = nodes.iter().filter(|n| n["type"] == "artifact").collect();
        assert_eq!(artifact_nodes.len(), 2);
        // Artifact nodes must have parentId matching phase node id
        for art in &artifact_nodes {
            assert_eq!(art["parentId"], "phase-01-daemon-foundation");
        }
    }

    #[tokio::test]
    async fn test_build_graph_edges_between_phases() {
        let tmp = TempDir::new().unwrap();
        for phase in &["01-alpha", "02-beta"] {
            let dir = tmp.path().join("phases").join(phase);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("plan.md"), "").unwrap();
        }
        let result = build_graph(tmp.path().to_string_lossy().to_string()).await.unwrap();
        let edges = result["edges"].as_array().unwrap();
        assert_eq!(edges.len(), 1);
        assert_eq!(edges[0]["source"], "phase-01-alpha");
        assert_eq!(edges[0]["target"], "phase-02-beta");
    }

    #[tokio::test]
    async fn test_read_artifact_file_success() {
        let tmp = TempDir::new().unwrap();
        let file = tmp.path().join("test.md");
        std::fs::write(&file, "# Hello").unwrap();
        let content = read_artifact_file(file.to_string_lossy().to_string()).await.unwrap();
        assert_eq!(content, "# Hello");
    }

    #[tokio::test]
    async fn test_read_artifact_file_missing() {
        let result = read_artifact_file("/nonexistent/file.md".to_string()).await;
        assert!(result.is_err());
    }
}
