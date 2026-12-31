#!/bin/sh
# THE WIRE, DRIVEN. Section 10 test 4 (ibis, wm-gate-staffing/30 /35) found two
# defects that every in-crate cell had passed: Layer E's provider-backed tools
# refused every model (#63) and claim.stale called every Scad claim unevaluable
# (#64). Both were green against captured replies and readers, and wrong the
# first time a real client called the binary. This arm starts BOTH binaries,
# with the pinned provider behind them, and asks them what a user asks.
#
# It needs the pinned provider (provider/, uv) and the harness; CI has both.
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
pass=0; fail=0
ok() { pass=$((pass+1)); printf '  ok   %s\n' "$1"; }
no() { fail=$((fail+1)); printf '  FAIL %s -- %s\n' "$1" "$2"; }
judge() { if [ "$2" = 0 ]; then ok "$1"; else no "$1" "$3"; fi; }
fin() { printf -- '-- %d/%d arms pass\n' "$pass" $((pass+fail)); [ "$fail" = 0 ] || exit 1; exit 0; }

[ -f "$ROOT/provider/PROVIDER.toml" ] || { no "no pinned provider under provider/" ""; fin; }
command -v uv >/dev/null 2>&1 || { no "uv is not installed, so the provider cannot start" ""; fin; }
( cd "$ROOT" && cargo build -q -p witness-marks ) || { no "the binaries did not build" ""; fin; }
TMP=$(mktemp -d) || { no "mktemp failed" ""; fin; }
trap 'rm -rf "$TMP"' EXIT

# ask BINARY TOOL ARGS-JSON -> prints the envelope (structuredContent) as one line
ask() {
    python3 - "$ROOT" "$1" "$2" "$3" <<'PY'
import json, subprocess, sys, os
root, binary, tool, args = sys.argv[1:5]
env = dict(os.environ); env["WM_PROVIDER_DIR"] = os.path.join(root, "provider")
p = subprocess.Popen([os.path.join(root, "target/debug", binary)], cwd=root, env=env, text=True,
                     stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
for i, (m, params) in enumerate([("initialize", {}), ("tools/call", {"name": tool, "arguments": json.loads(args)})], 1):
    p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": i, "method": m, "params": params}) + "\n"); p.stdin.flush()
    line = p.stdout.readline()
    if not line:
        print(json.dumps({"status": "NO REPLY", "stderr": p.stderr.read()[-400:]})); sys.exit(0)
    reply = json.loads(line)
p.stdin.close()
r = reply.get("result") or {"status": "JSONRPC ERROR", "error": reply.get("error")}
print(json.dumps(r.get("structuredContent", r)))
PY
}
field() { python3 -c 'import json,sys; d=json.load(sys.stdin); 
for k in sys.argv[1].split("."):
    d = d[int(k)] if isinstance(d, list) else d.get(k)
    if d is None: break
print(json.dumps(d))' "$1"; }

MODEL="$ROOT/tests/fixtures/can_cutter/can_cutter.scad"

# -- #63: the four provider-backed edit tools answer for a real model.
OUT=$(ask witness-marks-studio model.open "{\"model\": \"$MODEL\"}")
st=$(printf '%s' "$OUT" | field status); vs=$(printf '%s' "$OUT" | field value.valid.syntax)
[ "$st" = '"ok"' ] && [ "$vs" = "true" ]
judge "model.open on the harness answers ok with the syntax verdict, not refused with nothing said (#63)" $? "status $st valid.syntax $vs: $(printf '%s' "$OUT" | cut -c1-300)"

OUT=$(ask witness-marks-studio model.lint "{\"model\": \"$MODEL\"}")
st=$(printf '%s' "$OUT" | field status); clean=$(printf '%s' "$OUT" | field value.clean)
[ "$st" = '"ok"' ] && [ "$clean" = "true" ]
judge "model.lint on the harness answers ok and clean" $? "status $st clean $clean"

OUT=$(ask witness-marks-studio model.echo "{\"model\": \"$MODEL\", \"expressions\": [\"bore_r\"]}")
st=$(printf '%s' "$OUT" | field status); v=$(printf '%s' "$OUT" | field value.values.0.value)
[ "$st" = '"ok"' ] && [ "$v" = "33.6" ]
judge "model.echo evaluates bore_r in the model's scope to 33.6 (can_dia 66 / 2 + 0.6)" $? "status $st value $v"

# -- #64: claim.stale through the core, a claim in the model's own language.
OUT=$(ask witness-marks claim.stale "{\"model\": \"$MODEL\", \"claims\": [{\"name\": \"bore\", \"expression\": \"bore_r\", \"range\": [0, 100], \"unit\": \"mm\", \"because\": \"wire arm\"}], \"before\": {\"can_dia\": {\"value\": 66}}, \"after\": {\"can_dia\": {\"value\": 70}}}")
st=$(printf '%s' "$OUT" | field status); un=$(printf '%s' "$OUT" | field value.unevaluable); name=$(printf '%s' "$OUT" | field value.moved.0.name); after=$(printf '%s' "$OUT" | field value.moved.0.after.value)
[ "$st" = '"ok"' ] && [ "$un" = "[]" ] && [ "$name" = '"bore"' ] && [ "$after" = "35.6" ]
judge "claim.stale on the wire moves a Scad claim when its input moves, as a structured record a client can read, and calls nothing unevaluable (#64)" $? "status $st unevaluable $un moved.0.name $name after $after"

fin
