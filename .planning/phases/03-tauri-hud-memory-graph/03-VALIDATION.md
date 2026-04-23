---
phase: 3
slug: tauri-hud-memory-graph
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-04-22
---

# Phase 3 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust: cargo nextest (existing); Frontend: Vitest (Wave 0 install) |
| **Config file** | `crates/vibe-hud/ui/vitest.config.ts` — Wave 0 creates this |
| **Quick run command** | `cargo nextest run -p vibe-core -p vibe-hud` |
| **Full suite command** | `cargo nextest run -p vibe-core -p vibe-hud && cd crates/vibe-hud/ui && npm run test` |
| **Estimated runtime** | ~20 seconds (Rust) + ~5 seconds (Vitest) |

---

## Sampling Rate

- **After every task commit:** Run `cargo nextest run -p vibe-core -p vibe-hud`
- **After every plan wave:** Run full suite: `cargo nextest run -p vibe-core -p vibe-hud && cd crates/vibe-hud/ui && npm run test`
- **Before `/gsd:verify-work`:** Full suite must be green + manual smoke test of all three display modes on macOS (production DMG)
- **Max feedback latency:** ~25 seconds (Rust + Vitest combined)

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|-----------|-------------------|-------------|--------|
| 3-W0-01 | 00 | 0 | HUD-04 | unit (Vitest) | `cd crates/vibe-hud/ui && npm run test -- Dashboard` | ❌ Wave 0 | ⬜ pending |
| 3-W0-02 | 00 | 0 | HUD-05, ALRT-06 | unit (Vitest) | `cd crates/vibe-hud/ui && npm run test -- CostPanel` | ❌ Wave 0 | ⬜ pending |
| 3-W0-03 | 00 | 0 | ALRT-01..05 | unit (Vitest) | `cd crates/vibe-hud/ui && npm run test -- alerts` | ❌ Wave 0 | ⬜ pending |
| 3-W0-04 | 00 | 0 | ALRT-04, ALRT-05 | unit (Vitest) | `cd crates/vibe-hud/ui && npm run test -- audio` | ❌ Wave 0 | ⬜ pending |
| 3-W0-05 | 00 | 0 | VIZ-01, VIZ-03 | unit (Vitest) | `cd crates/vibe-hud/ui && npm run test -- MemoryGraph` | ❌ Wave 0 | ⬜ pending |
| 3-W0-06 | 00 | 0 | ALRT-03 | unit (Vitest) | `cd crates/vibe-hud/ui && npm run test -- ContextBar` | ❌ Wave 0 | ⬜ pending |
| 3-W0-07 | 00 | 0 | METR-05 | unit (Rust) | `cargo nextest run -p vibe-core test_cost_usd` | ❌ Wave 0 | ⬜ pending |
| 3-W0-08 | 00 | 0 | VIZ-01, VIZ-02 | unit (Rust) | `cargo nextest run -p vibe-hud test_build_graph test_read_artifact` | ❌ Wave 0 | ⬜ pending |
| 3-W0-09 | 00 | 0 | HUD-06 | integration (Rust) | `cargo nextest run -p vibe-hud test_set_display_mode` | ❌ Wave 0 | ⬜ pending |
| 3-01-01 | 01 | 1 | HUD-01 | manual | Launch app, verify tray icon shows usage % | N/A | ⬜ pending |
| 3-01-02 | 01 | 1 | HUD-02 | manual | Switch to sidebar mode, verify screen-edge snap | N/A | ⬜ pending |
| 3-01-03 | 01 | 1 | HUD-03 | manual | Switch to overlay mode, verify click-through in production DMG | N/A | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `crates/vibe-hud/ui/vitest.config.ts` — Vitest config for Svelte component tests
- [ ] `crates/vibe-hud/ui/src/tests/Dashboard.test.ts` — stub tests for HUD-04
- [ ] `crates/vibe-hud/ui/src/tests/CostPanel.test.ts` — stub tests for HUD-05, ALRT-06
- [ ] `crates/vibe-hud/ui/src/tests/alerts.test.ts` — stub tests for ALRT-01..05
- [ ] `crates/vibe-hud/ui/src/tests/audio.test.ts` — stub tests for ALRT-04, ALRT-05
- [ ] `crates/vibe-hud/ui/src/tests/MemoryGraph.test.ts` — stub tests for VIZ-01, VIZ-03
- [ ] `crates/vibe-hud/ui/src/tests/ContextBar.test.ts` — stub tests for ALRT-03
- [ ] `crates/vibe-core/src/pricing.rs` — `cost_usd()` function + unit tests for METR-05
- [ ] `crates/vibe-hud/src/commands.rs` — test stubs for `build_graph`, `read_artifact`, `set_display_mode`
- [ ] Framework install: `cd crates/vibe-hud/ui && npm install vitest @testing-library/svelte jsdom`

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Menubar icon shows live usage % + tray text updates | HUD-01 | Requires macOS display server + system tray | Launch app, start CC session, verify tray shows `{N}%` |
| Sidebar snaps to screen edge, persists across restarts | HUD-02 | Requires display + window positioning | Switch to sidebar mode, move window, relaunch, verify position restored |
| Overlay is click-through when idle, opaque on alert | HUD-03 | Requires display; tauri#13415 means production DMG test mandatory | Build production DMG, launch overlay mode, verify vibrancy blur visible |
| Audio chime plays at 80%/90% (first sound after tray click) | ALRT-04 | AudioContext requires user gesture; cannot be headless-tested | Trigger 80% threshold after clicking tray once, verify chime plays |
| Overlay mode in production DMG (tauri#13415 smoke test) | HUD-03 | Known open bug — must test in bundle, not dev mode | Build `tauri build --bundles dmg`, mount DMG, verify overlay appearance |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 30s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
