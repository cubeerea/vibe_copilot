//! vibe-hook: Short-lived binary executed by Claude Code on every hook event.
//! Reads JSON from stdin, forwards to daemon UDS, exits 0.
//! NEVER panics — CC must not be blocked by a failing hook.
//!
//! CRITICAL: Use current_thread runtime (no worker pool) to minimize cold-start.
//! Target: exec-and-exit in <200ms (see RESEARCH.md Pitfall 1).

// Deny println!/eprintln! — Phase 2 will add MCP where stdout is protocol.
// vibe-hook uses stderr ONLY via tracing. Keep the discipline from day one.
#![deny(clippy::print_stdout)]

use tokio::io::AsyncReadExt;
use tracing::warn;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    // Init stderr-only logging. No file appender in hook (too slow to init).
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_env("VIBE_LOG")
                .add_directive(tracing::Level::WARN.into()),
        )
        .init();

    if let Err(e) = run().await {
        warn!(error = %e, "vibe-hook failed (daemon may not be running)");
        // Always exit 0 — never block CC's tool loop
    }
    std::process::exit(0);
}

async fn run() -> anyhow::Result<()> {
    // 1. Read stdin (hook payload from CC)
    let mut input = String::new();
    tokio::time::timeout(
        std::time::Duration::from_millis(100),
        tokio::io::stdin().read_to_string(&mut input),
    )
    .await
    .map_err(|_| anyhow::anyhow!("stdin read timed out"))??;

    // 2. Parse as generic JSON first to extract session_id for error context
    let raw: serde_json::Value = serde_json::from_str(&input)?;
    let _sid = raw
        .get("session_id")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");

    // 3. Connect to daemon socket and send (Wave 2 wires the real impl)
    send_to_daemon(&input).await
}

async fn send_to_daemon(payload_json: &str) -> anyhow::Result<()> {
    use futures::SinkExt;
    use interprocess::local_socket::tokio::prelude::*;
    use interprocess::local_socket::tokio::Stream;
    use tokio_util::codec::{Framed, LengthDelimitedCodec};

    let socket_path = daemon_socket_path()?;

    // 150ms total budget for connect + send (see RESEARCH.md Pitfall 1)
    tokio::time::timeout(std::time::Duration::from_millis(150), async {
        let stream = Stream::connect(socket_path).await?;
        let mut framed = Framed::new(stream, LengthDelimitedCodec::new());
        framed
            .send(bytes::Bytes::copy_from_slice(payload_json.as_bytes()))
            .await?;
        Ok::<_, anyhow::Error>(())
    })
    .await
    .map_err(|_| anyhow::anyhow!("send to daemon timed out"))??;

    Ok(())
}

fn daemon_socket_path() -> anyhow::Result<interprocess::local_socket::Name<'static>> {
    use interprocess::local_socket::{GenericFilePath, ToFsName};
    let dirs = directories::UserDirs::new()
        .ok_or_else(|| anyhow::anyhow!("cannot determine home directory"))?;
    let path = dirs.home_dir().join(".vibe-copilot/daemon.sock");
    Ok(path.to_fs_name::<GenericFilePath>()?.into_owned())
}
