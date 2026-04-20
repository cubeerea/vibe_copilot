---
phase: 1
slug: daemon-foundation
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-04-19
---

# Phase 1 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo nextest (Rust) |
| **Config file** | `crates/daemon/Cargo.toml` — Wave 0 installs nextest |
| **Quick run command** | `cargo nextest run -p vibe-daemon --lib` |
| **Full suite command** | `cargo nextest run --workspace` |
| **Estimated runtime** | ~15 seconds |

---

## Sampling Rate

- **After every task commit:** Run `cargo nextest run -p vibe-daemon --lib`
- **After every plan wave:** Run `cargo nextest run --workspace`
- **Before `/gsd:verify-work`:** Full suite must be green
- **Max feedback latency:** 15 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|-----------|-------------------|-------------|--------|
| 1-01-01 | 01 | 1 | DAEM-01,06 | unit | `cargo nextest run -p vibe-daemon test_uds_bind` | ❌ W0 | ⬜ pending |
| 1-01-02 | 01 | 1 | DAEM-02,03 | unit | `cargo nextest run -p vibe-daemon test_hook_parse` | ❌ W0 | ⬜ pending |
| 1-01-03 | 01 | 2 | DAEM-05 | integration | `cargo nextest run -p vibe-daemon test_jsonl_tail` | ❌ W0 | ⬜ pending |
| 1-01-04 | 01 | 3 | METR-01,02 | integration | `cargo nextest run -p vibe-daemon test_status_poll` | ❌ W0 | ⬜ pending |
| 1-01-05 | 01 | 3 | METR-03 | unit | `cargo nextest run -p vibe-daemon test_context_window` | ❌ W0 | ⬜ pending |
| 1-01-06 | 01 | 3 | METR-04 | unit | `cargo nextest run -p vibe-daemon test_tokens_per_min` | ❌ W0 | ⬜ pending |
| 1-01-07 | 01 | 3 | METR-06,07 | unit | `cargo nextest run -p vibe-daemon test_tool_tracking` | ❌ W0 | ⬜ pending |
| 1-01-08 | 01 | 4 | DAEM-01..06 | e2e | `cargo nextest run -p vibe-daemon --test e2e_daemon` | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `crates/daemon/tests/e2e_daemon.rs` — end-to-end test stubs (daemon start → hook → JSONL → dump)
- [ ] `crates/daemon/src/hooks/mod.rs` — unit test stubs for each hook payload type
- [ ] `crates/daemon/src/metrics/mod.rs` — unit test stubs for metrics computation
- [ ] `crates/daemon/src/jsonl/mod.rs` — unit test stubs for JSONL parsing
- [ ] `.cargo/nextest.toml` — nextest config with test-threads = 4, timeout = 30s
- [ ] `cargo install cargo-nextest` — install nextest if not present

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Daemon survives CC session restart without daemon restart | DAEM-06 | Requires live CC session | Start daemon, run CC session, end session, start new CC session, verify daemon re-attaches and logs new session_id |
| Hook events fire within 200ms | DAEM-02 | Requires live CC session timing | Attach timestamps in hook binary, check log delta from hook fire to daemon receipt |
| `--dump` output updates live | METR-01..07 | Requires live CC session | Run `vibe-copilot --dump <session_id>` in a terminal, perform actions in CC, observe updates |
| `rate_limits` absent for API-mode users handled gracefully | METR-01,02 | Requires API-mode CC session | Run daemon with API-mode CC session, verify HUD shows "N/A" not crash |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 15s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
