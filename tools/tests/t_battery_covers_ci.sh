#!/bin/sh
# Tier 3, source-as-data: every gate CI runs must also be in tools/battery.sh.
#
# WHY. On 2026-11-16 milestone 2b was pushed red. The suite, clippy, fmt and
# the mutants were all run locally and all green; `tools/tests/t_*.sh` was not
# run at all, and it had been failing since the milestone's first commit --
# t_artifact_paths.sh reported crates/wm-csg/src/tree.rs as UNBALANCED because
# its brace walk counted braces inside char literals, which a CSG-dump parser
# must contain.
#
# battery.sh was written to be the single definition of "the battery". That
# fixes the instance. This arm fixes the class: a gate added to ci.yml and not
# to battery.sh is a gate that only a red push will find, and that is the exact
# shape of the failure. So the two are compared, mechanically, here.
#
# The comparison is one-directional ON PURPOSE. battery.sh may hold MORE than
# CI does; it may not hold less.
set -u
ROOT=${BATTERY_ROOT:-$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)}
pass=0; fail=0
ok() { pass=$((pass+1)); printf '  ok   %s\n' "$1"; }
no() { fail=$((fail+1)); printf '  FAIL %s\n' "$1"; }
fin() { printf -- '-- %d/%d arms pass\n' "$pass" $((pass+fail)); [ "$fail" = 0 ] || exit 1; exit 0; }

CI="$ROOT/.forgejo/workflows/ci.yml"
BAT="$ROOT/tools/battery.sh"
[ -r "$CI" ]  || { no "no ci.yml at $CI"; fin; }
[ -r "$BAT" ] || { no "no battery.sh at $BAT"; fin; }

# The gate vocabulary: a tools/ script CI invokes, or a cargo subcommand it
# uses as a gate. Extracted, never listed by hand -- a hand-kept list is the
# thing that drifted in the first place.
gates_of() {
    {
        /usr/bin/grep -oE 'tools/[a-z-]+\.(sh|py)' "$1"
        /usr/bin/grep -oE 'cargo (test|clippy|fmt)' "$1" | /usr/bin/sed 's/ /-/'
        /usr/bin/grep -oE 'tools/tests/t_\*\.sh|t_\*\.sh' "$1" | /usr/bin/sed 's|.*|tools/tests/t_star|'
    } | sort -u
}

ci_gates=$(gates_of "$CI")
bat_gates=$(gates_of "$BAT")

# REFUSE A BLIND COMPARISON. Zero gates extracted from ci.yml means the
# patterns or the workflow moved, and "no difference" would be a green with
# nothing behind it.
n_ci=$(printf '%s\n' "$ci_gates" | /usr/bin/grep -c . || true)
if [ "${n_ci:-0}" -lt 4 ]; then
    no "only ${n_ci:-0} gate(s) extracted from ci.yml; the patterns or the workflow moved, so this check is blind"
    fin
fi
ok "$n_ci gate(s) read out of ci.yml"

missing=''
for g in $ci_gates; do
    printf '%s\n' "$bat_gates" | /usr/bin/grep -qxF "$g" || missing="$missing $g"
done
if [ -n "$missing" ]; then
    no "ci.yml runs gate(s) that tools/battery.sh does not, so a local battery can be green while CI is red:$missing"
else
    ok "tools/battery.sh runs every gate ci.yml does"
fi

# AND THE COMPARISON ITSELF IS TESTED, because a loop that never finds a
# difference and a loop that cannot are the same green.
#
# THE SELF-TEST RUNS ONLY ON THE REAL TREE. It re-invokes this script against a
# fixture, and the first version let the fixture run re-invoke itself in turn --
# unbounded recursion, which the 300s arm timeout reported as rc 124 under a
# summary that had already printed. $BATTERY_ROOT being set is exactly "this is
# the inner run", so it is the guard.
if [ -n "${BATTERY_ROOT:-}" ]; then
    fin
fi
FIX=$(mktemp -d) || { no "could not make a fixture dir"; fin; }
trap 'rm -rf "$FIX"' EXIT INT TERM HUP
mkdir -p "$FIX/.forgejo/workflows" "$FIX/tools"
cat > "$FIX/.forgejo/workflows/ci.yml" <<'YML'
run: |
  sh tools/check-mutation-record.sh --from-event HEAD
  for t in tools/tests/t_*.sh; do sh "$t"; done
  cargo test --locked --workspace
  cargo clippy --locked --workspace
  cargo fmt --all -- --check
  sh tools/brand-new-gate.sh
YML
cat > "$FIX/tools/battery.sh" <<'BSH'
sh tools/check-mutation-record.sh
for t in tools/tests/t_*.sh; do sh "$t"; done
cargo test --locked --workspace
cargo clippy --locked --workspace
cargo fmt --all -- --check
BSH
OUT=$(BATTERY_ROOT="$FIX" sh "$0" 2>&1); frc=$?
if [ "$frc" -ne 0 ] && printf '%s\n' "$OUT" | /usr/bin/grep -q 'brand-new-gate'; then
    ok "a gate present only in ci.yml is detected and named"
else
    no "the comparison did not catch a CI-only gate; it cannot fail, so its green means nothing (rc=$frc)"
    printf '%s\n' "$OUT" | sed 's/^/         /'
fi

# ---------------------------------------------------------------------------
# ci.yml STATES A RULE ABOUT ITSELF, AND NOW SOMETHING CHECKS IT. Its header
# says "rc 124 reported separately from a failure". On 2026-11-18 three of its
# five timed steps did not -- including the mutant sweep, which is the step
# most likely to meet a budget. It failed, and I could not tell a TIMEOUT from
# a surviving mutant: the job said "Failing after 20m24s" and nothing more.
#
# A timeout is a CAPACITY finding and a failure is a CODE finding, and a step
# that cannot tell them apart sends you looking in the wrong place. Which is
# what happened: I measured the mutant sweep locally at 542s to test a
# hypothesis the step should simply have reported.
#
# THE PROBE STEP IS EXEMPT BY DESIGN -- its timeouts end in `|| echo`, because
# naming what is absent is its whole job and nothing there is fatal.
timed_steps_report_124() {
    python3 - "$1" <<'PY'
import re, sys, pathlib
y = pathlib.Path(sys.argv[1]).read_text()
steps = re.split(r"\n      - name: ", y)[1:]
bad = []
for s in steps:
    name = s.split("\n", 1)[0].strip()
    if "non-fatal" in name:
        continue
    if re.search(r"timeout \d+", s) and "124" not in s:
        bad.append(name)
print(" ".join(f"[{b[:40]}]" for b in bad))
PY
}
missing=$(timed_steps_report_124 "$CI")
if [ -z "$missing" ]; then
    ok "every timed step in ci.yml reports rc 124 separately, which is its own header's rule"
else
    no "a timed step cannot tell a timeout from a failure, against ci.yml's own stated rule: $missing"
fi


# AND THE BATTERY'S OWN OPTIONS REFUSE RATHER THAN RUN.
#
# WHY. Until 2026-12-28 anything other than --no-mutants fell through the one
# `[ "$1" = --no-mutants ]` test and ran the WHOLE battery, mutants included.
# `tools/battery.sh --help` was therefore a multi-hour run that printed no
# usage, which is exactly what a reader probing the script for its options
# types first -- and that reader is also the least able to tell a long silence
# from a hang. Found by doing it.
#
# THE ASSERTION THAT MATTERS IS "RAN NOTHING", not the exit code: a refusal
# that still starts the gates has not refused. Each gate prints a `=== `
# header, so zero of those is the evidence. These three invocations are safe to
# make from inside an arm BECAUSE they refuse before any gate -- that is the
# property under test.
#
# WHAT IS DELIBERATELY NOT DONE HERE, and the reason is the header above.
# The obvious control -- run --no-mutants and watch it start -- RECURSES: the
# battery runs the arms, this arm runs the battery, and nothing bounds it. I
# built that version and it reached 255 live processes and a load average of
# 461 before I killed it. The $BATTERY_ROOT guard above protects this script's
# own self-test re-invocation; it does not protect a battery this script
# starts, because the battery passes it nothing. So the control is taken from
# the SOURCE instead, and it is weaker on purpose: it proves the enumeration
# still admits the real option, not that the option then works.
batt() { ( cd "$ROOT" && timeout "${2:-20}" sh tools/battery.sh $1 >"$TMPB" 2>&1 ); }
TMPB=$(mktemp) || { no "no temp file for the option arms"; fin; }
# `grep -c` prints 0 AND exits 1 when it matches nothing, so a trailing
# `|| echo 0` fires as well and the helper answers "0\n0" -- which compares
# equal to nothing. Take the count and let the non-zero status pass.
gates_ran() { n=$(/usr/bin/grep -c '^=== ' "$TMPB" 2>/dev/null) || :; printf '%s' "${n:-0}"; }

batt --help 20; rc=$?
if [ "$rc" = 0 ] && [ "$(gates_ran)" = 0 ] && /usr/bin/grep -q '^usage: tools/battery.sh' "$TMPB"; then
    ok "--help prints usage, exits 0 and runs no gate"
else
    no "--help: rc $rc, $(gates_ran) gate(s) started, usage lines $(/usr/bin/grep -c '^usage:' "$TMPB")"
fi

batt --no-such-option 20; rc=$?
if [ "$rc" = 64 ] && [ "$(gates_ran)" = 0 ]; then
    ok "an unknown option exits 64 (EX_USAGE) and runs no gate"
else
    no "an unknown option: rc $rc (want 64), $(gates_ran) gate(s) started (want 0)"
fi

batt "--no-mutants extra" 20; rc=$?
if [ "$rc" = 64 ] && [ "$(gates_ran)" = 0 ]; then
    ok "a second argument exits 64 and runs no gate"
else
    no "a second argument: rc $rc (want 64), $(gates_ran) gate(s) started (want 0)"
fi
rm -f "$TMPB"

# THE SOURCE-LEVEL CONTROL, so the three arms above cannot pass against a
# parser that refuses everything: the options the usage text documents and the
# options the case statement admits are read out of the file and compared. A
# hand-kept list here would drift from the script, which is this file's whole
# argument, so neither side is written down.
BAT="$ROOT/tools/battery.sh"
# Every option in each case LABEL, not just the first: `-h|--help)` begins
# with the short form, so a line-anchored match silently misses --help and the
# comparison then reports the parser as narrower than it is. Take the text
# before the `)`, split the alternatives, keep the long forms.
#
# ANCHORED WHOLE-TOKEN (`grep -x`), not a prefix match. With `-oE '^--[a-z-]+'`
# a case label renamed to `--no-mutantsX` still READ as `--no-mutants`, because
# the match stopped at the capital -- so a mutant that removed the real option
# from the parser SURVIVED this control. Found by running that mutant.
admitted=$(/usr/bin/sed -n '/^case "${1:-}" in/,/^esac/p' "$BAT" \
    | /usr/bin/sed -n 's/^ *\([^)]*\)).*/\1/p' | tr '|' '\n' \
    | tr -d ' ' | /usr/bin/grep -xE '\-\-[a-z-]+' | sort -u)
documented=$(/usr/bin/sed -n '/^usage: tools\/battery.sh/,/^USAGE/p' "$BAT" \
    | tr ' ,' '\n\n' | /usr/bin/grep -xE '\-\-[a-z-]+' | sort -u)
if [ -z "$admitted" ] || [ -z "$documented" ]; then
    no "read $(printf '%s' "$admitted" | /usr/bin/grep -c .) admitted and $(printf '%s' "$documented" | /usr/bin/grep -c .) documented option(s); one side is empty so nothing is compared"
elif [ "$admitted" = "$documented" ]; then
    ok "the options the parser admits are exactly the ones usage documents ($(printf '%s' "$admitted" | tr '\n' ' '))"
else
    no "the parser admits [$(printf '%s' "$admitted" | tr '\n' ' ')] but usage documents [$(printf '%s' "$documented" | tr '\n' ' ')]"
fi

fin
