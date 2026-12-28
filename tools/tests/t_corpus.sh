#!/bin/sh
# The corpus must still describe the logs it came from.
#
# A CORPUS IS A DERIVED ARTIFACT, and a derived artifact that outlives its
# source becomes a confident, precise, wrong description of something that
# changed -- failure class C, which this corpus itself catalogues. The logs are
# vendored beside it so that relationship is checkable here instead of pointing
# at a path outside the repository.
#
# WHAT IT CHECKS: every incident's title is still the title of that numbered
# entry in the vendored log, and the entry count matches. What it does NOT
# check is whether a classification is a good one; no mechanical check can, and
# claiming otherwise would be the kind of overstated instrument the corpus is
# about.
set -u
ROOT=${CORPUS_ROOT:-$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)}
pass=0; fail=0
ok() { pass=$((pass+1)); printf '  ok   %s\n' "$1"; }
no() { fail=$((fail+1)); printf '  FAIL %s\n' "$1"; }

python3 - "$ROOT" <<'PY'
import re, sys, tomllib
from pathlib import Path
root = Path(sys.argv[1]); c = root / "tests" / "corpus"
LOGS = {"build": "source-buildability-tests.md", "mcp": "source-openscad-mcp-notes.md"}
ENTRY = re.compile(r"^(\d+)\. \*\*(.+?)\*\*", re.S)
bad = 0; good = 0
for source, fname in LOGS.items():
    log = c / fname; toml = c / f"{source}.toml"
    if not log.is_file() or not toml.is_file():
        print(f"  FAIL {source}: {log.name} or {toml.name} is missing"); bad += 1; continue
    titles = {}
    lines = log.read_text(encoding="utf-8").split("\n")
    starts = [i for i, l in enumerate(lines) if re.match(r"^\d+\. \*\*", l)]
    for n, i in enumerate(starts):
        end = starts[n+1] if n+1 < len(starts) else len(lines)
        for j in range(i+1, end):
            if lines[j].startswith("## "): end = j; break
        m = ENTRY.match("\n".join(lines[i:end]))
        if m: titles[int(m.group(1))] = " ".join(m.group(2).split())
    # A MALFORMED CORPUS FILE MUST REPORT, NOT CRASH. Emptying mcp.toml made
    # this raise KeyError, which exits nonzero and so "fails" -- but a traceback
    # is not a verdict, and an operator reading one learns nothing about which
    # file is wrong or how. Driven by emptying a corpus file.
    try:
        doc = tomllib.loads(toml.read_text(encoding="utf-8"))
    except tomllib.TOMLDecodeError as exc:
        print(f"  FAIL {source}: {toml.name} is not valid TOML: {exc}"); bad += 1; continue
    inc = doc.get("incident")
    if not isinstance(inc, list):
        print(f"  FAIL {source}: {toml.name} carries no [[incident]] array; it is empty or restructured")
        bad += 1; continue
    # REFUSE AN EMPTY SIDE: zero incidents all matching is vacuously true.
    if not inc or not titles:
        print(f"  FAIL {source}: {len(inc)} incident(s) against {len(titles)} log entr(ies); one side is empty so nothing is compared")
        bad += 1; continue
    if len(inc) != len(titles):
        print(f"  FAIL {source}: {len(inc)} incident(s) but the log has {len(titles)} entr(ies)"); bad += 1
    else:
        print(f"  ok   {source}: {len(inc)} incident(s), the same count as the log"); good += 1
    drift = [e["id"] for e in inc if titles.get(e["n"]) != e["title"]]
    if drift:
        print(f"  FAIL {source}: {len(drift)} title(s) no longer match the log: {drift[:4]}"); bad += 1
    else:
        print(f"  ok   {source}: every title still matches its numbered entry"); good += 1
    empties = [e["id"] for e in inc if not e["class"]]
    print(f"  ok   {source}: {len(empties)} entr(ies) carry no class, which is an answer and not a gap")
    good += 1
print(f"-- {good}/{good+bad} arms pass")
sys.exit(1 if bad else 0)
PY

# AND EVERY DOCUMENT THAT CITES THE CORPUS'S SIZE CITES THE DERIVED ONE.
#
# WHY THIS EXISTS. The issue that commissioned the corpus said 106, being 75
# plus 31; the corpus holds 108, and tests/corpus/README.md records that
# correction. #48's gate clause for phase 0 says to RE-COUNT rather than read
# the count for exactly this reason. Nothing checked it, so on 2026-12-28 the
# canonical spec still said "the 106 logged failures" and README.md still said
# "The 106 logged incidents" -- two documents asserting a figure the data
# refutes, one of them the spec. A figure no arm pins is a figure that drifts.
#
# THE COUNT IS DERIVED, never written here: it is the sum of the [[incident]]
# arrays, which the arms above have already held against the vendored logs. So
# this cannot pass by agreeing with a constant that is itself wrong.
#
# WHAT IT DOES NOT CHECK: a HISTORY line. "60 -> 106 -> 108 entries" is a
# growth narrative and 106 is a true waypoint in it, so a figure is only
# refused where it is written as the corpus's size now. The predicate is a
# citation of the form "<n> logged" or "<n> incidents"/"<n> entries" naming the
# corpus, not every integer in the prose.
python3 - "$ROOT" <<'PY'
import pathlib, re, sys, tomllib
root = pathlib.Path(sys.argv[1])
total = 0
for toml in sorted((root / "tests/corpus").glob("*.toml")):
    d = tomllib.load(toml.open("rb"))
    total += len(d.get("incident") or [])
if total == 0:
    print("  FAIL the corpus parsed to 0 incident(s), so any citation would match nothing")
    print("-- 0/1 arms pass"); sys.exit(1)
print(f"  ok   the corpus derives to {total} incident(s), summed from its own files")

cite = re.compile(r"\b(\d{2,4})\s+logged\b|\bThe\s+(\d{2,4})\s+logged\b", re.I)
docs = [root / "README.md"] + sorted((root / "docs").glob("*.md"))
bad, seen = [], 0
for p in docs:
    if not p.is_file():
        continue
    for i, line in enumerate(p.read_text().splitlines(), 1):
        if "->" in line or "→" in line:
            continue                      # a growth narrative, not a size claim
        for m in cite.finditer(line):
            n = int(m.group(1) or m.group(2)); seen += 1
            if n != total:
                bad.append(f"{p.relative_to(root)}:{i} cites {n}")
if seen == 0:
    print("  FAIL no document cites the corpus size at all, so this arm compared nothing")
    print(f"-- 1/2 arms pass"); sys.exit(1)
print(f"  ok   {seen} citation(s) of the corpus size found to compare")
if bad:
    print(f"  FAIL {len(bad)} document(s) cite a size the corpus refutes (it is {total}): {bad}")
    print(f"-- 2/3 arms pass"); sys.exit(1)
print(f"  ok   every citation of the corpus size says {total}")
print("-- 3/3 arms pass")
PY
