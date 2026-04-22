//! `vibe-copilot dump <session_id>` implementation.
//! Connects to the running daemon UDS, sends SubscribeDump request,
//! streams SessionSnapshot as JSONL to stdout.
//!
//! NEVER use println! here — we use writeln!(stdout, ...) and flush manually
//! to keep output deterministic. This is Phase 1's only stdout user.

use std::io::Write;
use std::time::Duration;

use futures::{SinkExt, StreamExt};
use interprocess::local_socket::traits::tokio::Stream as _;
use tokio_util::codec::{Framed, LengthDelimitedCodec};
use uuid::Uuid;
use vibe_ipc::{DaemonRequest, DaemonResponse};

/// Connect to daemon and stream snapshot JSON to stdout, one line per DUMP_INTERVAL_MS.
/// Exits when the daemon closes the connection or Ctrl-C is received.
pub async fn run_dump(session_id_str: &str) -> anyhow::Result<()> {
    let session_id: Uuid = session_id_str
        .parse()
        .map_err(|e| anyhow::anyhow!("invalid session_id '{}': {}", session_id_str, e))?;

    let socket_name = crate::hooks::server::daemon_socket_path()?;

    let stream = tokio::time::timeout(
        Duration::from_secs(3),
        interprocess::local_socket::tokio::Stream::connect(socket_name),
    )
    .await
    .map_err(|_| anyhow::anyhow!("daemon not responding at socket (is it running?)"))?
    .map_err(|e| anyhow::anyhow!("cannot connect to daemon: {}", e))?;

    let mut framed = Framed::new(stream, LengthDelimitedCodec::new());

    // Send SubscribeDump request
    let req = DaemonRequest::SubscribeDump { session_id };
    let req_bytes = serde_json::to_vec(&req)?;
    framed.send(bytes::Bytes::from(req_bytes)).await?;

    let mut stdout = std::io::stdout();

    // Read snapshot frames until connection closes
    while let Some(result) = framed.next().await {
        match result {
            Ok(frame) => {
                match serde_json::from_slice::<DaemonResponse>(&frame) {
                    Ok(DaemonResponse::Snapshot(snapshot)) => {
                        let line = serde_json::to_string(&snapshot)?;
                        writeln!(stdout, "{}", line)?;
                        stdout.flush()?;
                        // Phase summary to stderr for human readability (not part of JSONL machine output)
                        if let Some(ref phase_id) = snapshot.metrics.current_phase_id {
                            let phase_name = snapshot
                                .metrics
                                .current_phase_name
                                .as_deref()
                                .unwrap_or("(no description)");
                            eprintln!("[vibe] current phase: {} — {}", phase_id, phase_name);
                        }
                    }
                    Ok(DaemonResponse::Error { message }) => {
                        eprintln!("daemon error: {}", message);
                        break;
                    }
                    Ok(DaemonResponse::Ack) => { /* no-op */ }
                    Ok(DaemonResponse::CompactRequestId { .. }) => { /* wave 1: not yet handled in dump */
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "dump frame parse error");
                    }
                }
            }
            Err(e) => {
                tracing::warn!(error = %e, "dump connection error");
                break;
            }
        }
    }

    Ok(())
}
