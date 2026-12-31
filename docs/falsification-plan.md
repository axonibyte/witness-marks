# The falsification plan

Spec §10 lists six ways this project could be wrong. Issue 46 asks for a plan
for tests 1, 2, 4 and 5, plus the scope-versus-measurement accounting that
test 6 raises. The results are their own issues; this is the plan.

Each test below states its **current evidence** before its experiment, because
two of the four have moved since the spec was written and one of those moved
against the spec's own guess.

## Citations

Every path and figure this document names, so a citation that stops resolving
is caught rather than believed. `tools/tests/t_falsification_plan.sh` reads
this table.

| claim | cited |
| --- | --- |
| the corpus schema has no cost field | tests/corpus/build.toml |
| 108 incidents, 10 with no class | tests/corpus/README.md |
| the rediscovery matrix says 1 of 108 | tests/corpus/rediscovery.toml |
| dependency discovery is by perturbation | crates/wm-claims/src/claim.rs |
| perturbation moves one input at a time | crates/wm-claims/src/claim.rs |
| the index is the single account | crates/wm-claims/src/index.rs |
| trace is lexical, file-scope only | crates/wm-claims/src/wire.rs |
| the pinning axes enumerated | docs/pinning-axes.md |
| the interaction claim's recorded mutant | tests/mutations/claims-interaction-unread |
| the test-5 record | tests/mutations/4-falsifier-5.md |
| the cost tool and its scan-edge refusal | tools/cost.py |
| the test-6 record | tests/mutations/4-falsifier-6.md |
| the retrofitted harness claims | tests/fixtures/can_cutter/claims.toml |
| the tool that evaluates and counts them | tools/claims-retrofit.py |
| the test-3 record | tests/mutations/4-falsifier-3.md |

---

## Test 1 — a second harness produces classes outside A–G

**Current evidence: partly fired, without a second harness.** The corpus went
60 → 106 → 108 entries on the *same* part and produced two new classes on the
way. And 10 of 108 entries carry `class = ""`, which `tests/corpus/README.md`
calls an answer rather than an omission: *"none of the seven genuinely fits"*.
So the seven may be the shape of a hundred and eight entries rather than the
shape of the problem — which is the test's own hypothesis, already half
confirmed by growth alone.

**The experiment.** Instrument a second harness part, log to the same schema,
classify every incident, and count the blank-class entries separately from the
A–G ones.

**What falsifies.** A class H that none of A–G can absorb. The weaker signal,
and the one to watch for first: the blank-class *fraction* rising above the
current 10/108 on the new part. A rising blank fraction says the classes are
running out before the problem does.

**The choice of part is not mine.** Spec §10 names fasteners, seals and
anything thermal as likely sources of H. Each tests a different axis:

- **a fastener** — tolerance stack-up and assembly order; closest to the
  existing corpus, so the weakest test of the classes
- **a seal** — compression set and material behavior over time; the only one
  of the three where a *claim* would need a time axis the claims layer does
  not have
- **anything thermal** — a physics the whole stack currently ignores, and
  therefore the strongest test and the most expensive

Recommendation: the **seal**, because it stresses the claims layer and the
class set at once, and because a missing time axis would be a finding about
Layer 5 rather than only about the seven classes. This is a decision about
cal's design work and is recorded here as a recommendation, not a choice.

## Test 2 — a second agent's failures cluster differently

**Current evidence: untested, and it cannot be tested by me.** Every logged
entry in both corpus files is one agent's. A second run by the same agent is
not a second agent; it is a second sample of one.

**The experiment.** Another actor takes a harness part, logs to the same
schema with no sight of the existing corpus, and the two class distributions
are compared.

**What falsifies.** A materially different distribution. If the classes track
the agent rather than the problem, then A–G describes how one agent fails and
the spec's generality claim goes.

**Who.** Not me, by construction. The blind condition matters more than the
choice of actor: an actor who has read this corpus will classify into it.

## Test 3 — claims are too expensive to write

**Current evidence, 2026-12-31: the cheapest experiment is run, and the cost
is bounded rather than measured.** Eleven claims were retrofitted onto the
pinned harness (`tests/fixtures/can_cutter/claims.toml`), each in the model's
own scope with a range, a reason and the incidents it would have caught;
`tools/claims-retrofit.py` evaluates them through `claim.verify` against the
pinned provider and counts. All 11 pass against the model as pinned -- the
expected result on a part that was debugged first -- and they cite 12 distinct
incidents of 108. The 4,533 bytes were written in one pass by one author with
the variable table in front of them, in under forty minutes including the
reading; the start instant was not stamped, which is why it is a bound.
Record: `tests/mutations/4-falsifier-3.md`.

**What falsifies, still.** This is the cheap end: an author who knows the
part, after the fact. The spec's worry is an agent writing claims cold on a
part it is still shaping, and whether it does so at all. That is test 4's
week, and the week should log the claims it writes beside the incidents it
logs -- the count of claims written per incident logged is the figure this
test turns on.

## Test 4 — general use is mostly Layer E, and Layer E is mostly unevidenced

**Current evidence.** Every `[general]` badge is reasoned rather than logged,
and the spec says so. What *has* been measured since is the surface those
badges describe: the project calls 7 of the provider's 12 tools and about five
modes — a dozen behaviors, not thirty-eight thousand lines.

**The experiment.** A week on `.scad` files the author did not write, logged
the same way. The spec's own framing, unchanged.

**What falsifies.** The badges confirmed, or half of them replaced. Either is a
result; the failure mode is running the week and not logging it, which is how
every `[general]` badge got to be a guess in the first place.

## Test 5 — the provider boundary is in the wrong place

**Current evidence: has not fired, and there is now a mechanism explaining
why.** The test says staleness propagation needs to know which geometric facts
a claim consumed, and that if this requires the provider's *internals* —
which faces, which CSG nodes — then Witness Marks cannot sit above an MCP
surface and must vendor the kernel.

Dependency discovery turned out to be **observational, not introspective**.
`derived_inputs` moves an input and watches whether the claim's value moves;
that needs the provider's *answers* and nothing behind them. The provider's
own lexical `trace` is a cross-check rather than the source, and it is the
weaker of the two: by its own statement it models *"lexical, file-scope
constants only… module-local variables, parameters and conditional
redefinition are not modelled"*, and perturbation sees what it cannot.

So the boundary looks correctly placed, for a reason the spec did not state:
the question "what did this claim consume" is answerable by experiment on a
black box.

**What would still fire it, and this is new.** `derived_inputs` perturbs **one
input at a time**. A claim sensitive only to a *combination* — two inputs that
move the value together and neither alone — reads as reading nothing, and
lands in `Index::inert()` beside the genuine constants. The first real claim
that appears in `inert()` while demonstrably depending on its inputs is the
signal, and it would mean dependency discovery needs either joint perturbation
or something the provider does not expose.

**The cheapest experiment** is therefore not a new harness at all: take the
claims that exist, construct one with a deliberate interaction term, and
confirm it lands in `inert()`. That is a unit test, and it should be written
before any of the above.

**Run 2026-12-31, and the claim did land in `inert()`** -- the recorded mutant
`tests/mutations/claims-interaction-unread` is the single-input pass by itself,
and under it the constructed `(a - 2) * (b - 3)` reads nothing. The probe was
then extended with a joint move and a leave-one-out pass over the inputs it
had not attributed (`crates/wm-claims/src/claim.rs`, `derived_inputs_with`),
which separates a three-way term from a bystander and finds the two jointly
read inputs beside one read alone. Every evaluation it adds is a call on the
provider's answers, so the test stands **unfired for the second time**:
dependency discovery needed a better experiment, not the kernel. The record is
`tests/mutations/4-falsifier-5.md`. What would fire it now is narrower: a
claim whose inputs cannot be moved at all through the provider -- a quantity
the model does not expose as a variable -- and no such claim has been found.

## The scope-versus-measurement accounting

Issue 46 asks what fraction of lost time is scope rather than measurement.
**It is not computable from the corpus as it stands.** The schema carries
`id, source, n, title, class, class_why, state, measurement, fix` — the
`measurement` field says how the defect was found, not what it cost, and
nothing records whether the time went on measuring the wrong thing or on
building the wrong thing.

Spec §10 test 6 is blunt about the stake: *"Zero logged entries record building
the wrong thing, and the project's most expensive turn was exactly that."* A
corpus that cannot express the more expensive half cannot be used to argue the
project addresses it.

**The first step is a schema change, not an experiment**: a `cost` field per
incident, one of `measurement` or `scope`, with a `why`. Retrofitting it across
108 existing entries is a judgment call per entry and should be its own issue;
adding it for *new* entries costs nothing and starts the count.

**Done 2026-12-31, as a rule rather than a field.** `tests/corpus/cost.toml`
already carried the 108 as `unknown` -- honestly, since the corpus was scanned
and no record holds a field for labor -- and `tools/cost.py` refused the
fraction over them. What was missing was anything making a NEW incident
answer. `cost.toml` now names the scan's edge (`[grandfathered] build = 77,
mcp = 31`) and `cost.py` refuses (rc 8) an `unknown` on any incident past it:
logged knowing the question, it has to say measurement or scope, with its why.
The fraction stays refused over the 108 and the first new incident moves it.
Record: `tests/mutations/4-falsifier-6.md`. Test 6 is therefore measurable
from here on and still unanswered: zero assessed, because nothing has been
logged since.

---

## What this plan does not do

It does not run anything. Tests 1 and 4 need a design cycle and a working week;
test 2 needs an actor who is not me and has not read the corpus; the scope
accounting needs a schema change and then time to accumulate. The one piece
that could be done immediately was test 5's interaction-term unit test, and it
has been (above).
