// A library brought in with `use`. It reads its own include, so its modules
// see drawn.scad's d_div whatever the model assigns.
include <drawn.scad>

module cgs() {
    translate([0, 40, 0]) cube([30, 30, d_div]);
}
