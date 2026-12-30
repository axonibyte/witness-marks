# Layer 2 on the wire -- six mutants, six kills

`wm-asm` had mutants for its calculators (`fits-*`, `travel-*`, `insert-*`,
`motion-*`). What had none was the wire: the dispatch, the schema, and the
shape of what crosses it.

## The defect the arms found before the mutants did

`fits::check_all` returns **only what is wrong**, by design and rightly: a
caller holding the matrix wants the failures named rather than a boolean.
The first draft of this wire zipped that filtered list against the full pair
list by position.

With two pairs and one failure, that paired the first pair with the second
pair's verdict. It came back as `pin` / `bore` carrying the reason written
for `boss` / `socket` -- a verdict attached to the wrong parts, which is
worse than no verdict, because it reads as an answer.

A caller across a wire also cannot tell a pair absent because it passed from
one absent because the request dropped it. So the tool reports **one verdict
per pair** and the summary is computed over the same walk.

## A mutant that survived, and the comment it falsified

`wire-fits-verdicts-zipped-to-pairs` first targeted `all_ok`, on the belief
that the filtered form made it vacuously true. **It survived**, and the
reason is that the belief was wrong: `check_all` returns exactly the non-ok
verdicts, so `all(is_ok)` over it is true precisely when every pair passed.

That belief had already been written into the code as a comment explaining
the fix. The mutant is what caught it -- a justification asserting a failure
mode that does not exist, in a change whose whole subject is verdicts
attached to the wrong thing. The comment is corrected and the mutant
retargeted onto the real defect, the zip.

| mutant | the lie it tells | killed by |
| --- | --- | --- |
| `wire-fits-verdicts-zipped-to-pairs` | a filtered verdict list lines up with the pairs | `the_same_gap_passes_one_intent_and_fails_the_other` |
| `wire-fits-reports-only-failures` | a pair the caller sent need not come back | `the_same_gap_passes_one_intent_and_fails_the_other` |
| `wire-unanswerable-counted-as-ok` | an intent missing its figure passed | `a_retention_with_no_wander_is_unanswerable_rather_than_passing` |
| `wire-insert-and-operate-are-one-question` | getting it in is the same question as moving it | `a_part_can_operate_freely_and_still_not_go_in` |
| `wire-fitness-missing-half-reads-working` | a question never asked is a question answered | `a_part_judged_on_one_question_reads_incomplete_not_working` |
| `wire-travel-clear-hides-its-reach` | clear to 0.4 is clear to 1.0 | `a_clear_travel_says_how_far_it_was_actually_sampled` |

## And one arm that is not about Layer 2 at all

`every_advertised_tool_is_reachable_through_the_server`, in `main.rs`.

Each layer already had an arm asserting its own `tools()` match its own
`call()`, and all of them passed while **this entire layer was advertised
and unreachable**: `asm::tools()` was added to the list and `asm::call` was
never added to the dispatch chain, because the edit that would have done it
missed its anchor after a reformat.

A per-layer arm cannot see that. The compiler noticed -- *"function
`asm_fits` is never used"* -- which is luck rather than a check: a
dispatcher reached by some other path would compile clean and still answer
nothing.

## Three of six, and the other three are not faked

`asm.define` and `asm.dof` have no calculator in this tree -- no
degrees-of-freedom solver exists -- and `asm.sweep` is `[exists]` in the
provider, so wiring it means a parser for a payload this code has never been
shown. A stub for any of the three would put a name in `tools/list` that
answers nothing, which is the failure the server arm above exists to catch.

## Tiers

Touched: **Tier 1**, the whole of `wm-asm` in-crate (41 tests), and
**Tier 3**, this wire read as data by the server registry arm. Skipped:
every other tier, for the reason phase 6's record gives -- nothing here
renders, serves a browser, or runs concurrently, and the live-provider tier
does not apply to a layer that never calls the provider.
