// An include that DRAWS at its top level, and assigns the divider width.
d_div = 0.6;

module post() {
    cylinder(h = 12, r = 1.5, $fn = 24);
}

translate([40, 0, 0]) cube([10, 10, d_div]);
