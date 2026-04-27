//! System tray setup and label update for vibe-hud.

use tauri::{
    tray::{MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

/// Build and register the system tray icon.
///
/// - Left-click toggles the `hud` window visible/hidden.
/// - Label defaults to "–" (em dash) until the first snapshot arrives.
pub fn build_tray(app: &AppHandle) -> tauri::Result<TrayIcon> {
    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| tauri::Error::InvalidIcon(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "no default window icon configured",
        )))?;

    TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip("–")
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            // Forward every event to the positioner so TrayCenter is always safe to call.
            tauri_plugin_positioner::on_tray_event(tray.app_handle(), &event);

            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(win) = app.get_webview_window("hud") {
                    if win.is_visible().unwrap_or(false) {
                        let _ = win.hide();
                    } else {
                        crate::window_modes::position_at_tray(&win);
                        let _ = win.show();
                        let _ = win.set_focus();
                    }
                }
            }
        })
        .build(app)
}

/// Update the tray icon label to reflect the current session usage percentage.
///
/// - `Some(pct)` formats as e.g. "72%"
/// - `None` shows "–" (em dash — daemon not connected)
///
/// On macOS: calls `set_title` so the text appears in the menu bar beside the icon.
/// All platforms: calls `set_tooltip` as the cross-platform fallback.
pub fn update_tray_label(tray: &TrayIcon, pct: Option<f32>) {
    let label = match pct {
        Some(p) => format!("{:.0}%", p),
        None => "\u{2013}".to_string(), // em dash: –
    };

    #[cfg(target_os = "macos")]
    let _ = tray.set_title(Some(&label));

    let _ = tray.set_tooltip(Some(&label));
}
