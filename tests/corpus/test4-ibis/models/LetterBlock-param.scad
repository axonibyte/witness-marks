// LetterBlock from the OpenSCAD examples, with its size lifted to a parameter so claims can read it.
size = 30;       // block edge, mm
letter = "Y";
floor_t = size/6;   // material left under the letter: the block is size/2 tall, the letter cut starts at size/6
module LetterBlock(letter, size=30) {
    difference() {
        translate([0,0,size/4]) cube([size,size,size/2], center=true);
        translate([0,0,size/6])
            linear_extrude(height=size, convexity=4)
                text(letter, size=size*22/30, font="Liberation Sans:style=bold", halign="center", valign="center");
    }
}
LetterBlock(letter, size);
