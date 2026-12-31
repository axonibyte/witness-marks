#!/bin/sh
# Spec §10 test 3's instrument: claims retrofitted onto the harness are
# EVALUATED against the pinned model and their citations COUNTED. These arms
# construct their worlds, so they hold whatever the committed claims file
# grows to; the one reading of the committed file asserts what it says of the
# model as pinned.
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
pass=0; fail=0
ok() { pass=$((pass+1)); printf '  ok   %s\n' "$1"; }
no() { fail=$((fail+1)); printf '  FAIL %s -- %s\n' "$1" "$2"; }
judge() { if [ "$2" = 0 ]; then ok "$1"; else no "$1" "$3"; fi; }
fin() { printf -- '-- %d/%d arms pass\n' "$pass" $((pass+fail)); [ "$fail" = 0 ] || exit 1; exit 0; }

TOOL="$ROOT/tools/claims-retrofit.py"
[ -r "$TOOL" ] || { no "tools/claims-retrofit.py is missing" ""; fin; }
TMP=$(mktemp -d) || { no "mktemp failed" ""; fin; }
trap 'rm -rf "$TMP"' EXIT
# One build, so the arms below measure the tool and not cargo's clock.
( cd "$ROOT" && cargo build -q -p witness-marks ) || { no "witness-marks did not build" ""; fin; }
SERVER="$ROOT/target/debug/witness-marks"
rc_of() { ( cd "$ROOT" && timeout 600 python3 "$TOOL" --claims "$1" --server "$SERVER" ${2:-} >"$TMP/out" 2>&1 ); echo $?; }

claim() { # name expression lo hi catches-toml-array
    printf '\n[[claim]]\nname = "%s"\nexpression = "%s"\nrange = [%s, %s]\nunit = "mm"\nbecause = "constructed"\ncatches = %s\n' "$1" "$2" "$3" "$4" "$5"
}

# -- THE COMMITTED FILE, read once: every claim evaluates, and the harness as
#    pinned satisfies all of them. A fail here is a finding about the model or
#    the claim, and either wants a human before the number is quoted.
got=$(rc_of "$ROOT/tests/fixtures/can_cutter/claims.toml" --report)
n=$(/usr/bin/grep -c '^\[\[claim\]\]' "$ROOT/tests/fixtures/can_cutter/claims.toml")
[ "$got" = 0 ] && /usr/bin/grep -q "^-- $n claim(s) against can_cutter.scad: $n pass, 0 fail, 0 refused" "$TMP/out"
judge "the committed claims all evaluate against the pinned harness and all pass ($n of them)" $? "rc $got: $(head -3 "$TMP/out" | tr '\n' ' ')"

# -- A CITATION TO NOTHING REFUSES.
{ printf '[cost]\nstarted = "x"\n'; claim "c" "can_clearance" 0 1 '["build-999"]'; } > "$TMP/bad-cite.toml"
got=$(rc_of "$TMP/bad-cite.toml")
[ "$got" = 3 ] && /usr/bin/grep -q "not an incident in the corpus" "$TMP/out"
judge "a claim citing an incident the corpus does not hold refuses: a citation to nothing inflates the count" $? "rc $got"

# -- A CLAIM THE MODEL CANNOT EVALUATE IS NOT A VERDICT.
{ printf '[cost]\nstarted = "x"\n'; claim "c" "no_such_symbol_here" 0 1 '[]'; } > "$TMP/unknown-var.toml"
got=$(rc_of "$TMP/unknown-var.toml")
[ "$got" = 4 ] && ! /usr/bin/grep -q "every one of" "$TMP/out"
judge "a claim on a symbol the model does not have is REFUSED (rc 4), never counted as evaluated" $? "rc $got: $(tail -1 "$TMP/out")"

# -- THE INCIDENT COUNT IS DISTINCT, AND COUNTED.
{ printf '[cost]\nstarted = "x"\n'; claim "c1" "can_clearance" 0 1 '["build-001", "build-002"]'; claim "c2" "wall" 0 100 '["build-002", "build-003"]'; } > "$TMP/overlap.toml"
got=$(rc_of "$TMP/overlap.toml" --report)
[ "$got" = 0 ] && /usr/bin/grep -q "^-- 3 distinct incident(s) cited of" "$TMP/out"
judge "two claims citing four ids with one shared count as THREE distinct incidents, not four" $? "rc $got: $(/usr/bin/grep -o '[0-9]* distinct' "$TMP/out")"

# -- A CLAIM THAT DOES NOT SAY WHAT IT CATCHES IS MALFORMED.
printf '[cost]\nstarted = "x"\n\n[[claim]]\nname = "c"\nexpression = "wall"\nrange = [0, 100]\nunit = "mm"\nbecause = "constructed"\n' > "$TMP/no-catches.toml"
got=$(rc_of "$TMP/no-catches.toml")
[ "$got" = 5 ] && /usr/bin/grep -q 'no `catches`' "$TMP/out"
judge "a claim with no catches field refuses: an empty list is an answer, an absent one is not" $? "rc $got"

fin
