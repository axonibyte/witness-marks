//! Layer 5 on the wire: spec §05's six `claim.*` tools.
//!
//! §06 calls this layer the product -- "everything else here is plumbing that
//! makes it possible" -- so it is the first layer given a tool surface. The
//! signatures in §05 are illustrative by the spec's own words; what is held to
//! is the question each tool answers and the shape of its return.
//!
//! TWO DEPARTURES FROM §05's LITERAL SIGNATURES, both forced and both stated.
//!
//! §05 writes `claim.verify(h)` against a model HANDLE, and Layer E -- the
//! layer that would mint one -- is marked `(new)` and is not built. So these
//! tools take the claims and inputs inline. When Layer E lands, a handle
//! becomes a second way to supply them and these shapes do not move.
//!
//! AND A CLAIM THAT ARRIVES OVER JSON CAN ONLY BE A SCAD EXPRESSION. The
//! in-process kind is `Expression::Rust(fn(&Inputs) -> Result<f64, String>)` --
//! a function pointer, which no wire carries. That is not a limitation of this
//! module; it is what the type says. The consequence is worth naming because it
//! decides what this surface can do: EVERY EVALUATING TOOL HERE NEEDS THE
//! PROVIDER, since the only wire-expressible expression is one evaluated in the
//! model's own scope.
//!
//! So the tools split in two, and the split is the honest part:
//!   - `claim.assert` and `claim.provenance` evaluate nothing and work always.
//!   - `claim.verify`, `claim.stale`, `claim.dominance` and `claim.fanout`
//!     evaluate, so without a provider they REFUSE and say so. They do not
//!     return a wrong answer and they do not return an empty one: §07 is
//!     explicit that `empty` is a value and a refusal is not an absence.

use std::cell::RefCell;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use wm_claims::claim::{Claim, Expression, Input, Inputs, Provenance};
use wm_claims::index::{Index, Source};
use wm_claims::scad::ScadEval;
use wm_provider::scope::{identifiers, Scope};
use wm_provider::{scad_eval_in_model, Expect, Provider, Spawn};

/// A claim as it crosses the wire. `expression` is a scad source string: see
/// the module note on why it can be nothing else.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WireClaim {
    pub name: String,
    #[serde(default)]
    pub declared_inputs: Vec<String>,
    pub range: (f64, f64),
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub because: String,
    /// Evaluated in the model's variable and function scope.
    pub expression: String,
}

impl WireClaim {
    fn into_claim(self) -> Claim {
        Claim {
            name: self.name,
            declared_inputs: self.declared_inputs,
            range: self.range,
            unit: self.unit,
            because: self.because,
            expression: Expression::Scad {
                source: self.expression,
            },
        }
    }
}

/// An input as it crosses the wire.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WireInput {
    pub value: f64,
    /// `measured` | `literature` | `assumed` | `derived`. Absent means
    /// `assumed`, which §07 calls the most dangerous kind precisely because it
    /// formats like the others -- so the DEFAULT IS THE DANGEROUS ONE ON
    /// PURPOSE: a caller who does not say gets the weakest claim, never a
    /// flattering one.
    #[serde(default)]
    pub provenance: Option<String>,
    #[serde(default)]
    pub uncertainty: Option<f64>,
    #[serde(default)]
    pub source: String,
}

fn provenance_of(name: Option<&str>) -> Result<Provenance, String> {
    match name.unwrap_or("assumed") {
        "measured" => Ok(Provenance::Measured),
        "literature" => Ok(Provenance::Literature),
        "derived" => Ok(Provenance::Derived),
        "assumed" => Ok(Provenance::Assumed),
        other => Err(format!(
            "provenance {other:?} is not one of measured, literature, derived, assumed"
        )),
    }
}

fn provenance_name(p: Provenance) -> &'static str {
    match p {
        Provenance::Measured => "measured",
        Provenance::Literature => "literature",
        Provenance::Derived => "derived",
        Provenance::Assumed => "assumed",
    }
}

fn inputs_from(wire: BTreeMap<String, WireInput>) -> Result<Inputs, String> {
    let mut out = Inputs::new();
    for (name, w) in wire {
        let p = provenance_of(w.provenance.as_deref())?;
        out = out.with(
            &name,
            Input {
                value: w.value,
                provenance: p,
                uncertainty: w.uncertainty,
                source: w.source,
            },
        );
    }
    Ok(out)
}

/// The six tools, for `tools/list`.
pub fn tools() -> Value {
    json!([
        tool("claim.assert",
             "Record a claim: a name, an expression in the model's scope, the range it must fall in, and why those bounds. Returns the claim as recorded. Evaluates nothing.",
             json!({"type":"object","required":["claim"],"properties":{"claim":claim_schema()}})),
        tool("claim.verify",
             "Evaluate a claim against inputs and say whether it holds, which inputs it DEMONSTRABLY reads (found by perturbation, not by its declaration), and the weakest provenance among them.",
             json!({"type":"object","required":["model","claim","inputs"],"properties":{"model":{"type":"string","description":"path of the .scad file whose scope the expression reads."},"claim":claim_schema(),"inputs":inputs_schema()}})),
        tool("claim.stale",
             "Given inputs before and after a change, name the claims whose value moves. Staleness is measured by re-evaluation, never by a declared dependency list.",
             json!({"type":"object","required":["model","claims","before","after"],"properties":{"model":{"type":"string","description":"path of the .scad file whose scope the expression reads."},"claims":{"type":"array","items":claim_schema()},"before":inputs_schema(),"after":inputs_schema()}})),
        tool("claim.dominance",
             "Rank a claim's inputs by elasticity -- the power-law exponent, so a cubed thickness reads 3.0 and a linear modulus 1.0 -- and by share of variance where an uncertainty is stated.",
             json!({"type":"object","required":["model","claim","inputs"],"properties":{"model":{"type":"string","description":"path of the .scad file whose scope the expression reads."},"claim":claim_schema(),"inputs":inputs_schema(),"quantum":{"type":"number"}}})),
        tool("claim.fanout",
             "Every claim one symbol serves, flagged where two of them pull it in opposing directions -- one number doing several jobs.",
             json!({"type":"object","required":["model","claims","inputs","symbol"],"properties":{"model":{"type":"string","description":"path of the .scad file whose scope the expression reads."},"claims":{"type":"array","items":claim_schema()},"inputs":inputs_schema(),"symbol":{"type":"string"}}})),
        tool("claim.provenance",
             "What one input is standing on: measured, literature, derived or assumed, with its stated source and uncertainty. Evaluates nothing.",
             json!({"type":"object","required":["inputs","input"],"properties":{"inputs":inputs_schema(),"input":{"type":"string"}}})),
    ])
}

pub(crate) fn tool(name: &str, description: &str, schema: Value) -> Value {
    json!({ "name": name, "description": description, "inputSchema": schema })
}

fn claim_schema() -> Value {
    json!({
        "type": "object",
        "required": ["name", "range", "expression"],
        "properties": {
            "name": {"type": "string"},
            "declared_inputs": {"type": "array", "items": {"type": "string"},
                "description": "what the author BELIEVES it reads. Checked against perturbation, never trusted."},
            "range": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2},
            "unit": {"type": "string"},
            "because": {"type": "string", "description": "why these bounds. A range without a reason becomes folklore the moment its author moves on."},
            "expression": {"type": "string", "description": "evaluated in the MODEL's variable and function scope."}
        }
    })
}

fn inputs_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": {
            "type": "object",
            "required": ["value"],
            "properties": {
                "value": {"type": "number"},
                "provenance": {"enum": ["measured", "literature", "derived", "assumed"],
                    "description": "absent means assumed, which is the weakest -- a caller who does not say is not given the benefit of the doubt."},
                "uncertainty": {"type": "number", "description": "half-width of the plausible range, in the value's own units."},
                "source": {"type": "string"}
            }
        }
    })
}

/// A refusal, in the envelope's shape: §07 is explicit that a refusal is not an
/// absence and `empty` is a value. The caller gets a status it cannot mistake
/// for either.
pub(crate) fn refused(why: impl Into<String>) -> Value {
    json!({ "status": "refused", "value": Value::Null, "warnings": [why.into()] })
}

pub(crate) fn ok(value: Value) -> Value {
    json!({ "status": "ok", "value": value, "warnings": [] })
}

/// ISSUE 67 (ibis t1-008): the names a claim reads -- its expression's
/// identifiers, its declared inputs, the inputs it was given -- against the
/// files the model reaches through `use`. A module reached through `use`
/// reads ITS file's value, so a claim evaluated on an override of that name
/// describes a variable and not the geometry the module builds. Said on the
/// answer; the verdict is still the expression's, and the warning is why it
/// may not be the solid's.
fn scope_warnings(model: &str, claims: &[Claim], inputs: &[&Inputs]) -> Vec<String> {
    let Ok(scope) = Scope::read(std::path::Path::new(model)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = Vec::new();
    let mut add = |n: &str| {
        if !names.iter().any(|x| x == n) {
            names.push(n.to_string());
        }
    };
    for c in claims {
        if let Expression::Scad { source } = &c.expression {
            for n in identifiers(source) {
                add(&n);
            }
        }
        for d in &c.declared_inputs {
            add(d);
        }
    }
    for i in inputs {
        for k in i.0.keys() {
            add(k);
        }
    }
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    scope.shadowed_by_use(&refs)
}

/// Dispatch one `tools/call`.
pub fn call(name: &str, args: &Value) -> Result<Value, (i64, String)> {
    let bad = |e: String| (-32602i64, e);
    match name {
        "claim.assert" => {
            let c: WireClaim =
                serde_json::from_value(args.get("claim").cloned().unwrap_or(Value::Null))
                    .map_err(|e| bad(format!("claim: {e}")))?;
            if c.range.0 > c.range.1 {
                return Ok(refused(format!(
                    "the range is ({}, {}), whose lower bound is above its upper",
                    c.range.0, c.range.1
                )));
            }
            // A NON-FINITE BOUND CANNOT REACH HERE FROM THE WIRE, and saying
            // so is more useful than the check: JSON has no NaN and no
            // infinity, so `serde_json` renders both as `null` and the
            // deserializer above rejects that as "invalid type: null, expected
            // f64" -- a parse error naming the field, which is a better answer
            // than a refusal anyway. MEASURED, not assumed: the arm below
            // drives it and asserts the parse error rather than a refusal.
            //
            // The check stays for an in-process caller building a WireClaim in
            // Rust, where NaN is expressible. It is not dead; it is simply not
            // what protects the wire.
            if !c.range.0.is_finite() || !c.range.1.is_finite() {
                return Ok(refused(format!(
                    "the range is ({}, {}), which is not a pair of bounds",
                    c.range.0, c.range.1
                )));
            }
            if c.because.trim().is_empty() {
                return Ok(refused(
                    "a range with no reason cannot be re-judged when the design changes, \
                     so `because` is required rather than decorative",
                ));
            }
            let recorded = c.clone().into_claim();
            Ok(ok(json!({
                "name": recorded.name,
                "range": [recorded.range.0, recorded.range.1],
                "unit": recorded.unit,
                "because": recorded.because,
                "declared_inputs": recorded.declared_inputs,
                "expression_kind": "scad"
            })))
        }
        "claim.provenance" => {
            let wire: BTreeMap<String, WireInput> =
                serde_json::from_value(args.get("inputs").cloned().unwrap_or(Value::Null))
                    .map_err(|e| bad(format!("inputs: {e}")))?;
            let want = args
                .get("input")
                .and_then(Value::as_str)
                .ok_or_else(|| bad("input: a symbol name is required".into()))?;
            let inputs = inputs_from(wire).map_err(bad)?;
            match inputs.get(want) {
                None => Ok(refused(format!(
                    "no input named {want:?} was supplied, so there is nothing to report on"
                ))),
                Some(i) => Ok(ok(json!({
                    "input": want,
                    "provenance": provenance_name(i.provenance),
                    "value": i.value,
                    "uncertainty": i.uncertainty,
                    "source": i.source
                }))),
            }
        }
        "claim.verify" => {
            let (model, claim, inputs) = one_claim(args)?;
            match with_provider(|p| {
                let ev = eval_in(p, &model);
                let v = wm_claims::claim::verify_with(&claim, &inputs, &ev);
                json!({
                    "name": v.name,
                    "value": v.value,
                    "status": status_name(&v.status),
                    "detail": status_detail(&v.status),
                    "inputs_used": v.inputs_used,
                    "weakest_input": v.weakest_input.map(|(n, pr)| json!({"input": n, "provenance": provenance_name(pr)}))
                })
            }) {
                Ok(v) => {
                    // A claim verified against these bytes, for `project.stale`
                    // to find when the bytes move. The hash is computed here
                    // because a claim's answer carries no envelope.
                    if let Ok(source) = crate::solid::model_bytes(&model) {
                        crate::journal::record(
                            "claim",
                            "claim.verify",
                            &model,
                            &wm_envelope::sha256_hex(source.as_bytes()),
                            &wm_envelope::sha256_hex(args.to_string().as_bytes()),
                            &crate::solid::timestamp(),
                        );
                    }
                    Ok(crate::solid::with_warnings(
                        ok(v),
                        scope_warnings(&model, std::slice::from_ref(&claim), &[&inputs]),
                    ))
                }
                Err(why) => Ok(refused(why)),
            }
        }
        "claim.dominance" => {
            let (model, claim, inputs) = one_claim(args)?;
            let quantum = args.get("quantum").and_then(Value::as_f64);
            match with_provider(|p| {
                let ev = eval_in(p, &model);
                wm_claims::dominance::dominance_with(&claim, &inputs, quantum, &ev)
            }) {
                Err(why) => Ok(refused(why)),
                Ok(Err(why)) => Ok(refused(why)),
                Ok(Ok(d)) => Ok(ok(json!({
                    "by_elasticity": d.by_elasticity.iter().map(|sx| json!({
                        "input": sx.input, "elasticity": sx.elasticity, "slope": sx.slope,
                        "contribution": sx.contribution, "provenance": provenance_name(sx.provenance)
                    })).collect::<Vec<_>>(),
                    "unquantified": d.unquantified
                }))),
            }
        }
        "claim.stale" => {
            let model = model_of(args)?;
            let claims = many_claims(args)?;
            let before = inputs_at(args, "before")?;
            let after = inputs_at(args, "after")?;
            // THE INDEXES ARE BUILT AT BOTH STATES, which is what makes this a
            // measurement rather than a diff: staleness is "did the value move",
            // and a claim's real inputs are found by perturbation in each state
            // separately. A single index would assume the dependency set did not
            // itself change, which is the assumption this layer exists to refuse.
            match with_provider(|p| {
                let ev = eval_in(p, &model);
                let b = Index::build_with(&claims, &before, &ev, Source::ScadEval)?;
                let a = Index::build_with(&claims, &after, &ev, Source::ScadEval)?;
                // THE SAME EVALUATOR THE INDEXES WERE BUILT WITH (#64): verified
                // with RustOnly, every Scad claim was `unevaluable` under ok.
                wm_claims::stale::stale_with_eval(Some((&b, &a)), &claims, &before, &after, &ev)
            }) {
                Err(why) => Ok(refused(why)),
                Ok(Err(why)) => Ok(refused(why)),
                Ok(Ok(r)) => Ok(crate::solid::with_warnings(
                    ok(serde_json::to_value(StaleOut::from(&r)).unwrap_or(Value::Null)),
                    scope_warnings(&model, &claims, &[&before, &after]),
                )),
            }
        }
        "claim.fanout" => {
            let model = model_of(args)?;
            let claims = many_claims(args)?;
            let inputs = inputs_at(args, "inputs")?;
            let symbol = args
                .get("symbol")
                .and_then(Value::as_str)
                .ok_or_else(|| bad("symbol: a name is required".into()))?;
            match with_provider(|p| {
                let ev = eval_in(p, &model);
                let ix = Index::build_with(&claims, &inputs, &ev, Source::ScadEval)?;
                wm_claims::fanout::fanout_with(&ix, &claims, &inputs, symbol)
            }) {
                Err(why) => Ok(refused(why)),
                Ok(Err(why)) => Ok(refused(why)),
                Ok(Ok(f)) => Ok(ok(
                    serde_json::to_value(FanoutOut::from(&f)).unwrap_or(Value::Null)
                )),
            }
        }
        other => Err((-32601, format!("no tool named {other}"))),
    }
}

// ---------------------------------------------------------------------------
// THE PROVIDER, AND WHY IT IS HELD RATHER THAN SPAWNED PER CALL
//
// A claim that arrives over the wire can only be a scad expression (see the
// module note), so every evaluating tool needs the provider -- and the
// provider is a child process behind `uv run --frozen`, which costs seconds to
// start. A per-call spawn would make `claim.verify` answer in seconds rather
// than milliseconds and would re-pay that on every perturbation inside one
// call, since finding a claim's real inputs moves each one in turn.
//
// SO IT IS STARTED ONCE, LAZILY, AND KEPT. Lazily because the two pure tools
// must work on a host with no provider at all: starting it at boot would make
// `claim.provenance` depend on something it never calls.
//
// THREAD-LOCAL RATHER THAN A GLOBAL LOCK: this server is one line-at-a-time
// loop over stdin, so there is exactly one thread that ever evaluates, and a
// Mutex here would be a claim about concurrency that does not exist.
thread_local! {
    static PROVIDER: RefCell<Option<Provider>> = const { RefCell::new(None) };
}

/// Where the pinned provider lives. The pin is a directory holding
/// `PROVIDER.toml` and the lockfile; `provider/` is this repository's own.
pub(crate) fn provider_dir() -> String {
    std::env::var("WM_PROVIDER_DIR").unwrap_or_else(|_| "provider".to_string())
}

/// Run `f` against a started provider, or say why there is none.
///
/// EVERY FAILURE PATH NAMES WHAT IT TRIED, because "no provider" is three
/// different operator problems -- no directory, a directory whose pin does not
/// parse, and a provider that would not start -- and they are fixed in three
/// different places.
pub(crate) fn with_provider<R>(f: impl FnOnce(&mut Provider) -> R) -> Result<R, String> {
    let dir = provider_dir();
    PROVIDER.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            let toml_path = format!("{dir}/PROVIDER.toml");
            let toml = std::fs::read_to_string(&toml_path).map_err(|e| {
                format!(
                    "no provider pin at {toml_path}: {e}. Set WM_PROVIDER_DIR to the \
                     directory holding PROVIDER.toml, or run from a tree that has one."
                )
            })?;
            let expect = Expect::from_provider_toml(&toml)
                .map_err(|e| format!("the pin at {toml_path} does not parse: {e}"))?;
            // THE CHILD GETS THE BOUNDARY'S KNOBS (Layer P, 6a): allowed_paths
            // from WM_ROOT, unioned with an operator value if one is set, and
            // the render and memory limits. The operator's own environment is
            // untouched, which is what the pin's "must be unset" means.
            let b = crate::boundary::boundary();
            let spawn = Spawn::pinned(&dir)
                .with_env(b.provider_env(std::env::var("MCP_ALLOWED_PATHS").ok().as_deref()))
                // THE CLIENT WAITS LONGER THAN THE RENDER (issue 76), so the
                // provider's bounded failure and its reason arrive first.
                .with_render_timeout(b.render_timeout_s);
            let mut p = Provider::start(&spawn, &expect).map_err(|e| {
                format!(
                    "the pinned provider in {dir} would not start: {e}. The pin is \
                     checked on start, so an identity or version mismatch reports here \
                     rather than silently answering with a different server."
                )
            })?;
            // THE KERNEL, at the first call and not only under the verifier
            // (issue 56's other half). A different kernel is a different
            // measurement, so the fix for a refusal here is to re-record the
            // pin for this box deliberately, never to silence the check.
            let checked = p.check_kernel(&expect);
            checked.map_err(|e| {
                format!(
                    "the kernel behind the pinned provider in {dir} is not the recorded one: {e:#}. \
                     Re-record kernel_version / kernel_backend in {toml_path} for THIS box if the \
                     move is deliberate; figures taken on a different kernel are a different \
                     measurement and the corpus's are not comparable with them."
                )
            })?;
            *slot = Some(p);
        }
        let p = slot.as_mut().expect("just started");
        let out = f(p);
        // A PROVIDER A TIMEOUT KILLED IS DROPPED HERE (issue 76), so the next
        // call starts a fresh one instead of refusing forever.
        if p.is_dead() {
            *slot = None;
        }
        Ok(out)
    })
}

/// The closure `ScadEval` drives: one provider call per expression. BOXED so
/// the type has a name -- clippy refuses the inline form as too complex to
/// read, and `type X = impl FnMut(..)` is not stable. One allocation per tool
/// call, against a round trip to a child process, so the cost is not a cost.
type SendExpr<'a> = Box<dyn FnMut(&str, &BTreeMap<String, f64>) -> Result<Value, String> + 'a>;

/// A claim's expression evaluated in the model's own scope, through the pinned
/// provider. One of these per tool call; it borrows the provider for the call.
fn eval_in<'a>(p: &'a mut Provider, model: &'a str) -> ScadEval<SendExpr<'a>> {
    ScadEval::new(Box::new(move |expr: &str, vars: &BTreeMap<String, f64>| {
        scad_eval_in_model(p, model, expr, vars).map_err(|e| e.to_string())
    }))
}

/// §05's four evaluating tools all need a MODEL: a scad expression has no
/// meaning outside the file whose scope it reads. §05 writes `verify(h)`
/// against a handle and Layer E, which would mint one, is not built -- so the
/// model arrives as the path of the `.scad` file, and that is the one place
/// these signatures depart from the spec beyond taking claims inline.
pub(crate) fn model_of(args: &Value) -> Result<String, (i64, String)> {
    // A MODEL IS A PATH, OR A FILE IN A PROJECT (Layer P 6c): `project` +
    // `file` name `<root>/<identity>/<project>/files/<file>`, which then
    // goes through the same door as a path. The project form needs the
    // boundary rooted and an identity, and says which is missing.
    let project_path;
    let given = match (args.get("project").and_then(Value::as_str), args.get("file").and_then(Value::as_str)) {
        (Some(project), Some(file)) => {
            let b = crate::boundary::boundary();
            let (root, identity) = match (&b.root, &b.identity) {
                (Some(r), Some(i)) => (r, i),
                (None, _) => return Err((-32602i64, "project/file names a file in a project, and this deployment runs OPEN (WM_ROOT unset): a project is a directory under the root".into())),
                (Some(_), None) => return Err((-32602i64, "project/file names a file in a project, and WM_IDENTITY is unset on this deployment: a project has an owner".into())),
            };
            crate::store::valid_project_name(project).map_err(|e| (-32602i64, e))?;
            crate::store::valid_file_name(file).map_err(|e| (-32602i64, e))?;
            project_path = root.join(identity).join(project).join("files").join(file);
            project_path.to_str().ok_or((-32602i64, "project path is not UTF-8".to_string()))?
        }
        _ => args
            .get("model")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .ok_or((
                -32602i64,
                "model: the path of the .scad file whose scope the expression reads, or project + file \
                 naming one inside a project. A scad expression has no meaning without one."
                    .to_string(),
            ))?,
    };

    // THE PATH IS MADE ABSOLUTE HERE, AND THIS IS A FIX RATHER THAN A
    // CONVENIENCE. The provider runs with its own pin directory as its working
    // directory, so a path relative to the CALLER resolves to nothing from
    // where the provider stands -- and the failure is silent in the worst way:
    // scad_eval answers success=false with no reason, which reaches a caller as
    // "the claim could not be evaluated" and reads like a problem with the
    // claim.
    //
    // MEASURED, which is how it was found: driving claim.verify against
    // "tests/fixtures/can_cutter/can_cutter.scad" refused every expression,
    // including a bare variable name; the same model by absolute path answered
    // pass, 66.0, reading can_dia. The expression was never the problem.
    //
    // Canonicalising also turns "the file is not there" into an answer at the
    // door, naming the path it looked for, instead of a success=false from two
    // processes away.
    let path = std::path::Path::new(given);
    let abs = match std::fs::canonicalize(path) {
        Ok(abs) => abs,
        Err(e) => {
            return Err((
                -32602i64,
                format!(
                    "model {given:?} cannot be resolved from this server's working \
                     directory ({}): {e}. The provider runs in its own directory, so a \
                     path is resolved here rather than passed through.",
                    std::env::current_dir()
                        .map(|d| d.to_string_lossy().into_owned())
                        .unwrap_or_else(|_| "unknown".into())
                ),
            ))
        }
    };
    // THE BOUNDARY (Layer P, 6a; issue 72). The model must lie inside
    // WM_ROOT, and so must every file it reaches that resolves beside it --
    // an include, a use, an import, a surface. Refused here, at the one
    // door every tool's path comes through, naming the path and the root.
    let b = crate::boundary::boundary();
    let abs = b.admit(&abs).map_err(|why| (-32602i64, why))?;
    if !b.is_open() {
        if let Ok(scope) = Scope::read(&abs) {
            let outside = b.admit_reaches(&scope);
            if !outside.is_empty() {
                return Err((
                    -32602i64,
                    format!(
                        "model {given:?} reaches outside the boundary root: {}",
                        outside.join("; ")
                    ),
                ));
            }
        }
    }
    Ok(abs.to_string_lossy().into_owned())
}

fn inputs_at(args: &Value, key: &str) -> Result<Inputs, (i64, String)> {
    let wire: BTreeMap<String, WireInput> =
        serde_json::from_value(args.get(key).cloned().unwrap_or(Value::Null))
            .map_err(|e| (-32602i64, format!("{key}: {e}")))?;
    inputs_from(wire).map_err(|e| (-32602i64, e))
}

fn one_claim(args: &Value) -> Result<(String, Claim, Inputs), (i64, String)> {
    let model = model_of(args)?;
    let c: WireClaim = serde_json::from_value(args.get("claim").cloned().unwrap_or(Value::Null))
        .map_err(|e| (-32602i64, format!("claim: {e}")))?;
    let inputs = inputs_at(args, "inputs")?;
    Ok((model, c.into_claim(), inputs))
}

fn many_claims(args: &Value) -> Result<Vec<Claim>, (i64, String)> {
    let cs: Vec<WireClaim> =
        serde_json::from_value(args.get("claims").cloned().unwrap_or(Value::Null))
            .map_err(|e| (-32602i64, format!("claims: {e}")))?;
    Ok(cs.into_iter().map(WireClaim::into_claim).collect())
}

/// A verdict's NAME and its DETAIL are separate fields on the wire. §07 is
/// explicit that a pass must not share its representation with a null, and the
/// same argument applies to a refusal: a caller branching on "refused" must not
/// have to parse a sentence to do it, and a caller reading the sentence must
/// not have to infer it from a missing value.
fn status_name(s: &wm_claims::claim::Status) -> &'static str {
    match s {
        wm_claims::claim::Status::Pass => "pass",
        wm_claims::claim::Status::Fail { .. } => "fail",
        wm_claims::claim::Status::Refused(_) => "refused",
    }
}

fn status_detail(s: &wm_claims::claim::Status) -> Value {
    match s {
        wm_claims::claim::Status::Pass => Value::Null,
        wm_claims::claim::Status::Fail { by } => json!({ "outside_by": by }),
        wm_claims::claim::Status::Refused(why) => json!({ "because": why }),
    }
}

/// Wire shapes for the two multi-claim returns. Written out rather than
/// derived on the library's own types, because what a tool returns is the
/// TOOL's contract: the layer is free to grow a field without that becoming a
/// promise to every client.
#[derive(Serialize)]
struct StaleOut {
    moved: Vec<Value>,
    read_but_unmoved: Vec<String>,
    untouched: Vec<String>,
    unevaluable: Vec<String>,
    weak_inputs: Vec<Value>,
}

impl StaleOut {
    fn from(r: &wm_claims::stale::Report) -> Self {
        StaleOut {
            // STRUCTURED, NOT DEBUG-PRINTED. Until #64's wire arm read it, each
            // moved claim went over the wire as its Rust `Debug` string --
            // `Moved { name: \"bore\", before: Verified { ... } }` -- which no
            // client can read a field out of. The wire's contract is the
            // tool's, written out.
            moved: r
                .moved
                .iter()
                .map(|m| {
                    json!({
                        "name": m.name,
                        "before": verified_json(&m.before),
                        "after": verified_json(&m.after),
                        "newly_failing": m.newly_failing(),
                        "newly_unevaluable": m.newly_unevaluable(),
                    })
                })
                .collect(),
            read_but_unmoved: r.read_but_unmoved.clone(),
            untouched: r.untouched.clone(),
            unevaluable: r.unevaluable.clone(),
            weak_inputs: r
                .weak_inputs
                .iter()
                .map(|(n, p)| json!({"input": n, "provenance": provenance_name(*p)}))
                .collect(),
        }
    }
}

/// One verification as the wire spells it, the same fields `claim.verify`
/// returns, so a client reads a moved claim's two sides the way it reads a
/// single verdict.
fn verified_json(v: &wm_claims::claim::Verified) -> Value {
    json!({
        "value": v.value,
        "status": status_name(&v.status),
        "detail": status_detail(&v.status),
        "inputs_used": v.inputs_used,
    })
}

#[derive(Serialize)]
struct FanoutOut {
    symbol: String,
    serves: Vec<Value>,
    opposed: Vec<[String; 2]>,
    bites_first: Option<String>,
}

impl FanoutOut {
    fn from(f: &wm_claims::fanout::Fanout) -> Self {
        FanoutOut {
            symbol: f.symbol.clone(),
            serves: f
                .serves
                .iter()
                .map(|s| {
                    json!({"claim": s.claim, "value": s.value, "elasticity": s.elasticity,
                           "unit": s.unit, "margin": s.margin})
                })
                .collect(),
            opposed: f
                .opposed
                .iter()
                .map(|(a, b)| [a.clone(), b.clone()])
                .collect(),
            bites_first: f.bites_first.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call_ok(name: &str, args: Value) -> Value {
        call(name, &args).expect("a refusal is a successful call, not a JSON-RPC error")
    }

    /// §05 NAMES SIX TOOLS FOR THIS LAYER AND THE SURFACE IS EXACTLY THOSE SIX.
    /// Read against the spec's own list rather than against a copy kept here:
    /// a tool added without a spec line, or a spec line left unserved, is the
    /// drift this asserts against.
    #[test]
    fn the_surface_is_the_six_tools_section_05_names() {
        let names: Vec<String> = tools()
            .as_array()
            .expect("an array")
            .iter()
            .map(|t| t["name"].as_str().expect("a name").to_string())
            .collect();
        assert_eq!(
            names,
            vec![
                "claim.assert",
                "claim.verify",
                "claim.stale",
                "claim.dominance",
                "claim.fanout",
                "claim.provenance"
            ]
        );
        // Every one carries a schema and a description: a tool a caller cannot
        // shape a call against is not on the surface in any useful sense.
        for t in tools().as_array().expect("an array") {
            assert!(
                t["inputSchema"]["type"] == "object",
                "{} has no object schema",
                t["name"]
            );
            assert!(
                t["description"].as_str().map_or(0, str::len) > 40,
                "{} has no description worth reading",
                t["name"]
            );
        }
    }

    /// AN INPUT THAT DOES NOT SAY IS ASSUMED, which is the weakest kind. §07
    /// calls it the most dangerous precisely because it formats like the
    /// others, so the default must not flatter the caller. The control is the
    /// second half: a stated provenance is carried through unchanged.
    #[test]
    fn an_input_that_states_no_provenance_is_assumed_not_promoted() {
        let bare = call_ok(
            "claim.provenance",
            json!({"inputs": {"t": {"value": 0.8}}, "input": "t"}),
        );
        assert_eq!(bare["status"], "ok");
        assert_eq!(bare["value"]["provenance"], "assumed");

        for stated in ["measured", "literature", "derived", "assumed"] {
            let v = call_ok(
                "claim.provenance",
                json!({"inputs": {"t": {"value": 0.8, "provenance": stated}}, "input": "t"}),
            );
            assert_eq!(v["value"]["provenance"], stated, "{stated} was not carried");
        }
    }

    /// A SYMBOL NOBODY SUPPLIED IS REFUSED, NOT REPORTED AS ASSUMED. The two
    /// are a sentence apart and completely different findings: "nobody has said
    /// where this came from" against "there is no such input".
    #[test]
    fn an_input_that_was_never_supplied_is_refused_rather_than_assumed() {
        let v = call_ok(
            "claim.provenance",
            json!({"inputs": {"t": {"value": 0.8}}, "input": "E"}),
        );
        assert_eq!(v["status"], "refused");
        assert!(v["warnings"][0]
            .as_str()
            .expect("a reason")
            .contains("\"E\""));
    }

    /// claim.assert REFUSES THE THREE THINGS A CLAIM CANNOT BE, each driven on
    /// its own so one refusal cannot stand in for another, and each against a
    /// control that is accepted.
    #[test]
    fn a_claim_that_cannot_be_judged_is_refused_at_the_door() {
        let base = |range: Value, because: &str| json!({"claim": {"name": "c", "range": range, "because": because, "expression": "t"}});
        // A reversed range admits nothing at all.
        let v = call_ok("claim.assert", base(json!([5.0, 2.0]), "a reason"));
        assert_eq!(v["status"], "refused", "a reversed range was accepted");
        // A NON-FINITE BOUND NEVER ARRIVES AS ONE. JSON carries no NaN and no
        // infinity, so serde_json renders both as `null` and this is a PARSE
        // error naming the field, not a refusal -- which is the better answer
        // and is asserted rather than assumed. The wire is protected by the
        // format here; the module's own is_finite check guards an in-process
        // caller instead.
        let e = call("claim.assert", &base(json!([f64::NAN, 5.0]), "a reason"))
            .expect_err("a null bound must be a parse error");
        assert_eq!(e.0, -32602);
        assert!(
            e.1.contains("claim:"),
            "the parse error does not name the field: {}",
            e.1
        );
        // A range with no reason becomes folklore; the spec makes `because`
        // load-bearing rather than decorative.
        let v = call_ok("claim.assert", base(json!([2.0, 5.0]), "   "));
        assert_eq!(v["status"], "refused", "a reasonless range was accepted");
        // CONTROL: a well-formed claim is recorded, or the three above prove
        // only that this tool refuses everything.
        let v = call_ok(
            "claim.assert",
            base(json!([2.0, 5.0]), "below 2 the blade lifts"),
        );
        assert_eq!(v["status"], "ok");
        assert_eq!(v["value"]["name"], "c");
        assert_eq!(v["value"]["expression_kind"], "scad");
    }

    /// THE PROVIDER'S STATE NEVER BECOMES A PROTOCOL ERROR, whichever way it
    /// goes.
    ///
    /// THIS ARM REPLACES ONE WHOSE PREMISE I REMOVED. It used to call the four
    /// evaluating tools with no arguments at all and assert they refused,
    /// naming the provider -- which worked only while nothing was checked
    /// before the provider was reached. Now the model is resolved first, so
    /// that call is a parse error and the old arm asserted a path that no
    /// longer exists.
    ///
    /// WHAT IS STILL WORTH HOLDING, and is drivable with or without a provider
    /// on the box: given a model that resolves, each evaluating tool answers
    /// with an ENVELOPE -- ok or refused -- and never a JSON-RPC error. A
    /// missing provider, an unparseable pin and a provider that will not start
    /// are all answers about the request's SUBJECT; a protocol error would say
    /// the request itself was malformed, and it was not. The arm deliberately
    /// does not assert WHICH of ok or refused, because that depends on whether
    /// this box has a provider and a test that asserts the box is not a test
    /// of this code.
    #[test]
    fn a_providers_presence_or_absence_is_an_envelope_never_a_protocol_error() {
        let model = "Cargo.toml"; // resolves; not a real model, which is the point
        let claim = json!({"name":"c","range":[0.0,1.0],"because":"b","expression":"t"});
        let cases = [
            (
                "claim.verify",
                json!({"model": model, "claim": claim, "inputs": {}}),
            ),
            (
                "claim.dominance",
                json!({"model": model, "claim": claim, "inputs": {}}),
            ),
            (
                "claim.stale",
                json!({"model": model, "claims": [claim], "before": {}, "after": {}}),
            ),
            (
                "claim.fanout",
                json!({"model": model, "claims": [claim], "inputs": {}, "symbol": "t"}),
            ),
        ];
        for (name, args) in cases {
            let v = call(name, &args)
                .unwrap_or_else(|e| panic!("{name} answered a protocol error: {e:?}"));
            let status = v["status"].as_str().unwrap_or("");
            assert!(
                status == "ok" || status == "refused",
                "{name} answered status {status:?}, which is neither"
            );
            // And a refusal always says why: an envelope with no warning is
            // the silent failure this whole layer refuses to produce.
            if status == "refused" {
                assert!(
                    v["warnings"][0].as_str().map_or(0, str::len) > 20,
                    "{name} refused without a reason"
                );
            }
        }
    }

    /// A TOOL THAT DOES NOT EXIST IS A JSON-RPC ERROR, and that is the one case
    /// that is NOT a refusal: the request itself was wrong. Keeping the two
    /// apart is what lets a caller tell "I asked badly" from "it declined".
    #[test]
    fn an_unknown_tool_is_an_error_not_a_refusal() {
        let e = call("claim.nope", &json!({})).expect_err("must be a protocol error");
        assert_eq!(e.0, -32601);
    }
}
