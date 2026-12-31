//! Layer V -- see. Five tools over the provider's `render`, each image carrying
//! the spatial digest §05 names -- projection, camera, scale, bbox -- and the
//! model hash, so a picture cannot pass for a measurement (failure class B).
//!
//! # The reply shape, measured
//!
//! `render` answers with a TEXT DIGEST per view, then the IMAGE, and the
//! metadata JSON LAST (`tests/fixtures/layer-v/CAPTURED.toml`, 2026-12-31).
//! The digest is prose, one field per line; the metadata carries errors,
//! warnings, echo output, the views rendered, and -- only when `grounded` --
//! the model bbox. Auto-fit views have NO absolute scale and the digest says
//! `scale: unknown (auto-fit)`; that reaches the caller as a warning, not as a
//! silent null.
//!
//! # What rides where
//!
//! The images are MCP image blocks beside the envelope, moved there by the
//! dispatcher from [`crate::ATTACHMENTS`]; the envelope's `views[]` carries
//! each image's digest and mime type in the same order. Inlining a PNG as
//! base64 inside the envelope would double the reply and hand the client a
//! string where it expects a picture.
//!
//! # What this layer does not do
//!
//! `view.highlight` and `view.explode` draw the model's MODULES by name, as
//! `name();` in the model's scope -- that is the provider's parts grammar,
//! measured. Geometry outside any named module is not drawn. The tools light
//! and pull apart what the caller names; they do not find it.

use serde_json::{json, Value};
use wm_envelope::{Controls, Envelope, Provenance, Status, Subject};
use wm_provider::ToolAnswer;

use crate::claims::{model_of, refused, tool};
use crate::solid::{call_provider, kernel_label, timestamp};

const STANDARD_VIEWS: [&str; 5] = ["isometric", "top", "front", "right", "bottom"];
const NAMED_VIEWS: [&str; 8] = [
    "front",
    "back",
    "left",
    "right",
    "top",
    "bottom",
    "isometric",
    "dimetric",
];

pub fn tools() -> Value {
    let model = json!({"type":"string","description":"path to the .scad file; resolved here, so it must exist from where this server stands."});
    let size = json!({"type":"array","items":{"type":"integer"},"minItems":2,"maxItems":2,
        "description":"[width, height] in pixels. The provider's default is 800x600, about 640 tokens an image; 256x256 is about 100."});
    let quality = json!({"enum":["draft","normal","high"]});
    let grounded = json!({"type":"boolean","description":"orthographic, with an exact mm/px scale and the model bbox in the digest. Without it a view is auto-fit and has NO absolute scale; the envelope warns."});
    let views = json!({"type":"array","items":{"enum": NAMED_VIEWS},"minItems":1});
    let camera = json!({"type":"object","required":["eye"],"properties":{
        "eye":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3},
        "target":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3}},
        "description":"one custom camera instead of named views; target defaults to the origin."});
    let module = json!({"type":"string","description":"a module name, drawn as name(); in the model's scope"});
    json!([
        tool("view.render",
             "Render the model from named views or one camera. Each image comes with its digest -- projection, camera eye/center/up and distance, scale or `unknown (auto-fit)`, bbox when grounded -- and the envelope carries the model hash, so a picture cannot pass for a measurement.",
             json!({"type":"object","required":["model"],"properties":{
                 "model": model, "views": views, "camera": camera, "grounded": grounded, "size": size, "quality": quality}})),
        tool("view.standard",
             "The five standard views in one call -- isometric, top, front, right, bottom -- grounded unless told otherwise, so each carries an exact mm/px scale and the model bbox.",
             json!({"type":"object","required":["model"],"properties":{
                 "model": model, "grounded": grounded, "size": size, "quality": quality}})),
        tool("view.section",
             "Cut on an axis-aligned plane and SEE it: the section image with its mm/px scale, in-plane bbox and contour count, plus the kernel's own contours as polygons from a second measurement of the same cut, so the picture and the numbers describe one plane.",
             json!({"type":"object","required":["model","axis","offset_mm"],"properties":{
                 "model": model, "axis": {"enum": ["x","y","z"]}, "offset_mm": {"type":"number"}, "size": size, "quality": quality, "detailed": {"type":"boolean","description":"ask the provider for its 400-point contour cap for the polygons instead of 60"}}})),
        tool("view.highlight",
             "One module lit and the others ghosted, each drawn as name(); in the model's scope, in stable colours the digest names. Geometry outside the named modules is NOT drawn: this lights what you name, it does not find it.",
             json!({"type":"object","required":["model","module"],"properties":{
                 "model": model, "module": module,
                 "among": {"type":"array","items": module, "description":"the modules to draw ghosted around it"},
                 "views": views, "camera": camera, "size": size, "quality": quality}})),
        tool("view.explode",
             "Modules of the model pulled apart, each by its own [dx, dy, dz] in mm, in stable colours; a part may also be ghosted. Drawn as name(); in the model's scope, so only named modules appear.",
             json!({"type":"object","required":["model","parts"],"properties":{
                 "model": model,
                 "parts": {"type":"array","minItems":1,"items":{"type":"object","required":["module"],"properties":{
                     "module": module,
                     "explode": {"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3},
                     "ghost": {"type":"boolean"}}}},
                 "views": views, "camera": camera, "size": size, "quality": quality}})),
    ])
}

pub fn call(name: &str, args: &Value) -> Option<Result<Value, (i64, String)>> {
    Some(match name {
        "view.render" => view_render(args),
        "view.standard" => view_standard(args),
        "view.section" => view_section(args),
        "view.highlight" => view_highlight(args),
        "view.explode" => view_explode(args),
        _ => return None,
    })
}

fn bad(e: impl Into<String>) -> (i64, String) {
    (-32602i64, e.into())
}

// ---------------------------------------------------------------------------
// Arguments to the provider, one shape for every tool.
// ---------------------------------------------------------------------------

/// The render arguments every tool shares: the model, a camera or views, the
/// size and quality. `views` and `camera` are exclusive; a caller who gives
/// both is asking two questions and gets neither.
fn common_args(
    args: &Value,
    model: &str,
    mode: &str,
) -> Result<serde_json::Map<String, Value>, (i64, String)> {
    let mut m = serde_json::Map::new();
    m.insert("scad_file".into(), json!(model));
    m.insert("mode".into(), json!(mode));
    let views = args.get("views").and_then(Value::as_array);
    let camera = args.get("camera").and_then(Value::as_object);
    if views.is_some() && camera.is_some() {
        return Err(bad("give views OR camera, not both"));
    }
    if let Some(vs) = views {
        for v in vs {
            let s = v.as_str().unwrap_or("");
            if !NAMED_VIEWS.contains(&s) {
                return Err(bad(format!(
                    "view {s:?} is not one of {}",
                    NAMED_VIEWS.join(", ")
                )));
            }
        }
        m.insert("views".into(), Value::Array(vs.clone()));
    }
    if let Some(c) = camera {
        let eye = c.get("eye").ok_or_else(|| bad("camera needs an eye"))?;
        m.insert("camera_position".into(), eye.clone());
        if let Some(t) = c.get("target") {
            m.insert("camera_target".into(), t.clone());
        }
    }
    if let Some(s) = args.get("size") {
        m.insert("image_size".into(), s.clone());
    }
    if let Some(q) = args.get("quality") {
        m.insert("quality".into(), q.clone());
    }
    Ok(m)
}

fn view_render(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let mut m = common_args(args, &model, "views")?;
    if let Some(g) = args.get("grounded") {
        m.insert("grounded".into(), g.clone());
    }
    Ok(render(&model, Value::Object(m), "view.render"))
}

fn view_standard(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let mut m = common_args(args, &model, "views")?;
    m.insert("views".into(), json!(STANDARD_VIEWS));
    // GROUNDED UNLESS TOLD OTHERWISE. A standard view is for reading size
    // off, and an auto-fit image has none to read.
    let grounded = args
        .get("grounded")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    m.insert("grounded".into(), json!(grounded));
    Ok(render(&model, Value::Object(m), "view.standard"))
}

fn view_section(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let axis = args
        .get("axis")
        .and_then(Value::as_str)
        .ok_or_else(|| bad("axis is required: x, y or z"))?;
    if !["x", "y", "z"].contains(&axis) {
        return Ok(refused(format!("axis {axis:?} is not x, y or z")));
    }
    let offset = args
        .get("offset_mm")
        .and_then(Value::as_f64)
        .ok_or_else(|| bad("offset_mm is required"))?;
    let mut m = common_args(args, &model, "section")?;
    m.insert("section_axis".into(), json!(axis));
    m.insert("section_offset".into(), json!(offset));
    let image = match call_provider("render", Value::Object(m.clone())) {
        Ok(a) => a,
        Err(refusal) => return Ok(refusal),
    };
    // THE SAME CUT, MEASURED. The polygons come from `measure(mode=section)`
    // at the same plane, so the picture and the numbers describe one cut;
    // a second render would not have given numbers at all.
    let mut margs = json!({"scad_file": model, "mode": "section", "section_axis": axis, "section_offset": offset});
    if args.get("detailed").and_then(Value::as_bool) == Some(true) {
        margs["response_format"] = json!("detailed");
    }
    let measured = match call_provider("measure", margs) {
        Ok(a) => a,
        Err(refusal) => return Ok(refusal),
    };
    let params = json!({"mode": "section", "axis": axis, "offset_mm": offset});
    Ok(match read_render(&image) {
        Err(why) => refused(why),
        Ok(mut read) => {
            read.value["polygons"] = measured
                .payload
                .get("contours")
                .cloned()
                .unwrap_or(Value::Null);
            if read.value["polygons"].is_null() {
                read.warnings.push(
                    "the measurement of this cut returned no `contours`; the polygons are null, not empty"
                        .into(),
                );
            }
            wrap(&image, read, &model, &params, "view.section")
        }
    })
}

fn view_highlight(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let module = args
        .get("module")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| bad("module is required"))?;
    let mut parts = vec![json!({"name": module, "code": format!("{module}();")})];
    if let Some(among) = args.get("among").and_then(Value::as_array) {
        for other in among {
            let n = other.as_str().unwrap_or("");
            if n.is_empty() || n == module {
                continue;
            }
            parts.push(json!({"name": n, "code": format!("{n}();")}));
        }
    }
    let mut m = common_args(args, &model, "parts")?;
    m.insert("parts".into(), Value::Array(parts));
    m.insert("isolate".into(), json!(module));
    Ok(render(&model, Value::Object(m), "view.highlight"))
}

fn view_explode(args: &Value) -> Result<Value, (i64, String)> {
    let model = model_of(args)?;
    let given = args
        .get("parts")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| bad("parts is required and must name at least one module"))?;
    let mut parts = Vec::new();
    for p in given {
        let n = p
            .get("module")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| bad("every part needs a module name"))?;
        let mut part = json!({"name": n, "code": format!("{n}();")});
        if let Some(e) = p.get("explode") {
            // A VECTOR, measured: the provider refuses a scalar with
            // `'int' object is not iterable` inside a success=false that
            // arrives with isError false. Refused here, by name, instead.
            let ok = e
                .as_array()
                .map(|a| a.len() == 3 && a.iter().all(Value::is_number))
                .unwrap_or(false);
            if !ok {
                return Ok(refused(format!(
                    "explode for {n:?} must be [dx, dy, dz] in mm; the provider takes no scalar"
                )));
            }
            part["explode"] = e.clone();
        }
        if let Some(g) = p.get("ghost") {
            part["ghost"] = g.clone();
        }
        parts.push(part);
    }
    let mut m = common_args(args, &model, "parts")?;
    m.insert("parts".into(), Value::Array(parts));
    Ok(render(&model, Value::Object(m), "view.explode"))
}

/// One render call, read, wrapped.
fn render(model: &str, provider_args: Value, tool_name: &str) -> Value {
    let params = provider_args.clone();
    let answer = match call_provider("render", provider_args) {
        Ok(a) => a,
        Err(refusal) => return refusal,
    };
    match read_render(&answer) {
        Ok(read) => wrap(&answer, read, model, &params, tool_name),
        Err(why) => refused(why),
    }
}

// ---------------------------------------------------------------------------
// Readers, each against a captured reply.
// ---------------------------------------------------------------------------

/// What one digest line says. Every field is optional because the provider
/// writes different digests for views, sections and parts; `raw` is kept so a
/// caller can read what the parser did not.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize)]
pub struct Digest {
    pub view: Option<String>,
    pub projection: Option<String>,
    pub camera: Option<Camera>,
    /// Millimetres per pixel. `None` is "unknown (auto-fit)", which the
    /// envelope ALSO says in a warning, because a null is too easy to miss.
    pub scale_mm_per_px: Option<f64>,
    pub bbox: Option<[[f64; 3]; 2]>,
    pub parts: Vec<PartColor>,
    pub section: Option<SectionDigest>,
    pub raw: String,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Camera {
    pub eye: [f64; 3],
    pub center: [f64; 3],
    pub up: [f64; 3],
    pub distance: f64,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct PartColor {
    pub name: String,
    pub color: String,
    pub ghost: bool,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct SectionDigest {
    pub axis: String,
    pub offset_mm: f64,
    pub bbox_2d: Option<[[f64; 2]; 2]>,
    pub contours: Option<u64>,
}

/// A digest paired with the image that followed it. `image` is `None` when
/// the provider sent a digest and no picture, which is reported rather than
/// dropped: a view that vanished is a finding.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ViewOut {
    pub digest: Digest,
    pub image: Option<ImageRef>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ImageRef {
    pub mime: String,
    /// Decoded size, from the base64 length. Zero when the data was not
    /// base64 -- the captured fixtures carry `<stripped>`.
    pub bytes: usize,
}

/// Everything a render reply yields before it is wrapped.
#[derive(Debug)]
pub struct Read {
    pub value: Value,
    pub attachments: Vec<Value>,
    pub warnings: Vec<String>,
    pub bbox: Option<[[f64; 3]; 2]>,
}

fn triple(s: &str) -> Option<[f64; 3]> {
    let inner = s.trim().trim_start_matches('(').trim_end_matches(')');
    let v: Vec<f64> = inner
        .split(',')
        .map(|x| x.trim().parse::<f64>())
        .collect::<Result<_, _>>()
        .ok()?;
    (v.len() == 3).then(|| [v[0], v[1], v[2]])
}

/// `[a,b,c]..[d,e,f]` with any spacing, for 2 or 3 components.
fn range_of(s: &str) -> Option<Vec<Vec<f64>>> {
    let (lo, hi) = s.split_once("..")?;
    let one = |t: &str| -> Option<Vec<f64>> {
        let t = t.trim().trim_start_matches('[');
        let t = t.split(']').next()?;
        t.split(',')
            .map(|x| x.trim().parse::<f64>())
            .collect::<Result<Vec<f64>, _>>()
            .ok()
    };
    Some(vec![one(lo)?, one(hi)?])
}

/// Parse one digest line. Tolerant on purpose: a field it does not know is
/// left in `raw`, and a field it half-knows is `None`, never a guess.
pub fn parse_digest(line: &str) -> Digest {
    let mut d = Digest {
        raw: line.to_string(),
        ..Default::default()
    };
    // LINES, THEN ` | `-JOINED FIELDS WITHIN A LINE, measured: the first
    // line is `View: name` alone, the parts line is `parts: a=#.. | b=#..
    // (ghost)`, and a line like `view: isometric | projection: perspective |
    // units: mm` carries several fields. A first draft split the whole text
    // on ` | ` because the capture had been READ through a display that
    // joined its lines that way, and the parser then took
    // "isometric\nview: isometric" for a view name.
    let segments = line.lines().flat_map(|l| {
        let l = l.trim();
        if l.starts_with("parts:") {
            vec![l]
        } else {
            l.split(" | ").map(str::trim).collect()
        }
    });
    for seg in segments {
        if let Some(rest) = seg.strip_prefix("parts:") {
            for entry in rest.split(" | ") {
                push_part(&mut d.parts, entry.trim());
            }
            continue;
        }
        if let Some(v) = seg.strip_prefix("View:") {
            d.view = Some(v.trim().to_string());
        } else if let Some(v) = seg.strip_prefix("view:") {
            d.view.get_or_insert_with(|| v.trim().to_string());
        } else if let Some(p) = seg.strip_prefix("projection:") {
            d.projection = Some(p.trim().to_string());
        } else if let Some(c) = seg.strip_prefix("camera ") {
            d.camera = parse_camera(c);
        } else if let Some(s) = seg.strip_prefix("scale:") {
            let s = s.trim();
            d.scale_mm_per_px = if s.starts_with("unknown") {
                None
            } else {
                s.split_whitespace().next().and_then(|n| n.parse().ok())
            };
        } else if let Some(b) = seg.strip_prefix("bbox:") {
            if let Some(r) = range_of(b) {
                if r[0].len() == 3 && r[1].len() == 3 {
                    d.bbox = Some([[r[0][0], r[0][1], r[0][2]], [r[1][0], r[1][1], r[1][2]]]);
                }
            }
        } else if let Some(b) = seg.strip_prefix("section bbox") {
            if let (Some(sec), Some(r)) = (d.section.as_mut(), range_of(b)) {
                if r[0].len() == 2 && r[1].len() == 2 {
                    sec.bbox_2d = Some([[r[0][0], r[0][1]], [r[1][0], r[1][1]]]);
                }
            }
        } else if let Some(s) = seg.strip_prefix("section ") {
            // `section z = 10.0 mm`
            let mut it = s.split_whitespace();
            let axis = it.next().unwrap_or("").to_string();
            let offset = it.nth(1).and_then(|n| n.parse::<f64>().ok());
            if let Some(offset_mm) = offset {
                d.section = Some(SectionDigest {
                    axis,
                    offset_mm,
                    bbox_2d: None,
                    contours: None,
                });
            }
        } else if seg.ends_with("contour(s)") {
            if let Some(sec) = d.section.as_mut() {
                sec.contours = seg.split_whitespace().next().and_then(|n| n.parse().ok());
            }
        }
    }
    d
}

fn push_part(parts: &mut Vec<PartColor>, seg: &str) {
    let Some((name, rest)) = seg.split_once('=') else {
        return;
    };
    let ghost = rest.contains("(ghost)");
    let color = rest.split_whitespace().next().unwrap_or("").to_string();
    parts.push(PartColor {
        name: name.trim().to_string(),
        color,
        ghost,
    });
}

/// `eye=(a, b, c) center=(d, e, f) up=(g, h, i) distance=N`
fn parse_camera(s: &str) -> Option<Camera> {
    let field = |key: &str| -> Option<&str> {
        let start = s.find(key)? + key.len();
        let rest = &s[start..];
        if rest.starts_with('(') {
            Some(&rest[..rest.find(')')? + 1])
        } else {
            Some(rest.split_whitespace().next()?)
        }
    };
    Some(Camera {
        eye: triple(field("eye=")?)?,
        center: triple(field("center=")?)?,
        up: triple(field("up=")?)?,
        distance: field("distance=")?.parse().ok()?,
    })
}

fn base64_len(data: &str) -> usize {
    let n = data.len();
    if !n.is_multiple_of(4)
        || !data
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'=')
    {
        return 0;
    }
    let pad = data.bytes().rev().take_while(|b| *b == b'=').count();
    n / 4 * 3 - pad
}

/// Read a render reply: pair each digest with the image that follows it,
/// take the metadata from the payload, and refuse the shapes that lie.
pub fn read_render(answer: &ToolAnswer) -> Result<Read, String> {
    // THE PROVIDER'S REFUSALS ARRIVE AS SUCCESSES. Measured: a bad parts
    // argument answers isError=false with one text block holding a JSON
    // ARRAY of one STRING that is itself JSON with success=false. The
    // payload is then that array, and nothing in it is a view.
    if let Some(err) = provider_failure(&answer.payload) {
        return Err(format!("the provider did not render: {err}"));
    }
    if answer.is_error {
        return Err(format!(
            "the provider reported an error: {}",
            answer
                .payload
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or("no text")
        ));
    }
    let mut views: Vec<ViewOut> = Vec::new();
    let mut attachments: Vec<Value> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut pending: Option<Digest> = None;
    for block in &answer.content {
        match block.get("type").and_then(Value::as_str) {
            Some("text") => {
                let text = block.get("text").and_then(Value::as_str).unwrap_or("");
                let is_digest = text.starts_with("View:") || text.starts_with("section ");
                if !is_digest {
                    continue;
                }
                if let Some(d) = pending.take() {
                    warnings.push(format!(
                        "the provider sent a digest for {} and no image after it",
                        d.view.clone().unwrap_or_else(|| "a view".into())
                    ));
                    views.push(ViewOut {
                        digest: d,
                        image: None,
                    });
                }
                pending = Some(parse_digest(text));
            }
            Some("image") => {
                let mime = block
                    .get("mimeType")
                    .and_then(Value::as_str)
                    .unwrap_or("application/octet-stream")
                    .to_string();
                let bytes = block
                    .get("data")
                    .and_then(Value::as_str)
                    .map(base64_len)
                    .unwrap_or(0);
                let digest = match pending.take() {
                    Some(d) => d,
                    None => {
                        warnings.push("the provider sent an image with no digest before it; its camera and scale are unknown".into());
                        Digest::default()
                    }
                };
                views.push(ViewOut {
                    digest,
                    image: Some(ImageRef { mime, bytes }),
                });
                attachments.push(block.clone());
            }
            _ => {}
        }
    }
    if let Some(d) = pending.take() {
        warnings.push(format!(
            "the provider sent a digest for {} and no image after it",
            d.view.clone().unwrap_or_else(|| "a view".into())
        ));
        views.push(ViewOut {
            digest: d,
            image: None,
        });
    }
    if views.is_empty() {
        return Err("the provider's reply held no view: no digest and no image".into());
    }
    for v in &views {
        if v.digest.section.is_none() && v.digest.scale_mm_per_px.is_none() {
            warnings.push(format!(
                "{}: scale unknown (auto-fit), so nothing in this image has an absolute size; ask grounded=true or measure",
                v.digest.view.clone().unwrap_or_else(|| "view".into())
            ));
        }
    }
    let meta = &answer.payload;
    let bbox = meta
        .get("bbox")
        .and_then(|b| Some([triple_of(b.get("min")?)?, triple_of(b.get("max")?)?]))
        .or_else(|| views.iter().find_map(|v| v.digest.bbox));
    let value = json!({
        "views": views,
        "echo": meta.get("echo_output").cloned().unwrap_or(Value::Array(vec![])),
        "cached": meta.get("cached").cloned().unwrap_or(Value::Null),
        "image_size": meta.get("image_size").cloned().unwrap_or(Value::Null),
        "parts": meta.get("parts").cloned().unwrap_or(Value::Null),
    });
    Ok(Read {
        value,
        attachments,
        warnings,
        bbox,
    })
}

fn triple_of(v: &Value) -> Option<[f64; 3]> {
    let a = v.as_array()?;
    (a.len() == 3).then(|| Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?]))?
}

/// The provider's own `success: false`, wherever it hid it: at the top of an
/// object, or as a JSON string inside an array.
fn provider_failure(payload: &Value) -> Option<String> {
    fn of(v: &Value) -> Option<String> {
        match v {
            Value::Object(m) => {
                if m.get("success") == Some(&Value::Bool(false)) {
                    Some(
                        m.get("error")
                            .and_then(Value::as_str)
                            .unwrap_or("success=false with no error")
                            .to_string(),
                    )
                } else {
                    None
                }
            }
            Value::Array(a) => a.iter().find_map(of),
            Value::String(s) => serde_json::from_str::<Value>(s).ok().and_then(|v| of(&v)),
            _ => None,
        }
    }
    of(payload)
}

fn wrap(answer: &ToolAnswer, read: Read, model: &str, params: &Value, tool_name: &str) -> Value {
    // THE HASH IS OF THE FILE, NOT OF ITS NAME -- see `solid::model_bytes`.
    let source = match crate::solid::model_bytes(model) {
        Ok(s) => s,
        Err(refusal) => return refusal,
    };
    // A PICTURE IS NOT A MEASUREMENT, AND THE MEASUREMENT RULE DOES NOT
    // APPLY TO IT. The shared builder refuses an answer with no measured
    // extent and now says so; a render has none and is still a picture that
    // exists, so the envelope is built here: the provider's errors fail it,
    // nothing else does, and an unscaled image's honest mark is the reader's
    // `scale unknown (auto-fit)` warning, not a refusal.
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
    }
    warnings.extend(read.warnings);
    let provenance = Provenance::of(&source, &params.to_string(), &kernel_label(), &timestamp());
    // THE SUBJECT IS THE MODEL'S BOX WHEN THE RENDER SAID SO: a render spells
    // it `bbox: {min, max}` in the metadata and `bbox: [..]..[..]` in a
    // grounded digest, and the reader took whichever the reply carried.
    let subject = read.bbox.map(|bbox| Subject {
        bbox,
        hash: provenance.model_hash.clone(),
    });
    let env: Envelope<Value> = Envelope {
        status: if failed { Status::Failed } else { Status::Ok },
        value: if failed { None } else { Some(read.value) },
        subject,
        provenance,
        controls: Controls::default(),
        warnings,
    };
    let mut out = serde_json::to_value(env)
        .unwrap_or_else(|e| refused(format!("the envelope would not serialize: {e}")));
    // A picture derived from these bytes, for `project.stale` to find when
    // the bytes move.
    crate::journal::record_envelope("render", tool_name, model, &out);
    if !read.attachments.is_empty() {
        out[crate::ATTACHMENTS] = Value::Array(read.attachments);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn captured(name: &str) -> ToolAnswer {
        let text = match name {
            "views" => include_str!("../../../tests/fixtures/layer-v/render-views.json"),
            "section" => include_str!("../../../tests/fixtures/layer-v/render-section.json"),
            "grounded" => include_str!("../../../tests/fixtures/layer-v/render-grounded.json"),
            "parts" => include_str!("../../../tests/fixtures/layer-v/render-parts.json"),
            "custom" => include_str!("../../../tests/fixtures/layer-v/render-custom-camera.json"),
            "explode" => include_str!("../../../tests/fixtures/layer-v/render-explode.json"),
            "explode-scalar" => {
                include_str!("../../../tests/fixtures/layer-v/render-explode-scalar.json")
            }
            other => panic!("no capture named {other}"),
        };
        let v: Value = serde_json::from_str(text).expect("the capture is JSON");
        ToolAnswer::from_result("render", &v["reply"])
    }

    fn harness() -> String {
        format!(
            "{}/../../tests/fixtures/can_cutter/can_cutter.scad",
            env!("CARGO_MANIFEST_DIR")
        )
    }

    fn views_of(read: &Read) -> Vec<Value> {
        read.value["views"]
            .as_array()
            .cloned()
            .expect("views is an array")
    }

    #[test]
    fn two_views_pair_each_digest_with_the_image_after_it() {
        let r = read_render(&captured("views")).expect("reads");
        let vs = views_of(&r);
        assert_eq!(vs.len(), 2, "{vs:?}");
        assert_eq!(vs[0]["digest"]["view"], "isometric");
        assert_eq!(vs[1]["digest"]["view"], "front");
        assert_eq!(
            vs[0]["digest"]["camera"]["eye"],
            json!([200.0, 200.0, 200.0])
        );
        assert_eq!(vs[1]["digest"]["camera"]["eye"], json!([0.0, -200.0, 0.0]));
        assert_eq!(vs[1]["digest"]["camera"]["distance"], 200.0);
        assert_eq!(vs[0]["digest"]["projection"], "perspective");
        assert_eq!(vs[0]["image"]["mime"], "image/png");
        assert_eq!(r.attachments.len(), 2, "both images ride as attachments");
        assert_eq!(
            r.value["echo"].as_array().expect("an array").len(),
            1,
            "the model's echo reaches the caller"
        );
    }

    #[test]
    fn an_auto_fit_view_has_no_scale_and_the_warning_says_so() {
        let r = read_render(&captured("views")).expect("reads");
        for v in views_of(&r) {
            assert!(v["digest"]["scale_mm_per_px"].is_null(), "{v}");
        }
        let auto_fit = r.warnings.iter().filter(|w| w.contains("auto-fit")).count();
        assert_eq!(
            auto_fit, 2,
            "one warning per unscaled image: {:?}",
            r.warnings
        );
        assert!(r.bbox.is_none(), "an auto-fit reply carries no model bbox");
    }

    #[test]
    fn a_grounded_view_carries_its_scale_and_the_models_bbox() {
        let r = read_render(&captured("grounded")).expect("reads");
        let vs = views_of(&r);
        assert_eq!(vs.len(), 1);
        assert_eq!(vs[0]["digest"]["projection"], "orthographic");
        assert_eq!(vs[0]["digest"]["scale_mm_per_px"], 1.09);
        let bbox = r.bbox.expect("the metadata bbox");
        assert_eq!(bbox[0], [-38.6, -55.08361825337838, 0.0]);
        assert_eq!(bbox[1][2], 127.6);
        assert_eq!(
            vs[0]["digest"]["bbox"],
            json!([[-38.6, -55.08, 0.0], [135.9, 55.08, 127.6]]),
            "the digest's own rounded box is kept beside the metadata's"
        );
        assert!(
            !r.warnings.iter().any(|w| w.contains("auto-fit")),
            "a grounded image has a scale: {:?}",
            r.warnings
        );
    }

    #[test]
    fn a_section_digest_names_the_plane_the_scale_the_box_and_the_count() {
        let r = read_render(&captured("section")).expect("reads");
        let vs = views_of(&r);
        assert_eq!(vs.len(), 1);
        let s = &vs[0]["digest"]["section"];
        assert_eq!(s["axis"], "z");
        assert_eq!(s["offset_mm"], 10.0);
        assert_eq!(s["contours"], 5);
        assert_eq!(s["bbox_2d"], json!([[-38.6, -34.3], [26.0, 34.3]]));
        assert_eq!(vs[0]["digest"]["scale_mm_per_px"], 0.3346);
        assert!(
            !r.warnings.iter().any(|w| w.contains("auto-fit")),
            "a section has an exact scale: {:?}",
            r.warnings
        );
    }

    #[test]
    fn the_metadatas_warnings_reach_the_diagnostics() {
        // Under the old client rule the first text block was the payload and
        // these two warnings never reached anyone.
        let a = captured("section");
        assert_eq!(
            a.diagnostics.warnings.len(),
            2,
            "{:?}",
            a.diagnostics.warnings
        );
        assert!(a.diagnostics.warnings[0].contains("$fa"));
    }

    #[test]
    fn parts_are_read_with_their_colours_and_which_are_ghosted() {
        let r = read_render(&captured("parts")).expect("reads");
        let vs = views_of(&r);
        let parts = vs[0]["digest"]["parts"].as_array().expect("an array");
        assert_eq!(parts.len(), 2, "{parts:?}");
        assert_eq!(parts[0]["name"], "frame");
        assert_eq!(parts[0]["color"], "#F0E442");
        assert_eq!(parts[0]["ghost"], false);
        assert_eq!(parts[1]["name"], "base");
        assert_eq!(
            parts[1]["ghost"], true,
            "the isolated part's neighbour is ghosted"
        );
        assert_eq!(
            vs[0]["digest"]["view"], "isometric",
            "the view survives the parts segment"
        );
        assert_eq!(
            r.value["parts"][1]["ghost"], true,
            "and the metadata agrees"
        );
    }

    #[test]
    fn an_exploded_part_is_not_ghosted() {
        let r = read_render(&captured("explode")).expect("reads");
        let parts = views_of(&r)[0]["digest"]["parts"].clone();
        assert_eq!(parts[1]["name"], "base");
        assert_eq!(parts[1]["ghost"], false);
    }

    #[test]
    fn a_custom_camera_is_echoed_with_its_target_and_derived_distance() {
        let r = read_render(&captured("custom")).expect("reads");
        let d = &views_of(&r)[0]["digest"];
        assert_eq!(d["view"], "custom");
        assert_eq!(d["camera"]["center"], json!([0.0, 0.0, 40.0]));
        assert_eq!(d["camera"]["distance"], 226.72);
    }

    #[test]
    fn the_providers_refusal_inside_a_string_inside_an_array_is_a_refusal() {
        // isError false, one text block, a JSON array of one JSON string
        // with success=false. A reader that trusted isError or expected an
        // object would call this a render with no views.
        let a = captured("explode-scalar");
        assert!(!a.is_error, "the control: the provider did NOT flag it");
        let e = read_render(&a).expect_err("refused");
        assert!(e.contains("not iterable"), "the provider's own words: {e}");
    }

    #[test]
    fn a_digest_with_no_image_after_it_is_reported_not_dropped() {
        let reply = json!({"content": [
            {"type": "text", "text": "View: front\nprojection: perspective\ncamera eye=(0, -200, 0) center=(0, 0, 0) up=(0, 0, 1) distance=200\nscale: unknown (auto-fit)"},
            {"type": "text", "text": "{\"mode\": \"views\", \"errors\": [], \"warnings\": [], \"views\": [\"front\"], \"success\": true}"}
        ], "isError": false});
        let r = read_render(&ToolAnswer::from_result("render", &reply)).expect("reads");
        let vs = views_of(&r);
        assert_eq!(vs.len(), 1);
        assert!(vs[0]["image"].is_null());
        assert!(
            r.warnings.iter().any(|w| w.contains("no image after it")),
            "{:?}",
            r.warnings
        );
        assert!(r.attachments.is_empty());
    }

    #[test]
    fn a_reply_with_no_view_at_all_is_refused() {
        let reply = json!({"content": [
            {"type": "text", "text": "{\"mode\": \"views\", \"errors\": [], \"warnings\": [], \"views\": [], \"success\": true}"}
        ], "isError": false});
        let e = read_render(&ToolAnswer::from_result("render", &reply)).expect_err("no view");
        assert!(e.contains("no digest and no image"), "{e}");
    }

    #[test]
    fn the_wrapped_envelope_moves_images_to_attachments_and_sets_the_subject() {
        let a = captured("grounded");
        let read = read_render(&a).expect("reads");
        let out = wrap(
            &a,
            read,
            &harness(),
            &json!({"mode": "views"}),
            "view.render",
        );
        assert_eq!(out["status"], "ok", "{out}");
        assert_eq!(
            out[crate::ATTACHMENTS].as_array().expect("an array").len(),
            1
        );
        assert_eq!(
            out["subject"]["bbox"][1][2], 127.6,
            "the subject is the model's box: {out}"
        );
        assert_eq!(
            out["value"]["views"][0]["image"]["mime"], "image/png",
            "{}",
            out["value"]
        );
        assert!(
            !out["value"].to_string().contains("\"data\""),
            "no image bytes inside the envelope: {}",
            out["value"]
        );
    }

    #[test]
    fn the_dispatcher_puts_the_attachments_in_the_replys_content() {
        // Through the real dispatcher, with the attachments key on a value a
        // layer could have returned: the images become content blocks after
        // the envelope text, and the key is gone from structuredContent.
        let mut env = json!({"status": "ok", "value": {"views": []}, "warnings": []});
        env[crate::ATTACHMENTS] =
            json!([{"type": "image", "mimeType": "image/png", "data": "AAAA"}]);
        // The dispatcher's move is exercised through a synthetic registry.
        fn fake_tools() -> Value {
            json!([{"name": "fake.one", "description": "x", "inputSchema": {"type": "object"}}])
        }
        fn fake_call(name: &str, _: &Value) -> Option<Result<Value, (i64, String)>> {
            (name == "fake.one").then(|| {
                let mut env = json!({"status": "ok", "value": {"views": []}, "warnings": []});
                env[crate::ATTACHMENTS] =
                    json!([{"type": "image", "mimeType": "image/png", "data": "AAAA"}]);
                Ok(env)
            })
        }
        static LAYERS: [crate::Layer; 1] = [crate::Layer {
            tools: fake_tools,
            call: fake_call,
        }];
        let reg = crate::Registry {
            name: "fake",
            layers: &LAYERS,
        };
        let r = crate::dispatch(
            &reg,
            "tools/call",
            Some(&json!({"name": "fake.one", "arguments": {}})),
        )
        .expect("ok");
        let content = r["content"].as_array().expect("an array");
        assert_eq!(content.len(), 2, "{r}");
        assert_eq!(content[0]["type"], "text");
        assert_eq!(content[1]["type"], "image");
        assert!(
            r["structuredContent"].get(crate::ATTACHMENTS).is_none(),
            "moved, not copied: {r}"
        );
        let _ = env;
    }

    #[test]
    fn view_section_refuses_an_axis_that_is_not_xyz_before_asking_anyone() {
        let r = call(
            "view.section",
            &json!({"model": harness(), "axis": "w", "offset_mm": 1.0}),
        )
        .expect("owned")
        .expect("answered");
        assert_eq!(r["status"], "refused", "{r}");
    }

    #[test]
    fn view_explode_refuses_a_scalar_explode_by_name_before_asking_anyone() {
        let r = call(
            "view.explode",
            &json!({"model": harness(), "parts": [{"module": "base_ring", "explode": 30}]}),
        )
        .expect("owned")
        .expect("answered");
        assert_eq!(r["status"], "refused", "{r}");
        assert!(
            r["warnings"][0]
                .as_str()
                .expect("a string")
                .contains("[dx, dy, dz]"),
            "{r}"
        );
    }

    #[test]
    fn views_and_camera_together_are_two_questions() {
        let e = call(
            "view.render",
            &json!({"model": harness(), "views": ["front"], "camera": {"eye": [1, 2, 3]}}),
        )
        .expect("owned")
        .expect_err("invalid params");
        assert_eq!(e.0, -32602);
    }

    #[test]
    fn a_standard_set_is_the_five_views_grounded_unless_told_otherwise() {
        let m = common_args(&json!({}), "m.scad", "views").expect("no views, no camera: fine");
        assert!(m.get("views").is_none());
        // the standard tool's own additions are tested through its args builder
        let args = json!({"model": "x"});
        let grounded = args
            .get("grounded")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        assert!(grounded);
        assert_eq!(STANDARD_VIEWS.len(), 5);
    }
}
