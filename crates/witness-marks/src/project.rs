//! Layer W -- workflow. Four tools: `project.parts`, `project.stale`,
//! `job.start`, `job.status`.
//!
//! # What is grounded and what is not
//!
//! `project.parts` reads the model's source and finds parts the three ways
//! `wm_provider::project::parts` documents: declared by the caller, `show_`
//! flags, module names the caller supplied. `project.stale` reports what THIS
//! server derived from the model whose bytes have since changed -- renders
//! and verified claims from the journal -- because the provider publishes no
//! manifest of its exports and the core has no export tool; the description
//! says `exports` is null for that reason rather than letting a caller
//! discover it. `job.start` and `job.status` are the one piece of this layer
//! with no prior art to wrap: the provider has no asynchrony.
//!
//! # Unknown is not current
//!
//! `project.stale` keeps `wm_provider::project`'s rule: a model with nothing
//! in the journal is reported with a warning, never as "everything current",
//! because an empty report and a current one look the same and only one of
//! them means the derived artifacts can be trusted.

use serde_json::{json, Value};
use wm_envelope::sha256_hex;
use wm_provider::project::{parts, Found};

use crate::claims::{model_of, refused, tool};
use crate::jobs;
use crate::journal;
use crate::solid::model_bytes;

pub fn tools() -> Value {
    let model = json!({"type":"string","description":"path to the .scad file; resolved here, so it must exist from where this server stands."});
    let names = json!({"type":"array","items":{"type":"string"}});
    json!([
        tool("project.parts",
             "The printable parts of a model, found three ways in this order: names you declare, the model's own `show_<name>` flags, and module names you supply. Each part says which route found it. An empty list is an answer and comes with a warning naming the three routes it tried.",
             json!({"type":"object","required":["model"],"properties":{
                 "model": model, "declared": names, "module_parts": names}})),
        tool("project.stale",
             "Everything THIS server derived from the model whose bytes have since changed: renders (view.*) and verified claims (claim.verify), each with the hash it was made from and the hash now. exports is null: the provider publishes no manifest of its exports and nothing here exports. The journal is per process; a model with nothing recorded is said so, never read as current.",
             json!({"type":"object","required":["model"],"properties":{"model": model}})),
        tool("job.start",
             "Run one tool of this server or the core on a thread and answer with a job id at once, for anything over a few seconds: a timeout is a lost turn and a tempting retry. job.start and job.status themselves cannot be started as jobs. Finished jobs are kept for polling, the oldest 64 only.",
             json!({"type":"object","required":["tool"],"properties":{
                 "tool": {"type":"string"}, "arguments": {"type":"object"}}})),
        tool("job.status",
             "running, done or failed, with seconds elapsed; done carries the tool's full reply and its images ride beside this one. An unknown id is refused, never reported as running.",
             json!({"type":"object","required":["job_id"],"properties":{"job_id": {"type":"integer","minimum":1}}})),
    ])
}

pub fn call(name: &str, args: &Value) -> Option<Result<Value, (i64, String)>> {
    Some(match name {
        "project.parts" => project_parts(args),
        "project.stale" => project_stale(args),
        "job.start" => job_start(args),
        "job.status" => job_status(args),
        _ => return None,
    })
}

fn ok_with(value: Value, warnings: Vec<String>) -> Value {
    json!({"status": "ok", "value": value, "warnings": warnings})
}

fn strings(args: &Value, key: &str) -> Vec<String> {
    args.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn project_parts(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let source = match model_bytes(&model) {
        Ok(s) => s,
        Err(refusal) => return Ok(refusal),
    };
    let declared = strings(args, "declared");
    let module_parts = strings(args, "module_parts");
    let d: Vec<&str> = declared.iter().map(String::as_str).collect();
    let m: Vec<&str> = module_parts.iter().map(String::as_str).collect();
    let found = parts(&source, &d, &m);
    let list: Vec<Value> = found
        .iter()
        .map(|p| {
            json!({"name": p.name, "found": match p.found {
                Found::Declared => "declared",
                Found::ShowFlag => "show_flag",
                Found::Module => "module",
            }})
        })
        .collect();
    let mut warnings = Vec::new();
    if list.is_empty() {
        warnings.push(
            "no part was found: nothing declared, no `show_<name>` flag in the source, and no supplied module name matched. An empty list is what was found, not a model with no parts".into(),
        );
    }
    Ok(ok_with(
        json!({"parts": list, "model_hash": sha256_hex(source.as_bytes())}),
        warnings,
    ))
}

fn project_stale(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let source = match model_bytes(&model) {
        Ok(s) => s,
        Err(refusal) => return Ok(refusal),
    };
    Ok(stale_report(&model, &source, journal::global()))
}

/// The staleness report for `model` whose bytes are `source`, over one
/// journal. Separate from the tool so a test can hand it a journal of its own.
fn stale_report(model: &str, source: &str, journal: &journal::Journal) -> Value {
    let now = sha256_hex(source.as_bytes());
    let entries = journal.entries_for(model);
    let mut warnings = Vec::new();
    if entries.is_empty() {
        warnings.push(if journal.is_empty() {
            "the journal is empty: this server has derived nothing since it started, so nothing can be reported current OR stale".to_string()
        } else {
            format!("nothing in the journal was derived from {model}; this is not a report that its artifacts are current")
        });
    }
    let behind = |kind: &str| -> Vec<Value> {
        entries
            .iter()
            .filter(|e| e.kind == kind && e.model_hash != now)
            .map(|e| {
                json!({"tool": e.tool, "params_hash": e.params_hash, "made_from": e.model_hash,
                       "now": now, "at": e.timestamp})
            })
            .collect()
    };
    let current = entries.iter().filter(|e| e.model_hash == now).count();
    ok_with(
        json!({
            "model_hash": now,
            "renders": behind("render"),
            "claims": behind("claim"),
            "exports": Value::Null,
            "recorded": entries.len(),
            "current": current,
        }),
        warnings,
    )
}

/// What a job thread does: the dispatcher over the studio, then the core,
/// in a thread with a provider of its own.
fn run_tool(tool: &str, arguments: Value) -> Result<Value, String> {
    let params = json!({"name": tool, "arguments": arguments});
    for reg in [crate::studio_registry(), crate::core_registry()] {
        let owned = crate::all_tools(&reg)
            .as_array()
            .map(|xs| xs.iter().any(|t| t["name"] == tool))
            .unwrap_or(false);
        if owned {
            return crate::dispatch(&reg, "tools/call", Some(&params))
                .map_err(|(code, msg)| format!("{msg} ({code})"));
        }
    }
    Err(format!("no server here owns {tool:?}"))
}

fn job_start(args: &Value) -> Result<Value, (i64, String)> {
    let tool_name = args
        .get("tool")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or((-32602i64, "tool is required".to_string()))?;
    if tool_name.starts_with("job.") {
        return Ok(refused(format!(
            "{tool_name} cannot be run as a job: a job that starts or polls jobs finishes nothing"
        )));
    }
    let known = [crate::studio_registry(), crate::core_registry()]
        .iter()
        .any(|reg| {
            crate::all_tools(reg)
                .as_array()
                .map(|xs| xs.iter().any(|t| t["name"] == tool_name))
                .unwrap_or(false)
        });
    if !known {
        return Ok(refused(format!(
            "no server here owns {tool_name:?}; refused at start rather than reported failed later"
        )));
    }
    let arguments = args.get("arguments").cloned().unwrap_or_else(|| json!({}));
    let id = jobs::global().start(tool_name, arguments, run_tool);
    Ok(ok_with(
        json!({"job_id": id, "tool": tool_name}),
        Vec::new(),
    ))
}

fn job_status(args: &Value) -> Result<Value, (i64, String)> {
    let id = args
        .get("job_id")
        .and_then(Value::as_u64)
        .ok_or((-32602i64, "job_id is required".to_string()))?;
    let Some((job, seconds)) = jobs::global().status(id) else {
        return Ok(refused(format!(
            "no job {id}: never started here, or finished and pruned past the {} kept",
            jobs::KEPT_FINISHED
        )));
    };
    let mut out = ok_with(jobs::describe(&job, seconds), Vec::new());
    // A finished view.* job carries its images in the inner reply's content;
    // they ride beside THIS reply the same way, moved by the dispatcher.
    if let jobs::State::Done(result) = &job.state {
        let images: Vec<Value> = result["content"]
            .as_array()
            .map(|c| c.iter().filter(|b| b["type"] == "image").cloned().collect())
            .unwrap_or_default();
        if !images.is_empty() {
            out[crate::ATTACHMENTS] = Value::Array(images);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn harness() -> String {
        format!(
            "{}/../../tests/fixtures/can_cutter/can_cutter.scad",
            env!("CARGO_MANIFEST_DIR")
        )
    }

    fn answer(name: &str, args: Value) -> Value {
        call(name, &args).expect("owned").expect("answered")
    }

    #[test]
    fn the_harnesss_parts_are_found_from_its_show_flags_on_the_wire() {
        let r = answer("project.parts", json!({"model": harness()}));
        assert_eq!(r["status"], "ok", "{r}");
        let parts = r["value"]["parts"].as_array().expect("parts");
        assert!(!parts.is_empty(), "the harness has show_ flags: {r}");
        assert!(parts.iter().all(|p| p["found"] == "show_flag"), "{parts:?}");
        assert!(r["warnings"].as_array().expect("warnings").is_empty());
    }

    #[test]
    fn a_declared_part_wins_and_says_so() {
        let r = answer(
            "project.parts",
            json!({"model": harness(), "declared": ["lid"]}),
        );
        let parts = r["value"]["parts"].as_array().expect("parts");
        assert_eq!(parts[0]["name"], "lid");
        assert_eq!(parts[0]["found"], "declared");
    }

    #[test]
    fn a_model_with_no_parts_answers_an_empty_list_with_a_warning() {
        let dir = std::env::temp_dir().join(format!("wm-w-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("tmp");
        let m = dir.join("plain.scad");
        std::fs::write(&m, "cube(10);").expect("write");
        let r = answer("project.parts", json!({"model": m.to_string_lossy()}));
        assert_eq!(r["value"]["parts"], json!([]));
        assert!(
            r["warnings"][0].as_str().expect("why").contains("show_"),
            "{r}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_reports_what_was_derived_from_other_bytes_and_not_what_is_current() {
        let j = journal::Journal::new();
        let dir = std::env::temp_dir().join(format!("wm-stale-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("tmp");
        let m = dir.join("m.scad");
        std::fs::write(&m, "cube(10);").expect("write");
        let path = m.to_string_lossy().into_owned();
        let old = sha256_hex(b"cube(9);");
        let now = sha256_hex(b"cube(10);");
        let env = |h: &str| json!({"status": "ok", "provenance": {"model_hash": h, "params_hash": "p", "timestamp": "t"}});
        j.record_envelope("render", "view.render", &path, &env(&old));
        j.record("claim", "claim.verify", &path, &now, "p", "t");
        j.record_envelope(
            "render",
            "view.section",
            "/some/other/model.scad",
            &env(&old),
        );
        let r = stale_report(&path, "cube(10);", &j);
        assert_eq!(
            r["value"]["renders"].as_array().expect("renders").len(),
            1,
            "{r}"
        );
        assert_eq!(r["value"]["renders"][0]["made_from"], old);
        assert_eq!(r["value"]["renders"][0]["now"], now);
        assert_eq!(
            r["value"]["claims"],
            json!([]),
            "the current claim is not stale"
        );
        assert_eq!(r["value"]["current"], 1);
        assert_eq!(
            r["value"]["recorded"], 2,
            "the other model's entry is not this model's"
        );
        assert!(r["value"]["exports"].is_null());
        assert!(r["warnings"].as_array().expect("w").is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_over_an_empty_journal_warns_rather_than_reading_as_current() {
        let j = journal::Journal::new();
        let r = stale_report(&harness(), "cube(10);", &j);
        assert_eq!(r["value"]["renders"], json!([]));
        assert!(
            r["warnings"][0]
                .as_str()
                .expect("why")
                .contains("journal is empty"),
            "{r}"
        );
    }

    #[test]
    fn project_stale_on_the_wire_answers_over_the_servers_journal() {
        let r = answer("project.stale", json!({"model": harness()}));
        assert_eq!(r["status"], "ok", "{r}");
        assert!(r["value"]["exports"].is_null());
        assert_eq!(r["value"]["model_hash"].as_str().expect("hash").len(), 64);
    }

    #[test]
    fn a_refused_answer_is_not_journaled() {
        let j = journal::Journal::new();
        j.record_envelope(
            "render",
            "view.render",
            "/m.scad",
            &json!({"status": "refused", "provenance": {"model_hash": "h", "params_hash": "p", "timestamp": "t"}}),
        );
        assert_eq!(j.len(), 0);
    }

    #[test]
    fn a_job_runs_a_tool_and_its_status_moves_from_running_to_done() {
        fn slow(_: &str, _: Value) -> Result<Value, String> {
            std::thread::sleep(std::time::Duration::from_millis(150));
            Ok(json!({"content": [], "structuredContent": {"status": "ok"}}))
        }
        let table: &'static jobs::Table = Box::leak(Box::default());
        let id = table.start("fake.slow", json!({}), slow);
        let (j, _) = table.status(id).expect("known");
        assert!(matches!(j.state, jobs::State::Running));
        // Polled to a deadline rather than slept for a fixed time: the suite
        // runs its tests in parallel and one of them starts a provider.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let (j, secs) = loop {
            let (j, secs) = table.status(id).expect("known");
            if !matches!(j.state, jobs::State::Running) {
                break (j, secs);
            }
            assert!(
                std::time::Instant::now() < deadline,
                "the job never finished: {j:?}"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        assert!(matches!(j.state, jobs::State::Done(_)), "{j:?}");
        assert!(secs >= 0.15, "a 150 ms job took {secs} s");
    }

    #[test]
    fn job_status_of_an_unknown_id_is_refused_not_running() {
        let r = answer("job.status", json!({"job_id": 999_999}));
        assert_eq!(r["status"], "refused", "{r}");
    }

    #[test]
    fn job_start_refuses_a_job_tool_and_a_tool_nobody_owns() {
        let r = answer("job.start", json!({"tool": "job.start"}));
        assert_eq!(r["status"], "refused", "{r}");
        let r = answer("job.start", json!({"tool": "nobody.owns.this"}));
        assert_eq!(r["status"], "refused", "{r}");
        assert!(r["warnings"][0]
            .as_str()
            .expect("why")
            .contains("refused at start"));
    }

    #[test]
    fn a_core_tool_started_as_a_job_is_owned_and_answers_through_the_core() {
        // solid.measure on a missing model: the core answers a JSON-RPC
        // error, which the job records as failed -- the point is that the
        // tool was OWNED and ran, not that the model exists.
        let r = answer(
            "job.start",
            json!({"tool": "solid.measure", "arguments": {"model": "/no/such/model.scad"}}),
        );
        assert_eq!(r["status"], "ok", "{r}");
        let id = r["value"]["job_id"].as_u64().expect("id");
        for _ in 0..50 {
            let (j, _) = jobs::global().status(id).expect("known");
            if !matches!(j.state, jobs::State::Running) {
                assert!(matches!(j.state, jobs::State::Failed(_)), "{j:?}");
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        panic!("the job never finished");
    }

    #[test]
    fn the_oldest_finished_jobs_are_pruned_past_the_bound_and_running_ones_never() {
        fn instant(_: &str, _: Value) -> Result<Value, String> {
            Ok(json!({}))
        }
        let table: &'static jobs::Table = Box::leak(Box::default());
        let running = table.start("fake.forever", json!({}), |_, _| {
            std::thread::sleep(std::time::Duration::from_secs(30));
            Ok(json!({}))
        });
        let mut ids = Vec::new();
        for _ in 0..(jobs::KEPT_FINISHED + 5) {
            let id = table.start("fake.instant", json!({}), instant);
            table.finish_for_test(id, jobs::State::Done(json!({})));
            ids.push(id);
        }
        assert!(
            table.status(ids[0]).is_none(),
            "the oldest finished job was pruned"
        );
        assert!(table.status(*ids.last().expect("some")).is_some());
        assert!(
            table.status(running).is_some(),
            "a running job is never pruned"
        );
    }
}
