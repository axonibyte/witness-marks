# Layer P — projects: the write side, its history, and the trust boundary

Proposed 2027-01-02 (docs/spec.md §05 Layer P; issues 72–75). This record
grows by phase.

## 6a — the boundary (issue 72)

MEASURED on the first remote deployment before anything was changed: the pin
sets the provider's `allowed_paths` to must-be-unset, so a submitted model
could read any file OpenSCAD can open, and the render and memory knobs were
unset too. `WM_ROOT` names one directory; `claims::model_of`, the one door
every tool's path comes through, admits a model only if it canonicalizes
inside the root and refuses any file it reaches (`include`, `use`, `import`,
`surface`) that resolves beside it and lands outside. The provider is started
with `MCP_ALLOWED_PATHS` and the limits set on the CHILD from the boundary,
so the operator's environment stays as the pin requires. `WM_ROOT` unset is
the open shape, said on stderr at start and in docs/using.md.

The wire arm measures the same figure open and rooted (6000.0), which is the
measurement the axes record needed: the knob refuses and changes nothing.

| mutant | what it falsifies |
| --- | --- |
| `boundary-root-unchecked` | a model outside the root admitted (the wire arm dies) |
| `boundary-reaches-unchecked` | an include that lands outside the root passing |
| `boundary-child-knob-unset` | the provider started without `allowed_paths` |
| `scope-file-refs-unread` | an `import` never seen by the reader |

Four recorded; each killed by the cell or arm named in its `expect-fail`.
