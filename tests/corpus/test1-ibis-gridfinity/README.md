# Section 10 test 1 -- a second harness part, logged (ibis, 2026-12-31)

The falsification plan's test 1: *a second harness produces classes outside
A-G*. One actor who did not write the corpus takes a part the project's author
did not design, drives it through `witness-marks-studio` and the core, and
logs every incident the corpus's way: the schema of `tests/corpus/build.toml`
(id, source, n, title, class, class_why, state, measurement, fix), a cost
verdict per incident in `cost.toml` (never `unknown`), and the claims written
beside them in `claims.toml`. The two figures the test turns on: the
blank-class fraction against the corpus's 10 of 108, and any incident that
none of A-G can absorb.

Staffing: fable, thread:wm-gate-staffing/45; taken at /67; quill at /68.

## The part

A Gridfinity bin for ten SFP+ transceivers, an item the OKC racks hold:
module body 56.5 x 13.4 x 8.5 mm from the SFF-8432 MSA, lying flat one per
slot. Built on gridfinity-rebuilt-openscad 2.0.0 (Kenneth Hodson, MIT
License, commit 910e22d, tag 2.0.0, cloned 2026-12-31), vendored whole under
`models/gridfinity-rebuilt-2.0.0/` with its LICENSE and the untouched
`gridfinity-rebuilt-bins.scad` the bin was cut from. The library's own
constants are read, not restated: wall `d_wall` 0.95, divider `d_div` 1.2,
grid 42, base height 7, in `src/core/standard.scad`.

## Files

| file | what |
| --- | --- |
| `build.toml` | the incidents, ids `t1-NNN`, source `t1` (the name `tools/cost.py` reads) |
| `cost.toml` | one verdict per incident, measurement or scope, with why |
| `claims.toml` | every claim written, with the incident it stands beside and the number it read |
| `days.md` | the session: the task, the tools, the time, every number the other files cite |
| `models/sfp-bin.scad` | the bin: the stock bins file with gridx 4, gridy 2, gridz 3, divx 10 |
| `models/gridfinity-rebuilt-2.0.0/` | the library as cloned, plus the one fix below |
| `models/cutouts-divider.patch` | the fix to `src/core/cutouts.scad` (the original kept as `cutouts.scad.orig`) |
| `mcp.toml` | empty on purpose; `tools/cost.py` reads it by name |

## Declaration

I wrote none of the corpus and read it only as the phase-3 and phase-6 gate;
these incidents are a user's. The library is a third party's; the bin's four
parameters are mine; the target's dimensions are the MSA's.

## What test 1 got

Twelve incidents, two with no class (17% against the corpus's 9%, on a
sample of twelve), and one of those two is a candidate for a class the
seven do not have:

**t1-008, scope divergence.** The claim `divider_wall = d_div/2` was
evaluated at file scope, where `d_div = 2.4;` had been set after the
include, and passed at 1.2. The geometry is cut by `cgs()` in
`src/core/cutouts.scad`, which runs under `use` and reads `d_div` from its
own include of `standard.scad`: 1.2, divider 0.6, and the ray and the
section said so. One symbol, one job, two bindings, and nothing in the
claims layer compares the scope it evaluates in with the scope the geometry
is built in. It is not B (the instrument answered its question correctly),
not C (nothing was invalidated later), not F (the symbol is not overloaded).
The lint already models this boundary for `$`-variables and warns about
it 28 times here, for a harm that cannot happen (t1-002); the plain-variable
case, which did happen, it does not model.

The other blank, t1-007, is the library's 0.6 mm divider wall: a correct
reading of a wrong part, the same shape as t4-003. The remaining ten are B
(seven), A (two) and C (one). Ten of twelve are about the instruments.

Claims: six records, four written cold before any fix, two rewritten after
the library fix because they encoded the formula the fix changed (t1-009, a
textbook C). The first claim failed the part correctly (0.6 against 0.8) and
would have passed it wrongly under the first fix (t1-008). Six claims for
twelve incidents.

What the blank fraction does not say: twelve is a small sample from one
session, and t1-008 came from a fix I chose; a user who edits the library
directly never meets it. It is recorded as a candidate, not a class.
