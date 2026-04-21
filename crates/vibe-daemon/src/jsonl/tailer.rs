//! JSONL file tailer using notify-debouncer-mini.
//! Watches ~/.claude/projects/ recursively.
//! On modify events: seek to persisted offset, read new lines, parse, emit to session actors.
//! Persists offsets to ~/.vibe-copilot/state/tail_offsets.json for restart recovery.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use dashmap::DashMap;
use notify::RecursiveMode;
use notify_debouncer_mini::{new_debouncer, DebouncedEvent};
use tokio::sync::mpsc;
use uuid::Uuid;
use vibe_core::SessionId;

use super::{context_window_size_for_model, TranscriptEntry};
use crate::session::{SessionEvent, TranscriptUpdate};

/// Offset table persisted to disk for restart recovery.
/// Maps absolute JSONL path → last-read byte offset.
type OffsetTable = HashMap<PathBuf, u64>;

pub struct JsonlTailer {
    offsets: OffsetTable,
    offsets_path: PathBuf,
    // Registry of session_id → actor sender (read-only view)
    registry: Arc<DashMap<SessionId, mpsc::Sender<SessionEvent>>>,
}

impl JsonlTailer {
    pub fn new(
        offsets_path: PathBuf,
        registry: Arc<DashMap<SessionId, mpsc::Sender<SessionEvent>>>,
    ) -> anyhow::Result<Self> {
        // Load persisted offsets (start fresh if file missing or corrupt)
        let offsets = if offsets_path.exists() {
            let data = std::fs::read_to_string(&offsets_path).unwrap_or_default();
            serde_json::from_str::<OffsetTable>(&data).unwrap_or_default()
        } else {
            HashMap::new()
        };

        Ok(Self {
            offsets,
            offsets_path,
            registry,
        })
    }

    /// Process a JSONL file modify event.
    /// Seeks to persisted offset, reads new lines, parses and routes to session actors.
    pub fn on_modified(&mut self, path: &Path) -> anyhow::Result<()> {
        if path.extension().and_then(|s| s.to_str()) != Some("jsonl") {
            return Ok(());
        }

        let offset = self.offsets.get(path).copied().unwrap_or(0);
        let file = match std::fs::File::open(path) {
            Ok(f) => f,
            Err(e) => {
                tracing::warn!(path = %path.display(), error = %e, "cannot open JSONL file");
                return Ok(());
            }
        };

        let size = file.metadata()?.len();

        // RESEARCH.md Pitfall 7 + Tailer truncation handling: if file shrank, reset
        if size < offset {
            tracing::info!(path = %path.display(), "JSONL file truncated; resetting offset");
            self.offsets.insert(path.to_path_buf(), 0);
            self.persist_offsets()?;
            return Ok(());
        }

        if size == offset {
            return Ok(()); // No new content
        }

        let mut reader = BufReader::new(file);
        reader.seek(SeekFrom::Start(offset))?;

        let mut new_offset = offset;
        let mut line = String::new();

        loop {
            line.clear();
            let bytes_read = reader.read_line(&mut line)?;
            if bytes_read == 0 {
                break; // EOF
            }
            new_offset += bytes_read as u64;

            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            // RESEARCH.md Pitfall 4: log-and-skip unknown entries, never crash
            match serde_json::from_str::<TranscriptEntry>(trimmed) {
                Ok(entry) => {
                    if let Some(sid) = entry.session_id() {
                        self.route_entry(sid, entry);
                    }
                    // Unknown variant → session_id() returns None → skipped silently
                }
                Err(e) => {
                    tracing::warn!(
                        path = %path.display(),
                        offset = new_offset,
                        error = %e,
                        preview = %trimmed.chars().take(80).collect::<String>(),
                        "JSONL parse error; skipping line"
                    );
                }
            }
        }

        self.offsets.insert(path.to_path_buf(), new_offset);
        self.persist_offsets()?;
        Ok(())
    }

    fn route_entry(&self, session_id: Uuid, entry: TranscriptEntry) {
        if let TranscriptEntry::Assistant { message, .. } = entry {
            // Skip synthetic turns (RESEARCH.md: model == "<synthetic>")
            if message.is_synthetic() {
                return;
            }

            let usage = message.usage.unwrap_or_default();
            let context_window_size = context_window_size_for_model(&message.model);

            let update = TranscriptUpdate {
                t_ms: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64,
                model: message.model,
                input_tokens: usage.input_tokens,
                output_tokens: usage.output_tokens,
                cache_creation_input_tokens: usage.cache_creation_input_tokens,
                cache_read_input_tokens: usage.cache_read_input_tokens,
                context_window_size,
                stop_reason: message.stop_reason,
            };

            if let Some(sender) = self.registry.get(&session_id) {
                // Non-blocking send; if actor channel full, drop (ring buffer self-heals)
                let _ = sender.try_send(SessionEvent::Transcript(update));
            }
            // If session not in registry yet: this is a reconnect scenario.
            // RESEARCH.md Open Question 5: subagent transcripts have separate session IDs.
            // Log at debug; don't create actors from JSONL (hooks are the authoritative source).
        }
    }

    fn persist_offsets(&self) -> anyhow::Result<()> {
        if let Some(parent) = self.offsets_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        // Trim non-existent paths (cleanup stale entries)
        let clean: OffsetTable = self
            .offsets
            .iter()
            .filter(|(p, _)| p.exists())
            .map(|(p, o)| (p.clone(), *o))
            .collect();

        let json = serde_json::to_string_pretty(&clean)?;
        // Atomic write: tmp file + rename (RESEARCH.md Open Question 3)
        let tmp_path = self.offsets_path.with_extension("json.tmp");
        std::fs::write(&tmp_path, json)?;
        std::fs::rename(&tmp_path, &self.offsets_path)?;
        Ok(())
    }
}

/// Spawn the JSONL tailer as a background task.
/// Uses notify-debouncer-mini with 100ms debounce (RESEARCH.md Pattern 4).
/// Returns Ok after spawning the background thread.
pub fn spawn_jsonl_tailer(
    registry: Arc<DashMap<SessionId, mpsc::Sender<SessionEvent>>>,
) -> anyhow::Result<()> {
    let watch_dir = claude_projects_dir()?;
    let offsets_path = vibe_state_dir()?.join("tail_offsets.json");

    let mut tailer = JsonlTailer::new(offsets_path, registry)?;

    // notify-debouncer-mini runs in a background OS thread (not tokio).
    // We use std::sync::mpsc for the event channel from notify.
    let (tx, rx) = std::sync::mpsc::channel();

    let mut debouncer = new_debouncer(Duration::from_millis(100), move |res| {
        let _ = tx.send(res);
    })?;

    // Ensure watch dir exists (user may not have run CC yet)
    std::fs::create_dir_all(&watch_dir).ok();
    debouncer
        .watcher()
        .watch(&watch_dir, RecursiveMode::Recursive)?;
    tracing::info!(path = %watch_dir.display(), "JSONL tailer watching");

    // Drive the event loop in a dedicated OS thread (not tokio — notify uses std channels)
    std::thread::spawn(move || {
        // Keep debouncer alive for the thread's lifetime
        let _debouncer = debouncer;
        for result in rx {
            match result {
                Ok(events) => {
                    for event in events {
                        let DebouncedEvent { path, .. } = event;
                        if let Err(e) = tailer.on_modified(&path) {
                            tracing::warn!(error = %e, path = %path.display(), "tailer error");
                        }
                    }
                }
                Err(e) => {
                    tracing::error!(error = ?e, "notify error in JSONL tailer");
                }
            }
        }
        tracing::info!("JSONL tailer thread exiting");
    });

    Ok(())
}

fn claude_projects_dir() -> anyhow::Result<PathBuf> {
    let dirs = directories::UserDirs::new().ok_or_else(|| anyhow::anyhow!("no home dir"))?;
    Ok(dirs.home_dir().join(".claude/projects"))
}

fn vibe_state_dir() -> anyhow::Result<PathBuf> {
    let dirs = directories::UserDirs::new().ok_or_else(|| anyhow::anyhow!("no home dir"))?;
    Ok(dirs.home_dir().join(".vibe-copilot/state"))
}
