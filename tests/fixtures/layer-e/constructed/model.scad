include <lib.scad>
use <missing_helpers.scad> // DELIBERATELY ABSENT: this fixture exists to capture the provider's reply to a library it cannot open (see ../CAPTURED.toml)
/* [Size] */
base = 20; // base width
flag = true;
/* [View] */
explode = 0; // preview spread
cube(base);
post(10);
unknown_thing(3);
echo("base is", base);
