//! End-to-end daemon tests.
//! These tests spawn the actual vibe-daemon binary in a tempdir (VIBE_SOCKET_PATH override),
//! send synthetic hook payloads via UDS, and verify session state via DaemonRequest::SubscribeDump.
//!
//! All tests run sequentially (see .cargo/nextest.toml: e2e tests get test-threads=1).
//! Daemon binary path: env!("CARGO_BIN_EXE_vibe-daemon") — set by cargo test.

use std::path::PathBuf;
use std::time::Duration;

use bytes::Bytes;
use futures::{SinkExt, StreamExt};
use interprocess::local_socket::{traits::tokio::Stream as _, GenericFilePath, ToFsName};
use tempfile::TempDir;
use tokio_util::codec::{Framed, LengthDelimitedCodec};
use uuid::Uuid;
use vibe_ipc::{DaemonRequest, DaemonResponse};

// ---- Test harness ----

struct TestDaemon {
    proc: tokio::process::Child,
    socket_path: PathBuf,
    _tmpdir: TempDir,
}

impl Drop for TestDaemon {
    fn drop(&mut self) {
        // Kill the daemon process when the test harness drops.
        // Ignore errors (process may have already exited).
        let _ = self.proc.start_kill();
    }
}

impl TestDaemon {
    async fn spawn() -> Self {
        let tmpdir = tempfile::tempdir().expect("tempdir");
        let socket_path = tmpdir.path().join("test-daemon.sock");

        let proc = tokio::process::Command::new(env!("CARGO_BIN_EXE_vibe-daemon"))
            .arg("daemon")
            .env("VIBE_SOCKET_PATH", &socket_path)
            .env("VIBE_LOG", "warn")
            .env("DUMP_INTERVAL_MS", "100") // fast snapshots in tests
            .stderr(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("failed to spawn vibe-daemon");

        // Wait for daemon to bind socket (poll with backoff, max 2s)
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while !socket_path.exists() && std::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(
            socket_path.exists(),
            "daemon did not bind socket at {} within 2s",
            socket_path.display()
        );

        Self {
            proc,
            socket_path,
            _tmpdir: tmpdir,
        }
    }

    async fn send_hook(&self, payload_json: &str) -> anyhow::Result<()> {
        let name = self
            .socket_path
            .clone()
            .to_fs_name::<GenericFilePath>()?
            .into_owned();
        let stream = interprocess::local_socket::tokio::Stream::connect(name).await?;
        let mut framed = Framed::new(stream, LengthDelimitedCodec::new());
        framed
            .send(Bytes::copy_from_slice(payload_json.as_bytes()))
            .await?;
        Ok(())
    }

    async fn get_snapshot(&self, session_id: Uuid) -> anyhow::Result<vibe_core::SessionSnapshot> {
        let name = self
            .socket_path
            .clone()
            .to_fs_name::<GenericFilePath>()?
            .into_owned();
        let stream = interprocess::local_socket::tokio::Stream::connect(name).await?;
        let mut framed = Framed::new(stream, LengthDelimitedCodec::new());

        let req = DaemonRequest::SubscribeDump { session_id };
        framed.send(Bytes::from(serde_json::to_vec(&req)?)).await?;

        // Read first snapshot frame (may be an Error if session not yet registered)
        let deadline = tokio::time::sleep(Duration::from_secs(3));
        tokio::pin!(deadline);
        loop {
            tokio::select! {
                frame_result = framed.next() => {
                    match frame_result {
                        Some(Ok(frame)) => {
                            match serde_json::from_slice(&frame) {
                                Ok(DaemonResponse::Snapshot(snap)) => return Ok(*snap),
                                Ok(DaemonResponse::Error { message }) => {
                                    anyhow::bail!("daemon error: {}", message);
                                }
                                Ok(_) => {} // keep reading
                                Err(e) => {
                                    anyhow::bail!("parse error: {}", e);
                                }
                            }
                        }
                        Some(Err(e)) => anyhow::bail!("frame error: {}", e),
                        None => anyhow::bail!("connection closed before snapshot received"),
                    }
                }
                _ = &mut deadline => {
                    anyhow::bail!("timed out waiting for snapshot");
                }
            }
        }
    }
}

// ---- Tests ----

/// DAEM-01: Daemon binds UDS socket and accepts connections.
#[tokio::test]
async fn e2e_daemon_starts_and_accepts_connections() {
    let daemon = TestDaemon::spawn().await;
    assert!(
        daemon.socket_path.exists(),
        "socket must exist after daemon start"
    );

    // Ping the daemon
    let name = daemon
        .socket_path
        .clone()
        .to_fs_name::<GenericFilePath>()
        .unwrap()
        .into_owned();
    let stream = interprocess::local_socket::tokio::Stream::connect(name)
        .await
        .expect("should connect");
    let mut framed = Framed::new(stream, LengthDelimitedCodec::new());
    let ping = serde_json::to_vec(&DaemonRequest::Ping).unwrap();
    framed.send(Bytes::from(ping)).await.expect("ping send");

    let frame = tokio::time::timeout(Duration::from_secs(2), framed.next())
        .await
        .expect("timeout")
        .expect("stream ended")
        .expect("frame error");
    let resp: DaemonResponse = serde_json::from_slice(&frame).expect("parse ack");
    assert!(matches!(resp, DaemonResponse::Ack));
}

/// DAEM-02 + DAEM-03: Hook payloads route to correct session actors.
#[tokio::test]
async fn e2e_session_start_hook_creates_session() {
    let daemon = TestDaemon::spawn().await;
    let session_id = Uuid::new_v4();

    let hook_json = serde_json::json!({
        "session_id": session_id.to_string(),
        "transcript_path": "/tmp/test.jsonl",
        "cwd": "/tmp",
        "permission_mode": "default",
        "hook_event_name": "SessionStart",
        "source": "startup",
        "model": "claude-sonnet-4-6"
    })
    .to_string();

    daemon
        .send_hook(&hook_json)
        .await
        .expect("send SessionStart");

    // Small delay for actor to process the event
    tokio::time::sleep(Duration::from_millis(150)).await;

    let snapshot = daemon.get_snapshot(session_id).await.expect("get snapshot");
    assert_eq!(snapshot.session_id, session_id);
    assert_eq!(snapshot.counters.hooks_received, 1);
}

/// METR-06 + METR-07: PreToolUse increments active_tool_calls; PostToolUse decrements.
#[tokio::test]
async fn e2e_pre_post_tool_use_pair() {
    let daemon = TestDaemon::spawn().await;
    let session_id = Uuid::new_v4();
    let tool_use_id = "toolu_e2e_001";

    // SessionStart
    daemon
        .send_hook(&make_session_start_json(session_id))
        .await
        .unwrap();

    // PreToolUse
    let pre_json = serde_json::json!({
        "session_id": session_id.to_string(),
        "transcript_path": "/tmp/test.jsonl",
        "cwd": "/tmp",
        "permission_mode": "default",
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_input": {"command": "ls"},
        "tool_use_id": tool_use_id
    })
    .to_string();
    daemon.send_hook(&pre_json).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;

    let snap_during = daemon.get_snapshot(session_id).await.unwrap();
    assert_eq!(
        snap_during.metrics.active_tool_calls, 1,
        "active_tool_calls should be 1 after PreToolUse"
    );
    assert_eq!(
        snap_during.metrics.active_tool.as_ref().unwrap().name,
        "Bash"
    );

    // PostToolUse
    let post_json = serde_json::json!({
        "session_id": session_id.to_string(),
        "transcript_path": "/tmp/test.jsonl",
        "cwd": "/tmp",
        "permission_mode": "default",
        "hook_event_name": "PostToolUse",
        "tool_name": "Bash",
        "tool_input": {"command": "ls"},
        "tool_response": {"output": "file.txt"},
        "tool_use_id": tool_use_id
    })
    .to_string();
    daemon.send_hook(&post_json).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;

    let snap_after = daemon.get_snapshot(session_id).await.unwrap();
    assert_eq!(
        snap_after.metrics.active_tool_calls, 0,
        "active_tool_calls should be 0 after PostToolUse"
    );
    assert!(
        snap_after.metrics.active_tool.is_none(),
        "active_tool cleared after PostToolUse"
    );
}

/// DAEM-03: Two sessions with distinct IDs are isolated (no cross-talk).
#[tokio::test]
async fn e2e_two_sessions_are_isolated() {
    let daemon = TestDaemon::spawn().await;
    let sid_a = Uuid::new_v4();
    let sid_b = Uuid::new_v4();

    // Start both sessions
    daemon
        .send_hook(&make_session_start_json(sid_a))
        .await
        .unwrap();
    daemon
        .send_hook(&make_session_start_json(sid_b))
        .await
        .unwrap();

    // Send PreToolUse to session A only
    let pre_json = serde_json::json!({
        "session_id": sid_a.to_string(),
        "transcript_path": "/tmp/test.jsonl",
        "cwd": "/tmp",
        "permission_mode": "default",
        "hook_event_name": "PreToolUse",
        "tool_name": "Read",
        "tool_input": {},
        "tool_use_id": "toolu_isolation"
    })
    .to_string();
    daemon.send_hook(&pre_json).await.unwrap();
    tokio::time::sleep(Duration::from_millis(150)).await;

    let snap_a = daemon.get_snapshot(sid_a).await.unwrap();
    let snap_b = daemon.get_snapshot(sid_b).await.unwrap();

    assert_eq!(
        snap_a.metrics.active_tool_calls, 1,
        "session A has active tool call"
    );
    assert_eq!(snap_b.metrics.active_tool_calls, 0, "session B unaffected");
}

/// DAEM-01: Stale socket is cleaned up on daemon restart.
#[tokio::test]
async fn e2e_stale_socket_cleaned_up() {
    let tmpdir = tempfile::tempdir().unwrap();
    let socket_path = tmpdir.path().join("stale.sock");

    // Create a dummy file at the socket path (simulates a stale socket from a crash)
    std::fs::write(&socket_path, b"stale").unwrap();
    assert!(socket_path.exists());

    // Start daemon — should unlink and rebind cleanly
    let mut proc = tokio::process::Command::new(env!("CARGO_BIN_EXE_vibe-daemon"))
        .arg("daemon")
        .env("VIBE_SOCKET_PATH", &socket_path)
        .env("VIBE_LOG", "warn")
        .env("DUMP_INTERVAL_MS", "100")
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();

    // Wait for daemon to rebind (poll up to 2s)
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    let mut rebound = false;
    while std::time::Instant::now() < deadline {
        // Try connecting — if it accepts connections, the stale file was replaced
        if let Ok(name) = socket_path.clone().to_fs_name::<GenericFilePath>() {
            if interprocess::local_socket::tokio::Stream::connect(name.into_owned())
                .await
                .is_ok()
            {
                rebound = true;
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let _ = proc.start_kill();
    assert!(
        rebound,
        "daemon did not rebind within 2s (stale socket not cleaned)"
    );
}

/// DAEM-06: Daemon survives session end (hook stream stops) and attaches to a new session.
#[tokio::test]
async fn e2e_daemon_survives_session_end_and_new_session() {
    let daemon = TestDaemon::spawn().await;

    let sid_first = Uuid::new_v4();
    daemon
        .send_hook(&make_session_start_json(sid_first))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;

    let snap1 = daemon.get_snapshot(sid_first).await.unwrap();
    assert_eq!(snap1.session_id, sid_first);

    // Simulate session end: just stop sending hooks for sid_first.
    // Daemon should remain alive.
    tokio::time::sleep(Duration::from_millis(200)).await;

    // Start a new session
    let sid_second = Uuid::new_v4();
    daemon
        .send_hook(&make_session_start_json(sid_second))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;

    let snap2 = daemon.get_snapshot(sid_second).await.unwrap();
    assert_eq!(
        snap2.session_id, sid_second,
        "new session registered correctly"
    );

    // First session still queryable (actor stays warm)
    let snap1_again = daemon.get_snapshot(sid_first).await.unwrap();
    assert_eq!(
        snap1_again.session_id, sid_first,
        "first session still accessible"
    );
}

/// METR-08: dump snapshot includes current_phase_id after PhaseStart via MCP connection.
#[tokio::test]
async fn dump_shows_current_phase() {
    let daemon = TestDaemon::spawn().await;
    let session_id = Uuid::new_v4();

    // Step 1: Create the session actor by sending a SessionStart hook (raw payload path).
    daemon
        .send_hook(
            &serde_json::json!({
                "hook_event_name": "SessionStart",
                "session_id": session_id,
                "transcript_path": "/tmp/dump-phase-test.jsonl",
                "cwd": "/tmp",
                "permission_mode": "default",
                "source": "test"
            })
            .to_string(),
        )
        .await
        .expect("send SessionStart hook");

    // Give the session actor time to start
    tokio::time::sleep(std::time::Duration::from_millis(150)).await;

    // Step 2: Open a persistent MCP connection, register it, then send PhaseStart.
    // RegisterMcpClient + PhaseStart must share the same connection so the server
    // can look up conn_id -> session_id in mcp_map.
    let name = daemon
        .socket_path
        .clone()
        .to_fs_name::<GenericFilePath>()
        .unwrap()
        .into_owned();
    let stream = interprocess::local_socket::tokio::Stream::connect(name)
        .await
        .unwrap();
    let mut framed = Framed::new(stream, LengthDelimitedCodec::new());

    // RegisterMcpClient — maps this connection to session_id in daemon's mcp_map
    let reg = DaemonRequest::RegisterMcpClient { session_id };
    framed
        .send(Bytes::from(serde_json::to_vec(&reg).unwrap()))
        .await
        .unwrap();
    let frame = framed.next().await.unwrap().unwrap();
    let resp: DaemonResponse = serde_json::from_slice(&frame).unwrap();
    assert!(
        matches!(resp, DaemonResponse::Ack),
        "RegisterMcpClient must Ack, got: {:?}",
        resp
    );

    // PhaseStart — requires prior RegisterMcpClient on the same connection
    let phase_start = DaemonRequest::PhaseStart {
        phase_id: "e2e-dump-phase".to_string(),
        description: "E2E dump phase test".to_string(),
        expected_steps: 2,
    };
    framed
        .send(Bytes::from(serde_json::to_vec(&phase_start).unwrap()))
        .await
        .unwrap();
    let frame = framed.next().await.unwrap().unwrap();
    let resp: DaemonResponse = serde_json::from_slice(&frame).unwrap();
    assert!(
        matches!(resp, DaemonResponse::Ack),
        "PhaseStart must Ack, got: {:?}",
        resp
    );

    // Step 3: Get snapshot and verify current_phase_id is set.
    let snapshot = daemon
        .get_snapshot(session_id)
        .await
        .expect("get snapshot after PhaseStart");
    assert_eq!(
        snapshot.metrics.current_phase_id.as_deref(),
        Some("e2e-dump-phase"),
        "dump snapshot must show current_phase_id after PhaseStart"
    );
    assert_eq!(
        snapshot.metrics.current_phase_name.as_deref(),
        Some("E2E dump phase test"),
        "dump snapshot must show current_phase_name after PhaseStart"
    );
}

// ---- Helpers ----

fn make_session_start_json(session_id: Uuid) -> String {
    serde_json::json!({
        "session_id": session_id.to_string(),
        "transcript_path": "/tmp/test.jsonl",
        "cwd": "/tmp",
        "permission_mode": "default",
        "hook_event_name": "SessionStart",
        "source": "startup",
        "model": "claude-sonnet-4-6"
    })
    .to_string()
}
