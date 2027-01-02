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
env = dict(os.environ); env["WM_PROVIDER_DIR"] = os.environ.get("ASK_PIN") or os.path.join(root, "provider")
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

# ONE ARM AT A TIME, FOR THE MUTANTS. A mutant that measures one rule ran all
# twenty arms, about five minutes each, and eight such mutants put the
# battery's mutant sweep past its hour guard (2027-01-01). WM_WIRE_ARM=<a
# substring of a judge label> runs only the arms whose text carries it; the
# battery sets nothing and runs every arm. The match is against this file's
# own text, so a label moved between arms still selects its arm. A filter that
# selects NO arm is a failure, never an empty green run.
# -- #63: the four provider-backed edit tools answer for a real model.
arm_1() {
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

}

# -- #64: claim.stale through the core, a claim in the model's own language.
arm_2() {
    OUT=$(ask witness-marks claim.stale "{\"model\": \"$MODEL\", \"claims\": [{\"name\": \"bore\", \"expression\": \"bore_r\", \"range\": [0, 100], \"unit\": \"mm\", \"because\": \"wire arm\"}], \"before\": {\"can_dia\": {\"value\": 66}}, \"after\": {\"can_dia\": {\"value\": 70}}}")
    st=$(printf '%s' "$OUT" | field status); un=$(printf '%s' "$OUT" | field value.unevaluable); name=$(printf '%s' "$OUT" | field value.moved.0.name); after=$(printf '%s' "$OUT" | field value.moved.0.after.value)
    [ "$st" = '"ok"' ] && [ "$un" = "[]" ] && [ "$name" = '"bore"' ] && [ "$after" = "35.6" ]
    judge "claim.stale on the wire moves a Scad claim when its input moves, as a structured record a client can read, and calls nothing unevaluable (#64)" $? "status $st unevaluable $un moved.0.name $name after $after"

}

# -- t4-005: a plane that misses the model is EMPTY with the provider's words, not failed with none.
arm_3() {
    OUT=$(ask witness-marks solid.section "{\"model\": \"$MODEL\", \"axis\": \"z\", \"offset_mm\": 500}")
    st=$(printf '%s' "$OUT" | field status); w=$(printf '%s' "$OUT" | field warnings.0)
    [ "$st" = '"empty"' ] && printf '%s' "$w" | /usr/bin/grep -q "misses the model"
    judge "solid.section above the model answers empty, with the provider's note as the reason (t4-005)" $? "status $st warnings.0 $(printf '%s' "$w" | cut -c1-100)"

}

# -- t4-004: detailed=true gets the 400-point cap through a cut the 60-point
#    cap truncates. z=80 through the harness: the concise contour has 182
#    points and is refused naming the knob; detailed answers it.
arm_4() {
    OUT=$(ask witness-marks solid.section "{\"model\": \"$MODEL\", \"axis\": \"z\", \"offset_mm\": 80}")
    st60=$(printf '%s' "$OUT" | field status); w60=$(printf '%s' "$OUT" | field warnings.0)
    [ "$st60" = '"refused"' ] && printf '%s' "$w60" | /usr/bin/grep -q "TRUNCATED" && printf '%s' "$w60" | /usr/bin/grep -q "detailed=true"
    judge "solid.section at z=80 without detailed is refused as TRUNCATED and names detailed=true as the way (t4-004)" $? "status $st60: $(printf '%s' "$w60" | cut -c1-120)"
    OUT=$(ask witness-marks solid.section "{\"model\": \"$MODEL\", \"axis\": \"z\", \"offset_mm\": 80, \"detailed\": true}")
    st400=$(printf '%s' "$OUT" | field status); n=$(printf '%s' "$OUT" | field value.contours | python3 -c 'import json,sys; v=json.load(sys.stdin); print(len(v) if isinstance(v, list) else "?")')
    [ "$st400" = '"ok"' ] && [ "$n" != "?" ] && [ "$n" -ge 1 ]
    judge "solid.section at z=80 with detailed=true answers ok ($n contour(s)) (t4-004)" $? "detailed status $st400 contours $n"

}

# -- THE PROBE TOOLS. Every one of these was refused on the wire for want of a
#    bbox a probe never has, while the readers' cells passed (found the day the
#    envelope learned to say why).
arm_5() {
    OUT=$(ask witness-marks solid.ray "{\"model\": \"$MODEL\", \"rays\": [[0, 0, -10, 0, 0, 1]]}")
    st=$(printf '%s' "$OUT" | field status)
    [ "$st" = '"ok"' ]
    judge "solid.ray on the harness answers ok" $? "status $st: $(printf '%s' "$OUT" | cut -c1-200)"
    OUT=$(ask witness-marks solid.gap_below "{\"model\": \"$MODEL\", \"point\": [0, 0, 50]}")
    st=$(printf '%s' "$OUT" | field status)
    [ "$st" = '"ok"' ]
    judge "solid.gap_below on the harness answers ok" $? "status $st: $(printf '%s' "$OUT" | cut -c1-200)"
    OUT=$(ask witness-marks solid.at "{\"model\": \"$MODEL\", \"point\": [0, 0, 2]}")
    st=$(printf '%s' "$OUT" | field status)
    [ "$st" = '"ok"' ]
    judge "solid.at on the harness answers ok" $? "status $st: $(printf '%s' "$OUT" | cut -c1-200)"
    OUT=$(ask witness-marks solid.clearance "{\"model\": \"$MODEL\", \"a\": \"frame\", \"b\": \"base_ring\"}")
    st=$(printf '%s' "$OUT" | field status)
    [ "$st" = '"ok"' ]
    judge "solid.clearance between two of the harness's modules answers ok" $? "status $st: $(printf '%s' "$OUT" | cut -c1-200)"

}

# -- ISSUE 66: the penetration figure travels with what it is. Two 10 mm cubes
#    overlapping 5 mm along x: the provider's bound reads 2.5 on one box and
#    two readers took it for the overlap length. The envelope must carry the
#    volume (500), a bound that is positive and at most the overlap, and the
#    note saying it is a bound. quill's own two-line subject (main/156).
arm_6() {
    printf 'module aa() cube([10, 10, 10]);\nmodule bb() translate([5, 0, 0]) cube([10, 10, 10]);\n' > "$TMP/two-cubes.scad"
    OUT=$(ask witness-marks solid.interference "{\"model\": \"$TMP/two-cubes.scad\", \"a\": \"aa\", \"b\": \"bb\"}")
    st=$(printf '%s' "$OUT" | field status); vol=$(printf '%s' "$OUT" | field value.volume_mm3); pen=$(printf '%s' "$OUT" | field value.penetration_lower_bound_mm); note=$(printf '%s' "$OUT" | field value.penetration_note)
    [ "$st" = '"ok"' ] && [ "$vol" = "500.0" ] && python3 -c 'import sys; p=float(sys.argv[1]); sys.exit(0 if 0 < p <= 5 else 1)' "$pen" 2>/dev/null && printf '%s' "$note" | /usr/bin/grep -q "LOWER BOUND"
    judge "solid.interference on two cubes overlapping 5 mm answers 500 mm3 with a positive penetration bound at most 5 and a note calling it a bound (issue 66)" $? "status $st volume $vol bound $pen note $(printf '%s' "$note" | cut -c1-60)"

}

# -- THE SCOPE FAMILY (issues 65, 67; trace main/168; quill-004), on the
#    three-file fixture: a model that includes a file which DRAWS, overrides a
#    name that include also assigns, and calls a module from a `use`d library
#    that reads its own include.
arm_7() {
    SCOPE="$ROOT/tests/fixtures/scope/model.scad"
    OUT=$(ask witness-marks solid.section "{\"model\": \"$SCOPE\", \"axis\": \"z\", \"offset_mm\": 5}")
    st=$(printf '%s' "$OUT" | field status)
    printf '%s' "$OUT" | /usr/bin/grep -q "drawn.scad" && printf '%s' "$OUT" | /usr/bin/grep -q "hoists every include"
    judge "solid.section on a model whose include draws says the include is hoisted beside the cut, whatever the provider answered (status $st; issue 65)" $? "status $st: $(printf '%s' "$OUT" | cut -c1-300)"

    OUT=$(ask witness-marks solid.clearance "{\"model\": \"$SCOPE\", \"a\": \"frame\", \"b\": \"cgs\"}")
    printf '%s' "$OUT" | /usr/bin/grep -q "d_div is assigned both"
    judge "solid.clearance on a model that reassigns an included name says which value its modules read (trace main/168)" $? "$(printf '%s' "$OUT" | cut -c1-300)"

    OUT=$(ask witness-marks claim.verify "{\"model\": \"$SCOPE\", \"claim\": {\"name\": \"div\", \"expression\": \"d_div\", \"range\": [1, 2], \"unit\": \"mm\", \"because\": \"wire arm\"}, \"inputs\": {\"d_div\": {\"value\": 1.2}}}")
    st=$(printf '%s' "$OUT" | field status); vst=$(printf '%s' "$OUT" | field value.status)
    [ "$st" = '"ok"' ] && printf '%s' "$OUT" | /usr/bin/grep -q '`use` imports modules and functions and not variables'
    judge "claim.verify on a name a used library assigns for itself answers (value.status $vst) AND says the override never reaches that geometry (issue 67)" $? "status $st: $(printf '%s' "$OUT" | cut -c1-300)"

    OUT=$(ask witness-marks-studio model.lint "{\"model\": \"$SCOPE\"}")
    clean=$(printf '%s' "$OUT" | field value.clean)
    [ "$clean" = "false" ] && printf '%s' "$OUT" | /usr/bin/grep -q '"include_draws"' && printf '%s' "$OUT" | /usr/bin/grep -q '"shadowed_by_use"'
    judge "model.lint on the scope fixture is not clean and names include_draws and shadowed_by_use" $? "clean $clean: $(printf '%s' "$OUT" | cut -c1-300)"

}

# -- ISSUE 68 (trace main/163): two cubes that TOUCH are one body to the
#    kernel. The figure must carry what it counts, and a model that
#    instantiates more things than it has bodies must be told so.
arm_8() {
    printf 'cube(10);\ntranslate([10, 0, 0]) cube(10);\n' > "$TMP/touching.scad"
    OUT=$(ask witness-marks solid.measure "{\"model\": \"$TMP/touching.scad\"}")
    st=$(printf '%s' "$OUT" | field status); n=$(printf '%s' "$OUT" | field value.solid_count)
    [ "$st" = '"ok"' ] && [ "$n" = "1" ] && printf '%s' "$OUT" | /usr/bin/grep -q "instantiates 2 things at its top level and the kernel reports 1 body"
    judge "solid.measure on two touching cubes reports 1 body and says two instances merged, so solid_count is not a part count (issue 68)" $? "status $st solid_count $n: $(printf '%s' "$OUT" | cut -c1-300)"

}

# -- ISSUE 69 (trace main/163): a $t parameter does not reach a file-scope
#    assignment on the render path. Two renders of the same file at $t 0 and
#    1 must come back identical (that is the fact), and the second must SAY
#    which parameter did not move the figure.
arm_9() {
    printf 'h = 10 + 20 * $t;\ncube([10, 10, h]);\n' > "$TMP/dollar.scad"
    A=$(ask witness-marks-studio model.render "{\"model\": \"$TMP/dollar.scad\", \"params\": {\"\$t\": 0}}")
    B=$(ask witness-marks-studio model.render "{\"model\": \"$TMP/dollar.scad\", \"params\": {\"\$t\": 1}}")
    ha=$(printf '%s' "$A" | field value.hash); hb=$(printf '%s' "$B" | field value.hash)
    [ "$ha" = "$hb" ] && [ "$ha" != "null" ] && printf '%s' "$B" | /usr/bin/grep -q 'params.$t does not reach the file-scope assignment `h` (line 1)'
    judge "model.render at \$t 0 and 1 exports the same bytes ($ha) and the answer says params.\$t did not reach h (issue 69)" $? "hashes $ha $hb: $(printf '%s' "$B" | cut -c1-300)"

}

# -- THE BOUNDARY (Layer P 6a, issue 72). With WM_ROOT set, a model inside
#    the root answers and measures what it measured open; a model outside is
#    refused naming the root; a model inside that reaches outside (an include,
#    an import) is refused naming the reference. The provider's allowed_paths
#    is set from the root on the child: the figure must not change.
mkdir -p "$TMP/root/sub" "$TMP/outside"
printf 'cube([10, 20, 30]);\n' > "$TMP/root/block.scad"
printf 'cube([10, 20, 30]);\n' > "$TMP/outside/block.scad"
printf 'include <../outside/block.scad>\ncube(1);\n' > "$TMP/root/reaches.scad"
printf 'import("/etc/hosts");\ncube(1);\n' > "$TMP/root/imports.scad"
OPEN=$(ask witness-marks solid.measure "{\"model\": \"$TMP/root/block.scad\"}")
vo=$(printf '%s' "$OPEN" | field value.volume_mm3)
WM_ROOT="$TMP/root"; export WM_ROOT
OUT=$(ask witness-marks solid.measure "{\"model\": \"$TMP/root/block.scad\"}")
st=$(printf '%s' "$OUT" | field status); vr=$(printf '%s' "$OUT" | field value.volume_mm3)
[ "$st" = '"ok"' ] && [ "$vr" = "6000.0" ] && [ "$vr" = "$vo" ]
judge "inside the root a model answers, and allowed_paths on the child changes no figure: $vr open, $vo rooted (issue 72)" $? "status $st rooted $vr open $vo: $(printf '%s' "$OUT" | cut -c1-200)"
OUT=$(ask witness-marks solid.measure "{\"model\": \"$TMP/outside/block.scad\"}")
printf '%s' "$OUT" | /usr/bin/grep -q "outside the boundary root"
judge "a model outside the root is refused at the door naming the root (issue 72)" $? "$(printf '%s' "$OUT" | cut -c1-300)"
OUT=$(ask witness-marks solid.measure "{\"model\": \"$TMP/root/reaches.scad\"}")
printf '%s' "$OUT" | /usr/bin/grep -q "include <../outside/block.scad> (line 1) resolves to"
judge "a model inside the root whose include lands outside is refused naming the include and its line (issue 72)" $? "$(printf '%s' "$OUT" | cut -c1-300)"
OUT=$(ask witness-marks solid.measure "{\"model\": \"$TMP/root/imports.scad\"}")
printf '%s' "$OUT" | /usr/bin/grep -q 'import </etc/hosts> (line 1) resolves to'
judge "a model inside the root that imports a file outside it is refused naming the import (issue 72)" $? "$(printf '%s' "$OUT" | cut -c1-300)"
# -- IDENTITY (Layer P 6b, issue 73). WM_IDENTITY on the deployment puts
#    `caller` on every envelope's provenance; without it there is none, and
#    no argument a caller sends can supply one.
WM_IDENTITY=rook; export WM_IDENTITY
OUT=$(ask witness-marks solid.measure "{\"model\": \"$TMP/root/block.scad\", \"caller\": \"someone-else\"}")
c=$(printf '%s' "$OUT" | field provenance.caller)
[ "$c" = '"rook"' ]
judge "with WM_IDENTITY set every envelope's provenance names the caller the OPERATOR set, whatever the arguments said (issue 73)" $? "caller $c: $(printf '%s' "$OUT" | cut -c1-200)"
unset WM_IDENTITY
OUT=$(ask witness-marks solid.measure "{\"model\": \"$TMP/root/block.scad\"}")
c=$(printf '%s' "$OUT" | field provenance.caller)
[ "$c" = "null" ]
judge "without WM_IDENTITY there is no caller in provenance, never an invented one (issue 73)" $? "caller $c"
# -- PROJECTS (Layer P 6c, issue 74), through the third server, under the
#    same root and identity: open, write, read, patch (stale hash refused,
#    non-unique find refused), undo, redo, history, and the core server
#    reading a file by project + file.
WM_IDENTITY=rook; export WM_IDENTITY
OUT=$(ask witness-marks-projects project.open '{"project": "bike"}')
st=$(printf '%s' "$OUT" | field status); n=$(printf '%s' "$OUT" | field value.files)
[ "$st" = '"ok"' ] && [ "$n" = "[]" ]
judge "project.open creates an empty project under root/identity and answers ok with no files (issue 74)" $? "status $st: $(printf '%s' "$OUT" | cut -c1-200)"
OUT=$(ask witness-marks-projects model.write '{"project": "bike", "file": "wheel.scad", "source": "r = 10;\ncylinder(h = 5, r = r, $fn = 64);\n"}')
st=$(printf '%s' "$OUT" | field status); H1=$(printf '%s' "$OUT" | field value.hash | tr -d '"'); v=$(printf '%s' "$OUT" | field value.version); va=$(printf '%s' "$OUT" | field value.shape_after.volume_mm3)
[ "$st" = '"ok"' ] && [ "$v" = "1" ] && [ -n "$H1" ] && [ "$H1" != "null" ] && python3 -c 'import sys; v=float(sys.argv[1]); sys.exit(0 if 1560 < v < 1575 else 1)' "$va"
judge "model.write creates version 1 and answers the shape after it (a 10x5 cylinder, volume $va)" $? "status $st version $v hash $H1 volume $va: $(printf '%s' "$OUT" | cut -c1-300)"
OUT=$(ask witness-marks-projects model.write '{"project": "bike", "file": "wheel.scad", "source": "x", "if_hash": "stale"}')
printf '%s' "$OUT" | /usr/bin/grep -q "has moved" && printf '%s' "$OUT" | /usr/bin/grep -q '"refused"'
judge "a write with a stale if_hash is refused and says to read again (issue 74)" $? "$(printf '%s' "$OUT" | cut -c1-300)"
OUT=$(ask witness-marks-projects model.patch "{\"project\": \"bike\", \"file\": \"wheel.scad\", \"if_hash\": \"$H1\", \"edits\": [{\"find\": \"r = 10\", \"replace\": \"r = 20\"}]}")
st=$(printf '%s' "$OUT" | field status); v=$(printf '%s' "$OUT" | field value.version); d=$(printf '%s' "$OUT" | field value.diff.volume_mm3_delta); H2=$(printf '%s' "$OUT" | field value.hash | tr -d '"')
[ "$st" = '"ok"' ] && [ "$v" = "2" ] && python3 -c 'import sys; d=float(sys.argv[1]); sys.exit(0 if 4690 < d < 4720 else 1)' "$d"
judge "model.patch makes version 2 and answers the volume delta of the shape (r 10 -> 20: +$d mm3)" $? "status $st version $v delta $d: $(printf '%s' "$OUT" | cut -c1-300)"
OUT=$(ask witness-marks-projects model.patch "{\"project\": \"bike\", \"file\": \"wheel.scad\", \"if_hash\": \"$H2\", \"edits\": [{\"find\": \"r\", \"replace\": \"q\"}]}")
printf '%s' "$OUT" | /usr/bin/grep -q "occurs [0-9]* times" && printf '%s' "$OUT" | /usr/bin/grep -q "nothing written"
judge "a patch whose find is not unique refuses naming the count and writes nothing (issue 74)" $? "$(printf '%s' "$OUT" | cut -c1-300)"
OUT=$(ask witness-marks-projects model.undo '{"project": "bike", "file": "wheel.scad"}')
v=$(printf '%s' "$OUT" | field value.version); h=$(printf '%s' "$OUT" | field value.hash | tr -d '"')
[ "$v" = "1" ] && [ "$h" = "$H1" ]
judge "model.undo returns to version 1 with its hash, and the working copy with it" $? "version $v hash $h (expected $H1): $(printf '%s' "$OUT" | cut -c1-200)"
OUT=$(ask witness-marks-projects model.redo '{"project": "bike", "file": "wheel.scad"}')
v=$(printf '%s' "$OUT" | field value.version); h=$(printf '%s' "$OUT" | field value.hash | tr -d '"')
[ "$v" = "2" ] && [ "$h" = "$H2" ]
judge "model.redo returns to version 2" $? "version $v hash $h"
OUT=$(ask witness-marks-projects model.history '{"project": "bike", "file": "wheel.scad"}')
ops=$(printf '%s' "$OUT" | python3 -c 'import json,sys; d=json.load(sys.stdin); print(",".join(e["op"] for e in d["value"]["events"]))')
[ "$ops" = "write,patch,undo,redo" ]
judge "model.history carries every event in order: $ops" $? "$ops"
OUT=$(ask witness-marks solid.measure '{"project": "bike", "file": "wheel.scad"}')
st=$(printf '%s' "$OUT" | field status); c=$(printf '%s' "$OUT" | field provenance.caller)
[ "$st" = '"ok"' ] && [ "$c" = '"rook"' ]
judge "the core server reads a file by project + file through the same door, with the caller on it" $? "status $st caller $c: $(printf '%s' "$OUT" | cut -c1-200)"
OUT=$(ask witness-marks-projects model.read '{"project": "bike", "file": "wheel.scad"}')
src=$(printf '%s' "$OUT" | field value.source)
printf '%s' "$src" | /usr/bin/grep -q "r = 20"
judge "model.read returns the text at the current version" $? "$src"
unset WM_IDENTITY
unset WM_ROOT

# -- THE CONSTRUCTION TREE. The harness ghosts its can with `%`, and the dump
#    refused to parse at it: the fixture the parser was written against had no
#    modifier.
arm_10() {
    OUT=$(ask witness-marks csg.operations "{\"model\": \"$MODEL\"}")
    st=$(printf '%s' "$OUT" | field status); n=$(printf '%s' "$OUT" | field value.count)
    [ "$st" = '"ok"' ] && [ "${n:-0}" -gt 10 ]
    judge "csg.operations parses the harness's dump, modifiers included ($n nodes)" $? "status $st count $n: $(printf '%s' "$OUT" | cut -c1-200)"


}

# -- THE KERNEL AT START (issue 56's other half). A pin whose kernel_version
#    is not the running one must refuse at the FIRST call, naming both, with
#    the pinned provider behind it. The pin dir is the real one by symlink
#    with only PROVIDER.toml rewritten, so the provider that starts is the
#    pinned 0.6.1 and the kernel it finds is this box's.
arm_11() {
    mkdir -p "$TMP/pin"
    for f in pyproject.toml uv.lock .venv; do ln -s "$ROOT/provider/$f" "$TMP/pin/$f"; done
    sed 's/^kernel_version = .*/kernel_version = "1999.01.01"/' "$ROOT/provider/PROVIDER.toml" > "$TMP/pin/PROVIDER.toml"
    /usr/bin/grep -q '^kernel_version = "1999.01.01"' "$TMP/pin/PROVIDER.toml" || no "the rewritten pin did not take" ""
    # EXPORTED, not prefixed: an assignment before a FUNCTION call reaches the
    # function but not reliably its children in every sh, and the first run of
    # this arm asked the real pin and read ok with the recorded kernel.
    ASK_PIN="$TMP/pin"; export ASK_PIN
    OUT=$(ask witness-marks solid.measure "{\"model\": \"$MODEL\"}")
    unset ASK_PIN
    st=$(printf '%s' "$OUT" | field status)
    [ "$st" = '"refused"' ] && printf '%s' "$OUT" | /usr/bin/grep -q "1999.01.01" && printf '%s' "$OUT" | /usr/bin/grep -q "pins"
    judge "a pin whose kernel is not the running one is refused at the first call, naming both kernels" $? "status $st: $(printf '%s' "$OUT" | cut -c1-300)"

}

run_arm() {
    if [ -n "${WM_WIRE_ARM:-}" ]; then
        sed -n "/^$1() {\$/,/^}\$/p" "$0" | /usr/bin/grep -qF -- "$WM_WIRE_ARM" || return 0
    fi
    "$1"
}
for a in arm_1 arm_2 arm_3 arm_4 arm_5 arm_6 arm_7 arm_8 arm_9 arm_10 arm_11; do run_arm "$a"; done
if [ -n "${WM_WIRE_ARM:-}" ] && [ $((pass+fail)) = 0 ]; then
    no "WM_WIRE_ARM=$WM_WIRE_ARM selected no arm" "a filter that matches nothing is not a green run"
fi
fin
