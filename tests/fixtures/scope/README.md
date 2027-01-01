# The scope fixture

Three files, one level of reach, built for the family of findings the first
day of outside use produced (issues 65 and 67, trace main/168, quill-004):

| file | what it is for |
|---|---|
| `model.scad` | the model: `include <drawn.scad>`, `use <lib.scad>`, its own `d_div = 1.2`, and a call to `cgs()` |
| `drawn.scad` | an include that DRAWS at its top level and assigns `d_div = 0.6` -- the provider hoists it beside a cut (issue 65), and its `d_div` is what modules defined in it read (trace's third door) |
| `lib.scad` | a library brought in with `use`, reading its own `include <drawn.scad>`; `cgs()` cuts `d_div` as `drawn.scad` assigns it, never as the model overrides it (issue 67) |

Self-contained: every reference resolves inside this directory. No library.
The figures the wire arms read from it are not vectors and are not recorded;
the arms check verdicts and warnings, not numbers.
