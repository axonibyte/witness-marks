//! What this server has produced, for `project.stale`.
//!
//! The provider publishes no manifest of its exports and the core has no
//! export tool, so the only grounded account of "what was derived from this
//! model, and from which bytes" is what THIS process did: every render Layer
//! V answered and every claim Layer 5 verified, keyed by the hash of the
//! model's bytes at the time -- the same hash the envelope reports as
//! `model_hash`. A server restarted has an empty journal, and says so.
//!
//! The journal is a type with one global instance, so a test can own one:
//! the suite runs in parallel, and a static alone would have had one test's
//! entries appear in another's empty-journal case.

use std::sync::Mutex;

use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Entry {
    /// `render` or `claim`.
    pub kind: &'static str,
    pub tool: String,
    /// The model's resolved path, as the tool received it.
    pub model: String,
    /// SHA-256 of the model's bytes when the answer was made.
    pub model_hash: String,
    pub params_hash: String,
    pub timestamp: String,
}

pub struct Journal {
    entries: Mutex<Vec<Entry>>,
}

static GLOBAL: Journal = Journal::new();

/// The server's journal.
pub fn global() -> &'static Journal {
    &GLOBAL
}

impl Journal {
    pub const fn new() -> Self {
        Journal {
            entries: Mutex::new(Vec::new()),
        }
    }

    /// Record one answer derived from `model` as its bytes hashed to
    /// `model_hash`. Layer V records with the envelope's provenance; Layer 5
    /// computes the hash itself, because a claim's answer carries no envelope.
    pub fn record(
        &self,
        kind: &'static str,
        tool: &str,
        model: &str,
        model_hash: &str,
        params_hash: &str,
        timestamp: &str,
    ) {
        if let Ok(mut j) = self.entries.lock() {
            j.push(Entry {
                kind,
                tool: tool.to_string(),
                model: model.to_string(),
                model_hash: model_hash.to_string(),
                params_hash: params_hash.to_string(),
                timestamp: timestamp.to_string(),
            });
        }
    }

    /// [`Journal::record`] from an envelope about to be returned: only an
    /// `ok` answer is a derived artifact; a refusal derived nothing.
    pub fn record_envelope(&self, kind: &'static str, tool: &str, model: &str, envelope: &Value) {
        if envelope["status"] != "ok" {
            return;
        }
        let p = &envelope["provenance"];
        if let (Some(h), Some(ph), Some(t)) = (
            p["model_hash"].as_str(),
            p["params_hash"].as_str(),
            p["timestamp"].as_str(),
        ) {
            self.record(kind, tool, model, h, ph, t);
        }
    }

    /// Every entry for this model path, in the order recorded.
    pub fn entries_for(&self, model: &str) -> Vec<Entry> {
        self.entries
            .lock()
            .map(|j| j.iter().filter(|e| e.model == model).cloned().collect())
            .unwrap_or_default()
    }

    pub fn len(&self) -> usize {
        self.entries.lock().map(|j| j.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Default for Journal {
    fn default() -> Self {
        Self::new()
    }
}

/// [`Journal::record_envelope`] on the server's journal, for the layers.
pub fn record_envelope(kind: &'static str, tool: &str, model: &str, envelope: &Value) {
    GLOBAL.record_envelope(kind, tool, model, envelope);
}

/// [`Journal::record`] on the server's journal, for the layers.
pub fn record(
    kind: &'static str,
    tool: &str,
    model: &str,
    model_hash: &str,
    params_hash: &str,
    timestamp: &str,
) {
    GLOBAL.record(kind, tool, model, model_hash, params_hash, timestamp);
}

pub fn to_value(entries: &[Entry]) -> Value {
    json!(entries)
}
