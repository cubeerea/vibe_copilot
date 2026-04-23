use std::time::Duration;

use tauri::ipc::Channel;
use vibe_core::SessionSnapshot;
use vibe_ipc::{DaemonRequest, DaemonResponse};

use crate::daemon_client::DaemonClient;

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
    _mode: String,
    _app: tauri::AppHandle,
) -> Result<(), String> {
    // TODO: implement in Plan 03
    Ok(())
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
    #[test]
    fn test_set_display_mode_stub() {
        // Placeholder — real test created in Plan 03
    }

    #[test]
    fn test_build_graph_stub() {
        // Placeholder — real test created in Plan 06
    }

    #[test]
    fn test_read_artifact_stub() {
        // Placeholder — real test created in Plan 06
    }
}
