# Layer 1b on the wire — the construction tree

Four tools dispatching onto `wm-csg`'s 87 tests: `csg.operations`,
`csg.eats`, `csg.flank`, `csg.coincident`.

## What this layer had to settle before it could exist

**It was reported blocked, and the report was wrong.** `csg.*` needs the
construction tree, and the claim here was that the provider does not expose
it — which is §10 test 5's own signal, the falsifier that would mean Witness
Marks cannot sit above an MCP surface and must vendor the kernel. That premise
reached a scope discussion before anybody put it to the provider.

Measured 2026-12-30: `export_model` with `output_format: "csg"` answers
`success: true` and writes the evaluated dump, in exactly the grammar
`wm_csg::tree` parses. The method was the error — reasoning from what the
layer NEEDS instead of asking — and this repository already had the rule it
broke, since every `[exists]` badge must be RUN and not READ.

**And it did not fit.** Four tools at 2,303 bytes against 965 free. The
instinct was to trim the prose; the audit that followed found the five largest
tools carry almost no prose at all — `proc.declare` is 2,492 bytes with ZERO
field description — and that the bulk is `claim_schema()` inlined five times
and `inputs_schema()` six. MCP gives each tool a standalone `inputSchema` with
no document-level `$defs`, so there is nothing for a cross-tool `$ref` to point
at: the repetition is the protocol's shape, not a mistake. The cap was the
thing that was wrong — 20,000 covered 22 tools against a design of 39 — and it
was re-derived before this layer landed.

## A path, not a feature name

The spec writes these as `csg.eats(h, feature)`. There is no resolver from a
human feature name to a tree node in this tree, and inventing one would put a
name in `tools/list` that answers by guessing. The wire takes the crate's own
address — child indices from the root — and `csg.operations` hands them out.

## The mutants

| mutant | what it falsifies |
| --- | --- |
| `wire-csg-filter-renumbers-paths` | a filtered walk numbering only its matches. The paths are positions in the WHOLE tree, and addresses that resolve to different nodes are worse than no filter |
| `wire-csg-unknown-box-loses-its-reason` | `unknown: true` in place of the reason. The caller is then left guessing between "not supported" and "not computable" |
| `wire-csg-inexact-box-reads-exact` | an upper bound passing for a measurement. A caller comparing boxes for a collision needs to know which is a guarantee |
| `wire-csg-dir-refusal-names-nothing` | a refusal that does not say what the six directions are |
| `wire-csg-claims-a-foreign-name` | this layer answering for `asm.fits`. The dispatch chain gives a name to the first layer that claims it, so a greedy layer silently shadows the owner |

## What this layer carried that the gate could not see

It was committed-ready with **no tests at all**, and the battery was green.
`tools/check-mutation-record.sh` measures new ASSERTION lines against a
recorded kill, so a layer that adds none passes it trivially — the green was
vacuous for this file. Every other layer carries ten or eleven wire tests;
this one carried zero, and the 2f record's own lesson is that THE WIRING is
where the defects were. Found by comparing the test counts across the layers
rather than by anything the gate said.
