// A C-clip for a 6.5 mm patch cable, pressed into a 5 mm hole in the rack rail.
cable_d = 6.5;
clip_wall = 1.8;
mouth = 5.0;         // the opening the cable snaps through: must be smaller than the cable
peg_d = 5.08;        // 0.08 mm interference: a hand press, not a hammer
rail_hole = 5.0;
peg_len = 6;
interference = peg_d - rail_hole;
layer_h = 0.2;
clip_h = 8;          // 40 layers
module clip() {
    difference() {
        cylinder(d = cable_d + 2*clip_wall, h = clip_h);
        translate([0,0,-1]) cylinder(d = cable_d, h = clip_h + 2);
        translate([-mouth/2, 0, -1]) cube([mouth, cable_d, clip_h + 2]);
    }
    translate([0, -(cable_d/2 + clip_wall) + 1, clip_h/2]) rotate([90,0,0]) cylinder(d = peg_d, h = peg_len + 1); // starts 1 mm inside the wall so the peg and the ring are one solid
}
clip();
