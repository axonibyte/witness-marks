// 1U rack blanking panel with a brush-less cable pass-through, for the OKC racks.
// EIA-310: panel width 482.6, 1U = 44.45, mounting holes 465.1 apart, 6.35 wide slots.
// Printed in two halves (the bed is 250 x 210), joined by a tongue.
panel_w = 482.6;
panel_h = 44.45 - 0.8;      // 0.8 mm below 1U so stacked panels do not bind
panel_t = 3;                // mm; a 1U blank carries no load but must not rattle
hole_pitch = 465.1;
slot_w = 6.35;
slot_h = 10;
pass_w = 120;               // the cable pass-through
pass_h = 24;
halves = 2;
half_w = panel_w / halves;

module panel() {
    difference() {
        cube([panel_w, panel_h, panel_t]);
        for (x = [ (panel_w - hole_pitch)/2, (panel_w + hole_pitch)/2 ])
            translate([x - slot_w/2, (panel_h - slot_h)/2, -1]) cube([slot_w, slot_h, panel_t + 2]);
        translate([(panel_w - pass_w)/2, (panel_h - pass_h)/2, -1]) cube([pass_w, pass_h, panel_t + 2]);
    }
}
panel();
