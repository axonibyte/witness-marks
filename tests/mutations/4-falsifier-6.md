# Spec §10 test 6, made measurable: the scan's edge

`tests/corpus/cost.toml` carries 108 verdicts and every one is `unknown`,
which is a measurement: the corpus was scanned on 2026-11-19 for cost-bearing
language and none of its records carries a field for labor. `tools/cost.py`
refuses the fraction (rc 6) rather than printing 0% from nothing, and that
refusal is correct over those 108 for ever.

It is also where test 6 would have stayed. Nothing made a NEW incident answer
the question, so the next hundred could have been logged `unknown` the same
way and the tool would have gone on refusing, honestly, with the question
unasked.

## The rule

`[grandfathered]` in cost.toml names the last incident number of each source
that may say `unknown` -- `build = 77`, `mcp = 31`, the edge of the scan.
An incident past those numbers was logged knowing the question, so `unknown`
there is a refusal to answer rather than an absence of data, and cost.py
refuses it (rc 8) naming the incident and the edge. A corpus with no
`[grandfathered]` table grandfathers nothing: every `unknown` is refused
rather than a scan edge guessed.

The fraction therefore stays refused over the 108, and the first new incident
moves it: one `scope` verdict past the edge and the tool says test 6 no longer
holds, 100% of 1 assessed.

## The mutants

| mutant | what it falsifies |
| --- | --- |
| `cost-after-scan-unknown-allowed` | the edge check skipped: a new `unknown` passes, and the arm that logs one past the edge dies |
