# Layer E on the wire — edit, on the studio

Seven tools beside V and W on `witness-marks-studio`: `model.open`,
`model.parameters`, `model.modules`, `model.echo`, `model.lint`,
`model.render`, `model.diff`. The studio's tripwire moves to sixteen, the
spec's count for E, V and W; the surface measures 13,131 bytes against the
15,000 cap, the largest tool `view.explode` at 1,411.

## Built last, and why that was right

§10 flags this layer as mostly unevidenced and the roadmap put it behind V
and W. It is here so its falsifier can be run -- a week on files the author
did not write, logged the way the first 108 were -- and nothing in it claims
that week has happened.

## What had to be measured before a reader could be written

Eight captures (`tests/fixtures/layer-e/CAPTURED.toml`), two against a
CONSTRUCTED model because the harness has no include, no missing library and
no unknown module, and a reader of `references` or `records` has to have seen
them.

**`validate` has two verdicts and they disagree.** Syntax mode calls a model
with a missing `use` and an unknown module VALID -- both are warnings to
OpenSCAD -- and includes mode calls the same model invalid. `model.open`
reports both by name, and when they disagree the envelope says so in words;
one `valid` field would have read as "fine".

**A render of the harness is a job.** The draft STL is 60 MB and a minute.
`model.render` carries that in its description and `model.diff`, which is two
of them, says to start it through `job.start`. And the provider KEEPS the
export: its `clear_cache` cleared 46 render files and left the 60 MB mesh
where it was.

**No handles.** §05 writes these over a handle. This server keeps no state
for a model between calls, so `model.open` answers with what a handle would
carry -- the hash of the bytes first -- and every other tool re-reads the
file. Two answers with one `model_hash` were about the same bytes.

**Lexical, and said so.** `model.parameters` and `model.modules` read lines:
top-level assignments with their Customizer group, comment and kind;
`module` heads with the FILE'S OWN modules each body instantiates. A call to a
library module is not known to be a module from here, and the provider's own
`trace` makes the same admission of itself. The reader's traps are the ones
the tests name: an assignment inside a body is not a parameter, `a == 1` is
not an assignment, a commented-out line is not one, and `outpost()` is not
a call of `post`.

**The typed-parameter finding, made loud.** `model.echo` sends overrides
typed, through the provider's source wrapping, and names under `unwarned`
every override the provider did not report overwriting anything -- the
misspelled `-D` that changes nothing and says nothing, §05's founding
incident. The capture shows the signal: `can_dia` overridden draws the
warning, so a name that draws none reached nothing.

## The fixture that must not resolve

The constructed model's `use <missing_helpers.scad>` is the point of the
fixture and is exactly what `tools/tests/t_fixtures_self_contained.sh` exists
to refuse: a reference that leaves the fixture tree. The arm was not weakened.
It gained a DECLARED exception -- `// DELIBERATELY ABSENT` on the reference's
own line -- that it VERIFIES: the file must resolve nowhere under the fixture
tree, and a declaration over a file that exists is reported as a false
declaration. Two control arms pin both halves, and the mutant
`selfc-false-declaration-believed` (the verification skipped) dies by the
second. The comment was added after the captures; a trailing comment changes
nothing the provider reads.

## The mutants

| mutant | what it falsifies |
| --- | --- |
| `edit-disagreement-not-said` | the two verdicts disagreeing with nothing said about it |
| `edit-lint-hint-counted-twice` | the same hint from both modes reported as two findings |
| `edit-unresolved-reference-dropped` | an include that did not resolve missing from the lint |
| `edit-open-hash-is-not-the-bytes` | the handle's hash not being the hash of the bytes |
| `edit-intent-defaults-to-edit` | a missing intent read as `edit`, which makes the tool wrong half the time silently |
| `source-body-assignment-is-a-parameter` | an assignment inside a module body listed as a parameter |
| `source-call-by-substring` | `outpost()` counted as a call of `post` |
| `selfc-false-declaration-believed` | a DELIBERATELY ABSENT declaration trusted over a file that exists |

Eight recorded, eight killed, each by the cell or arm named in its `expect-fail`.
The first attempt at the intent mutant removed the match's catch-all and did
not compile; `mutate.sh` reported MISFIRED rather than counting the broken
build as a kill, which is the third time that refusal has caught a mutant that
would otherwise have read as one.

## Not exercised live

`model.render` and `model.diff` are read against the export capture and the
library's own diff over constructed snapshots; the two-export live path was
not run as a test, because it is two minutes and 120 MB of provider output
on this part. The cells pin the readers and the refusals before any call.
