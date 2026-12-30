//! Layer 2 on the wire: fit and motion, where a calculator exists for it.
//!
//! # The class this serves
//!
//! §09's D, **unmodelled relationship**: pairs of parts, or parts over time.
//! Nineteen incidents, the third-largest class. Layer 3 already answers half
//! of D -- a lever, a stack, a beam between two bodies -- and this is the
//! other half: does it fit, does it move, does it go IN.
//!
//! # `insert` is not `sweep`, and that distinction is the layer
//!
//! §05: a part can be clear through its whole operating range and still be
//! impossible to install, and the reverse. Asking only "does it move" passes
//! a design nobody can assemble. `Assembly` therefore holds BOTH questions
//! and reports a missing one as `Incomplete` rather than as a pass.
//!
//! # Three of six, and the other three are not faked
//!
//! `asm.fits`, `asm.travel_stop` and `asm.insert` have calculators in
//! `wm-asm` and are wired here. `asm.define` and `asm.dof` have none -- no
//! degrees-of-freedom solver exists in this tree -- and `asm.sweep` is
//! [exists] in the provider, so wiring it means a parser for a payload this
//! code has never been shown. Writing a stub for any of the three would put
//! a name in `tools/list` that answers nothing.

use serde::Deserialize;
use serde_json::{json, Value};
use wm_asm::fits::{self, Intent, Pair, Verdict};
use wm_asm::insert::{self, Access, Assembly, Fitness};
use wm_asm::travel::{self, Sample, Stop};

use crate::claims::{ok, refused, tool};

const INTENTS: [&str; 3] = ["clearance", "interference", "retention"];

fn intent_of(name: &str) -> Result<Intent, String> {
    match name {
        "clearance" => Ok(Intent::Clearance),
        "interference" => Ok(Intent::Interference),
        "retention" => Ok(Intent::Retention),
        other => Err(format!(
            "the intent {other:?} is not one this layer knows; it is \
             \"clearance\" (must be free to move), \"interference\" (must \
             grip) or \"retention\" (must grip AND beat the other part's \
             wander)"
        )),
    }
}

#[derive(Deserialize)]
struct WirePair {
    a: String,
    b: String,
    gap_mm: f64,
    intent: String,
    wander_mm: Option<f64>,
}

#[derive(Deserialize)]
struct WireSample {
    t: f64,
    part: String,
    volume: f64,
}

fn verdict_json(v: &Verdict) -> Value {
    match v {
        Verdict::Ok => json!({"verdict": "ok", "why": Value::Null}),
        Verdict::WrongSign(w) => json!({"verdict": "wrong_sign", "why": w}),
        Verdict::TooShallow(w) => json!({"verdict": "too_shallow", "why": w}),
        // UNANSWERABLE IS NOT A PASS AND NOT A FAILURE. The intent needed a
        // figure the caller did not give; saying "ok" would invent it and
        // saying "fails" would blame the design for the caller's omission.
        Verdict::Unanswerable(w) => json!({"verdict": "unanswerable", "why": w}),
    }
}

fn stop_json(s: &Stop) -> Value {
    match s {
        // A RANGE SAMPLED TO 0.4 HAS NOT CLEARED 1.0, and the figure says so
        // rather than letting "clear" stand for the whole travel.
        Stop::Clear { sampled_to } => json!({"stopped": false, "sampled_to": sampled_to}),
        Stop::Stopped {
            part,
            at_t,
            remaining,
            as_intended,
        } => json!({
            "stopped": true, "limiting_part": part, "at_t": at_t,
            "remaining_range": remaining, "as_intended": as_intended,
        }),
    }
}

fn access_json(a: &Access) -> Value {
    match a {
        Access::Clear { sampled_to } => json!({"blocked": false, "sampled_to": sampled_to}),
        Access::Blocked { by, at_t } => json!({"blocked": true, "by": by, "at_t": at_t}),
    }
}

pub fn tools() -> Value {
    json!([
        tool("asm.fits",
             "Judge each pair against what it is FOR: a clearance must have a gap, an interference must overlap, a retention must overlap by more than the other part's wander. gap_mm is one SIGNED number -- positive is a gap, negative is overlap -- because two fields invite a caller to fill in the one they expected. An intent missing the figure it needs reads unanswerable, never ok.",
             json!({"type":"object","required":["pairs"],"properties":{
                 "pairs":{"type":"array","minItems":1,"items":{"type":"object",
                     "required":["a","b","gap_mm","intent"],
                     "properties":{"a":{"type":"string"},"b":{"type":"string"},
                         "gap_mm":{"type":"number"},
                         "intent":{"enum":INTENTS},
                         "wander_mm":{"type":"number","description":"how far the other part can wander in this axis; read only for retention."}}}}}})),
        tool("asm.travel_stop",
             "Which part stops a motion first, where in the travel, and how much range is left beyond it. Samples are the caller's; the answer names what it was sampled TO, so a range checked to 0.4 is never reported as clearing 1.0.",
             json!({"type":"object","required":["samples"],"properties":{
                 "samples":{"type":"array","minItems":1,"items":{"type":"object",
                     "required":["t","part","volume"],
                     "properties":{"t":{"type":"number","description":"position in the travel; any monotone parameter."},
                         "part":{"type":"string"},
                         "volume":{"type":"number","description":"interference volume here. Zero means clear."}}}},
                 "intended_stop":{"type":"string","description":"the part meant to stop it, if any. Naming it tells a travel stop from an obstruction."},
                 "max_gap":{"type":"number","description":"the largest step between samples the caller will accept as continuous."}}})),
        tool("asm.insert",
             "Whether a part can be got INTO place along a path, and what blocks it. Not the same question as whether it moves once installed: a part can be clear through its whole operating range and impossible to assemble.",
             json!({"type":"object","required":["path"],"properties":{
                 "path":{"type":"array","minItems":1,"items":{"type":"object",
                     "required":["t","part","volume"],
                     "properties":{"t":{"type":"number"},"part":{"type":"string"},"volume":{"type":"number"}}}},
                 "max_gap":{"type":"number"}}})),
        tool("asm.fitness",
             "Both questions about one part at once -- can it be installed, and does it operate -- reported together. A question never asked reads INCOMPLETE and names which, because a part judged on motion alone has not been judged.",
             json!({"type":"object","required":["part"],"properties":{
                 "part":{"type":"string"},
                 "installs":{"type":"array","items":{"type":"object",
                     "required":["t","part","volume"],
                     "properties":{"t":{"type":"number"},"part":{"type":"string"},"volume":{"type":"number"}}},
                     "description":"the insertion path. Omit it and the answer is incomplete, not passing."},
                 "operates":{"type":"array","items":{"type":"object",
                     "required":["t","part","volume"],
                     "properties":{"t":{"type":"number"},"part":{"type":"string"},"volume":{"type":"number"}}},
                     "description":"the operating sweep. Omit it and the answer is incomplete, not passing."},
                 "intended_stop":{"type":"string"},
                 "max_gap":{"type":"number"}}})),
    ])
}

fn samples_at(args: &Value, key: &str) -> Result<Option<Vec<Sample>>, (i64, String)> {
    let Some(v) = args.get(key) else {
        return Ok(None);
    };
    let wire: Vec<WireSample> =
        serde_json::from_value(v.clone()).map_err(|e| (-32602i64, format!("{key}: {e}")))?;
    Ok(Some(
        wire.into_iter()
            .map(|s| Sample {
                t: s.t,
                part: s.part,
                volume: s.volume,
            })
            .collect(),
    ))
}

fn max_gap(args: &Value) -> f64 {
    args.get("max_gap").and_then(Value::as_f64).unwrap_or(0.05)
}

/// Dispatch one Layer 2 call; `None` for a name this layer does not own.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, (i64, String)>> {
    Some(match name {
        "asm.fits" => asm_fits(args),
        "asm.travel_stop" => asm_travel_stop(args),
        "asm.insert" => asm_insert(args),
        "asm.fitness" => asm_fitness(args),
        _ => return None,
    })
}

fn asm_fits(args: &Value) -> Result<Value, (i64, String)> {
    let wire: Vec<WirePair> = serde_json::from_value(
        args.get("pairs")
            .cloned()
            .ok_or((-32602i64, "pairs is required".to_string()))?,
    )
    .map_err(|e| (-32602i64, format!("pairs: {e}")))?;

    let mut pairs = Vec::with_capacity(wire.len());
    for p in wire {
        let intent = match intent_of(&p.intent) {
            Ok(i) => i,
            Err(why) => return Ok(refused(why)),
        };
        pairs.push(Pair {
            a: p.a,
            b: p.b,
            gap_mm: p.gap_mm,
            intent,
            wander_mm: p.wander_mm,
        });
    }
    // ONE VERDICT PER PAIR, not `check_all`'s filtered list.
    //
    // `check_all` returns ONLY what is wrong, by design and rightly: a
    // caller holding the matrix wants the failures named rather than a
    // boolean. But a caller across a wire does not hold the matrix -- it
    // cannot tell a pair absent because it passed from one absent because
    // the request dropped it, and zipping that filtered list against the
    // pairs by position misaligns every verdict with a different pair. It
    // did: the first row came back carrying `pin`/`bore` with the reason
    // written for `boss`/`socket`.
    let rows: Vec<Value> = pairs
        .iter()
        .map(|p| {
            let mut row = verdict_json(&fits::check(p));
            row["a"] = json!(p.a);
            row["b"] = json!(p.b);
            row["gap_mm"] = json!(p.gap_mm);
            row
        })
        .collect();
    // `all_ok` over every pair. NOT because the filtered list got this
    // wrong -- it does not: `check_all` returns exactly the non-ok verdicts,
    // so `all(is_ok)` over it is true precisely when every pair passed. A
    // first draft of this comment claimed otherwise and a mutant restoring
    // the filtered form survived, which is how the claim was caught. It
    // reads from `pairs` only so the summary and the rows above cannot come
    // from two different walks of the same input.
    let all_ok = pairs.iter().all(|p| fits::check(p).is_ok());
    Ok(ok(json!({ "pairs": rows, "all_ok": all_ok })))
}

fn asm_travel_stop(args: &Value) -> Result<Value, (i64, String)> {
    let Some(samples) = samples_at(args, "samples")? else {
        return Err((-32602i64, "samples is required".to_string()));
    };
    let intended = args.get("intended_stop").and_then(Value::as_str);
    match travel::first_stop(&samples, intended, max_gap(args)) {
        Err(why) => Ok(refused(why)),
        Ok(s) => Ok(ok(stop_json(&s))),
    }
}

fn asm_insert(args: &Value) -> Result<Value, (i64, String)> {
    let Some(path) = samples_at(args, "path")? else {
        return Err((-32602i64, "path is required".to_string()));
    };
    match insert::insert(&path, max_gap(args)) {
        Err(why) => Ok(refused(why)),
        Ok(a) => Ok(ok(access_json(&a))),
    }
}

fn asm_fitness(args: &Value) -> Result<Value, (i64, String)> {
    let part = args
        .get("part")
        .and_then(Value::as_str)
        .ok_or((-32602i64, "part is required".to_string()))?
        .to_string();
    let gap = max_gap(args);

    let installs = match samples_at(args, "installs")? {
        None => None,
        Some(path) => match insert::insert(&path, gap) {
            Err(why) => return Ok(refused(why)),
            Ok(a) => Some(a),
        },
    };
    let operates = match samples_at(args, "operates")? {
        None => None,
        Some(samples) => {
            let intended = args.get("intended_stop").and_then(Value::as_str);
            match travel::first_stop(&samples, intended, gap) {
                Err(why) => return Ok(refused(why)),
                Ok(s) => Some(s),
            }
        }
    };

    let a = Assembly {
        part: part.clone(),
        installs,
        operates,
    };
    let verdict = match a.fitness() {
        Fitness::Works => json!({"fitness": "works", "problems": []}),
        // EVERY FAILURE, NOT JUST THE FIRST: the two have different fixes.
        Fitness::Fails(v) => json!({"fitness": "fails", "problems": v}),
        // A QUESTION NEVER ASKED IS NOT A PASS, and it names which.
        Fitness::Incomplete(v) => json!({"fitness": "incomplete", "problems": v}),
    };
    let mut out = verdict;
    out["part"] = json!(part);
    out["installs"] = a.installs.as_ref().map(access_json).unwrap_or(Value::Null);
    out["operates"] = a.operates.as_ref().map(stop_json).unwrap_or(Value::Null);
    Ok(ok(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call_ok(name: &str, args: Value) -> Value {
        let env = call(name, &args)
            .expect("this layer owns the name")
            .expect("dispatches");
        assert_eq!(env["status"], "ok", "{name} refused: {env}");
        env["value"].clone()
    }

    fn call_refused(name: &str, args: Value) -> String {
        let env = call(name, &args).expect("owned").expect("dispatches");
        assert_eq!(env["status"], "refused", "{name} did not refuse: {env}");
        env["warnings"][0]
            .as_str()
            .expect("a refusal carries its reason")
            .to_string()
    }

    fn path(points: &[(f64, &str, f64)]) -> Value {
        json!(points
            .iter()
            .map(|(t, p, v)| json!({"t": t, "part": p, "volume": v}))
            .collect::<Vec<_>>())
    }

    /// THE SIGN IS THE WHOLE QUESTION, and it is one signed number so a
    /// caller cannot fill in the field they expected. The same 0.2 mm is
    /// right for a clearance and wrong for a grip.
    #[test]
    fn the_same_gap_passes_one_intent_and_fails_the_other() {
        let v = call_ok(
            "asm.fits",
            json!({"pairs": [
                {"a": "pin", "b": "bore", "gap_mm": 0.2, "intent": "clearance"},
                {"a": "boss", "b": "socket", "gap_mm": 0.2, "intent": "interference"}]}),
        );
        let rows = v["pairs"].as_array().expect("a row per pair");
        assert_eq!(rows[0]["verdict"], "ok", "a gap IS a clearance: {v}");
        assert_eq!(rows[1]["verdict"], "wrong_sign", "a gap is not a grip: {v}");
        assert_eq!(v["all_ok"], false);
    }

    /// UNANSWERABLE IS NEITHER A PASS NOR A FAILURE. Retention needs the
    /// other part's wander; without it, saying "ok" invents the figure and
    /// saying "fails" blames the design for the caller's omission.
    #[test]
    fn a_retention_with_no_wander_is_unanswerable_rather_than_passing() {
        let v = call_ok(
            "asm.fits",
            json!({"pairs": [{"a": "clip", "b": "rail", "gap_mm": -0.4, "intent": "retention"}]}),
        );
        assert_eq!(v["pairs"][0]["verdict"], "unanswerable", "{v}");
        assert_eq!(v["all_ok"], false, "unanswerable must not count as ok: {v}");

        // CONTROL: given the wander, the same pair answers.
        let v = call_ok(
            "asm.fits",
            json!({"pairs": [{"a": "clip", "b": "rail", "gap_mm": -0.4,
                              "intent": "retention", "wander_mm": 0.15}]}),
        );
        assert_eq!(v["pairs"][0]["verdict"], "ok", "{v}");
    }

    /// RETENTION IS NOT JUST A GRIP: the engagement has to beat the wander,
    /// or the part lets go the first time the other one moves.
    #[test]
    fn a_grip_shallower_than_the_wander_is_too_shallow() {
        let v = call_ok(
            "asm.fits",
            json!({"pairs": [{"a": "clip", "b": "rail", "gap_mm": -0.10,
                              "intent": "retention", "wander_mm": 0.15}]}),
        );
        assert_eq!(v["pairs"][0]["verdict"], "too_shallow", "{v}");
    }

    #[test]
    fn an_unknown_intent_is_refused_and_names_the_three_it_knows() {
        let e = call_refused(
            "asm.fits",
            json!({"pairs": [{"a": "x", "b": "y", "gap_mm": 0.1, "intent": "snug"}]}),
        );
        assert!(e.contains("snug"), "{e}");
        for known in ["clearance", "interference", "retention"] {
            assert!(e.contains(known), "{e}");
        }
    }

    /// A RANGE SAMPLED TO 0.4 HAS NOT CLEARED 1.0. "Clear" without the reach
    /// is the shape that passes a design nobody checked to the end.
    #[test]
    fn a_clear_travel_says_how_far_it_was_actually_sampled() {
        let v = call_ok(
            "asm.travel_stop",
            json!({"samples": path(&[(0.0, "arm", 0.0), (0.2, "arm", 0.0), (0.4, "arm", 0.0)]),
                   "max_gap": 0.25}),
        );
        assert_eq!(v["stopped"], false);
        assert!(
            (v["sampled_to"].as_f64().expect("a reach") - 0.4).abs() < 1e-9,
            "it must not claim the whole range: {v}"
        );
    }

    #[test]
    fn a_blocked_travel_names_the_part_and_what_range_is_left() {
        let v = call_ok(
            "asm.travel_stop",
            json!({"samples": path(&[(0.0, "arm", 0.0), (0.5, "stop", 3.2), (1.0, "arm", 0.0)]),
                   "max_gap": 0.6}),
        );
        assert_eq!(v["stopped"], true);
        assert_eq!(v["limiting_part"], "stop");
        assert!(
            v["remaining_range"].as_f64().expect("a remainder") > 0.0,
            "{v}"
        );
    }

    /// INSERT IS NOT SWEEP, which is the whole reason this layer exists: a
    /// part can be clear through its entire operating range and impossible
    /// to install. Same part, two questions, two answers.
    #[test]
    fn a_part_can_operate_freely_and_still_not_go_in() {
        let operates = path(&[
            (0.0, "lever", 0.0),
            (0.5, "lever", 0.0),
            (1.0, "lever", 0.0),
        ]);
        let installs = path(&[
            (0.0, "lever", 0.0),
            (0.5, "shroud", 4.1),
            (1.0, "lever", 0.0),
        ]);

        let moves = call_ok(
            "asm.travel_stop",
            json!({"samples": operates, "max_gap": 0.6}),
        );
        assert_eq!(moves["stopped"], false, "it operates freely: {moves}");

        let goes_in = call_ok("asm.insert", json!({"path": installs, "max_gap": 0.6}));
        assert_eq!(
            goes_in["blocked"], true,
            "and cannot be installed: {goes_in}"
        );
        assert_eq!(goes_in["by"], "shroud");
    }

    /// A QUESTION NEVER ASKED IS NOT A PASS. A part judged on motion alone
    /// has not been judged, and the answer says which half is missing.
    #[test]
    fn a_part_judged_on_one_question_reads_incomplete_not_working() {
        let v = call_ok(
            "asm.fitness",
            json!({"part": "lever",
                   "operates": path(&[(0.0, "lever", 0.0), (1.0, "lever", 0.0)]),
                   "max_gap": 1.1}),
        );
        assert_eq!(v["fitness"], "incomplete", "{v}");
        assert!(
            !v["problems"].as_array().expect("named problems").is_empty(),
            "it must name WHICH question was not asked: {v}"
        );
        assert!(v["installs"].is_null());

        // CONTROL: both questions asked and both clear reads as working.
        let v = call_ok(
            "asm.fitness",
            json!({"part": "lever",
                   "installs": path(&[(0.0, "lever", 0.0), (1.0, "lever", 0.0)]),
                   "operates": path(&[(0.0, "lever", 0.0), (1.0, "lever", 0.0)]),
                   "max_gap": 1.1}),
        );
        assert_eq!(v["fitness"], "works", "{v}");
    }

    /// EVERY FAILURE, NOT JUST THE FIRST, because the two have different
    /// fixes: a blocked insertion is a clearance problem and a blocked
    /// sweep is a travel problem.
    #[test]
    fn both_halves_failing_are_both_named() {
        let v = call_ok(
            "asm.fitness",
            json!({"part": "lever",
                   "installs": path(&[(0.0, "lever", 0.0), (0.5, "shroud", 4.1)]),
                   "operates": path(&[(0.0, "lever", 0.0), (0.5, "stop", 2.0)]),
                   "max_gap": 0.6}),
        );
        assert_eq!(v["fitness"], "fails", "{v}");
        assert_eq!(
            v["problems"].as_array().expect("problems").len(),
            2,
            "both failures must be named, not just the first: {v}"
        );
    }

    #[test]
    fn a_name_from_another_layer_is_passed_on_rather_than_refused() {
        assert!(call("claim.verify", &json!({})).is_none());
        assert!(call("proc.quantize", &json!({})).is_none());
        assert!(call("asm.fits", &json!({})).is_some());
    }

    #[test]
    fn every_tool_this_layer_advertises_is_one_it_dispatches() {
        let listed = tools();
        let advertised: Vec<String> = listed
            .as_array()
            .expect("tools() returns an array")
            .iter()
            .map(|t| {
                t["name"]
                    .as_str()
                    .expect("every tool has a name")
                    .to_string()
            })
            .collect();
        assert_eq!(advertised.len(), 4, "{advertised:?}");
        for name in &advertised {
            assert!(
                call(name, &json!({})).is_some(),
                "{name} is advertised but not dispatched"
            );
        }
    }
}
