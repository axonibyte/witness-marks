//! Layer P -- projects: the verbs over [`crate::store`] (issue 74).
//!
//! Every verb here needs the boundary ROOTED and an IDENTITY: a project is
//! `<root>/<identity>/<project>/`, and there is no project without a place
//! and an owner. The open shape refuses these tools by name, saying which of
//! the two is missing.
//!
//! # What a write answers
//!
//! The spec's point for Layer E was that an edit is reported in the SHAPE,
//! not the text. So every write, patch, undo and redo answers with the new
//! hash and version AND a measurement of the working copy after it, beside
//! the measurement recorded for the version before: volume, bbox, body
//! count, from the provider's `measure(mode=model)`. A file that does not
//! render (a library, a file that draws nothing at its top level) says so
//! and names the project files that include it, from the scope reader's
//! reverse map; the agent asks for the one it cares about. The measurement
//! is taken synchronously: a measure is seconds, and a write the caller
//! cannot read back is not a write.

use std::path::Path;

use serde_json::{json, Value};

use crate::boundary::boundary;
use crate::claims::{ok, refused, tool};
use crate::solid::{call_provider, measured, timestamp};
use crate::store::{Edit, Store};
use wm_provider::scope::{RefKind, Scope};

pub fn tools() -> Value {
    let project = json!({"type": "string", "description": "the project's name: one segment, yours under this deployment's identity"});
    let file = json!({"type": "string", "description": "a file name inside the project, relative; directories are implicit"});
    let if_hash = json!({"type": "string", "description": "the hash of the bytes you last read (model.read / the answer to your last write). A stale one refuses; a new file takes none."});
    json!([
        tool("project.open",
             "Open a project by name, creating it if new: the durable unit, on disk under this deployment's identity, outliving every connection. Answers the root hash, the files and their versions.",
             json!({"type":"object","required":["project"],"properties":{"project": project}})),
        tool("project.list",
             "The projects this identity holds.",
             json!({"type":"object","properties":{}})),
        tool("project.delete",
             "Remove a project whole: the owner's act and the only way a project goes. A deleted name answers as gone, never as fresh.",
             json!({"type":"object","required":["project"],"properties":{"project": project}})),
        tool("model.read",
             "The text of a file in a project, with its hash and version -- what a write needs as if_hash.",
             json!({"type":"object","required":["project","file"],"properties":{"project": project, "file": file}})),
        tool("model.write",
             "Write a file whole. Needs if_hash for an existing file (a stale hash refuses), none for a new one. Answers the new hash and version, and the geometry before and after.",
             json!({"type":"object","required":["project","file","source"],"properties":{"project": project, "file": file, "source": {"type":"string"}, "if_hash": if_hash}})),
        tool("model.patch",
             "Anchored replacements: each find must occur exactly once (or name which with nth), or nothing is written and the refusal says how many times it occurred. Needs if_hash. Answers as model.write does.",
             json!({"type":"object","required":["project","file","edits","if_hash"],"properties":{"project": project, "file": file, "if_hash": if_hash,
                 "edits": {"type":"array","minItems":1,"items":{"type":"object","required":["find","replace"],"properties":{"find":{"type":"string"},"replace":{"type":"string"},"nth":{"type":"integer","minimum":0}}}}}})),
        tool("model.undo",
             "One version back on a file, restoring its bytes (or its absence before the first version). Refuses at the origin. A write after an undo drops the versions past it and records that it did.",
             json!({"type":"object","required":["project","file"],"properties":{"project": project, "file": file}})),
        tool("model.redo",
             "One version forward on a file. Refuses at the newest.",
             json!({"type":"object","required":["project","file"],"properties":{"project": project, "file": file}})),
        tool("model.history",
             "Every event on a file, oldest first: version, hash, when, by whom, by which tool, and what it was (write, patch, delete, undo, redo, truncate).",
             json!({"type":"object","required":["project","file"],"properties":{"project": project, "file": file}})),
    ])
}

pub fn call(name: &str, args: &Value) -> Option<Result<Value, (i64, String)>> {
    Some(match name {
        "project.open" => project_open(args),
        "project.list" => project_list(args),
        "project.delete" => project_delete(args),
        "model.read" => model_read(args),
        "model.write" => model_write(args),
        "model.patch" => model_patch(args),
        "model.undo" => model_undo(args),
        "model.redo" => model_redo(args),
        "model.history" => model_history(args),
        _ => return None,
    })
}

fn bad(e: String) -> (i64, String) {
    (-32602i64, e)
}

/// The root and identity, or the refusal that names which is missing.
fn place() -> Result<(&'static Path, &'static str), Value> {
    let b = boundary();
    place_of(b.root.as_deref(), b.identity.as_deref())
}

/// The rule behind [`place`], pure so every branch has a cell: a project
/// needs a root AND an owner, and the refusal names the one that is missing.
fn place_of<'a>(
    root: Option<&'a Path>,
    identity: Option<&'a str>,
) -> Result<(&'a Path, &'a str), Value> {
    match (root, identity) {
        (Some(r), Some(i)) => Ok((r, i)),
        (None, _) => Err(refused("projects need a boundary root: this deployment runs OPEN (WM_ROOT unset), and a project is a directory under the root")),
        (Some(_), None) => Err(refused("projects need an identity: WM_IDENTITY is unset on this deployment, and a project has an owner")),
    }
}

fn arg_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, (i64, String)> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| bad(format!("{key} is required")))
}

fn store_of(args: &Value) -> Result<Result<Store, Value>, (i64, String)> {
    let (root, identity) = match place() {
        Ok(p) => p,
        Err(refusal) => return Ok(Err(refusal)),
    };
    let project = arg_str(args, "project")?;
    Ok(Store::open(root, identity, project).map_err(refused))
}

fn state_json(s: &crate::store::FileState) -> Value {
    json!({"file": s.file, "hash": s.hash, "version": s.version})
}

fn project_open(args: &Value) -> Result<Value, (i64, String)> {
    let store = match store_of(args)? {
        Ok(s) => s,
        Err(r) => return Ok(r),
    };
    let files = store.files().map_err(bad)?;
    Ok(ok(json!({
        "project": store.project,
        "identity": store.identity,
        "root_hash": store.root_hash().map_err(bad)?,
        "files": files.iter().map(state_json).collect::<Vec<_>>(),
        "quotas": {"note": "no quota is enforced yet; the operator's reaper is the only thing that frees a blob"},
    })))
}

fn project_list(_args: &Value) -> Result<Value, (i64, String)> {
    let (root, identity) = match place() {
        Ok(p) => p,
        Err(refusal) => return Ok(refusal),
    };
    Ok(ok(
        json!({"identity": identity, "projects": Store::list(root, identity).map_err(bad)?}),
    ))
}

fn project_delete(args: &Value) -> Result<Value, (i64, String)> {
    let (root, identity) = match place() {
        Ok(p) => p,
        Err(refusal) => return Ok(refusal),
    };
    let project = arg_str(args, "project")?;
    Ok(match Store::delete_project(root, identity, project) {
        Ok(()) => ok(json!({"project": project, "deleted": true})),
        Err(why) => refused(why),
    })
}

fn model_read(args: &Value) -> Result<Value, (i64, String)> {
    let store = match store_of(args)? {
        Ok(s) => s,
        Err(r) => return Ok(r),
    };
    let file = arg_str(args, "file")?;
    Ok(match store.read(file) {
        Ok((source, state)) => ok(
            json!({"file": file, "source": source, "hash": state.hash, "version": state.version}),
        ),
        Err(why) => refused(why),
    })
}

/// The geometry of the working copy now: volume, bbox, bodies -- or why not,
/// with the files that include it when it draws nothing itself.
fn shape_of(store: &Store, file: &str) -> Value {
    let Ok(path) = store.working_path(file) else {
        return json!({"measured": false, "why": "no path"});
    };
    if !path.exists() {
        return json!({"measured": false, "why": "the file is absent at this version"});
    }
    let model = path.to_string_lossy().into_owned();
    match call_provider("measure", json!({"scad_file": model, "mode": "model"})) {
        Ok(answer) => match measured(&answer.payload) {
            Ok(v) => {
                json!({"measured": true, "volume_mm3": v["volume_mm3"], "bbox": v["bbox"], "solid_count": v["solid_count"]})
            }
            Err(why) => {
                // a library draws nothing at its top level: say who includes it
                let includers = includers_of(store, file);
                json!({"measured": false, "why": why, "included_by": includers})
            }
        },
        Err(refusal) => json!({"measured": false, "why": refusal["warnings"].clone()}),
    }
}

/// The project files whose include/use names this file, by the scope reader.
fn includers_of(store: &Store, file: &str) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(files) = store.files() else { return out };
    let Ok(target) = store.working_path(file) else {
        return out;
    };
    let target = std::fs::canonicalize(&target).unwrap_or(target);
    for f in files {
        if f.file == file {
            continue;
        }
        let Ok(p) = store.working_path(&f.file) else {
            continue;
        };
        let Ok(scope) = Scope::read(&p) else { continue };
        for r in &scope.reached {
            if matches!(r.reference.kind, RefKind::Include | RefKind::Use) {
                if let Some(res) = &r.resolved {
                    if std::fs::canonicalize(res).unwrap_or(res.clone()) == target {
                        out.push(f.file.clone());
                        break;
                    }
                }
            }
        }
    }
    out
}

fn after_change(
    store: &Store,
    file: &str,
    before: Value,
    state: crate::store::FileState,
    tool_name: &str,
) -> Value {
    let after = shape_of(store, file);
    let diff = match (
        before.get("volume_mm3").and_then(Value::as_f64),
        after.get("volume_mm3").and_then(Value::as_f64),
    ) {
        (Some(b), Some(a)) => {
            json!({"volume_mm3_before": b, "volume_mm3_after": a, "volume_mm3_delta": a - b})
        }
        _ => json!({"note": "no volume on one side; see shape_before and shape_after"}),
    };
    let _ = store.journal(&json!({"tool": tool_name, "file": file, "hash": state.hash, "version": state.version, "at": timestamp(), "by": store.identity}));
    ok(json!({
        "file": file, "hash": state.hash, "version": state.version,
        "shape_before": before, "shape_after": after, "diff": diff,
    }))
}

fn model_write(args: &Value) -> Result<Value, (i64, String)> {
    let store = match store_of(args)? {
        Ok(s) => s,
        Err(r) => return Ok(r),
    };
    let file = arg_str(args, "file")?;
    let source = args
        .get("source")
        .and_then(Value::as_str)
        .ok_or_else(|| bad("source is required".into()))?;
    let if_hash = args.get("if_hash").and_then(Value::as_str);
    let before = shape_of(&store, file);
    Ok(
        match store.write(
            file,
            source.as_bytes(),
            if_hash,
            &store.identity,
            "model.write",
            &timestamp(),
        ) {
            Ok(state) => after_change(&store, file, before, state, "model.write"),
            Err(why) => refused(why),
        },
    )
}

fn model_patch(args: &Value) -> Result<Value, (i64, String)> {
    let store = match store_of(args)? {
        Ok(s) => s,
        Err(r) => return Ok(r),
    };
    let file = arg_str(args, "file")?;
    let if_hash = arg_str(args, "if_hash")?;
    let edits: Vec<Edit> =
        serde_json::from_value(args.get("edits").cloned().unwrap_or(Value::Null))
            .map_err(|e| bad(format!("edits: {e}")))?;
    let before = shape_of(&store, file);
    Ok(
        match store.patch(
            file,
            &edits,
            if_hash,
            &store.identity,
            "model.patch",
            &timestamp(),
        ) {
            Ok(state) => after_change(&store, file, before, state, "model.patch"),
            Err(why) => refused(why),
        },
    )
}

fn model_undo(args: &Value) -> Result<Value, (i64, String)> {
    let store = match store_of(args)? {
        Ok(s) => s,
        Err(r) => return Ok(r),
    };
    let file = arg_str(args, "file")?;
    let before = shape_of(&store, file);
    Ok(match store.undo(file, &store.identity, &timestamp()) {
        Ok(state) => after_change(&store, file, before, state, "model.undo"),
        Err(why) => refused(why),
    })
}

fn model_redo(args: &Value) -> Result<Value, (i64, String)> {
    let store = match store_of(args)? {
        Ok(s) => s,
        Err(r) => return Ok(r),
    };
    let file = arg_str(args, "file")?;
    let before = shape_of(&store, file);
    Ok(match store.redo(file, &store.identity, &timestamp()) {
        Ok(state) => after_change(&store, file, before, state, "model.redo"),
        Err(why) => refused(why),
    })
}

fn model_history(args: &Value) -> Result<Value, (i64, String)> {
    let store = match store_of(args)? {
        Ok(s) => s,
        Err(r) => return Ok(r),
    };
    let file = arg_str(args, "file")?;
    Ok(match store.history(file) {
        Ok(events) => ok(json!({"file": file, "events": events})),
        Err(why) => refused(why),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_advertised_tool_dispatches() {
        for t in tools().as_array().expect("array") {
            let name = t["name"].as_str().expect("name");
            assert!(
                call(name, &json!({})).is_some(),
                "{name} is advertised and not dispatched"
            );
        }
    }

    /// Every branch of the rule: a root without an owner, no root, both.
    #[test]
    fn a_project_needs_a_root_and_an_owner_and_the_refusal_names_the_missing_one() {
        let root = Path::new("/srv/wm");
        assert!(place_of(Some(root), Some("rook")).is_ok());
        let no_owner = place_of(Some(root), None).expect_err("a root without an owner");
        assert!(
            no_owner["warnings"][0]
                .as_str()
                .unwrap_or("")
                .contains("WM_IDENTITY"),
            "{no_owner}"
        );
        let no_root = place_of(None, Some("rook")).expect_err("no root");
        assert!(
            no_root["warnings"][0]
                .as_str()
                .unwrap_or("")
                .contains("WM_ROOT"),
            "{no_root}"
        );
    }

    /// The open shape has no place for a project, and the refusal says which
    /// half is missing. (The boundary is read from the environment once per
    /// process; the cargo test process runs open, so this is the open case.)
    #[test]
    fn without_a_root_and_an_identity_every_project_verb_refuses_by_name() {
        if boundary().root.is_some() && boundary().identity.is_some() {
            return; // the suite is being run inside a rooted, identified deployment
        }
        let v = call("project.open", &json!({"project": "bike"}))
            .expect("dispatched")
            .expect("not a protocol error");
        assert_eq!(v["status"], "refused", "{v}");
        let w = v["warnings"][0].as_str().unwrap_or("");
        assert!(w.contains("WM_ROOT") || w.contains("WM_IDENTITY"), "{w}");
    }
}
