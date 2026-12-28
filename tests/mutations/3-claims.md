# Milestone 3, Claims -- twenty-one mutants, twenty-one kills

Spec §06: *"This is the product. Everything else here is plumbing that makes
it possible."*

## The vectors, reproduced

| from | figure | reproduced |
| --- | --- | --- |
| §06.1 | `clip_clamps` = 3.17 N in PLA | yes, from `wm-mech` |
| §06.2 | E 3500 -> 2000 invalidates **6 of 12** | yes |
| §06.2 | clamp 3.17 -> 1.81 N, FAILS [2.0, 5.0] | yes, a 43% loss |
| §06.2 | stress 20.9 -> 11.9 MPa, ok, margin improved | yes |
| §06.2 | "2 inputs are now literature values" | yes, E and yield |
| §06.3 | thickness CUBED, modulus LINEAR | yes, elasticity 3.0 and 1.0 |
| §06.3 | thickness not a whole number of layers | yes, 0.9 = 4.5 layers |
| b'ty 70 | `thr_clear` serves three chains, retention -0.10 mm | yes |
| §08 | PETG modulus is literature 1700-2200 | yes, +/-250 on 2000 |

| mutant | the lie it tells | killed by |
| --- | --- | --- |
| `clm-deps-trusts-declaration` | a claim's declared inputs are its real ones | `an_input_declared_but_not_read_is_named` |
| `clm-zero-input-not-probed` | an input sitting at zero is unused | `an_input_sitting_at_zero_is_still_found_to_be_read` |
| `clm-breaking-input-not-a-dep` | an input that breaks the claim is not read by it | `an_input_that_breaks_the_claim_when_moved_counts_as_read` |
| `clm-weakest-is-strongest` | report the best provenance, not the worst | `the_weakest_input_among_those_read_is_reported` |
| `clm-missing-input-defaults` | a missing input is zero | `a_missing_input_refuses_rather_than_defaulting` |
| `stl-empty-claims-ok` | propagating over no claims is a clean run | `propagating_over_no_claims_is_refused` |
| `stl-identical-inputs-ok` | a change that changed nothing is a safe change | `propagating_over_identical_inputs_is_refused` |
| `stl-unevaluable-counted-untouched` | a claim that cannot be checked was unaffected | `a_claim_that_cannot_be_evaluated_is_neither_passing_nor_failing` |
| `stl-appearing-input-not-a-change` | an input that appeared is not a change | `an_input_that_appeared_counts_as_a_change` |
| `dom-slope-not-elasticity` | raw slopes are comparable between inputs | `thickness_reads_cubed_and_modulus_linear` |
| `dom-forward-difference` | a forward difference is good enough on a cubic | `thickness_reads_cubed_and_modulus_linear` |
| `dom-no-uncertainty-is-zero` | an unstated uncertainty is zero | `inputs_with_no_stated_uncertainty_are_named_rather_than_scored_zero` |
| `dom-zero-base-ranked` | a claim at zero can be ranked by elasticity | `a_claim_evaluating_to_zero_is_refused_rather_than_ranked` |
| `fan-opposition-not-detected` | a symbol two claims pull against is uncontested | `one_symbol_serving_three_chains_is_reported_with_the_conflict` |
| `fan-unread-symbol-reported-clean` | a symbol no claim reads has a clean fan-out | `a_symbol_no_claim_reads_is_refused` |
| `fan-bites-last-not-first` | report the claim with the MOST room | `the_claim_closest_to_its_edge_is_named` |
| `prv-derived-does-not-inherit` | a derived value is better than its sources | `a_value_derived_from_a_literature_input_is_no_better_than_literature` |
| `prv-derive-from-nothing-ok` | a derived value needs no sources | `deriving_from_nothing_is_refused` |
| `ref-orientations-without-loads` | orientations can be ranked without loads | `ranking_orientations_without_loads_is_refused` |
| `ref-clearance-ignores-tolerance` | a modelled gap is a printed gap | `the_same_modelled_gap_is_adequate_or_not_depending_on_the_spread` |
| `ref-commanded-is-achieved` | a commanded value is an achieved one | `with_the_ceiling_stated_the_commanded_value_is_capped` |

## The dependency set is DERIVED, not declared

A claim names the inputs it believes it uses, and that declaration is exactly
what goes stale: somebody adds a term, the list is not updated, and staleness
propagation then skips the claim that most needed it -- silently, because an
incomplete list looks like a complete one.

So the real set is found by PERTURBATION: move each input, see whether the
claim's value moves. `clm-deps-trusts-declaration` is the version that trusts
the declaration, and it dies against a claim declaring an input it does not
read. The same perturbation is what `dominance` reads for sensitivity, so
there is one account of which inputs matter and not two.

## Relatedness is measured, not declared

"Flagged when they have no physical relationship" needs relatedness to mean
something checkable. A declared taxonomy would be exactly as stale as the
declared dependency lists this layer already refuses to trust.

So the test is the SIGN of each claim's elasticity with respect to the symbol.
A symbol one claim wants larger and another wants smaller is doing two jobs
that FIGHT, whatever either is called. Nothing told the code that a snap and a
thread want opposite things.

## `dom-forward-difference` is not a style preference

A forward difference on a cubic carries a first-order error that reads as a
real asymmetry between inputs -- which is precisely what this report exists to
measure. The central difference reads thickness at 3.0000 and modulus at
1.0000; the forward one does not, and the elasticity test catches it.

## One test of mine was wrong, and the code was right

`the_same_modelled_gap_is_adequate_or_not_depending_on_the_spread` first
asserted that a 0.20 gap needing 0.05 fails at +/-0.15. It does not: 0.20 -
0.15 = 0.05, which exactly meets the requirement. The fixture moved to
+/-0.16, and the boundary got its own test rather than being left to a
comparison operator nobody reads.

## The battery went red for a reason that was not the claims layer

`mutate.sh --all` MISFIRED on `mech-thickness-cubed-to-squared`, a mutant
written weeks earlier that had been killed cleanly every run until now.

It had NO `test-cmd`, so it took the default -- which was
`cargo test --locked --workspace`, without `--no-fail-fast`. Cargo stops at
the first failing target. The mutation breaks `wm-mech`'s cubic second moment,
and `wm-claims` had just grown an elasticity test that ALSO detects a broken
cubic (thickness must read 3.0). Cargo stopped in `wm-claims`, so `wm-mech`'s
named arm never ran, and refusal 4 correctly reported that the test the mutant
names did not die.

The mutant was fine. The default was the trap, and it had been latent for as
long as no two crates could detect the same mutation.

Fixed at the class: the default now carries `--no-fail-fast`, the two
`wm-mech` mutants got explicit scoped commands, and
`t_mutation_record.sh` gained three arms -- the default carries the flag,
every cargo mutant names it (204 checked), and the sweep refuses if it finds
none, which is the guard that caught the first version of the arm sweeping the
filesystem root after a `cd`.

There is a pleasant corollary in the failure itself: the claims layer's
elasticity measurement independently detects `wm-mech`'s cubic exponent. Two
crates, two mechanisms, one answer -- which is why the mutation could reach
both in the first place.

## Tiers

Written 2026-12-28, after ibis's phase-gate review found this section absent
(#48, comment 2447). Every issue in the phase carries *"methodology tiers
touched and skipped named in the PR"*, the work landed as direct commits rather
than a PR, and neither the five commits nor this file named them. The gate
recorded the phase NOT MET for that clause alone; this is the remedy.

**Touched.**

- **Tier 1, pure unit tests.** The whole of `wm-claims`, in-crate: 115 tests at
  the time of writing, every refusal driven to fire and to un-fire, every
  figure in the vectors table above reproduced from the crate rather than
  restated.
- **Tier 3, source-as-data.** `tools/tests/t_mutation_record.sh`, which this
  phase extended by three arms after the `--no-fail-fast` trap above: the
  default carries the flag, every cargo mutant names it, and the sweep refuses
  when it finds no mutants rather than reporting a vacuous pass.
- **Cross-cutting, mutation checks.** Twenty-one mutants, twenty-one kills,
  each named against the test that kills it.

**Skipped, each with its reason.**

- **Tier 1's cross-language golden vectors.** `tests/vectors/` is untouched
  here: there is no second implementation of the claims layer to vector
  against. The differential this project does own is geometry against the
  provider, which is phase 2b's.
- **Tier 2, component conformance -- AND THIS ONE LOOKS TOUCHED AND IS NOT.**
  `crates/wm-claims/src/scad.rs` exists, `wire.rs` and `index.rs` reason about
  `scad_eval`, and three mutants carry `scad-` names. But every one of those
  mutants runs `cargo test --locked -p wm-claims`: the scad path is exercised
  against the `Evaluator` trait and never against the real provider. The one
  artifact that would drive a claim through it,
  `crates/wm-provider/examples/claim-in-model.rs`, is an example no gate runs.
  So "a claim reads a variable from the model by the name the file uses" is
  asserted in this phase and never driven in it.
- **Tier 7, seeded fuzzing -- and what skipping it cost is now measured.** A
  fuzzer over input values and claim ranges is precisely the instrument that
  finds a non-finite figure reaching a comparison. It was not run, and ibis's
  F2 is the bill: `rank_orientations` ranked a NaN support area, four sibling
  sorts carried the same pattern, and `verify` returned **Pass** for any claim
  whose range held a NaN. Three refusals had to be added by hand (`7f884ac`)
  after a human-driven gate found one of them. This is not an argument that the
  tier was wrongly skipped -- it is the honest price of skipping it, recorded
  where the next reader deciding about Tier 7 will see it.
- **Tiers 4, 5, 6 and 10** -- server contract, browser against a fake API, full
  stack, live browser audit. This layer is a library: no server, no browser, no
  stack to contract against.
- **Tier 8, concurrency.** Pure and synchronous throughout; nothing here shares
  state across threads.
- **Tiers 9 and 11** -- simulated users, human evidence. No user flow. The
  human-evidence tier is the corpus's, and the corpus is phase 0's.

## Two corrections from the gate

Both from ibis's phase-gate review (#48, comment 2447), 2026-12-28.

### The declaration mutant was patching a wrapper only tests call (F1)

`clm-deps-trusts-declaration` replaced `derived_inputs`. Since #60 that is a
one-line delegation to `derived_inputs_with(claim, inputs, &RustOnly)`, and its
only callers are four assertions inside this crate's own test module; every
product path -- `verify_with`, `dominance_with`, `stale`, `Index::build` --
goes through `derived_inputs_with` directly. So the recorded kill proved the
wrapper's tests and not the product.

RETARGETED at `derived_inputs_with`, and the difference is measured rather than
argued:

| target | tests that fail under the mutation |
| --- | --- |
| `derived_inputs`, the wrapper | 113 passed, **2 failed** |
| `derived_inputs_with` | 103 passed, **12 failed** |

The named `expect-fail` test, `an_input_declared_but_not_read_is_named`, is
among the twelve, so the record's claim still holds -- it now holds against the
product. ibis estimated "the same named test and seven more"; it is eleven more.

### Why these twenty-one narrow to one package (F3)

All twenty-one mutants in the table above carry
`cargo test --locked -p wm-claims --no-fail-fast`. The scope had no stated
reason here while the two `wm-mech` mutants' scoping did, which is the
asymmetry ibis caught.

THE REASON: every `expect-fail` test these twenty-one name lives in
`wm-claims` -- checked, 0 of 21 outside it -- so a workspace run adds no
detection and spends the other crates' build and test time for nothing.

AND THE REASON MUST BE WRITTEN RATHER THAN ASSUMED, which is the real content of
this section. The `--no-fail-fast` trap recorded above is the proof: a mutation
in `wm-mech` was detected by a `wm-claims` test, because the claims layer's
elasticity measurement independently reads the same cubic exponent. **Detection
crosses crates in this repository.** So "scope it to the crate" is sound only
where the named test is in that crate, and the only way a later reader can tell
a sound narrowing from a blind one is if the record says which it is. A scope
without a reason is indistinguishable from a scope that hides a kill.
