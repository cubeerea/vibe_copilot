//! UDS ingress server.
//! Binds ~/.vibe-copilot/daemon.sock using interprocess 2.4.2 (mandatory — NOT tokio::net::UnixListener).
//! Each accepted connection is handled in a spawned task.
//! Incoming frames are length-prefixed JSON (LengthDelimitedCodec).

use std::sync::Arc;

use futures::StreamExt;
use interprocess::local_socket::{tokio::prelude::*, GenericFilePath, ListenerOptions, ToFsName};
use tokio::sync::Mutex;
use tokio_util::codec::{Framed, LengthDelimitedCodec};

use crate::registry::RegistryHandle;
use crate::session::SessionEvent;

/// Bind the daemon UDS socket and loop accepting connections.
/// Stale socket from a previous crash is unlinked on startup (RESEARCH.md Pitfall 6).
/// This function runs until cancelled / returns Err.
pub async fn run_ingress(registry: Arc<Mutex<RegistryHandle>>) -> anyhow::Result<()> {
    let fs_path = daemon_socket_fs_path()?;

    // RESEARCH.md Pitfall 6: handle stale socket
    check_and_clear_stale_socket(&fs_path).await?;

    // Ensure parent directory exists
    if let Some(parent) = fs_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let socket_path = daemon_socket_path()?;
    let listener = ListenerOptions::new().name(socket_path).create_tokio()?;

    tracing::info!(path = %fs_path.display(), "daemon UDS bound");

    loop {
        match listener.accept().await {
            Ok(conn) => {
                let reg = registry.clone();
                tokio::spawn(async move {
                    if let Err(e) = handle_connection(conn, reg).await {
                        tracing::warn!(error = %e, "ingress connection error");
                    }
                });
            }
            Err(e) => {
                tracing::error!(error = %e, "listener accept failed");
                return Err(e.into());
            }
        }
    }
}

async fn handle_connection(
    conn: interprocess::local_socket::tokio::Stream,
    registry: Arc<Mutex<RegistryHandle>>,
) -> anyhow::Result<()> {
    let mut framed = Framed::new(conn, LengthDelimitedCodec::new());

    while let Some(result) = framed.next().await {
        let frame = result?;

        // Parse as HookPayload JSON (vibe-hook sends raw HookPayload frames)
        match crate::hooks::parse_hook_payload(&frame) {
            Ok(payload) => {
                let session_id = payload.session_id;
                let sender = {
                    let mut reg = registry.lock().await;
                    reg.get_or_spawn(session_id)
                };
                // Log-and-continue on send failure (session actor may have just shut down)
                if sender.send(SessionEvent::Hook(payload)).await.is_err() {
                    tracing::warn!(%session_id, "session actor gone; dropping hook");
                }
            }
            Err(e) => {
                // Try as DaemonRequest (SubscribeDump, Ping) — Phase 4 handles this fully
                // For now: log parse failure and continue (never crash ingress loop)
                tracing::warn!(error = %e, frame_len = frame.len(), "hook parse failed; skipping frame");
            }
        }
    }

    Ok(())
}

/// Stale socket handling per RESEARCH.md Pitfall 6.
/// Try to connect; if ECONNREFUSED → stale (unlink). If connection succeeds → already running.
async fn check_and_clear_stale_socket(fs_path: &std::path::Path) -> anyhow::Result<()> {
    if !fs_path.exists() {
        return Ok(());
    }

    match daemon_socket_path() {
        Ok(name) => {
            match interprocess::local_socket::tokio::Stream::connect(name).await {
                Ok(_) => {
                    anyhow::bail!(
                        "daemon already running at {}. Use `vibe-copilot daemon` to check status.",
                        fs_path.display()
                    );
                }
                Err(_) => {
                    // ECONNREFUSED or similar — stale socket, safe to remove
                    tracing::info!(path = %fs_path.display(), "removing stale daemon socket");
                    let _ = std::fs::remove_file(fs_path);
                }
            }
        }
        Err(_) => {
            let _ = std::fs::remove_file(fs_path);
        }
    }

    Ok(())
}

/// Returns the interprocess `Name` for the daemon UDS socket.
pub fn daemon_socket_path() -> anyhow::Result<interprocess::local_socket::Name<'static>> {
    Ok(daemon_socket_fs_path()?
        .to_fs_name::<GenericFilePath>()?
        .into_owned())
}

/// Returns the filesystem path to the daemon UDS socket.
pub fn daemon_socket_fs_path() -> anyhow::Result<std::path::PathBuf> {
    let dirs = directories::UserDirs::new()
        .ok_or_else(|| anyhow::anyhow!("cannot determine home directory"))?;
    Ok(dirs.home_dir().join(".vibe-copilot/daemon.sock"))
}
