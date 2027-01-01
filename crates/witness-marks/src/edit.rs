//! Layer E -- edit. Seven tools: `model.open`, `model.parameters`,
//! `model.modules`, `model.echo`, `model.lint`, `model.render`, `model.diff`.
//!
//! # Built last, on purpose
//!
//! §10 flags this layer as mostly unevidenced -- its [general] badges are
//! guesses about daily agentic modeling -- and the roadmap put it behind V
//! and W for that reason. It is here now so the falsifier can be run: a
//! week on files the author did not write, logged the way the first 108
//! incidents were.
//!
//! # What was measured first (`tests/fixtures/layer-e/CAPTURED.toml`)
//!
//! `validate` in syntax mode calls a model with a missing library and an
//! unknown module VALID: both are warnings to OpenSCAD. Includes mode calls
//! the same model invalid. So `model.open` reports both verdicts by name and
//! never one word. A draft STL of the harness is 60 MB and a minute, so
//! `model.render` carries that cost in its description and `model.diff` on a
//! real part is a job (`job.start`), said where the caller will read it.
//!
//! # No handles
//!
//! §05 writes these over a handle. This server keeps no state between calls
//! for a model, so `model.open` answers with what a handle would carry --
//! the hash of the bytes above all -- and every other tool takes the path
//! again and re-reads the file. The hash on each answer is how a caller knows
//! two answers were about the same bytes.

use std::collections::BTreeMap;

use serde_json::{json, Value};
use wm_envelope::sha256_hex;
use wm_model::diff::{diff, Intent};
use wm_model::wire::{digest_of_export, snapshot_from};
use wm_provider::scope::Scope;
use wm_provider::source;
use wm_provider::view::{detect, Kind};
use wm_provider::ToolAnswer;

use crate::claims::{model_of, refused, tool};
use crate::solid::{call_provider, model_bytes, scope_of, wrap, wrap_ungeometric};

pub fn tools() -> Value {
    let model = json!({"type":"string","description":"path to the .scad file; resolved here, so it must exist from where this server stands."});
    let params = json!({"type":"object","additionalProperties":{"type":"number"},
        "description":"parameter overrides by name, TYPED. Sent by source-wrapping, never as -D strings; a name the model never assigns draws no overwrite warning from the provider, and that absence is reported as `unwarned`."});
    json!([
        tool("model.open",
             "What a handle would carry: the hash of the model's bytes, its size, both of the provider's validity verdicts by name (syntax mode calls a model with a missing library or an unknown module VALID; includes mode does not), every include and use with whether it resolved, the warnings as records with lines, the hints, and the model's echo output.",
             json!({"type":"object","required":["model"],"properties":{"model": model}})),
        tool("model.parameters",
             "The top-level assignments, read lexically: name, value, line, Customizer group, comment, kind (number, bool, string, vector, expr), and whether the name is view state the measuring tools pin. trace=true adds, per parameter, the file-scope constants that depend on it, one provider call each.",
             json!({"type":"object","required":["model"],"properties":{"model": model, "trace": {"type":"boolean"}}})),
        tool("model.modules",
             "The modules defined at the top level: name, parameter list, line, and which of the FILE'S OWN modules each body instantiates. Lexical and file-scope: a module from a library is not known to be one from here.",
             json!({"type":"object","required":["model"],"properties":{"model": model}})),
        tool("model.echo",
             "The model's echo() lines as structured output, and named expressions evaluated in its scope with typed values, under parameter overrides sent typed. An override the provider did not warn about reached nothing in the file -- the misspelled -D nobody notices -- and is named under `unwarned`.",
             json!({"type":"object","required":["model"],"properties":{
                 "model": model, "params": params,
                 "expressions": {"type":"array","items":{"type":"string"}}}})),
        tool("model.lint",
             "Findings with a rule, a line and the text: the provider's warning and error records, its hints by code, every include or use that did not resolve, and its BOSL2 placement lint. A model that lints clean says so with an empty list and the verdicts it was clean under.",
             json!({"type":"object","required":["model"],"properties":{"model": model}})),
        tool("model.render",
             "Export the model to a mesh under typed parameter overrides: the file's path, format, size, the kernel's mesh health, and the mesh's identity hash, so two renders can be told apart or the same. MEASURED COST: the pinned harness at draft is 60 MB and about a minute; for a part like that, start this through job.start.",
             json!({"type":"object","required":["model"],"properties":{
                 "model": model, "params": params,
                 "format": {"enum": ["stl","3mf","amf","off","nef3","csg"]},
                 "quality": {"enum": ["draft","normal","high"]}}})),
        tool("model.diff",
             "Two renders and two measurements of one model under `before` and `after` parameters, compared BY MESH IDENTITY and volume: added and removed volume, parameters that changed, and the findings -- an edit that changed nothing (the bit-identical tell), a refactor that moved geometry, parameters that went nowhere. intent has no default: the same empty diff means opposite things under edit and refactor. Two renders of a real part is a job: start it through job.start.",
             json!({"type":"object","required":["model","before","after","intent"],"properties":{
                 "model": model, "before": params, "after": params,
                 "intent": {"enum": ["edit","refactor"]},
                 "quality": {"enum": ["draft","normal","high"]}}})),
    ])
}

pub fn call(name: &str, args: &Value) -> Option<Result<Value, (i64, String)>> {
    Some(match name {
        "model.open" => model_open(args),
        "model.parameters" => model_parameters(args),
        "model.modules" => model_modules(args),
        "model.echo" => model_echo(args),
        "model.lint" => model_lint(args),
        "model.render" => model_render(args),
        "model.diff" => model_diff(args),
        _ => return None,
    })
}

fn ok_with(value: Value, warnings: Vec<String>) -> Value {
    json!({"status": "ok", "value": value, "warnings": warnings})
}

fn variables_of(args: &Value, key: &str) -> Result<BTreeMap<String, f64>, (i64, String)> {
    let mut out = BTreeMap::new();
    if let Some(obj) = args.get(key) {
        let m = obj.as_object().ok_or((
            -32602i64,
            format!("{key} must be an object of name: number"),
        ))?;
        for (k, v) in m {
            let n = v
                .as_f64()
                .ok_or((-32602i64, format!("{key}.{k} must be a number")))?;
            out.insert(k.clone(), n);
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Readers, each against a captured reply.
// ---------------------------------------------------------------------------

/// What `validate` says, in either mode, read once.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Validity {
    pub valid: Option<bool>,
    pub records: Vec<Value>,
    pub hints: Vec<Value>,
    pub references: Vec<Value>,
    pub unresolved_includes: Vec<String>,
    pub files_read: Vec<String>,
    pub lint: Vec<Value>,
    pub echo: Vec<String>,
}

fn strings_of(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|x| {
                    x.as_str()
                        .map(str::to_string)
                        .unwrap_or_else(|| x.to_string())
                })
                .collect()
        })
        .unwrap_or_default()
}

fn array_of(v: &Value, key: &str) -> Vec<Value> {
    v.get(key)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

pub fn read_validate(payload: &Value) -> Result<Validity, String> {
    if payload.get("success").and_then(Value::as_bool) == Some(false) {
        return Err(format!(
            "validate reported success=false: {}",
            payload
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("no error named")
        ));
    }
    Ok(Validity {
        valid: payload.get("valid").and_then(Value::as_bool),
        records: array_of(payload, "records"),
        hints: array_of(payload, "hints"),
        references: array_of(payload, "references"),
        unresolved_includes: strings_of(payload, "unresolved_includes"),
        files_read: strings_of(payload, "files_read"),
        lint: array_of(payload, "lint"),
        echo: strings_of(payload, "echo_output"),
    })
}

/// Findings in one shape, from everything `validate` reports.
pub fn lint_findings(syntax: &Validity, includes: &Validity) -> Vec<Value> {
    let mut out = Vec::new();
    for r in &syntax.records {
        out.push(json!({
            "rule": r.get("severity").and_then(Value::as_str).unwrap_or("record").to_ascii_lowercase(),
            "line": r.get("line").cloned().unwrap_or(Value::Null),
            "text": r.get("message").cloned().unwrap_or(Value::Null),
            "file": r.get("file").cloned().unwrap_or(Value::Null),
        }));
    }
    for h in syntax.hints.iter().chain(includes.hints.iter()) {
        let code = h.get("code").and_then(Value::as_str).unwrap_or("hint");
        let text = h.get("hint").cloned().unwrap_or(Value::Null);
        if !out.iter().any(|f| f["rule"] == code && f["text"] == text) {
            out.push(json!({"rule": code, "line": Value::Null, "text": text, "file": Value::Null}));
        }
    }
    for r in &includes.references {
        if r.get("found").and_then(Value::as_bool) == Some(false) {
            out.push(json!({
                "rule": "unresolved_reference",
                "line": Value::Null,
                "text": format!("{} could not be resolved", r.get("reference").and_then(Value::as_str).unwrap_or("?")),
                "file": Value::Null,
            }));
        }
    }
    for l in &includes.lint {
        out.push(json!({"rule": "bosl2", "line": l.get("line").cloned().unwrap_or(Value::Null), "text": l.clone(), "file": Value::Null}));
    }
    out
}

/// The scope family as lint findings (issues 65, 67; trace main/168;
/// quill-004): what the model reaches through `include` and `use`, and the
/// three ways that reach misleads a tool or a reader. `shadowed_by_use` is
/// asked of the model's OWN assignments here, since lint has no claim in
/// hand: a name the model assigns that a used file also assigns is exactly
/// the override that never arrives.
pub fn scope_findings(scope: &Scope) -> Vec<Value> {
    let mut out = Vec::new();
    for text in scope.hoisted_drawing() {
        out.push(json!({"rule": "include_draws", "line": Value::Null, "text": text, "file": Value::Null}));
    }
    for text in scope.reassigned_includes() {
        out.push(json!({"rule": "reassigned_include", "line": Value::Null, "text": text, "file": Value::Null}));
    }
    let own: Vec<&str> = scope.assigns.iter().map(String::as_str).collect();
    for text in scope.shadowed_by_use(&own) {
        out.push(json!({"rule": "shadowed_by_use", "line": Value::Null, "text": text, "file": Value::Null}));
    }
    out
}

/// What `export_model` says about the mesh it wrote.
pub fn read_export(payload: &Value) -> Result<Value, String> {
    if payload.get("success").and_then(Value::as_bool) == Some(false) {
        return Err(format!(
            "the export reported success=false: {}",
            payload
                .get("errors")
                .map(ToString::to_string)
                .unwrap_or_else(|| "no errors named".into())
        ));
    }
    let path = payload
        .get("output_path")
        .and_then(Value::as_str)
        .ok_or_else(|| "the export names no output_path".to_string())?;
    Ok(json!({
        "path": path,
        "format": payload.get("format").cloned().unwrap_or(Value::Null),
        "bytes": payload.get("file_size_bytes").cloned().unwrap_or(Value::Null),
        "mesh_health": payload.get("mesh_health").cloned().unwrap_or(Value::Null),
        "echo": strings_of(payload, "echo_output"),
    }))
}

/// `scad_eval`'s typed results.
pub fn read_eval(payload: &Value) -> Vec<Value> {
    array_of(payload, "results")
        .iter()
        .map(|r| {
            json!({
                "expression": r.get("expression").cloned().unwrap_or(Value::Null),
                "value": r.get("value").cloned().unwrap_or(Value::Null),
                "type": r.get("type").cloned().unwrap_or(Value::Null),
                "evaluated": r.get("evaluated").cloned().unwrap_or(Value::Null),
            })
        })
        .collect()
}

/// Every name one side carries and the other omits is filled on the omitting
/// side from the file's own top-level assignment, when that value is a
/// number. A name the file does not assign stays absent, honestly: the diff
/// then reports it as present on one side only.
pub fn fill_from_file(
    mut before: BTreeMap<String, f64>,
    mut after: BTreeMap<String, f64>,
    source: &str,
) -> (BTreeMap<String, f64>, BTreeMap<String, f64>) {
    let file: BTreeMap<String, f64> = source::parameters(source)
        .into_iter()
        .filter(|p| p.kind == "number")
        .filter_map(|p| p.value.parse::<f64>().ok().map(|v| (p.name, v)))
        .collect();
    let names: Vec<String> = before.keys().chain(after.keys()).cloned().collect();
    for n in names {
        if !before.contains_key(&n) {
            if let Some(v) = file.get(&n) {
                before.insert(n.clone(), *v);
            }
        }
        if !after.contains_key(&n) {
            if let Some(v) = file.get(&n) {
                after.insert(n.clone(), *v);
            }
        }
    }
    (before, after)
}

fn params_as_strings(p: &BTreeMap<String, f64>) -> BTreeMap<String, String> {
    p.iter().map(|(k, v)| (k.clone(), v.to_string())).collect()
}

fn finding_text(f: &wm_model::diff::Finding) -> String {
    format!("{f:?}")
}

// ---------------------------------------------------------------------------
// The tools.
// ---------------------------------------------------------------------------

fn validate(
    model: &str,
    mode: &str,
    variables: &BTreeMap<String, f64>,
) -> Result<(ToolAnswer, Validity), Value> {
    let mut args = json!({"scad_file": model, "mode": mode});
    if !variables.is_empty() {
        args["variables"] = json!(variables);
    }
    let answer = call_provider("validate", args)?;
    let v = read_validate(&answer.payload).map_err(refused)?;
    Ok((answer, v))
}

fn model_open(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let source = match model_bytes(&model) {
        Ok(s) => s,
        Err(refusal) => return Ok(refusal),
    };
    let none = BTreeMap::new();
    let (syntax_answer, syntax) = match validate(&model, "syntax", &none) {
        Ok(x) => x,
        Err(refusal) => return Ok(refusal),
    };
    let (_, includes) = match validate(&model, "includes", &none) {
        Ok(x) => x,
        Err(refusal) => return Ok(refusal),
    };
    let value = open_value(&source, &syntax, &includes);
    let mut out = wrap_ungeometric(
        &syntax_answer,
        value,
        &model,
        &json!({"tool": "model.open"}),
    );
    if let Some(w) = disagreement(&syntax, &includes) {
        if let Some(ws) = out.get_mut("warnings").and_then(Value::as_array_mut) {
            ws.push(json!(w));
        }
    }
    Ok(out)
}

/// What a handle would carry.
pub fn open_value(source: &str, syntax: &Validity, includes: &Validity) -> Value {
    json!({
        "hash": sha256_hex(source.as_bytes()),
        "bytes": source.len(),
        "lines": source.lines().count(),
        "valid": {"syntax": syntax.valid, "includes": includes.valid},
        "includes": includes.references,
        "unresolved_includes": syntax.unresolved_includes,
        "files_read": includes.files_read,
        "records": syntax.records,
        "hints": syntax.hints,
        "echo": syntax.echo,
    })
}

/// The two verdicts disagreeing is the measured case, and it is said.
pub fn disagreement(syntax: &Validity, includes: &Validity) -> Option<String> {
    match (syntax.valid, includes.valid) {
        (Some(true), Some(false)) => Some(
            "syntax mode calls this model valid and includes mode does not: a missing library or an unknown module is a WARNING to OpenSCAD, so `valid.syntax` alone would have read as fine"
                .to_string(),
        ),
        _ => None,
    }
}

fn model_parameters(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let source = match model_bytes(&model) {
        Ok(s) => s,
        Err(refusal) => return Ok(refusal),
    };
    let view_state = detect(&source, &[]);
    let mut list: Vec<Value> = source::parameters(&source)
        .into_iter()
        .map(|p| {
            let vs = view_state.iter().find(|v| v.name == p.name);
            json!({
                "name": p.name, "value": p.value, "line": p.line, "group": p.group,
                "comment": p.comment, "kind": p.kind,
                "view_state": vs.map(|v| match v.kind { Kind::Displacement => "displacement", Kind::Visibility => "visibility" }),
            })
        })
        .collect();
    let mut warnings = Vec::new();
    if args.get("trace").and_then(Value::as_bool) == Some(true) {
        let dir = std::path::Path::new(&model)
            .parent()
            .map(|d| d.to_string_lossy().into_owned())
            .unwrap_or_else(|| ".".into());
        for p in &mut list {
            let name = p["name"].as_str().unwrap_or("").to_string();
            match call_provider(
                "get_project_files",
                json!({"project_dir": dir, "mode": "trace", "symbol": name, "direction": "downstream"}),
            ) {
                Ok(a) => {
                    let used_by: Vec<Value> = array_of(&a.payload, "downstream")
                        .iter()
                        .filter(|d| d.get("depth").and_then(Value::as_u64) == Some(1))
                        .filter_map(|d| d.get("name").cloned())
                        .collect();
                    p["used_by"] = Value::Array(used_by);
                }
                Err(_) => {
                    warnings.push(format!(
                        "the trace for {name} could not be asked; used_by is null for it"
                    ));
                    p["used_by"] = Value::Null;
                }
            }
        }
    }
    if list.is_empty() {
        warnings.push(
            "no top-level assignment was found: this model declares no parameters at file scope"
                .into(),
        );
    }
    Ok(ok_with(
        json!({"parameters": list, "model_hash": sha256_hex(source.as_bytes())}),
        warnings,
    ))
}

fn model_modules(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let source = match model_bytes(&model) {
        Ok(s) => s,
        Err(refusal) => return Ok(refusal),
    };
    let ms = source::modules(&source);
    let mut warnings = Vec::new();
    if ms.is_empty() {
        warnings.push("no module is defined at the top level of this file".into());
    }
    Ok(ok_with(
        json!({"modules": ms, "model_hash": sha256_hex(source.as_bytes())}),
        warnings,
    ))
}

fn model_echo(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let vars = variables_of(args, "params")?;
    let (answer, syntax) = match validate(&model, "syntax", &vars) {
        Ok(x) => x,
        Err(refusal) => return Ok(refusal),
    };
    let mut value = json!({"echo": syntax.echo, "values": [], "unwarned": []});
    let mut extra_warnings = Vec::new();
    let expressions: Vec<String> = args
        .get("expressions")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if !expressions.is_empty() {
        let mut eargs = json!({"scad_file": model, "expressions": expressions});
        if !vars.is_empty() {
            eargs["variables"] = json!(vars);
        }
        match call_provider("scad_eval", eargs) {
            Ok(e) => {
                value["values"] = Value::Array(read_eval(&e.payload));
                let unwarned = wm_claims::scad::unwarned_overrides(&e.payload, &vars);
                if !unwarned.is_empty() {
                    extra_warnings.push(format!(
                        "override(s) the provider never reported overwriting anything: {}. A name the file does not assign changes nothing and draws no warning -- the -D misspelling, typed",
                        unwarned.join(", ")
                    ));
                }
                value["unwarned"] = json!(unwarned);
            }
            Err(refusal) => return Ok(refusal),
        }
    }
    let mut out = wrap_ungeometric(
        &answer,
        value,
        &model,
        &json!({"tool": "model.echo", "params": vars}),
    );
    if let Some(ws) = out.get_mut("warnings").and_then(Value::as_array_mut) {
        ws.extend(extra_warnings.into_iter().map(Value::String));
    }
    Ok(out)
}

fn model_lint(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let none = BTreeMap::new();
    let (answer, syntax) = match validate(&model, "syntax", &none) {
        Ok(x) => x,
        Err(refusal) => return Ok(refusal),
    };
    let (_, includes) = match validate(&model, "includes", &none) {
        Ok(x) => x,
        Err(refusal) => return Ok(refusal),
    };
    let mut findings = lint_findings(&syntax, &includes);
    let scoped = scope_of(&model)
        .map(|s| scope_findings(&s))
        .unwrap_or_default();
    let scope_clean = scoped.is_empty();
    findings.extend(scoped);
    let value = json!({
        "findings": findings,
        "clean": syntax.valid == Some(true) && includes.valid == Some(true) && syntax.records.is_empty() && scope_clean,
        "valid": {"syntax": syntax.valid, "includes": includes.valid},
    });
    Ok(wrap_ungeometric(
        &answer,
        value,
        &model,
        &json!({"tool": "model.lint"}),
    ))
}

fn export(
    model: &str,
    vars: &BTreeMap<String, f64>,
    format: &str,
    quality: Option<&Value>,
) -> Result<(ToolAnswer, Value, Option<String>), Value> {
    let mut args = json!({"scad_file": model, "output_format": format});
    if !vars.is_empty() {
        args["variables"] = json!(vars);
    }
    if let Some(q) = quality {
        args["quality"] = q.clone();
    }
    let answer = call_provider("export_model", args)?;
    let meta = read_export(&answer.payload).map_err(refused)?;
    let hash = digest_of_export(&answer.payload).ok();
    Ok((answer, meta, hash))
}

fn model_render(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let vars = variables_of(args, "params")?;
    let format = args.get("format").and_then(Value::as_str).unwrap_or("stl");
    let (answer, mut meta, hash) = match export(&model, &vars, format, args.get("quality")) {
        Ok(x) => x,
        Err(refusal) => return Ok(refusal),
    };
    let mut extra = Vec::new();
    // ISSUE 69 (trace main/163), MEASURED 2027-01-01: on the provider's export
    // path a `$t` parameter reaches `cube([.., 10 + 20 * $t])` and NOT
    // `h = 10 + 20 * $t; cube([.., h]);` -- the same STL came back at $t = 0
    // and $t = 1, status ok, nothing said -- while the eval path (model.echo)
    // reaches both. The export is still made; the caller is told which of
    // its parameters did not move the figure, and why.
    if let Ok(source) = model_bytes(&model) {
        extra.extend(dollar_params_unreached(
            vars.keys().map(String::as_str),
            &source::parameters(&source),
        ));
    }
    match hash {
        Some(h) => meta["hash"] = json!(h),
        None => {
            meta["hash"] = Value::Null;
            extra.push("the exported file could not be read for its identity hash; two renders cannot be told apart by this answer".into());
        }
    }
    let mut out = wrap_ungeometric(
        &answer,
        meta,
        &model,
        &json!({"tool": "model.render", "params": vars, "format": format}),
    );
    if let Some(ws) = out.get_mut("warnings").and_then(Value::as_array_mut) {
        ws.extend(extra.into_iter().map(Value::String));
    }
    Ok(out)
}

/// The `$`-parameters among `params` that a top-level assignment's value
/// mentions. Lexical, over the assignment values the source reader already
/// holds verbatim: `$t` inside `10 + 20 * $t` is a mention; `$time` is not.
pub fn dollar_params_unreached<'a>(
    params: impl Iterator<Item = &'a str>,
    assignments: &[source::Parameter],
) -> Vec<String> {
    let mut out = Vec::new();
    for name in params.filter(|p| p.starts_with('$')) {
        for a in assignments {
            let mentions = a.value.match_indices(name).any(|(i, _)| {
                a.value[i + name.len()..]
                    .chars()
                    .next()
                    .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'))
            });
            if mentions {
                out.push(format!(
                    "params.{name} does not reach the file-scope assignment `{}` (line {}) on the render path: `{}` keeps the value it has at the file's own {name}, and this export will not change with {name}. Use {name} inline where the geometry is instantiated, or make `{}` a function of it",
                    a.name, a.line, a.name, a.name
                ));
            }
        }
    }
    out
}

fn model_diff(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let before = variables_of(args, "before")?;
    let after = variables_of(args, "after")?;
    let intent = match args.get("intent").and_then(Value::as_str) {
        Some("edit") => Intent::Edit,
        Some("refactor") => Intent::Refactor,
        _ => return Err((-32602i64, "intent is required: edit or refactor. The same empty diff means opposite things under each".into())),
    };
    // A PARAMETER NAMED ON ONE SIDE ONLY HAS A VALUE ON THE OTHER: the file's.
    // `before: {}` against `after: {radius: 100}` reported `before: null`
    // while model.parameters knew radius was 80 at line 21 (ibis, t4-010).
    let source = match model_bytes(&model) {
        Ok(s) => s,
        Err(refusal) => return Ok(refusal),
    };
    let (before, after) = fill_from_file(before, after, &source);
    let mut snapshots = Vec::new();
    let mut last_answer: Option<ToolAnswer> = None;
    for vars in [&before, &after] {
        let (_, _, hash) = match export(&model, vars, "stl", args.get("quality")) {
            Ok(x) => x,
            Err(refusal) => return Ok(refusal),
        };
        let Some(digest) = hash else {
            return Ok(refused("an exported mesh could not be read for its identity, and two un-hashed snapshots would compare equal"));
        };
        let mut margs = json!({"scad_file": model, "mode": "model"});
        if !vars.is_empty() {
            margs["variables"] = json!(vars);
        }
        let measured = match call_provider("measure", margs) {
            Ok(a) => a,
            Err(refusal) => return Ok(refusal),
        };
        match snapshot_from(&measured.payload, digest, params_as_strings(vars)) {
            Ok(s) => snapshots.push(s),
            Err(why) => return Ok(refused(why)),
        }
        last_answer = Some(measured);
    }
    let (b, a) = (&snapshots[0], &snapshots[1]);
    let answer = last_answer.expect("two measurements were taken");
    Ok(match diff(b, a, intent) {
        Err(why) => refused(why),
        Ok((m, findings)) => wrap(
            &answer,
            Some(json!({
                "added_volume_mm3": m.added_volume_mm3,
                "removed_volume_mm3": m.removed_volume_mm3,
                "params_changed": m.params_changed.iter().map(|(n, b, a)| json!({"name": n, "before": b, "after": a})).collect::<Vec<_>>(),
                "identical": m.identical,
                "findings": findings.iter().map(finding_text).collect::<Vec<_>>(),
                "before": {"mesh": b.mesh_hash, "volume_mm3": b.volume_mm3},
                "after": {"mesh": a.mesh_hash, "volume_mm3": a.volume_mm3},
            })),
            &model,
            &json!({"tool": "model.diff", "before": before, "after": after, "intent": args["intent"]}),
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn captured(name: &str) -> Value {
        let text = match name {
            "syntax" => include_str!("../../../tests/fixtures/layer-e/validate-syntax.json"),
            "includes" => include_str!("../../../tests/fixtures/layer-e/validate-includes.json"),
            "syntax-c" => {
                include_str!("../../../tests/fixtures/layer-e/validate-syntax-constructed.json")
            }
            "includes-c" => {
                include_str!("../../../tests/fixtures/layer-e/validate-includes-constructed.json")
            }
            "export" => include_str!("../../../tests/fixtures/layer-e/export-stl-typed.json"),
            "eval" => include_str!("../../../tests/fixtures/layer-e/scad-eval-echo.json"),
            "trace" => include_str!("../../../tests/fixtures/layer-e/project-trace.json"),
            other => panic!("no capture named {other}"),
        };
        let v: Value = serde_json::from_str(text).expect("the capture is JSON");
        ToolAnswer::from_result("x", &v["reply"]).payload
    }

    fn harness() -> String {
        format!(
            "{}/../../tests/fixtures/can_cutter/can_cutter.scad",
            env!("CARGO_MANIFEST_DIR")
        )
    }

    #[test]
    fn the_two_validity_verdicts_disagree_on_the_constructed_model_and_the_disagreement_is_said() {
        let s = read_validate(&captured("syntax-c")).expect("reads");
        let i = read_validate(&captured("includes-c")).expect("reads");
        assert_eq!(s.valid, Some(true), "syntax mode calls it valid");
        assert_eq!(i.valid, Some(false), "includes mode does not");
        assert!(disagreement(&s, &i)
            .expect("said")
            .contains("WARNING to OpenSCAD"));
        assert_eq!(s.unresolved_includes, ["missing_helpers.scad"]);
        assert_eq!(s.records.len(), 2, "{:?}", s.records);
        assert_eq!(s.records[1]["line"], 10);
        let found: Vec<bool> = i
            .references
            .iter()
            .map(|r| r["found"].as_bool().expect("found"))
            .collect();
        assert_eq!(found, [true, false]);
        assert!(i.references[1]["resolved_path"].is_null());
    }

    #[test]
    fn the_harness_agrees_with_itself_and_nothing_is_said() {
        let s = read_validate(&captured("syntax")).expect("reads");
        let i = read_validate(&captured("includes")).expect("reads");
        assert_eq!((s.valid, i.valid), (Some(true), Some(true)));
        assert!(disagreement(&s, &i).is_none());
        assert!(s.records.is_empty() && i.references.is_empty());
        assert_eq!(s.echo.len(), 1, "the model's one echo line");
    }

    #[test]
    fn open_carries_the_hash_of_the_bytes_and_both_verdicts() {
        let s = read_validate(&captured("syntax-c")).expect("reads");
        let i = read_validate(&captured("includes-c")).expect("reads");
        let v = open_value("cube(10);", &s, &i);
        assert_eq!(v["hash"], sha256_hex(b"cube(10);"));
        assert_eq!(v["bytes"], 9);
        assert_eq!(v["valid"]["syntax"], true);
        assert_eq!(v["valid"]["includes"], false);
        assert_eq!(v["includes"].as_array().expect("refs").len(), 2);
    }

    #[test]
    fn lint_findings_carry_a_rule_a_line_and_the_text_from_every_source() {
        let s = read_validate(&captured("syntax-c")).expect("reads");
        let i = read_validate(&captured("includes-c")).expect("reads");
        let f = lint_findings(&s, &i);
        let rules: Vec<&str> = f
            .iter()
            .map(|x| x["rule"].as_str().expect("rule"))
            .collect();
        assert!(rules.contains(&"warning"), "{rules:?}");
        assert!(
            rules.contains(&"unknown_symbol") && rules.contains(&"missing_include"),
            "{rules:?}"
        );
        assert!(rules.contains(&"unresolved_reference"), "{rules:?}");
        let unknown = f
            .iter()
            .find(|x| {
                x["text"]
                    .as_str()
                    .map(|t| t.contains("unknown_thing"))
                    .unwrap_or(false)
            })
            .expect("the record");
        assert_eq!(unknown["line"], 10);
        // The same hint from both modes is one finding, not two.
        assert_eq!(rules.iter().filter(|r| **r == "missing_include").count(), 1);
    }

    /// Issue 69: `$t` in a file-scope assignment's value is named; a plain
    /// parameter, or a `$` name the assignments never mention, is not.
    #[test]
    fn a_dollar_parameter_a_file_scope_assignment_mentions_is_named() {
        let src = "h = 10 + 20 * $t;\nw = 5;\nk = $time * 2;\ncube([w, w, h]);\n";
        let ps = source::parameters(src);
        let w = dollar_params_unreached(["$t", "time", "w"].into_iter(), &ps);
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(
            w[0].contains("params.$t does not reach the file-scope assignment `h` (line 1)"),
            "{}",
            w[0]
        );
        assert!(
            dollar_params_unreached(["$fn"].into_iter(), &ps).is_empty(),
            "no assignment mentions $fn"
        );
        assert!(
            dollar_params_unreached(["$t"].into_iter(), &source::parameters("k = $time * 2;\n"))
                .is_empty(),
            "$time is not $t"
        );
    }

    /// The scope fixture carries all three of the family, one each.
    #[test]
    fn the_scope_fixture_lints_to_the_three_scope_rules() {
        let model = format!(
            "{}/tests/fixtures/scope/model.scad",
            env!("CARGO_MANIFEST_DIR").trim_end_matches("/crates/witness-marks")
        );
        let scope = Scope::read(std::path::Path::new(&model)).expect("the fixture is there");
        let f = scope_findings(&scope);
        let rules: Vec<&str> = f.iter().filter_map(|x| x["rule"].as_str()).collect();
        assert_eq!(
            rules,
            vec!["include_draws", "reassigned_include", "shadowed_by_use"],
            "{f:?}"
        );
        assert!(f[0]["text"].as_str().unwrap_or("").contains("drawn.scad"));
        assert!(f[2]["text"].as_str().unwrap_or("").contains("lib.scad"));
    }

    #[test]
    fn a_clean_model_lints_to_an_empty_list() {
        let s = read_validate(&captured("syntax")).expect("reads");
        let i = read_validate(&captured("includes")).expect("reads");
        assert!(lint_findings(&s, &i).is_empty());
    }

    /// `mesh_health.manifold` is the provider's tri-state -- true, false, or
    /// null when the check did not run -- and the capture shows the null.
    #[test]
    fn an_export_is_read_with_its_path_size_and_mesh_health_and_its_cost_is_the_measured_one() {
        let e = read_export(&captured("export")).expect("reads");
        assert_eq!(e["format"], "stl");
        assert_eq!(e["bytes"], 60_016_020);
        assert!(
            e["mesh_health"]["manifold"].is_null(),
            "null with a note, as captured"
        );
        assert!(e["path"].as_str().expect("path").ends_with(".stl"));
        // The identity needs the file: an export whose path is gone has none,
        // and the reader says so rather than hashing nothing.
        let mut gone = captured("export");
        gone["output_path"] = json!("/no/such/export.stl");
        assert!(digest_of_export(&gone).is_err());
    }

    #[test]
    fn eval_results_are_typed_and_an_override_the_provider_warned_about_is_not_unwarned() {
        let p = captured("eval");
        let vals = read_eval(&p);
        assert_eq!(vals.len(), 3);
        assert_eq!(vals[0]["type"], "number");
        assert_eq!(vals[1]["type"], "vector");
        let sent = BTreeMap::from([("can_dia".to_string(), 66.5)]);
        assert!(
            wm_claims::scad::unwarned_overrides(&p, &sent).is_empty(),
            "can_dia drew the warning"
        );
        let sent = BTreeMap::from([("can_dia".to_string(), 66.5), ("can_diam".to_string(), 1.0)]);
        assert_eq!(
            wm_claims::scad::unwarned_overrides(&p, &sent),
            ["can_diam".to_string()]
        );
    }

    #[test]
    fn a_trace_names_the_depth_one_dependents() {
        let p = captured("trace");
        let depth1: Vec<&str> = array_of(&p, "downstream")
            .iter()
            .filter(|d| d["depth"] == 1)
            .map(|d| d["name"].as_str().expect("name"))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|s| Box::leak(s.to_string().into_boxed_str()) as &str)
            .collect();
        assert_eq!(depth1, ["can_r"], "{depth1:?}");
    }

    #[test]
    fn the_harnesss_parameters_and_modules_answer_on_the_wire_with_the_bytes_hash() {
        let r = call("model.parameters", &json!({"model": harness()}))
            .expect("owned")
            .expect("ok");
        assert_eq!(r["status"], "ok", "{r}");
        let ps = r["value"]["parameters"].as_array().expect("params");
        let can = ps.iter().find(|p| p["name"] == "can_dia").expect("can_dia");
        assert_eq!(can["line"], 36);
        assert_eq!(can["group"], "Can");
        let explode = ps.iter().find(|p| p["name"] == "explode");
        if let Some(e) = explode {
            assert!(!e["view_state"].is_null(), "explode is view state: {e}");
        }
        let m = call("model.modules", &json!({"model": harness()}))
            .expect("owned")
            .expect("ok");
        assert_eq!(m["value"]["modules"].as_array().expect("mods").len(), 28);
        assert_eq!(
            m["value"]["model_hash"], r["value"]["model_hash"],
            "one file, one hash"
        );
    }

    /// #63: `model.open` on the harness answered `refused, value null,
    /// warnings []` because the envelope judged a validation by geometry it
    /// never had. The captured validate answer, through the wrapper the tool
    /// uses, is Ok with its value; a captured answer carrying an error is
    /// Failed WITH the error's words.
    #[test]
    fn an_answer_with_no_geometry_is_ok_and_a_failed_one_says_why() {
        let v: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/layer-e/validate-syntax.json"
        ))
        .expect("json");
        let a = ToolAnswer::from_result("validate", &v["reply"]);
        let out = wrap_ungeometric(
            &a,
            json!({"hash": "x"}),
            &harness(),
            &json!({"tool": "model.open"}),
        );
        assert_eq!(out["status"], "ok", "{out}");
        assert_eq!(out["value"]["hash"], "x");
        assert!(out["subject"].is_null(), "nothing was measured");
        let mut r = v["reply"].clone();
        r["structuredContent"]["errors"] = json!(["ERROR: something the provider said"]);
        let a = ToolAnswer::from_result("validate", &r);
        let out = wrap_ungeometric(&a, json!({}), &harness(), &json!({}));
        assert_eq!(out["status"], "failed", "{out}");
        assert!(out["value"].is_null());
        assert!(
            out["warnings"].as_array().expect("w").iter().any(|w| w
                .as_str()
                .unwrap_or("")
                .contains("something the provider said")),
            "{out}"
        );
    }

    #[test]
    fn diff_demands_an_intent_before_asking_anyone() {
        let e = call(
            "model.diff",
            &json!({"model": harness(), "before": {}, "after": {"wall": 6}}),
        )
        .expect("owned")
        .expect_err("invalid params");
        assert_eq!(e.0, -32602);
        assert!(e.1.contains("opposite things"));
    }

    #[test]
    fn a_diff_over_two_snapshots_reports_the_bit_identical_tell() {
        // The library's behavior at the wire's shape: an edit whose mesh did
        // not change is the tell that the edit never applied.
        let measure =
            json!({"success": true, "volume": 100.0, "bbox_min": [0,0,0], "bbox_max": [1,1,1]});
        let b = snapshot_from(
            &measure,
            "stl:abc".into(),
            params_as_strings(&BTreeMap::from([("wall".to_string(), 5.0)])),
        )
        .expect("snapshot");
        let a = snapshot_from(
            &measure,
            "stl:abc".into(),
            params_as_strings(&BTreeMap::from([("wall".to_string(), 6.0)])),
        )
        .expect("snapshot");
        let (m, findings) = diff(&b, &a, Intent::Edit).expect("diffs");
        assert!(m.identical);
        let texts: Vec<String> = findings.iter().map(finding_text).collect();
        assert!(
            texts.iter().any(|t| t.contains("ChangeDidNotApply")),
            "{texts:?}"
        );
    }

    /// t4-010: `before: {}` against `after: {radius: 100}` must say the file's
    /// 80, not null; a name the file does not assign stays absent.
    #[test]
    fn a_side_that_omits_a_parameter_takes_the_files_value() {
        let src = "radius = 80; // mm\nname = \"x\";\n";
        let (b, a) = fill_from_file(
            BTreeMap::new(),
            BTreeMap::from([("radius".to_string(), 100.0)]),
            src,
        );
        assert_eq!(b.get("radius"), Some(&80.0));
        assert_eq!(a.get("radius"), Some(&100.0));
        let (b, a) = fill_from_file(
            BTreeMap::new(),
            BTreeMap::from([("ghost".to_string(), 1.0)]),
            src,
        );
        assert!(
            !b.contains_key("ghost"),
            "a name the file does not assign stays absent"
        );
        assert_eq!(a.get("ghost"), Some(&1.0));
    }

    #[test]
    fn params_must_be_numbers() {
        let e = call(
            "model.echo",
            &json!({"model": harness(), "params": {"wall": "six"}}),
        )
        .expect("owned")
        .expect_err("invalid params");
        assert_eq!(e.0, -32602);
    }
}
