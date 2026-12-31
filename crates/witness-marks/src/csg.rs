//! Layer 1b on the wire: the construction tree, where the operations live.
//!
//! # The class this serves
//!
//! §09's G, **feature collision**: two correct features whose positions
//! collide. Eight incidents with a sharp mechanical definition, which is why
//! the roadmap puts this layer before the rest -- it is the cheapest honest
//! test of whether the spec's class-to-layer mapping survives contact.
//!
//! # Why the dump and not the mesh
//!
//! Every Layer 1 call runs on the RESULT. In a mesh a feature sheared in half
//! by a cut and a feature drawn that way are the same triangles; class G lives
//! in the OPERATIONS, and the dump is where the operations are.
//!
//! # THE TREE IS A PROVIDER OUTPUT, WHICH IS NOT WHAT THIS PROJECT BELIEVED
//!
//! This layer was reported blocked here on the grounds that `csg.*` needs the
//! kernel's internals -- spec §10 test 5, the falsifier that would mean
//! Witness Marks cannot sit above an MCP surface. Measured 2026-12-30 by
//! asking the pinned provider instead of reading it: `export_model` with
//! `output_format: "csg"` answers `success: true` and writes the evaluated
//! dump, in exactly the grammar `wm_csg::tree` parses. The report was reasoned
//! from what the layer NEEDS and never put to the provider; the test stands
//! unfired and this layer is ordinary wiring.
//!
//! # THIS LAYER DOES NOT FIT, AND THE PROSE IS NOT WHY
//!
//! These four tools cost 2,303 bytes and the surface has 965 free against its
//! 20,000 cap. They were cut to one-line glosses first; that bought 800 bytes
//! and still did not fit, and it was the wrong instinct anyway. Measured
//! 2026-12-30: the five largest tools hold 8,862 bytes of the surface and
//! almost none of it is explanation -- `proc.declare` is 2,492 bytes with
//! ZERO field prose, and `claim.verify`, `claim.dominance` and `claim.fanout`
//! each carry exactly 449, the tell that `claim_schema()` is inlined five
//! times and `inputs_schema()` six. Neither of those two schemas has padding
//! in it. The surface is full of REPETITION, not verbosity.
//!
//! So the descriptions here are the house-style ones, and the layer waits on
//! the budget rather than paying for it in guidance. See `budget.rs`.
//!
//! # A PATH, NOT A FEATURE NAME
//!
//! The spec writes these tools as `csg.eats(h, feature)`. There is no resolver
//! from a human feature name to a tree node in this tree, and inventing one
//! here would be a name in `tools/list` that answers by guessing. The wire
//! takes the crate's own address -- child indices from the root -- and
//! `csg.operations` exists to hand those out. When a resolver lands, the
//! `feature` spelling can arrive beside `path` rather than instead of it.

use serde::Deserialize;
use serde_json::{json, Value};
use wm_csg::bbox::{bbox_at, Bbox};
use wm_csg::coincident;
use wm_csg::derive::literal_bindings;
use wm_csg::eats;
use wm_csg::flank::{self, Dir, Flank};
use wm_csg::tree::{self, Node};

use crate::claims::{model_of, ok, refused, tool, with_provider};

fn dir_of(name: &str) -> Result<Dir, String> {
    match name {
        "-x" => Ok(Dir::NegX),
        "+x" => Ok(Dir::PosX),
        "-y" => Ok(Dir::NegY),
        "+y" => Ok(Dir::PosY),
        "-z" => Ok(Dir::NegZ),
        "+z" => Ok(Dir::PosZ),
        other => Err(format!(
            "the direction {other:?} is not one of -x +x -y +y -z +z"
        )),
    }
}

fn bbox_json(b: &Bbox) -> Value {
    match b {
        // `exact` TRAVELS WITH THE BOX. A false one is an upper bound the
        // geometry may not fill, and a caller comparing two boxes for a
        // collision needs to know which of them is a guarantee.
        Bbox::Known { lo, hi, exact } => json!({"lo": lo, "hi": hi, "exact": exact}),
        // UNKNOWN IS NOT ZERO, AND IT CARRIES ITS REASON. A node whose extent
        // the parser cannot work out -- an unrecognized operation, a hull it
        // did not follow -- has no box, and a caller that read [0,0,0] for one
        // would place it at the origin. The crate says WHY it could not bound
        // the node; passing `true` instead would throw that away and leave the
        // caller to guess between "not supported" and "not computable".
        Bbox::Unknown(why) => json!({"unknown": why}),
        Bbox::Empty => json!({"empty": true}),
    }
}

const AXES: [&str; 3] = ["x", "y", "z"];

fn boundary_json(b: &coincident::Boundary) -> Value {
    json!({
        "path": b.path,
        "op": b.op,
        // Named as well as numbered: "cube at [0, 1], max z" is what a reader
        // of the answer can find again in the tree, and the crate already
        // knows how to say it.
        "face": b.name(),
        "axis": AXES[b.axis.min(2)],
        "low": b.low,
        "value": b.value,
    })
}

/// The dump, fetched over the provider's own surface and parsed.
///
/// The provider writes the file; this reads it. Both halves can fail in ways a
/// caller has to be able to tell apart, so each failure says which it was.
fn tree_of(model: &str) -> Result<Node, String> {
    let out = std::env::temp_dir().join(format!(
        "wm-csg-{}-{}.csg",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let answer = with_provider(|p| {
        p.call(
            "export_model",
            json!({
                "scad_file": model,
                "output_format": "csg",
                "output_path": out.to_string_lossy(),
            }),
        )
    })?
    .map_err(|e| format!("the provider could not be asked for a csg dump: {e}"))?;

    // ERRORS REFUSE; WARNINGS DO NOT. A deprecation notice or an echo line
    // comes back beside a dump that is perfectly parseable, and refusing on one
    // would throw away an answer the provider gave.
    if answer.is_error || !answer.diagnostics.errors.is_empty() {
        return Err(format!(
            "the provider refused to export {model} as csg: {}",
            answer
                .diagnostics
                .errors
                .first()
                .cloned()
                .unwrap_or_else(|| "no reason given".into())
        ));
    }
    let text = std::fs::read_to_string(&out).map_err(|e| {
        format!(
            "the provider reported a successful csg export to {} and that file could \
             not be read: {e}. The export and the read are two steps and this is the \
             second one.",
            out.display()
        )
    })?;
    let _ = std::fs::remove_file(&out);
    tree::parse(&text).map_err(|e| format!("the csg dump at {} did not parse: {e}", out.display()))
}

pub fn tools() -> Value {
    json!([
        tool("csg.operations",
             "The construction tree as the kernel evaluated it: every node's op, its path from the root as child indices, and its bounding box. The path is how the other tools in this layer are addressed, so this is the one to call first. A node whose extent could not be worked out reports WHY rather than a box, because a caller that read zeros for one would place it at the origin.",
             json!({"type":"object","required":["model"],"properties":{
                 "model":{"type":"string"},
                 "op":{"type":"string","description":"list only nodes with this operation name."}}})),
        tool("csg.eats",
             "Which subtractions remove material from the node at this path. A subtrahend is any child of a difference after the first, and only a difference the node is actually INSIDE can reach it -- a cut elsewhere does not, however much its box overlaps.",
             json!({"type":"object","required":["model","path"],"properties":{
                 "model":{"type":"string"},
                 "path":{"type":"array","items":{"type":"integer","minimum":0},
                     "description":"child indices from the root, as csg.operations reports them."}}})),
        tool("csg.flank",
             "The material between a feature's face and the nearest void: a probe box immediately outboard of that face, measured against its own capacity. Reported as a FRACTION, since a volume alone has no scale -- 52.8 of 52.8 is an intact flank and 52.8 of 500 is mostly air.",
             json!({"type":"object","required":["model","path","dir","depth_mm"],"properties":{
                 "model":{"type":"string"},
                 "path":{"type":"array","items":{"type":"integer","minimum":0}},
                 "dir":{"enum":["-x","+x","-y","+y","-z","+z"]},
                 "depth_mm":{"type":"number","description":"how far outboard to look. The answer names it, so a flank checked to 2 mm is never reported as clear to 10."}}})),
        tool("csg.coincident",
             "Boundary pairs from different branches of the tree that land on the same plane within a tolerance -- two correct features whose positions collide. Ancestors are skipped: a child flush with its parent's face coincides by construction and reporting those buries the finding. A derivation means one parameter reached both, which is the dangerous kind.",
             json!({"type":"object","required":["model"],"properties":{
                 "model":{"type":"string"},
                 "tol_mm":{"type":"number","description":"how close counts as the same plane. Defaults to 0.001."}}})),
    ])
}

pub fn call(name: &str, args: &Value) -> Option<Result<Value, (i64, String)>> {
    Some(match name {
        "csg.operations" => csg_operations(args),
        "csg.eats" => csg_eats(args),
        "csg.flank" => csg_flank(args),
        "csg.coincident" => csg_coincident(args),
        _ => return None,
    })
}

#[derive(Deserialize)]
struct WirePath {
    path: Vec<usize>,
}

fn path_of(args: &Value) -> Result<Vec<usize>, (i64, String)> {
    let w: WirePath =
        serde_json::from_value(args.clone()).map_err(|e| (-32602i64, format!("path: {e}")))?;
    Ok(w.path)
}

/// Walk the tree, emitting one row per node with its own path.
fn rows(n: &Node, path: Vec<usize>, want: Option<&str>, out: &mut Vec<Value>) {
    if want.is_none_or(|w| n.op == w) {
        out.push(json!({
            "path": path,
            "op": n.op,
            "bbox": bbox_json(&wm_csg::bbox::bbox(n)),
        }));
    }
    for (i, c) in n.children.iter().enumerate() {
        let mut p = path.clone();
        p.push(i);
        rows(c, p, want, out);
    }
}

fn csg_operations(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let root = match tree_of(&model) {
        Ok(r) => r,
        Err(why) => return Ok(refused(why)),
    };
    let want = args.get("op").and_then(Value::as_str);
    let mut out = Vec::new();
    rows(&root, Vec::new(), want, &mut out);
    Ok(ok(json!({"nodes": out, "count": out.len()})))
}

fn csg_eats(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let path = path_of(args)?;
    let root = match tree_of(&model) {
        Ok(r) => r,
        Err(why) => return Ok(refused(why)),
    };
    match eats::eats(&root, &path) {
        Err(why) => Ok(refused(why)),
        Ok(found) => Ok(ok(json!({
            "eaten_by": found.iter().map(|e| json!({
                "op": e.op,
                "path": e.path,
                "difference_at": e.difference_at,
                "overlap": bbox_json(&e.overlap),
            })).collect::<Vec<_>>(),
            "count": found.len(),
        }))),
    }
}

fn csg_flank(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let path = path_of(args)?;
    let dir = match args.get("dir").and_then(Value::as_str) {
        Some(d) => match dir_of(d) {
            Ok(d) => d,
            Err(why) => return Ok(refused(why)),
        },
        None => return Err((-32602i64, "dir is required".to_string())),
    };
    let depth = args
        .get("depth_mm")
        .and_then(Value::as_f64)
        .ok_or((-32602i64, "depth_mm is required".to_string()))?;

    let root = match tree_of(&model) {
        Ok(r) => r,
        Err(why) => return Ok(refused(why)),
    };
    let Some(at) = bbox_at(&root, &path) else {
        return Ok(refused(format!(
            "no node at path {path:?}; csg.operations lists the paths this tree has"
        )));
    };
    let probe = match flank::probe_outboard(&at, dir, depth) {
        Ok(p) => p,
        Err(why) => return Ok(refused(why)),
    };

    // THE PROBE IS A BOX, NOT A MEASUREMENT. `probe_outboard` says where to
    // look; what is actually there comes from the provider intersecting that
    // box with the model, which is a second round trip and the reason this
    // tool is the only one in the layer that needs one.
    let scad = format!(
        "intersection() {{ import(\"{}\"); {} }}",
        model.replace('"', "\\\""),
        probe.scad()
    );
    let answer = match with_provider(|p| p.measure(&scad)) {
        Ok(Ok(a)) => a,
        Ok(Err(e)) => {
            return Ok(refused(format!(
                "the probe could not be measured: {e}. The box is known; what is in it is not."
            )))
        }
        Err(e) => {
            return Ok(refused(format!(
                "the probe could not be measured: {e}. The box is known; what is in it is not."
            )))
        }
    };
    let Some(volume) = answer
        .payload
        .get("volume")
        .and_then(Value::as_f64)
        .or_else(|| {
            answer
                .payload
                .get("mass_properties")
                .and_then(|m| m.get("volume"))
                .and_then(Value::as_f64)
        })
    else {
        return Ok(refused(
            "the provider measured the probe and reported no volume, so the flank is \
             UNREAD rather than absent"
                .to_string(),
        ));
    };
    match flank::read(&probe, volume, 1e-6) {
        Err(why) => Ok(refused(why)),
        Ok(verdict) => Ok(ok(json!({
            "flank": match verdict {
                Flank::Absent => json!({"state": "absent"}),
                Flank::Full => json!({"state": "full"}),
                Flank::Partial(f) => json!({"state": "partial", "filled": f}),
            },
            "probe": {"lo": probe.lo, "hi": probe.hi, "capacity": probe.capacity},
            "measured": volume,
            // SAID OUT LOUD, because a flank checked to 2 mm that reads clear
            // is not a flank that is clear.
            "checked_to_mm": depth,
        }))),
    }
}

fn csg_coincident(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let tol = args.get("tol_mm").and_then(Value::as_f64).unwrap_or(0.001);
    if !tol.is_finite() || tol < 0.0 {
        return Ok(refused(format!(
            "a tolerance must be finite and non-negative, got {tol}"
        )));
    }
    let root = match tree_of(&model) {
        Ok(r) => r,
        Err(why) => return Ok(refused(why)),
    };
    // The bindings come from the model's own source: a coincidence that traces
    // to one literal both features were derived from is a different finding
    // from two numbers that happen to agree.
    let source = std::fs::read_to_string(&model)
        .map_err(|e| (-32602i64, format!("model {model:?} could not be read: {e}")))?;
    let bindings = literal_bindings(&source);
    let found = coincident::coincidences(&root, &bindings, tol);
    Ok(ok(json!({
        "pairs": found.iter().map(|c| json!({
            "a": boundary_json(&c.a),
            "b": boundary_json(&c.b),
            "value": c.value,
            // THE DERIVATIONS ARE THE FINDING, not a footnote to it. Two
            // numbers that happen to agree are a coincidence somebody can
            // change; one parameter reaching two places is a collision that
            // moves when the parameter does, which is the class G shape.
            "derivations": c.derivations.iter().map(|d| json!({
                "expr": d.expr,
                "from": d.from,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "count": found.len(),
        "tol_mm": tol,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tree with a known shape, so paths can be asserted rather than guessed.
    fn tree() -> Node {
        let leaf = |op: &str| Node {
            modifier: None,
            op: op.to_string(),
            args: Default::default(),
            children: vec![],
        };
        Node {
            modifier: None,
            op: "difference".into(),
            args: Default::default(),
            children: vec![
                leaf("cube"),
                Node {
                    modifier: None,
                    op: "multmatrix".into(),
                    args: Default::default(),
                    children: vec![leaf("cylinder")],
                },
            ],
        }
    }

    /// EVERY NODE WITH ITS OWN PATH, because the path is this layer's address.
    ///
    /// `csg.operations` exists to hand out the addresses the other three tools
    /// take, so a walk that numbered them wrong would make every later call
    /// point at the wrong node while answering confidently.
    #[test]
    fn the_walk_gives_every_node_its_own_path() {
        let mut out = Vec::new();
        rows(&tree(), Vec::new(), None, &mut out);
        let seen: Vec<(String, Vec<i64>)> = out
            .iter()
            .map(|r| {
                (
                    r["op"].as_str().expect("an op").to_string(),
                    r["path"]
                        .as_array()
                        .expect("a path")
                        .iter()
                        .map(|v| v.as_i64().expect("an index"))
                        .collect(),
                )
            })
            .collect();
        assert_eq!(
            seen,
            vec![
                ("difference".to_string(), vec![]),
                ("cube".to_string(), vec![0]),
                ("multmatrix".to_string(), vec![1]),
                ("cylinder".to_string(), vec![1, 0]),
            ],
            "the root is the empty path and a child's path is its parent's plus its index"
        );
    }

    /// Filtering by op must not renumber what survives.
    ///
    /// The paths are positions in the WHOLE tree. A filter that numbered only
    /// the matches would hand out addresses that resolve to different nodes,
    /// which is worse than not filtering at all.
    #[test]
    fn filtering_by_op_keeps_the_paths_of_the_whole_tree() {
        let mut out = Vec::new();
        rows(&tree(), Vec::new(), Some("cylinder"), &mut out);
        assert_eq!(out.len(), 1, "one cylinder: {out:?}");
        assert_eq!(
            out[0]["path"],
            json!([1, 0]),
            "its address in the whole tree, not its index among the matches"
        );
    }

    /// UNKNOWN CARRIES ITS REASON, and `exact` travels with a known box.
    ///
    /// A caller comparing two boxes for a collision needs to know which of them
    /// is a guarantee and which is an upper bound, and a node that could not be
    /// bounded needs to say why rather than read as a point at the origin.
    #[test]
    fn a_box_says_whether_it_is_exact_and_why_it_is_unknown() {
        let known = bbox_json(&Bbox::Known {
            lo: [0.0, 0.0, 0.0],
            hi: [1.0, 2.0, 3.0],
            exact: false,
        });
        assert_eq!(
            known["exact"], false,
            "an upper bound must not pass for a measurement: {known}"
        );

        let why = "hull of something this parser does not follow";
        let unknown = bbox_json(&Bbox::Unknown(why.to_string()));
        assert_eq!(
            unknown["unknown"], why,
            "the reason is the answer; `true` would leave the caller guessing: {unknown}"
        );
        assert!(
            unknown.get("lo").is_none(),
            "and it must carry no coordinates at all: {unknown}"
        );

        let empty = bbox_json(&Bbox::Empty);
        assert_eq!(empty["empty"], true, "{empty}");
        assert!(
            empty.get("unknown").is_none(),
            "empty and unbounded are different findings: {empty}"
        );
    }

    /// The six directions, and a refusal that names them.
    #[test]
    fn a_direction_outside_the_six_is_refused_by_name() {
        for d in ["-x", "+x", "-y", "+y", "-z", "+z"] {
            assert!(dir_of(d).is_ok(), "{d} is one of the six");
        }
        let why = dir_of("up").expect_err("not a direction");
        assert!(
            why.contains("-x") && why.contains("+z"),
            "a refusal has to say what the six are: {why}"
        );
    }

    /// A boundary names the face a reader can find again.
    #[test]
    fn a_boundary_names_its_face_and_its_axis() {
        let b = coincident::Boundary {
            path: vec![1, 0],
            op: "cylinder".into(),
            axis: 2,
            low: false,
            value: 12.0,
        };
        let j = boundary_json(&b);
        assert_eq!(j["axis"], "z", "named, not numbered: {j}");
        assert_eq!(j["low"], false);
        let face = j["face"].as_str().expect("a face");
        assert!(
            face.contains("cylinder") && face.contains("max") && face.contains('z'),
            "the face has to be findable in the tree from its own description: {face}"
        );
    }

    /// CONTROL: this layer must not answer for a name it does not own.
    ///
    /// The dispatch chain gives a name to the first layer that claims it, so a
    /// layer claiming a foreign name would silently shadow the layer that owns
    /// it.
    #[test]
    fn a_name_from_another_layer_is_not_claimed() {
        assert!(
            call("asm.fits", &json!({})).is_none(),
            "asm.fits belongs to Layer 2"
        );
        assert!(call("nobody.owns.this", &json!({})).is_none());
        for name in ["csg.operations", "csg.eats", "csg.flank", "csg.coincident"] {
            assert!(
                call(name, &json!({})).is_some(),
                "{name} is advertised by this layer and must be dispatched by it"
            );
        }
    }
}
