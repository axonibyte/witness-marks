# Layer 1 on the wire — measure, where the provider is the instrument

Eight tools of the spec's nine, dispatching onto the pinned provider and
reading its replies inside the §07 envelope: `solid.measure`, `.components`,
`.section`, `.ray`, `.gap_below`, `.clearance`, `.interference`, `.at`. The
first layer to put the FULL envelope on the wire — status derived, subject
hashed, provenance naming the kernel from `PROVIDER.toml` — where the four
before it used the two-field short form.

## Every reader was written to a reply somebody saw

This project's founding defect (`wm-model/src/wire.rs`, rook's F11) was a
parser written to a shape nobody had captured. So one real reply per mode was
taken from the pinned provider BEFORE this file existed and kept under
`tests/fixtures/layer1/` with its provenance in `CAPTURED.toml`. The tests read
those files and nothing hand-built. Three things the captures showed that the
provider's prose did not:

| what the reply actually carries | what a reader that trusted the prose would have done |
| --- | --- |
| `is_manifold: true` **beside** `mesh_health.manifold: null` and "CGAL manifold check not performed" | reported manifoldness nobody checked |
| `components`: 3 of 22, `components_omitted: 19` | passed a prefix off as the body list |
| `check(interference)`: one volume, one witness point, **no** `operand_volumes`, **no** `regions` | invented the fields §05's [evidence] badges promise |

The operand volumes are real and come from a second call to
`measure(mode=parts)`; the regions do not exist in this provider and are
reported `null` with a note. And the fixture pair itself — `stage_tenons` and
`stage_yoke` — **interferes by 0.1975 mm**: build-076's own incident, still in
the model, now measured live by the tool built to catch it.

## Eight of nine, and the ninth is not faked

`solid.locate(h, module)` has no resolver. No provider reply names a module —
the CSG dump is post-expansion and `features` describes geometry, not calls —
so there is nothing to attribute a bbox to. Same discipline as `asm.define`
and `asm.dof`: a name in `tools/list` that answers by guessing is worse than
an absence. The control test asserts it is neither advertised nor claimed.

`solid.gap_below` answers two of its three spec fields. The provider has no
face handle, so the question is asked of a point as a downward ray; `depth`
and `lands_on` come back, `reach_to_nearest_support` is not derivable from one
ray and is reported `null` rather than computed from nothing.

## Controls: ran 0, bit 0, and said so

The envelope's `Controls` is `default()`. The control models in
`wm_provider::controls` are driven by `measure_with_controls`, which takes SCAD
text, and these tools measure a FILE. Running them here is a follow-up;
claiming them would be a lie in the field whose job is to say what was checked.

## The mutants

| mutant | what it falsifies |
| --- | --- |
| `wire-solid-manifold-collapsed` | the quick flag passed off as the CGAL verdict |
| `wire-solid-prefix-reads-complete` | a 3-of-22 body list reading as the whole |
| `wire-solid-spans-are-hits` | a span whose exit is its entry — a hit wearing a span's clothes |
| `wire-solid-open-span-dropped` | a ray that ended inside material silently losing its last entry |
| `wire-solid-operand-missing-is-zero` | an operand nobody measured reading as zero volume |
| `wire-solid-regions-invented` | an empty region list where the provider gives none |
| `wire-solid-unresolved-ignored` | a distance the kernel declined to stand behind read as a number |
| `wire-solid-claims-a-foreign-name` | this layer answering for `csg.eats` |

Budget: the eight tools cost 3,446 bytes; the surface is 24,854 of 36,000.
