# SIMP Vector UVs — data and command spec

Status (2026-12-26): the shapes-only core, save/load, bake, commands, Vector UVs
folder export, shared loss preflight, GUI export route with the Vector paint
choice Baked UVs / Keep Poly Shapes, first-open Pixel/Vector chooser and live
GUI Vector tools/UV preview are built. Validation,
gradient/blend/coverage/bleed pixel tests, a focused headless egui route test
(disabled hint, folder picker, shared loss warning) and headless egui tests for
the chooser, Vector tools on the UV Editor and model viewport, shelf controls,
shortcuts and UV preview now cover that path. Generator paint options are built for all 77 kinds: three labelled colours
with recommended defaults, applicable patterns, Pixel/Vector paint on new
faces, and Generator panel controls. Solid paints each face region flat;
patterned recipes (stripes, spots, checker, scales, waves and chevrons) paint
smooth shapes that continue across faces in both Pixel (per-texel 4×4
in-chart 3D sampling on the owning face triangle) and Vector (clipped stripe,
wave and chevron bands, checker cells and 32-sided round-spot and scale
polygons over opaque face colours). Core tests cover cross-face continuity,
Pixel/Vector parity at
full-chart and partial-chart border texels, flat solid faces and all 77
high-poly kinds within the Vector shape limits; a command test checks appends
keep old paint and match a standalone pattern. Without the paint option, an
omitted mode still works on an Unset document. A live desktop Xvfb (1280x800,
GL) check covered the first-open chooser and all six Vector tools, UV preview
and model viewport live previews. A second live Xvfb check on 2026-12-26
covered generator stripes and spots in Pixel and Vector modes, shape append
and Vector previews; it found dotted Vector seams on shared face edges and UV
chart edges, fixed by per-subsample opaque layer resolution and chart-relative
coverage (see section 1). Isolated Xvfb screenshots at 720x480, in the
390x844 compact sheet with Paint colors on, and in compact Paint mode confirmed
all paint controls fit without clipping or scrolling, with the UV Editor header
and viewport still visible. Full compact/browser Vector visual checks, tiled
4k/8k bakes, and RX 550 perf/Bevy level checks remain deferred. This spec turns the
shapes-only plan in `BACKLOG.md` into exact data, command, bake and loss-report
contracts.

Scope: flat, cartoony paint made of **closed filled shapes** and **linear or
radial gradients**. A shape brush places separate filled shape stamps. There
are no strokes, line widths, filters, text, holes, clip paths or mesh warp. The
face geometry and its UVs shape the paint. The vector source has no stored
resolution, so it stays crisp at any bake size. Engines still receive standard
baked PBR PNG maps; there is no vector shader.

## 1. Paint state and channels

`PaintMode` is `Unset`, `Pixel` or `Vector`. Pixel and Vector are exclusive
document modes; layers cannot mix them. Both Pixel and Vector use 6 channels ×
3 layers; legacy 4-channel Pixel files load with empty Occlusion and Emissive
stacks.

| Order | Channel | Fill value | Default background | Map |
| --- | --- | --- | --- | --- |
| 0 | `base` | `color` (`#rrggbb`, sRGB) | current Pixel base default | sRGB base colour |
| 1 | `roughness` | `value` (0..=1) | current Pixel roughness default | linear scalar |
| 2 | `metalness` | `value` (0..=1) | 0 | linear scalar |
| 3 | `height` | `value` (0..=1) | 0.5 (byte 128) | linear scalar |
| 4 | `occlusion` | `value` (0..=1) | 1 | linear scalar |
| 5 | `emissive` | `color` (`#rrggbb`, sRGB) | `#000000` | sRGB colour |

Each channel has 3 layers, layer 0..=2, in paint order bottom to top. Vector
layer names must be 1..=64 characters and use the existing
`BlendMode::{Normal, Multiply, Add, Overlay, Erase}` set and opacity 0..=1. A
layer with no shapes is fully transparent. Layer math matches Pixel:
composite shapes in order with shape opacity, blend each layer with the same
blend formula, then composite the channel over its default background.

A shape writes one value for its whole geometry, or a gradient of that value.
Shapes have no per-shape blend mode and no erase flag: the Erase tool deletes
whole shapes. Rasterization uses a fixed 4×4 sample grid per output pixel for
shape coverage and evaluates the fill at the pixel centre. A layer whose
shapes all have opacity 0 or an opaque solid fill resolves the topmost shape
per 4×4 subsample, so adjacent opaque shapes share coverage with no seam;
other layers composite shapes in order with shape opacity. Shape coverage is
normalised to the 4×4 subsamples inside the UV chart: samples outside a chart
edge are ignored, and a covered chart-edge texel whose in-chart samples are
all covered keeps full alpha instead of blending with the channel default.
Coverage clips to the UV coverage mask rasterized at the bake size. Covered
output texels bleed 4 px outward, as Pixel does. Height bakes to the same
tangent-space normal map: +Y up, slope 8.0, 4 px padding.

## 2. `.simp` container

Pixel documents keep the current ZIP layout: `doc.json`, `meta.json`,
`preview.png`, and `tex/<channel>/<layer>.png`.

Vector documents are ZIP containers with:

```
doc.json
meta.json
vector.json
preview.png
```

No `tex/` layer PNGs exist for Vector documents. `preview.png` is the same
256×256 baked base-colour thumbnail. Shapes are never stored as pixels.

### 2.1 `doc.json`

All existing fields stay unchanged. Add one optional top-level field:

```json
"paint_mode": "vector"
```

`paint_mode` is `"pixel"` or `"vector"` and is omitted when the mode is Unset.
`paint_mode` lives in Paint state, undo snapshots and autosave. It is written
even when paint is not unwrapped yet, so a chosen mode survives save/load.
`Paint` owns the mode in memory. `DocFile::with_paint` and `DocFile::to_bytes`
own the disk mapping: `with_paint` writes top-level `paint_mode` whenever the
mode is not Unset and writes `paint` only when paint is unwrapped; `to_bytes`
writes mode-only documents as plain JSON and unwrapped Vector documents as the
Vector ZIP.

`paint` metadata is written when paint is unwrapped. For a Vector document it
has 6 channels and layer entries without `texture` fields:

```json
"paint": {
  "resolution": 1024,
  "uv": {
    "faces": [[[0.1, 0.2], [0.3, 0.2], [0.2, 0.4]]],
    "corner_verts": [[0, 1, 2]]
  },
  "channels": [
    {"layers": [
      {"name": "Base", "blend": "normal", "opacity": 1.0},
      {"name": "Detail", "blend": "normal", "opacity": 1.0},
      {"name": "Accent", "blend": "normal", "opacity": 1.0}
    ]},
    {"layers": [{"name": "Base", "blend": "normal", "opacity": 1.0}, {"name": "Detail", "blend": "normal", "opacity": 1.0}, {"name": "Accent", "blend": "normal", "opacity": 1.0}]},
    {"layers": [{"name": "Base", "blend": "normal", "opacity": 1.0}, {"name": "Detail", "blend": "normal", "opacity": 1.0}, {"name": "Accent", "blend": "normal", "opacity": 1.0}]},
    {"layers": [{"name": "Base", "blend": "normal", "opacity": 1.0}, {"name": "Detail", "blend": "normal", "opacity": 1.0}, {"name": "Accent", "blend": "normal", "opacity": 1.0}]},
    {"layers": [{"name": "Base", "blend": "normal", "opacity": 1.0}, {"name": "Detail", "blend": "normal", "opacity": 1.0}, {"name": "Accent", "blend": "normal", "opacity": 1.0}]},
    {"layers": [{"name": "Base", "blend": "normal", "opacity": 1.0}, {"name": "Detail", "blend": "normal", "opacity": 1.0}, {"name": "Accent", "blend": "normal", "opacity": 1.0}]}
  ]
}
```

The file always has 6 channels, in table order; Vector layer entries have no
`texture` field. A Pixel `paint` block uses the same 6 channels, 3 layers per
channel, `tex/` references and PNG entries. `resolution` in a Vector or Pixel
`paint` block is the preview bake size: 64..=2048, default 1024.

Load rules:

- Plain JSON without `paint_mode` or `paint` loads as Unset with no paint.
- Plain JSON with `paint_mode` and no `paint` loads with that mode and inactive
  paint. Plain JSON with a `paint` block is still refused.
- A Pixel ZIP has no `paint_mode` (legacy) or `"paint_mode": "pixel"`, 6
  channels, 18 layers, and the same `tex/` rules as today. Older Pixel ZIPs
  with 4 channels and 12 layers load as Base, Roughness, Metalness and Height,
  with empty default Occlusion and Emissive stacks.
- A Vector ZIP must have `"paint_mode": "vector"` and `vector.json`. Its
  `meta.json` must agree with `doc.json`; `meta.json.vector_version` and
  `vector.json.version` must both be 1, or the file is refused.
- Vector layer metadata must not contain `texture`, and a Vector ZIP must not
  contain `tex/` entries. A file with either is refused.
- A ZIP whose `paint_mode`, channel count, layer count or entries disagree is
  refused.

### 2.2 `meta.json`

Pixel metadata currently writes `layers = 18` (older Pixel files have 12) plus
the common format/version/container/units/resolution fields; it has no
`channels` or `paint_mode` field. Vector metadata adds `paint_mode`,
`vector_version` and `channels` as three fields:

```json
{
  "format": "simp",
  "version": 1,
  "container": "zip",
  "paint_mode": "vector",
  "vector_version": 1,
  "resolution": 1024,
  "channels": 6,
  "layers": 18,
  "units": "metres",
  "app_version": "0.1.1",
  "created": 0,
  "modified": 0
}
```

`resolution` is the preview bake size (64..=2048) and must equal
`doc.json.paint.resolution`. Vector `meta.json` requires `layers = 18` and
`channels = 6`.

### 2.3 `vector.json` (`.simp` source)

`vector.json` is the canonical vector source. It has `version = 1` (any other
version is refused), a monotonic `next_shape_id`, and exactly 18 layer records
in fixed channel/layer order. Unknown fields in the file, layer records, shapes
and fills are refused:

```json
{
  "version": 1,
  "next_shape_id": 3,
  "layers": [
    {
      "channel": "base",
      "layer": 0,
      "shapes": [
        {
          "id": 1,
          "kind": "circle",
          "center": [0.5, 0.5],
          "radius": 0.2,
          "fill": {"type": "solid", "color": "#e8c547"},
          "opacity": 1.0
        },
        {
          "id": 2,
          "kind": "rect",
          "center": [0.32, 0.3],
          "half_size": [0.12, 0.05],
          "rotation": 0.0,
          "fill": {
            "type": "linear",
            "from": [0.2, 0.3],
            "to": [0.44, 0.3],
            "stops": [
              {"at": 0.0, "color": "#e8c547"},
              {"at": 1.0, "color": "#b2452d"}
            ]
          },
          "opacity": 1.0
        }
      ]
    },
    {"channel": "base", "layer": 1, "shapes": []},
    {"channel": "roughness", "layer": 0, "shapes": []}
  ]
}
```

The example abbreviates 18 layer records; the file always has all 18:
`base` layers 0..2, `roughness` 0..2, `metalness` 0..2, `height` 0..2,
`occlusion` 0..2, `emissive` 0..2. `shapes` is in paint order: first is bottom,
last is top. `next_shape_id` is 1 or greater and greater than every stored id.
Ids are unique across all 18 layers and are never reused in a saved document.
Layer names, blends and opacities live only in `doc.json.paint.channels`.

### 2.4 Shape records

Every stored shape has `id`, `kind`, geometry, `fill` and `opacity` (0..=1,
default 1.0). Unknown fields are refused on load and in commands. Geometry uses
UV coordinates: u/x right, v/y down, origin top-left, range 0..=1. SVG uses the
same axes, so no axis flip is needed. Rotation is in radians, clockwise in these
coordinates, in `-π..=π`. A circle and a polygon have no rotation field.

Circle:

```json
{"id": 1, "kind": "circle", "center": [0.5, 0.5], "radius": 0.2,
 "fill": {"type": "solid", "value": 0.35}, "opacity": 1.0}
```

Ellipse and rectangle:

```json
{"id": 2, "kind": "ellipse", "center": [0.4, 0.6], "radii": [0.18, 0.09],
 "rotation": 0.4, "fill": {"type": "solid", "color": "#3366cc"}, "opacity": 1.0}
{"id": 3, "kind": "rect", "center": [0.3, 0.3], "half_size": [0.1, 0.04],
 "rotation": -0.25, "fill": {"type": "solid", "color": "#ffffff"}, "opacity": 1.0}
```

Polygon (3..=64 vertices, one simple contour, no holes; concave is allowed):

```json
{"id": 4, "kind": "polygon",
 "points": [[0.2, 0.2], [0.5, 0.25], [0.45, 0.5], [0.25, 0.45]],
 "fill": {"type": "solid", "color": "#44aa66"}, "opacity": 0.8}
```

The four fill examples are (channel kind selects `color` or `value`):

```json
{"type": "solid", "color": "#e8c547"}
{"type": "solid", "value": 0.25}
{"type": "linear", "from": [0.2, 0.2], "to": [0.8, 0.8],
 "stops": [{"at": 0.0, "color": "#e8c547"}, {"at": 1.0, "color": "#b2452d"}]}
{"type": "radial", "center": [0.5, 0.5], "radius": 0.3,
 "stops": [{"at": 0.0, "value": 0.0}, {"at": 1.0, "value": 1.0}]}
```

`color` channels (`base`, `emissive`) use `color` on every solid or stop.
Scalar channels (`roughness`, `metalness`, `height`, `occlusion`) use `value` on
every solid or stop. Mixing keys or using the wrong key for the channel is
refused. Gradients use 2..=8 stops; `at` is strictly increasing, the first stop
is 0.0 and the last is 1.0. Linear `from` and `to` must differ. Radial `radius`
is > 0.0001 and ≤ 1.0. Only `color` or `value` is stored in a stop; opacity is
always the shape-level `opacity`.

Validation limits:

- All coordinates and values are finite. Shape geometry, centers and gradient
  points stay in 0..=1; a rotated shape's bounds stay in 0..=1. Radius,
  ellipse radii and rect half sizes are > 0.0001.
- Polygon points are 3..=64, have non-zero area and no self-intersection.
  Polygon fill uses the nonzero winding rule.
- Gradients: linear endpoints in 0..=1 and distance ≥ 0.0001; radial center in
  0..=1 and radius > 0.0001 and ≤ 1.0. Stops clamp outside 0..=1.
- At most 4096 shapes per layer and 16384 shapes per document. Adding past a
  limit, or past `u32::MAX` for ids, fails and changes nothing.
- `simp check` validates the vector source against the UV layout and reports
  the paint mode and shape counts; any schema, geometry, duplicate-id or limit
  problem fails the check.

## 3. Rust owners and limits

New Vector types live in `simp_core::paint::vector` (`PaintMode`, `VectorPaint`,
`VectorLayer`, `Shape`, `ShapeInput`, `ShapeKind`, `Fill`, `GradientStop`,
`Value`); JSON names above are authoritative. `Paint` gains the mode and vector
state; `Channel` already has `Occlusion` and `Emissive`, and both Pixel and
Vector use 6 channels (`CHANNEL_COUNT = 6`; `LEGACY_CHANNEL_COUNT = 4` is only
for loading older Pixel files). `DocState` and `DocFile` include the mode.
Save/load is in `simp_core::io`; bake is in `simp_core::bake`. Export loss
logic lives in the new `simp_core::export_loss` module (section 6).

Constants:

```rust
pub const DEFAULT_RESOLUTION: u32 = 1024;      // existing
pub const MIN_RESOLUTION: u32 = 64;            // existing
pub const MAX_RESOLUTION: u32 = 2048;          // existing Pixel and preview cap
pub const VECTOR_TILE_PX: u32 = 1024;          // offline tile size
pub const VECTOR_MAX_BAKE_RESOLUTION: u32 = 8192;
```

## 4. Commands

Every edit runs through `Document::edit_paint` or its mode-aware extension, so
a successful command is one undo step. A refused command leaves the document
and history untouched. A no-op adds no history. Commands join `COMMANDS` and
generated `docs/ai` like every other command. `channel` names are `base`,
`roughness`, `metalness`, `height`, `occlusion`, `emissive`; existing `rough`
and `metal` aliases stay accepted. `layer` is 0..=2, default 0. A shape input
is a section 2.4 record without `id`.

### 4.1 Mode, unwrap, layer and clear

```text
paint.mode
params: {"mode": "pixel" | "vector"}
result: null
```

Sets the mode when the document is Unset or has no paint content. Setting the
same mode is a no-op. Changing mode with empty unwrapped paint keeps the UV
layout and resets the layer stacks to the new mode's defaults. Any pixel or
shape content locks the mode; the command fails with "clear all paint before
changing paint mode". Clearing every layer with `paint.clear` unlocks it again.

```text
paint.unwrap
params: {"resolution": int 64..=2048 = 1024, "mode": "pixel" | "vector" = current or "pixel"}
result: null
```

Unwraps the mesh and replaces the paint content with fresh empty layers for the
mode. If `mode` is omitted, the saved mode is used; if it is also Unset, Pixel
is the default so existing scripts stay valid. If `mode` differs from an
existing non-empty mode, it fails before changing anything. With empty paint it
switches mode. The GUI asks Vector or Pixel on first Paint-tab open and passes
the chosen mode; Cancel leaves the mode Unset and does not enter Paint. This
chooser is built: the Paint-tab click and Paint mode hotkey open the modal when
the mode is Unset and the paint is empty, offering Pixel, Vector and Cancel
(also Escape or backdrop); Cancel leaves the mode Unset and stays out of Paint.
A generator that would add paint uses the current mode or asks when Unset; its
command takes `paint_mode` and fails before generating when Unset and omitted.
`mesh.generate` accepts optional `paint_mode` (`pixel` or `vector`) and checks
it before generating: a bad name fails, a mode change with paint content fails
with "clear all paint before changing paint mode", an empty unwrapped UV layout
keeps its UVs, and an Unset document adopts a requested mode in the same undo
step. Without the paint option, an omitted mode still generates on an Unset
document. Generator paint settings exist for every kind: `mesh.generate`
takes optional `paint` (`true`, `false` or an object with `mode`, `colors`
and `pattern`), and the Generator panel has a Paint colors checkbox with a
Pixel/Vector choice, three labelled colour pickers with recommended defaults
and a pattern dropdown when the kind offers more than one pattern. Enabled
paint needs a mode unless the document already has one; omitted colours and
pattern use the recipe defaults. Paint goes to Base layer 0 of the new faces;
existing faces and paint stay unchanged. Solid keeps one flat colour per face
region. Patterned recipes (stripes, spots, checker, scales, waves and
chevrons) use a shared 3D `PatternFrame` (generated shape coordinates, so
placement does not shift the pattern) to paint smooth shapes across face
edges. Pixel resolves the same 4×4 in-chart subpixel grid as Vector, each
subsample on the face triangle that owns it, including partial-chart border
texels; Vector keeps opaque base polygons and adds editable clipped stripe,
wave and chevron bands, checker cells and 32-sided round-spot and scale
polygons, with atomic shape addition so a shape limit leaves paint unchanged.
Spots use a non-overlapping 3×3×3 grid (radius 0.34 of a cell, centres
0.36..0.64 inside each cell); checker uses a 3×3×3 grid of alternating
primary and secondary cells; scales use an 8×8×8 lattice of overlapping
32-sided discs in the three recipe colours; waves and chevrons fold bands
over a diagonal driver coordinate. With
Paint colors on, the controls fit at 720x480 and in the 390x844 compact sheet:
Auto random seed and Paint colors share a row, the three labelled colour wells
fill one row of equal columns with labels above (the hit box matches the
painted well), Generator rows use 2 px spacing, and the portrait `panel_sheet`
opens taller while Paint colors is on in every mode. Toggling Paint colors
clears the remembered `panel_sheet` and `paint_uv_sheet` sizes so the defaults
apply; in Paint mode `paint_uv_sheet` starts shorter so the viewport and UV
Editor header stay visible.

```text
paint.set
params: {"channel": channel = "base", "layer": 0..=2 = 0,
         "name"?: string 1..=64, "blend"?: "normal"|"multiply"|"add"|"overlay"|"erase",
         "opacity"?: float 0..=1}
result: null
```

Sets layer metadata in either mode. Both Vector and Pixel accept all 6
channels.

```text
paint.clear
params: {"channel"?: channel, "layer": 0..=2 = 0}
result: null
```

With `channel`, clears that layer's shapes (Vector) or pixels (Pixel). Without
`channel`, clears every layer. Layer metadata and UVs stay. Emptying every
layer unlocks mode changes.

### 4.2 Shape commands (Vector only)

```text
paint.shape.add
params: {"channel": channel, "layer": 0..=2,
         "shapes": [shape input, non-empty array]}
result: {"added": [u32, ...]}
```

Appends the shapes in order to the top of that layer, assigning consecutive
ids from `next_shape_id`. The array may hold as many shapes as fit the section
2.4 limits (4096 per layer, 16384 per document). Every shape must validate for
the channel and the limits before any is added; one undo step covers the
batch. A shape brush sends all stamps of one drag as one batch and gets one
undo step, capping the drag at the remaining layer/document capacity first.
No command joins stamps into a line or stroke.

```text
paint.shape.update
params: {"id": u32, "shape": shape input}
result: null
```

Replaces that shape's geometry, fill and opacity. Id, channel, layer and paint
order stay. Unknown id or invalid shape fails and changes nothing.

```text
paint.shape.remove
params: {"id": u32}
result: null
```

Deletes one shape. The Erase tool picks the top shape under the pointer, then
removes it. Ids are not reused.

```text
paint.shape.pick
params: {"uv": [u, v], "channel": channel = "base", "layer": 0..=2 = 0}
result: {"shape": u32 | null, "channel": string, "layer": int}
```

Read-only hit test in one layer. Returns the topmost shape whose geometry
contains the point, ignoring fills and layer opacity; returns null on a miss.
`uv` must be finite in 0..=1. No undo step.

In Pixel mode (or Unset), `paint.shape.*` fails with "paint.shape commands need
Vector paint; unwrap the mesh in Vector mode first". In Vector mode,
`paint.stroke`, `paint.fill` and `paint.mirror` fail with "this command is for
Pixel paint only" (the message names the command) and change nothing.

### 4.3 Tool to command map

- Shape: `paint.shape.add` with one shape.
- Brush: `paint.shape.add` with a batch of separate filled stamps.
- Gradient: `paint.shape.add` with a shape whose fill is linear or radial.
- Select/Edit: `paint.shape.pick`, then `paint.shape.update`.
- Erase: `paint.shape.pick`, then `paint.shape.remove`.
- Pick: `paint.shape.pick`.
- Escape cancels live drags before any command is sent.

### 4.4 Export commands

```text
io.export
params: {"path": string, "format": "glb" | "obj" = "glb",
         "bake_resolution"?: int 64..=8192, "confirm_loss": bool = false}
```

`bake_resolution` applies to Vector paint only and defaults to the document's
preview resolution. Passing it without Vector paint is an error. A value
outside 64..=8192 fails before writing. Without `confirm_loss`, a report with
any lost item fails before writing; with `confirm_loss: true` it writes once.

```text
io.export_impostor
params: {"path": string, "views": string = "8x4", "cell": int 128..=512 = 256,
         "coverage": "hemi" | "full" = "hemi", "shader": "bevy" | "wgsl" = "bevy",
         "confirm_loss": bool = false}
```

No `bake_resolution`: the card uses the current preview resolution (1k default,
2k max). The card does not apply active paint; the shared preflight lists
active paint (`baked_pbr_maps`) as lost. Confirmation works as in `io.export`.

```text
io.export_vector_uvs
params: {"path": string, "confirm_loss": bool = false}
```

Needs an unwrapped Vector document. Pixel, Unset or Vector state without
unwrapped paint fails before touching `path`. With confirmation, writes this
folder:

```
uv.svg                               UV layout, viewBox 0 0 1 1
layers/<channel>/<layer>.svg         one file per non-empty layer
vector.json                          manifest with layer metadata, SVG names and shape records
preview.png                          256x256 baked base-colour preview
```

`uv.svg` draws every triangulated UV face as a filled `#808080` polygon with
`fill-opacity="0.35"` and no stroke. Layer SVGs use the 2.4 coordinates directly
as `x`/`y` (u right, v down) with `viewBox="0 0 1 1"`, solid fills as
`fill="#rrggbb"` or grayscale `rgb(p%, p%, p%)` from the stored `value`, and
linear or radial gradients via `gradientUnits="userSpaceOnUse"`. Ellipse and
rect rotation uses `transform="rotate(degrees center_u center_v)"`. Shape
opacity maps to `fill-opacity`. No stroke or line width is written.

SVG numbers use up to 6 fractional digits with trailing zeros and a trailing
dot removed (`0` stays `0`). Rotation degrees are radians × 180/π with up to 4
fractional digits. Scalar solid fills and scalar gradient stop colours use
`rgb(p%, p%, p%)` where `p` is `value × 100` rounded to 3 fractional digits,
trailing zeros removed; `#rrggbb` colours are lower case. Gradient stop offsets
are the stored 0..=1 `at` using the same number rule. The folder must not exist
or must be empty; a failed export leaves it untouched.

The export manifest `vector.json` is a different schema from the `.simp` source
`vector.json` in section 2.3. It has `"format": "simp-vector-uvs"`,
`"version": 1`, the UV layout, and each channel/layer with its name, blend,
opacity, shape list and `svg` name or null.

## 5. Bake resolution and maps

The vector source has no stored resolution. `paint.unwrap.resolution` and the
`paint` metadata store only the preview size, 64..=2048 (default 1024). Live
GUI Vector drags keep the document unchanged until release commits one
command. The model viewport previews through `Paint::vector_preview_at` at no
more than 256 px; the UV Editor previews through `Paint::preview_rgba` at the
panel resolution. For this PC's RX 550 and level scale, 1k is the default and
2k is the ceiling; 1k costs about 16 MiB of GPU memory for base, ORM and
normal, or 21 MiB with emissive, and 2k costs four times that.

Exports may request any integer `bake_resolution` from 64 to 8192, defaulting
to the preview size. Bakes above 2048 are offline hero bakes outside the
realtime level budget. They do not change the stored preview size and do not
use the live GPU atlas: SIMP rasterizes the vector source and the UV coverage
mask at the bake size in a CPU buffer and encodes PNG directly, one map at a
time (tiled 1024 px bakes for 4k/8k are deferred). The same source at 1k, 2k or
4k differs only in sample density; shape edges, shapes and UV positions stay
the same after downsampling.

Map rules for Vector documents at the chosen bake size:

- `base`: RGBA8 sRGB, alpha 255.
- `normal`: RGBA8 tangent space from Height, +Y up, slope 8.0, 4 px padding.
- GLB: packs occlusion (R), roughness (G), metalness (B) into one ORM PNG
  (occlusion 255 when unpainted) and points both `occlusionTexture` and
  `metallicRoughnessTexture` at it. Base and normal are embedded as PNG. When
  the emissive channel has any shape, embed an sRGB emissive PNG, set
  `emissiveTexture` and set `emissiveFactor` to `[1, 1, 1]`.
- OBJ: writes `map_Kd`, `norm`, `map_Pr`, `map_Pm` as today and `map_Ke` with
  `<stem>_emissive.png` when emissive is used. Emissive is used when the
  emissive channel has at least one shape (the same condition as GLB). OBJ has
  no occlusion map.
- Pixel exports follow the same rules: optional ORM/occlusion in GLB, and
  `map_Ke` with `<stem>_emissive.png` in OBJ when emissive is painted.

## 6. Loss-report API

One preflight in `simp_core::export_loss` decides what is lost for every
target. GUI, CLI, JSON and tests use the same report.

```rust
pub enum ExportTarget { Glb, Obj, ImpostorCard, VectorUvs }

pub struct LossItem {
    pub id: String,    // stable snake_case id
    pub text: String,  // plain words for the user
}

pub struct LossReport {
    pub target: ExportTarget,
    pub items: Vec<LossItem>,
}

impl LossReport {
    pub fn confirm_required(&self) -> bool; // !self.items.is_empty()
    pub fn plain_text(&self) -> String;
        pub fn to_json(&self) -> serde_json::Value;
}

pub struct ExportContent<'a> {
    pub mesh: &'a Mesh,
    pub hair: &'a Hair,
    pub paint: &'a Paint,
    pub rig: &'a Rig,
    pub animation: &'a Animation,
    pub pose: &'a Pose,
}

pub fn preflight(
    target: ExportTarget,
    content: &ExportContent<'_>,
) -> Result<LossReport, String>;

pub fn vector_uvs_available(paint: &Paint) -> Result<(), String>;
```

`simp_tools` adds a wrapper for GUI and command callers:

```rust
pub fn export_loss_report(
    doc: &Document,
    target: ExportTarget,
) -> Result<LossReport, String>;
```

It builds `ExportContent` from the document and applies the same validation as
`preflight`. `preflight` returns `Err` only for an invalid target state:
`VectorUvs` needs an unwrapped Vector document (`"Vector UVs export needs an
unwrapped Vector document"`). Every other target returns a report. Item order
is fixed:
vector items, mesh, baked maps, occlusion, hair, rig, pose, animation. Report JSON:

```json
{
  "target": "glb",
  "confirm_required": true,
  "items": [
    {"id": "vector_layers", "text": "Editable vector layers are lost: the export bakes paint to fixed PNG images."}
  ]
}
```

`target` values are `glb`, `obj`, `impostor_card`, `vector_uvs`. `plain_text()`
returns `"Exporting as <Target> will leave out:"` and one `- <text>` line per
item, with display names `GLB`, `OBJ`, `impostor card`, `Vector UVs`. Lines join
with `\n` and end with no trailing newline. For an empty report it returns
`"Exporting as <Target> leaves nothing out."`; `confirm_required` is false and
nothing blocks. In this section, "Vector document" means unwrapped Vector
paint; a mode-only file has no vector layers to lose.

Exact items, conditions and text:

| Target | Condition | Id | Text |
| --- | --- | --- | --- |
| GLB, OBJ, card | Vector document | `vector_layers` | Editable vector layers are lost: the export bakes paint to fixed PNG images. |
| GLB, OBJ, card | Vector document | `vector_editing` | Vector shape editing is lost: the exported paint cannot be edited as shapes. |
| GLB, OBJ, card | Vector document | `resolution_independence` | Resolution independence is lost: the baked PNG maps have one fixed size. |
| card | non-empty mesh | `mesh` | Mesh geometry is lost: the card is one quad with a baked atlas. |
| vector_uvs | non-empty mesh | `mesh` | Mesh geometry is lost: Vector UVs export writes UV art only. |
| card | paint active | `baked_pbr_maps` | Painted surface detail and separate PBR maps are lost: the card keeps only the flat mesh colour and hair. |
| vector_uvs | unwrapped Vector paint | `baked_pbr_maps` | Baked PBR maps are lost, including the normal map: Vector UVs export writes vector paint and UV art only. |
| OBJ | paint active and occlusion channel painted | `occlusion` | Occlusion is lost: OBJ and MTL cannot carry an occlusion map. |
| card | hair has guides | `hair` | Hair guides are lost: the card keeps only the rendered look. |
| vector_uvs | hair has guides | `hair` | Hair is lost: Vector UVs export writes UV art only. |
| all four | rig has bones | `rig` | Rig and skin weights are lost: this export does not carry a rig. |
| GLB, OBJ, card | pose is not at rest | `pose` | Current pose is lost: the export uses the rest shape. |
| all four | animation has keys | `animation` | Animation clips are lost: this export does not carry animation. |

Baked Pixel paint is the normal GLB/OBJ export result and is not listed as
lost. The current Pixel card bake ignores paint entirely (it uses the flat mesh
colour and hair), so active paint is listed through `baked_pbr_maps`. Existing
exports use the rest mesh: a saved non-rest pose is listed as `pose` for GLB,
OBJ and card; Vector UVs already lists `mesh` and does not add `pose`.
Timeline camera, markers, part visibility and hair animation keys are not
export content and are not listed.

### 6.1 Command reports and confirmation

Commands that need structured data set a report on `Document`. Add the state
methods (the pending report is private, is not part of `DocState` or history,
and is cleared at the start of every run):

```rust
impl Document {
    pub fn set_report(&mut self, report: Value);
    pub fn take_report(&mut self) -> Option<Value>;
}
```

Handlers that report data call `doc.set_report(value)` before returning. Add
the wrapper:

```rust
pub struct CommandError {
    pub message: String,
    pub report: Option<serde_json::Value>,
}

pub fn run_with_report(
    doc: &mut Document,
    id: &str,
    params: &Value,
) -> Result<Value, CommandError>;
```

`run_with_report` clears any old report with `take_report` before running. On
success it returns `take_report().unwrap_or(Value::Null)`; on failure it
returns `take_report()` in `CommandError.report`. Existing `run` calls it and
returns `Result<(), String>`, so old callers do not change. Scripts and JSON
helpers gain these exact signatures:

```rust
pub struct ScriptReport {
    pub index: usize,  // 1-based command index
    pub id: String,
    pub report: Value,
}

pub fn run_json_with_report(doc: &mut Document, call: &Value) -> Result<Value, CommandError>;
pub fn run_script_with_reports(
    doc: &mut Document,
    script: &Value,
) -> Result<Vec<ScriptReport>, CommandError>;
```

Export flow for all three commands:

1. Validate mode and params, then call `preflight`.
2. If `report.confirm_required()` and `confirm_loss != true`, fail with
   `message = report.plain_text()` and
   `report = Some(report.to_json())`. Create, write or delete nothing.
3. Otherwise write once. On success the command report is:

```json
{
  "target": "glb",
  "path": "/tmp/thing.glb",
  "bake_resolution": 1024,
  "files": ["thing.glb"],
  "confirmed_loss": true,
  "lost": [
    {"id": "vector_layers", "text": "Editable vector layers are lost: the export bakes paint to fixed PNG images."}
  ]
}
```

`bake_resolution` is omitted for the card and Vector UVs, and for GLB/OBJ
without active paint. `files` lists the
written files (relative to the folder for card and Vector UVs, file names for
GLB/OBJ) in `uv.svg`, layer-SVG order, `vector.json`, `preview.png` order for
Vector UVs. `confirmed_loss` is true only when confirmation was required and
given. `lost` is the preflight item list, empty when nothing was lost.

CLI:

- Add `--json` to `simp cmd`. Success prints
  `{"ok": true, "command": "<id>", "report": <value or null>}`. Failure prints
  `{"ok": false, "command": "<id>", "error": "<message>", "report": <value or null>}`
  and exits 1. Without `--json`, behavior stays as today, with the error text
  listing the lost items.
- `simp run --json` adds `"reports": [{"index": n, "id": "<id>", "report": ...}]`
  for commands that set a report, where `n` is the 1-based command index in the
  script. On failure it prints
  `{"ok": false, "error": "...", "report": ...}` and exits 1.
- Reporting shape commands return `paint.shape.add` as `{"added": [...]}` and
  `paint.shape.pick` as `{"shape": ..., "channel": ..., "layer": ...}`.

GUI flow: the Export dialog has a Vector paint choice with `Baked UVs`
(default) and `Keep Poly Shapes`. Baked UVs keeps Export GLB, Export OBJ and
Export card enabled with baked PNG maps and disables Export Vector UVs with a
hint. Keep Poly Shapes requires unwrapped Vector paint (disabled with a hint
otherwise), disables Export GLB, Export OBJ and Export card with hints, and
enables Export Vector UVs for the editable SVG polygon folder. The choice is remembered when the dialog is
reopened. After the destination is picked, call the preflight. If there are
items, show the format and every item with `Cancel` (default; Escape and
backdrop cancel) and `Export anyway`. Only `Export anyway` runs the command with
`confirm_loss: true`; Cancel leaves the destination untouched. Disabled Vector
UVs export uses a hint. After a confirmed export, the status line names the
written path and the lost item texts. All controls use `hover_hint` and fit
1280×800, 720×480 and 390×844: the dialog narrows to the window, shrinks the
previews and stacks the worst-angle check below them when space is narrow, and
scrolls vertically if the window is too short.

## 7. Acceptance criteria

Status (2026-12-25): items 1–5 are built and covered by tests. Item 6 covers
round trip, refusal rules, shapes/pick/update/remove, rotation bounds, layer
and document limits, id overflow, bake size/range/Pixel refusal, SVG output,
shape/fill/source validation, gradient interpolation and gradient/blend/
coverage/bleed pixel values; 4k/8k tiled bakes and full downsample checks are
not covered yet. The live GUI Vector tools and UV preview are built and
covered by headless egui tests: the first-open Pixel/Vector chooser (Cancel
leaves mode Unset), Shape/Brush/Gradient/Select/Erase/Pick commands, live drag
previews on the UV Editor and model viewport with Escape cancellation, shelf
shape/size/opacity controls, rail shortcuts, Clear layer/all, UV preview
channel and shape-edit refresh, and Brush/Select drags that stay on UV islands.
A live desktop Xvfb check at 1280x800 with the GL backend covered the first-open
chooser (Escape and backdrop cancel keep mode Unset), Auto unwrap, all six
tools on the model and UV Editor, live previews in both views, Escape restore,
channel/layer switches and undo. It found and fixed a stale UV selection
outline during live Select moves and after layer switches (selection now clears
when the layer changes). The GUI Vector UVs export button is covered by a
headless egui test for its disabled hint, folder picker and shared loss
warning, and the Export dialog's Baked UVs / Keep Poly Shapes choice is covered
by headless egui tests (default and disabled hints, exclusive button states,
Keep Poly Shapes export writing layer SVGs without baked maps, Baked UVs
restoring GLB export with embedded PNGs and disabling Vector UVs) and a
compact fit test at 720×480 and 390×844 (including non-overlapping action
buttons and the short-window scroll fallback). A live desktop Xvfb check at
1280x800, 720x480 and 390x844 with the GL backend covered the Export dialog for
both Vector paint choices; it found and fixed clipping (the fixed 580 px width
overflowed 390×844 and the tall dialog overflowed 720×480). The dialog now
sizes to the window, shrinks the previews, stacks the worst-angle check below
them at narrow widths, and scrolls vertically if the window is still too
short. Generator `paint_mode` validation is
covered by `simp-tools` tests. Compact and browser visual checks from item 2
remain deferred; item 7 (RX 550 and Bevy level checks) is deferred.

1. One shared preflight produces the exact table items and order for GUI, CLI
   and JSON. Tests cover the target × content matrix, including empty reports.
2. GUI warning appears after destination pick and before any file or folder
   change; Cancel (default, Escape, backdrop) leaves the destination untouched;
   only `Export anyway` writes; hints exist; fits 720×480 and 390×844.
3. Vector-document GLB, OBJ and card exports warn about vector layers, vector
   editing and resolution independence. OBJ adds occlusion; card uses the
   card rows. Pixel GLB/OBJ exports keep current files and need no confirmation
   unless they lose a present rig, pose or animation; Pixel card exports follow
   the card rows (mesh, active paint, hair, rig, pose, animation).
4. Vector UVs export is disabled with a hint in Pixel and Unset modes; the
   command refuses and writes nothing in Pixel, Unset or Vector state without
   unwrapped paint. Output files and SVG viewBox 0 0 1 1 contents match
   section 4.4.
5. Headless export commands with lost items fail without `confirm_loss`,
   create nothing, and return the LossReport JSON through `run_with_report` and
   `simp cmd --json`; with `confirm_loss: true` they write once and return the
   receipt JSON and status. No-loss exports need no confirmation.
6. Tests cover `doc.json`/`meta.json`/source `vector.json` round trip, both
   `vector.json` schemas, version/texture-field rejection, legacy Pixel load,
   mode-only plain save, bad shapes, unknown fields, limits, mode lock and
   unlock after clear, batch add atomicity and one undo step, update, remove,
   pick, pixel-only command refusal, bake range 64..=8192 and non-Vector
   rejection, crisp 1k/2k/4k re-bakes (downsampled coverage agrees, 4k edges
   stay sharp, shape and UV positions match), shape/fill/source validation,
   gradient/blend/coverage/bleed pixel values, SVG numeric formatting, PBR
   map contents, and generator `paint_mode` validation (bad names, locked
   mode, Unset adoption, empty unwrap switch and omitted mode), plus generator
   paint recipes (all kinds have three labelled colours and valid patterns),
   Pixel and Vector painting on new faces, append preservation, bad option
   rejection, a headless egui test for the paint controls and fit checks at
   720x480 and in the 390x844 compact sheet covering Paint colors toggles in
   Model and Paint modes, the compact Paint mode viewport and UV Editor header,
   and all 77 kinds' colour labels and wells at both sizes.
7. On this PC's RX 550 (2 GB VRAM), edits on a 1k vector layer hold the 60 fps
   viewport target. A Bevy/Scrub test level with 24 instances of 1k
   vector-painted assets reusing 4 baked materials holds 60 fps at 1280×720 and
   uses under 128 MiB of texture memory. Exports are deterministic for the same
   source and size. Offline 4k/8k bakes use tiled CPU work and allocate no
   larger live GPU atlas.
