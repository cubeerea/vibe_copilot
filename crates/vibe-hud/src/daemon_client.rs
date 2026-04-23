//! UDS client for the vibe-copilot daemon.
//!
//! Uses the same LengthDelimitedCodec + interprocess framing as vibe-cli/dump.rs.
//! All socket I/O is async via tokio.

use futures::{SinkExt, StreamExt};
use interprocess::local_socket::traits::tokio::Stream as _;
use tokio_util::codec::{Framed, LengthDelimitedCodec};
use vibe_ipc::{DaemonRequest, DaemonResponse};

/// Client for the vibe-copilot daemon UDS.
pub struct DaemonClient {
    framed: Framed<interprocess::local_socket::tokio::Stream, LengthDelimitedCodec>,
}

impl DaemonClient {
    /// Connect to the daemon socket at `~/.vibe-copilot/daemon.sock`.
    /// Returns an error if the socket is not present or the connection fails.
    pub async fn connect() -> anyhow::Result<Self> {
        let socket_path = daemon_socket_path()?;
        let stream = interprocess::local_socket::tokio::Stream::connect(socket_path).await?;
        let framed = Framed::new(stream, LengthDelimitedCodec::new());
        Ok(Self { framed })
    }

    /// Send a `DaemonRequest` as a length-prefixed JSON frame.
    pub async fn send(&mut self, req: DaemonRequest) -> anyhow::Result<()> {
        let bytes = serde_json::to_vec(&req)?;
        self.framed.send(bytes::Bytes::from(bytes)).await?;
        Ok(())
    }

    /// Read the next `DaemonResponse` length-prefixed JSON frame.
    pub async fn recv(&mut self) -> anyhow::Result<DaemonResponse> {
        match self.framed.next().await {
            Some(Ok(frame)) => {
                let resp: DaemonResponse = serde_json::from_slice(&frame)?;
                Ok(resp)
            }
            Some(Err(e)) => Err(anyhow::anyhow!("frame read error: {}", e)),
            None => Err(anyhow::anyhow!("daemon closed the connection")),
        }
    }

    /// Query the daemon for the most-recently-active session ID.
    ///
    /// Sends `GetSnapshot` and extracts the `session_id` from the first
    /// `Snapshot` response. Returns an error if the daemon has no active session.
    pub async fn get_or_latest_session(&mut self) -> anyhow::Result<uuid::Uuid> {
        self.send(DaemonRequest::GetSnapshot).await?;
        match self.recv().await? {
            DaemonResponse::Snapshot(snap) => Ok(snap.session_id),
            DaemonResponse::Error { message } => {
                Err(anyhow::anyhow!("daemon error: {}", message))
            }
            other => Err(anyhow::anyhow!(
                "unexpected response to GetSnapshot: {:?}",
                other
            )),
        }
    }
}

/// Returns the interprocess `Name` for the daemon socket.
/// Respects `VIBE_SOCKET_PATH` env var override (matches daemon behavior).
fn daemon_socket_path() -> anyhow::Result<interprocess::local_socket::Name<'static>> {
    use interprocess::local_socket::GenericFilePath;
    use interprocess::local_socket::ToFsName as _;

    let path = if let Ok(p) = std::env::var("VIBE_SOCKET_PATH") {
        std::path::PathBuf::from(p)
    } else {
        let dirs = directories::UserDirs::new()
            .ok_or_else(|| anyhow::anyhow!("cannot determine home directory"))?;
        dirs.home_dir().join(".vibe-copilot/daemon.sock")
    };

    Ok(path.to_fs_name::<GenericFilePath>()?.into_owned())
}
