# Layers 3 and 4 on the wire -- six mutants, six kills

The calculators had mutants already (`beam-*`, `screw-*`, `friction-*`,
`press-*`, `tolerance-*`, `quantize-*`, `firmware-*`, `process-*`). What had
none was the **wire**: the dispatch, the schema and the session state between
a client's JSON and those functions. A layer can be perfectly calculated and
wrongly plumbed, and nothing above tells the two apart.

## Why these six

Each targets a decision the wire makes that the calculator cannot: which
variant a string names, whether an absent field becomes a default, whether a
mode reaches the function at all, and whether a layer answers for a name that
is not its own.

| mutant | the lie it tells | killed by |
| --- | --- | --- |
| `wire-beam-kind-ignored` | a beam's end condition is decoration | `the_beam_kind_changes_the_answer_fourfold` |
| `wire-margin-invented-without-a-yield` | an unstated yield has a sensible default | `no_yield_given_means_no_margin_rather_than_a_default_one` |
| `wire-foreign-tool-refused-not-passed-on` | the first layer in the chain may refuse for every other | `a_name_from_another_layer_is_passed_on_rather_than_refused` |
| `wire-quantize-mode-never-read` | the caller's mode reaches the calculator | `a_tie_rounds_down_and_the_mode_still_reaches_the_calculator` |
| `wire-declaration-half-applied` | a declaration with one bad field may keep the rest | `a_bad_provenance_refuses_the_declaration_rather_than_half_applying_it` |
| `wire-absent-provenance-trusted` | a number with no stated provenance is measured | `a_number_with_no_provenance_is_assumed_rather_than_trusted` |

## The one that needed a second input

`wire-quantize-mode-never-read` is the reason this record exists in the shape
it does. The first arm for `proc.quantize` used 0.9 mm against a 0.2 mm layer
height -- exactly 4.5 layers, a TIE -- and `quantize_with` floors ties on
purpose, so `nearest` and `floor` answer 4 alike. The arm passed whether or
not the mode was ever read.

The fixture now carries a second input, 0.95 mm, where the two modes must
differ: nearest 5, floor 4. The mutant above flips `floor` to `false` and
dies on that half alone.

That is the same fault found four times this week in another repository's
fixtures: figures that cannot distinguish the rule written from the rule not
written. The arms were green each time.

## The surface this grew

`proc.declare` measured **3902 bytes against the per-tool cap of 2500** when
first written -- the budget module's own tripwire, firing for the third time.
The bulk was a per-field prose block repeating nine times: a sentence in that
shape costs nine sentences on the wire. The guidance that had to survive now
lives once, in the tool's description, and the tool measures 2492. The cap
was not touched; it is the provider's own largest tool, rounded up, and
raising it to admit ours is the thing that module exists to prevent.
