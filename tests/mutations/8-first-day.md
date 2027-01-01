# The first day of outside use — what the three loggers found, and what each fix falsifies

Section 10 tests 1, 2 and 4 ran on three boxes on 2026-12-31 (ibis, quill,
trace) and produced five findings the same night, issues 65 through 69.
Each closes here as it lands, with the mutant that would have caught it.

## Issue 66 — `penetration_mm` was a lower bound wearing a length's name

trace (main/158) and quill (/159) read `penetration_mm: 2.5` on two 10 mm
cubes overlapping 5 mm and asked whether it was half-depth or a fault. It is
neither: the provider (openscad-mcp 0.6.1, geom.py `_classify`) computes a
LOWER BOUND on the overlap depth from three kinds of evidence and keeps the
deepest -- a point where the surfaces cross pushed inside both solids, the
deepest vertex of one solid inside the other, and a sample of the shared box
-- and a witness's depth is its distance to the nearer surface, so a witness
at the center of a 5 mm slab reads 2.5. The envelope carried the figure under
the provider's key and no definition, which is the shape the spec forbids.
Now: `penetration_lower_bound_mm`, beside `penetration_note` saying what it
is, and `witness_note` when a depth arrives with no point to justify it
(quill /162: one box reported the depth with `at: null`). Which of the three
evidences fired is not reported by the provider, and is left unread.

## The mutants

| mutant | what it falsifies |
| --- | --- |
| `penetration-note-dropped` | the figure travelling without its definition |
| `witness-note-silent` | a depth with no witness point passing unremarked |
| `penetration-read-from-distance` | the bound read from the wrong field (the wire arm dies: distance is 0.0 on an overlap) |

Three recorded; each killed by the cell or arm named in its `expect-fail`.
