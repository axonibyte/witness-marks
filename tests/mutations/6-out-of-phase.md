# Phase 6, "Out of phase" (#49, #50, #55, #56, #57, #62; milestone 9)

The phase's theme, in #57's own sentence: *we write figures down and do not
check them*. Six issues filed mid-flight as findings or decisions, three of
them closed with no comment at all.

This file exists because ibis's gate (issue 48, comment 2555) recorded two
clauses NOT MET, and both are answered here. The pin's mutants live beside
the others under `tests/mutations/`; what had no record was this phase's
**tiers**, which four of the six issues ask for by name.

## Clause 2, re-met: the surface carries every pin field

The clause reads *"the committed `tests/fixtures/provider-surface.json`
carries every pin field of `PROVIDER.toml`"*. Measured 2026-12-29: it carried
**8 of 26**.

Three lists had to agree by hand and did not:

| reader | what it did | how many |
| --- | --- | --- |
| `provider-verify.py` `pins()` | enumerated the file | 26 |
| `provider-audit.py` `read_pin()` | named a subset | 9 |
| the surface's `"pinned"` block | named another subset | 8 |

`read_pin`'s own docstring warned against exactly this -- *"A docstring
describing a subset is how the surface came to record a pin it could not be
checked against"* -- while naming one. Eighteen axes could be re-pinned with
nothing noticing: every env knob, the library, the dotenv refusal, the STL
flavor, the section settings.

There is one reader now. `read_pin` calls `pins()`; the surface records what
it returns; the surface was **recaptured**, not hand-edited, and verifies
clean (26 fields, verdict true, `captured_at` 2026-12-29T21:38:01Z).

**And the arm that was supposed to catch it could not.** `pin-arms.sh` tested
`nfields -ge 8` -- a literal written once, which passed the moment the surface
recorded eight and stopped tracking the file it was about. It now counts
against `pins()`, so adding an axis to `PROVIDER.toml` raises the bar by
itself, and the refusal names which fields are missing.

A check that cannot fail is not a check. That is this repository's own rule
and the arm was breaking it in the file whose subject is pins.

## Clause 7: tiers touched and skipped

**Touched.**

- **Tier 3, source-as-data.** The phase's centre. `tools/tests/pin-arms.sh`
  (21 arms) and `tools/tests/t_provider_claims.sh` (15) read `PROVIDER.toml`,
  the captured surface and `docs/spec.md` as data and refuse on disagreement:
  every `[exists]` badge line claimed, the surface's `server_info` matched to
  the pin, the pin compared field by field against the file.
- **Tier 2, component conformance, against the live provider.** The pinned
  server is launched and driven: a knob set against the record refuses rc 11,
  `OPENSCAD_PATH` rc 10, an unrecorded library version rc 10, a reachable
  `.env` rc 12, an STL flavor the kernel will not write rc 9 -- each with the
  clean record verifying rc 0 beside it, so the refusals are not
  unconditional.
- **Cross-cutting, mutation checks.** The pin mutants under
  `tests/mutations-net/` (`pin-backend-mismatch-allowed`,
  `pin-kernel-mismatch-allowed`, `pin-sdist-mismatch-allowed`,
  `pin-tag-mismatch-allowed`, `pin-missing-pin-skipped`, `pin-peel-ignored`,
  `pin-verdict-not-recorded`, `audit-pin-subset-recorded`), each killed by
  its named arm.

**Skipped, each with its reason.**

- **Tier 1, pure unit tests.** Nothing in this phase is a calculation. The
  work is a verifier that talks to registries and a reader that compares two
  files; a unit test over either would test a stand-in for the thing whose
  truthfulness is the issue, which is what #57 was about.
- **Tier 4, server contract tests.** This phase does not touch the MCP
  surface Witness Marks itself serves. The provider's contract is Tier 2
  above, driven live.
- **Tiers 5, 6, 10 (browser, full stack, live audit over an accumulated
  world).** No browser and no stack in this phase; the "live" part here is a
  registry fetch and a launched provider, both covered above.
- **Tier 7, seeded fuzzing.** The inputs are a TOML file and a JSON snapshot
  with a fixed key set. The interesting failures are *missing* keys and
  *stale* values, which enumeration catches by construction and fuzzing
  would reach by accident.
- **Tier 8, concurrency.** Nothing here is concurrent.
- **Tier 9, simulated users.** No user-facing flow in this phase.
- **Tier 11, human evidence.** The one human-evidence question this phase
  raised -- whether the fork's scope is right (#55) -- was answered by cal as
  a decision, and a decision recorded is not evidence gathered.
