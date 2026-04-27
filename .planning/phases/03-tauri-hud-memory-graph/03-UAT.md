---
status: testing
phase: 03-tauri-hud-memory-graph
source: 03-01-SUMMARY.md, 03-02-SUMMARY.md, 03-03-SUMMARY.md, 03-04-SUMMARY.md, 03-05-SUMMARY.md, 03-06-SUMMARY.md
started: 2026-04-23T08:00:00Z
updated: 2026-04-23T08:30:00Z
---

## Current Test
<!-- OVERWRITE each test - shows where we are -->

number: 2
name: Tray Toggle — Show/Hide
expected: |
  Left-click the tray icon — the HUD window appears. Left-click again — the HUD window hides. The toggle works reliably on repeated clicks.
awaiting: rebuild + retest

## Tests

### 1. System Tray Icon
expected: Launch vibe-hud. A tray icon appears in the macOS menu bar. The icon label shows the current session usage % (e.g. "72%") or a placeholder when no session is active.
result: pass

### 2. Tray Toggle — Show/Hide
expected: Left-click the tray icon — the HUD window appears. Left-click again — the HUD window hides. The toggle works reliably on repeated clicks.
result: [issue-fixed] — click did nothing; root cause: MouseButtonState::Up filter never matched on macOS (NSStatusBarButton fires Down, not Up). Fixed in tray.rs — removed state filter. Needs rebuild to verify.

### 3. Menubar Mode
expected: In the HUD, switch to Menubar mode (or launch fresh — default is menubar). The window appears as a compact 360×480 popup anchored below the tray icon area. No window chrome/decorations visible.
result: [pending]

### 4. Sidebar Mode
expected: Switch to Sidebar mode. The window snaps to the left screen edge at full monitor height, 320px wide. It stays attached to the left edge even when other windows are open.
result: [pending]

### 5. Overlay Mode — Vibrancy + Always-on-Top
expected: Switch to Overlay mode. The window is frameless, always on top of other windows, and shows a frosted glass / vibrancy blur effect (not an opaque white box). It does NOT have window decorations.
result: [pending]

### 6. Overlay Click-through
expected: While in Overlay mode, try clicking on an application behind the HUD window. Clicks pass through to the underlying app — the HUD does not capture mouse events when idle.
result: [pending]

### 7. Display Mode Persistence
expected: Switch to Sidebar mode (or any non-default mode). Quit and relaunch vibe-hud. The app opens in Sidebar mode — the last chosen display mode was restored from settings.
result: [pending]

### 8. Dashboard: All 7 Panels Visible
expected: Open the HUD dashboard. Seven panels are visible: session usage bar, weekly rate-limit bar, context window bar, tokens/min sparkline, current phase label, active MCP tool label, and (if no active session) placeholder text like "–" or "No active phase". All panels render without errors.
result: [pending]

### 9. CostPanel API Mode Gate
expected: Set `api_mode: false` in `~/.vibe-copilot/settings.json` (or equivalent store key) and relaunch. The cost panel is not visible in the dashboard. Set `api_mode: true` and relaunch — the cost panel appears.
result: [pending]

### 10. Alert: Amber Flash at 80% Session Usage
expected: When session token usage reaches 80%, the HUD root and session bar flash amber 3 times (a brief pulsing animation). The animation stops after 3 cycles and does not loop indefinitely.
result: [pending]

### 11. Alert: Red Pulse at 90% Session Usage
expected: When session token usage reaches 90%, the HUD root and session bar continuously pulse red until usage drops below 90%. The animation is a persistent looping pulse, not a one-shot flash.
result: [pending]

### 12. Context Bar Info Badge
expected: When context window usage reaches 50% or above, a small static amber dot / info badge appears on the context bar. The badge has no animation — it is a static indicator. Below 50%, the badge is not visible.
result: [pending]

### 13. Audio Chime on Alert
expected: After making at least one tray click (user gesture required by Web Audio API), trigger a session alert (reach 80% or 90% usage in a test/dev session). An audio chime plays — amber tone at 80%, red tone at 90%. The chime plays once per transition, not continuously.
result: [pending]

### 14. Mute Control
expected: Find the mute button in the HUD. Toggle mute on. Trigger an alert (session at 80%+). The visual flash/pulse animation still fires, but no audio chime plays. Toggle mute off — chimes resume on the next alert transition.
result: [pending]

### 15. Cost Alert Thresholds
expected: With api_mode enabled, the CostPanel shows two number inputs for alert thresholds (e.g., 80% and 90% cost levels). Changing a value and dismissing focus (blur) persists the value — reload the app and the threshold inputs show the saved values.
result: [pending]

### 16. Memory Graph — Phase Clusters
expected: The MemoryGraph panel is visible in the dashboard (below the metric panels). It shows the phases from `.planning/phases/*/` as labeled cluster nodes. Each phase cluster contains child artifact nodes (PLAN.md, SUMMARY.md, etc.). The graph is interactive — you can pan and zoom.
result: [pending]

### 17. Active Phase Highlight
expected: In the memory graph, the currently active phase cluster is highlighted with a green border. Other phase clusters do not have the green highlight. The highlight matches the phase currently stored in the session snapshot.
result: [pending]

### 18. Artifact Viewer
expected: In the memory graph, click on an artifact node (e.g., a PLAN.md or SUMMARY.md child node). An inline viewer opens showing the markdown file's content. Close the viewer — the graph returns to normal view without losing pan/zoom position.
result: [pending]

## Summary

total: 18
passed: 0
issues: 0
pending: 18
skipped: 0

## Gaps

[none yet]
