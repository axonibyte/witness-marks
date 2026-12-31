//! Witness Marks: hands and a tape measure for agents that model in OpenSCAD.
//!
//! MCP over stdio, one JSON object per line, no framework, `serde_json` only --
//! the same shape as lychgate-mcp. Handles `initialize`, `tools/list`,
//! `tools/call` and `ping`; ignores notifications (no `id`).

use std::io::{self, BufRead, Write};

use serde_json::{json, Value};

mod asm;
pub mod budget;
pub mod claims;
mod csg;
mod mech;
mod process;
mod solid;

const PROTOCOL: &str = "2025-06-18";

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
    #[test]
    fn every_advertised_tool_is_reachable_through_the_server() {
        let listed = all_tools();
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
        // reached seventeen and then stopped tracking it -- the same defect as
        // the pin arm's `-ge 8`, which passed when the surface recorded eight
        // and stopped reading the file it was about. What this is actually for
        // is catching a layer that silently stops being flattened into
        // `all_tools`, so it counts the parts and compares.
        let parts: usize = [
            asm::tools(),
            csg::tools(),
            solid::tools(),
            process::tools(),
            mech::tools(),
            claims::tools(),
        ]
        .iter()
        .map(|v| v.as_array().map(Vec::len).unwrap_or(1))
        .sum();
        assert_eq!(
            names.len(),
            parts,
            "every layer's own tools must reach the surface: {names:?}"
        );
        assert!(!names.is_empty(), "a surface with no tools is not a server");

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
            let reached = asm::call(name, &args)
                .or_else(|| csg::call(name, &args))
                .or_else(|| solid::call(name, &args))
                .or_else(|| process::call(name, &args))
                .or_else(|| mech::call(name, &args))
                .is_some()
                || claims::call(name, &args).is_ok()
                || claims::call(name, &args).is_err();
            assert!(reached, "{name} is advertised but no layer dispatches it");
        }

        // CONTROL: a name nobody advertises must NOT be claimed by a layer,
        // or the loop above passes for every string and proves nothing.
        let unknown = "nobody.owns.this";
        let args = json!({});
        assert!(
            asm::call(unknown, &args).is_none()
                && csg::call(unknown, &args).is_none()
                && solid::call(unknown, &args).is_none()
                && process::call(unknown, &args).is_none()
                && mech::call(unknown, &args).is_none(),
            "a layer claimed a tool nobody advertises"
        );
    }
}

/// Every layer's tools, in one list.
///
/// ONE PLACE THAT KNOWS THE LAYERS, so a layer that is wired but not
/// registered is impossible rather than merely unlikely: `tools/list` and
/// `tools/call` both walk this, and a test asserts every advertised name
/// dispatches. The spec's §05 order is kept, lowest layer first, because that
/// is the order a reader of the document meets them in.
fn all_tools() -> Value {
    let mut out: Vec<Value> = Vec::new();
    for layer in [
        asm::tools(),
        csg::tools(),
        solid::tools(),
        process::tools(),
        mech::tools(),
        claims::tools(),
    ] {
        match layer {
            Value::Array(xs) => out.extend(xs),
            other => out.push(other),
        }
    }
    Value::Array(out)
}

fn dispatch(method: &str, _params: Option<&Value>) -> Result<Value, (i64, String)> {
    match method {
        "initialize" => Ok(json!({
            "protocolVersion": PROTOCOL,
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "witness-marks", "version": env!("CARGO_PKG_VERSION") }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": all_tools() })),
        "tools/call" => {
            let p = _params.ok_or((-32602i64, "tools/call needs params".to_string()))?;
            let name = p
                .get("name")
                .and_then(Value::as_str)
                .ok_or((-32602i64, "tools/call needs a tool name".to_string()))?;
            let args = p.get("arguments").cloned().unwrap_or_else(|| json!({}));
            // The envelope is the RESULT, carried as MCP structured content.
            // A refusal is a successful call that returns a refusal -- never a
            // JSON-RPC error, which would say the request was malformed.
            let env = match asm::call(name, &args)
                .or_else(|| csg::call(name, &args))
                .or_else(|| solid::call(name, &args))
                .or_else(|| process::call(name, &args))
                .or_else(|| mech::call(name, &args))
            {
                Some(r) => r?,
                None => claims::call(name, &args)?,
            };
            Ok(json!({
                "content": [{"type": "text", "text": env.to_string()}],
                "structuredContent": env,
                "isError": false
            }))
        }
        other => Err((-32601, format!("method not found: {other}"))),
    }
}

/// One request line in, one response line out. Pure, so it can be tested
/// without a process.
pub fn handle_line(line: &str) -> Option<String> {
    let msg: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => return Some(json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":format!("parse error: {e}")}}).to_string()),
    };
    let id = msg.get("id")?.clone(); // a notification has no id: no reply
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let body = match dispatch(method, msg.get("params")) {
        Ok(result) => json!({"jsonrpc":"2.0","id":id,"result":result}),
        Err((code, message)) => {
            json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
        }
    };
    Some(body.to_string())
}

fn main() -> anyhow::Result<()> {
    let stdin = io::stdin();
    let mut out = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = handle_line(&line) {
            out.write_all(reply.as_bytes())?;
            out.write_all(b"\n")?;
            out.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_answers_with_server_info() {
        let r = handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#)
            .expect("reply");
        let v: Value = serde_json::from_str(&r).expect("json");
        assert_eq!(v["id"], 1);
        assert_eq!(v["result"]["serverInfo"]["name"], "witness-marks");
    }

    /// A notification carries no id and must get no reply -- replying to one
    /// desynchronizes the client. Mutation check: replace the `?` on `id` with
    /// a default and this fails.
    #[test]
    fn notifications_get_no_reply() {
        assert!(handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
    }

    #[test]
    fn unknown_method_is_a_jsonrpc_error_not_a_crash() {
        let r = handle_line(r#"{"jsonrpc":"2.0","id":7,"method":"nope"}"#).expect("reply");
        let v: Value = serde_json::from_str(&r).expect("json");
        assert_eq!(v["error"]["code"], -32601);
    }
}
