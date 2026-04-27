use tauri_plugin_positioner::{Position, WindowExt};

/// Menubar mode: compact popup, no decoration.
/// Does NOT position near tray — call `position_at_tray` separately after the
/// tray event is forwarded to the positioner (otherwise panics at startup).
pub fn apply_menubar(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    window.set_decorations(false)?;
    window.set_always_on_top(false)?;
    window.set_ignore_cursor_events(false)?;
    window.set_size(tauri::Size::Logical(tauri::LogicalSize {
        width: 360.0,
        height: 480.0,
    }))?;
    Ok(())
}

/// Move window to just below the tray icon. Only safe to call after the
/// positioner has seen at least one tray event via `on_tray_event`.
pub fn position_at_tray(window: &tauri::WebviewWindow) {
    let _ = window.move_window(Position::TrayCenter);
}

/// Sidebar mode: tall panel snapped to left screen edge, persistent.
pub fn apply_sidebar(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    window.set_decorations(false)?;
    window.set_always_on_top(false)?;
    window.set_ignore_cursor_events(false)?;
    // Full screen height, fixed width
    if let Ok(monitor) = window.current_monitor() {
        if let Some(monitor) = monitor {
            let h = monitor.size().height;
            window.set_size(tauri::Size::Physical(tauri::PhysicalSize {
                width: 320,
                height: h,
            }))?;
        }
    }
    window.move_window(Position::LeftCenter)?;
    Ok(())
}

/// Overlay mode: frameless, always-on-top, click-through when idle.
/// Uses vibrancy blur instead of true transparency (workaround for tauri#13415).
/// Must be tested in production DMG — dev mode may appear differently.
pub fn apply_overlay(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    window.set_decorations(false)?;
    window.set_always_on_top(true)?;
    window.set_ignore_cursor_events(true)?; // idle: clicks pass through
    window.set_size(tauri::Size::Logical(tauri::LogicalSize {
        width: 280.0,
        height: 200.0,
    }))?;

    // Apply vibrancy blur — primary overlay appearance (not true transparency).
    // CRITICAL: do NOT call set_transparent(true) — fails in production DMG (tauri#13415).
    #[cfg(target_os = "macos")]
    {
        window_vibrancy::apply_vibrancy(
            window,
            window_vibrancy::NSVisualEffectMaterial::HudWindow,
            None,
            None,
        )
        .unwrap_or_else(|e| tracing::warn!("apply_vibrancy failed: {e}"));
    }

    Ok(())
}

