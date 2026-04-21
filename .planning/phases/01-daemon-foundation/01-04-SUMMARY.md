---
phase: 01-daemon-foundation
plan: 04
subsystem: daemon/dump,daemon/e2e
tags: [dump-cli, e2e-tests, subscribe-dump, uds-client, process-tests]
dependency_graph:
  requires: ["01-01", "01-02", "01-03"]
  provides: ["dump-cli", "e2e-test-harness", "subscribe-dump-handler"]
  affects: ["ingress-handler", "session-actor"]
tech_stack:
  added: ["tempfile (e2e test tempdir)", "tokio::process (daemon subprocess spawning)"]
  patterns: ["VIBE_SOCKET_PATH env override for test isolation", "Drop impl kills subprocess", "lock-then-clone to avoid holding Mutex across await"]
key_files:
  created:
    - crates/vibe-daemon/src/dump.rs
    - crates/vibe-daemon/tests/e2e_daemon.rs
  modified:
    - crates/vibe-daemon/src/hooks/server.rs
    - crates/vibe-daemon/src/lib.rs
    - crates/vibe-daemon/src/main.rs
    - crates/vibe-cli/src/main.rs
    - crates/vibe-daemon/Cargo.toml
decisions:
  - "SubscribeDump handler: clone ActorHandle out of Mutex scope BEFORE awaiting oneshot — holding Mutex<RegistryHandle> across .await deadlocks concurrent hook ingress"
  - "DUMP_INTERVAL_MS env var (default 500ms, set to 100ms in tests) makes snapshot streaming speed configurable"
  - "TestDaemon Drop impl calls start_kill() to prevent process leaks in nextest"
  - "VIBE_SOCKET_PATH env override allows e2e tests to use tempdir sockets without colliding with live daemon"
metrics:
  duration_minutes: 20
  completed_date: "2026-04-21"
requirements_covered:
  - DAEM-01
  - DAEM-02
  - DAEM-03
  - DAEM-05
  - DAEM-06
  - METR-01
  - METR-02
  - METR-03
  - METR-04
  - METR-06
  - METR-07
---

# Phase 1 Plan 4: Wave 4 — Dump CLI + E2E Integration Tests Summary

dump CLI (`run_dump`) + real e2e integration tests using spawned daemon subprocess + SubscribeDump streaming handler with deadlock-safe mutex pattern.

## What Was Built

### Task 1: dump.rs + SubscribeDump Handler + VIBE_SOCKET_PATH Override

**`crates/vibe-daemon/src/dump.rs`**
- `run_dump(session_id_str)` connects to the daemon UDS, sends `DaemonRequest::SubscribeDump`, reads frames in a loop
- Uses `writeln!(stdout, ...)` + `flush()` — never `println!` — for deterministic JSONL output
- Timeout of 3s on initial connection attempt

**`crates/vibe-daemon/src/hooks/server.rs`**
- `SubscribeDump` handler now streams periodic snapshots instead of just acking
- Critical mutex fix: `ActorHandle` (mpsc::Sender) is cloned while holding the lock; lock is released before `.await`ing the oneshot response — prevents deadlock under concurrent hook ingress
- Interval controlled by `DUMP_INTERVAL_MS` env var (default 500ms)
- `daemon_socket_fs_path()` now checks `VIBE_SOCKET_PATH` env var for test isolation
- Import of `std::time::Duration` added for the sleep loop

**`crates/vibe-daemon/src/lib.rs`** — exports `run_dump`

**`crates/vibe-daemon/src/main.rs`** — `Commands::Dump` now calls `vibe_daemon::run_dump()`

**`crates/vibe-cli/src/main.rs`** — `Commands::Dump` now calls `vibe_daemon::run_dump()`

### Task 2: E2E Integration Tests

**`crates/vibe-daemon/tests/e2e_daemon.rs`** — 6 real tests replacing the 3 `#[ignore]` stubs:

| Test | Requirements | What it proves |
|------|-------------|----------------|
| `e2e_daemon_starts_and_accepts_connections` | DAEM-01 | Daemon binds UDS socket and responds to Ping with Ack |
| `e2e_session_start_hook_creates_session` | DAEM-02, DAEM-03 | SessionStart hook routes to actor; snapshot shows hooks_received=1 |
| `e2e_pre_post_tool_use_pair` | METR-06, METR-07 | PreToolUse → active_tool_calls=1; PostToolUse → active_tool_calls=0, active_tool=None |
| `e2e_two_sessions_are_isolated` | DAEM-03 | PreToolUse on session A doesn't affect session B |
| `e2e_stale_socket_cleaned_up` | DAEM-01 | Daemon replaces a stale file at socket path and accepts connections |
| `e2e_daemon_survives_session_end_and_new_session` | DAEM-06 | Daemon stays alive after session A goes quiet; registers session B; both queryable |

**Test harness:**
- `TestDaemon::spawn()` — starts daemon binary with `VIBE_SOCKET_PATH` in tempdir, polls until socket exists (max 2s)
- `TestDaemon::Drop` — calls `start_kill()` so nextest never marks tests as LEAKY
- `DUMP_INTERVAL_MS=100` in tests — speeds up snapshot delivery for tight timing windows
- `send_hook()` — sends raw JSON frame matching vibe-hook wire format
- `get_snapshot()` — connects, sends SubscribeDump, reads first Snapshot frame (3s timeout)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Missing `use interprocess::local_socket::traits::tokio::Stream as _`**
- Found during: Task 1 (dump.rs), Task 2 (e2e_daemon.rs)
- Issue: `Stream::connect()` is a trait method — without the trait in scope, `E0599` fires
- Fix: Added `use interprocess::local_socket::traits::tokio::Stream as _` to both files
- The plan's example code omitted this import (same pattern as server.rs uses `use interprocess::local_socket::tokio::prelude::*` which brings it in transitively)

**2. [Rule 1 - Bug] `to_fs_name()` takes ownership of PathBuf — can't call on `self.socket_path` or in loop**
- Found during: Task 2 (e2e_daemon.rs)
- Issue: `ToFsName::to_fs_name(self)` moves the receiver; calling on `&self.socket_path` or inside a loop triggers E0507/E0382
- Fix: `.clone()` the PathBuf before calling `to_fs_name()`

**3. [Rule 2 - Missing] `Drop` impl for `TestDaemon` to kill subprocess**
- Found during: Task 2 — nextest marked `e2e_stale_socket_cleaned_up` as LEAKY (daemon not killed)
- Fix: Added `impl Drop for TestDaemon { fn drop(&mut self) { let _ = self.proc.start_kill(); } }` and changed `_proc` to `proc`; also added explicit kill to the stale socket test before assertion

**4. [Rule 3 - Blocking] `Framed<_, LengthDelimitedCodec>` item type mismatch in dump.rs**
- Found during: Task 1 — `framed.next()` yielded `BytesMut` but pattern match expected sized `[u8]`
- Fix: The frame is already `bytes::BytesMut` which derefs to `[u8]` — just needed the trait import; no pattern change needed

## Test Results

```
Summary: 45 tests run: 45 passed, 0 skipped
  - 39 unit/lib tests (Waves 1-3 unchanged)
  - 6 e2e integration tests (Wave 4)
```

## Human Verification Checkpoint — APPROVED

Checkpoint approved after all automated checks passed:

| Check | Result |
|-------|--------|
| `cargo build --release --workspace` | 0 errors, ~16s |
| `cargo nextest run --workspace` | 45/45 passed, 0 skipped |
| `cargo clippy --workspace --all-targets -- -D warnings` | 0 warnings |
| `cargo fmt --check` | clean (formatting fix committed in `4f9676c`) |

**Manual smoke tests deferred (not blockers — for future human validation):**
- Full end-to-end smoke test: start daemon → send SessionStart hook → run `dump <session_id>` → observe live JSON
- Multi-session isolation: two concurrent sessions remain isolated under real CC sessions
- Daemon survives CC session restart without daemon restart (DAEM-06)

**Post-approval commit:** `4f9676c` — `style: cargo fmt Wave 4`
(Two files reformatted by `cargo fmt` during human verification; committed as a separate style commit.)

## Task Commits

1. **Task 1: dump.rs + SubscribeDump handler + VIBE_SOCKET_PATH override** — `3f70142` (feat)
2. **Task 2: E2E integration tests** — `3f70142` (feat, bundled in same commit)
3. **Task 3: Checkpoint (human-verify)** — APPROVED — `4f9676c` (style: fmt fix)
4. **Plan metadata** — `e344acf` (docs: state + summary)

## Self-Check: PASSED

- dump.rs: FOUND at `crates/vibe-daemon/src/dump.rs`
- e2e_daemon.rs: FOUND at `crates/vibe-daemon/tests/e2e_daemon.rs`
- 01-04-SUMMARY.md: FOUND
- Commit 3f70142: FOUND
- Commit 4f9676c: FOUND (fmt fix, post-approval)
