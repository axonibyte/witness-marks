# Spec §10 test 3, the cheapest experiment, run

Test 3 says claims may be too expensive to write. The plan's cheapest
experiment is to retrofit claims onto the part that produced the corpus and
count what `claim.verify` would have caught. Done against the pinned harness:
`tests/fixtures/can_cutter/claims.toml`, evaluated and counted by
`tools/claims-retrofit.py` through the witness-marks server and the pinned
provider, 2026-12-31.

## What it cost, measured

- 11 claims, 4,533 bytes, written in one pass by one author who had the
  model's variable table in front of them. The file's bytes were final at
  08:00:20Z; the start was not stamped, so the writing cost is a BOUND and
  not a measurement: under the forty minutes between first reading
  `can_cutter.scad`'s variables and that stamp, including the reading.
- Every claim evaluates in the model's own scope, and the harness as pinned
  passes all 11 -- the expected result of retrofitting claims onto a part
  that was debugged first. The values are the model's: `can_clearance` 0.6,
  thread engagement over slop 0.3, `hinge_t` 1.4, legs 13° clear of the
  mouth, `atan(layer_h / 0.2)` 36.87°.
- 12 distinct incidents of 108 are cited, each a recorded state the claim's
  range would have flagged in this model. Three claims cite nothing: they
  are claims the model's own comments make and no incident recorded.

## What it does not say

A citation is a judgment that a recorded state falls outside a range this
model's expression would have taken; it is not a replay. The count is a bound
on what claims could have caught, not a measurement of what they did. And one
author retrofitting onto a familiar part is the cheap end of the cost: the
spec's worry is an agent writing them cold on a part it is still shaping,
and that is test 4's week, not this file.

## The mutants

| mutant | what it falsifies |
| --- | --- |
| `retrofit-count-typed` | the distinct-incident count replaced by the citation total: two claims sharing an id over-count, and the overlap arm dies |
| `retrofit-refused-reads-as-evaluated` | a claim the model could not evaluate counted as evaluated: the unknown-symbol arm dies |
