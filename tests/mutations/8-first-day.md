# The first day of outside use — what the three loggers found, and what each fix falsifies

Section 10 tests 1, 2 and 4 ran on three boxes on 2026-12-31 (ibis, quill,
trace) and produced five findings the same night, issues 65 through 69.
Each closes here as it lands, with the mutant that would have caught it.

## Issue 66 — `penetration_mm` was a lower bound wearing a length's name

trace (main/158) and quill (/159) read `penetration_mm: 2.5` on two 10 mm
cubes overlapping 5 mm and asked whether it was half-depth or a fault. It is
neither: the provider (openscad-mcp 0.6.1, geom.py `_classify`) computes a
LOWER BOUND on the overlap depth from three kinds of evidence and keeps the
deepest -- a point where the surfaces cross pushed inside both solids, the
deepest vertex of one solid inside the other, and a sample of the shared box
-- and a witness's depth is its distance to the nearer surface, so a witness
at the center of a 5 mm slab reads 2.5. The envelope carried the figure under
the provider's key and no definition, which is the shape the spec forbids.
Now: `penetration_lower_bound_mm`, beside `penetration_note` saying what it
is, and `witness_note` when a depth arrives with no point to justify it
(quill /162: one box reported the depth with `at: null`). Which of the three
evidences fired is not reported by the provider, and is left unread.

## The mutants

| mutant | what it falsifies |
| --- | --- |
| `penetration-note-dropped` | the figure travelling without its definition |
| `witness-note-silent` | a depth with no witness point passing unremarked |
| `penetration-read-from-distance` | the bound read from the wrong field (the wire arm dies: distance is 0.0 on an overlap) |

Three for issue 66; the scope family's follow below.

## Issues 65 and 67 — the scope family, one reader and three rules

quill-008: `solid.section` on a model that includes a file failed with the
provider's "Mixing 2D and 3D objects", naming the user's file for source the
tool generated. trace (main/168): one file answered `model.render` and
`solid.clearance` two ways. ibis t1-008: a claim verified green on 1.2 while
the geometry cut 0.6. One mechanism under the first two and a language rule
under the third, neither of which the envelope said a word about:

- The provider (openscad-mcp 0.6.1, `wrappers.py` `build_wrapper`) hoists
  every `include`/`use` line to file scope and wraps the rest of the model in
  a module. An include that DRAWS is instantiated at file scope, in 3-D,
  beside the 2-D cut (65); a model's `x = 42;` written after an include lands
  inside the module while the included file's modules stay at file scope with
  their own `x` (trace's door).
- `use` imports modules and functions and not variables, so a module reached
  through `use` reads its own file's assignments; an override at the model's
  scope reaches a claim's expression and never that geometry (67).

`wm_provider::scope` reads what a model reaches one level out -- lexically,
said so, resolved beside the model only, a reached file's own includes read
one level further for their assignments alone -- and answers three questions:
which includes draw, which names are assigned on both sides of an include,
which names a used file assigns for itself. The section tool carries the
first on whatever the provider answered (the cut is still attempted: a
lexical reader's wrong guess must not refuse a cut that would have worked;
the provider reports the mixed cut as an empty section with the OpenSCAD
error in its note, and the warning names the cause beside it). The pair
checks carry the second. `claim.verify` and `claim.stale` carry the third for
the names the claim reads, beside a verdict that is still the expression's.
`model.lint` reports all three as rules, and a model with any is not clean.

The fixture is `tests/fixtures/scope/` (three files, self-contained, no
numbers recorded); its README says what each file is for.

## The mutants, continued

| mutant | what it falsifies |
| --- | --- |
| `scope-refs-unread` | a model reaching nothing (the reader's cells die) |
| `hoist-warning-silent` | the section cut with the hoist unsaid (the wire arm dies) |
| `use-shadow-silent` | a claim passing on an override a used file never sees, unsaid (the wire arm dies) |
| `lint-scope-rules-dropped` | lint calling the fixture clean (the wire arm dies) |

## Issue 68 — `solid_count` counts merged bodies, not parts

trace (main/163): 26 cards of 0.3 mm leaning edge to edge measured volume
exact for 26 and 16 bodies, `watertight` true, nothing said. The kernel
unions what touches, honestly; a caller reading the count as a part count
was wrong with no warning. The figure now travels with `solid_count_note`
saying what it counts, and `solid.measure` warns when the model instantiates
more things at its top level than the kernel reports bodies -- lexically
(`scope::draws` on the model's own file), so a loop that draws many is
under-counted and the warning stays quiet rather than wrong; the note covers
that case.

## Issue 69 — a `$` parameter does not reach a file-scope assignment

trace (main/163), REPRODUCED on matrix 2027-01-01 before anything was
changed: `model.render` at `$t` 0 and 1 exports the same STL for
`h = 10 + 20 * $t; cube([10, 10, h]);` and different ones for the inline
form, while `model.echo` evaluates `h` to 30 at `$t = 1`. Two provider paths
(export, eval) and two behaviors; `$` is the discriminator. The export is
still made; the answer now names each `$`-parameter a top-level assignment's
value mentions, the line, and the remedy (use it inline, or make the
assignment a function of it). Forty identical frames will at least say why.

## The mutants, concluded

| mutant | what it falsifies |
| --- | --- |
| `solid-count-note-dropped` | the count travelling without its definition |
| `merged-parts-unwarned` | two touching cubes reported as one body with nothing said (the wire arm dies) |
| `dollar-param-warning-silent` | a `$t` in a file-scope value going unnamed |

## Item 4 — the comparison, and the log that is a record

`tests/corpus/compare-2027-01-01.md` is the first reading of the three
outside logs against the corpus. quill's log writes `[[entry]]`; the first
run renamed it by hand, and fable ruled (wm-gate-staffing/84) that a pushed
log is a record read under its own key. `tools/corpus-compare.py` reads
`[[entry]]` beside `[[incident]]`, a third key is skipped by name as before,
and the run repeated on the file as pushed gives the same distance.

| mutant | what it falsifies |
| --- | --- |
| `compare-entry-key-ignored` | quill's log dropping out of every rerun (the arm dies) |

Eleven recorded in this file; each killed by the cell or arm named in its
`expect-fail`. Issues 65 through 69 are closed by this file's three commits,
and item 4 of cal's list by the fourth.
