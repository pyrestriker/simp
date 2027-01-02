# SIMP — Backlog

Ideas that are **not** in v1. Each one has a reason and a rough cost.

Rule: a new idea lands here first, with one line that says why it waits. v1
scope is the must-have table in `PLAN.md` §2.1. It does not grow by accident.

Costs are working days for one developer with an AI agent. None of these are
scheduled.

---

## Modeling

| Item | Cost | Why it waits |
| --- | --- | --- |
| Non-planar drawn loops on a curved surface | 2 d | v1 draws a flat loop that may cross several faces (PLAN D22). A loop that wraps over a curved surface has no single plane, so each point needs its own projection and the result can miss a face. |
| Follow-me sweep (pull a profile along a path) | 2 d | Push/pull and draw cover most speed modelling. A sweep needs a path tool and corner handling. |
| Tape measure and guide lines | 1.5 d | Inference covers the common snaps. Guides are for people who work from a drawing. |
| Groups and components | 4 d | One object at a time in v1. Groups need a scene tree and instancing. |
| Push/pull several faces with separate distances | 1 d | A region extrude covers the shared-distance case. |
| Torus, UV sphere | 0.5 d | Five primitives cover low-poly work. A torus can be built from a cylinder by hand. |
| Booleans (CSG) | 3 d | Makes messy topology. The opposite of clean low-poly. |
| Align / distribute, equal-length and parallel guides | 1 d | Inference snap (endpoint, midpoint, on-edge, on-face, axis) covers v1. These need a guide system and a second point to measure from. |
| Manual UV editor (seams, island move) | 3 d | Auto unwrap is enough for a first paint pass. Add this when paint users ask for it. |
| Multi-object scenes | 2 d | One object at a time keeps the UI and the manual short. |
| Modifier stack | 4 d | Tessellate and bevel are applied, not stacked. Fine for v1. |
| Symmetry modelling (mirror with live weld) | 1 d | Mirror exists as an applied op. |

## Sculpting

| Item | Cost | Why it waits |
| --- | --- | --- |
| Separate Inflate brush | 0.5 d | Draw with `Ctrl` does the same job. Six brushes is the promise. |
| Alpha stamps and clay strips | 1 d | Needs a brush image system. Nice after paint layers are stable. |
| Sculpt inside a drawn loop | 1.5 d | v1 sculpts the area under the brush, plus the selection. A drawn patch needs the draw tools to survive as a live region, not one op. |

| Dynamic remesh | 6 d | Breaks the fixed-topology rule. Tessellate first, then sculpt. |

## Painting

| Item | Cost | Why it waits |
| --- | --- | --- |
| 4k textures | 1 d | The test GPU has 2 GB of VRAM. 2k is enough for low-poly. |
| Smudge, blur, adjustment layers | 3 d | Layers and blend modes come first. |
| Hand-painted normal maps | 2 d | Height is painted and baked. Painting vectors by hand is a niche skill. |
| Layer masks and groups | 2 d | Three flat layers cover v1. |
| Material presets | 1 d | Needs a preset library and a UI for it. |

## Rigging and animation

Bones, auto-bone, basic auto animations, the timeline and GLB skin/clip export
are in v1 as milestone M5b (PLAN.md §13). These items are left out.

| Item | Cost | Why it waits |
| --- | --- | --- |
| Shape keys (morph targets) | 4 d | Bones and weights cover body motion in v1. Face shapes need their own per-vertex delta system and UI. |
| IK constraints | 3 d | Keyframed forward motion covers the presets. IK adds a solver and handles. |
| Retargeting between skeletons | 3 d | Presets map to named main bones. A different skeleton needs a bone mapping UI. |
| NLA layers and clip blending | 4 d | One clip plays at a time in v1; blending needs a layer stack. |

## Hair and fur

Hair guides, Grow/Comb/Clump/Trim, undo, `.simp`, GLB/OBJ/card export and
`simp check` totals are built (PLAN.md §28). These limits stay out of v1.

| Item | Cost | Why it waits |
| --- | --- | --- |
| Strand simulation, wind, collision, secondary motion | 3 d+ | Groomed guides are static; simulation adds a solver and depends on rig and cloth work. |
| Alpha cards and hair textures | 2 d+ | Ribbon strips cover low-poly silhouettes; textures need UV and paint work. |
| Child strands between guides | 1.5 d+ | One guide is one ribbon in v1; interpolation adds a second layer and more export counts. |
| Multiple hair layers per object | 2 d+ | One layer keeps the UI, save format and command set small. |
| Re-bind hair roots to mesh edits | 2 d+ | Partial edits leave hair fixed; rebinding needs a projection cache and undo updates. |

## Export

| Item | Cost | Why it waits |
| --- | --- | --- |
| STL | 0.5 d | For 3D printing, not for games. |
| OBJ import | 1 d | GLB covers import, and Bevy reads GLB directly. |
| three.js card module | 1 d | Bevy is the target engine. |
| Unity HLSL, Unreal notes | 3 d | Different engines, untested by us. |
| Card shadow proxy | 1 d | A hand-placed box works now. |
| Animation-aware cards | 5 d+ | A card has one shape. Out of scope. |
| Vector UVs | built core and GUI; remaining deferred | Shapes-only core, save/load, bakes, commands, validation and gradient/blend pixel tests, Vector UVs export, shared loss preflight, the export button hint/folder picker/warning route, the Export dialog Baked UVs / Keep Poly Shapes choice, the first-open Pixel/Vector chooser and live GUI Vector tools/UV preview are built, generator paint options are built (three labelled colours with defaults, applicable patterns, Pixel/Vector paint on new faces and Generator panel controls), a live desktop Xvfb GUI check of the Vector tools, chooser, UV preview and model live preview passed, and a live Xvfb check of the Export dialog for both Vector paint choices at 1280×800, 720×480 and 390×844 passed after fixing clipping. Other compact/browser visual checks, tiled 4k/8k bakes and RX 550/Bevy checks are deferred. See `VECTOR_UVS_SPEC.md`. |

### Vector UVs — implementation status (shapes-only core and live GUI built)

**Full contract:** [VECTOR_UVS_SPEC.md](VECTOR_UVS_SPEC.md) — `.simp` schema,
shape/gradient records, `paint.*` and export commands, 64..=8192 bake limits,
loss-report API and acceptance criteria.

**Built (2026-12-25).** Shapes-only flat paint: closed filled shapes and
linear/radial gradients stored as resolution-free vector source in `.simp`,
6 channels × 3 layers, Pixel/Vector exclusive mode with lock/unlock, shape and
mode commands, 64..=8192 Vector bakes for GLB/OBJ (the card does not apply
paint), Vector UVs SVG folder export, shared loss preflight, the GUI Vector
UVs export button, and tests for validation, gradient/blend/coverage/bleed
pixels and the headless export-button hint/picker/warning route. The live GUI
Vector pass adds the first-open Pixel/Vector chooser (Cancel keeps mode Unset
and stays out of Paint), Shape/Brush/Gradient/Select/Erase/Pick tools on the
UV Editor and model viewport, Vector shelf controls (shape kind, size,
aspect/rotation, sides, opacity, gradient kind/end, layer, height view, Auto
unwrap, Clear layer/all), rail shortcuts, live previews during drags (model
viewport through `Paint::vector_preview_at` at ≤256 px, UV Editor through
`Paint::preview_rgba` at panel resolution) with Escape cancellation, and a UV
preview cache keyed by mode, layer channel and Vector source fingerprint; nine
headless egui tests and a channel-hash unit test cover them. Generator
`paint_mode` command support validates optional `pixel`/`vector` on
`mesh.generate` before generating (bad names, content mode locks, empty
unwrapped UV preservation, Unset adoption in one undo step, omitted mode
without paint) with a command test and a helper unit test. Every generator now
has a paint recipe with three labelled colours (recommended defaults) and
patterns; `mesh.generate` takes optional `paint` (`true`, `false` or modes,
colours and pattern), applies Base colours to the new faces in Pixel or Vector
mode, keeps old paint on append, rejects bad options before generating, and
the Generator panel offers Paint colors, Pixel/Vector, labelled colour pickers
and pattern selection. Core recipe tests, command tests and a headless egui
test cover that path. A
live desktop Xvfb (1280x800, GL) check covered the chooser (Escape and backdrop
cancel), Auto unwrap, all six Vector tools on the model and UV Editor, live
previews in both views, Escape restore, channel/layer switches and undo; it
fixed a stale selection outline during live Select moves and on layer switches.

**Remaining (deferred).** Compact and browser visual checks, tiled 4k/8k
bakes, and RX 550 perf/Bevy level checks.

## AI package

MCP is deprecated but still supported in favor of the SIMP (Simple Integrated
Modeling Program) agent plugin in `plugins/simp/` (portable Agent Plugins 1.0
package; see `plugins/simp/README.md`). Current CLI, docs and dispatch status
is in `PLAN.md` §12–§13. The legacy MCP stdio transport is built and stays
supported for legacy clients.

| Item | Cost | Why it waits |
| --- | --- | --- |
| UI automation for agents | 2 d | The CLI, MCP (deprecated but supported) and the SIMP agent plugin cover everything without the window. |
| More recipes | 0.5 d each | Each recipe must be tested in CI. Add them as people ask. |
| Prompt pack for image models | 1 d | Not needed to build models. |

## Platform and project

| Item | Cost | Why it waits |
| --- | --- | --- |
| Windows and macOS builds | 3 d | A Windows x86_64 EXE builds from Linux and is tested under Wine (2026-12-29, PLAN §50); physical Windows testing, installers, code signing and macOS wait. |
| Windows and macOS CI | 2 d | Follows the builds; the Windows EXE is currently built locally with `packaging/build-windows.sh`. |
| Flatpak | 1 d | `.deb` and AppImage cover Debian and most distros. |
| Plugin API or scripting language | 8 d+ | JSON commands are the extension point for v1. The SIMP agent plugin ships in `plugins/simp/`, but there is no third-party plugin API or scripting language. |
| Cloud sync, collaboration | — | Not a product goal. |

---

## How an item comes back

1. A user asks for it, or v1 testing shows a gap that blocks real work.
2. Add it to the must-have table only by removing something else. The total
   for v1 scope is 83 days.
3. Write the acceptance test before the code.
