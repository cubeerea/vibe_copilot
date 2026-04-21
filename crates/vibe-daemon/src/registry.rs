//! Session registry: DashMap<SessionId, mpsc::Sender<SessionEvent>>.
//! Thread-safe session actor lifecycle management.

use dashmap::DashMap;
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;
use vibe_core::SessionId;

use crate::session::{session_actor, SessionEvent};

pub type ActorHandle = mpsc::Sender<SessionEvent>;
pub type Registry = Arc<DashMap<SessionId, ActorHandle>>;

/// RegistryHandle owns the JoinSet for all session actors (prevents task leaks on shutdown).
pub struct RegistryHandle {
    pub registry: Registry,
    pub join_set: JoinSet<()>,
    pub cancel: CancellationToken,
}

impl RegistryHandle {
    pub fn new() -> Self {
        Self {
            registry: Arc::new(DashMap::new()),
            join_set: JoinSet::new(),
            cancel: CancellationToken::new(),
        }
    }

    /// Get existing sender or spawn a new session actor.
    /// Per RESEARCH.md Pattern 3: lazy creation on first event (any event, not just SessionStart).
    pub fn get_or_spawn(&mut self, session_id: SessionId) -> ActorHandle {
        if let Some(sender) = self.registry.get(&session_id) {
            return sender.clone();
        }

        let (tx, rx) = mpsc::channel::<SessionEvent>(256);
        self.registry.insert(session_id, tx.clone());

        // Track in JoinSet so shutdown is clean (RESEARCH.md: use JoinSet, not Vec<JoinHandle>)
        let reg = self.registry.clone();
        let cancel = self.cancel.clone();
        self.join_set.spawn(async move {
            tokio::select! {
                _ = session_actor(session_id, rx) => {}
                _ = cancel.cancelled() => {
                    tracing::info!(%session_id, "session actor cancelled");
                }
            }
            reg.remove(&session_id);
        });

        tx
    }

    /// Request shutdown of all actors.
    pub fn shutdown(&self) {
        self.cancel.cancel();
        // Drain the map; each actor will exit on channel close or cancel signal
        self.registry.clear();
    }
}

impl Default for RegistryHandle {
    fn default() -> Self {
        Self::new()
    }
}
