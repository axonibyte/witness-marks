# The wire, driven — what the first day of use found, and what it said about the rest

Section 10 test 4 (ibis) logged nineteen incidents in one day; eleven were
defects in code written this week, and fixing them turned up the larger
finding under them: with the envelope now saying why it refuses, a probe of
every tool on the wire showed `solid.ray`, `solid.gap_below`, `solid.at`,
`solid.clearance` and `solid.interference` REFUSED on every real model,
`solid.section` refused on every cut, and every `csg.*` tool refused the
harness. Every one had passed its in-crate cells. The rediscovery matrix's
"re-found" verdicts cite those cells; they were never readings of the wire.

## The causes, each a reading

- **The extent rule applied to answers that have no extent.** `Status::derive`
  refuses an answer with no measured bbox, rightly for a measurement of a
  solid. A probe's answer is about a point or a ray and carries no box; a
  section's bbox is two-dimensional and read as none. `wrap_without_extent`
  (probes) and `wrap_section` (the cut lifted into the model's frame at the
  plane, zero thick, which is the truth of a cut) keep the rest of the
  derivation -- the provider's errors fail, an UNRESOLVED value refuses, the
  empty flag empties -- and drop the one rule that does not apply.
- **A modifier the fixture never had.** The harness ghosts its can with `%`,
  and the construction-tree parser read a node head as an identifier, so the
  dump refused at the `%`. The parser reads `%`, `#`, `!` and `*` and keeps
  them on the node; `%` and `*` geometry is absent from a render and has no
  bounds, `#` is geometry.
- **The rest of ibis's list:** every Customizer header spelling names its
  group (t4-002); a module's parameter list is `params`, as a client read it
  (t4-007); `detailed=true` asks the provider for its 400-point cap, which any
  round feature at the default $fn needs (t4-004); a plane that misses the
  model is `empty` with the provider's note, not `failed` with nothing
  (t4-005); a truncated body list is said in warnings as well as in the value
  (t4-009); a diff side that omits a parameter takes the file's value
  (t4-010); an incident file is read by what it holds, not by two names, so a
  log under its own source is assessable (t4-006).

## The instrument that measures the wire

`tools/tests/t_studio_wire.sh`, eleven arms, both binaries through the pinned
provider on the harness: the four Layer E tools, the five probe tools, the
section empty and detailed, the construction tree with its modifier, and
`claim.stale` moving a Scad claim as a structured record. It runs in the
battery. The in-crate cells pin readers against captured replies; this pins
what a client gets.

## What it means for the numbers already recorded

"65 re-found" stands as what it was: the in-crate instrument finds the
incident when the fixture is perturbed. It never meant a client could ask.
From this commit the two are measured apart, and the README under tests/corpus
says so.

## The mutants

| mutant | what it falsifies |
| --- | --- |
| `probe-judged-by-extent` | a probe refused for having no box |
| `section-subject-not-lifted` | a section with no subject in the model's frame |
| `components-truncation-silent` | the truncation said in the value only |
| `header-needs-a-space` | `/*[Name]*/` not a group header |
| `diff-omitted-side-stays-null` | an omitted side reported null where the file knows the value |
| `incident-files-by-name` | a log under its own source name invisible to cost.py |
| `csg-modifier-not-read` | the harness dump refusing at its `%` |
| `csg-ghost-counts-as-geometry` | the ghost can inside the cutter's bounds |
| `section-detailed-not-sent` | `detailed=true` not reaching the provider (the wire arm dies) |
| `empty-section-reads-failed` | a missed plane reported failed (the wire arm dies) |

Ten recorded; each killed by the cell or arm named in its `expect-fail`.
