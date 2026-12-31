# Days

## Day 1 -- 2026-12-31, 21:45Z to 22:40Z

**Task.** A Gridfinity bin for ten SFP+ transceivers, a real item in the OKC
racks: module body 56.5 x 13.4 x 8.5 mm (SFF-8432 MSA). Library:
gridfinity-rebuilt-openscad 2.0.0 (Kenneth Hodson, MIT), commit 910e22d,
license read before anything else; cloned 2026-12-31. The bin is the stock
`gridfinity-rebuilt-bins.scad` with four parameters changed: gridx 3 -> 4,
gridy 2, gridz 6 -> 3, divx 1 -> 10. The modules lie flat, one per slot.

**Tools.** studio: model.open, model.lint, model.echo, model.parameters,
model.modules, model.render, project.parts, view.section, view.standard;
core: solid.measure, solid.components, solid.section, solid.ray,
solid.gap_below, claim.verify. Driver: `~/.coop/ibis/bin/wmc.py` (NDJSON over
stdio; a `schema` verb added tonight so argument names are read, not guessed).
Servers at witness-marks f2c97b7.

**What happened.** model.open, lint, echo and render all answered this time
(t4-001 is fixed at f2c97b7). The echo carried the library's own height
breakdown: total 24.5479, base 7, bin height 14, infill 12.8, lip 3.54793.
model.parameters read 28 parameters, groups right. model.lint: clean = true
and 28 findings (t1-001), all of them the BOSL2 placement rule on a library
with no BOSL2 (t1-002), 25 of them citing lines in other files with file =
null (t1-003).

solid.measure: bbox [-83.75, -41.75, 0] .. [83.75, 41.75, 24.5479], volume
122976.3984 mm3, 1 component. The z = 15 section found the ten slots: each
15.96 wide (the two middle ones -16.26..-0.3 and 0.3..16.26), dividers 0.6,
back of the slot at y = 29.6425 (the scoop). The across-slots cuts (y = -5,
476 points; y = 0, 446) were refused at the 400-point cap, and at the
60-point cap without detailed (t1-004); the studio's view.section drew the
y = -5 plane and returned 401 entries with the sentinel as the last, where
the x = 8.28 cut had 77 and no sentinel (t1-005), and every y-cut came back
with z negated and labeled up (t1-006). Rays did the rest: the floor at
z = 7.02 (22.98 down from 30), the dividers 17.21..17.81 and 33.77..34.37
along x at z = 15, the front wall 1.25, the slot free to y = 28.93 at the
module's top height.

Four claims written cold: slot_width_flat 15.96 pass, divider_wall 0.6 FAIL
by 0.2, finger_room_over_module 5.5 pass, spare_length 24.5 pass (t1-010 on
the way: with no inputs supplied all four read as inert, with none of the
tool's words). The divider is the library's: cgs() in cutouts.scad subtracts
d_div/2 per compartment in total where standard.scad says the divider is
d_div = 1.2 and the 1.x code gave it (t1-007). The first fix, `d_div = 2.4;`
in the bin file, made the claim pass at 1.2 while the ray and the section
still read 0.6 -- cgs() runs under `use` and reads its own include (t1-008,
the one incident none of the seven classes takes). The fix moved to the
library: cgs() gives up a whole d_div per compartment
(`models/cutouts-divider.patch`). After it: dividers 16.91..18.11 (1.2),
slots 15.36, walls 1.55, volume 129528.9319; the unchanged claims read 0.6
FAIL and 15.96 pass against a part that was now 1.2 and 15.36 (t1-009) and
were rewritten to d_div and 2*1.55: 1.2 pass, 15.36 pass. Final rays: at
the module's top (z = 15.52) the slot is free from y = -40.2 to 28.63, 68.83
mm for a 56.5 mm module; at z = 7.6, 75.6 mm. view.standard, grounded, five
views, 320 x 240: ten slots, scoop and tab along +y.

**Claims written: 6 (4, 2 rewritten). Incidents logged: 12.** Blank class:
2 of 12 (t1-007, t1-008); t1-008 is the H candidate.
