#!/usr/bin/env python3
"""Two incident sets, side by side (spec §10 test 2).

Test 2 asks whether a second agent's failures cluster differently. This prints
the two class distributions and the distance between them, with the sample
sizes beside every figure, and says nothing about whether the difference is
"material": that is the reader's judgment over numbers this tool refuses to
summarize into a word.

usage: corpus-compare.py A_DIR B_DIR [--label-a NAME] [--label-b NAME]
                         [--note TEXT ...]

A_DIR and B_DIR each hold TOML files with [[incident]] tables (the corpus's
own schema: id, class in A-G or empty, ...), or [[entry]] tables with the same
fields -- quill's test-2 log (quill/test2-can-cutter d6c78e5) is written that
way, and a pushed log is a RECORD: it is read under its own key, never
renamed to fit this tool (fable, wm-gate-staffing/84). Every TOML under a
directory is read; a file with neither key is skipped by name.

exit codes, each meaning a different thing:
  0  both sets read and compared
  3  a set holds no incident, so there is no distribution to compare
  4  an incident carries a class outside A-G or empty
  5  the same id appears twice in one set
"""
import os
import sys
import tomllib

sys.dont_write_bytecode = True

CLASSES = ["A", "B", "C", "D", "E", "F", "G", ""]
# The table names an incident log may use. `incident` is the corpus's; `entry`
# is quill's. A file carrying BOTH is read under `incident` alone.
INCIDENT_KEYS = ("incident", "entry")
E_EMPTY = 3
E_BAD_CLASS = 4
E_DUPLICATE = 5


def arg(args, flag, default):
    return args[args.index(flag) + 1] if flag in args else default


def load(directory):
    incidents, skipped = [], []
    for name in sorted(os.listdir(directory)):
        if not name.endswith(".toml"):
            continue
        with open(os.path.join(directory, name), "rb") as fh:
            doc = tomllib.load(fh)
        key = next((k for k in INCIDENT_KEYS if k in doc), None)
        if key is None:
            skipped.append(name)
            continue
        incidents.extend(doc[key])
    return incidents, skipped


def distribution(incidents, label):
    seen = set()
    counts = {c: 0 for c in CLASSES}
    for i in incidents:
        iid = i.get("id", "?")
        if iid in seen:
            print(f"corpus-compare: {label}: `{iid}` appears twice", file=sys.stderr)
            sys.exit(E_DUPLICATE)
        seen.add(iid)
        c = i.get("class", "")
        if c not in CLASSES:
            print(f"corpus-compare: {label}: `{iid}` has class {c!r}, not one of A-G or empty", file=sys.stderr)
            sys.exit(E_BAD_CLASS)
        counts[c] += 1
    return counts


def main():
    args = sys.argv[1:]
    dirs = [a for a in args if not a.startswith("--") and a not in (arg(args, "--label-a", None), arg(args, "--label-b", None))]
    # positional: the two directories, in order, skipping values of flags
    positional = []
    skip = False
    for i, a in enumerate(args):
        if skip:
            skip = False
            continue
        if a in ("--label-a", "--label-b", "--note"):
            skip = True
            continue
        positional.append(a)
    if len(positional) != 2:
        print(__doc__, file=sys.stderr)
        return 64
    a_dir, b_dir = positional
    label_a = arg(args, "--label-a", os.path.basename(os.path.normpath(a_dir)))
    label_b = arg(args, "--label-b", os.path.basename(os.path.normpath(b_dir)))
    notes = [args[i + 1] for i, a in enumerate(args) if a == "--note" and i + 1 < len(args)]

    a_inc, a_skip = load(a_dir)
    b_inc, b_skip = load(b_dir)
    for label, inc in ((label_a, a_inc), (label_b, b_inc)):
        if not inc:
            print(f"corpus-compare: {label} holds no incident, so there is no distribution to compare", file=sys.stderr)
            return E_EMPTY
    da, db = distribution(a_inc, label_a), distribution(b_inc, label_b)
    na, nb = len(a_inc), len(b_inc)

    # TOTAL VARIATION DISTANCE between the two class proportions: half the sum of
    # absolute differences, 0 when identical, 1 when disjoint. One number that
    # is a DISTANCE, not a verdict; the sizes beside it say how much it can mean.
    tvd = 0.5 * sum(abs(da[c] / na - db[c] / nb) for c in CLASSES)

    print(f"-- {label_a}: {na} incident(s); {label_b}: {nb} incident(s)")
    print(f"   {'class':8} {label_a[:12]:>12} {'':>7} {label_b[:12]:>12}")
    for c in CLASSES:
        name = c if c else "(none)"
        print(f"   {name:8} {da[c]:>6} {100 * da[c] / na:5.1f}% {'':>1} {db[c]:>6} {100 * db[c] / nb:5.1f}%")
    print(f"-- blank-class fraction: {label_a} {da['']}/{na} = {100 * da[''] / na:.1f}%, {label_b} {db['']}/{nb} = {100 * db[''] / nb:.1f}%")
    print(f"-- total variation distance {tvd:.3f} over {na} and {nb} incidents (0 identical, 1 disjoint); no verdict is drawn here")
    for n in notes:
        print(f"-- known term: {n}")
    for label, skipped in ((label_a, a_skip), (label_b, b_skip)):
        if skipped:
            print(f"-- {label}: skipped {', '.join(skipped)} (no [[incident]] table)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
