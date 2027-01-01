# Section 10 test 4, rerun (ibis, 2027-01-01, on main a10dd48)

The same models and the same targets as `../test4-ibis/` (the week logged at 18c48c8
against servers at f2c97b7), driven once more on main at a10dd48, five commits later:
9768a4e (the kernel pin checked at the first call), 89307d8 (issue 66), 4a6c978 (issues 65
and 67), af02e8a (issues 68 and 69), a10dd48 (the comparison tool). wren asked for it at
wm-gate-staffing/82 and /85 so that only the instrument column can move; cal's word at
23:2xZ.

What this directory is: the incidents a reader on a10dd48 would log today, in the corpus's
schema, each carrying the original incident it descends from. What it is not: a new week;
the session took three minutes of tool time because every call was already known.

## The nineteen, one by one

| original | class | on a10dd48 | what moved |
|---|---|---|---|
| t4-001 | B | FIXED | model.open, lint, echo, render all `ok` on candleStand.scad and can_cutter.scad; render 2226307 bytes, 9160 facets |
| t4-002 | B | FIXED | length in `Candle Stand`, heightOfSupport and widthOfSupport in `Properties of support` |
| t4-003 | -- | holds (part) | holder_wall 1.0, fail, outside_by 0.6, inputs_used holeSize, width |
| t4-004 | A | FIXED | `detailed = true` asks the 400-point cap: z = 52 answers 7 contours, area 191.6464; without it the 60-point refusal stands, by design |
| t4-005 | B | FIXED | z = 58 answers `empty` with its warning naming the two causes |
| t4-006 | -- | holds | cost.py still reads build.toml and mcp.toml by name; this log is named build.toml for the same reason |
| t4-007 | B | FIXED | jigsaw_puzzle_cuts at L17: `piece_size=50, pieces=[5,5], kerf=0.2, seed=8889` |
| t4-008 | A | holds | a scalar for `pieces` still refuses with the undef reason; omitting it passes at 200.0 |
| t4-009 | -- | FIXED | solid.components warns `3 of 25 bodies are listed; the provider's cap omitted 22. count, volume and bbox cover ALL of them; the per-body list does not` |
| t4-010 | -- | FIXED | model.diff params_changed before "80", after "100"; volumes 27653.2782 -> 41760.1243 |
| t4-011 | -- | holds (part) | not re-run: the beam figure is the part's |
| t4-012 | -- | holds | proc.declare ok in one process; proc.fits_bed in the next refuses `needs bed, which this process does not declare`; proc.declared in a new process answers every field null. Session state, by design; my driver is one process per call |
| t4-013 | A | holds, LARGER | csg.operations on boolean_geometry.scad: 21404 nodes, reply 22316960 bytes (was 12833754), warnings [] |
| t4-014 | A | holds | coplanar 8 pairs, coplanar-color 4, boolean_geometry 0 at tol 0.01 |
| t4-015 | A | holds | literals inside module calls are still out of a claim's reach |
| t4-016 | A | holds, SAID | model.parameters now warns `no top-level assignment was found: this model declares no parameters at file scope`; the lifted copy's claim passes at 5.0 |
| t4-017 | B | FIXED | claim.stale: holder_wall moved, before fail 1.0 (outside_by 0.6), after pass 4.75, inputs_used holeSize, width |
| t4-018 | G | holds (part) | cable-clip.scad component_count 2; v2 1 |
| t4-019 | -- | holds | mech.press answers force, pressure and torque with no yield input (846.6266 N, 28.7916 MPa at my 9.2 mm hub, 6 mm length; the week's 964.5 N used other hub and length figures I did not record, so the figures differ for that reason and not the tool's) |

Eight of nineteen fixed: every B (001, 002, 005, 007, 017), one A (004), two blank (009, 010).
Eleven hold, of which four are the part's or the cost tool's and seven are the instrument's
(five A, one G, one process-state-by-design). Two new incidents, below.

## Files

| file | what |
|---|---|
| `build.toml` | the thirteen incidents a reader logs on a10dd48: the eleven that hold (ids `t4r-NNN`, each naming its original) and the two new |
| `cost.toml` | one verdict per incident |
| `mcp.toml` | empty on purpose; `tools/cost.py` reads it by name |
| `claims.toml` | the claims re-verified, with the numbers read today |

The models are `../test4-ibis/models/`, unchanged.
