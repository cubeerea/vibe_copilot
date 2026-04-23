---
phase: 03-tauri-hud-memory-graph
plan: "01"
subsystem: tauri
tags: [tauri, tauri-v2, uds, ipc, tray-icon, interprocess, channel-api]

# Dependency graph
requires:
  - phase: 03-00
    provides: vibe-hud crate scaffold with stub files for commands.rs, daemon_client.rs, tray.rs

provides:
  - DaemonClient: connect/send/recv over UDS using LengthDelimitedCodec + interprocess
  - subscribe_metrics Tauri command streaming SessionSnapshot frames over Channel API
  - build_tray() system tray with left-click toggle show/hide for hud window
  - update_tray_label() with macOS set_title + cross-platform set_tooltip
  - update_tray_pct Tauri command for frontend-driven tray label updates
  - main.rs full Tauri builder with store, positioner, window-state plugins registered

affects:
  - 03-02: window_modes.rs (apply_sidebar/apply_overlay) builds on same Tauri builder setup
  - 03-03: display mode switching reads window registered in this plan
  - 03-04: Svelte dashboard frontend connects to subscribe_metrics channel established here

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "DaemonClient uses Framed<LocalSocketStream, LengthDelimitedCodec> — same pattern as vibe-cli/dump.rs"
    - "subscribe_metrics returns Ok(()) immediately; polling loop runs in tauri::async_runtime::spawn"
    - "Tray label update via frontend invoke(update_tray_pct) rather than parallel Rust loop"
    - "update_tray_label uses #[cfg(target_os = macos)] for set_title; set_tooltip for all platforms"

key-files:
  created: []
  modified:
    - crates/vibe-hud/src/daemon_client.rs
    - crates/vibe-hud/src/commands.rs
    - crates/vibe-hud/src/tray.rs
    - crates/vibe-hud/src/main.rs

key-decisions:
  - "Tray label update is frontend-driven (update_tray_pct command) not Rust-loop-driven — simpler than Arc<Mutex<TrayIcon>> channel polling, frontend already has snapshot"
  - "DaemonClient::get_or_latest_session uses GetSnapshot to discover active session ID — matches plan spec for single-session v1"
  - "subscribe_metrics reconnect backoff is 2 seconds — fast enough to recover from daemon restart without hammering socket"
  - "daemon_socket_path respects VIBE_SOCKET_PATH env var override for test isolation — mirrors daemon behavior"

patterns-established:
  - "tauri::async_runtime::spawn for all background tasks from Tauri commands (never tokio::spawn)"
  - "DaemonClient framing: serde_json to bytes, send via SinkExt, recv via StreamExt — same as vibe-daemon ingress"

requirements-completed:
  - HUD-01

# Metrics
duration: 5min
completed: 2026-04-23
---

# Phase 3 Plan 01: vibe-hud IPC Spine + System Tray Summary

**DaemonClient UDS client + subscribe_metrics Channel command + system tray with live usage % display wired into full Tauri builder**

## Performance

- **Duration:** 5 min
- **Started:** 2026-04-23T07:05:33Z
- **Completed:** 2026-04-23T07:10:28Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments

- `DaemonClient` implemented with `connect/send/recv/get_or_latest_session` using `LengthDelimitedCodec` over UDS (same pattern as `vibe-cli/dump.rs`)
- `subscribe_metrics` Tauri command streams live `SessionSnapshot` frames to the frontend via Channel API — returns immediately, reconnects with 2-second backoff
- `build_tray()` creates system tray with left-click show/hide toggle for the `hud` window; `update_tray_label()` shows "72%" on macOS via `set_title` and as tooltip everywhere
- `main.rs` wires full Tauri builder: store, positioner, window-state plugins + all 5 commands registered

## Task Commits

Both tasks were already committed in the Plan 00 fix commit (previous session completed the work):

1. **Task 1: DaemonClient UDS implementation + subscribe_metrics command** - `57965b9` (fix/feat)
2. **Task 2: System tray + main.rs Tauri builder** - `57965b9` (fix/feat)

**Plan metadata:** (this SUMMARY commit)

## Files Created/Modified

- `crates/vibe-hud/src/daemon_client.rs` - DaemonClient with connect/send/recv/get_or_latest_session; daemon_socket_path() respects VIBE_SOCKET_PATH env var
- `crates/vibe-hud/src/commands.rs` - subscribe_metrics with tauri::async_runtime::spawn reconnect loop; update_tray_pct command for frontend-driven label updates
- `crates/vibe-hud/src/tray.rs` - build_tray() with on_tray_icon_event left-click toggle; update_tray_label() with #[cfg(target_os = "macos")] guard on set_title
- `crates/vibe-hud/src/main.rs` - Full Tauri builder with tauri-plugin-store, tauri-plugin-positioner, tauri-plugin-window-state, tray setup in .setup(), all 5 commands in invoke_handler!

## Decisions Made

- **Tray label is frontend-driven:** `update_tray_pct` command called by frontend after each channel snapshot rather than a parallel Rust polling loop. The frontend already has the snapshot data — no need to maintain a second Arc<Mutex<TrayIcon>> across thread boundaries.
- **2-second reconnect backoff:** Fast enough to recover from daemon restarts without hammering the socket. Daemon not running is expected during development; HUD should silently retry.
- **VIBE_SOCKET_PATH env var respected in daemon_client.rs:** Mirrors vibe-daemon behavior for test isolation — allows tests to use a non-default socket path.

## Deviations from Plan

None - plan executed exactly as written. The implementation was present in the previous session's commit `57965b9` which fixed compilation issues discovered in Plan 00. All code paths match the plan spec.

## Issues Encountered

- **tauri::Error::InvalidIcon type mismatch:** Plan 00's commit included `Box<io::Error>` but Tauri 2.10.3 expects `io::Error` directly. Fixed in the same commit.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- `DaemonClient` provides the IPC spine for all subsequent plans
- `subscribe_metrics` is ready for frontend integration in Plan 04 (Svelte dashboard)
- System tray is functional; overlay/sidebar window modes are implemented in Plan 02
- `window_modes.rs` remains a stub — Plan 02 implements apply_menubar/apply_sidebar/apply_overlay

---
*Phase: 03-tauri-hud-memory-graph*
*Completed: 2026-04-23*
