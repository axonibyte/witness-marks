#!/bin/sh
# Spec §10 test 2's instrument: two incident sets, their class distributions
# side by side, the distance between them, and no verdict. Constructed worlds.
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
pass=0; fail=0
ok() { pass=$((pass+1)); printf '  ok   %s\n' "$1"; }
no() { fail=$((fail+1)); printf '  FAIL %s -- %s\n' "$1" "$2"; }
judge() { if [ "$2" = 0 ]; then ok "$1"; else no "$1" "$3"; fi; }
fin() { printf -- '-- %d/%d arms pass\n' "$pass" $((pass+fail)); [ "$fail" = 0 ] || exit 1; exit 0; }
TOOL="$ROOT/tools/corpus-compare.py"
[ -r "$TOOL" ] || { no "tools/corpus-compare.py is missing" ""; fin; }
TMP=$(mktemp -d) || { no "mktemp failed" ""; fin; }
trap 'rm -rf "$TMP"' EXIT
rc_of() { ( cd "$ROOT" && python3 "$TOOL" "$@" >"$TMP/out" 2>&1 ); echo $?; }
inc() { # dir file id class
    printf '\n[[incident]]\nid = "%s"\nsource = "x"\nn = 1\ntitle = "t"\nclass = "%s"\nclass_why = "w"\nstate = "s"\nmeasurement = "m"\nfix = "f"\n' "$2" "$3" >> "$1"
}
world() { d="$TMP/$1"; mkdir -p "$d"; printf '%s' "$d"; }

A=$(world a); B=$(world b)
for i in 1 2 3 4; do inc "$A/one.toml" "a-$i" A; inc "$B/one.toml" "b-$i" A; done
got=$(rc_of "$A" "$B")
[ "$got" = 0 ] && /usr/bin/grep -q "total variation distance 0.000" "$TMP/out"
judge "two sets with the same distribution are at distance 0.000" $? "rc $got: $(/usr/bin/grep -o 'distance [0-9.]*' "$TMP/out")"

C=$(world c); for i in 1 2; do inc "$C/one.toml" "c-$i" B; done
got=$(rc_of "$A" "$C")
[ "$got" = 0 ] && /usr/bin/grep -q "total variation distance 1.000" "$TMP/out" && /usr/bin/grep -q "4 incident(s); c: 2 incident(s)" "$TMP/out"
judge "disjoint distributions are at distance 1.000 and both sizes are printed beside it" $? "rc $got: $(/usr/bin/grep -o 'distance [0-9.]*' "$TMP/out")"

D=$(world d); inc "$D/one.toml" "d-1" A; inc "$D/one.toml" "d-2" ""; inc "$D/one.toml" "d-3" ""; inc "$D/one.toml" "d-4" ""
got=$(rc_of "$A" "$D")
[ "$got" = 0 ] && /usr/bin/grep -q "d 3/4 = 75.0%" "$TMP/out"
judge "the blank-class fraction is counted from the set, 3 of 4" $? "rc $got: $(/usr/bin/grep -o 'blank-class fraction.*' "$TMP/out")"

! /usr/bin/grep -qi "material\|significant\|differ" "$TMP/out"
judge "no verdict word is printed: the distance is a number and the judgment is the reader's" $? "$(/usr/bin/grep -i 'material\|significant' "$TMP/out" | head -1)"

got=$(rc_of "$A" "$B" --note "three of the other logger's classes were read first")
[ "$got" = 0 ] && /usr/bin/grep -q "known term: three of the other" "$TMP/out"
judge "a known term handed in is printed with the comparison, so the contamination travels with the figure" $? "rc $got"

X=$(world x); inc "$X/one.toml" "x-1" H
got=$(rc_of "$A" "$X")
[ "$got" = 4 ]
judge "a class outside A-G or empty refuses (rc 4)" $? "rc $got"

Y=$(world y); inc "$Y/one.toml" "y-1" A; inc "$Y/two.toml" "y-1" B
got=$(rc_of "$A" "$Y")
[ "$got" = 5 ]
judge "an id appearing twice in one set refuses (rc 5)" $? "rc $got"

Z=$(world z); printf '[[cost]]\nid = "q"\nverdict = "unknown"\nwhy = "w"\n' > "$Z/cost.toml"
got=$(rc_of "$A" "$Z")
[ "$got" = 3 ] && /usr/bin/grep -q "holds no incident" "$TMP/out"
judge "a directory with TOML but no incident table holds no distribution and refuses (rc 3)" $? "rc $got"

W=$(world w); inc "$W/one.toml" "w-1" A; printf '[[cost]]\nid = "w-1"\nverdict = "unknown"\nwhy = "w"\n' > "$W/cost.toml"
got=$(rc_of "$A" "$W")
[ "$got" = 0 ] && /usr/bin/grep -q "skipped cost.toml" "$TMP/out"
judge "a non-incident TOML beside the incidents is skipped and named" $? "rc $got"

# -- THE TABLE NAME (fable, wm-gate-staffing/84): quill's log writes [[entry]]
#    with the corpus's fields. A pushed log is a record and is read under its
#    own key; a third key is neither, and is skipped by name as before.
mkdir -p "$TMP/e" "$TMP/i" "$TMP/r"
printf '[[entry]]\nid = "q-1"\nclass = "A"\n[[entry]]\nid = "q-2"\nclass = ""\n' > "$TMP/e/log.toml"
printf '[[incident]]\nid = "c-1"\nclass = "A"\n[[incident]]\nid = "c-2"\nclass = ""\n' > "$TMP/i/log.toml"
python3 "$TOOL" "$TMP/i" "$TMP/e" --label-a inc --label-b ent > "$TMP/out" 2>&1; got=$?
[ "$got" = 0 ] && /usr/bin/grep -q "inc: 2 incident(s); ent: 2 incident(s)" "$TMP/out" && /usr/bin/grep -q "distance 0.000" "$TMP/out"
judge "an [[entry]] log is read under its own key and compares at distance 0.000 with the same set as [[incident]]" $? "rc $got: $(head -3 "$TMP/out")"
printf '[[record]]\nid = "r-1"\nclass = "A"\n' > "$TMP/r/log.toml"
python3 "$TOOL" "$TMP/i" "$TMP/r" --label-a inc --label-b rec > "$TMP/out" 2>&1; got=$?
[ "$got" = 3 ] && /usr/bin/grep -q "holds no incident" "$TMP/out"
judge "a third table name is neither incident nor entry: the file is skipped and the set refuses as empty (rc 3)" $? "rc $got: $(head -3 "$TMP/out")"

fin
