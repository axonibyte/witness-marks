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
