// The scope fixture's model. See README.md in this directory.
include <drawn.scad>
use <lib.scad>

d_div = 1.2; // the model's override, which reaches neither file's modules

module frame() {
    difference() {
        cube([30, 30, 10]);
        translate([5, 5, -1]) cube([20, 20, 12]);
    }
}

frame();
cgs();
