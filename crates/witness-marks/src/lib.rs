//! Witness Marks: hands and a tape measure for agents that model in OpenSCAD.
//!
//! MCP over stdio, one JSON object per line, no framework, `serde_json` only --
//! the same shape as lychgate-mcp. Handles `initialize`, `tools/list`,
//! `tools/call` and `ping`; ignores notifications (no `id`).
//!
//! # Two servers from one library
//!
//! The core surface -- Layers 1, 1b, 2, 3, 4 and 5 -- is one binary,
//! `witness-marks`, under the cap `budget.rs` derives for it. Layers E, V and
//! W are a second, `witness-marks-studio`, with a cap of their own. The split
//! is the answer `budget.rs` names for a surface too large for one context: a
//! client registers several servers, and nothing is deduplicated across tools
//! because MCP gives each tool a standalone schema with nothing to `$ref`.
//! Both binaries are this library with a different [`Registry`].

use std::io::{self, BufRead, Write};

use serde_json::{json, Value};

mod asm;
pub mod boundary;
pub mod budget;
pub mod claims;
mod csg;
pub mod edit;
pub mod jobs;
pub mod journal;
mod mech;
mod process;
pub mod project;
pub mod projects;
mod solid;
pub mod store;
pub mod view;

pub const PROTOCOL: &str = "2025-06-18";

/// One layer: what it advertises and how it answers.
///
/// `call` answers `None` for a name the layer does not own, so a registry can
/// walk its layers in order and the first owner wins -- and a layer that
/// claims a name it does not advertise is caught by the registry test below.
pub struct Layer {
    pub tools: fn() -> Value,
    pub call: Call,
}

/// A layer's dispatcher: `None` for a name it does not own, otherwise the
/// envelope or a JSON-RPC error.
pub type Call = fn(&str, &Value) -> Option<Result<Value, (i64, String)>>;

/// A server's surface: its name on the wire and its layers, in the spec's
/// §05 order, lowest layer first, because that is the order a reader of the
/// document meets them in.
pub struct Registry {
    pub name: &'static str,
    pub layers: &'static [Layer],
}

fn claims_call(name: &str, args: &Value) -> Option<Result<Value, (i64, String)>> {
    let owned = claims::tools()
        .as_array()
        .map(|xs| xs.iter().any(|t| t["name"] == name))
        .unwrap_or(false);
    owned.then(|| claims::call(name, args))
}

/// The core: Layers 1, 1b, 2, 3, 4 and 5.
pub fn core_registry() -> Registry {
    static LAYERS: [Layer; 6] = [
        Layer {
            tools: asm::tools,
            call: asm::call,
        },
        Layer {
            tools: csg::tools,
            call: csg::call,
        },
        Layer {
            tools: solid::tools,
            call: solid::call,
        },
        Layer {
            tools: process::tools,
            call: process::call,
        },
        Layer {
            tools: mech::tools,
            call: mech::call,
        },
        Layer {
            tools: claims::tools,
            call: claims_call,
        },
    ];
    Registry {
        name: "witness-marks",
        layers: &LAYERS,
    }
}

/// The studio: Layers V, W and E.
/// The projects server: Layer P, the write side under the boundary. A third
/// binary for the same reason there is a second -- the studio's cap has
/// 1,869 bytes free and Layer P's nine verbs do not fit there -- and because
/// the verbs that WRITE are the ones an operator most wants to be able to
/// not deploy.
pub fn projects_registry() -> Registry {
    static LAYERS: [Layer; 1] = [Layer {
        tools: projects::tools,
        call: projects::call,
    }];
    Registry {
        name: "witness-marks-projects",
        layers: &LAYERS,
    }
}

pub fn studio_registry() -> Registry {
    static LAYERS: [Layer; 3] = [
        Layer {
            tools: view::tools,
            call: view::call,
        },
        Layer {
            tools: project::tools,
            call: project::call,
        },
        Layer {
            tools: edit::tools,
            call: edit::call,
        },
    ];
    Registry {
        name: "witness-marks-studio",
        layers: &LAYERS,
    }
}

/// Every layer's tools, in one list.
///
/// ONE PLACE THAT KNOWS THE LAYERS, so a layer that is wired but not
/// registered is impossible rather than merely unlikely: `tools/list` and
/// `tools/call` both walk the registry, and a test asserts every advertised
/// name dispatches.
pub fn all_tools(reg: &Registry) -> Value {
    let mut out: Vec<Value> = Vec::new();
    for layer in reg.layers {
        match (layer.tools)() {
            Value::Array(xs) => out.extend(xs),
            other => out.push(other),
        }
    }
    Value::Array(out)
}

/// The envelope key under which a layer may hand back MCP content blocks of
/// its own -- images, for Layer V -- to ride in the reply's `content` beside
/// the envelope text. They are MOVED out of the envelope, not copied: an
/// image inlined as base64 inside `structuredContent` would double the
/// reply's size and reach the client as a string instead of a picture.
pub const ATTACHMENTS: &str = "attachments";

pub fn dispatch(
    reg: &Registry,
    method: &str,
    params: Option<&Value>,
) -> Result<Value, (i64, String)> {
    match method {
        "initialize" => Ok(json!({
            "protocolVersion": PROTOCOL,
            "capabilities": { "tools": {} },
            "serverInfo": { "name": reg.name, "version": env!("CARGO_PKG_VERSION") }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": all_tools(reg) })),
        "tools/call" => {
            let p = params.ok_or((-32602i64, "tools/call needs params".to_string()))?;
            let name = p
                .get("name")
                .and_then(Value::as_str)
                .ok_or((-32602i64, "tools/call needs a tool name".to_string()))?;
            let args = p.get("arguments").cloned().unwrap_or_else(|| json!({}));
            // The envelope is the RESULT, carried as MCP structured content.
            // A refusal is a successful call that returns a refusal -- never a
            // JSON-RPC error, which would say the request was malformed.
            let mut env = reg
                .layers
                .iter()
                .find_map(|layer| (layer.call)(name, &args))
                .ok_or((-32601i64, format!("unknown tool: {name}")))??;
            // WHO ASKED, stamped here and nowhere else (Layer P 6b): the
            // deployment's identity onto the envelope's provenance, so no
            // tool can forget it and none can claim a different one.
            boundary::boundary().stamp_caller(&mut env);
            let mut content = Vec::new();
            if let Some(Value::Array(blocks)) =
                env.as_object_mut().and_then(|m| m.remove(ATTACHMENTS))
            {
                content.extend(blocks);
            }
            content.insert(0, json!({"type": "text", "text": env.to_string()}));
            Ok(json!({
                "content": content,
                "structuredContent": env,
                "isError": false
            }))
        }
        other => Err((-32601, format!("method not found: {other}"))),
    }
}

/// One request line in, one response line out. Pure, so it can be tested
/// without a process.
pub fn handle_line(reg: &Registry, line: &str) -> Option<String> {
    let msg: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => return Some(json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":format!("parse error: {e}")}}).to_string()),
    };
    let id = msg.get("id")?.clone(); // a notification has no id: no reply
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let body = match dispatch(reg, method, msg.get("params")) {
        Ok(result) => json!({"jsonrpc":"2.0","id":id,"result":result}),
        Err((code, message)) => {
            json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
        }
    };
    Some(body.to_string())
}

/// Serve one registry over stdio until stdin closes.
pub fn serve(reg: &Registry) -> anyhow::Result<()> {
    // THE BOUNDARY IS SAID ONCE, AT START, on stderr: open or rooted, and
    // with which limits. A caller never sees stderr; the operator does.
    eprintln!("{}", boundary::boundary().announce());
    let stdin = io::stdin();
    let mut out = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = handle_line(reg, &line) {
            out.write_all(reply.as_bytes())?;
            out.write_all(b"\n")?;
            out.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod registry_tests {
    use super::*;

    /// EVERY ADVERTISED TOOL DISPATCHES THROUGH THE SERVER'S OWN CHAIN.
    ///
    /// Each layer has an arm asserting its `tools()` match its `call()`, and
    /// they all passed while an entire layer was advertised and unreachable:
    /// `tools()` was added to the list and `call()` was never added to the
    /// chain, because the edit that would have done it missed its anchor
    /// after a reformat. A per-layer arm cannot see that; only this can.
    ///
    /// The compiler noticed first -- "function `asm_fits` is never used" --
    /// which is luck, not a check: a layer whose dispatcher is reached by
    /// SOME other path would compile clean and still answer nothing here.
    ///
    /// Run for EVERY registry, because the studio is a second place the same
    /// omission can happen.
    fn every_advertised_tool_is_reachable(reg: &Registry) {
        let listed = all_tools(reg);
        let names: Vec<String> = listed
            .as_array()
            .expect("all_tools returns an array")
            .iter()
            .map(|t| {
                t["name"]
                    .as_str()
                    .expect("every tool has a name")
                    .to_string()
            })
            .collect();
        // A FLOOR IS NOT A COUNT. `>= 17` passed the moment the surface
        // reached seventeen and then stopped tracking it. What this is for is
        // catching a layer that silently stops being flattened into the
        // list, so it counts the parts and compares.
        let parts: usize = reg
            .layers
            .iter()
            .map(|l| (l.tools)().as_array().map(Vec::len).unwrap_or(1))
            .sum();
        assert_eq!(
            names.len(),
            parts,
            "{}: every layer's own tools must reach the surface: {names:?}",
            reg.name
        );
        assert!(
            !names.is_empty(),
            "{}: a surface with no tools is not a server",
            reg.name
        );

        let mut unique: Vec<&String> = names.iter().collect();
        unique.sort();
        unique.dedup();
        assert_eq!(
            unique.len(),
            names.len(),
            "two layers advertise the same name, and the dispatch chain would \
             silently give it to the first: {names:?}"
        );

        for name in &names {
            let args = json!({});
            let reached = reg.layers.iter().any(|l| (l.call)(name, &args).is_some());
            assert!(reached, "{name} is advertised but no layer dispatches it");
        }

        // CONTROL: a name nobody advertises must NOT be claimed by a layer,
        // or the loop above passes for every string and proves nothing.
        let unknown = "nobody.owns.this";
        let args = json!({});
        assert!(
            reg.layers
                .iter()
                .all(|l| (l.call)(unknown, &args).is_none()),
            "a layer claimed a tool nobody advertises"
        );
    }

    #[test]
    fn every_advertised_core_tool_is_reachable_through_the_server() {
        every_advertised_tool_is_reachable(&core_registry());
    }

    #[test]
    fn every_advertised_studio_tool_is_reachable_through_the_server() {
        every_advertised_tool_is_reachable(&studio_registry());
        every_advertised_tool_is_reachable(&projects_registry());
    }

    /// THE TWO SURFACES SHARE NO NAME. A client that registers both must
    /// never be handed one name by two servers.
    #[test]
    fn the_core_and_the_studio_advertise_disjoint_names() {
        let names = |reg: &Registry| -> Vec<String> {
            all_tools(reg)
                .as_array()
                .expect("an array")
                .iter()
                .map(|t| t["name"].as_str().expect("a string").to_string())
                .collect()
        };
        let core = names(&core_registry());
        let studio = names(&studio_registry());
        let projects = names(&projects_registry());
        let shared: Vec<&String> = core.iter().filter(|n| studio.contains(n)).collect();
        assert!(shared.is_empty(), "advertised by both servers: {shared:?}");
        let shared: Vec<&String> = projects
            .iter()
            .filter(|n| studio.contains(n) || core.contains(n))
            .collect();
        assert!(
            shared.is_empty(),
            "advertised by the projects server and another: {shared:?}"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_answers_with_the_registrys_name() {
        let r = handle_line(
            &core_registry(),
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
        )
        .expect("reply");
        let v: Value = serde_json::from_str(&r).expect("json");
        assert_eq!(v["id"], 1);
        assert_eq!(v["result"]["serverInfo"]["name"], "witness-marks");
        let r = handle_line(
            &studio_registry(),
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
        )
        .expect("reply");
        let v: Value = serde_json::from_str(&r).expect("json");
        assert_eq!(v["result"]["serverInfo"]["name"], "witness-marks-studio");
    }

    /// A notification carries no id and must get no reply -- replying to one
    /// desynchronizes the client. Mutation check: replace the `?` on `id` with
    /// a default and this fails.
    #[test]
    fn notifications_get_no_reply() {
        assert!(handle_line(
            &core_registry(),
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#
        )
        .is_none());
    }

    #[test]
    fn unknown_method_is_a_jsonrpc_error_not_a_crash() {
        let r = handle_line(
            &core_registry(),
            r#"{"jsonrpc":"2.0","id":7,"method":"nope"}"#,
        )
        .expect("reply");
        let v: Value = serde_json::from_str(&r).expect("json");
        assert_eq!(v["error"]["code"], -32601);
    }

    /// A core tool asked of the studio is UNKNOWN there, not quietly served:
    /// the two binaries are two servers, and a client that configured only
    /// one must learn it from the answer.
    #[test]
    fn a_core_tool_is_unknown_to_the_studio() {
        let r = handle_line(&studio_registry(), r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"solid.measure","arguments":{}}}"#).expect("reply");
        let v: Value = serde_json::from_str(&r).expect("json");
        assert_eq!(v["error"]["code"], -32601, "{v}");
    }
}
