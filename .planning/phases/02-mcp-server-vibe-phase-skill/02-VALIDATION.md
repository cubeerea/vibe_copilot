---
phase: 2
slug: mcp-server-vibe-phase-skill
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-04-22
---

# Phase 2 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo nextest (existing from Phase 1) |
| **Config file** | `.cargo/nextest.toml` (existing) |
| **Quick run command** | `cargo nextest run -p vibe-ipc -p vibe-daemon --lib` |
| **Full suite command** | `cargo nextest run` |
| **Estimated runtime** | ~15 seconds |

---

## Sampling Rate

- **After every task commit:** Run `cargo nextest run -p vibe-ipc -p vibe-daemon --lib`
- **After every plan wave:** Run `cargo nextest run`
- **Before `/gsd:verify-work`:** Full suite must be green
- **Max feedback latency:** 15 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|-----------|-------------------|-------------|--------|
| 2-01-* | 01 | 1 | DAEM-04 | unit | `cargo nextest run -p vibe-ipc --lib tests` | ❌ Wave 0 | ⬜ pending |
| 2-02-* | 02 | 1 | DAEM-04, METR-08 | unit | `cargo nextest run -p vibe-daemon --lib session::tests::phase_start_sets_current_phase` | ❌ Wave 0 | ⬜ pending |
| 2-03-* | 03 | 2 | DAEM-04 | e2e | `cargo nextest run -p vibe-mcp --test e2e_mcp` | ❌ Wave 0 | ⬜ pending |
| 2-04-* | 04 | 3 | METR-08 | e2e | `cargo nextest run -p vibe-daemon --test e2e_daemon::dump_shows_current_phase` | ❌ Wave 0 | ⬜ pending |
| 2-05-* | 05 | 3 | SKIL-01, SKIL-02, SKIL-03 | smoke | `python3 -c "import yaml; yaml.safe_load(open('skills/vibe-phase/SKILL.md').read().split('---')[1])"` | ❌ Wave 0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `crates/vibe-mcp/` — new crate scaffold (Cargo.toml, src/main.rs, src/server.rs, src/uds_client.rs)
- [ ] `crates/vibe-mcp/tests/e2e_mcp.rs` — e2e tests covering DAEM-04 (all 4 tools: phase_start, phase_complete, request_compact, session_state)
- [ ] `crates/vibe-daemon/tests/e2e_daemon.rs` — extend with `dump_shows_current_phase` test (METR-08)
- [ ] `crates/vibe-daemon/src/session.rs` — extend `#[cfg(test)]` with `phase_start_sets_current_phase` (METR-08)
- [ ] `skills/vibe-phase/SKILL.md` — covers SKIL-01/02/03 (file existence + frontmatter parseable)

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| `claude mcp add` registers vibe-mcp in `~/.claude.json` and vibe-mcp appears in `claude mcp list` | DAEM-04 | Requires live CC CLI and user-scope MCP registration | Run `claude mcp add -s user vibe-phase -- /path/to/vibe-mcp --session-id <uuid>` then `claude mcp list` |
| Claude calls `phase_start` and `phase_complete` at sensible boundaries without prompting after installing SKILL.md | SKIL-01, SKIL-02 | Requires live Claude Code session with skill installed | Install `skills/vibe-phase/SKILL.md` to `.claude/skills/vibe-phase/SKILL.md`, start CC session, observe tool calls in transcript |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 15s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
