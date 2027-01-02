# Using witness-marks

Hands and a tape measure for an agent that models in OpenSCAD: two MCP servers
that answer questions about a `.scad` file with numbers, pictures and
verdicts, each answer in an envelope that says what it measured, from which
bytes, and how much to trust it. This page is for a user. It names nothing in
the corpus, so reading it leaves you blind for the comparisons section 10 of
the spec runs.

## What you need

The servers spawn the pinned provider themselves: `provider/PROVIDER.toml`
pins openscad-mcp 0.6.1 (RobertCoop) and the kernel it ran on when the
corpus was measured -- OpenSCAD built from upstream commit `a4c283c4` with
the Manifold backend, which matrix's port prints as version `2026.10.14`.
Two different things are checked at two different times:

- **The provider's identity is checked at start.** A server that answers
  `initialize` with another name, version or protocol is refused before
  anything runs. The other `openscad-mcp` (petrijr's 1.0.0) is exactly what
  this catches.
- **The kernel is checked at the first call and by `tools/provider-verify.py`:** `openscad --version` and its backend against the
  record. The record is what every answer's provenance says it ran on, so a
  box whose kernel differs from the record must change the RECORD -- its own
  copy of `PROVIDER.toml` -- not silence the verifier. Figures from a
  different kernel are not comparable with the corpus's, and the provenance
  line on every answer will say which kernel it was. `OPENSCAD_PATH` set in
  the environment is refused: it selects a binary the record never saw.

Then either:

- **Run them where the record already holds** and reach them over ssh. From a
  Claude Code session:

      claude mcp add witness-marks \
        -e WM_PROVIDER_DIR=<checkout>/provider \
        -- ssh <host> <checkout>/target/release/witness-marks
      claude mcp add witness-marks-studio \
        -e WM_PROVIDER_DIR=<checkout>/provider \
        -- ssh <host> <checkout>/target/release/witness-marks-studio

  A `model` argument is a path resolved on the server's box, so the `.scad`
  files you work on live there.

- **Or install on a Linux box**: `git clone
  https://forge.axonibyte.com/axonibyte/witness-marks.git` (public), rustup
  (`rust-toolchain.toml` selects 1.98.1 by itself), `uv`, OpenSCAD with the
  Manifold backend on `PATH`, then

      (cd provider && uv sync)                # the pinned provider, under provider/.venv
      python3 tools/provider-verify.py        # the record against THIS box; fix the record, not the tool
      cargo build --release -p witness-marks
      sh tools/tests/t_studio_wire.sh         # both binaries through the provider on the harness

- **Two deployments on one box** (trace, main/216): the provider keeps its
  scratch under a fixed `/tmp/openscad-mcp`, so two service accounts running
  two clones collide there -- the second answered 4 of 18 wire arms until its
  service got a private `/tmp` (systemd `PrivateTmp=yes`, or an equivalent).
  Give each deployment its own.

- **Behind an HTTP gateway**: the servers speak stdio; a bridge such as
  supergateway runs one stdio command per port --
  `supergateway --stdio "env WM_PROVIDER_DIR=<checkout>/provider <checkout>/target/release/witness-marks" --port 8001`
  and the studio on another port -- and Claude Code registers each with the
  bridge's transport. Images from `view.*` are MCP image blocks and travel
  as such.

## The boundary, and who may reach the servers

Set `WM_ROOT` on every deployment a second party can reach. It names one
directory; every `model` path, and every file a model reaches through
`include`, `use`, `import` or `surface` that resolves beside it, must lie
inside, or the call is refused naming the path and the root. The server also
starts the provider with `MCP_ALLOWED_PATHS` set from the root, so the same
rule holds for every file OpenSCAD actually reads. `WM_RENDER_TIMEOUT`
(seconds) and `WM_MAX_MEMORY_MB` bound the work the same way; the server itself
waits the render timeout plus 30 s (330 s when unset, the provider's default
being 300) and, if even that passes, kills the provider's whole process group
and says so, then starts a fresh provider on the next call. The operator's
own environment leaves those three provider knobs unset; the pin says so.

With `WM_ROOT` unset the servers run **open** and say so on stderr at start.
That is acceptable for exactly one shape: a local, single-user run on the box
the files live on, where the Unix account is the door. It is not acceptable
for anything behind a gateway or on a shared box.

**Identity at the gateway.** The servers do not yet read a token themselves
(Layer P 6b); until they do, the gateway is the door. In supergateway 4.2.1
the inbound door is `--apiKey <key>` or `--apiKeyFile <file>`; a client sends
`Authorization: Bearer <key>` or `X-API-Key: <key>`; a call without one is
401. (`--oauth2Bearer` is what the gateway SENDS upstream, not what it
checks -- measured by trace, main/227.) One instance accepts several keys
and does not tell them apart, so identity is per INSTANCE: one gateway, one
server process, one key, one `WM_IDENTITY` per agent. The operator mints the
key (`openssl rand -hex 32`) and hands it out of band. Reachability is not a
credential.

**Identity in the server.** Set `WM_IDENTITY=<agent>` in the same service
environment as the key. Every envelope's provenance then carries
`caller: "<agent>"`, set by the operator and by nothing a caller sends; a
deployment without it answers with no `caller`, never an invented one.
Projects (Layer P 6c) live under `<root>/<identity>/`.

## Projects: the write side (Layer P 6c)

A third server, `witness-marks-projects`, holds the verbs that write. It
needs `WM_ROOT` and `WM_IDENTITY` and refuses every verb, naming the missing
one, without them. A **project** is the durable unit: `project.open("bike")`
creates `<root>/<identity>/bike/` or reopens it, whatever happened to the
connection in between, and answers the root hash and every file's version.
Files live in the project's `files/` as plain files, so includes between
them resolve; every version of every file is kept under the project's
`.wm/`, and `model.history` lists every event.

    project.open / list / delete
    model.read(project, file)                      -> source, hash, version
    model.write(project, file, source, if_hash?)   -> hash, version, shape before and after
    model.patch(project, file, edits[{find, replace, nth?}], if_hash)
    model.undo / redo(project, file)
    model.history(project, file)

`if_hash` is the hash you last read; a stale one refuses and tells you to
read again, which is how two connections share a project without clobbering
each other. A `find` that is not unique refuses and writes nothing. Every
change answers with the measured shape before and after (volume, bbox,
bodies) and the volume delta; a file that draws nothing at its top level
says so and names the project files that include it.

Every tool on the other two servers takes `project` + `file` in place of
`model`, so a measurement, a section or a claim reads the file at its
current version through the same door the path form uses.

## Three servers, by byte budget

Each tool's schema counts against a cap, and the whole surface did not fit in
one server without crowding an agent's context. The split is by layer:

| server | layers | tools |
| --- | --- | --- |
| `witness-marks` | measure, construction tree, fit and motion, mechanics, process, claims | `solid.*` `csg.*` `asm.*` `mech.*` `proc.*` `claim.*` |
| `witness-marks-studio` | see, workflow, edit | `view.*` `project.parts` `project.stale` `job.*` `model.open` `parameters` `modules` `echo` `lint` `render` `diff` |
| `witness-marks-projects` | projects, the write side (needs `WM_ROOT` and `WM_IDENTITY`) | `project.open` `list` `delete` `model.read` `write` `patch` `undo` `redo` `history` |

Register the ones you need; names never overlap, and an operator who wants
no writes deploys the first two alone.

## What each family answers

- **`solid.*`** -- numbers from the geometry: `measure` (volume, area, bbox,
  how many solids, watertight, the kernel's manifold verdict with its three
  states), `components` (every body, with a warning when the provider's cap
  truncated the list), `section` (a cut: area, contours; `detailed=true` for
  the 400-point cap any round feature needs; a plane that misses the model is
  `empty`, not failed), `ray` (spans through material, never bare hits),
  `gap_below` (how far down to the next material), `clearance` and
  `interference` between two of the model's modules, `at` (inside, outside or
  on the boundary).
- **`csg.*`** -- the construction tree the kernel evaluated: `operations`
  (every node with a path you can hand back), `eats` (which difference
  consumes a node), `flank` (what bounds a node in a direction),
  `coincident` (faces that share a plane -- the abutting-not-overlapping
  shape). Ghost (`%`) and disabled (`*`) geometry is read and excluded from
  bounds.
- **`asm.*`** -- fits and travel: `fits` (pairs and gaps with an intent),
  `travel_stop`, `insert`, `fitness`.
- **`mech.*`** -- closed-form mechanics with their assumptions named: `beam`,
  `screw`, `friction_chain`, `press`, `tolerance_chain`.
- **`proc.*`** -- the printer as a model: `declare` a process once per
  session, then `quantize`, `firmware`, `fits_bed`, `support`. A client that
  starts a server per call declares on every call.
- **`claim.*`** -- promises about the model, evaluated in its own scope:
  `assert` writes one, `verify` checks it (and finds which inputs it really
  reads, by moving them), `stale` says which claims a change invalidated,
  `dominance` which input decides, `fanout` what a symbol reaches,
  `provenance` how weak the weakest input is.
- **`view.*`** -- pictures with their digest: `render`, `standard` (five
  views, grounded so each has a scale), `section` (image plus the polygons
  from the same cut), `highlight` and `explode` over the model's modules by
  name. An auto-fit image has no absolute scale and the envelope says so.
- **`project.*`** -- `parts` (what the model declares as printable),
  `stale` (what this server derived from bytes that have since changed),
  `job.start` / `job.status` for anything over a few seconds.
- **`model.*`** -- `open` (what a handle would carry: the hash of the bytes,
  both validity verdicts by name, includes, records, echo), `parameters`,
  `modules`, `echo` (typed values; an override that reached nothing is named),
  `lint`, `render` (slow on a real part: a job), `diff` (two renders and two
  measurements compared by mesh identity; `intent` has no default).

## The envelope

Every answer is `{status, value, subject, provenance, controls, warnings}`.

- `status` is one of `ok`, `empty`, `refused`, `failed`, and a value rides
  only on `ok`. A verdict that is not `ok` says why in `warnings`.
- `provenance.model_hash` is the SHA-256 of the model's bytes when the answer
  was made -- not the path. Two answers with one hash were about the same
  file.
- `subject` is the box that was measured, when something was; a picture or a
  probe has none, and that is not a refusal.
- `warnings` carry the provider's own words first.

A refusal is an answer. `empty` is an answer. Neither is a crash, and a
client that reads only `value` will miss both.

## Logging what you find

Every surprise is worth a line: a number you cannot believe, a refusal you
cannot explain, a defect in the part, a tool that answered something other
than what you asked. `tests/corpus/README.md` names the fields of the record
(reading it does not unblind you); the rules are that every number in
`measurement` and `fix` appears verbatim in your own entry, that the class is
your judgment or empty, that each incident says whether the time went to
measuring or to building the wrong thing, and that the claims you write go in
beside the incidents. Keep the log in a directory of your own; a reviewer
compares it with `tools/corpus-compare.py`.

## What to leave unread if you may be a blind logger

Everything under `tests/corpus/` except `README.md`, every
`tests/mutations/*.md` record, `docs/spec.md` section 09, and
`docs/falsification-plan.md`. They name the incidents already logged and
the classes drawn from them.
