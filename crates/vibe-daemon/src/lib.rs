//! vibe-daemon: Persistent daemon that receives CC hook events,
//! tails JSONL transcripts, and aggregates per-session metrics.
//!
//! Module structure (added by wave):
//!   Wave 2: hooks, session, registry
//!   Wave 3: jsonl, metrics

pub mod dump;
pub mod hooks;
pub mod jsonl;
pub mod metrics;
pub mod registry;
pub mod session;

pub use dump::run_dump;
pub use hooks::server::{daemon_socket_fs_path, run_ingress};
