//! Long calls that never block: a job table over the server's own tools.
//!
//! §05: "Long jobs never block. A full overhang scan took 76 s; a timeout is
//! a lost turn and a tempting retry." The provider has no asynchrony, so this
//! is where it lives: `job.start` runs one tool of either registry on a
//! thread of its own and answers with an id at once; `job.status` says
//! running, done with the reply, or failed with the error. The thread spawns
//! its own provider, because the provider handle is thread-local.
//!
//! The table is a type with one global instance, so a test can own a table
//! of its own: the pruning test fills one past the bound, and a shared static
//! would have evicted every other test's finished job while it ran.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Instant;

use serde_json::{json, Value};

/// Finished jobs kept for polling. Memory is the cost; the oldest finished
/// job goes when the table is past this, and the description says so.
pub const KEPT_FINISHED: usize = 64;

#[derive(Debug, Clone)]
pub enum State {
    Running,
    Done(Value),
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct Job {
    pub tool: String,
    pub started: Instant,
    pub state: State,
}

pub struct Table {
    jobs: Mutex<BTreeMap<u64, Job>>,
    next: Mutex<u64>,
}

static GLOBAL: Table = Table::new();

/// The server's table.
pub fn global() -> &'static Table {
    &GLOBAL
}

impl Table {
    pub const fn new() -> Self {
        Table {
            jobs: Mutex::new(BTreeMap::new()),
            next: Mutex::new(1),
        }
    }

    fn next_id(&self) -> u64 {
        let mut n = self
            .next
            .lock()
            .expect("the id counter is never poisoned: it holds a u64");
        let id = *n;
        *n += 1;
        id
    }

    /// Start `tool` with `arguments` on a thread; `run` is what the thread
    /// does (the dispatcher over the registries, in production). Returns the
    /// id at once.
    pub fn start(
        &'static self,
        tool: &str,
        arguments: Value,
        run: fn(&str, Value) -> Result<Value, String>,
    ) -> u64 {
        let id = self.next_id();
        if let Ok(mut t) = self.jobs.lock() {
            t.insert(
                id,
                Job {
                    tool: tool.to_string(),
                    started: Instant::now(),
                    state: State::Running,
                },
            );
            prune(&mut t);
        }
        let tool_owned = tool.to_string();
        std::thread::spawn(move || {
            let outcome = run(&tool_owned, arguments);
            if let Ok(mut t) = self.jobs.lock() {
                if let Some(j) = t.get_mut(&id) {
                    j.state = match outcome {
                        Ok(v) => State::Done(v),
                        Err(e) => State::Failed(e),
                    };
                }
            }
        });
        id
    }

    pub fn status(&self, id: u64) -> Option<(Job, f64)> {
        self.jobs.lock().ok().and_then(|t| {
            t.get(&id)
                .map(|j| (j.clone(), j.started.elapsed().as_secs_f64()))
        })
    }

    #[cfg(test)]
    pub fn finish_for_test(&self, id: u64, state: State) {
        if let Ok(mut t) = self.jobs.lock() {
            if let Some(j) = t.get_mut(&id) {
                j.state = state;
            }
            prune(&mut t);
        }
    }
}

impl Default for Table {
    fn default() -> Self {
        Self::new()
    }
}

/// Drop the oldest FINISHED jobs past the bound. Running jobs are never
/// dropped: a result nobody can fetch is a turn thrown away.
fn prune(t: &mut BTreeMap<u64, Job>) {
    let mut finished: Vec<u64> = t
        .iter()
        .filter(|(_, j)| !matches!(j.state, State::Running))
        .map(|(id, _)| *id)
        .collect();
    finished.sort_unstable();
    while finished.len() > KEPT_FINISHED {
        let oldest = finished.remove(0);
        t.remove(&oldest);
    }
}

pub fn describe(j: &Job, seconds: f64) -> Value {
    match &j.state {
        State::Running => json!({"tool": j.tool, "state": "running", "seconds": seconds}),
        State::Done(v) => {
            json!({"tool": j.tool, "state": "done", "seconds": seconds, "result": v})
        }
        State::Failed(e) => {
            json!({"tool": j.tool, "state": "failed", "seconds": seconds, "error": e})
        }
    }
}
