use tauri::ipc::Channel;
use vibe_core::SessionSnapshot;

#[tauri::command]
pub async fn subscribe_metrics(
    _channel: Channel<SessionSnapshot>,
    _app: tauri::AppHandle,
) -> Result<(), String> {
    // TODO: implement in Plan 02
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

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
