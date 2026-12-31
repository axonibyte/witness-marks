# Days

## Day 1 -- 2026-12-31, 16:50Z to 17:40Z

**Task.** The OpenSCAD example `Parametric/candleStand.scad`: make its seven
holders take a 12 mm candle with 0.3 mm clearance and a wall an FDM printer
can make, verified by the tools rather than by eye.

**Tools.** studio: model.open, model.lint, model.parameters, model.modules,
model.echo, model.render, project.parts; core: solid.measure, solid.section,
claim.verify. Driver: `~/.coop/ibis/bin/wmc.py` (NDJSON over stdio, the
server's own protocol, no framework).

**What happened.** The first call, model.open, refused the stock example with
no reason; so did lint, echo and render, and so did the project's own
can_cutter.scad fixture -- while the core's solid.measure returned a bbox and
one component for the same file through the same provider. Read the code:
Status::derive refuses a subject with no bbox, and the studio's provider-backed
edit tools wrap answers that carry no geometry (t4-001). The lexical tools
answered, with the Customizer groups wrong twice (t4-002). The claim
`holder_wall = width - holeSize` in [1.6, 100] mm read 1.0 and FAILED by 0.6,
both inputs found read by perturbation; after the edit (candleSize 14, width
7.75, holeSize 6.15) it passes at 1.6. Sectioning the holder band to confirm
the wall in geometry was refused at the provider's 60-point contour cap
(t4-004) and a plane above the model came back "failed" with no words
(t4-005). The edited file is `models/candleStand-12mm.scad`; its wall is
proven by the claim and by arithmetic, not by a section.

**Claims written: 1. Incidents logged: 6.**

## Sessions 2 to 7 -- 2026-12-31, 17:45Z to 20:30Z, run back to back on cal's word

Cal: "run through all without respect to any of the timelines; it makes no
sense to needlessly wait." So the week's remaining sessions were run in one
sitting, each a distinct task on a distinct model, logged as it happened.

**2. BOSL2 jigsaw_puzzle.scad** -- a 2D demo made into a 3 mm printable
puzzle with a kerf for FDM. solid.measure counted 25 pieces after the
extrusion. Claims: kerf_fdm (0.35, pass), board_fits_bed (200, pass after two
refusals of my own making, t4-008). Incidents t4-007, t4-008, t4-009.

**3. OpenSCAD Parametric/sign.scad** -- the oval sign checked for a bed and
for print. view.standard: five views with digests; a changed model re-rendered
(cached false), the same bytes did not (cached true). csg.coincident found no
collision, rightly. model.diff radius 80 -> 100: volumes 27653 -> 41760.
claim.dominance read radius at elasticity 1.99 and height absent, the squared
law. Claims: plate_thickness (4.0), text_relief (2.0). Incident t4-010.

**4. rack-blank-1u.scad, mine** -- a 1U blank with a cable pass-through for
the OKC racks, in two halves. mech.beam refused "simply_supported" with the
two kinds it knows named; as a cantilever the strip reads 0.69 N/mm, which
is my part failing. Claims: slot_pitch (465.1), half_fits_bed (241.3),
strip_above_passthrough (9.825, the wrong quantity). Incidents t4-011, t4-012.

**5. BOSL2 boolean_geometry.scad** -- the construction-tree tools on a
library-heavy model. csg.operations: 12.8 MB, 21404 nodes. csg.coincident:
0 pairs; on a two-cube control 8 pairs, 4 with color(). No claim could reach
the 0.1 mm extrusion heights. Incidents t4-013, t4-014, t4-015.

**6. OpenSCAD Basics/LetterBlock.scad** -- parameterless, so lifted size to
the top level first. claim.verify: letter_floor 5.0 pass. claim.stale with
the same claim: unevaluable, on this model and on the candle stand; the
wire layer's stale_with verifies with the Rust-only evaluator. Incidents
t4-016, t4-017 (filed as an issue; it is the propagation verb).

**7. cable-clip.scad, mine** -- a C-clip with a press-fit peg. solid.measure
said 2 components: the peg was tangent to the ring (G); fixed. mech.press at
0.2 mm read 964 N, a hammer; at 0.08 mm 390 N. Claims: snap_retention (1.5),
press_interference (0.08). Incidents t4-018, t4-019.

## The week's figures

19 incidents, 12 claims written cold: 0.63 claims per incident. Classes: B 6,
A 6, G 1, unclassed 6 (three of them correct readings of wrong parts, two of
them mine; three tooling or client shape). Cost: 14 measurement, 5 scope --
26% scope, against the spec's test-6 expectation of zero, and three of the
five scope verdicts are design choices on my own parts that a tool exposed
in one call.

What the badges say against this: general use here WAS mostly Layer E and
the core's measurement tools, and four of the seven studio edit tools were
unusable for the whole week (t4-001). Of the 19, 11 are about the
instruments (B and A), 5 about parts, 3 about the shape of using the tools.
The two findings that matter most to the product are t4-001 and t4-017: the
studio's edit tools and the propagation verb, both landed this week, both
refusing or mis-verdicting every real model on the wire while their
in-crate tests are green -- the layer below the wire was gated, the wire was
not driven against a model.
