# Layer V on the wire — see, on a second server

Five tools over the provider's `render`: `view.render`, `view.standard`,
`view.section`, `view.highlight`, `view.explode`. They are served by a second
binary, `witness-marks-studio`, built from the same library as the core with
a different registry, because the core's cap was sized for the core's 39
tools and the spec's E, V and W add sixteen more. `budget.rs` names the
split as the answer; this is the split.

## What had to be measured before a reader could be written

**The reply shape.** `render` answers with a text DIGEST per view, the IMAGE,
and the metadata JSON last (`tests/fixtures/layer-v/CAPTURED.toml`, seven
captures, 2026-12-31). The provider client took the FIRST text block as the
payload and dropped everything after it, so a render reply reached a caller
as `{"text": "View: isometric..."}` with no image and no metadata -- and
because the diagnostics read from the payload, a render's warnings were
invisible too. The client now keeps every content block and takes the first
text block that parses as JSON; the digest, a non-JSON line, is read by this
layer.

**The digest's lines.** One field per line, except that several lines join
their fields with ` | ` and the parts line joins its entries the same way. A
first draft split the whole text on ` | ` because the capture had been READ
through a display that joined the lines that way, and the parser took
`"isometric\nview: isometric"` for a view name. The fixtures hold the bytes;
the display did not.

**The provider's refusals arrive as successes.** A scalar `explode` draws
`isError: false` with one text block holding a JSON ARRAY of one STRING that
is itself JSON with `success: false`. A reader that trusted `isError`, or
expected an object, would call it a render with no views. The reader looks
for `success: false` at any depth, and the tool refuses a scalar by name
before asking.

**A picture is not a measurement.** The envelope's status rule refuses an
answer with no measured extent, correctly, for numbers. An auto-fit render
has no extent and is still a picture that exists; its honest mark is the
`scale unknown (auto-fit)` warning, one per image, not a refusal. Grounded
views and sections carry an exact mm/px scale and the model's bbox, which
becomes the envelope's subject.

**Images ride beside the envelope, not inside it.** The layer hands its
image blocks back under `attachments`; the dispatcher MOVES them into the
reply's `content` after the envelope text. Inlined as base64 they would
double the reply and reach the client as a string.

## What this layer does not do

`view.highlight` and `view.explode` draw the model's MODULES by name, as
`name();` in the model's scope -- the provider's parts grammar, measured.
Geometry outside a named module is not drawn. The tools light and pull
apart what the caller names; they do not find it. `view.section`'s polygons
come from a second provider call, `measure(mode=section)` at the same plane,
so the picture and the numbers describe one cut.

## The mutants

| mutant | what it falsifies |
| --- | --- |
| `view-auto-fit-warning-dropped` | an unscaled image passing silently: `scale_mm_per_px: null` with nothing said |
| `view-ghost-flag-dropped` | every part reported lit, so `isolate` cannot be seen to have worked |
| `view-digest-never-consumed` | a digest pairing with every image after it, so two views share one camera |
| `view-attachments-left-inline` | the images left inside the envelope, where the client gets a string |
| `view-provider-failure-trusted` | the provider's `success: false` inside a string inside an array read as a render |
| `view-grounded-bbox-ignored` | a grounded reply's bbox dropped, so the envelope carries no subject when it could |
| `view-contour-count-dropped` | the section digest's contour count read as absent |
| `view-explode-scalar-passed-through` | a scalar explode sent to the provider, which answers success=false as a success |
| `dispatch-attachments-copied-not-moved` | the images in `content` AND still in `structuredContent`, twice the bytes |

Nine recorded, nine killed, each by the cell named in its `expect-fail`.
Three more cells in `wm-provider` pin the client's reading of the render
shape: the metadata is the payload wherever it sits, `structuredContent`
still wins, a reply with text and no JSON keeps its first text.
