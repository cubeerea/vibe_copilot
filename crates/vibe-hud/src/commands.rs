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

/// VIZ-01: Build graph data from .planning/phases/*/ artifact files.
/// Reads the filesystem directly — no daemon graph.json dependency (Phase 4).
/// Returns JSON matching @xyflow/svelte node/edge format.
#[tauri::command]
pub async fn build_graph(planning_dir: String) -> Result<serde_json::Value, String> {
    use std::path::PathBuf;

    let phases_dir = PathBuf::from(&planning_dir).join("phases");

    if !phases_dir.exists() {
        return Ok(serde_json::json!({ "nodes": [], "edges": [] }));
    }

    let mut phase_dirs: Vec<PathBuf> = std::fs::read_dir(&phases_dir)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();

    phase_dirs.sort(); // Sort for consistent ordering (01 before 02)

    let mut nodes: Vec<serde_json::Value> = Vec::new();
    let mut edges: Vec<serde_json::Value> = Vec::new();

    let phase_x_step = 400.0_f64;
    let artifact_y_step = 40.0_f64;

    for (phase_idx, phase_path) in phase_dirs.iter().enumerate() {
        let phase_dir_name = phase_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown");

        let phase_node_id = format!("phase-{}", phase_dir_name);
        let phase_label = phase_dir_name.to_string();

        // Collect .md artifact files
        let mut artifact_files: Vec<PathBuf> = std::fs::read_dir(phase_path)
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().map(|ext| ext == "md").unwrap_or(false))
            .collect();
        artifact_files.sort();

        let phase_height = (artifact_files.len() as f64 * artifact_y_step + 60.0).max(120.0);

        // Phase cluster node
        nodes.push(serde_json::json!({
            "id": phase_node_id,
            "type": "phaseGroup",
            "position": { "x": phase_idx as f64 * phase_x_step, "y": 0.0 },
            "data": {
                "label": phase_label,
                "phaseId": phase_dir_name,
            },
            "style": format!("width: 320px; height: {}px;", phase_height as u32),
        }));

        // Artifact child nodes (position relative to parent origin)
        for (art_idx, artifact_path) in artifact_files.iter().enumerate() {
            let file_name = artifact_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown");
            let art_node_id = format!("art-{}-{}", phase_dir_name, file_name.replace('.', "-"));

            nodes.push(serde_json::json!({
                "id": art_node_id,
                "parentId": phase_node_id,
                "type": "artifact",
                "position": { "x": 20.0, "y": 50.0 + art_idx as f64 * artifact_y_step },
                "data": {
                    "path": artifact_path.to_string_lossy(),
                    "label": file_name,
                },
            }));
        }

        // Edge to next phase
        if phase_idx + 1 < phase_dirs.len() {
            let next_dir = &phase_dirs[phase_idx + 1];
            let next_name = next_dir.file_name().and_then(|n| n.to_str()).unwrap_or("next");
            edges.push(serde_json::json!({
                "id": format!("e-{}-to-{}", phase_dir_name, next_name),
                "source": phase_node_id,
                "target": format!("phase-{}", next_name),
            }));
        }
    }

    Ok(serde_json::json!({ "nodes": nodes, "edges": edges }))
}

/// VIZ-02: Read a .md artifact file and return its content.
/// Called lazily when a node is clicked — NOT preloaded at graph build time.
#[tauri::command]
pub async fn read_artifact_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read {path}: {e}"))
}

/// Resolve the active project's .planning directory.
///
/// Resolution order (v1 strategy):
///   1. VIBE_PLANNING_DIR env var — set by launcher script or dev runner.
///      Example: `VIBE_PLANNING_DIR=/Users/me/Code/myproject/.planning vibe-hud`
///   2. Walk up from CWD, looking for the first ancestor containing `.planning/`.
///      Works reliably when the binary is launched from a terminal in the project dir.
///   3. Err — frontend catches and renders empty graph instead of silently using wrong dir.
///
/// macOS app bundle note: bundles set CWD to `/` which fails the walk-up check, so
/// VIBE_PLANNING_DIR must be provided by the .app launcher or a settings screen (Phase 4+).
#[tauri::command]
pub async fn get_planning_dir() -> Result<String, String> {
    // 1. Env var override — highest priority, works in any context.
    if let Ok(dir) = std::env::var("VIBE_PLANNING_DIR") {
        let path = std::path::PathBuf::from(&dir);
        if path.exists() {
            return Ok(path.to_string_lossy().to_string());
        }
        // Env var set but path missing — treat as configuration error, not fallthrough.
        return Err(format!("VIBE_PLANNING_DIR is set to '{dir}' but the directory does not exist"));
    }

    // 2. Walk up from CWD looking for a .planning/ directory.
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let mut candidate = cwd.as_path();
    loop {
        let planning = candidate.join(".planning");
        if planning.is_dir() {
            return Ok(planning.to_string_lossy().to_string());
        }
        match candidate.parent() {
            Some(parent) => candidate = parent,
            None => break,
        }
    }

    Err("Could not locate .planning directory. Set VIBE_PLANNING_DIR env var or launch from inside a GSD project.".to_string())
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
