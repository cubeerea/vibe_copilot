//! UdsClient — persistent UDS connection from vibe-mcp to vibe-daemon.
//! One connection per vibe-mcp process lifetime. Reused for all tool calls.
//! Uses the same LengthDelimitedCodec framing as Phase 1 hook ingress.

use futures::{SinkExt, StreamExt};
use interprocess::local_socket::tokio::prelude::*;
use interprocess::local_socket::{GenericFilePath, ToFsName};
use tokio_util::codec::{Framed, LengthDelimitedCodec};

pub struct UdsClient {
    framed: Framed<interprocess::local_socket::tokio::Stream, LengthDelimitedCodec>,
}

impl UdsClient {
    /// Connect to daemon UDS and send RegisterMcpClient handshake.
    /// Blocks until Ack received or error.
    pub async fn connect_and_register(session_id: uuid::Uuid) -> anyhow::Result<Self> {
        let fs_path = vibe_daemon::hooks::server::daemon_socket_fs_path()?;
        let socket_name = fs_path
            .clone()
            .to_fs_name::<GenericFilePath>()?
            .into_owned();

        let stream = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            interprocess::local_socket::tokio::Stream::connect(socket_name),
        )
        .await
        .map_err(|_| {
            anyhow::anyhow!(
                "daemon not responding at {} (is it running?)",
                fs_path.display()
            )
        })?
        .map_err(|e| anyhow::anyhow!("cannot connect to daemon: {}", e))?;

        let mut framed = Framed::new(stream, LengthDelimitedCodec::new());

        // Registration handshake — first message establishes connection identity in daemon
        let reg = vibe_ipc::DaemonRequest::RegisterMcpClient { session_id };
        framed
            .send(bytes::Bytes::from(serde_json::to_vec(&reg)?))
            .await?;

        // Await Ack
        let frame = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            framed.next(),
        )
        .await
        .map_err(|_| anyhow::anyhow!("timeout waiting for daemon registration Ack"))?
        .ok_or_else(|| anyhow::anyhow!("daemon closed connection during handshake"))??;

        let resp: vibe_ipc::DaemonResponse = serde_json::from_slice(&frame)?;
        if !matches!(resp, vibe_ipc::DaemonResponse::Ack) {
            anyhow::bail!("registration rejected: {:?}", resp);
        }

        tracing::info!(%session_id, "registered with daemon");
        Ok(Self { framed })
    }

    /// Send a single request and await its response.
    /// Wraps with 5s timeout to comply with MCP's 60s tool timeout (with headroom).
    pub async fn send_request(
        &mut self,
        req: vibe_ipc::DaemonRequest,
    ) -> anyhow::Result<vibe_ipc::DaemonResponse> {
        let bytes = serde_json::to_vec(&req)?;
        self.framed.send(bytes::Bytes::from(bytes)).await?;

        let frame = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            self.framed.next(),
        )
        .await
        .map_err(|_| anyhow::anyhow!("timeout waiting for daemon response"))?
        .ok_or_else(|| anyhow::anyhow!("daemon closed connection"))??;

        Ok(serde_json::from_slice(&frame)?)
    }
}
