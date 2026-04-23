---
phase: 03-tauri-hud-memory-graph
plan: "03"
subsystem: ui
tags: [svelte5, svelte-runes, vitest, jsdom, testing-library, dashboard, hud]

requires:
  - phase: 03-tauri-hud-memory-graph plan 00
    provides: reactive store (sessionPct, weeklyPct, contextPct, tokensPm, costUsd, currentPhaseId, contextInfoBadge)
  - phase: 03-tauri-hud-memory-graph plan 01
    provides: Channel API for snapshot streaming, app.svelte shell, tray

provides:
  - 7 Svelte 5 panel components consuming the reactive snapshot store
  - Dashboard.svelte root orchestrating all panels
  - Passing Vitest tests for HUD-04 (Dashboard) and HUD-05 (CostPanel)
  - Fixed vitest.config.ts enabling Svelte 5 component rendering in jsdom

affects:
  - 03-04 (alerts/audio Plan 05 which adds CSS alert classes to panels)
  - 03-05 (memory graph Plan 06 which adds MemoryGraph panel to Dashboard)

tech-stack:
  added:
    - vitest ^3 (upgraded from ^2 — v3 uses project's Vite 6, v2 bundled Vite 5 causing conditions API mismatch)
    - svelteTesting() plugin from @testing-library/svelte/vite (required for Svelte 5 browser entry in jsdom)
  patterns:
    - Svelte 5 Runes: $props(), $derived(), $state(), $effect() in all panel components
    - Conditional render with {#if visible} (not CSS display:none) for CostPanel API mode gate
    - Rolling sparkline buffer: tokensHistory sliced to last 60 values via $effect in Dashboard
    - vitest.config.ts must set resolve.conditions:['node'] so svelteTesting() can insert 'browser' before it

key-files:
  created:
    - crates/vibe-hud/ui/src/Dashboard.svelte
    - crates/vibe-hud/ui/src/panels/SessionBar.svelte
    - crates/vibe-hud/ui/src/panels/WeeklyBar.svelte
    - crates/vibe-hud/ui/src/panels/ContextBar.svelte
    - crates/vibe-hud/ui/src/panels/Sparkline.svelte
    - crates/vibe-hud/ui/src/panels/PhaseLabel.svelte
    - crates/vibe-hud/ui/src/panels/ToolInFlight.svelte
    - crates/vibe-hud/ui/src/panels/CostPanel.svelte
  modified:
    - crates/vibe-hud/ui/src/app.svelte (mounts Dashboard, starts Channel stream)
    - crates/vibe-hud/ui/src/tests/Dashboard.test.ts (stubs → real assertions)
    - crates/vibe-hud/ui/src/tests/CostPanel.test.ts (stubs → real assertions)
    - crates/vibe-hud/ui/vitest.config.ts (add svelteTesting, resolve.conditions, setupFiles)
    - crates/vibe-hud/ui/package.json (vitest ^2 → ^3)

key-decisions:
  - "vitest ^3 required over ^2: v2 bundles Vite 5, conflicting with @sveltejs/vite-plugin-svelte 5.x which needs Vite 6. v3 uses the project's Vite 6."
  - "svelteTesting() from @testing-library/svelte/vite inserts 'browser' before 'node' in resolve.conditions — the ONLY reliable way to get Svelte's index-client.js (not index-server.js) in vitest/jsdom"
  - "resolve.conditions must include 'node' in user config so svelteTesting() can find it and insert 'browser'; without 'node' in the user array, the plugin is a no-op"
  - "CostPanel uses {#if visible} conditional render — test asserts querySelector('.cost-panel') is null, which CSS display:none would not satisfy"

patterns-established:
  - "Panel contract: each panel takes only the specific derived values it needs as $props(), never the raw snapshot"
  - "Rolling buffer pattern: $effect watches snapshot changes, appends to array, slices to N"
  - "Mock pattern for store.svelte.ts in tests: vi.mock('../store.svelte', () => ({ sessionPct: 75, ... })) — avoids Svelte 5 rune execution in JSDOM"

requirements-completed:
  - HUD-04
  - HUD-05

duration: 90min
completed: 2026-04-23
---

# Phase 03 Plan 03: HUD Panels + Dashboard Summary

**7 Svelte 5 panel components (SessionBar, WeeklyBar, ContextBar, Sparkline, PhaseLabel, ToolInFlight, CostPanel) + Dashboard root wired to reactive store, with 7 passing Vitest tests (HUD-04/HUD-05)**

## Performance

- **Duration:** ~90 min
- **Started:** 2026-04-23T06:05:00Z
- **Completed:** 2026-04-23T07:38:09Z
- **Tasks:** 1 (TDD: RED → GREEN)
- **Files modified:** 14

## Accomplishments

- Built 7 panel components using Svelte 5 Runes ($props, $derived, $effect)
- Dashboard.svelte orchestrates all panels from the reactive store
- app.svelte now mounts Dashboard and streams metrics via Channel API
- Fixed the Svelte/vitest/jsdom resolution chain that prevented any Svelte 5 component rendering in tests
- Dashboard.test.ts: 4/4 passing; CostPanel.test.ts: 3/3 passing

## Task Commits

1. **Task 1: Dashboard root + 7 panel components** — `35e5a5a` (feat)

## Files Created/Modified

- `crates/vibe-hud/ui/src/Dashboard.svelte` — Root layout importing all 7 panels, manages apiMode + tokensHistory
- `crates/vibe-hud/ui/src/panels/SessionBar.svelte` — Session usage bar with % label or "–" for null
- `crates/vibe-hud/ui/src/panels/WeeklyBar.svelte` — Weekly rate limit bar
- `crates/vibe-hud/ui/src/panels/ContextBar.svelte` — Context window bar + info badge at ≥50%
- `crates/vibe-hud/ui/src/panels/Sparkline.svelte` — Tokens/min sparkline via sparkline-svelte
- `crates/vibe-hud/ui/src/panels/PhaseLabel.svelte` — Current phase name or "No active phase"
- `crates/vibe-hud/ui/src/panels/ToolInFlight.svelte` — Active MCP tool name or "—"
- `crates/vibe-hud/ui/src/panels/CostPanel.svelte` — API cost panel, conditionally rendered with {#if visible}
- `crates/vibe-hud/ui/src/app.svelte` — Updated to mount Dashboard + start Channel metrics stream
- `crates/vibe-hud/ui/src/tests/Dashboard.test.ts` — SessionBar and PhaseLabel assertions
- `crates/vibe-hud/ui/src/tests/CostPanel.test.ts` — CostPanel visibility + formatting assertions
- `crates/vibe-hud/ui/vitest.config.ts` — Added svelteTesting(), setupFiles, resolve.conditions fix
- `crates/vibe-hud/ui/package.json` — vitest ^2 → ^3
- `crates/vibe-hud/ui/package-lock.json` — lockfile update

## Decisions Made

- **vitest v3 over v2:** vitest 2.x bundles its own Vite 5 which conflicts with @sveltejs/vite-plugin-svelte 5.x (requires Vite 6). vitest 3.x dropped the bundled Vite and uses the project's Vite 6.
- **svelteTesting() required:** The only way to make `from 'svelte'` resolve to `index-client.js` (DOM APIs) instead of `index-server.js` (SSR) in vitest/jsdom. The plugin inserts `browser` before `node` in `resolve.conditions`.
- **resolve.conditions: ['node'] in vitest.config:** svelteTesting()'s `addBrowserCondition` only activates if `node` is already in the user config's conditions array. Without it, the plugin is a no-op.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Discovered separate vitest.config.ts taking precedence over vite.config.ts**
- **Found during:** Task 1 (test verification)
- **Issue:** Plan instructed configuring tests in `vite.config.ts` but a `vitest.config.ts` existed from Plan 00 and was taking precedence. All vite.config.ts changes were invisible to vitest.
- **Fix:** Updated `vitest.config.ts` directly with `svelteTesting()`, `resolve.conditions: ['node']`, `setupFiles`, and upgraded vitest to v3.
- **Files modified:** `vitest.config.ts`, `package.json`
- **Verification:** Tests pass after changes applied to the correct config file.
- **Committed in:** 35e5a5a

**2. [Rule 3 - Blocking] Svelte resolves to SSR entry (index-server.js) in jsdom tests**
- **Found during:** Task 1 (GREEN phase)
- **Issue:** `@testing-library/svelte-core` imports `from 'svelte'`. Vite's exports map resolver uses `node` condition by default (not `browser`), picking `index-server.js`, which throws `lifecycle_function_unavailable` when `mount()` is called.
- **Fix:** Root cause: vitest's internal `vitest:project` plugin sets `resolve.conditions: ['node']`; `svelteTesting()` inserts `browser` before `node` but only if `node` is already in the USER config. Solution: set `resolve.conditions: ['node']` in `vitest.config.ts` + add `svelteTesting()`.
- **Files modified:** `vitest.config.ts`
- **Verification:** Debug shows resolved conditions `["browser","node","node","development|production","svelte"]`; tests pass.
- **Committed in:** 35e5a5a

---

**Total deviations:** 2 auto-fixed (both Rule 3 - blocking)
**Impact on plan:** Both fixes were required to run tests at all. No scope creep.

## Issues Encountered

- vitest v2 (bundled Vite 5) + @sveltejs/vite-plugin-svelte v5 (requires Vite 6): `configEnvironment` hook and `defaultClientConditions` not available in Vite 5. Upgrading to vitest v3 resolved this.
- The `svelteTesting()` plugin's `addBrowserCondition` is only a no-op guard — it won't add `browser` unless `node` is already present. This is undocumented and required careful debugging.

## Next Phase Readiness

- All 7 panels are live and consuming store data — Plan 04 (alerts/audio) can now add CSS alert classes and sound triggers to existing panels
- Plan 05 (memory graph) can add `<MemoryGraph>` as an 8th panel in `Dashboard.svelte`
- The Vitest setup is now proven and future panel tests follow the same mock pattern

## Self-Check: PASSED

All created files verified on disk. Task commit 35e5a5a verified in git log.

---
*Phase: 03-tauri-hud-memory-graph*
*Completed: 2026-04-23*
