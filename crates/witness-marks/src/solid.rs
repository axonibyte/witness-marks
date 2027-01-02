//! Layer 1 on the wire: measure, where the provider is the instrument.
//!
//! # The class this serves
//!
//! §09's A, **bad number**: 24 incidents, the largest class. Every other layer
//! reasons over something; this one asks the kernel and reports what it said,
//! inside the §07 envelope -- status derived, subject hashed, provenance
//! naming the kernel somebody pinned. It is the first layer to put the FULL
//! envelope on the wire; the four before it used the two-field short form.
//!
//! # EVERY READER HERE WAS WRITTEN TO A REPLY SOMEBODY SAW
//!
//! This project's founding defect (wm-model/src/wire.rs, rook's F11) was a
//! parser written to a shape nobody had captured. So before a line of this
//! file existed, one real reply per mode was taken from the pinned provider
//! and kept under tests/fixtures/layer1/ with its provenance; the tests below
//! read those files and nothing hand-built. Three things the captures showed
//! that reading the provider's prose did not:
//!
//! * `is_manifold: true` arrives BESIDE `mesh_health.manifold: null` and a
//!   note that the CGAL check was not performed. Two fields, two meanings;
//!   collapsing them would report a manifoldness nobody checked.
//! * `components` is TRUNCATED: 3 of 22 came back with `components_omitted:
//!   19`. A body list that does not say it is a prefix is a lie by omission.
//! * `check(mode=interference)` returns ONE volume and ONE witness point. No
//!   `operand_volumes`, no `regions`, whatever §05's [evidence] badges say.
//!   The operand volumes are real and come from a second call to
//!   `measure(mode=parts)`; the regions do not exist and are reported null.
//!
//! # Eight of nine, and the ninth is not faked
//!
//! `solid.locate(h, module)` has no resolver: no provider reply names a
//! module -- the CSG dump is post-expansion and `features` describes geometry
//! -- so there is nothing to attribute a bbox to. Same discipline as
//! `asm.define` and `asm.dof`: a name in `tools/list` that answers by guessing
//! is worse than an absence.

use serde_json::{json, Map, Value};
use wm_csg::locate::At;
use wm_csg::wire::{at_from_probe, probed_points};
use wm_envelope::{Controls, Envelope, Provenance, Status, Subject};
use wm_model::regions::{Axis, Plane, Section};
use wm_model::wire::section_from;
use wm_provider::scope::Scope;
use wm_provider::{Expect, ToolAnswer};

use crate::claims::{model_of, provider_dir, refused, tool, with_provider};

// ---------------------------------------------------------------------------
// The envelope, filled from the pin and the clock rather than from guesses.
// ---------------------------------------------------------------------------

/// The kernel for provenance, read from PROVIDER.toml. "unknown kernel" when
/// the pin does not say, which is a true sentence where a guess would not be.
pub(crate) fn kernel_label() -> String {
    let path = format!("{}/PROVIDER.toml", provider_dir());
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| Expect::from_provider_toml(&t).ok())
        .map(|e| e.kernel_label())
        .unwrap_or_else(|| "unknown kernel".to_string())
}

/// UTC now as RFC 3339, from std alone. Howard Hinnant's civil-from-days.
pub(crate) fn timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Wrap one provider answer in the §07 envelope and serialize it.
///
/// `controls` is `Controls::default()` -- ran 0, bit 0 -- and that is stated
/// rather than hidden: the control models in `wm_provider::controls` are
/// driven by `measure_with_controls`, which takes SCAD text, and these tools
/// measure a FILE. Running them here is a follow-up; claiming them is not.
/// The model's bytes, for the envelope's `model_hash`.
///
/// THE HASH IS OF THE FILE, NOT OF ITS NAME. Every layer here hands the
/// envelope the model's PATH, and `Provenance::of` hashes whatever string it
/// is given -- so until 2026-12-31 every `model_hash` this server reported
/// was the SHA-256 of a path. A model edited in place kept its hash, which
/// is failure class C wearing provenance's clothes: a derived value,
/// invalidated by an edit, presented with the provenance that was meant to
/// catch exactly that. Measured against the pinned harness: the envelope
/// said 051b1e00..., the file's bytes hash to e5feeebb....
///
/// Refused rather than defaulted when the file cannot be read: a hash of
/// the path would be the old lie, and a model the provider just rendered
/// is a model that exists.
pub(crate) fn model_bytes(model: &str) -> Result<String, Value> {
    std::fs::read_to_string(model).map_err(|e| {
        refused(format!(
            "the model at {model} could not be read for its hash ({e}), so this \
             answer would carry no honest provenance"
        ))
    })
}

/// The envelope for a PROBE: a ray, a point, a pair's clearance. The answer
/// is about the model and carries no box of its own, so the extent rule --
/// which refuses an answer with no measured extent -- refused every one of
/// them on the wire, while every in-crate cell passed against the readers.
/// Found the day the envelope learned to say why (#63's reason line made the
/// refusal legible): solid.ray, gap_below, at, clearance and interference all
/// `refused: no measured extent`. The rest of the derivation stands: the
/// provider's errors fail it, an UNRESOLVED value or a false validate verdict
/// refuses it, its empty flag empties it, and each says so.
pub(crate) fn wrap_without_extent(
    answer: &ToolAnswer,
    value: Value,
    model: &str,
    params: &Value,
) -> Value {
    let source = match model_bytes(model) {
        Ok(s) => s,
        Err(refusal) => return refusal,
    };
    let o = answer.observed();
    let mut warnings = answer.diagnostics.warnings.clone();
    warnings.extend(answer.diagnostics.hints.iter().cloned());
    warnings.extend(answer.diagnostics.deprecated.iter().cloned());
    let status = if o.is_error || !o.errors.is_empty() {
        warnings.extend(o.errors.iter().map(|e| format!("error: {e}")));
        if o.errors.is_empty() {
            warnings.push("failed: the provider flagged the call itself as an error".into());
        }
        Status::Failed
    } else if o.unresolved {
        warnings.push("refused: the answer carries a value the model could not resolve (UNRESOLVED), so a number derived from it is not a measurement".into());
        Status::Refused
    } else if o.valid == Some(false) {
        warnings.push("refused: the provider's validate verdict is false".into());
        Status::Refused
    } else if o.empty {
        warnings.push(
            "empty: the provider's own empty flag is set; nothing was there to measure".into(),
        );
        Status::Empty
    } else {
        Status::Ok
    };
    let subject = answer.bbox().map(Subject::from_bbox);
    let env: Envelope<Value> = Envelope {
        value: if status == Status::Ok {
            Some(value)
        } else {
            None
        },
        status,
        subject,
        provenance: Provenance::of(&source, &params.to_string(), &kernel_label(), &timestamp()),
        controls: Controls::default(),
        warnings,
    };
    serde_json::to_value(env)
        .unwrap_or_else(|e| refused(format!("the envelope would not serialize: {e}")))
}

/// The envelope for a SECTION. Its bbox is two-dimensional, so the extent rule
/// read it as absent and refused every cut on the wire. The subject here is
/// the cut lifted into the model's frame: the in-plane box at the plane's
/// coordinate, zero thick along the axis -- which is the truth of a cut and
/// not a degenerate measurement.
pub(crate) fn wrap_section(
    answer: &ToolAnswer,
    value: Value,
    model: &str,
    params: &Value,
    plane: &Plane,
) -> Value {
    let mut out = wrap_without_extent(answer, value, model, params);
    let two = |key: &str| -> Option<[f64; 2]> {
        let a = answer.payload.get(key)?.as_array()?;
        (a.len() == 2).then(|| Some([a[0].as_f64()?, a[1].as_f64()?]))?
    };
    if let (Some(lo), Some(hi)) = (two("bbox_min"), two("bbox_max")) {
        let lift = |p: [f64; 2]| -> [f64; 3] {
            match plane.axis {
                Axis::X => [plane.offset_mm, p[0], p[1]],
                Axis::Y => [p[0], plane.offset_mm, p[1]],
                Axis::Z => [p[0], p[1], plane.offset_mm],
            }
        };
        if out["status"] == "ok" {
            let hash = out["provenance"]["model_hash"]
                .as_str()
                .unwrap_or("")
                .to_string();
            out["subject"] = json!({"bbox": [lift(lo), lift(hi)], "hash": hash});
        }
    }
    out
}

/// The envelope for an answer that HAS NO GEOMETRY to be judged by: a
/// validation, an evaluation, an export's metadata. `Status::derive` refuses
/// an answer with no measured extent, rightly, for a measurement -- and
/// wrongly for these, which is #63: four of Layer E's tools answered
/// `refused` for every model. Here the provider's errors fail it and nothing
/// else does; the value travels on Ok; there is no subject, because nothing
/// was measured; the warnings carry the provider's words and, on a failure,
/// its errors by name.
pub(crate) fn wrap_ungeometric(
    answer: &ToolAnswer,
    value: Value,
    model: &str,
    params: &Value,
) -> Value {
    let source = match model_bytes(model) {
        Ok(s) => s,
        Err(refusal) => return refusal,
    };
    let failed = answer.is_error || !answer.diagnostics.errors.is_empty();
    let mut warnings = answer.diagnostics.warnings.clone();
    warnings.extend(answer.diagnostics.hints.iter().cloned());
    warnings.extend(answer.diagnostics.deprecated.iter().cloned());
    if failed {
        warnings.extend(
            answer
                .diagnostics
                .errors
                .iter()
                .map(|e| format!("error: {e}")),
        );
        if answer.diagnostics.errors.is_empty() {
            warnings.push("failed: the provider flagged the call itself as an error".into());
        }
    }
    let env: Envelope<Value> = Envelope {
        status: if failed { Status::Failed } else { Status::Ok },
        value: if failed { None } else { Some(value) },
        subject: None,
        provenance: Provenance::of(&source, &params.to_string(), &kernel_label(), &timestamp()),
        controls: Controls::default(),
        warnings,
    };
    serde_json::to_value(env)
        .unwrap_or_else(|e| refused(format!("the envelope would not serialize: {e}")))
}

pub(crate) fn wrap(
    answer: &ToolAnswer,
    value: Option<Value>,
    model: &str,
    params: &Value,
) -> Value {
    let source = match model_bytes(model) {
        Ok(s) => s,
        Err(refusal) => return refusal,
    };
    let env: Envelope<Value> = answer.envelope(
        value,
        &source,
        &params.to_string(),
        &kernel_label(),
        &timestamp(),
        Controls::default(),
    );
    serde_json::to_value(env)
        .unwrap_or_else(|e| refused(format!("the envelope would not serialize: {e}")))
}

fn triple(v: Option<&Value>) -> Option<[f64; 3]> {
    let a = v?.as_array()?;
    if a.len() != 3 {
        return None;
    }
    Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?])
}

pub(crate) fn call_provider(tool_name: &str, args: Value) -> Result<ToolAnswer, Value> {
    match with_provider(|p| p.call(tool_name, args)) {
        Ok(Ok(a)) => Ok(a),
        Ok(Err(e)) => Err(refused(format!("the provider could not be asked: {e}"))),
        Err(e) => Err(refused(e)),
    }
}

// ---------------------------------------------------------------------------
// Readers, each against a captured reply.
// ---------------------------------------------------------------------------

/// What `measure(mode=model)` says about a whole solid.
///
/// TWO MANIFOLD FIELDS, KEPT APART. `is_manifold` is the cheap flag and
/// `mesh_health.manifold` is the CGAL verdict, which arrives `null` with a
/// note when the check did not run. Reporting the flag under the word the
/// spec uses would claim a check nobody performed.
///
/// NO CENTROID OF THE WHOLE. `center` is the bbox center, which is a different
/// point, and the per-component centroids cannot be combined when the list is
/// truncated. Named as `bbox_center` so nobody reads it as a center of mass.
/// The provider's own words for a `success: false`, so a refusal names the
/// reason and not only the fact. trace (main/228) measured a model outside
/// `allowed_paths` refused as "the measurement reported success=false" and
/// nothing more, while the provider had said exactly which path and why.
pub(crate) fn provider_reason(payload: &Value) -> String {
    let one = |k: &str| payload.get(k).and_then(Value::as_str).map(str::to_string);
    let many = payload
        .get("errors")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("; ")
        })
        .filter(|s| !s.is_empty());
    match one("error").or_else(|| one("message")).or(many) {
        Some(r) => format!(": {r}"),
        None => ": no reason given by the provider".to_string(),
    }
}

/// ISSUE 68 (trace main/163): 26 cards of 0.3 mm leaning edge to edge
/// measured 16 bodies, exact volume for 26. The kernel merges parts that
/// touch, honestly; a caller reading `solid_count` as a part count is wrong
/// with nothing said. The figure travels with what it counts.
pub(crate) const SOLID_COUNT_NOTE: &str = "disjoint bodies after the kernel's union: parts that touch or overlap count as ONE body, so this is not a count of the parts that were modeled";

pub fn measured(payload: &Value) -> Result<Value, String> {
    if payload.get("success").and_then(Value::as_bool) == Some(false) {
        return Err(format!(
            "the measurement reported success=false{}",
            provider_reason(payload)
        ));
    }
    let num = |k: &str| payload.get(k).and_then(Value::as_f64);
    let volume = num("volume").ok_or("the reply carries no `volume`")?;
    let bbox_min = triple(payload.get("bbox_min")).ok_or("the reply carries no `bbox_min`")?;
    let bbox_max = triple(payload.get("bbox_max")).ok_or("the reply carries no `bbox_max`")?;
    // mesh_health.manifold has THREE states: true, false, and null -- null is
    // "the CGAL check did not run", unknown, and it is not a pass (issue 53).
    let health = payload.get("mesh_health");
    let manifold_cgal = health
        .and_then(|h| h.get("manifold"))
        .cloned()
        .unwrap_or(Value::Null);
    Ok(json!({
        "volume_mm3": volume,
        "surface_area_mm2": num("surface_area"),
        "bbox": {"min": bbox_min, "max": bbox_max},
        "bbox_center": triple(payload.get("center")),
        "solid_count": payload.get("solid_count"),
        "solid_count_note": SOLID_COUNT_NOTE,
        "cavity_count": payload.get("cavity_count"),
        "component_count": payload.get("component_count"),
        "watertight": payload.get("is_watertight"),
        "manifold_quick_flag": payload.get("is_manifold"),
        "manifold_cgal": manifold_cgal,
        "manifold_note": health.and_then(|h| h.get("note")),
        "centroid": Value::Null,
        "centroid_note": "not reported for the whole solid by this provider; bbox_center is the box's middle, not a center of mass",
    }))
}

/// The bodies a solid is made of, with the truncation said out loud.
pub fn components(payload: &Value) -> Result<Value, String> {
    if payload.get("success").and_then(Value::as_bool) == Some(false) {
        return Err(format!(
            "the measurement reported success=false{}",
            provider_reason(payload)
        ));
    }
    let count = payload
        .get("component_count")
        .and_then(Value::as_u64)
        .ok_or("the reply carries no `component_count`")?;
    let omitted = payload
        .get("components_omitted")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let rows = payload
        .get("components")
        .and_then(Value::as_array)
        .ok_or("the reply carries no `components` array")?;
    let bodies: Vec<Value> = rows
        .iter()
        .map(|c| {
            json!({
                "volume_mm3": c.get("volume"),
                "bbox": {"min": triple(c.get("bbox_min")), "max": triple(c.get("bbox_max"))},
                "centroid": triple(c.get("centroid")),
                "is_cavity": c.get("is_cavity"),
            })
        })
        .collect();
    Ok(json!({
        "count": count,
        "bodies": bodies,
        // A PREFIX THAT SAYS SO. 3 of 22 came back from the fixture model.
        "bodies_listed": bodies.len(),
        "bodies_omitted": omitted,
        "complete": omitted == 0,
    }))
}

/// A cut, through the reader that was corrected to this provider's shape.
pub fn section(payload: &Value, plane: Plane) -> Result<Value, String> {
    let s = section_from(payload, plane)?;
    let plane_json = |p: &Plane| json!({"axis": match p.axis { Axis::X => "x", Axis::Y => "y", Axis::Z => "z" }, "offset_mm": p.offset_mm});
    Ok(match s {
        Section::Unresolved { plane, why } => json!({
            "plane": plane_json(&plane), "resolved": false, "why": why,
        }),
        Section::Cut { plane, contours } => json!({
            "plane": plane_json(&plane),
            "resolved": true,
            "area_mm2": payload.get("area"),
            "perimeter_mm": payload.get("perimeter"),
            "polygon_count": payload.get("polygon_count"),
            "hole_count": payload.get("hole_count"),
            "contours": contours.iter().map(|c| json!({
                "centroid_mm": c.centroid_mm,
                "area_mm2": c.area_mm2,
                "bbox_mm": c.bbox_mm,
                "vertices": c.vertices,
                "is_hole": c.is_hole,
            })).collect::<Vec<_>>(),
        }),
    })
}

/// Rays as SPANS, paired from the provider's crossings.
///
/// §05: a surface-only probe cannot tell "void beneath" from "inside solid",
/// so a ray reports where it ENTERED and LEFT material, not where it hit. An
/// entering crossing with no exit is reported with `exit_mm: null` rather
/// than dropped: the ray ended inside something, and that is a finding.
pub fn spans(payload: &Value) -> Result<Value, String> {
    if payload.get("success").and_then(Value::as_bool) == Some(false) {
        return Err(format!(
            "the probe reported success=false{}",
            provider_reason(payload)
        ));
    }
    let rays = payload
        .get("rays")
        .and_then(Value::as_array)
        .ok_or("the reply carries no `rays` array")?;
    if rays.is_empty() {
        return Err("the reply carries an EMPTY `rays` array: no rays cast and no material met are the same bytes, and only one is a measurement".into());
    }
    let mut out = Vec::with_capacity(rays.len());
    for (i, r) in rays.iter().enumerate() {
        let crossings = r
            .get("crossings")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("ray {i} has no `crossings`"))?;
        let mut spans = Vec::new();
        let mut open: Option<(f64, String)> = None;
        for c in crossings {
            let d = c
                .get("distance_mm")
                .and_then(Value::as_f64)
                .ok_or_else(|| format!("ray {i}: a crossing has no distance"))?;
            let part = c
                .get("part")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            match (c.get("entering").and_then(Value::as_bool), open.take()) {
                (Some(true), None) => open = Some((d, part)),
                (Some(false), Some((e, p))) => {
                    spans.push(json!({"enter_mm": e, "exit_mm": d, "part": p}))
                }
                (Some(true), Some((e, p))) => {
                    // Entered again before leaving: the first span is open.
                    spans.push(json!({"enter_mm": e, "exit_mm": Value::Null, "part": p}));
                    open = Some((d, part));
                }
                (Some(false), None) => {
                    spans.push(json!({"enter_mm": Value::Null, "exit_mm": d, "part": part}))
                }
                (None, _) => {
                    return Err(format!(
                        "ray {i}: a crossing does not say whether it enters or leaves"
                    ));
                }
            }
        }
        if let Some((e, p)) = open {
            spans.push(json!({"enter_mm": e, "exit_mm": Value::Null, "part": p}));
        }
        out.push(json!({
            "origin": triple(r.get("origin")),
            "direction": triple(r.get("direction")),
            "first_hit": r.get("first_hit"),
            "spans": spans,
        }));
    }
    Ok(json!({"rays": out}))
}

/// One check finding, read as the spec's clearance or interference.
///
/// UNRESOLVED IS SAID. The provider marks a distance inside its tessellation
/// error bound UNRESOLVED and counts it in `summary.unresolved`; a reader that
/// took `distance_mm` anyway would report a number the kernel itself declined
/// to stand behind.
/// What the provider's penetration figure IS, carried beside it.
///
/// ISSUE 66 (trace main/158, quill /159, /162). The envelope called the
/// provider's `penetration_mm` by that name and nothing else, and two readers
/// took it for the overlap length; on two cubes overlapping 5 mm it reads 2.5.
/// The provider (openscad-mcp 0.6.1, geom.py `_classify`) computes a LOWER
/// BOUND from three kinds of evidence and keeps the deepest: a point where
/// the surfaces cross pushed inside both solids, the deepest vertex of one
/// solid inside the other, and a sample of the shared box. The depth of a
/// witness is its distance to the nearer surface, so a witness at the center
/// of a 5 mm slab reads 2.5 -- and which evidence fired is not reported.
pub(crate) const PENETRATION_NOTE: &str = "a LOWER BOUND on the overlap depth, never the overlap length: the deepest witness the provider found by three methods (surface crossing, contained vertex, interior sample), measured as that point's distance to the nearer surface. witness_point is that point when the provider reported one.";

/// A depth with no point to justify it is said rather than left for a reader
/// to notice (quill main/162).
fn witness_note(penetration: Option<&Value>, witness: &Option<[f64; 3]>) -> Value {
    match (penetration.and_then(Value::as_f64), witness.is_none()) {
        (Some(p), true) if p > 0.0 => Value::String(
            "the provider reported a depth with no witness point; the figure stands as a lower bound and the place is unknown".into(),
        ),
        _ => Value::Null,
    }
}

fn first_finding(payload: &Value) -> Result<&Value, String> {
    if payload.get("success").and_then(Value::as_bool) == Some(false) {
        return Err(format!(
            "the check reported success=false{}",
            provider_reason(payload)
        ));
    }
    let findings = payload
        .get("findings")
        .and_then(Value::as_array)
        .ok_or("the reply carries no `findings` array")?;
    findings
        .first()
        .ok_or_else(|| "the check produced no finding for this pair".to_string())
}

fn unresolved_count(payload: &Value) -> u64 {
    payload
        .get("summary")
        .and_then(|s| s.get("unresolved"))
        .and_then(Value::as_u64)
        .unwrap_or(0)
}

pub fn clearance(payload: &Value) -> Result<Value, String> {
    let f = first_finding(payload)?;
    let mag = f.get("magnitude");
    let penetration = mag.and_then(|m| m.get("penetration_mm"));
    let witness = triple(f.get("at"));
    Ok(json!({
        "state": f.get("state"),
        "min_distance_mm": mag.and_then(|m| m.get("distance_mm")),
        "penetration_lower_bound_mm": penetration,
        "penetration_note": PENETRATION_NOTE,
        "witness_note": witness_note(penetration, &witness),
        "witness_point": witness,
        "unresolved": unresolved_count(payload) > 0,
        "quality": f.get("quality"),
    }))
}

/// Interference: the kernel's one volume, the operand volumes from a SECOND
/// call, and `regions: null` because this provider has none to give.
pub fn interference(
    check: &Value,
    parts: Option<&Value>,
    a: &str,
    b: &str,
) -> Result<Value, String> {
    let f = first_finding(check)?;
    let mag = f.get("magnitude");
    let operand = |name: &str| -> Option<f64> {
        parts?
            .get("parts")?
            .as_array()?
            .iter()
            .find(|p| p.get("name").and_then(Value::as_str) == Some(name))?
            .get("volume")?
            .as_f64()
    };
    let penetration = mag.and_then(|m| m.get("penetration_mm"));
    let witness = triple(f.get("at"));
    Ok(json!({
        "state": f.get("state"),
        "volume_mm3": mag.and_then(|m| m.get("intersection_volume_mm3")),
        "penetration_lower_bound_mm": penetration,
        "penetration_note": PENETRATION_NOTE,
        "witness_note": witness_note(penetration, &witness),
        "witness_point": witness,
        // AN OPERAND THAT RENDERED NOTHING is the difference between "these do
        // not touch" and "I measured nothing" (§05). Null here means the
        // second call was not made or did not name the part, never zero.
        "operand_volumes_mm3": [operand(a), operand(b)],
        "regions": Value::Null,
        "regions_note": "this provider reports one witness point per pair, not a region list; cylindrical regions are not available through its surface",
        "unresolved": unresolved_count(check) > 0,
    }))
}

/// Downward ray from a point: how far to the next material, and what it is.
///
/// §05 writes `gap_below(mesh, face)`. The provider has no face handle, so
/// the question is asked of a POINT, and it answers two of the three fields:
/// `depth_mm` and `lands_on`. `reach_to_nearest_support` is not derivable from
/// one ray and is not invented.
pub fn gap_below(payload: &Value) -> Result<Value, String> {
    let s = spans(payload)?;
    let ray = s["rays"]
        .as_array()
        .and_then(|r| r.first())
        .ok_or("no ray came back")?;
    let hit = ray.get("first_hit").filter(|h| !h.is_null());
    Ok(json!({
        "depth_mm": hit.and_then(|h| h.get("distance_mm")),
        "lands_on": hit.and_then(|h| h.get("part")),
        "landing_point": hit.and_then(|h| triple(h.get("point"))),
        "nothing_beneath": hit.is_none(),
        "reach_to_nearest_support": Value::Null,
        "reach_note": "not derivable from a single downward ray; not reported",
    }))
}

/// Where a point is, through the readers the wire mutants already guard.
pub fn at(payload: &Value) -> Result<Value, String> {
    let pts = probed_points(payload)?;
    let p = pts.first().ok_or("no point came back")?;
    Ok(match at_from_probe(p)? {
        At::Inside { contributing, .. } => {
            json!({"where": "inside", "contributing": contributing, "at": p.at})
        }
        At::Outside { .. } => json!({"where": "outside", "at": p.at}),
        At::OnBoundary { contributing, .. } => {
            json!({"where": "on_boundary", "contributing": contributing, "at": p.at,
            "note": "the provider publishes no boundary tolerance"})
        }
    })
}

// ---------------------------------------------------------------------------
// The surface.
// ---------------------------------------------------------------------------

fn s(desc: &str) -> Value {
    json!({"type": "string", "description": desc})
}

pub fn tools() -> Value {
    let model = json!({"type": "string"});
    let point = json!({"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3});
    json!([
        tool("solid.measure",
             "The whole solid as the kernel measured it: volume, area, bbox, body and cavity counts, watertightness. Two manifold answers are kept apart because they are two checks: a quick flag, and the CGAL verdict that arrives null when it did not run. bbox_center is the box's middle and is named so nobody reads it as a center of mass.",
             json!({"type":"object","required":["model"],"properties":{"model": model}})),
        tool("solid.components",
             "How many separate bodies the solid is, with each body's volume, bbox and centroid. The provider truncates the list for large models and this says how many it left out, so a prefix never passes for the whole.",
             json!({"type":"object","required":["model"],"properties":{"model": model}})),
        tool("solid.section",
             "Cut the solid on an axis-aligned plane: area, perimeter, and each contour's centroid, area and bbox with holes marked. An unresolved cut says so rather than reading as an empty one. A plane that misses the model is EMPTY, with the provider\'s note. detailed=true asks the provider for its 400-point contour cap instead of 60, which any round feature at the default $fn exceeds.",
             json!({"type":"object","required":["model","axis","offset_mm"],"properties":{
                 "model": model, "axis": {"enum": ["x","y","z"]}, "offset_mm": {"type":"number"}, "detailed": {"type":"boolean"}}})),
        tool("solid.ray",
             "Cast rays and get SPANS -- where each ray entered and left material -- never bare hits. A surface probe cannot tell void beneath from inside solid; a span can.",
             json!({"type":"object","required":["model","rays"],"properties":{
                 "model": model,
                 "rays": {"type":"array","minItems":1,"items":{"type":"array","items":{"type":"number"},"minItems":6,"maxItems":6},
                          "description":"each ray is [ox, oy, oz, dx, dy, dz]."}}})),
        tool("solid.gap_below",
             "From a point, how far down to the next material and what it is. Two of the spec's three fields; reach to nearest support is not derivable from one ray and is reported null.",
             json!({"type":"object","required":["model","point"],"properties":{"model": model, "point": point}})),
        tool("solid.clearance",
             "Minimum distance between two named modules of the model, with the witness point, a LOWER BOUND on the penetration if they overlap (never the overlap length; penetration_note says what it is), and whether the kernel called the distance unresolved at this quality.",
             json!({"type":"object","required":["model","a","b"],"properties":{"model": model, "a": s("a module name, instantiated as a();"), "b": s("a module name")}})),
        tool("solid.interference",
             "Overlap between two named modules: the intersection volume, a LOWER BOUND on the penetration depth (penetration_note says what it is), the witness point, and BOTH operand volumes from a second measurement so a part that rendered nothing cannot pass for one that does not touch. regions is null: this provider has no region list to give.",
             json!({"type":"object","required":["model","a","b"],"properties":{"model": model, "a": s("a module name, instantiated as a();"), "b": s("a module name")}})),
        tool("solid.at",
             "Whether a point is inside, outside, or on the boundary of the solid, and which parts contain it. On the boundary is its own answer, not a rounding of the other two.",
             json!({"type":"object","required":["model","point"],"properties":{"model": model, "point": point}})),
    ])
}

pub fn call(name: &str, args: &Value) -> Option<Result<Value, (i64, String)>> {
    Some(match name {
        "solid.measure" => model_mode(args, "model", measured),
        "solid.components" => model_mode(args, "model", components).map(with_truncation_warning),
        "solid.section" => solid_section(args),
        "solid.ray" => solid_ray(args),
        "solid.gap_below" => solid_gap_below(args),
        "solid.clearance" => pair_check(args, "clearance", false),
        "solid.interference" => pair_check(args, "interference", true),
        "solid.at" => solid_at(args),
        _ => return None,
    })
}

fn bad(e: impl Into<String>) -> (i64, String) {
    (-32602i64, e.into())
}

/// The same fact in both places. `components` marks a truncated body list in
/// three value fields and the section tool says its cap in warnings; a user
/// summed the three bodies listed of 25 and reported the sum (ibis, t4-009).
/// The value keeps its fields; the warning says it where a reader looks.
pub(crate) fn with_truncation_warning(mut out: Value) -> Value {
    let complete = out["value"]["complete"].as_bool();
    if complete == Some(false) {
        let listed = out["value"]["bodies_listed"].as_u64().unwrap_or(0);
        let omitted = out["value"]["bodies_omitted"].as_u64().unwrap_or(0);
        let line = format!(
            "{listed} of {} bodies are listed; the provider's cap omitted {omitted}. count, volume and bbox cover ALL of them; the per-body list does not",
            listed + omitted
        );
        if let Some(ws) = out.get_mut("warnings").and_then(Value::as_array_mut) {
            ws.push(Value::String(line));
        }
    }
    out
}

/// Append warnings to an envelope in place. The scope family (issues 65 and
/// 67, trace main/168) are true statements about the files a model reaches
/// that belong beside whatever the provider answered, never in place of it.
pub(crate) fn with_warnings(mut out: Value, more: Vec<String>) -> Value {
    if !more.is_empty() {
        if let Some(ws) = out.get_mut("warnings").and_then(Value::as_array_mut) {
            ws.extend(more.into_iter().map(Value::String));
        }
    }
    out
}

/// What the model reaches one level out, or nothing: a model that cannot be
/// read was refused at the door already, so `None` here adds no warning.
pub(crate) fn scope_of(model: &str) -> Option<Scope> {
    Scope::read(std::path::Path::new(model)).ok()
}

fn model_mode(
    args: &Value,
    mode: &str,
    read: fn(&Value) -> Result<Value, String>,
) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let params = json!({"mode": mode});
    let answer = match call_provider("measure", json!({"scad_file": model, "mode": mode})) {
        Ok(a) => a,
        Err(refusal) => return Ok(refusal),
    };
    let out = match read(&answer.payload) {
        Ok(v) => wrap(&answer, Some(v), &model, &params),
        Err(why) => refused(why),
    };
    let merged = merged_parts_warning(&out, &model);
    Ok(with_warnings(out, merged))
}

/// Issue 68's other half: when the model instantiates MORE things at its top
/// level than the kernel reports bodies, parts have touched or overlapped and
/// merged, and the count must not pass for a part count. The instance count
/// is lexical (`scope::draws` on the model's own file: one `for` is one
/// line), so a loop that draws many is under-counted and this stays quiet
/// rather than wrong; the note on the figure covers that case.
fn merged_parts_warning(out: &Value, model: &str) -> Vec<String> {
    let Some(bodies) = out["value"]["solid_count"].as_u64() else {
        return Vec::new();
    };
    let Ok(source) = model_bytes(model) else {
        return Vec::new();
    };
    let instances = wm_provider::scope::draws(&source).len() as u64;
    if instances > bodies {
        vec![format!(
            "the model instantiates {instances} things at its top level and the kernel reports {bodies} bod{}: parts that touch or overlap have merged, and solid_count is not a part count",
            if bodies == 1 { "y" } else { "ies" }
        )]
    } else {
        Vec::new()
    }
}

fn solid_section(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let axis_s = args
        .get("axis")
        .and_then(Value::as_str)
        .ok_or_else(|| bad("axis is required: x, y or z"))?;
    let axis = match axis_s {
        "x" => Axis::X,
        "y" => Axis::Y,
        "z" => Axis::Z,
        other => return Ok(refused(format!("axis {other:?} is not x, y or z"))),
    };
    let offset = args
        .get("offset_mm")
        .and_then(Value::as_f64)
        .ok_or_else(|| bad("offset_mm is required"))?;
    // THE PROVIDER'S DETAILED MODE IS THE ONLY WAY PAST ITS 60-POINT CAP, and
    // any round feature at OpenSCAD's default $fn exceeds 60 points: every
    // section through the candle stand's holders refused (ibis, t4-004).
    // `detailed` asks for the 400-point cap; the points are rounded the same.
    let detailed = args
        .get("detailed")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut pargs = json!({"scad_file": model, "mode": "section", "section_axis": axis_s, "section_offset": offset});
    if detailed {
        pargs["response_format"] = json!("detailed");
    }
    let params = json!({"mode": "section", "section_axis": axis_s, "section_offset": offset, "detailed": detailed});
    // ISSUE 65 (quill-008): an include that DRAWS is hoisted by the provider
    // to file scope beside the cut, and OpenSCAD refuses to mix the 3-D it
    // draws there with the 2-D projection -- naming the user's file for
    // source it never wrote. The reason rides on whatever the provider
    // answers; the cut is still attempted, because the reader of "draws" is
    // lexical and a wrong guess must not refuse a cut that would have worked.
    let hoisted = scope_of(&model)
        .map(|s| s.hoisted_drawing())
        .unwrap_or_default();
    let answer = match call_provider("measure", pargs) {
        Ok(a) => a,
        Err(refusal) => return Ok(with_warnings(refusal, hoisted)),
    };
    // A PLANE THAT MISSES THE MODEL IS AN EMPTY CUT, NOT A FAILURE. The
    // provider answers it with `empty_section: true`, a note, and an OpenSCAD
    // error ("Current top level object is not a 2D object"), so the derived
    // status was `failed` and, before #63, with nothing said (ibis, t4-005).
    // Empty is the envelope's own word for it, and the note is the reason.
    if answer.payload.get("empty_section").and_then(Value::as_bool) == Some(true) {
        return Ok(with_warnings(
            empty_section_envelope(&answer, &model, &params),
            hoisted,
        ));
    }
    let out = match section(
        &answer.payload,
        Plane {
            axis,
            offset_mm: offset,
        },
    ) {
        Ok(v) => wrap_section(
            &answer,
            v,
            &model,
            &params,
            &Plane {
                axis,
                offset_mm: offset,
            },
        ),
        Err(why) => refused(if detailed {
            why
        } else {
            format!("{why}. Ask again with detailed=true for the provider's 400-point cap")
        }),
    };
    Ok(with_warnings(out, hoisted))
}

/// The envelope for a cut that met no material: `empty`, with the provider's
/// note and its OpenSCAD error as the words, and no subject.
pub(crate) fn empty_section_envelope(answer: &ToolAnswer, model: &str, params: &Value) -> Value {
    let source = match model_bytes(model) {
        Ok(s) => s,
        Err(refusal) => return refusal,
    };
    let mut warnings: Vec<String> = Vec::new();
    if let Some(note) = answer.payload.get("note").and_then(Value::as_str) {
        warnings.push(note.to_string());
    }
    warnings.extend(
        answer
            .diagnostics
            .errors
            .iter()
            .map(|e| format!("provider: {e}")),
    );
    warnings.extend(answer.diagnostics.warnings.iter().cloned());
    if warnings.is_empty() {
        warnings.push("the cut plane met no material".into());
    }
    let env: Envelope<Value> = Envelope {
        status: Status::Empty,
        value: None,
        subject: None,
        provenance: Provenance::of(&source, &params.to_string(), &kernel_label(), &timestamp()),
        controls: Controls::default(),
        warnings,
    };
    serde_json::to_value(env)
        .unwrap_or_else(|e| refused(format!("the envelope would not serialize: {e}")))
}

fn rays_of(args: &Value) -> Result<Vec<Vec<f64>>, (i64, String)> {
    let rows = args
        .get("rays")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("rays is required"))?;
    let mut out = Vec::with_capacity(rows.len());
    for (i, r) in rows.iter().enumerate() {
        let v: Vec<f64> = r
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_f64).collect())
            .unwrap_or_default();
        if v.len() != 6 {
            return Err(bad(format!(
                "ray {i} must be six numbers [ox, oy, oz, dx, dy, dz]"
            )));
        }
        out.push(v);
    }
    Ok(out)
}

fn solid_ray(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let rays = rays_of(args)?;
    let params = json!({"mode": "probe", "rays": rays});
    let answer = match call_provider(
        "measure",
        json!({"scad_file": model, "mode": "probe", "rays": rays}),
    ) {
        Ok(a) => a,
        Err(refusal) => return Ok(refusal),
    };
    Ok(match spans(&answer.payload) {
        Ok(v) => wrap_without_extent(&answer, v, &model, &params),
        Err(why) => refused(why),
    })
}

fn point_of(args: &Value) -> Result<[f64; 3], (i64, String)> {
    triple(args.get("point")).ok_or_else(|| bad("point must be three numbers [x, y, z]"))
}

fn solid_gap_below(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let p = point_of(args)?;
    let ray = vec![p[0], p[1], p[2], 0.0, 0.0, -1.0];
    let params = json!({"mode": "probe", "rays": [ray], "question": "gap_below"});
    let answer = match call_provider(
        "measure",
        json!({"scad_file": model, "mode": "probe", "rays": [ray]}),
    ) {
        Ok(a) => a,
        Err(refusal) => return Ok(refusal),
    };
    Ok(match gap_below(&answer.payload) {
        Ok(v) => wrap_without_extent(&answer, v, &model, &params),
        Err(why) => refused(why),
    })
}

fn solid_at(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let p = point_of(args)?;
    let params = json!({"mode": "probe", "points": [p]});
    let answer = match call_provider(
        "measure",
        json!({"scad_file": model, "mode": "probe", "points": [p]}),
    ) {
        Ok(a) => a,
        Err(refusal) => return Ok(refusal),
    };
    Ok(match at(&answer.payload) {
        Ok(v) => wrap_without_extent(&answer, v, &model, &params),
        Err(why) => refused(why),
    })
}

fn pair_check(args: &Value, mode: &str, with_operands: bool) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let a = args
        .get("a")
        .and_then(Value::as_str)
        .ok_or_else(|| bad("a is required"))?;
    let b = args
        .get("b")
        .and_then(Value::as_str)
        .ok_or_else(|| bad("b is required"))?;
    let parts =
        json!([{"name": a, "code": format!("{a}();")}, {"name": b, "code": format!("{b}();")}]);
    let mut check_args = Map::new();
    check_args.insert("scad_file".into(), json!(model));
    check_args.insert("mode".into(), json!(mode));
    check_args.insert("parts".into(), parts.clone());
    if with_operands {
        check_args.insert("volume".into(), json!(true));
    }
    let params = json!({"mode": mode, "parts": [a, b]});
    // trace's third door (main/168): a name this model assigns that an
    // included file also assigns. The provider hoists the include apart from
    // the model's assignment, so the modules this check instantiates read
    // the included file's value -- one file, two models, said beside the
    // figure instead of discovered by comparing two tools' answers.
    let reassigned = scope_of(&model)
        .map(|s| s.reassigned_includes())
        .unwrap_or_default();
    let answer = match call_provider("check", Value::Object(check_args)) {
        Ok(x) => x,
        Err(refusal) => return Ok(with_warnings(refusal, reassigned)),
    };
    let read = if with_operands {
        // THE SECOND CALL, for the operand volumes the check does not give.
        let operands = call_provider(
            "measure",
            json!({"scad_file": model, "mode": "parts", "parts": parts}),
        )
        .ok();
        interference(&answer.payload, operands.as_ref().map(|o| &o.payload), a, b)
    } else {
        clearance(&answer.payload)
    };
    Ok(with_warnings(
        match read {
            Ok(v) => wrap_without_extent(&answer, v, &model, &params),
            Err(why) => refused(why),
        },
        reassigned,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Value {
        let path = format!(
            "{}/tests/fixtures/layer1/{name}.json",
            env!("CARGO_MANIFEST_DIR").trim_end_matches("/crates/witness-marks")
        );
        let raw = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("captured fixture {path}: {e}"));
        serde_json::from_str(&raw).expect("the captured reply parses")
    }

    /// TWO MANIFOLD ANSWERS, KEPT APART. The fixture carries is_manifold true
    /// beside mesh_health.manifold null with a note that CGAL did not run.
    /// trace (main/228): a refusal by the provider's allowed_paths reached the
    /// caller as "success=false" and nothing more. The provider's reason rides.
    #[test]
    fn a_success_false_carries_the_providers_own_reason() {
        let v = json!({"success": false, "error": "scad_file '/etc/x.scad' is not within allowed paths: ['/srv/root']"});
        let err = measured(&v).expect_err("refused");
        assert!(err.contains("not within allowed paths"), "{err}");
        assert!(err.contains("/etc/x.scad"), "{err}");
        let bare = measured(&json!({"success": false})).expect_err("refused");
        assert!(bare.contains("no reason given by the provider"), "{bare}");
    }

    /// Issue 68: the count travels with what it counts.
    #[test]
    fn solid_count_says_it_counts_merged_bodies_and_not_parts() {
        let v = measured(&fixture("measure-model")).expect("reads");
        assert!(v["solid_count"].is_number(), "{v}");
        let note = v["solid_count_note"].as_str().expect("a note");
        assert!(note.contains("touch or overlap count as ONE"), "{note}");
        assert!(note.contains("not a count of the parts"), "{note}");
    }

    #[test]
    fn the_quick_flag_and_the_cgal_verdict_are_reported_as_two_things() {
        let v = measured(&fixture("measure-model")).expect("reads");
        assert_eq!(v["manifold_quick_flag"], true, "{v}");
        assert!(
            v["manifold_cgal"].is_null(),
            "CGAL did not run on this fixture: {v}"
        );
        assert!(v["manifold_note"]
            .as_str()
            .expect("a note")
            .contains("not performed"));
        assert!(
            (v["volume_mm3"]
                .as_f64()
                .expect("a number in the captured reply")
                - 138162.7549)
                .abs()
                < 1e-3
        );
        assert!(
            v["centroid"].is_null(),
            "no whole-solid centroid is reported, and bbox_center is not one: {v}"
        );
    }

    /// A PREFIX SAYS SO. 3 of 22 bodies came back.
    #[test]
    fn a_truncated_body_list_is_marked_incomplete() {
        let v = components(&fixture("measure-model")).expect("reads");
        assert_eq!(v["count"], 22);
        assert_eq!(v["bodies_listed"], 3);
        assert_eq!(v["bodies_omitted"], 19);
        assert_eq!(
            v["complete"], false,
            "a 3-of-22 list must not read as the whole: {v}"
        );
    }

    /// The real cut: 5 polygons, area 158.399, read through section_from.
    #[test]
    fn a_real_section_reads_through_the_corrected_reader() {
        let v = section(
            &fixture("measure-section"),
            Plane {
                axis: Axis::Z,
                offset_mm: 5.0,
            },
        )
        .expect("reads");
        assert_eq!(v["resolved"], true, "{v}");
        assert_eq!(v["polygon_count"], 5);
        assert_eq!(
            v["contours"]
                .as_array()
                .expect("an array in the captured reply")
                .len(),
            5
        );
        assert!(
            (v["area_mm2"]
                .as_f64()
                .expect("a number in the captured reply")
                - 158.399)
                .abs()
                < 1e-2
        );
    }

    /// SPANS, NOT HITS: the upward ray enters at 160.0 and leaves at 177.6.
    #[test]
    fn crossings_pair_into_spans_with_enter_and_exit() {
        let v = spans(&fixture("measure-rays")).expect("reads");
        let r0 = &v["rays"][0]["spans"];
        assert_eq!(
            r0.as_array().expect("an array in the captured reply").len(),
            1,
            "{v}"
        );
        assert!(
            (r0[0]["enter_mm"]
                .as_f64()
                .expect("a number in the captured reply")
                - 160.0)
                .abs()
                < 1e-9
        );
        assert!(
            (r0[0]["exit_mm"]
                .as_f64()
                .expect("a number in the captured reply")
                - 177.6)
                .abs()
                < 1e-9
        );
        assert_eq!(r0[0]["part"], "model");
    }

    /// An entering crossing with no exit is an OPEN span, not a dropped one.
    #[test]
    fn an_unclosed_entry_is_reported_as_an_open_span() {
        let mut f = fixture("measure-rays");
        f["rays"][0]["crossings"]
            .as_array_mut()
            .expect("an array in the captured reply")
            .truncate(1);
        let v = spans(&f).expect("reads");
        let s0 = &v["rays"][0]["spans"][0];
        assert!(
            (s0["enter_mm"]
                .as_f64()
                .expect("a number in the captured reply")
                - 160.0)
                .abs()
                < 1e-9
        );
        assert!(
            s0["exit_mm"].is_null(),
            "the ray ended inside material and that must be visible: {v}"
        );
    }

    /// The fixture pair INTERFERES: build-076, live in the model.
    #[test]
    fn clearance_reads_the_state_the_penetration_and_the_witness_point() {
        let v = clearance(&fixture("check-clearance")).expect("reads");
        assert_eq!(v["state"], "interference");
        assert!(
            (v["penetration_lower_bound_mm"]
                .as_f64()
                .expect("a number in the captured reply")
                - 0.1975)
                .abs()
                < 1e-9
        );
        // ISSUE 66: the figure travels with what it is. A reader who sees
        // only the value must still be told it is a bound and not a length.
        let note = v["penetration_note"]
            .as_str()
            .expect("the note is a string");
        assert!(note.contains("LOWER BOUND"), "{note}");
        assert!(note.contains("never the overlap length"), "{note}");
        assert_eq!(v["min_distance_mm"], 0.0);
        assert!(v["witness_point"].is_array(), "{v}");
        assert!(v["witness_note"].is_null(), "a witness was reported: {v}");
        assert_eq!(v["unresolved"], false);
    }

    /// quill main/162: a depth with no point to justify it. The captured
    /// reply carries a witness, so `at` is removed to drive the other branch.
    #[test]
    fn a_depth_with_no_witness_point_is_said() {
        let mut f = fixture("check-clearance");
        f["findings"][0]
            .as_object_mut()
            .expect("a finding object")
            .remove("at");
        let v = clearance(&f).expect("reads");
        assert!(v["witness_point"].is_null(), "{v}");
        assert!(
            v["witness_note"]
                .as_str()
                .map(|n| n.contains("no witness point"))
                .unwrap_or(false),
            "the missing place must be said, not left to be noticed: {v}"
        );
        let i = interference(&f, None, "a", "b").expect("reads");
        assert!(i["witness_note"].is_string(), "{i}");
        assert_eq!(i["penetration_note"], PENETRATION_NOTE);
    }

    /// A distance the kernel called UNRESOLVED is reported as such. The
    /// fixture resolved cleanly, so the summary is edited to the shape the
    /// provider uses when it does not: summary.unresolved > 0.
    #[test]
    fn an_unresolved_check_is_flagged_rather_than_read_as_a_number() {
        let mut f = fixture("check-clearance");
        f["summary"]["unresolved"] = json!(1);
        let v = clearance(&f).expect("reads");
        assert_eq!(
            v["unresolved"], true,
            "the kernel declined to stand behind this distance: {v}"
        );
    }

    /// Operand volumes come from the SECOND call, and regions are null.
    #[test]
    fn interference_carries_both_operand_volumes_from_the_parts_reply() {
        let v = interference(
            &fixture("check-interference"),
            Some(&fixture("measure-parts")),
            "tenons",
            "yoke",
        )
        .expect("reads");
        assert!(
            (v["volume_mm3"]
                .as_f64()
                .expect("a number in the captured reply")
                - 81.4859)
                .abs()
                < 1e-9
        );
        let ops = v["operand_volumes_mm3"]
            .as_array()
            .expect("an array in the captured reply");
        assert!(
            (ops[0].as_f64().expect("a number in the captured reply") - 744.6).abs() < 1e-6,
            "tenons: {v}"
        );
        assert!(
            (ops[1].as_f64().expect("a number in the captured reply") - 15717.5507).abs() < 1e-3,
            "yoke: {v}"
        );
        assert!(
            v["regions"].is_null(),
            "this provider has no region list and the tool must not invent one"
        );
    }

    /// Without the second call the operand volumes are NULL, never zero.
    #[test]
    fn missing_operand_measurement_is_null_not_zero() {
        let v =
            interference(&fixture("check-interference"), None, "tenons", "yoke").expect("reads");
        let ops = v["operand_volumes_mm3"]
            .as_array()
            .expect("an array in the captured reply");
        assert!(
            ops[0].is_null() && ops[1].is_null(),
            "an operand nobody measured is not zero: {v}"
        );
    }

    /// Downward ray from (0,0,200): 72.4 mm down to the model.
    #[test]
    fn gap_below_reads_depth_and_what_it_lands_on() {
        let mut f = fixture("measure-rays");
        // keep only the downward ray
        f["rays"]
            .as_array_mut()
            .expect("an array in the captured reply")
            .remove(0);
        let v = gap_below(&f).expect("reads");
        assert!(
            (v["depth_mm"]
                .as_f64()
                .expect("a number in the captured reply")
                - 72.4)
                .abs()
                < 1e-9,
            "{v}"
        );
        assert_eq!(v["lands_on"], "model");
        assert_eq!(v["nothing_beneath"], false);
        assert!(
            v["reach_to_nearest_support"].is_null(),
            "not derivable from one ray and not invented"
        );
    }

    /// CONTROL: this layer does not answer for a name it does not own.
    #[test]
    fn a_name_from_another_layer_is_not_claimed() {
        assert!(call("csg.eats", &json!({})).is_none());
        assert!(call("nobody.owns.this", &json!({})).is_none());
        for t in tools().as_array().expect("an array in the captured reply") {
            let n = t["name"].as_str().expect("a string in the captured reply");
            assert!(
                call(n, &json!({})).is_some(),
                "{n} is advertised and must be dispatched here"
            );
        }
        assert!(
            call("solid.locate", &json!({})).is_none(),
            "locate has no resolver and must not be advertised or claimed"
        );
    }

    #[test]
    fn the_timestamp_is_rfc3339_utc() {
        let t = timestamp();
        assert_eq!(t.len(), 20, "{t}");
        assert!(t.ends_with('Z') && t.as_bytes()[10] == b'T', "{t}");
        assert!(t.starts_with("20"), "{t}");
    }
}

#[cfg(test)]
mod provenance_tests {
    //! The envelope's `model_hash` is the hash of the model's BYTES. Until
    //! 2026-12-31 it was the hash of the model's PATH: edit the file and the
    //! hash stayed, which is failure class C wearing provenance's clothes.
    use super::*;
    use wm_envelope::sha256_hex;

    fn answer() -> ToolAnswer {
        ToolAnswer::from_result(
            "measure",
            &serde_json::json!({"content": [{"type": "text", "text": "{\"bbox_min\": [0,0,0], \"bbox_max\": [1,1,1]}"}], "isError": false}),
        )
    }

    fn hash_of(env: &Value) -> String {
        env["provenance"]["model_hash"]
            .as_str()
            .expect("a hash")
            .to_string()
    }

    #[test]
    fn the_model_hash_is_of_the_files_bytes_not_its_path() {
        let dir = std::env::temp_dir().join(format!("wm-hash-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("tmp");
        let a = dir.join("a.scad");
        std::fs::write(&a, "cube(10);").expect("write");
        let a_s = a.to_string_lossy().into_owned();
        let first = hash_of(&wrap(&answer(), Some(Value::Null), &a_s, &Value::Null));
        assert_eq!(first, sha256_hex(b"cube(10);"), "the bytes, hashed");
        assert_ne!(first, sha256_hex(a_s.as_bytes()), "and not the path");

        // Edited in place: the hash moves. This is the whole of class C.
        std::fs::write(&a, "cube(11);").expect("write");
        let edited = hash_of(&wrap(&answer(), Some(Value::Null), &a_s, &Value::Null));
        assert_ne!(
            edited, first,
            "an edited model must not keep its provenance"
        );

        // Copied under another name: the same model, the same hash.
        let b = dir.join("b.scad");
        std::fs::copy(&a, &b).expect("copy");
        let copied = hash_of(&wrap(
            &answer(),
            Some(Value::Null),
            &b.to_string_lossy(),
            &Value::Null,
        ));
        assert_eq!(copied, edited, "a rename is not an edit");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_model_that_cannot_be_read_is_refused_not_hashed_by_name() {
        let out = wrap(
            &answer(),
            Some(Value::Null),
            "/nonexistent/wm/model.scad",
            &Value::Null,
        );
        assert_eq!(out["status"], "refused", "{out}");
        assert!(out["warnings"][0]
            .as_str()
            .expect("why")
            .contains("could not be read"));
    }
}

#[cfg(test)]
mod extent_tests {
    //! The extent rule refused every probe and every section on the wire
    //! while the readers' cells passed. These pin the wrappers over the
    //! captured replies the readers already use.
    use super::*;

    fn captured(name: &str) -> ToolAnswer {
        let text = match name {
            "rays" => include_str!("../../../tests/fixtures/layer1/measure-rays.json"),
            "clearance" => include_str!("../../../tests/fixtures/layer1/check-clearance.json"),
            "section" => include_str!("../../../tests/fixtures/layer1/measure-section.json"),
            other => panic!("no capture named {other}"),
        };
        let v: Value = serde_json::from_str(text).expect("json");
        // The layer-1 captures are BARE payloads (the reply's structured
        // content and nothing else), not a whole tools/call result.
        if let Some(reply) = v.get("reply") {
            return ToolAnswer::from_result("measure", reply);
        }
        ToolAnswer {
            tool: "measure".into(),
            diagnostics: wm_provider::Diagnostics::from_payload(&v),
            payload: v,
            is_error: false,
            content: Vec::new(),
        }
    }

    fn harness() -> String {
        format!(
            "{}/../../tests/fixtures/can_cutter/can_cutter.scad",
            env!("CARGO_MANIFEST_DIR")
        )
    }

    #[test]
    fn a_probe_answer_with_no_box_is_ok_not_refused() {
        for name in ["rays", "clearance"] {
            let a = captured(name);
            assert!(
                a.bbox().is_none(),
                "{name}: the control -- the reply carries no 3-D bbox"
            );
            let out = wrap_without_extent(&a, json!({"k": 1}), &harness(), &json!({}));
            assert_eq!(out["status"], "ok", "{name}: {out}");
            assert_eq!(out["value"]["k"], 1);
        }
    }

    #[test]
    fn a_probe_answer_with_an_unresolved_value_is_still_refused_and_says_so() {
        let mut v: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/layer1/measure-rays.json"
        ))
        .expect("json");
        v["note"] = json!("UNRESOLVED");
        let a = ToolAnswer {
            tool: "measure".into(),
            diagnostics: wm_provider::Diagnostics::from_payload(&v),
            payload: v,
            is_error: false,
            content: Vec::new(),
        };
        let out = wrap_without_extent(&a, json!({}), &harness(), &json!({}));
        assert_eq!(out["status"], "refused", "{out}");
        assert!(out["warnings"]
            .as_array()
            .expect("w")
            .iter()
            .any(|w| w.as_str().unwrap_or("").contains("UNRESOLVED")));
    }

    /// t4-009: the truncation was said in three value fields and no warning,
    /// and a user summed the three bodies listed of twenty-five.
    #[test]
    fn a_truncated_body_list_is_said_in_warnings_as_well_as_in_the_value() {
        let out = with_truncation_warning(
            json!({"status": "ok", "warnings": [], "value": {"complete": false, "bodies_listed": 3, "bodies_omitted": 22, "count": 25}}),
        );
        let w = out["warnings"].as_array().expect("w");
        assert_eq!(w.len(), 1, "{out}");
        assert!(
            w[0].as_str().expect("s").contains("3 of 25 bodies"),
            "{out}"
        );
        let out = with_truncation_warning(
            json!({"status": "ok", "warnings": [], "value": {"complete": true, "bodies_listed": 3, "bodies_omitted": 0, "count": 3}}),
        );
        assert!(
            out["warnings"].as_array().expect("w").is_empty(),
            "a complete list says nothing extra"
        );
    }

    #[test]
    fn a_section_is_ok_with_its_cut_lifted_into_the_models_frame() {
        let a = captured("section");
        assert!(
            a.bbox().is_none(),
            "the control: a 2-D bbox reads as none to the extent rule"
        );
        let plane = Plane {
            axis: Axis::Z,
            offset_mm: 5.0,
        };
        let out = wrap_section(&a, json!({"cut": true}), &harness(), &json!({}), &plane);
        assert_eq!(out["status"], "ok", "{out}");
        let b = &out["subject"]["bbox"];
        assert_eq!(b[0][2], 5.0, "zero thick at the plane: {b}");
        assert_eq!(b[1][2], 5.0);
        assert!(
            b[1][0].as_f64().expect("x") > b[0][0].as_f64().expect("x"),
            "the in-plane box has extent: {b}"
        );
    }
}
