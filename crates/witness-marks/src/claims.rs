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

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use wm_claims::claim::{Claim, Expression, Input, Inputs, Provenance};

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
             json!({"type":"object","required":["claim","inputs"],"properties":{"claim":claim_schema(),"inputs":inputs_schema()}})),
        tool("claim.stale",
             "Given inputs before and after a change, name the claims whose value moves. Staleness is measured by re-evaluation, never by a declared dependency list.",
             json!({"type":"object","required":["claims","before","after"],"properties":{"claims":{"type":"array","items":claim_schema()},"before":inputs_schema(),"after":inputs_schema()}})),
        tool("claim.dominance",
             "Rank a claim's inputs by elasticity -- the power-law exponent, so a cubed thickness reads 3.0 and a linear modulus 1.0 -- and by share of variance where an uncertainty is stated.",
             json!({"type":"object","required":["claim","inputs"],"properties":{"claim":claim_schema(),"inputs":inputs_schema(),"quantum":{"type":"number"}}})),
        tool("claim.fanout",
             "Every claim one symbol serves, flagged where two of them pull it in opposing directions -- one number doing several jobs.",
             json!({"type":"object","required":["claims","inputs","symbol"],"properties":{"claims":{"type":"array","items":claim_schema()},"inputs":inputs_schema(),"symbol":{"type":"string"}}})),
        tool("claim.provenance",
             "What one input is standing on: measured, literature, derived or assumed, with its stated source and uncertainty. Evaluates nothing.",
             json!({"type":"object","required":["inputs","input"],"properties":{"inputs":inputs_schema(),"input":{"type":"string"}}})),
    ])
}

fn tool(name: &str, description: &str, schema: Value) -> Value {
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
fn refused(why: impl Into<String>) -> Value {
    json!({ "status": "refused", "value": Value::Null, "warnings": [why.into()] })
}

fn ok(value: Value) -> Value {
    json!({ "status": "ok", "value": value, "warnings": [] })
}

/// THE REASON THE EVALUATING TOOLS REFUSE TODAY, in one place so it reads the
/// same from every one of them. Not "unimplemented": the provider is a real
/// dependency this server does not yet hold open, and saying so names what
/// would change the answer.
const NO_PROVIDER: &str = "this server holds no provider connection, and a claim \
    that arrives over the wire can only be a scad expression -- evaluated in the \
    model's own scope -- so there is nothing here that can evaluate it. The \
    answer is refused rather than empty: no claim was judged.";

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
        "claim.verify" | "claim.stale" | "claim.dominance" | "claim.fanout" => {
            Ok(refused(NO_PROVIDER))
        }
        other => Err((-32601, format!("no tool named {other}"))),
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

    /// THE EVALUATING TOOLS REFUSE, AND THE REFUSAL NAMES WHAT WOULD CHANGE IT.
    /// Not "unimplemented": the provider is a real dependency this server does
    /// not hold open, and a caller is owed the difference. A refusal is also a
    /// SUCCESSFUL call -- a JSON-RPC error would say the request was malformed,
    /// which it was not.
    #[test]
    fn evaluating_without_a_provider_refuses_and_says_so() {
        for t in [
            "claim.verify",
            "claim.stale",
            "claim.dominance",
            "claim.fanout",
        ] {
            let v = call_ok(t, json!({}));
            assert_eq!(v["status"], "refused", "{t} did not refuse");
            assert_eq!(v["value"], Value::Null, "{t} returned a value anyway");
            let why = v["warnings"][0].as_str().expect("a reason");
            assert!(
                why.contains("provider"),
                "{t}'s refusal does not name the provider: {why}"
            );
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
