# The kernel at start — issue 56's other half

Found 2026-12-31 by a second box. rook's jail (wm-gate-staffing/50, /53)
reported OpenSCAD `2026.12.29` against the pin's `2026.10.14`, and the
question "are these comparable" had no instrument: both strings are BUILD
DATES of FreeBSD ports, and nothing the binary prints names a source commit.
Read beside each other, matrix's package is `cad/openscad-devel 2026.09.03_2`
(commit `a4c283c4`, Manifold `11235e6b`) and the ports tree had moved that pin
five times since; the ruling was not comparable (wm-gate-staffing/58).

Two things were wrong on this side of it. The record said "the version" where
it held a date, so the proposal is recorded axes for the source commits and
the package, which the verifier reports and nothing verifies -- said so in the
row. And the kernel was checked only by `tools/provider-verify.py`, which no
tool call runs: the servers refused a wrong SERVER at start from the first day
and would have answered every call on a wrong KERNEL with provenance naming
the recorded one. `Provider::check_kernel` asks the provider's own
`check_openscad` and holds the version and the Manifold capability against
the pin; `with_provider` calls it after the handshake, so a mismatch reports
at the first call, naming both kernels and what to re-record.

## The arms

- `crates/wm-provider/tests/protocol.rs`: the stub answers `check_openscad`
  in the pinned provider's shape (captured 2026-12-31) with the version and
  the backend under the mode's control; `wrongkernel` and `nomanifold` are
  refused naming what was found and what was pinned, `plain` passes and is
  reported, a pin naming no kernel checks none, and a provider that finds no
  OpenSCAD is refused rather than read as an unknown kernel.
- `tools/tests/t_studio_wire.sh`: a pin directory that is the real one by
  symlink with `kernel_version = "1999.01.01"` refuses `solid.measure` at the
  first call, through the pinned provider, naming both.

## The mutants

| mutant | what it falsifies |
| --- | --- |
| `kernel-version-not-compared` | a different kernel version passing the check |
| `kernel-backend-not-compared` | a kernel without Manifold passing a Manifold pin |
| `kernel-unchecked-at-start` | the servers never asking (the wire arm dies) |
| `kernel-missing-reads-as-installed` | `installed: false` read as a kernel |

Four recorded; each killed by the cell or arm named in its `expect-fail`.
`kernel-missing-reads-as-installed` SURVIVED its first measurement: the cell
looked for the provider's "not found", which the fallback error carries too
because it prints the whole payload. The cell now asserts the rule's own
words ("finds no OpenSCAD") beside the provider's, and the mutant dies.
