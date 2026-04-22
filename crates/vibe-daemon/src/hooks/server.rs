//! UDS ingress server.
//! Binds ~/.vibe-copilot/daemon.sock using interprocess 2.4.2 (mandatory — NOT tokio::net::UnixListener).
//! Each accepted connection is handled in a spawned task.
//! Incoming frames are length-prefixed JSON (LengthDelimitedCodec).

use std::sync::Arc;
use std::time::Duration;

use dashmap::DashMap;
use futures::{SinkExt, StreamExt};
use interprocess::local_socket::{tokio::prelude::*, GenericFilePath, ListenerOptions, ToFsName};
use tokio::sync::Mutex;
use tokio_util::codec::{Framed, LengthDelimitedCodec};

use crate::registry::RegistryHandle;
use crate::session::SessionEvent;

/// Maps connection_id (u64 counter) -> session_id (Uuid).
/// Separate from RegistryHandle to avoid holding its Mutex across .await.
pub type McpConnectionMap = Arc<DashMap<u64, uuid::Uuid>>;

/// Bind the daemon UDS socket and loop accepting connections.
/// Stale socket from a previous crash is unlinked on startup (RESEARCH.md Pitfall 6).
/// This function runs until cancelled / returns Err.
pub async fn run_ingress(
    registry: Arc<Mutex<RegistryHandle>>,
    mcp_map: McpConnectionMap,
) -> anyhow::Result<()> {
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

    let mut conn_counter: u64 = 0;

    loop {
        match listener.accept().await {
            Ok(conn) => {
                let conn_id = conn_counter;
                conn_counter = conn_counter.wrapping_add(1);
                let reg = registry.clone();
                let map = mcp_map.clone();
                tokio::spawn(async move {
                    if let Err(e) = handle_connection(conn, reg, map, conn_id).await {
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
    mcp_map: McpConnectionMap,
    conn_id: u64,
) -> anyhow::Result<()> {
    let mut framed = Framed::new(conn, LengthDelimitedCodec::new());

    while let Some(result) = framed.next().await {
        let frame = result?;

        // First try as a DaemonRequest (covers StatusBridge, SubscribeDump, Ping, Hook wrapper)
        if let Ok(req) = serde_json::from_slice::<vibe_ipc::DaemonRequest>(&frame) {
            match req {
                vibe_ipc::DaemonRequest::Hook(payload) => {
                    let session_id = payload.session_id;
                    let sender = {
                        let mut reg = registry.lock().await;
                        reg.get_or_spawn(session_id)
                    };
                    if sender.send(SessionEvent::Hook(payload)).await.is_err() {
                        tracing::warn!(%session_id, "session actor gone; dropping hook");
                    }
                }
                vibe_ipc::DaemonRequest::StatusBridge {
                    session_id,
                    session_usage_pct,
                    weekly_rate_limit_pct,
                    context_window_used_pct,
                } => {
                    // Route status update to the session actor (if known)
                    let sender = {
                        let reg = registry.lock().await;
                        reg.registry.get(&session_id).map(|s| s.clone())
                    };
                    if let Some(sender) = sender {
                        let update = crate::session::StatusUpdate {
                            session_usage_pct,
                            weekly_rate_limit_pct,
                            context_window_used_pct,
                        };
                        let _ = sender.try_send(SessionEvent::StatusPoll(update));
                    }
                    // Ack back to status-bridge (connection closes after this)
                    let ack = serde_json::to_vec(&vibe_ipc::DaemonResponse::Ack)?;
                    framed.send(bytes::Bytes::from(ack)).await?;
                    mcp_map.remove(&conn_id);
                    return Ok(());
                }
                vibe_ipc::DaemonRequest::SubscribeDump { session_id } => {
                    // Stream snapshots every DUMP_INTERVAL_MS until connection closes.
                    // FIX: clone sender while holding lock, release lock BEFORE awaiting.
                    // Holding Mutex<RegistryHandle> across .await deadlocks under concurrent
                    // hook ingress (hook handler also needs the registry lock).
                    let interval_ms: u64 = std::env::var("DUMP_INTERVAL_MS")
                        .ok()
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(500);

                    loop {
                        tokio::time::sleep(Duration::from_millis(interval_ms)).await;

                        let sender = {
                            let reg = registry.lock().await;
                            reg.registry.get(&session_id).map(|s| s.clone())
                        };
                        let snapshot = if let Some(sender) = sender {
                            let (tx, rx) = tokio::sync::oneshot::channel();
                            let _ = sender
                                .send(crate::session::SessionEvent::DumpRequest(tx))
                                .await;
                            rx.await.ok()
                        } else {
                            None
                        };

                        let resp = match snapshot {
                            Some(snap) => vibe_ipc::DaemonResponse::Snapshot(Box::new(snap)),
                            None => vibe_ipc::DaemonResponse::Error {
                                message: format!("session {} not found", session_id),
                            },
                        };

                        let resp_bytes = serde_json::to_vec(&resp)?;
                        if framed.send(bytes::Bytes::from(resp_bytes)).await.is_err() {
                            break; // Client disconnected
                        }
                    }
                    mcp_map.remove(&conn_id);
                    return Ok(());
                }
                vibe_ipc::DaemonRequest::Ping => {
                    let ack = serde_json::to_vec(&vibe_ipc::DaemonResponse::Ack)?;
                    framed.send(bytes::Bytes::from(ack)).await?;
                    mcp_map.remove(&conn_id);
                    return Ok(());
                }
                vibe_ipc::DaemonRequest::RegisterMcpClient { session_id } => {
                    // Insert conn_id -> session_id mapping (no Mutex held)
                    mcp_map.insert(conn_id, session_id);
                    tracing::info!(conn_id, %session_id, "MCP client registered");
                    let ack = serde_json::to_vec(&vibe_ipc::DaemonResponse::Ack)?;
                    framed.send(bytes::Bytes::from(ack)).await?;
                    // Connection stays open — vibe-mcp uses it for subsequent tool calls
                }
                vibe_ipc::DaemonRequest::PhaseStart {
                    phase_id,
                    description,
                    expected_steps,
                } => {
                    // Look up session_id from connection map (DashMap, no Mutex)
                    let session_id = mcp_map.get(&conn_id).map(|r| *r);
                    let resp = if let Some(sid) = session_id {
                        // Clone sender out of DashMap before awaiting (same deadlock-safe pattern as SubscribeDump)
                        let sender = {
                            let reg = registry.lock().await;
                            reg.registry.get(&sid).map(|s| s.clone())
                        };
                        if let Some(sender) = sender {
                            let (tx, rx) = tokio::sync::oneshot::channel();
                            let _ = sender
                                .send(crate::session::SessionEvent::PhaseStart {
                                    phase_id,
                                    description,
                                    expected_steps,
                                    reply: tx,
                                })
                                .await;
                            let _ = rx.await;
                            vibe_ipc::DaemonResponse::Ack
                        } else {
                            vibe_ipc::DaemonResponse::Error {
                                message: format!("session {} not found", sid),
                            }
                        }
                    } else {
                        vibe_ipc::DaemonResponse::Error {
                            message: "not registered (send RegisterMcpClient first)".to_string(),
                        }
                    };
                    let resp_bytes = serde_json::to_vec(&resp)?;
                    framed.send(bytes::Bytes::from(resp_bytes)).await?;
                }
                vibe_ipc::DaemonRequest::PhaseComplete {
                    phase_id,
                    summary,
                    next_steps,
                } => {
                    let session_id = mcp_map.get(&conn_id).map(|r| *r);
                    let resp = if let Some(sid) = session_id {
                        let sender = {
                            let reg = registry.lock().await;
                            reg.registry.get(&sid).map(|s| s.clone())
                        };
                        if let Some(sender) = sender {
                            let (tx, rx) = tokio::sync::oneshot::channel();
                            let _ = sender
                                .send(crate::session::SessionEvent::PhaseComplete {
                                    phase_id,
                                    summary,
                                    next_steps,
                                    reply: tx,
                                })
                                .await;
                            let _ = rx.await;
                            vibe_ipc::DaemonResponse::Ack
                        } else {
                            vibe_ipc::DaemonResponse::Error {
                                message: "session not found".to_string(),
                            }
                        }
                    } else {
                        vibe_ipc::DaemonResponse::Error {
                            message: "not registered".to_string(),
                        }
                    };
                    let resp_bytes = serde_json::to_vec(&resp)?;
                    framed.send(bytes::Bytes::from(resp_bytes)).await?;
                }
                vibe_ipc::DaemonRequest::RequestCompact => {
                    let session_id = mcp_map.get(&conn_id).map(|r| *r);
                    let resp = if let Some(sid) = session_id {
                        let sender = {
                            let reg = registry.lock().await;
                            reg.registry.get(&sid).map(|s| s.clone())
                        };
                        if let Some(sender) = sender {
                            let (tx, rx) = tokio::sync::oneshot::channel::<String>();
                            let _ = sender
                                .send(crate::session::SessionEvent::RequestCompact { reply: tx })
                                .await;
                            match rx.await {
                                Ok(request_id) => {
                                    vibe_ipc::DaemonResponse::CompactRequestId { request_id }
                                }
                                Err(_) => vibe_ipc::DaemonResponse::Error {
                                    message: "actor gone".to_string(),
                                },
                            }
                        } else {
                            vibe_ipc::DaemonResponse::Error {
                                message: "session not found".to_string(),
                            }
                        }
                    } else {
                        vibe_ipc::DaemonResponse::Error {
                            message: "not registered".to_string(),
                        }
                    };
                    let resp_bytes = serde_json::to_vec(&resp)?;
                    framed.send(bytes::Bytes::from(resp_bytes)).await?;
                }
                vibe_ipc::DaemonRequest::GetSnapshot => {
                    let session_id = mcp_map.get(&conn_id).map(|r| *r);
                    let resp = if let Some(sid) = session_id {
                        let sender = {
                            let reg = registry.lock().await;
                            reg.registry.get(&sid).map(|s| s.clone())
                        };
                        if let Some(sender) = sender {
                            let (tx, rx) = tokio::sync::oneshot::channel();
                            let _ = sender
                                .send(crate::session::SessionEvent::GetSnapshot { reply: tx })
                                .await;
                            match rx.await {
                                Ok(snap) => vibe_ipc::DaemonResponse::Snapshot(Box::new(snap)),
                                Err(_) => vibe_ipc::DaemonResponse::Error {
                                    message: "actor gone".to_string(),
                                },
                            }
                        } else {
                            vibe_ipc::DaemonResponse::Error {
                                message: "session not found".to_string(),
                            }
                        }
                    } else {
                        vibe_ipc::DaemonResponse::Error {
                            message: "not registered".to_string(),
                        }
                    };
                    let resp_bytes = serde_json::to_vec(&resp)?;
                    framed.send(bytes::Bytes::from(resp_bytes)).await?;
                }
            }
            continue;
        }

        // Fallback: try as raw HookPayload JSON (vibe-hook sends raw HookPayload frames)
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
                // Unknown frame format — log and continue (never crash ingress loop)
                tracing::warn!(error = %e, frame_len = frame.len(), "frame parse failed; skipping");
            }
        }
    }

    // Clean up MCP connection map on connection close (no map leaks)
    mcp_map.remove(&conn_id);
    Ok(())
}

/// Stale socket handling per RESEARCH.md Pitfall 6.
/// Try to connect; if ECONNREFUSED -> stale (unlink). If connection succeeds -> already running.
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
/// Checks `VIBE_SOCKET_PATH` env var first — allows tests to override the default
/// path so they don't collide with the user's live daemon socket.
pub fn daemon_socket_fs_path() -> anyhow::Result<std::path::PathBuf> {
    // Allow override for tests (avoids colliding with the user's live daemon socket)
    if let Ok(path) = std::env::var("VIBE_SOCKET_PATH") {
        return Ok(std::path::PathBuf::from(path));
    }
    let dirs = directories::UserDirs::new()
        .ok_or_else(|| anyhow::anyhow!("cannot determine home directory"))?;
    Ok(dirs.home_dir().join(".vibe-copilot/daemon.sock"))
}
