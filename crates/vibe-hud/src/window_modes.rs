use tauri_plugin_positioner::{Position, WindowExt};

/// Menubar mode: compact popup, anchored near tray icon, no decoration.
/// This is the default mode. Window snaps back to a small size.
pub fn apply_menubar(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    window.set_decorations(false)?;
    window.set_always_on_top(false)?;
    window.set_ignore_cursor_events(false)?;
    window.set_size(tauri::Size::Logical(tauri::LogicalSize {
        width: 360.0,
        height: 480.0,
    }))?;
    // Menubar: position near tray icon
    window.move_window(Position::TrayCenter)?;
    Ok(())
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

/// Called by alert system to make overlay interactive (opaque on alert).
pub fn set_overlay_interactive(
    window: &tauri::WebviewWindow,
    interactive: bool,
) -> tauri::Result<()> {
    window.set_ignore_cursor_events(!interactive)?;
    Ok(())
}
