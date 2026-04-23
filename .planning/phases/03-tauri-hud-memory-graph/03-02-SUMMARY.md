---
phase: 03-tauri-hud-memory-graph
plan: "02"
subsystem: tauri
tags: [tauri, window-modes, positioner, vibrancy, store, sidebar, overlay, menubar]

# Dependency graph
requires:
  - phase: 03-01
    provides: main.rs Tauri builder with store/positioner/window-state plugins registered

provides:
  - window_modes::apply_menubar: compact 360x480 popup snapped to TrayCenter, no decorations
  - window_modes::apply_sidebar: full-height panel snapped to LeftCenter via tauri-plugin-positioner
  - window_modes::apply_overlay: frameless always-on-top click-through with vibrancy blur on macOS
  - window_modes::set_overlay_interactive: toggles cursor event passthrough for alert/idle transitions
  - commands::set_display_mode: matches mode string, calls apply_*, persists to tauri-plugin-store
  - commands::get_display_mode: returns stored mode or "menubar" default
  - main.rs startup: restores persisted display mode from store via tauri::async_runtime::spawn

affects:
  - 03-03: frontend display mode switcher calls set_display_mode / get_display_mode from this plan
  - 03-04: Svelte dashboard may call set_overlay_interactive when alerts fire
  - 03-07: overlay mode is the flagship "unobtrusive" mode showcased in final integration

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "apply_overlay uses #[cfg(target_os = \"macos\")] guard for window_vibrancy — vibrancy fallback not true transparency (tauri#13415)"
    - "set_display_mode persists mode to tauri-plugin-store settings.json via StoreExt"
    - "Startup mode restore uses tauri::async_runtime::spawn (not tokio::spawn)"
    - "apply_sidebar uses current_monitor() to get screen height for full-height panel"

key-files:
  created: []
  modified:
    - crates/vibe-hud/src/window_modes.rs
    - crates/vibe-hud/src/commands.rs
    - crates/vibe-hud/src/main.rs

key-decisions:
  - "Overlay mode uses vibrancy blur (not set_transparent) — true transparency fails in production DMG builds (tauri#13415)"
  - "Display mode persisted to tauri-plugin-store settings.json key 'display_mode'; default on missing key is 'menubar'"
  - "use tauri::Manager import required in commands.rs for get_webview_window — not auto-imported"
  - "TrayCenter available in tauri-plugin-positioner 2.3.1 — no fallback needed"

# Metrics
duration: 8min
completed: 2026-04-23
---

# Phase 3 Plan 02: HUD Display Modes — Sidebar, Overlay, Menubar Summary

**Three HUD display modes implemented in window_modes.rs with set_display_mode command persisting user choice to tauri-plugin-store; mode restored on app startup**

## Performance

- **Duration:** ~8 min
- **Started:** 2026-04-23T07:08:00Z
- **Completed:** 2026-04-23T07:15:59Z
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments

- `window_modes.rs` implemented from scratch with four functions:
  - `apply_menubar`: compact 360x480 popup, `TrayCenter` snap, no decorations, not always-on-top
  - `apply_sidebar`: full monitor height at 320px width, `LeftCenter` snap via `tauri_plugin_positioner::Position`
  - `apply_overlay`: frameless, always-on-top, `ignore_cursor_events(true)`, vibrancy blur on macOS under `#[cfg(target_os = "macos")]` (no `set_transparent` — tauri#13415 workaround)
  - `set_overlay_interactive`: toggles cursor passthrough for alert/idle transitions
- `commands.rs` `set_display_mode` fully implemented: mode string matched to `apply_*`, result persisted to `settings.json` via `tauri_plugin_store::StoreExt`
- `commands::get_display_mode` added: reads stored mode, returns `"menubar"` when key absent
- `main.rs` updated: `get_display_mode` registered in `invoke_handler!`; startup closure restores persisted mode via `tauri::async_runtime::spawn`

## Task Commits

1. **Task 1: window_modes.rs** - `3fe6351`
2. **Task 2: set_display_mode command + main.rs** - `01c76f5`

## Files Created/Modified

- `crates/vibe-hud/src/window_modes.rs` — created; apply_menubar/apply_sidebar/apply_overlay/set_overlay_interactive
- `crates/vibe-hud/src/commands.rs` — set_display_mode full implementation, get_display_mode added, Manager + StoreExt imports added
- `crates/vibe-hud/src/main.rs` — get_display_mode registered, startup mode restore block added via tauri::async_runtime::spawn

## Decisions Made

- **Vibrancy over transparency:** `apply_overlay` uses `window_vibrancy::apply_vibrancy` with `NSVisualEffectMaterial::HudWindow`, NOT `set_transparent(true)`. True transparency is broken in production macOS DMG builds (tauri#13415). The vibrancy blur is the primary overlay appearance from day one.
- **TrayCenter confirmed available:** `tauri-plugin-positioner 2.3.1` exports `Position::TrayCenter` — no fallback to `TopRight` needed.
- **Manager import required in commands.rs:** `get_webview_window` is a method from the `tauri::Manager` trait. Without the import the compiler emits E0599 with a hint to add `use tauri::Manager`. Fixed as Rule 1 auto-fix.
- **Store default is "menubar":** `get_display_mode` uses `unwrap_or_else(|| "menubar".to_string())` for the missing-key case, matching the app's initial state.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Added `use tauri::Manager` import to commands.rs**
- **Found during:** Task 2 first build attempt
- **Issue:** `app.get_webview_window("hud")` produced E0599 — `Manager` trait not in scope in commands.rs
- **Fix:** Added `use tauri::Manager;` import to commands.rs
- **Files modified:** `crates/vibe-hud/src/commands.rs`
- **Commit:** `01c76f5` (included in same task commit)

## Verification Results

- `cargo build -p vibe-hud`: exits 0 (2 expected dead_code warnings for functions used in later plans)
- `grep tokio::spawn crates/vibe-hud/src/`: zero actual tokio::spawn calls (only a doc comment)
- `apply_vibrancy` inside `#[cfg(target_os = "macos")]` block confirmed
- `cargo nextest run -p vibe-hud`: 3/3 tests passed

## Next Phase Readiness

- `set_display_mode` and `get_display_mode` are ready for frontend integration in Plan 03 (Svelte mode switcher)
- `set_overlay_interactive` is available for alert system in Plan 04/05
- Overlay vibrancy behavior must be verified in a production DMG build (not dev mode)

---
*Phase: 03-tauri-hud-memory-graph*
*Completed: 2026-04-23*
