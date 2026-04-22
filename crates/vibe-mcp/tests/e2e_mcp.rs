//! E2E tests for vibe-mcp binary.
//! Spawns the real daemon + real vibe-mcp, exercises all 4 MCP tools via raw JSON-RPC frames.
//! The MCP stdio transport sends newline-delimited JSON-RPC 2.0 messages over stdin/stdout.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::time::Duration;

use tempfile::TempDir;
use uuid::Uuid;

// ---- Binary path helpers ----
// CARGO_BIN_EXE_* is only set for binaries within the current package.
// For cross-package binaries (vibe-daemon), locate via CARGO_MANIFEST_DIR.

fn vibe_daemon_bin() -> PathBuf {
    // Try CARGO_BIN_EXE_vibe-daemon first (set when both are in same workspace nextest run)
    if let Ok(p) = std::env::var("CARGO_BIN_EXE_vibe-daemon") {
        return PathBuf::from(p);
    }
    // Fall back: derive from this crate's manifest dir
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let target_dir = PathBuf::from(manifest_dir)
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target");
    // Check debug first, then release
    let debug = target_dir.join("debug/vibe-daemon");
    if debug.exists() {
        return debug;
    }
    let release = target_dir.join("release/vibe-daemon");
    if release.exists() {
        return release;
    }
    panic!(
        "vibe-daemon binary not found in {:?}. Run `cargo build -p vibe-daemon` first.",
        target_dir
    )
}

fn vibe_mcp_bin() -> PathBuf {
    // CARGO_BIN_EXE_vibe-mcp is set by cargo for integration tests in this package
    PathBuf::from(env!("CARGO_BIN_EXE_vibe-mcp"))
}

// ---- Daemon harness ----

struct TestDaemon {
    proc: std::process::Child,
    socket_path: PathBuf,
    _tmpdir: TempDir,
}

impl Drop for TestDaemon {
    fn drop(&mut self) {
        let _ = self.proc.kill();
    }
}

impl TestDaemon {
    fn spawn() -> Self {
        let tmpdir = tempfile::tempdir().expect("tempdir");
        let socket_path = tmpdir.path().join("test-daemon.sock");

        let proc = std::process::Command::new(vibe_daemon_bin())
            .arg("daemon")
            .env("VIBE_SOCKET_PATH", &socket_path)
            .env("VIBE_LOG", "warn")
            .env("DUMP_INTERVAL_MS", "100")
            .stderr(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("failed to spawn vibe-daemon");

        // Poll for socket (max 3s)
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while !socket_path.exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(socket_path.exists(), "daemon did not bind socket within 3s");

        Self {
            proc,
            socket_path,
            _tmpdir: tmpdir,
        }
    }
}

// ---- MCP client harness ----

struct TestMcpClient {
    child: std::process::Child,
    stdin: std::process::ChildStdin,
    stdout: BufReader<std::process::ChildStdout>,
    request_id: u64,
}

impl Drop for TestMcpClient {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

impl TestMcpClient {
    fn spawn(daemon: &TestDaemon, session_id: Uuid) -> Self {
        let mut child = std::process::Command::new(vibe_mcp_bin())
            .arg("--session-id")
            .arg(session_id.to_string())
            .env("VIBE_SOCKET_PATH", &daemon.socket_path)
            .env("VIBE_LOG", "warn")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("failed to spawn vibe-mcp");

        let stdin = child.stdin.take().expect("stdin");
        let stdout = BufReader::new(child.stdout.take().expect("stdout"));

        let mut client = Self {
            child,
            stdin,
            stdout,
            request_id: 0,
        };

        // MCP initialize handshake
        client.send_request(
            "initialize",
            serde_json::json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "test-client", "version": "0.0.1" }
            }),
        );
        let _init_resp = client.read_response();
        client.send_notification("notifications/initialized", serde_json::json!({}));

        client
    }

    fn send_request(&mut self, method: &str, params: serde_json::Value) -> u64 {
        self.request_id += 1;
        let msg = serde_json::json!({
            "jsonrpc": "2.0",
            "id": self.request_id,
            "method": method,
            "params": params,
        });
        let line = serde_json::to_string(&msg).unwrap() + "\n";
        self.stdin.write_all(line.as_bytes()).unwrap();
        self.stdin.flush().unwrap();
        self.request_id
    }

    fn send_notification(&mut self, method: &str, params: serde_json::Value) {
        let msg = serde_json::json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        });
        let line = serde_json::to_string(&msg).unwrap() + "\n";
        self.stdin.write_all(line.as_bytes()).unwrap();
        self.stdin.flush().unwrap();
    }

    fn read_response(&mut self) -> serde_json::Value {
        let mut line = String::new();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            line.clear();
            match self.stdout.read_line(&mut line) {
                Ok(0) => panic!("vibe-mcp stdout closed"),
                Ok(_) => {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    // rmcp uses newline-delimited JSON (not Content-Length framing)
                    // Skip any non-JSON lines
                    if trimmed.starts_with('{') {
                        return serde_json::from_str(trimmed).expect("JSON-RPC response parse");
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if std::time::Instant::now() > deadline {
                        panic!("timeout reading vibe-mcp response");
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(e) => panic!("read error: {}", e),
            }
        }
    }

    fn call_tool(&mut self, tool_name: &str, args: serde_json::Value) -> serde_json::Value {
        self.send_request(
            "tools/call",
            serde_json::json!({
                "name": tool_name,
                "arguments": args,
            }),
        );
        self.read_response()
    }
}

// ---- Helper: send a hook frame to the daemon to ensure a session actor exists ----
// Uses LengthDelimitedCodec default framing: 4-byte big-endian length + payload bytes.
fn send_session_start_hook(socket_path: &PathBuf, session_id: Uuid) {
    use std::io::Write;
    use std::os::unix::net::UnixStream;

    let payload = serde_json::json!({
        "hook_event_name": "SessionStart",
        "session_id": session_id,
        "transcript_path": "/tmp/test.jsonl",
        "cwd": "/tmp",
        "permission_mode": "default",
        "source": "test",
        "model": "claude-sonnet-4-6"
    });
    let payload_bytes = serde_json::to_vec(&payload).unwrap();
    // LengthDelimitedCodec default: 4-byte big-endian length header
    let frame_len = (payload_bytes.len() as u32).to_be_bytes();

    let mut stream = UnixStream::connect(socket_path).expect("connect to daemon");
    stream.write_all(&frame_len).unwrap();
    stream.write_all(&payload_bytes).unwrap();
    // Let daemon process the event before returning
    std::thread::sleep(Duration::from_millis(100));
}

// ---- Tests ----

#[test]
fn phase_start_returns_ack() {
    let daemon = TestDaemon::spawn();
    let session_id = Uuid::new_v4();
    send_session_start_hook(&daemon.socket_path, session_id);

    let mut client = TestMcpClient::spawn(&daemon, session_id);
    let resp = client.call_tool(
        "phase_start",
        serde_json::json!({
            "phase_id": "test-phase",
            "description": "Testing phase signaling",
            "expected_steps": 3
        }),
    );

    assert!(
        resp.get("error").is_none(),
        "expected no error, got: {}",
        resp
    );
    let result = resp["result"]["content"][0]["text"].as_str().unwrap_or("");
    assert!(
        result.contains("phase started"),
        "expected 'phase started', got: {}",
        result
    );
}

#[test]
fn phase_complete_captures_payload() {
    let daemon = TestDaemon::spawn();
    let session_id = Uuid::new_v4();
    send_session_start_hook(&daemon.socket_path, session_id);

    let mut client = TestMcpClient::spawn(&daemon, session_id);

    // Start first
    client.call_tool(
        "phase_start",
        serde_json::json!({
            "phase_id": "e2e-phase",
            "description": "E2E test phase",
            "expected_steps": 2
        }),
    );

    let resp = client.call_tool(
        "phase_complete",
        serde_json::json!({
            "phase_id": "e2e-phase",
            "summary": "E2E phase completed successfully.",
            "next_steps": "Run integration tests"
        }),
    );

    assert!(
        resp.get("error").is_none(),
        "expected no error, got: {}",
        resp
    );
    let result = resp["result"]["content"][0]["text"].as_str().unwrap_or("");
    assert!(
        result.contains("phase complete"),
        "expected 'phase complete', got: {}",
        result
    );
}

#[test]
fn request_compact_returns_id() {
    let daemon = TestDaemon::spawn();
    let session_id = Uuid::new_v4();
    send_session_start_hook(&daemon.socket_path, session_id);

    let mut client = TestMcpClient::spawn(&daemon, session_id);
    let resp = client.call_tool("request_compact", serde_json::json!({}));

    assert!(
        resp.get("error").is_none(),
        "expected no error, got: {}",
        resp
    );
    let text = resp["result"]["content"][0]["text"].as_str().unwrap_or("");
    // Expect "compact requested: <uuid>"
    assert!(
        text.contains("compact requested:"),
        "expected 'compact requested:' in response, got: {}",
        text
    );
    let uuid_part = text.split("compact requested:").nth(1).unwrap_or("").trim();
    assert!(
        Uuid::parse_str(uuid_part).is_ok(),
        "expected valid UUID after 'compact requested:', got: '{}'",
        uuid_part
    );
}

#[test]
fn session_state_returns_snapshot() {
    let daemon = TestDaemon::spawn();
    let session_id = Uuid::new_v4();
    send_session_start_hook(&daemon.socket_path, session_id);

    // Set a phase so snapshot has phase data
    let mut client = TestMcpClient::spawn(&daemon, session_id);
    client.call_tool(
        "phase_start",
        serde_json::json!({
            "phase_id": "snap-phase",
            "description": "Snapshot test phase",
            "expected_steps": 1
        }),
    );

    let resp = client.call_tool("session_state", serde_json::json!({}));

    assert!(
        resp.get("error").is_none(),
        "expected no error, got: {}",
        resp
    );
    let text = resp["result"]["content"][0]["text"].as_str().unwrap_or("");
    let snapshot: serde_json::Value =
        serde_json::from_str(text).expect("session_state response must be valid JSON");
    assert_eq!(
        snapshot["session_id"].as_str().unwrap_or(""),
        session_id.to_string(),
        "snapshot session_id must match"
    );
    // Phase must be reflected in metrics
    assert_eq!(
        snapshot["metrics"]["current_phase_id"]
            .as_str()
            .unwrap_or(""),
        "snap-phase",
        "snapshot must show current_phase_id"
    );
}
