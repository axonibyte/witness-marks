//! Layer 4 on the wire: the process as a model, not as a set of defaults.
//!
//! # The class this layer exists for
//!
//! §09's class E, **unowned process input**: a value outside the model governs
//! its mechanics and nothing in the model mentions it. Fifteen logged
//! incidents, the second-largest class with a built layer. Its sharpest pair
//! is here: a 4.5-layer wall becomes 4 layers and loses 30% of a clamp force,
//! and a firmware limit nobody set silently governed a retraction.
//!
//! # Why every field is refusable
//!
//! `wm-process` makes every declared field an `Option`, and asking for an
//! undeclared one REFUSES by name -- "quantize needs layer_h, which this
//! process does not declare; refusing rather than assuming one". Defaults
//! would put the assumption back one layer down, where it is harder to see.
//! That refusal is this layer's most valuable answer, so it is passed through
//! verbatim rather than flattened.
//!
//! # What is here and what is not
//!
//! The tools whose inputs are FIGURES are wired. The tools whose inputs are a
//! MESH -- `proc.orient`, `proc.features`, `proc.export`, `proc.slice` -- are
//! not, and are not faked: each needs a parser for a provider payload it has
//! never been shown, which is a different job from wiring a calculator that
//! already exists. `proc.support` is here because `wm_process::support` takes
//! regions rather than a mesh; naming the regions is still the caller's.

use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::RefCell;
use wm_envelope::ProvenanceKind;
use wm_process::support::{self as sup, Region};
use wm_process::{Declared, Firmware, Missing, Process};

use crate::claims::{ok, refused, tool};

/// Where a declared number came from. Named once: the list appears in every
/// field of every declaring tool, and the per-tool byte cap counts each copy.
const PROVENANCE: [&str; 4] = ["measured", "literature", "derived", "assumed"];

thread_local! {
    /// The declared process for this session.
    ///
    /// DECLARED, NOT DEFAULTED. A fresh session has an EMPTY process, so the
    /// first `proc.quantize` refuses by naming what it wanted rather than
    /// quantizing against somebody's idea of a common layer height. §06's
    /// whole staleness example starts with a `proc.declare` for that reason.
    static PROCESS: RefCell<Process> = RefCell::new(Process::new());
}

fn kind_of(name: Option<&str>) -> Result<ProvenanceKind, String> {
    match name {
        // ABSENT MEANS ASSUMED, the weakest, on purpose: a caller who does not
        // say where a number came from is not given the benefit of the doubt.
        None | Some("assumed") => Ok(ProvenanceKind::Assumed),
        Some("measured") => Ok(ProvenanceKind::Measured),
        Some("literature") => Ok(ProvenanceKind::Literature),
        Some("derived") => Ok(ProvenanceKind::Derived),
        Some(other) => Err(format!(
            "the provenance {other:?} is not one of measured, literature, \
             derived or assumed"
        )),
    }
}

fn kind_name(k: ProvenanceKind) -> &'static str {
    match k {
        ProvenanceKind::Measured => "measured",
        ProvenanceKind::Literature => "literature",
        ProvenanceKind::Derived => "derived",
        ProvenanceKind::Assumed => "assumed",
    }
}

#[derive(Deserialize)]
struct WireNum {
    value: f64,
    provenance: Option<String>,
    #[serde(default)]
    source: String,
}

#[derive(Deserialize)]
struct WireText {
    value: String,
    provenance: Option<String>,
    #[serde(default)]
    source: String,
}

#[derive(Deserialize)]
struct WireBed {
    value: [f64; 3],
    provenance: Option<String>,
    #[serde(default)]
    source: String,
}

#[derive(Default, Deserialize)]
struct WireFirmware {
    max_extrude_only_accel: Option<WireNum>,
    max_accel: Option<WireNum>,
    max_velocity: Option<WireNum>,
}

#[derive(Default, Deserialize)]
struct WireProcess {
    material: Option<WireText>,
    e_mpa: Option<WireNum>,
    yield_mpa: Option<WireNum>,
    layer_h: Option<WireNum>,
    nozzle: Option<WireNum>,
    extrusion_width: Option<WireNum>,
    bed: Option<WireBed>,
    #[serde(default)]
    firmware: WireFirmware,
}

fn num(w: WireNum) -> Result<Declared<f64>, String> {
    Ok(Declared::new(
        w.value,
        kind_of(w.provenance.as_deref())?,
        w.source,
    ))
}

/// What a declared process is standing on, field by field.
fn declared_view(p: &Process) -> Value {
    let one = |d: &Option<Declared<f64>>| match d {
        None => Value::Null,
        Some(d) => json!({"value": d.value, "provenance": kind_name(d.kind), "source": d.source}),
    };
    json!({
        "material": p.material.as_ref().map(|d| json!(
            {"value": d.value, "provenance": kind_name(d.kind), "source": d.source})),
        "e_mpa": one(&p.e_mpa),
        "yield_mpa": one(&p.yield_mpa),
        "layer_h": one(&p.layer_h),
        "nozzle": one(&p.nozzle),
        "extrusion_width": one(&p.extrusion_width),
        "bed": p.bed.as_ref().map(|d| json!(
            {"value": d.value, "provenance": kind_name(d.kind), "source": d.source})),
        "firmware": {
            "max_extrude_only_accel": one(&p.firmware.max_extrude_only_accel),
            "max_accel": one(&p.firmware.max_accel),
            "max_velocity": one(&p.firmware.max_velocity),
        },
    })
}

fn declared_field(v: &Value) -> Value {
    v.clone()
}

/// A `Missing` reaches the caller as its own sentence. It names the field AND
/// who wanted it, which is the half that says what to do next.
fn missed(m: Missing) -> Value {
    refused(m.to_string())
}

pub fn tools() -> Value {
    json!([
        tool("proc.declare",
             "Declare the process a model is built by. Replaces the session's process; an undeclared field is REFUSED when something needs it, never defaulted. e_mpa and yield_mpa are MEGApascals (near 2 means GPa, wrong by a thousand). Lengths mm; bed [x, y, usable z]; firmware mm/s^2 and mm/s. extrusion_width is NOT the nozzle: a 0.4 nozzle lays 0.42-0.48 and the critical angle reads the width. max_extrude_only_accel is the input nobody owns.",
             json!({"type":"object","properties":{
                 "material": text_schema(),
                 "e_mpa": num_schema(), "yield_mpa": num_schema(),
                 "layer_h": num_schema(), "nozzle": num_schema(),
                 "extrusion_width": num_schema(),
                 "bed": {"type":"object","required":["value"],"properties":{
                     "value":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3},
                     "provenance":{"enum":PROVENANCE},
                     "source":{"type":"string"}}},
                 "firmware": {"type":"object","properties":{
                     "max_extrude_only_accel": num_schema(),
                     "max_accel": num_schema(), "max_velocity": num_schema()}}}})),
        tool("proc.declared",
             "What the session's process currently declares, field by field, with each value's provenance and source. Declares nothing itself.",
             json!({"type":"object","properties":{}})),
        tool("proc.quantize",
             "Round a dimension to whole layers and say what it cost: the layer count, the built thickness, the error, and the error CUBED as it reaches a bending stiffness. A 4.5-layer wall becomes 4 and loses about 30% of its clamp.",
             json!({"type":"object","required":["nominal_mm"],"properties":{
                 "nominal_mm":{"type":"number"},
                 "mode":{"enum":["nearest","floor"],
                         "description":"floor is what a slicer does to a wall it cannot overfill. Absent means nearest."}}})),
        tool("proc.firmware",
             "What speed the machine will actually reach for a commanded one, over a given distance, and which limit governed it. A retraction commanded above what acceleration allows is decorative.",
             json!({"type":"object","required":["commanded_mm_s","distance_mm"],
                    "properties":{"commanded_mm_s":{"type":"number"},"distance_mm":{"type":"number"}}})),
        tool("proc.fits_bed",
             "Whether a part of this size fits the declared bed, by how much it misses on each axis, and the rotation that would save it.",
             json!({"type":"object","required":["size_mm"],"properties":{
                 "size_mm":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3}}})),
        tool("proc.support",
             "Judge unsupported regions against the declared process: which bridge, which need support, the total area, and the layer offset the criterion ran at so the answer can be reproduced. Regions are the caller's to name; this does not read a mesh.",
             json!({"type":"object","required":["regions","max_bridge_mm"],"properties":{
                 "regions":{"type":"array","minItems":1,"items":{"type":"object",
                     "required":["z_mm","area_mm2","span_mm","anchors"],
                     "properties":{"z_mm":{"type":"number"},"area_mm2":{"type":"number"},
                                   "span_mm":{"type":"number"},
                                   "anchors":{"type":"integer","description":"sides sitting on solid material below. A bridge needs two; one anchor is a cantilever."}}}},
                 "max_bridge_mm":{"type":"number"}}})),
    ])
}

/// One declared number.
///
/// NO PER-FIELD PROSE. This shape repeats nine times in `proc.declare`, so a
/// sentence here costs nine sentences on the wire -- and the budget's
/// per-tool cap caught exactly that: the tool measured 3902 bytes against a
/// 2500 cap, with the repetition most of the excess. The guidance that has
/// to survive lives once, in the tool's own description.
fn num_schema() -> Value {
    json!({"type":"object","required":["value"],"properties":{
        "value":{"type":"number"},
        "provenance":{"enum":["measured","literature","derived","assumed"]},
        "source":{"type":"string"}}})
}

fn text_schema() -> Value {
    json!({"type":"object","required":["value"],"properties":{
        "value":{"type":"string"},
        "provenance":{"enum":PROVENANCE},
        "source":{"type":"string"}}})
}

/// Dispatch one Layer 4 call; `None` for a name this layer does not own.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, (i64, String)>> {
    Some(match name {
        "proc.declare" => declare(args),
        "proc.declared" => Ok(ok(PROCESS.with(|p| declared_view(&p.borrow())))),
        "proc.quantize" => quantize(args),
        "proc.firmware" => firmware(args),
        "proc.fits_bed" => fits_bed(args),
        "proc.support" => support(args),
        _ => return None,
    })
}

fn declare(args: &Value) -> Result<Value, (i64, String)> {
    let w: WireProcess =
        serde_json::from_value(args.clone()).map_err(|e| (-32602i64, e.to_string()))?;
    let mut p = Process::new();
    // A BAD PROVENANCE REFUSES THE WHOLE DECLARATION rather than taking the
    // fields it understood. A half-applied process is one nobody declared and
    // every later refusal would name the wrong absence.
    macro_rules! set {
        ($dst:expr, $src:expr) => {
            if let Some(w) = $src {
                match num(w) {
                    Ok(d) => $dst = Some(d),
                    Err(why) => return Ok(refused(why)),
                }
            }
        };
    }
    set!(p.e_mpa, w.e_mpa);
    set!(p.yield_mpa, w.yield_mpa);
    set!(p.layer_h, w.layer_h);
    set!(p.nozzle, w.nozzle);
    set!(p.extrusion_width, w.extrusion_width);
    let mut fw = Firmware::default();
    set!(fw.max_extrude_only_accel, w.firmware.max_extrude_only_accel);
    set!(fw.max_accel, w.firmware.max_accel);
    set!(fw.max_velocity, w.firmware.max_velocity);
    p.firmware = fw;
    if let Some(m) = w.material {
        match kind_of(m.provenance.as_deref()) {
            Ok(k) => p.material = Some(Declared::new(m.value, k, m.source)),
            Err(why) => return Ok(refused(why)),
        }
    }
    if let Some(b) = w.bed {
        match kind_of(b.provenance.as_deref()) {
            Ok(k) => p.bed = Some(Declared::new(b.value, k, b.source)),
            Err(why) => return Ok(refused(why)),
        }
    }
    let view = declared_view(&p);
    PROCESS.with(|cell| *cell.borrow_mut() = p);
    Ok(ok(declared_field(&view)))
}

fn quantize(args: &Value) -> Result<Value, (i64, String)> {
    let nominal = args
        .get("nominal_mm")
        .and_then(Value::as_f64)
        .ok_or((-32602i64, "nominal_mm is required".to_string()))?;
    let floor = match args.get("mode").and_then(Value::as_str) {
        None | Some("nearest") => false,
        Some("floor") => true,
        Some(other) => {
            return Ok(refused(format!(
                "the mode {other:?} is not one this layer knows; it is \
                 \"nearest\" or \"floor\""
            )))
        }
    };
    PROCESS.with(|p| {
        let p = p.borrow();
        let r = if floor {
            wm_process::quantize_floor(&p, nominal)
        } else {
            wm_process::quantize(&p, nominal)
        };
        match r {
            Err(m) => Ok(missed(m)),
            Ok(q) => Ok(ok(json!({
                "nominal_mm": q.nominal,
                "layers": q.layers,
                "actual_mm": q.actual,
                "error_mm": q.error,
                "stiffness_error": q.stiffness_error,
                "is_exact": q.is_exact(),
            }))),
        }
    })
}

fn firmware(args: &Value) -> Result<Value, (i64, String)> {
    let commanded = args
        .get("commanded_mm_s")
        .and_then(Value::as_f64)
        .ok_or((-32602i64, "commanded_mm_s is required".to_string()))?;
    let distance = args
        .get("distance_mm")
        .and_then(Value::as_f64)
        .ok_or((-32602i64, "distance_mm is required".to_string()))?;
    PROCESS.with(
        |p| match wm_process::reachable_retract_speed(&p.borrow(), commanded, distance) {
            Err(m) => Ok(missed(m)),
            Ok(r) => Ok(ok(json!({
                "commanded_mm_s": r.commanded,
                "achieved_mm_s": r.achieved,
                "governed_by": r.governed_by,
                "fraction": r.fraction,
                "was_capped": r.was_capped(),
            }))),
        },
    )
}

fn fits_bed(args: &Value) -> Result<Value, (i64, String)> {
    let size: [f64; 3] = serde_json::from_value(
        args.get("size_mm")
            .cloned()
            .ok_or((-32602i64, "size_mm is required".to_string()))?,
    )
    .map_err(|e| (-32602i64, format!("size_mm: {e}")))?;
    PROCESS.with(|p| match wm_process::fits_bed(&p.borrow(), size) {
        Err(m) => Ok(missed(m)),
        Ok(f) => Ok(ok(json!({
            "fits_as_is": f.fits_as_is,
            "suggested_rotation_deg": f.suggested_rotation_deg,
            "over_by_mm": f.over_by_mm,
        }))),
    })
}

#[derive(Deserialize)]
struct WireRegion {
    z_mm: f64,
    area_mm2: f64,
    span_mm: f64,
    anchors: usize,
}

fn support(args: &Value) -> Result<Value, (i64, String)> {
    let wire: Vec<WireRegion> = serde_json::from_value(
        args.get("regions")
            .cloned()
            .ok_or((-32602i64, "regions is required".to_string()))?,
    )
    .map_err(|e| (-32602i64, format!("regions: {e}")))?;
    let max_bridge = args
        .get("max_bridge_mm")
        .and_then(Value::as_f64)
        .ok_or((-32602i64, "max_bridge_mm is required".to_string()))?;
    let regions: Vec<Region> = wire
        .into_iter()
        .map(|r| Region {
            z_mm: r.z_mm,
            area_mm2: r.area_mm2,
            span_mm: r.span_mm,
            anchors: r.anchors,
        })
        .collect();
    PROCESS.with(|p| match sup::support(&p.borrow(), &regions, max_bridge) {
        Err(m) => Ok(missed(m)),
        Ok(s) => Ok(ok(json!({
            "area_mm2": s.area_mm2,
            "offset_mm": s.offset_mm,
            // The angle carries its convention in the field name, because
            // "45 degrees" means two different walls depending on which way
            // it is measured from.
            "theta_from_horizontal_deg": s.theta.0,
            "needs": s.needs.iter().map(|(r, v)| json!({
                "z_mm": r.z_mm, "area_mm2": r.area_mm2, "span_mm": r.span_mm,
                "anchors": r.anchors, "verdict": format!("{v:?}")})).collect::<Vec<_>>(),
            "bridges": s.bridges.iter().map(|r| json!({
                "z_mm": r.z_mm, "area_mm2": r.area_mm2, "span_mm": r.span_mm,
                "anchors": r.anchors})).collect::<Vec<_>>(),
        }))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each arm starts from an EMPTY process, because the session's one is a
    /// thread-local and an arm that inherited another's declaration would
    /// pass or fail on whichever ran first.
    fn fresh() {
        PROCESS.with(|p| *p.borrow_mut() = Process::new());
    }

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

    fn declare_petg() {
        call_ok(
            "proc.declare",
            json!({"layer_h": {"value": 0.2, "provenance": "measured", "source": "slicer"},
                   "e_mpa": {"value": 2000.0, "provenance": "literature", "source": "TDS"},
                   "bed": {"value": [220.0, 220.0, 250.0], "provenance": "measured", "source": "printer"},
                   "firmware": {"max_extrude_only_accel":
                       {"value": 399.0, "provenance": "measured", "source": "klipper"}}}),
        );
    }

    /// CLASS E, THE WHOLE REASON THIS LAYER EXISTS: a value outside the model
    /// governs its mechanics and nothing in the model mentions it. An
    /// UNDECLARED process refuses by name rather than quantizing against
    /// somebody's idea of a common layer height.
    #[test]
    fn an_undeclared_process_refuses_and_names_what_it_wanted() {
        fresh();
        let e = call_refused("proc.quantize", json!({"nominal_mm": 0.9}));
        assert!(e.contains("layer_h"), "names the field: {e}");
        assert!(e.contains("quantize"), "names who wanted it: {e}");
        assert!(
            e.contains("refusing rather than assuming"),
            "says why, not just that: {e}"
        );
    }

    /// §05's own figure: 4.5 layers becomes 4, and a bending stiffness loses
    /// about 30% of itself. The cubed term is the point -- the thickness
    /// error looks small and the stiffness error does not.
    #[test]
    fn the_logged_incident_reproduces_with_its_cubed_cost() {
        fresh();
        declare_petg();
        let v = call_ok("proc.quantize", json!({"nominal_mm": 0.9}));
        assert_eq!(v["layers"], 4);
        assert!((v["actual_mm"].as_f64().expect("a number") - 0.8).abs() < 1e-9);
        let cubed = v["stiffness_error"].as_f64().expect("a number");
        assert!(
            (-0.30..-0.29).contains(&cubed),
            "about 30% of the clamp, cubed: {cubed}"
        );
        assert_eq!(v["is_exact"], false);
    }

    /// TIES GO DOWN, AND THE TWO MODES AGREE *HERE* FOR A REASON. 0.9 over
    /// 0.2 is exactly 4.5, and `f64::round` would make that 5 -- reporting
    /// NO loss for the very incident that produced the rule. So nearest
    /// floors a tie, and at this input it matches floor exactly.
    ///
    /// That agreement is also why this arm cannot stand alone: it passes
    /// whether or not the mode ever reaches the calculator. The second half
    /// uses a non-tie, where the two must differ.
    #[test]
    fn a_tie_rounds_down_and_the_mode_still_reaches_the_calculator() {
        fresh();
        declare_petg();

        // The tie: both modes answer 4, and that is the documented rule.
        let nearest = call_ok("proc.quantize", json!({"nominal_mm": 0.9}));
        let floor = call_ok("proc.quantize", json!({"nominal_mm": 0.9, "mode": "floor"}));
        assert_eq!(nearest["layers"], 4, "a tie must not round up");
        assert_eq!(floor["layers"], 4);

        // NOT a tie: 0.95 over 0.2 is 4.75. Nearest rounds to 5; floor stays
        // at 4. If the mode never arrived, both would answer the same and
        // this is the arm that would notice.
        let nearest = call_ok("proc.quantize", json!({"nominal_mm": 0.95}));
        let floor = call_ok(
            "proc.quantize",
            json!({"nominal_mm": 0.95, "mode": "floor"}),
        );
        assert_eq!(nearest["layers"], 5, "4.75 rounds up");
        assert_eq!(floor["layers"], 4, "floor never rounds up");
        assert_ne!(
            nearest["layers"], floor["layers"],
            "the modes must be able to disagree, or neither is being read"
        );
    }

    #[test]
    fn an_unknown_mode_is_refused_and_names_the_two_that_exist() {
        fresh();
        declare_petg();
        let e = call_refused(
            "proc.quantize",
            json!({"nominal_mm": 0.9, "mode": "ceiling"}),
        );
        assert!(e.contains("ceiling"), "{e}");
        assert!(e.contains("nearest") && e.contains("floor"), "{e}");
    }

    /// THE INPUT NOBODY OWNS. A retraction commanded above what acceleration
    /// allows is decorative, and no part of the model mentions the limit.
    #[test]
    fn a_commanded_speed_reports_what_the_machine_will_actually_reach() {
        fresh();
        declare_petg();
        let v = call_ok(
            "proc.firmware",
            json!({"commanded_mm_s": 40.0, "distance_mm": 1.0}),
        );
        let achieved = v["achieved_mm_s"].as_f64().expect("a number");
        assert!(achieved < 40.0, "it cannot reach the command: {v}");
        assert_eq!(v["was_capped"], true);
        assert!(
            v["governed_by"]
                .as_str()
                .expect("a governing limit")
                .contains("max_extrude_only_accel"),
            "it must name WHICH limit governed: {v}"
        );
    }

    #[test]
    fn a_part_too_big_for_the_bed_says_by_how_much_and_on_which_axis() {
        fresh();
        declare_petg();
        let fits = call_ok("proc.fits_bed", json!({"size_mm": [210.0, 215.0, 100.0]}));
        assert_eq!(fits["fits_as_is"], true);

        let over = call_ok("proc.fits_bed", json!({"size_mm": [240.0, 100.0, 100.0]}));
        assert_eq!(over["fits_as_is"], false);
        let by = over["over_by_mm"].as_array().expect("an axis triple");
        assert!(
            (by[0].as_f64().expect("a number") - 20.0).abs() < 1e-9,
            "20 mm over on x: {over}"
        );
    }

    /// ABSENT PROVENANCE MEANS ASSUMED, the weakest. A caller who does not
    /// say where a number came from is not given the benefit of the doubt.
    #[test]
    fn a_number_with_no_provenance_is_assumed_rather_than_trusted() {
        fresh();
        call_ok("proc.declare", json!({"layer_h": {"value": 0.2}}));
        let v = call_ok("proc.declared", json!({}));
        assert_eq!(v["layer_h"]["provenance"], "assumed");

        fresh();
        call_ok(
            "proc.declare",
            json!({"layer_h": {"value": 0.2, "provenance": "measured", "source": "calipers"}}),
        );
        let v = call_ok("proc.declared", json!({}));
        assert_eq!(v["layer_h"]["provenance"], "measured");
        assert_eq!(v["layer_h"]["source"], "calipers");
    }

    /// A BAD PROVENANCE REFUSES THE WHOLE DECLARATION. Taking the fields it
    /// understood would leave a process nobody declared, and every later
    /// refusal would then name the wrong absence.
    #[test]
    fn a_bad_provenance_refuses_the_declaration_rather_than_half_applying_it() {
        fresh();
        call_ok("proc.declare", json!({"layer_h": {"value": 0.3}}));
        let e = call_refused(
            "proc.declare",
            json!({"layer_h": {"value": 0.2}, "nozzle": {"value": 0.4, "provenance": "vibes"}}),
        );
        assert!(e.contains("vibes"), "{e}");

        // AND NOTHING MOVED. The earlier declaration still stands.
        let v = call_ok("proc.declared", json!({}));
        assert!(
            (v["layer_h"]["value"].as_f64().expect("a number") - 0.3).abs() < 1e-9,
            "a refused declaration must change nothing: {v}"
        );
    }

    #[test]
    fn a_name_from_another_layer_is_passed_on_rather_than_refused() {
        assert!(call("claim.verify", &json!({})).is_none());
        assert!(call("mech.beam", &json!({})).is_none());
        assert!(call("proc.quantize", &json!({})).is_some());
    }

    /// EVERY ADVERTISED TOOL DISPATCHES. A tool in `tools/list` that `call`
    /// does not know is a promise the server breaks on use.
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
        assert_eq!(advertised.len(), 6, "{advertised:?}");
        for name in &advertised {
            assert!(
                call(name, &json!({})).is_some(),
                "{name} is advertised but not dispatched"
            );
        }
    }
}
