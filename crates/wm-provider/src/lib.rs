//! The geometry provider client. Pinned to RobertCoop/openscad-mcp (see
//! `provider/PROVIDER.toml`); spoken to over MCP stdio, never imported.
//! Spec §03, §04.
//!
//! # Why a subprocess and not a library
//!
//! Spec §03: consume the provider, do not rebuild it. Speaking to it over its
//! own protocol means the thing under test is the thing that ships, and it
//! means the pin is enforceable: a client can check what it is talking to.
//!
//! # Two version numbers
//!
//! `PROVIDER.toml` carries both, and they are different schemes. `version` is
//! the PyPI distribution version, 0.6.1, which a client never sees over MCP.
//! `initialize` returns `serverInfo`, and that reads 4.2.0. A refusal written
//! against the wrong one refuses every run, so [`Expect`] names the one that
//! can actually be observed.
//!
//! # Diagnostics are never dropped
//!
//! The provider answers with `errors`, `warnings`, `hints` and `deprecated`
//! alongside its numbers. Those are the sentences that say a result is not
//! what it looks like, so [`Diagnostics`] rides with every call and a caller
//! that ignores it has to do so on purpose.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use wm_envelope::{Controls, Envelope, Observed, Provenance, Status, Subject};

/// Present so the crate has one exported symbol and one test from day one.
pub mod artifact;
pub mod controls;
pub mod jobs;
pub mod project;
pub mod scope;
pub mod source;
pub mod view;

pub const LAYER: &str = "wm-provider";

/// The six tools this client speaks, named in the milestone's own words.
pub const TOOLS: [&str; 6] = [
    "measure",
    "check",
    "render",
    "validate",
    "scad_eval",
    "get_project_files",
];

/// What the provider must say it is, read from `PROVIDER.toml`.
///
/// A mismatch is a REFUSAL and not a warning: every number this project
/// records is attributed to a pinned kernel, and a different server is a
/// different kernel whatever else it does correctly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expect {
    pub server_name: String,
    pub server_version: String,
    pub protocol: String,
    /// The kernel the pin's figures were taken on, as PROVIDER.toml states it.
    /// Carried so an envelope's provenance names a kernel somebody pinned,
    /// not one this code assumed. `None` when the pin does not say, which a
    /// caller must then report as unknown rather than fill in.
    pub kernel_version: Option<String>,
    pub kernel_backend: Option<String>,
}

impl Expect {
    /// Parse the three expectation lines out of `PROVIDER.toml`.
    ///
    /// REFUSES A FILE THAT NAMES NONE OF THEM rather than returning empty
    /// expectations: an `Expect` with blank fields would match any server at
    /// all, which is the shape of a guard whose blind state and whose safe
    /// state are the same bytes.
    pub fn from_provider_toml(text: &str) -> Result<Self> {
        fn field(text: &str, key: &str) -> Option<String> {
            for line in text.lines() {
                let line = line.trim();
                if let Some(rest) = line.strip_prefix(key) {
                    let rest = rest.trim_start();
                    if let Some(rest) = rest.strip_prefix('=') {
                        let rest = rest.trim();
                        if let Some(v) = rest.strip_prefix('"').and_then(|r| r.split('"').next()) {
                            return Some(v.to_string());
                        }
                    }
                }
            }
            None
        }
        let server_name = field(text, "server_info_name");
        let server_version = field(text, "server_info_version");
        let protocol = field(text, "mcp_protocol");
        match (server_name, server_version, protocol) {
            (Some(n), Some(v), Some(p)) => Ok(Expect {
                server_name: n,
                server_version: v,
                protocol: p,
                kernel_version: field(text, "kernel_version"),
                kernel_backend: field(text, "kernel_backend"),
            }),
            _ => bail!(
                "PROVIDER.toml names no server_info_name / server_info_version / mcp_protocol; \
                 refusing rather than accepting any server"
            ),
        }
    }

    /// The kernel for an envelope's provenance, from the pin and nowhere else.
    ///
    /// "openscad 2026.10.14 (Manifold)" when the pin says so; "unknown kernel"
    /// when it does not. The second is a true statement and the first would
    /// not be if it were guessed.
    pub fn kernel_label(&self) -> String {
        match (&self.kernel_version, &self.kernel_backend) {
            (Some(v), Some(b)) => format!("openscad {v} ({b})"),
            (Some(v), None) => format!("openscad {v}"),
            (None, _) => "unknown kernel".to_string(),
        }
    }

    fn check(&self, info: &ServerInfo, protocol: &str) -> Result<()> {
        if info.name != self.server_name {
            bail!(
                "provider is {:?}, PROVIDER.toml pins {:?}",
                info.name,
                self.server_name
            );
        }
        if info.version != self.server_version {
            bail!(
                "provider serverInfo version is {:?}, PROVIDER.toml pins {:?}",
                info.version,
                self.server_version
            );
        }
        if protocol != self.protocol {
            bail!(
                "provider speaks MCP {:?}, PROVIDER.toml pins {:?}",
                protocol,
                self.protocol
            );
        }
        Ok(())
    }

    /// The kernel the provider will run against the kernel the record names.
    ///
    /// ISSUE 56'S OTHER HALF. The pin refused a wrong SERVER at start from
    /// the first day and left the KERNEL to `tools/provider-verify.py`, which
    /// nothing runs before a tool call; a box with a different OpenSCAD
    /// answered every call with provenance naming the recorded kernel. The
    /// rule PROVIDER.toml states -- a measurement on a different kernel is a
    /// different measurement -- is held here, at the first call, so moving
    /// to a kernel is a deliberate re-record and never a quiet drift.
    ///
    /// A pin that names no kernel checks nothing and the label says unknown;
    /// a backend pin of `Manifold` is held against the one capability the
    /// provider reports. A `CGAL` pin has nothing to be held against: every
    /// build has CGAL.
    pub fn check_kernel(&self, k: &Kernel) -> Result<()> {
        if let Some(want) = &self.kernel_version {
            let running = &k.version;
            if running != want {
                bail!(
                    "the kernel is OpenSCAD {running:?} at {}, PROVIDER.toml pins {want:?}",
                    k.path
                );
            }
        }
        if self.kernel_backend.as_deref() == Some("Manifold") && !k.has_manifold_backend {
            bail!(
                "PROVIDER.toml pins the Manifold backend and the kernel at {} has none",
                k.path
            );
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerInfo {
    pub name: String,
    pub version: String,
}

/// What the provider's `check_openscad` says about the kernel it will run.
///
/// The fields a client can read. `version` is whatever the binary prints,
/// which on a FreeBSD port is the BUILD DATE and not a source identity (the
/// record carries the source commits separately, as recorded axes nothing
/// here can verify); `has_manifold_backend` is the one capability the pin's
/// `kernel_backend` can be held against.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kernel {
    pub version: String,
    pub path: String,
    pub has_manifold_backend: bool,
    pub is_snapshot: bool,
}

impl Kernel {
    /// Read a `check_openscad` payload. REFUSES `installed: false` and a
    /// payload with no version: a kernel the provider cannot find is not an
    /// unknown kernel to be labeled, it is no kernel.
    pub fn from_payload(v: &Value) -> Result<Kernel> {
        if v.get("installed").and_then(Value::as_bool) == Some(false) {
            bail!(
                "the provider finds no OpenSCAD: {}",
                v.get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("no message")
            );
        }
        let version = v
            .get("version")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| anyhow!("check_openscad named no kernel version: {v}"))?
            .to_string();
        Ok(Kernel {
            version,
            path: v
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or("openscad")
                .to_string(),
            has_manifold_backend: v
                .get("capabilities")
                .and_then(|c| c.get("has_manifold_backend"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
            is_snapshot: v
                .get("is_snapshot")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        })
    }
}

/// Everything the provider said that was not a number.
///
/// `hints` is the field that matters most and is easiest to drop: an empty
/// result arrives with `hints[0].code == "empty_output"` explaining that a
/// difference may have removed everything. That sentence is the difference
/// between "no geometry" and "no geometry, and here is why".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Diagnostics {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub hints: Vec<String>,
    pub deprecated: Vec<String>,
}

impl Diagnostics {
    /// Pull the four diagnostic arrays out of a provider payload.
    ///
    /// Entries may be strings or objects; an object is rendered rather than
    /// dropped, because a hint this client cannot parse is still a hint, and
    /// silently discarding it is how a caller comes to believe a clean result.
    pub fn from_payload(v: &Value) -> Self {
        fn arr(v: &Value, key: &str) -> Vec<String> {
            v.get(key)
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|e| match e {
                            Value::String(s) => s.clone(),
                            other => other
                                .get("hint")
                                .or_else(|| other.get("message"))
                                .and_then(Value::as_str)
                                .map(str::to_string)
                                .unwrap_or_else(|| other.to_string()),
                        })
                        .collect()
                })
                .unwrap_or_default()
        }
        Diagnostics {
            errors: arr(v, "errors"),
            warnings: arr(v, "warnings"),
            hints: arr(v, "hints"),
            deprecated: arr(v, "deprecated"),
        }
    }

    pub fn is_clean(&self) -> bool {
        self.errors.is_empty() && self.warnings.is_empty() && self.deprecated.is_empty()
    }
}

/// One `tools/call` answer: the structured payload, the diagnostics that came
/// with it, and whether the provider flagged the call itself as an error.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolAnswer {
    pub tool: String,
    pub payload: Value,
    pub diagnostics: Diagnostics,
    pub is_error: bool,
    /// The reply's content blocks, every one, in the provider's order.
    ///
    /// `payload` is the one structured object a reply carries; `render`
    /// replies carry more than that -- a text DIGEST per view, the image
    /// itself, and the metadata JSON last. Before Layer V this client took
    /// the first text block as the payload and dropped the rest, so a render
    /// reply reached a caller as `{"text": "View: isometric | ..."}` with no
    /// image and no metadata. The blocks are kept whole and unparsed; the
    /// layer that knows what a digest says reads them.
    pub content: Vec<Value>,
}

impl ToolAnswer {
    /// Read one `tools/call` result as the provider sent it. Public so a layer
    /// can build an answer from a CAPTURED reply and test its readers against
    /// the shape somebody saw, which is this project's rule for parsers.
    pub fn from_result(tool: &str, result: &Value) -> ToolAnswer {
        let is_error = result
            .get("isError")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let payload = Provider::payload_of(result);
        let diagnostics = Diagnostics::from_payload(&payload);
        let content = result
            .get("content")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        ToolAnswer {
            tool: tool.to_string(),
            payload,
            diagnostics,
            is_error,
            content,
        }
    }

    /// The provider's own emptiness flag, which is a VALUE and not an absence.
    pub fn is_empty_result(&self) -> bool {
        self.payload
            .get("empty")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }
}

/// Evaluate one expression in a model's own variable and function scope, with
/// variable overrides (issue 60).
///
/// THIS IS THE TRANSPORT HALF, and it lives here because this is the crate
/// that launches a process. `wm-claims::scad::ScadEval` holds the parse and
/// the refusals and takes a closure of exactly this shape -- it needs no
/// dependency on this crate, because the signature is `&str`, a map of numbers
/// and a `Value`.
///
/// `variables` IS THE PERTURBATION MECHANISM. MEASURED against the pinned
/// provider and `arts/can_cutter.scad`: `can_dia=66.0001` yields
/// `can_r=33.0001`, with a warning naming the line it overwrote. That warning
/// is expected -- an override that drew none would be the surprising case.
///
/// AND THE ANSWER IS COARSER THAN AN IN-PROCESS ONE: `scad_eval` returns
/// numbers at OpenSCAD's six significant digits, which puts a floor near 1e-2
/// under the elasticity a perturbation through here can see. That floor is
/// recorded by `wm_claims::index::Source::ScadEval`, not here, because it is a
/// property of the answer rather than of the sending.
pub fn scad_eval_in_model(
    provider: &mut Provider,
    model: &str,
    expression: &str,
    variables: &std::collections::BTreeMap<String, f64>,
) -> Result<Value> {
    let answer = provider.call(
        "scad_eval",
        json!({
            "scad_file": model,
            "expressions": [expression],
            "variables": variables,
        }),
    )?;
    if answer.is_error {
        return Err(anyhow!(
            "scad_eval returned isError for {expression:?} against {model}"
        ));
    }
    Ok(answer.payload)
}

/// How to start the provider. Separable so the protocol can be driven against
/// a stub: the client under test must be the real one, and the only way to do
/// that without a Python environment is to let the command be chosen.
#[derive(Debug, Clone)]
pub struct Spawn {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: Option<String>,
    pub timeout: Duration,
    /// Variables set on the CHILD alone. The boundary (Layer P, 6a) sets the
    /// provider's `allowed_paths` and limits here, from `WM_ROOT`, so the
    /// operator's environment -- which the pin says must not set them -- is
    /// untouched and the verifier reads what it always read.
    pub env: Vec<(String, String)>,
}

impl Spawn {
    /// The provider's default render timeout (its `timeout_seconds` Field,
    /// 300), which the client's own bound must exceed: a client that gives
    /// up first never sees the provider's bounded failure and its reason.
    pub const PROVIDER_DEFAULT_RENDER_TIMEOUT_S: u64 = 300;
    /// How long past the render timeout the client waits before it kills.
    pub const CLIENT_MARGIN_S: u64 = 30;

    /// The client's bound for a render timeout the operator set (or the
    /// provider's default when none): the render timeout plus a margin,
    /// never below the margin-plus-default the provider ships with.
    pub fn client_timeout(render_timeout_s: Option<u64>) -> Duration {
        let render = render_timeout_s.unwrap_or(Self::PROVIDER_DEFAULT_RENDER_TIMEOUT_S);
        Duration::from_secs(render + Self::CLIENT_MARGIN_S)
    }

    /// The pinned provider, run through uv from the `provider/` directory so
    /// the lockfile decides what is installed. The client waits the
    /// provider's default render timeout plus the margin (issue 76: it
    /// waited 120 s against a 300 s render and gave up first).
    pub fn pinned(provider_dir: &str) -> Self {
        Spawn {
            program: "uv".into(),
            args: ["run", "--frozen", "--no-dev", "openscad-mcp"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            cwd: Some(provider_dir.to_string()),
            timeout: Self::client_timeout(None),
            env: Vec::new(),
        }
    }

    /// The same, waiting for a render timeout the operator set.
    pub fn with_render_timeout(mut self, render_timeout_s: Option<u64>) -> Self {
        self.timeout = Self::client_timeout(render_timeout_s);
        self
    }

    /// The same, with variables for the child.
    pub fn with_env(mut self, env: Vec<(String, String)>) -> Self {
        self.env = env;
        self
    }
}

/// A live provider process.
pub struct Provider {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<String>,
    next_id: i64,
    timeout: Duration,
    server: ServerInfo,
    protocol: String,
    /// Set when a timeout killed the child: the holder must drop this
    /// provider and start another, and every later call refuses saying so.
    dead: bool,
}

impl Provider {
    /// Spawn, `initialize`, and REFUSE if it is not the pinned server.
    pub fn start(spawn: &Spawn, expect: &Expect) -> Result<Self> {
        let mut cmd = Command::new(&spawn.program);
        cmd.args(&spawn.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(dir) = &spawn.cwd {
            cmd.current_dir(dir);
        }
        for (k, v) in &spawn.env {
            cmd.env(k, v);
        }
        // ITS OWN PROCESS GROUP (issue 76). The provider runs openscad as a
        // grandchild; killing the provider alone orphaned a render at 100%
        // CPU (trace, main/228). With pgid == pid, one signal to the group
        // reaches everything the provider started.
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        let mut child = cmd
            .spawn()
            .with_context(|| format!("spawning provider {:?}", spawn.program))?;
        let stdin = child.stdin.take().ok_or_else(|| anyhow!("no stdin"))?;
        let stdout = child.stdout.take().ok_or_else(|| anyhow!("no stdout"))?;

        // A READER THREAD, so a provider that says nothing is a TIMEOUT rather
        // than a hang. A blocked read with no bound is the shape of a lost
        // turn, which the async-jobs issue in this milestone exists to fix at
        // the tool level; here it is the floor under it.
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });

        let mut p = Provider {
            child,
            stdin,
            rx,
            next_id: 0,
            timeout: spawn.timeout,
            server: ServerInfo {
                name: String::new(),
                version: String::new(),
            },
            protocol: String::new(),
            dead: false,
        };

        let init = p.request(
            "initialize",
            json!({
                "protocolVersion": expect.protocol,
                "capabilities": {},
                "clientInfo": {"name": "witness-marks", "version": env!("CARGO_PKG_VERSION")},
            }),
        )?;
        let result = init
            .get("result")
            .ok_or_else(|| anyhow!("initialize returned no result: {init}"))?;
        p.server = serde_json::from_value(
            result
                .get("serverInfo")
                .cloned()
                .ok_or_else(|| anyhow!("initialize returned no serverInfo"))?,
        )?;
        p.protocol = result
            .get("protocolVersion")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        expect
            .check(&p.server, &p.protocol)
            .context("the provider is not the pinned one; refusing")?;
        p.notify("notifications/initialized", json!({}))?;
        Ok(p)
    }

    /// Ask the provider which kernel it will run, and REFUSE if it is not
    /// the pinned one. Separate from [`Provider::start`] so the handshake
    /// stays a handshake and a caller that holds no kernel pin can still
    /// talk to a stub; the servers call both before the first answer.
    pub fn check_kernel(&mut self, expect: &Expect) -> Result<Kernel> {
        let answer = self.call("check_openscad", json!({}))?;
        if answer.is_error {
            bail!("check_openscad returned isError: {}", answer.payload);
        }
        let k = Kernel::from_payload(&answer.payload)?;
        expect
            .check_kernel(&k)
            .context("the kernel is not the pinned one; refusing")?;
        Ok(k)
    }

    pub fn server(&self) -> &ServerInfo {
        &self.server
    }

    /// Whether a timeout has killed this provider's process group.
    pub fn is_dead(&self) -> bool {
        self.dead
    }

    /// TERM the process group, KILL it two seconds later if anything is
    /// still there, reap the child. Returns what happened, for the refusal.
    fn kill_group(&mut self) -> String {
        let pid = self.child.id();
        #[cfg(unix)]
        {
            let signal = |sig: &str| {
                std::process::Command::new("kill")
                    .arg(sig)
                    .arg(format!("-{pid}"))
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
            };
            let termed = signal("-TERM");
            std::thread::sleep(Duration::from_secs(2));
            let killed = signal("-KILL");
            let _ = self.child.wait();
            return format!(
                "TERM {}, KILL {}",
                if termed { "delivered" } else { "found nothing" },
                if killed { "delivered" } else { "found nothing" }
            );
        }
        #[allow(unreachable_code)]
        {
            let _ = self.child.kill();
            let _ = self.child.wait();
            "child killed".to_string()
        }
    }

    pub fn protocol(&self) -> &str {
        &self.protocol
    }

    fn send(&mut self, v: &Value) -> Result<()> {
        writeln!(self.stdin, "{v}")?;
        self.stdin.flush()?;
        Ok(())
    }

    fn notify(&mut self, method: &str, params: Value) -> Result<()> {
        let v = json!({"jsonrpc": "2.0", "method": method, "params": params});
        self.send(&v)
    }

    fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        if self.dead {
            bail!("this provider was killed after a timeout; the holder must start another");
        }
        self.next_id += 1;
        let id = self.next_id;
        let v = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        self.send(&v)?;
        // READ UNTIL THE MATCHING ID. A server may interleave notifications,
        // and taking the first line as the answer is how a client comes to
        // report one call's result for another's question.
        loop {
            let line = match self.rx.recv_timeout(self.timeout) {
                Ok(l) => l,
                Err(RecvTimeoutError::Timeout) => {
                    // KILL THE GROUP, NOT THE PROVIDER ALONE, and say what was
                    // killed. Before this the call returned and the render
                    // ran on; the next call queued behind it (issue 76).
                    let pid = self.child.id();
                    let killed = self.kill_group();
                    self.dead = true;
                    bail!(
                        "provider did not answer {method} within {:?}; killed process group {pid} (the provider and any openscad it ran): {killed}. The next call starts a fresh provider",
                        self.timeout
                    )
                }
                Err(RecvTimeoutError::Disconnected) => {
                    bail!("provider closed its stdout during {method}")
                }
            };
            let v: Value = match serde_json::from_str(&line) {
                Ok(v) => v,
                Err(_) => continue, // not JSON: banner or log line, not an answer
            };
            if v.get("id").and_then(Value::as_i64) == Some(id) {
                if let Some(err) = v.get("error") {
                    bail!("provider returned an error for {method}: {err}");
                }
                return Ok(v);
            }
        }
    }

    /// The provider's advertised tools, with their serialized schemas.
    pub fn list_tools(&mut self) -> Result<Vec<Value>> {
        let v = self.request("tools/list", json!({}))?;
        Ok(v.get("result")
            .and_then(|r| r.get("tools"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }

    /// Call one tool. The structured payload is preferred over the text
    /// rendering, and the diagnostics ride along either way.
    pub fn call(&mut self, tool: &str, args: Value) -> Result<ToolAnswer> {
        let v = self.request("tools/call", json!({"name": tool, "arguments": args}))?;
        let result = v
            .get("result")
            .ok_or_else(|| anyhow!("tools/call returned no result"))?;
        Ok(ToolAnswer::from_result(tool, result))
    }

    /// Prefer `structuredContent`; fall back to the FIRST TEXT BLOCK THAT
    /// PARSES AS JSON, which this server emits for every tool -- last, after
    /// the per-view digests, when there are images. A reply with text blocks
    /// and none of them JSON keeps the first as a string under `text` rather
    /// than being discarded.
    ///
    /// MEASURED 2026-12-31 against `render`: the blocks are digest, image,
    /// digest, image, metadata. The previous rule -- take the first text
    /// block, parse it if you can -- returned `{"text": "View: isometric |
    /// ..."}` and the metadata (errors, warnings, echo_output, bbox) never
    /// reached anyone. The diagnostics read from THIS value, so under the old
    /// rule a render's warnings were invisible too.
    fn payload_of(result: &Value) -> Value {
        if let Some(sc) = result.get("structuredContent") {
            if !sc.is_null() {
                return sc.clone();
            }
        }
        let mut first_text: Option<&str> = None;
        if let Some(arr) = result.get("content").and_then(Value::as_array) {
            for c in arr {
                if let Some(t) = c.get("text").and_then(Value::as_str) {
                    if let Ok(v) = serde_json::from_str::<Value>(t) {
                        return v;
                    }
                    first_text.get_or_insert(t);
                }
            }
        }
        match first_text {
            Some(t) => {
                let mut m = Map::new();
                m.insert("text".into(), Value::String(t.to_string()));
                Value::Object(m)
            }
            None => Value::Null,
        }
    }

    pub fn measure(&mut self, scad: &str) -> Result<ToolAnswer> {
        self.call("measure", json!({"scad_content": scad}))
    }

    /// Measure with view state pinned, and SAY SO.
    ///
    /// This is the call that should be used instead of [`Provider::measure`]
    /// whenever the model is a real file rather than a snippet, because a real
    /// file carries its own display settings and a measurement inherits them.
    /// mcp note 30 is the incident: an overhang scan reported PASS on empty
    /// space because `explode = 80` had moved the part out of the probe box.
    ///
    /// Returns the answer and the pinning plan, so the caller can put
    /// [`view::Pinning::notes`] into the envelope's warnings. The notes are
    /// not optional in spirit: a measurement that quietly changed its own
    /// inputs is not better than one that silently inherited them.
    pub fn measure_pinned(
        &mut self,
        scad: &str,
        declared_view_params: &[&str],
    ) -> Result<(ToolAnswer, view::Pinning)> {
        let plan = view::Pinning::plan(&view::detect(scad, declared_view_params));
        let mut args = Map::new();
        args.insert("scad_content".into(), Value::String(scad.to_string()));
        if !plan.pinned.is_empty() {
            args.insert("variables".into(), Value::Object(plan.pinned.clone()));
        }
        let answer = self.call("measure", Value::Object(args))?;
        Ok((answer, plan))
    }

    /// Measure a subject WITH its known-positive controls, in the same
    /// session, through the same code path.
    ///
    /// The controls are measured first on purpose. If the probe is broken, the
    /// caller learns that before reading anything about the subject, and the
    /// subject's result arrives already labelled as unverified rather than
    /// being presented and retracted.
    ///
    /// Returns the subject's answer, the control tally, and the verdict. A
    /// [`controls::Trust::Blind`] verdict means a clear result from this probe
    /// means NOTHING, and the reasons say which control was silent.
    pub fn measure_with_controls(
        &mut self,
        scad: &str,
        ctls: &[controls::Control],
    ) -> Result<(ToolAnswer, wm_envelope::Controls, controls::Trust)> {
        let mut results = Vec::with_capacity(ctls.len());
        for c in ctls {
            let a = self.measure(c.model)?;
            results.push((*c, controls::bit(&a.payload)));
        }
        let (tally, trust) = controls::tally(&results);
        let subject = self.measure(scad)?;
        Ok((subject, tally, trust))
    }

    pub fn validate(&mut self, scad: &str) -> Result<ToolAnswer> {
        self.call("validate", json!({"scad_content": scad}))
    }

    pub fn scad_eval(&mut self, scad: &str, exprs: &[&str]) -> Result<ToolAnswer> {
        self.call(
            "scad_eval",
            json!({"scad_content": scad, "expressions": exprs}),
        )
    }
}

impl ToolAnswer {
    /// The measured extent, where the provider reported one.
    ///
    /// REQUIRES BOTH CORNERS. A payload carrying only `bbox_min` is not a box,
    /// and inventing the other corner as the origin would manufacture an
    /// extent the provider never claimed.
    pub fn bbox(&self) -> Option<[[f64; 3]; 2]> {
        fn triple(v: &Value) -> Option<[f64; 3]> {
            let a = v.as_array()?;
            if a.len() != 3 {
                return None;
            }
            Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?])
        }
        let lo = triple(self.payload.get("bbox_min")?)?;
        let hi = triple(self.payload.get("bbox_max")?)?;
        Some([lo, hi])
    }

    /// True when any value in the payload is the provider's `UNRESOLVED`
    /// marker, at any depth.
    ///
    /// SEARCHED RECURSIVELY on purpose. The marker turns up inside nested
    /// per-part and per-component records, and a top-level-only check would
    /// report a clean measurement whose inputs never resolved.
    pub fn has_unresolved(&self) -> bool {
        fn walk(v: &Value) -> bool {
            match v {
                Value::String(s) => s.contains("UNRESOLVED"),
                Value::Array(a) => a.iter().any(walk),
                Value::Object(m) => m.values().any(walk),
                _ => false,
            }
        }
        walk(&self.payload)
    }

    /// `validate`'s verdict, where the payload carries one.
    pub fn valid(&self) -> Option<bool> {
        self.payload.get("valid").and_then(Value::as_bool)
    }

    /// What the status derivation sees.
    pub fn observed(&self) -> Observed<'_> {
        Observed {
            empty: self.is_empty_result(),
            is_error: self.is_error,
            valid: self.valid(),
            unresolved: self.has_unresolved(),
            errors: &self.diagnostics.errors,
            bbox: self.bbox(),
        }
    }

    /// Wrap this answer in the envelope every result travels in.
    ///
    /// The subject is attached ONLY when the provider reported an extent, so
    /// an envelope never carries a box the provider did not measure.
    pub fn envelope<T>(
        &self,
        value: Option<T>,
        model: &str,
        params: &str,
        kernel: &str,
        timestamp: &str,
        controls: Controls,
    ) -> Envelope<T> {
        let observed = self.observed();
        let status = Status::derive(&observed);
        let subject = self.bbox().map(Subject::from_bbox);
        let mut warnings = self.diagnostics.warnings.clone();
        warnings.extend(self.diagnostics.hints.iter().cloned());
        warnings.extend(self.diagnostics.deprecated.iter().cloned());
        // A VERDICT THAT IS NOT OK SAYS WHY, in the same place every other
        // word to the caller goes. Found on day 1 of section 10 test 4 (ibis,
        // #63): four tools answered `refused, value null, warnings []` for every
        // model, and a section above the model answered `failed` with nothing
        // said -- the derivation knew the reason and kept it. The provider's
        // own errors are carried as words first; a rule-derived refusal names
        // its rule. The envelope's thesis, applied to itself.
        if status != Status::Ok {
            warnings.extend(observed.errors.iter().map(|e| format!("error: {e}")));
            if warnings.is_empty() {
                warnings.push(Self::reason_for(&observed, status));
            }
        }
        Envelope {
            // A VALUE IS CARRIED ONLY BY AN `Ok`. Returning a number beside
            // `refused` or `failed` invites a caller to read the number and
            // ignore the word, which is the whole shape of a stale claim.
            value: if status == Status::Ok { value } else { None },
            status,
            subject,
            provenance: Provenance::of(model, params, kernel, timestamp),
            controls,
            warnings,
        }
    }
}

impl ToolAnswer {
    /// Why `Status::derive` said what it said, in the derivation's own order,
    /// for an answer that otherwise carries no words about it.
    fn reason_for(o: &Observed<'_>, status: Status) -> String {
        if o.is_error {
            return "failed: the provider flagged the call itself as an error".into();
        }
        if o.unresolved {
            return "refused: the answer carries a value the model could not resolve (UNRESOLVED), so a number derived from it is not a measurement".into();
        }
        if o.valid == Some(false) {
            return "refused: the provider's validate verdict is false".into();
        }
        if o.empty {
            return "empty: the provider's own empty flag is set; nothing was there to measure"
                .into();
        }
        match o.bbox {
            None => "refused: the answer carries no measured extent (no bbox), so there is no subject to judge".into(),
            Some(b) if wm_envelope::zero_extent(&b) => "refused: the measured extent is zero on at least one axis".into(),
            Some(_) => format!("{status:?}: no reason could be derived"),
        }
    }
}

/// Hand-written rather than derived, and it prints what the client is TALKING
/// TO. A test that asserts a refusal needs `Debug`, and the useful thing to see
/// when a refusal does not happen is which server answered.
impl std::fmt::Debug for Provider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Provider")
            .field("server", &self.server)
            .field("protocol", &self.protocol)
            .field("timeout", &self.timeout)
            .finish()
    }
}

impl Drop for Provider {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_is_named() {
        assert!(!LAYER.is_empty());
    }

    const TOML: &str = r#"
[provider]
name = "openscad-mcp"
version = "0.6.1"
server_info_name = "OpenSCAD MCP Server"
server_info_version = "4.2.0"
mcp_protocol = "2024-11-05"
"#;

    #[test]
    fn expectations_come_from_the_file() {
        let e = Expect::from_provider_toml(TOML).expect("parses");
        assert_eq!(e.server_name, "OpenSCAD MCP Server");
        assert_eq!(e.server_version, "4.2.0");
        assert_eq!(e.protocol, "2024-11-05");
    }

    /// A PROVIDER.toml that names none of the three must REFUSE. An `Expect`
    /// with blank fields would match any server, which is a guard whose blind
    /// state and whose safe state are the same bytes.
    #[test]
    fn a_file_without_expectations_is_refused() {
        let err =
            Expect::from_provider_toml("[provider]\nname = \"x\"\n").expect_err("must refuse");
        assert!(
            err.to_string().contains("refusing"),
            "the refusal must say so: {err}"
        );
    }

    /// The PyPI version is NOT the serverInfo version, and a client that
    /// compared against 0.6.1 would refuse every real run.
    #[test]
    fn the_pypi_version_is_not_the_server_version() {
        let e = Expect::from_provider_toml(TOML).expect("parses");
        assert_ne!(e.server_version, "0.6.1");
        assert_eq!(e.server_version, "4.2.0");
    }

    fn info(name: &str, version: &str) -> ServerInfo {
        ServerInfo {
            name: name.into(),
            version: version.into(),
        }
    }

    #[test]
    fn the_pinned_server_is_accepted() {
        let e = Expect::from_provider_toml(TOML).expect("parses");
        e.check(&info("OpenSCAD MCP Server", "4.2.0"), "2024-11-05")
            .expect("the pinned server must be accepted");
    }

    #[test]
    fn a_different_version_is_refused() {
        let e = Expect::from_provider_toml(TOML).expect("parses");
        let err = e
            .check(&info("OpenSCAD MCP Server", "4.3.0"), "2024-11-05")
            .expect_err("a different version must be refused");
        assert!(
            err.to_string().contains("4.3.0"),
            "name what it found: {err}"
        );
    }

    #[test]
    fn a_different_server_is_refused() {
        let e = Expect::from_provider_toml(TOML).expect("parses");
        let err = e
            .check(&info("Some Other Server", "4.2.0"), "2024-11-05")
            .expect_err("a different server must be refused");
        assert!(err.to_string().contains("Some Other Server"), "{err}");
    }

    #[test]
    fn a_different_protocol_is_refused() {
        let e = Expect::from_provider_toml(TOML).expect("parses");
        let err = e
            .check(&info("OpenSCAD MCP Server", "4.2.0"), "2025-06-18")
            .expect_err("a different protocol must be refused");
        assert!(err.to_string().contains("2025-06-18"), "{err}");
    }

    /// The emptiness hint is the sentence that says WHY there is no geometry,
    /// and it arrives as an object rather than a string.
    #[test]
    fn hints_survive_as_objects() {
        let payload = json!({
            "empty": true,
            "errors": [],
            "warnings": ["a warning as a plain string"],
            "hints": [{"code": "empty_output", "hint": "A difference() may have removed everything."}],
            "deprecated": [],
        });
        let d = Diagnostics::from_payload(&payload);
        assert_eq!(d.hints.len(), 1);
        assert!(
            d.hints[0].contains("difference()"),
            "the hint's text must survive, got {:?}",
            d.hints
        );
        assert_eq!(d.warnings, vec!["a warning as a plain string"]);
        assert!(!d.is_clean(), "a warning means not clean");
    }

    /// A payload with no diagnostic arrays is CLEAN, not malformed: the
    /// provider omits them when there is nothing to say.
    #[test]
    fn absent_diagnostics_are_clean_not_missing() {
        let d = Diagnostics::from_payload(&json!({"volume": 1000.0}));
        assert!(d.is_clean());
        assert!(d.errors.is_empty() && d.hints.is_empty());
    }

    /// Empty is a VALUE on the provider's wire too, and this is the flag the
    /// envelope's `empty` status is derived from.
    #[test]
    fn empty_is_read_from_the_flag_not_from_a_zero() {
        let empty = ToolAnswer {
            tool: "measure".into(),
            payload: json!({"empty": true, "volume": 0.0, "triangle_count": 0}),
            diagnostics: Diagnostics::default(),
            is_error: false,
            content: Vec::new(),
        };
        assert!(empty.is_empty_result());
        // A REAL ZERO-VOLUME ANSWER IS NOT THE SAME THING. A 2D result or a
        // degenerate solid can measure 0.0 and be present; only the flag says
        // the model evaluated to no geometry.
        let zero = ToolAnswer {
            payload: json!({"volume": 0.0, "triangle_count": 0}),
            ..empty.clone()
        };
        assert!(
            !zero.is_empty_result(),
            "a zero volume is not the empty flag"
        );
    }

    #[test]
    fn structured_content_wins_over_the_text_rendering() {
        let result = json!({
            "structuredContent": {"volume": 1000.0},
            "content": [{"type": "text", "text": "{\"volume\": 999.0}"}],
        });
        assert_eq!(Provider::payload_of(&result)["volume"], 1000.0);
    }

    /// A text block that is not JSON must be KEPT. The provider renders
    /// argument-validation failures as prose, and discarding it leaves a
    /// caller with an error it cannot read.
    #[test]
    fn a_non_json_text_block_is_kept_not_dropped() {
        let result = json!({
            "content": [{"type": "text", "text": "1 validation error for call[measure]"}],
            "isError": true,
        });
        let p = Provider::payload_of(&result);
        assert!(
            p["text"]
                .as_str()
                .unwrap_or("<no text field at all>")
                .contains("validation error"),
            "got {p}"
        );
    }

    #[test]
    fn the_six_tools_are_named() {
        assert_eq!(TOOLS.len(), 6);
        assert!(TOOLS.contains(&"measure") && TOOLS.contains(&"get_project_files"));
    }
}

#[cfg(test)]
mod envelope_tests {
    use super::*;

    fn answer(payload: Value, is_error: bool) -> ToolAnswer {
        let diagnostics = Diagnostics::from_payload(&payload);
        ToolAnswer {
            tool: "measure".into(),
            payload,
            diagnostics,
            is_error,
            content: Vec::new(),
        }
    }

    /// #63 (ibis, section 10 test 4): `refused, value null, warnings []` for
    /// every model, and `failed` with nothing said. The reason is derived
    /// here, so it is said here.
    #[test]
    fn a_verdict_that_is_not_ok_names_its_reason() {
        let no_bbox = answer(json!({"volume": 1.0}), false);
        let e = wrap(&no_bbox);
        assert_eq!(e.status, Status::Refused);
        assert!(
            e.warnings.iter().any(|w| w.contains("no measured extent")),
            "{:?}",
            e.warnings
        );
        let errored = answer(
            json!({"errors": ["ERROR: Current top level object is not a 2D object."], "bbox_min": [0,0,0], "bbox_max": [1,1,1]}),
            false,
        );
        let e = wrap(&errored);
        assert_eq!(e.status, Status::Failed);
        assert!(
            e.warnings.iter().any(|w| w.contains("not a 2D object")),
            "the provider's own words: {:?}",
            e.warnings
        );
        let flat = answer(json!({"bbox_min": [0,0,0], "bbox_max": [1,1,0]}), false);
        let e = wrap(&flat);
        assert!(
            e.warnings
                .iter()
                .any(|w| w.contains("zero on at least one axis")),
            "{:?}",
            e.warnings
        );
        let good = answer(json!({"bbox_min": [0,0,0], "bbox_max": [1,1,1]}), false);
        assert!(
            wrap(&good).warnings.is_empty(),
            "an Ok answer gets no invented warning"
        );
    }

    fn wrap(a: &ToolAnswer) -> Envelope<f64> {
        a.envelope(
            Some(1000.0),
            "cube(10);",
            "{}",
            "openscad 2026.10.14",
            "2026-11-16T00:00:00Z",
            Controls { ran: 1, bit: 1 },
        )
    }

    const SOLID: &str = r#"{
        "volume": 1000.0, "empty": false,
        "bbox_min": [0.0, 0.0, 0.0], "bbox_max": [10.0, 10.0, 10.0],
        "errors": [], "warnings": [], "hints": [], "deprecated": []
    }"#;

    #[test]
    fn a_measured_solid_becomes_an_ok_envelope_with_its_subject() {
        let a = answer(serde_json::from_str(SOLID).expect("fixture parses"), false);
        let e = wrap(&a);
        assert_eq!(e.status, Status::Ok);
        assert_eq!(e.value, Some(1000.0));
        let s = e.subject.expect("a measured solid has a subject");
        assert_eq!(s.bbox[1][0], 10.0);
        assert_eq!(e.provenance.kernel, "openscad 2026.10.14");
        assert_eq!(e.provenance.model_hash.len(), 64);
    }

    /// A box the provider never reported must not be invented. Half a box is
    /// not a box: filling the missing corner with the origin would manufacture
    /// an extent, and an extent is what the Ok verdict rests on.
    #[test]
    fn half_a_bounding_box_is_no_bounding_box() {
        let a = answer(json!({"volume": 1.0, "bbox_min": [0.0, 0.0, 0.0]}), false);
        assert_eq!(a.bbox(), None);
        let e = wrap(&a);
        assert_eq!(e.status, Status::Refused, "no extent is not a pass");
        assert!(e.subject.is_none(), "no box reported, no subject attached");
    }

    /// mcp note 30, as an envelope: a probe that measured empty space.
    #[test]
    fn a_zero_extent_subject_is_refused_and_carries_no_value() {
        let a = answer(
            json!({"volume": 0.0, "bbox_min": [0.0, 0.0, 0.0], "bbox_max": [10.0, 10.0, 0.0]}),
            false,
        );
        let e = wrap(&a);
        assert_eq!(e.status, Status::Refused);
        assert_eq!(e.value, None, "a refusal must not carry a number");
    }

    /// The provider's real empty answer: the flag, the note, and the hint that
    /// says why. All three survive into the envelope.
    #[test]
    fn the_providers_empty_answer_becomes_an_empty_envelope_keeping_its_hint() {
        let a = answer(
            json!({
                "empty": true, "volume": 0.0,
                "bbox_min": [0.0, 0.0, 0.0], "bbox_max": [0.0, 0.0, 0.0],
                "errors": [], "warnings": [],
                "hints": [{"code": "empty_output", "hint": "A difference() may have removed everything."}],
                "deprecated": []
            }),
            false,
        );
        let e = wrap(&a);
        assert_eq!(e.status, Status::Empty);
        assert_eq!(e.value, None);
        assert!(
            e.warnings.iter().any(|w| w.contains("difference()")),
            "the hint explaining the emptiness must reach the caller: {:?}",
            e.warnings
        );
    }

    /// UNRESOLVED nested inside a per-part record. A top-level-only check
    /// reports a clean measurement whose inputs never resolved.
    #[test]
    fn unresolved_is_found_at_any_depth() {
        let a = answer(
            json!({
                "volume": 1.0,
                "bbox_min": [0.0, 0.0, 0.0], "bbox_max": [1.0, 1.0, 1.0],
                "parts": [{"name": "stage", "thickness": "UNRESOLVED"}]
            }),
            false,
        );
        assert!(a.has_unresolved(), "the marker is nested, not top level");
        assert_eq!(wrap(&a).status, Status::Refused);
    }

    #[test]
    fn an_errored_call_is_a_failed_envelope_with_no_value() {
        let a = answer(
            json!({"text": "1 validation error for call[measure]"}),
            true,
        );
        let e = wrap(&a);
        assert_eq!(e.status, Status::Failed);
        assert_eq!(e.value, None, "a failure must not carry a number");
    }

    #[test]
    fn an_invalid_model_is_refused() {
        let a = answer(
            json!({"valid": false, "bbox_min": [0.0,0.0,0.0], "bbox_max": [1.0,1.0,1.0]}),
            false,
        );
        assert_eq!(wrap(&a).status, Status::Refused);
    }

    /// Every envelope serializes with its status present, whatever the
    /// verdict. A consumer reading only `value` still cannot mistake a
    /// refusal for a measurement, because `value` is null for both and the
    /// word that distinguishes them is always there.
    #[test]
    fn every_verdict_serializes_with_its_status() {
        for (payload, is_err, want) in [
            (
                serde_json::from_str::<Value>(SOLID).expect("parses"),
                false,
                "ok",
            ),
            (json!({"empty": true}), false, "empty"),
            (json!({"valid": false}), false, "refused"),
            (json!({"text": "boom"}), true, "failed"),
        ] {
            let e = wrap(&answer(payload, is_err));
            let j = serde_json::to_value(&e).expect("serializes");
            assert_eq!(j["status"], want);
            assert!(j.get("status").is_some(), "status is never absent");
        }
    }
}

#[cfg(test)]
mod render_reply_tests {
    //! The reply shape `render` really has, captured 2026-12-31
    //! (`tests/fixtures/layer-v/CAPTURED.toml`): a text DIGEST per view, the
    //! image, and the metadata JSON LAST. The client used to take the first
    //! text block as the payload and lost everything after it.
    use super::*;

    fn render_shaped() -> Value {
        json!({
            "content": [
                {"type": "text", "text": "View: isometric | projection: perspective | scale: unknown (auto-fit)"},
                {"type": "image", "mimeType": "image/png", "data": "iVBORw0KGgo="},
                {"type": "text", "text": "{\"mode\": \"views\", \"errors\": [], \"warnings\": [\"WARNING: x\"], \"views\": [\"isometric\"], \"success\": true}"}
            ],
            "isError": false
        })
    }

    #[test]
    fn the_payload_is_the_metadata_block_not_the_first_digest() {
        let payload = Provider::payload_of(&render_shaped());
        assert_eq!(
            payload["mode"], "views",
            "the JSON block, wherever it sits: {payload}"
        );
        assert!(
            payload.get("text").is_none(),
            "the digest must not be mistaken for the payload"
        );
        // The diagnostics read from the payload, so under the old rule a
        // render's warnings were invisible.
        let d = Diagnostics::from_payload(&payload);
        assert_eq!(d.warnings, vec!["WARNING: x".to_string()]);
    }

    #[test]
    fn a_reply_with_text_and_no_json_keeps_its_first_text() {
        let r = json!({"content": [{"type": "text", "text": "just words"}, {"type": "text", "text": "more words"}]});
        assert_eq!(Provider::payload_of(&r)["text"], "just words");
    }

    #[test]
    fn structured_content_still_wins_over_every_block() {
        let mut r = render_shaped();
        r["structuredContent"] = json!({"mode": "structured"});
        assert_eq!(Provider::payload_of(&r)["mode"], "structured");
    }
}
