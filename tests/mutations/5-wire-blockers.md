# The wire, driven — #63 and #64, and the reason a verdict carries

Section 10 test 4 (ibis, wm-gate-staffing/30 /35) found, on its first live
call, two defects that every in-crate cell had passed. Both landed this week
and both were green against captured replies and readers.

## #63 — four tools refused every model, with nothing said

`model.open`, `model.lint`, `model.echo` and `model.render` built their
envelope through `solid::wrap`, which hands `Status::derive` the provider's
validate, eval or export answer. Those answers carry no geometry, and the
derivation refuses an answer with no measured extent -- rightly for a
measurement, wrongly for a validation -- and said nothing about why. Two
fixes, kept apart: `solid::wrap_ungeometric` builds the envelope for an
answer that has no geometry to be judged by (the provider's errors fail it,
nothing else does, no subject, the value travels on Ok); and the envelope
builder in `wm-provider` now names the reason for any verdict that is not Ok
-- the provider's own errors first, then the rule that refused -- in
`warnings`, where every other word to the caller goes. A section above the
model, which the provider answers with an OpenSCAD error, now says so.

## #64 — claim.stale called every Scad claim unevaluable, under ok

The wire built both indexes with the provider's evaluator and `stale_with`
then verified each claim with `RustOnly`. Every claim in the model's own
language was `unevaluable` under `status: ok`, which reads as a safe change.
`stale_with_eval` takes the evaluator its indexes were built with; the wire
passes it. And the moved claims went over the wire as Rust `Debug` strings --
`Moved { name: \"bore\", ... }` -- which no client can read a field from; they
are structured records now, the same fields `claim.verify` returns.

## The arm that would have caught both

`tools/tests/t_studio_wire.sh` starts BOTH binaries with the pinned provider
behind them and asks what a user asks: `model.open`, `model.lint` and
`model.echo` on the harness answer ok with their values; `claim.stale` on a
Scad claim moves it, structured, and calls nothing unevaluable. It runs in
the battery. The in-crate cells pin the readers; this pins the wire.

## The mutants

| mutant | what it falsifies |
| --- | --- |
| `envelope-refusal-says-nothing` | a refused or failed envelope with empty warnings |
| `ungeometric-judged-by-geometry` | an answer with no geometry refused for having none |
| `stale-verifies-rust-only` | stale ignoring the evaluator its indexes were built with |

Three recorded, three killed, each by the cell named in its `expect-fail`.
