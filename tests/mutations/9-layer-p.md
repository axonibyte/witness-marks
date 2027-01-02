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

## 6b — identity (issue 73)

Over stdio there is no header to carry a token and MCP has no auth on that
transport, so in-server identity is `WM_IDENTITY`, set by the operator on a
per-agent deployment behind its own key-checked gateway (supergateway's
inbound door is `--apiKey`; one instance does not tell its keys apart, so
identity is per instance -- trace, main/227). The identity is stamped onto
every envelope's provenance as `caller` at the one place replies are
assembled, so no tool can forget it and no argument a caller sends can
supply a different one; without an identity there is no `caller`, never an
invented one. The namespace under the root (`<root>/<identity>/`) arrives
with projects in 6c, which is what creates directories.

| mutant | what it falsifies |
| --- | --- |
| `identity-not-stamped` | a deployment with an identity answering without a caller (the wire arm dies) |
| `identity-stamped-without-one` | an invented "anonymous" caller where the deployment has none |

## Issue 76 — a render past the client's timeout is killed, and the client waits longer

trace (main/228) measured a heavy render refused at 120 s in the client's
own words while openscad-nightly ran on at 100% CPU until killed by pid,
twice. Two defects: the client's bound (120 s) was BELOW the provider's
default render timeout (300 s), so the client always gave up first and the
provider's bounded failure with its reason never arrived; and on the
client's timeout nothing was killed -- the provider and the openscad it had
spawned lived on, and the next call queued behind them. The provider now
runs in its own process group; a timeout TERMs then KILLs the group, marks
the provider dead (the holder drops it and the next call respawns), and the
refusal names the group and what was delivered; the client waits the render
timeout plus 30 s, 330 s by default, so the provider's own failure comes
first. The stub's `hang` mode spawns a sleeping grandchild and never
answers; the cell asserts the grandchild is gone.

| mutant | what it falsifies |
| --- | --- |
| `timeout-kills-nothing` | the render running on after the client gave up |
| `client-gives-up-before-the-render` | the client bound below the render timeout |

## 6c — projects and writes (issue 74)

The spec's Layer E verbs all read, and an agent needed a Unix account to
work on a remote deployment. `store.rs` is the project on disk under
`<root>/<identity>/<project>/`: the working copy in `files/` (so includes
between a project's files resolve as plain files), every version as a
content-addressed blob, an append-only history per file, the pointer its
own small file, each written in the order that leaves a readable state at
any crash. `if_hash` guards every write over an existing file; a `find`
that is not unique refuses and writes nothing; undo and redo walk the
versions and a write after an undo records what it dropped. `projects.rs`
is the verbs, on a third server with its own cap, and every change answers
with the measured shape before and after. `model_of` takes `project` +
`file` beside `model`, through the same door.

The first battery on this phase went red on the one-writer guard
(`t_artifact_paths.sh`): the store wrote files itself. Its five file shapes
moved into `artifact.rs` as primitives with their rules, the store calls
them, and the guard keeps its single exempt file -- which is the guard doing
the job it was written for.

| mutant | what it falsifies |
| --- | --- |
| `store-if-hash-unchecked` | a stale hash writing over a file that moved |
| `store-find-not-unique-written` | a patch over an ambiguous find writing the first |
| `store-truncation-unrecorded` | versions past an undo dropped silently by a new write |
| `projects-open-without-identity` | a project created for nobody on an open deployment |
| `projects-shape-not-measured` | a write answering without the shape (the wire arm dies) |

Thirteen recorded in this file; each killed by the cell or arm named in its
`expect-fail`.
