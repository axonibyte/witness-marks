//! Layer 3 on the wire: §05's five closed-form mechanics tools.
//!
//! # Why this layer needs no provider
//!
//! Every other layer asks the hypervisor of geometry a question. This one does
//! not: a beam's stiffness is arithmetic over four numbers, and `wm-mech`
//! depends on nothing but `std`. So these tools answer with OpenSCAD absent,
//! the provider unstarted and the model unreadable -- which also makes them
//! the layer whose refusals are purely about the caller's own figures.
//!
//! # Why the layer exists at all
//!
//! §03's survey of five CAD MCP servers found mechanics **absent** from every
//! one: "beam" and "stress" appear only as prose in one `reference.py`, whose
//! own advice is to go and use the BASF cantilever formulas by hand, and
//! "spring" and "torque" have no hits anywhere. This is the one layer with no
//! prior art to wrap.
//!
//! # The refusals are the product here
//!
//! A caller who hands a modulus in GPa where MPa is wanted gets an answer
//! 1000x wrong and nothing says so. `wm-mech` refuses a non-positive geometry,
//! a friction coefficient outside its physical range, a chain with no links.
//! Those refusals are preserved verbatim rather than flattened into one
//! message, because the sentence that names WHICH figure is wrong is the whole
//! value of the call.

use serde::Deserialize;
use serde_json::{json, Value};
use wm_mech::{Beam, End, Interface, Link, PressFit, Screw};

use crate::claims::{ok, refused, tool};

/// How a beam is held, which is the 300% error in §05's own words: a
/// fixed-guided leaf is FOUR times the stiffness of a cantilever and the two
/// look alike in every drawing.
fn end_of(kind: &str) -> Result<End, String> {
    match kind {
        "cantilever" => Ok(End::Cantilever),
        "fixed_guided" => Ok(End::FixedGuided),
        other => Err(format!(
            "the beam kind {other:?} is not one this layer knows; it is \
             \"cantilever\" (fixed one end, free to rotate at the load) or \
             \"fixed_guided\" (fixed one end, held against rotation at the \
             other, which is what a leaf between two rigid bodies is and is \
             four times as stiff)"
        )),
    }
}

#[derive(Deserialize)]
struct WireBeam {
    kind: String,
    e_mpa: f64,
    l_mm: f64,
    w_mm: f64,
    t_mm: f64,
    deflection_mm: f64,
    yield_mpa: Option<f64>,
}

#[derive(Deserialize)]
struct WireScrew {
    lead_mm: f64,
    r_mm: f64,
    mu: f64,
    load_n: f64,
}

#[derive(Deserialize)]
struct WireInterface {
    name: String,
    r_mm: f64,
    mu: f64,
    normal_n: f64,
}

#[derive(Deserialize)]
struct WirePress {
    interference_mm: f64,
    diameter_mm: f64,
    hub_outer_mm: f64,
    length_mm: f64,
    e_mpa: f64,
    mu: f64,
}

#[derive(Deserialize)]
struct WireLink {
    name: String,
    nominal_mm: f64,
    tolerance_mm: f64,
    lever: f64,
}

pub fn tools() -> Value {
    json!([
        tool("mech.beam",
             "Stiffness, force, stress and yield margin for a rectangular beam in bending. The kind is load-bearing: a fixed_guided leaf is FOUR times a cantilever's stiffness and the two look identical in a drawing.",
             json!({"type":"object","required":["kind","e_mpa","l_mm","w_mm","t_mm","deflection_mm"],
                    "properties":{
                        "kind":{"enum":["cantilever","fixed_guided"]},
                        "e_mpa":{"type":"number","description":"Young's modulus in MEGApascals. PETG is about 2000; a value near 2 is GPa and will be wrong by a thousand."},
                        "l_mm":{"type":"number"},"w_mm":{"type":"number"},
                        "t_mm":{"type":"number","description":"thickness in the bending direction. Stiffness goes as its CUBE."},
                        "deflection_mm":{"type":"number"},
                        "yield_mpa":{"type":"number","description":"omit and no margin is reported; a margin against an unstated yield would be invented."}}})),
        tool("mech.screw",
             "Raising and lowering torque for a thread under load, whether it is self-locking, and by what margin. A thread that self-locks only just is a thread that backs out warm.",
             json!({"type":"object","required":["lead_mm","r_mm","mu","load_n"],
                    "properties":{"lead_mm":{"type":"number","description":"axial travel per turn -- pitch times starts, NOT pitch, on a multi-start thread."},
                                  "r_mm":{"type":"number","description":"mean thread radius."},
                                  "mu":{"type":"number"},"load_n":{"type":"number"}}})),
        tool("mech.friction_chain",
             "Which interface in a friction chain slips first, and every interface's margin. The answer is the weakest link, which is rarely the one with the smallest radius.",
             json!({"type":"object","required":["chain"],
                    "properties":{"chain":{"type":"array","minItems":1,"items":{"type":"object",
                        "required":["name","r_mm","mu","normal_n"],
                        "properties":{"name":{"type":"string"},"r_mm":{"type":"number"},"mu":{"type":"number"},"normal_n":{"type":"number"}}}}}})),
        tool("mech.press",
             "Interface pressure, insertion force and torque capacity for a press fit. Interference is on the DIAMETER.",
             json!({"type":"object","required":["interference_mm","diameter_mm","hub_outer_mm","length_mm","e_mpa","mu"],
                    "properties":{"interference_mm":{"type":"number","description":"diametral interference, not radial. A slot pressed on two walls is a different geometry -- see the refusal."},
                                  "diameter_mm":{"type":"number"},"hub_outer_mm":{"type":"number"},
                                  "length_mm":{"type":"number"},"e_mpa":{"type":"number"},"mu":{"type":"number"}}})),
        tool("mech.tolerance_chain",
             "Worst-case and RSS stack of a tolerance chain, which link dominates and its share, and whether a clearance fit can hold at all against a stated working deflection.",
             json!({"type":"object","required":["links","working_deflection_mm"],
                    "properties":{"links":{"type":"array","minItems":1,"items":{"type":"object",
                        "required":["name","nominal_mm","tolerance_mm","lever"],
                        "properties":{"name":{"type":"string"},"nominal_mm":{"type":"number"},
                                      "tolerance_mm":{"type":"number"},
                                      "lever":{"type":"number","description":"mechanical advantage from this link to the working point. A 3.54x lever turns 0.15 mm of slack into 0.53 mm there."}}}},
                        "working_deflection_mm":{"type":"number"}}})),
    ])
}

/// Deserialize one argument object, naming the field that was wrong.
fn arg<T: for<'de> Deserialize<'de>>(args: &Value, key: &str) -> Result<T, (i64, String)> {
    let v = args
        .get(key)
        .cloned()
        .ok_or_else(|| (-32602i64, format!("{key} is required")))?;
    serde_json::from_value(v).map_err(|e| (-32602i64, format!("{key}: {e}")))
}

/// Dispatch one Layer 3 call. Returns `None` for a name this layer does not own,
/// so the server can try the next layer rather than refusing on its behalf.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, (i64, String)>> {
    Some(match name {
        "mech.beam" => beam(args),
        "mech.screw" => screw(args),
        "mech.friction_chain" => friction_chain(args),
        "mech.press" => press(args),
        "mech.tolerance_chain" => tolerance_chain(args),
        _ => return None,
    })
}

fn beam(args: &Value) -> Result<Value, (i64, String)> {
    let w: WireBeam =
        serde_json::from_value(args.clone()).map_err(|e| (-32602i64, e.to_string()))?;
    let end = match end_of(&w.kind) {
        Ok(e) => e,
        Err(why) => return Ok(refused(why)),
    };
    let b = Beam {
        e_mpa: w.e_mpa,
        l_mm: w.l_mm,
        w_mm: w.w_mm,
        t_mm: w.t_mm,
        end,
    };
    let r = match b.at(w.deflection_mm) {
        Ok(r) => r,
        Err(why) => return Ok(refused(why)),
    };
    // The margin is reported ONLY when a yield was given. A margin against an
    // unstated yield is a number with no referent, and §09's class B is
    // exactly the plausible figure from nothing.
    let margin = match w.yield_mpa {
        None => Value::Null,
        Some(y) => match b.yield_margin(w.deflection_mm, y) {
            Ok(m) => json!(m),
            Err(why) => return Ok(refused(why)),
        },
    };
    Ok(ok(json!({
        "stiffness_n_per_mm": r.stiffness,
        "force_n": r.force,
        "stress_mpa": r.stress_mpa,
        "yield_margin": margin,
        "kind": w.kind,
    })))
}

fn screw(args: &Value) -> Result<Value, (i64, String)> {
    let w: WireScrew =
        serde_json::from_value(args.clone()).map_err(|e| (-32602i64, e.to_string()))?;
    let s = Screw {
        lead_mm: w.lead_mm,
        r_mm: w.r_mm,
        mu: w.mu,
    };
    match s.under(w.load_n) {
        Err(why) => Ok(refused(why)),
        Ok(r) => Ok(ok(json!({
            "helix_deg": r.helix_deg,
            "torque_raise": r.torque_raise,
            "torque_lower": r.torque_lower,
            "self_locking": r.self_locking,
            "locking_margin": r.locking_margin,
        }))),
    }
}

fn friction_chain(args: &Value) -> Result<Value, (i64, String)> {
    let wire: Vec<WireInterface> = arg(args, "chain")?;
    let chain: Vec<Interface> = wire
        .into_iter()
        .map(|i| Interface {
            name: i.name,
            r_mm: i.r_mm,
            mu: i.mu,
            normal_n: i.normal_n,
        })
        .collect();
    match wm_mech::rank(&chain) {
        Err(why) => Ok(refused(why)),
        Ok(r) => Ok(ok(json!({
            "first_to_slip": r.first_to_slip,
            "weakest_capacity": r.weakest_capacity,
            "margins": r.margins.iter()
                .map(|(n, m)| json!({"interface": n, "margin": m}))
                .collect::<Vec<_>>(),
        }))),
    }
}

fn press(args: &Value) -> Result<Value, (i64, String)> {
    let w: WirePress =
        serde_json::from_value(args.clone()).map_err(|e| (-32602i64, e.to_string()))?;
    let p = PressFit {
        interference_mm: w.interference_mm,
        diameter_mm: w.diameter_mm,
        hub_outer_mm: w.hub_outer_mm,
        length_mm: w.length_mm,
        e_mpa: w.e_mpa,
        mu: w.mu,
    };
    match p.solve() {
        Err(why) => Ok(refused(why)),
        Ok(r) => Ok(ok(json!({
            "pressure_mpa": r.pressure_mpa,
            "axial_force_n": r.axial_force_n,
            "torque_capacity": r.torque_capacity,
        }))),
    }
}

fn tolerance_chain(args: &Value) -> Result<Value, (i64, String)> {
    let wire: Vec<WireLink> = arg(args, "links")?;
    let working: f64 = arg(args, "working_deflection_mm")?;
    let links: Vec<Link> = wire
        .into_iter()
        .map(|l| Link {
            name: l.name,
            nominal_mm: l.nominal_mm,
            tolerance_mm: l.tolerance_mm,
            lever: l.lever,
        })
        .collect();
    match wm_mech::stack(&links, working) {
        Err(why) => Ok(refused(why)),
        Ok(v) => Ok(ok(json!({
            "worst_case_mm": v.worst_case_mm,
            "rss_mm": v.rss_mm,
            "dominant": v.dominant,
            "dominant_share": v.dominant_share,
            "fraction_of_working": v.fraction_of_working,
            "clearance_fit_is_untenable": v.clearance_fit_is_untenable,
        }))),
    }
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
            .expect("the envelope carries this field")
            .to_string()
    }

    /// THE 300% ERROR, over the wire. §05 names it: a fixed-guided leaf is
    /// four times a cantilever's stiffness and the two are drawn alike. If
    /// the kind did not reach the calculator, both calls would answer the
    /// same number and nothing would say so.
    #[test]
    fn the_beam_kind_changes_the_answer_fourfold() {
        let common = |kind: &str| {
            json!({"kind": kind, "e_mpa": 2000.0, "l_mm": 8.9,
                   "w_mm": 10.0, "t_mm": 1.2, "deflection_mm": 0.4})
        };
        let c = call_ok("mech.beam", common("cantilever"));
        let g = call_ok("mech.beam", common("fixed_guided"));
        let (ck, gk) = (
            c["stiffness_n_per_mm"]
                .as_f64()
                .expect("the envelope carries this field"),
            g["stiffness_n_per_mm"]
                .as_f64()
                .expect("the envelope carries this field"),
        );
        assert!(
            (gk / ck - 4.0).abs() < 1e-9,
            "fixed-guided is 4x: {ck} vs {gk}"
        );
        assert!(
            c["force_n"]
                .as_f64()
                .expect("the envelope carries this field")
                > 0.0
        );
    }

    /// A MARGIN AGAINST AN UNSTATED YIELD WOULD BE INVENTED. §09 class B is
    /// the plausible number from nothing; absent means null, never a default.
    #[test]
    fn no_yield_given_means_no_margin_rather_than_a_default_one() {
        let v = call_ok(
            "mech.beam",
            json!({"kind":"cantilever","e_mpa":2000.0,
            "l_mm":8.9,"w_mm":10.0,"t_mm":1.2,"deflection_mm":0.4}),
        );
        assert!(
            v["yield_margin"].is_null(),
            "a margin appeared from nowhere: {v}"
        );

        let w = call_ok(
            "mech.beam",
            json!({"kind":"cantilever","e_mpa":2000.0,
            "l_mm":8.9,"w_mm":10.0,"t_mm":1.2,"deflection_mm":0.4,"yield_mpa":50.0}),
        );
        assert!(
            w["yield_margin"].is_f64(),
            "a stated yield must produce one: {w}"
        );
    }

    #[test]
    fn an_unknown_beam_kind_is_refused_and_names_both_it_knows() {
        let e = call_refused(
            "mech.beam",
            json!({"kind":"simply_supported","e_mpa":2000.0,
            "l_mm":8.9,"w_mm":10.0,"t_mm":1.2,"deflection_mm":0.4}),
        );
        assert!(e.contains("simply_supported"), "{e}");
        assert!(
            e.contains("cantilever") && e.contains("fixed_guided"),
            "{e}"
        );
    }

    /// The crate's own refusals reach the caller intact. A flattened "bad
    /// input" would lose the only sentence that says WHICH figure is wrong.
    #[test]
    fn the_calculators_refusals_reach_the_caller_naming_the_figure() {
        let e = call_refused(
            "mech.beam",
            json!({"kind":"cantilever","e_mpa":2000.0,
            "l_mm":8.9,"w_mm":10.0,"t_mm":0.0,"deflection_mm":0.4}),
        );
        assert!(
            e.len() > 20,
            "a refusal must say more than that it refused: {e}"
        );

        let e = call_refused("mech.friction_chain", json!({"chain": []}));
        assert!(e.len() > 20, "{e}");
    }

    #[test]
    fn a_screw_says_whether_it_self_locks_and_by_how_much() {
        let v = call_ok(
            "mech.screw",
            json!({"lead_mm":0.7,"r_mm":2.48,"mu":0.2,"load_n":50.0}),
        );
        assert!(v["self_locking"].is_boolean());
        assert!(
            v["torque_raise"]
                .as_f64()
                .expect("the envelope carries this field")
                > v["torque_lower"]
                    .as_f64()
                    .expect("the envelope carries this field")
        );
        assert!(
            v["helix_deg"]
                .as_f64()
                .expect("the envelope carries this field")
                > 0.0
        );
    }

    #[test]
    fn a_friction_chain_names_which_interface_slips_first() {
        let v = call_ok(
            "mech.friction_chain",
            json!({"chain":[
            {"name":"hub","r_mm":6.0,"mu":0.3,"normal_n":40.0},
            {"name":"flange","r_mm":12.0,"mu":0.15,"normal_n":8.0}]}),
        );
        assert_eq!(
            v["first_to_slip"], "flange",
            "the weakest link, not the smallest radius: {v}"
        );
        assert_eq!(
            v["margins"]
                .as_array()
                .expect("the envelope carries this field")
                .len(),
            2
        );
    }

    #[test]
    fn a_tolerance_chain_names_its_dominant_link() {
        let v = call_ok(
            "mech.tolerance_chain",
            json!({
            "links":[{"name":"slot","nominal_mm":3.0,"tolerance_mm":0.15,"lever":3.54},
                     {"name":"boss","nominal_mm":5.0,"tolerance_mm":0.05,"lever":1.0}],
            "working_deflection_mm": 0.8}),
        );
        assert_eq!(v["dominant"], "slot", "a 3.54x lever dominates: {v}");
        assert!(
            v["worst_case_mm"]
                .as_f64()
                .expect("the envelope carries this field")
                > v["rss_mm"]
                    .as_f64()
                    .expect("the envelope carries this field")
        );
    }

    #[test]
    fn a_press_fit_answers_pressure_force_and_torque() {
        let v = call_ok(
            "mech.press",
            json!({"interference_mm":0.05,"diameter_mm":6.0,
            "hub_outer_mm":12.0,"length_mm":8.0,"e_mpa":2000.0,"mu":0.3}),
        );
        for k in ["pressure_mpa", "axial_force_n", "torque_capacity"] {
            assert!(
                v[k].as_f64().expect("the envelope carries this field") > 0.0,
                "{k} missing: {v}"
            );
        }
    }

    /// A NAME THIS LAYER DOES NOT OWN RETURNS None, not a refusal. Refusing
    /// on another layer's behalf would make the first layer in the chain the
    /// only one that can ever answer.
    #[test]
    fn a_name_from_another_layer_is_passed_on_rather_than_refused() {
        assert!(call("claim.verify", &json!({})).is_none());
        assert!(call("solid.measure", &json!({})).is_none());
        // CONTROL: a name this layer DOES own is taken.
        assert!(call("mech.beam", &json!({})).is_some());
    }

    /// EVERY ADVERTISED TOOL DISPATCHES. A tool in `tools/list` that `call`
    /// does not know is a promise the server breaks on use, and it is exactly
    /// the shape that cannot be caught by testing the tools one knows about.
    #[test]
    fn every_tool_this_layer_advertises_is_one_it_dispatches() {
        let advertised: Vec<String> = tools()
            .as_array()
            .expect("the envelope carries this field")
            .iter()
            .map(|t| {
                t["name"]
                    .as_str()
                    .expect("the envelope carries this field")
                    .to_string()
            })
            .collect();
        assert_eq!(
            advertised.len(),
            5,
            "§05 lists five Layer 3 tools: {advertised:?}"
        );
        for name in &advertised {
            assert!(
                call(name, &json!({})).is_some(),
                "{name} is advertised but not dispatched"
            );
        }
    }
}
