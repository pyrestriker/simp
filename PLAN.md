# SIMP — Simple Integrated Modeling Program

Production schematic. **Native Rust + wgpu desktop application.**
Name: **SIMP**, Simple Integrated Modeling Program. Binary `simp`, crates
`simp-*`, model files `.simp`. It models, sculpts, paints, rigs and animates
low-poly meshes.
Every decision is settled and marked ✅. No open choices are left. A ⚠️ inside a
section marks a technical caveat, not an open decision.

---

## 1. Product statement

A desktop tool to make low-poly 3D models by hand. Five work modes in one window:

| Mode | Purpose | Tools |
| --- | --- | --- |
| **Model** | Exact shape control, SketchUp style | 5 primitives, push/pull, draw on a face (line, rectangle, circle, arc, Bezier curve), then push it out, bevel its edge or cut along it; inset, bevel, loop cut, delete/merge, mirror; inference snap (endpoint, midpoint, edge, face, axis) plus grid snap |
| **Sculpt** | Shape the surface by hand | 6 brushes on a fixed mesh (Blender's set, Wings3D's no-remesh rule), falloff curves, pressure, symmetry, mask, brush over a selection |
| **Paint** | Color and surface detail | UV layers, 6 channels (base, roughness, metalness, height, occlusion, emissive), brush, fill, eraser, blend modes |
| **Animate** | Bones and basic motion | auto-bone, weight paint, pose, preset clips (idle, walk, run, talk, wave), keyframes and timeline, playback |
| **Hair** | Low-poly hair and fur strands | grow guides on selected faces, comb, clump and trim, double-sided ribbon strands |

One shading step, **edge smoothing**, has four parts (all in v1): soft normals by
angle, a smooth brush and smooth op, a bevel tool, and Catmull-Clark subdivision.

Rigging is in v1: a bone tree with skin weights, **auto-bone** to fit a simple
skeleton, and **basic auto animations** (idle, walk, run, talk, wave). Each clip
can be edited on a timeline and plays in the viewport.

Hair and fur are in v1: grow low-poly guide strands on selected faces, groom
them with comb, clump and trim brushes, and export them as double-sided
triangle ribbons with the model.

Export: **GLB** (mesh and hair now; skin and animation clips when rigs exist)
and **OBJ** + MTL (mesh and hair), plus an **imposter card** — a shader and a
small atlas that draw the model from every angle with 2 triangles, for when it
sits far from the camera. The card shader, **Bevy 0.20** example and
`simp check --card` are built (§13). All exports run the
shared loss preflight: lost features are listed first and need
`confirm_loss: true` before anything is written (`VECTOR_UVS_SPEC.md` §6).

### Goals

1. 60 fps on a weak GPU. Target: 30k triangles, one 1k texture set, on the
   Radeon RX 550 in this machine.
2. Offline. No account, no server, no network at run time.
3. Every action also runs from outside the GUI: a CLI for scripts, the
   portable SIMP (Simple Integrated Modeling Program) agent plugin in
   `plugins/simp/`, and an MCP dispatch layer for chat agents (deprecated but
   still supported). The same code path drives every interface.
4. The app carries its own AI manual. The manual and the JSON tool schemas are
   **generated from the command registry**, so they cannot go out of date.

### Non-goals (v1)

- No high-poly sculpting, no dynamic remesh.
- No booleans. No scene layout of many objects. No shape keys, IK,
  retargeting or clip blending.
- No photoreal rendering. Studio light + matcap preview only.
- No cloud sync, no plugin API beyond the portable SIMP agent plugin, no
  scripting language of our own (JSON command scripts only).

---

## 2. Decisions

| ID | Decision | Value |
| --- | --- | --- |
| D1 | Platform | ✅ Native desktop, Rust + wgpu. **Linux only in v1** (Debian 13). Windows and macOS are backlog |
| D2 | Edge smoothing | ✅ Soft normals by angle + smooth brush/op + bevel + Catmull-Clark |
| D3 | AI control | ✅ Manual + JSON schema + CLI + portable SIMP agent plugin + MCP server; MCP deprecated but supported in favor of the SIMP plugin |
| D4 | Painting | ✅ Auto unwrap only in v1, 3 layers, base/rough/metal/height, 1k default, 2k max |
| D5 | Sculpting | ✅ Fixed topology. Blender's brushes and stroke, Wings3D's restraint (D21) |
| D6 | Modeling | ✅ **SketchUp style:** 5 primitives, push/pull, draw on a face and cut along a drawn line, 6 edit ops, inference snap (D20, D22). Booleans, follow-me, draw across faces, align and the manual UV editor are backlog |
| D7 | This turn | ✅ Plan only. No code yet |
| D8 | UI toolkit | ✅ egui/eframe 0.38 with the wgpu renderer. One window, no extra build system |
| D9 | Mesh limit | ✅ 30k triangles per object as the target, 100k as a hard cap shown in the UI |
| D10 | Audience | ✅ Game-jam and indie asset makers, plus AI agents driving the CLI. One object at a time in v1 |
| D11 | Name | ✅ SIMP. Binary `simp`, crates `simp-*`, file extension `.simp` |
| D12 | Interface | ✅ Layout A: mode tabs, left tool rail, one bottom shelf, hidden right panel on `N`, `Space` radial brush picker, `Ctrl+K` command bar |
| D13 | Tessellation | ✅ Whole object or selection, levels 0–3, manual only |
| D14 | Fine detail | ✅ Paint a height channel; bake to a normal map on export. No hand-painted normal maps in v1 |
| D15 | Imposter card | ✅ Export a shader-driven card: baked views, normal and depth, descriptor JSON, and the shader itself for the target engine. 2 triangles, relit by the scene |
| D16 | Target engine | ✅ **Bevy 0.20**. The card ships a `.wesl` shader and an example crate. Bevy runs wgpu 30, the same as egui |
| D17 | v1 scope | ✅ The must-have table in §2.1. Everything else goes to `BACKLOG.md` |
| D18 | Units | ✅ **Metres, Y up.** 1 unit = 1 m, the same as glTF and Bevy, so export needs no conversion |
| D19 | License | ✅ **MIT only.** One short permissive file, compatible with every dependency |
| D20 | Modelling style | ✅ **SketchUp-like.** Push/pull is the main tool: pick a face or draw a shape on a face, then pull it out or push it in. A typed distance wins over dragging, so a shape is exact when it needs to be |
| D21 | Sculpt style | ✅ **Wings3D + Blender, minimal set.** Blender's six brushes, falloff and mask, with Wings3D's habit of never changing the polygon count: a brush works on the mesh the object already has, and a selection acts like a soft selection |
| D22 | Draw tools | ✅ In v1, SketchUp style. A drawn loop is planar and may cross face edges: every face it touches is split, so a shape drawn across a corner still pushes and pulls as one region. A loop that does not lie in one plane is backlog |
| D23 | Bones and animation | ✅ In v1, as a fourth mode **Animate**: bone tree, skin weights, auto-bone, basic auto animations (idle, walk, run, talk, wave), timeline with keyframes and playback, GLB skin and clips. Shape keys, IK, retargeting and clip blending are backlog |
| D24 | Hair and fur | ✅ In v1, as a fifth mode **Hair**: one editable hair layer per object, guide strands as double-sided tapered ribbons, seeded Grow plus Comb, Clump and Trim brushes, GLB/OBJ/card export with root skin weights. No simulation, alpha cards or hair textures |

### 2.1 Must-have for v1

v1 is a small low-poly tool. This table is the line. Anything to the right of a
row goes to `BACKLOG.md` and waits.

| Area | Must-have in v1 | Backlog |
| --- | --- | --- |
| Model | 6 primitives (cube, plane, cylinder, cone, icosphere, quad sphere); **push/pull**; **draw a line, rectangle, circle, arc or Bezier curve on a face or across several faces**, then push/pull it, bevel its edge or cut along it; inset, bevel, loop cut, delete/merge, mirror; move/rotate/scale; **inference snap** (endpoint, midpoint, on-edge, on-face, axis lock) plus grid snap; click, box, loop, ring, grow/shrink and linked selection | Torus, UV sphere, booleans, align/distribute, non-planar drawn loops, follow-me sweep, guides and tape measure, groups, manual UV editor, modifier stack |
| Smooth | Soft normals, Taubin smooth, bevel, Catmull-Clark levels 0–3 | More subdivision schemes |
| Sculpt | 6 brushes (Draw, Grab, Smooth, Flatten, Pinch, Crease), 5 falloff curves, pressure, X/Y/Z symmetry, mask, brush over a selection | Separate inflate brush, clay strips, alpha stamps, dynamic remesh |
| Paint | Auto unwrap, 3 layers, base/rough/metal/height, brush/fill/erase, 1k default, 2k max, bump shading | Manual seams, 4k, smudge/blur, adjustment layers, hand-painted normal maps |
| Hair | Guide strands (one per ribbon), Grow/Comb/Clump/Trim, X/Y/Z symmetry, falloff, undo, `.simp` storage, GLB/OBJ/card export, `simp check` counts | Strand simulation, secondary motion, alpha cards, hair textures, child strands, multiple layers |
| Animate | Bone tree, skin weights (up to 4 per vertex, normalized), weight paint, auto-bone, basic auto animations (idle, walk, run, talk, wave), timeline with keyframes, pose mode and playback, GLB skin and animation clips | Shape keys, IK constraints, retargeting, NLA layers and clip blending, animation-aware cards |
| Export | GLB in metres (with skin and clips), OBJ, imposter card with a Bevy 0.20 example and plain WGSL | STL, OBJ import, three.js, Unity, Unreal |
| AI package | Manual, `TOOLS.json`, CLI, recipes, `check`, `shot`, skill file, portable SIMP agent plugin in `plugins/simp/`, MCP server (deprecated but supported) | UI automation, more recipes; the SIMP plugin is supported as the preferred interface; Codex, Cursor and Grok Build read its portable root manifest |
| Platform | Linux (Debian 13) | Windows, macOS, Flatpak |
| Scene | One object at a time in the UI | Multi-object layout |

The milestone estimates assume the left column only. The total for this scope
is **83 working days**.

---

## 3. Stack (versions checked 2026-12-14)

| Need | Crate / tool | Version | Note |
| --- | --- | --- | --- |
| Toolchain | rustup + Rust stable | **1.95+** | Installed at M0: rustup with stable **1.100.1**. The 1.85.1 in /usr stays but loses on PATH |
| GPU API | `wgpu` | **30.0.2** | Use 30, not 31. egui-wgpu 0.38 pins `wgpu ^30`, and both must share one `Device` |
| GUI | `egui`, `eframe`, `egui-wgpu` | **0.38.0** | wgpu renderer feature; `egui_extras` for tables |
| Windowing | `winit` | **0.30.13** | Pulled by eframe |
| Math | `glam` | latest 0.x | Vec3, Mat4, Quat |
| Serialize | `serde`, `serde_json` | 1.x | Document, commands, scripts |
| JSON Schema | `schemars` | 1.x | Generates TOOLS.json from Rust types |
| CLI | `clap` | 4.x | Subcommands in the `simp` binary + `--json` |
| MCP | `rmcp` | **3.13.0** | `server`, `macros`, `transport-io` features |
| Async for MCP | `tokio` | 1.x | rmcp needs it; GUI stays sync |
| Raycast | `parry3d` | latest 0.x | Ray vs mesh, BVH queries. Or own BVH if parry is heavy |
| UV unwrap | `xatlas-rs-v2` | **0.1.4** | Verified by S1: builds, unwraps a cube into 6 charts, returns UVs in **texel units**, so divide by the atlas size before use |
| Mesh structure | **own half-edge** | — | S0 rejected `smesh` 0.2.7: it does not compile without its Bevy 0.17 adapter, and it has no bevel, inset, loop cut or merge. Our cube welds to a closed manifold: 8 points, 18 edges, 12 triangles |
| Image I/O | `png`, `image` | latest | Texture layers, screenshots |
| Container | `zip` | latest | `.simp` file |
| glTF | `gltf` | 1.x | GLB export. Import reads the container itself (`simp_core::io::glb`): positions and triangle indices only, no crate, no node transforms |
| Parallel | `rayon` | 1.x | Smooth, subdivision, mesh validation |
| Logging | `tracing`, `tracing-subscriber` | 0.1 / 0.3 | `RUST_LOG` |
| Test | `cargo test`, `criterion`, `proptest`, `cargo-fuzz` | — | Core only; UI gets `egui_kittest` if needed |

Pin `wgpu = "30"` in the workspace and let egui-wgpu resolve. Do not add wgpu 31
yet: a second wgpu major in the tree means two `Device` types and egui cannot
draw our viewport.

**Bevy 0.20.1** is an export target, not a build dependency. It uses wgpu 30 and
glam 0.34, so the card example and SIMP speak the same GPU generation. Bevy 0.20
moved its shaders to WESL and dropped GLSL; plain WGSL without preprocessor
directives still loads.

---

## 4. Workspace layout

```
simp/
  Cargo.toml                 workspace, edition 2024, rust-version = "1.95"
  crates/
    simp-core/               no GPU, no window. Pure logic + tests
      mesh/                  half-edge structure, primitives, ops, validate
      sculpt/                brushes, falloff, stroke spacing, symmetry, mask
      smooth/                normals, Taubin smoothing, Catmull-Clark
      paint/                 layer stacks, CPU reference implementation
      uv/                    seams, unwrap (xatlas), packing, editor model
      rig/                   skeleton, skin weights, auto-bone, clips, presets
      hair/                  guide strands, ribbon build, scatter, groom strokes
      scene/                 document, objects, selection, undo
      io/                    .simp read/write, GLB/OBJ, PNG packing
      cmd/                   THE command registry (see §7)
    simp-render/             wgpu device, passes, viewport texture, GPU paint
    simp-tools/              run / check / shot / docs logic. No egui, no window
    simp-app/                egui panels, input, gizmo, clap (bin: simp)
    simp-mcp/                MCP server over stdio (bin: simp-mcp)
  docs/ai/                   generated MANUAL.md + TOOLS.json, hand-written RECIPES/
  assets/                    matcap, brush textures, default font
```

Dependency rule: `simp-core` depends on nothing from the other crates.
`simp-render` depends on core. `simp-tools` depends on core and render, never on
egui. `simp-mcp` depends on core and tools only, so it runs on a machine with no
display.

**One binary.** `simp` with no argument opens the window. `simp run`, `simp
check`, `simp shot` and `simp docs` do the headless work in the same binary and
never create a window. One program serves both people and agents.

---

## 5. Architecture

### 5.1 Window and viewport

One window. egui draws panels; the 3D view is an offscreen `wgpu` texture that
egui paints as an image each frame. This keeps one `Device`, one `Queue`, and
lets the same render function write to a file for `simp shot`.

```
input (egui + winit)
   -> tools: camera orbit / select / gizmo / brush / paint
   -> tools::run(cmd)              <-- only way to change the document
   -> Doc (simp-core)
   -> edit: mesh buffers -> GPU (dirty ranges, not full uploads)
   -> render passes: grid, mesh, wire, normals overlay, brush cursor
   -> viewport texture -> egui image
```

### 5.2 Picking

- Raycast on the CPU with a BVH (`parry3d`). Rebuild the BVH only when geometry
  changes; keep it behind a dirty flag. A 30k-tri BVH build is about 5 ms, so it
  is fine as a one-off, not per stroke.
- Vertices, edges and faces are picked by screen-space distance to the closest
  element inside the hit triangle. Query the BVH, then look at the hit face's
  neighbors. This is cheap and exact enough for low-poly.
- Drawing on a surface: the ray hit gives a point and a face normal. The drawing
  plane is that face's plane, or the ground plane on empty space, so the loop is
  always flat. Each point is tested against the inference targets first, then
  projected onto the plane. The loop is drawn as an overlay and only becomes
  geometry when the tool closes it. A flat loop may cross face edges: the split
  runs per face, and the new points on a shared edge are welded, so the loop
  stays one closed shape.

### 5.3 GPU work

| Pass | Purpose |
| --- | --- |
| `mesh_view` | PBR-lite shading, optional matcap, flat or smooth normals |
| `overlay` | Wireframe, sharp edges, selection, symmetry plane, brush ring, bones |
| `paint_dab` | Paint dabs into the active layer texture (see §10) |
| `offscreen_shot` | Same passes into a texture, then PNG (for `simp shot`) |
| `hair_view` | Draw double-sided hair ribbons with flipped back-face normals (§28) |
| `card_bake` | Bake one imposter cell per view direction into the card atlas (§11.1) |
| `card_draw` | Draw an exported card with the same shader the target engine gets, for preview and for the diff check |

Vertex data: interleaved position/normal/uv/color in one buffer per object, plus
an index buffer. On edit, upload only the changed byte range. Hair ribbons use
one extra double-sided triangle buffer built from guides (§28); it uploads
again when hair, pose or colour changes.

### 5.4 Undo

Command pattern, in `simp-core`. Every command returns an `UndoRecord`. Two kinds:

- **Mesh delta**: changed vertex positions, plus added/removed faces as index
  lists. Used by brushes, transforms, extrude, bevel.
- **Snapshot**: full object copy. Used by subdivision, unwrap and merge, where a
  delta costs more than a copy.

Cap: 100 steps or 300 MB, whichever comes first. Strokes group into one step.

### 5.5 Headless first

`simp` with a subcommand never opens a window. It loads a `.simp`, runs
commands, saves, and can render a PNG with `wgpu` on the local GPU. This is what
makes the AI loop work: the agent reads the PNG it produced.

### 5.6 Interface layout (decided, D12)

Layout A: five mode tabs, one panel visible at a time.

```
TOP     SIMP   chair.simp    [Model] [Sculpt] [Paint] [Animate] [Hair]  iso
----------------------------------------------------------------------
LEFT    push/pull  draw  move  cut  mirror  uv    6 icons, current mode only
CENTER  3D view . . . fills all remaining space . . .
BOTTOM  radius ==---   power ===--   [Draw][Pinch][Flat][Smooth]
RIGHT   hidden. Press N for the Object panel.
```

Rules that keep it calm:

- Never more than one property panel visible. The right panel holds transform,
  tessellation level, material and layers, and starts closed.
- The bottom shelf uses wrapped rows with no scrolling: one row when it fits,
  more rows down to the 720 px minimum width, and a panel at least 40 px tall
  that grows to fit its content. Its content follows the mode: line, rectangle,
  circle, arc and Bezier curve next to the primitives and edit ops in Model, 6 brushes in
  Sculpt, color and channel row in Paint, bone, pose and clip controls in
  Animate, and comb, clump, trim and brush controls in Hair.
- First run: empty viewport, four buttons in the middle (Cube, Sphere, Cylinder,
  Import) and one tip line. The tip goes when a primitive exists.
- `Space` at the cursor opens a radial picker with the 6 brushes.
- `Ctrl+K` opens a command bar. It prints the command id it will run, so a person
  sees exactly what an agent would send.
- Export is one dialog from the top-right menu: GLB, OBJ, imposter card (§11.1).
  It does not add a fourth mode. After the destination is picked, a loss
  warning shows every item left out (Cancel default, Escape/backdrop cancel)
  before Export anyway writes.
- Element ids are fixed strings (`ui.mode.sculpt`, `ui.shelf.brush.draw`,
  `ui.panel.object`). The manual, the recipes and the UI tests use the same ids.

---

## 6. Mesh core

### 6.1 Structure

Half-edge mesh, so faces and edges know their neighbors. This is the only way
bevel, loop cut and extrude stay correct.

```rust
struct Mesh {
    verts: Vec<Vert>,        // pos: Vec3, half_edge: Option<HeId>
    he: Vec<HalfEdge>,       // twin, next, origin, face
    faces: Vec<Face>,        // he: HeId, normal cache
    sharp: EdgeSet,          // edges marked hard for shading
    uv: Option<Vec<Uv>>,     // per corner, not per vertex
}
```

Invariants checked in debug builds after every op: `twin(twin(e)) == e`,
`next(next(next(f))) == f`, no half-edge points at a dead face, no duplicate
positions within 1e-6 unless the user merges them. A failing invariant is a
panic in tests, a log + rollback in release.

### 6.2 Tools in v1

| Group | Tools |
| --- | --- |
| Primitives | Cube, plane, cylinder, cone, icosphere, quad sphere. Torus and UV sphere are backlog |
| Draw | Line, rectangle, circle, arc, cubic Bezier curve, free polyline. Drawn on a face plane or on the ground. May cross face edges; every face it touches is split. Ends as a filled region, a cut, or an edge to bevel. A Bezier curve is sampled into 3–64 straight mesh edges |
| Push/pull | Extrude a drawn region or a picked face. Drag, or type the distance for an exact value. A region spread over faces at different angles moves each face along its own normal and miters the shared edge |
| Cut | Split along a drawn line: every face the line crosses becomes two, and both sides stay |
| Edit | Extrude (faces/edges), inset, bevel (width + segments), loop cut, delete (verts/edges/faces), merge by distance, mirror (X/Y/Z, with or without weld) |
| Transform | Move, rotate, scale; local/world/global axes; cursor pivot |
| Selection | Four modes: object (a whole piece), vertex, edge, face. Click, box, loop, ring, select all/none/invert, grow/shrink, linked |
| Snap | **Inference**: endpoint, midpoint, on-edge, on-face, axis lock. Grid snap (0.01 / 0.05 / 0.1 / 0.5 m). Align and distribute are backlog |
| UV | Auto unwrap with xatlas, re-unwrap. Manual seams and island editing are backlog |

### 6.3 SketchUp-style workflow

The fast path for speed modelling is always the same: pull a face, draw a shape
on a face, then push, cut or bevel what you drew.

| Step | What you do | Command |
| --- | --- | --- |
| Draw | Pick line, rectangle, circle, arc or Bezier curve, click a face, move, click again (a Bezier curve takes four clicks: start, two handles, end). A typed value is exact (`0.3,0.3` for a rectangle) | `mesh.draw` with shape, plane and points |
| Close | The loop becomes a region. Every face it touches is split and the loop edges are inserted; nothing is covered | `mesh.split_face` |
| Push | Pull the new region out or push it in; type a distance to be exact | `mesh.push_pull`, the same op as extrude |
| Cut | Draw a line across one or more faces, split along it, keep both sides | `mesh.cut` |
| Slice | Drag a line across the object with the Slice tool. The plane holds the eye and both ends of the drag, so the cut is the line you drew: two closed halves. A hollow body is capped around its hole with triangulated caps | `mesh.slice` |
| Bevel | Select the drawn edges and bevel them as any other edge | `mesh.bevel` |

Rules that keep it robust:

- The loop is flat: it lies in the plane of the first face you click, or in the
  ground plane. It may cross face edges. Each face gets split by the part of the
  loop that lies on it, and the points on a shared edge are welded, so the loop
  stays one closed shape.
- The loop must stay on the surface. A shape that runs off the mesh is refused:
  "the shape leaves the surface; finish it on a face or on the ground".
- A region spread over faces at different angles pushes along each face's normal
  and miters the shared edge, so the surface stays closed. A region whose push
  would cross itself is refused, the same as extrude.
- Circle and arc become polygons: 8 segments per 90° by default, set per draw. A
  low-poly tool wants few segments, not a smooth curve.
- Each new face keeps the winding of the face it came from, so a push follows the
  outward normal, even on a slanted face.
- Drawing on empty space draws on the ground plane, the same as SketchUp.
- Push/pull on a picked face with no drawing is plain extrude. One op, two names
  in the UI.
- A loop that floats inside one face cannot become one piece, because a polygon
  has no hole. Two short bridges join it to the face border, so the face becomes
  the region plus two ring pieces. A square floating on a cube face gives three
  faces; pulled 0.5 m it gives a closed 12-face body.
- A cut must run from one edge to another. A line that ends inside a face adds
  an edge but no face, so the op refuses it rather than making a sliver.
- `keep: left` and `keep: right` measure across the path's first segment, seen
  from the side its plane normal points to.

**When a belt cut splits the body, and when the sides stay joined.** A closed
path can enclose no face at all. Then it goes all the way around the body, and
it is a seam between two sides. The cut is the same either way: every face the
path crosses is split. What happens to the sides is a choice, and it is the
`separate` parameter, never a guess from the shape:

| Choice | Seam corners | Edges on the seam | Body | Use it for |
| --- | --- | --- | --- | --- |
| `separate: false` (default) | one set, shared by both sides | two faces each, so closed | one piece | a groove or a panel line; any cut you still push or bevel across |
| `separate: true` | one set per side | one face each, so open | two islands | taking a part off to move it |
| `mesh.slice` | one set per side, plus a cap on each (triangulated when a cut has holes) | two faces each, so closed | two closed solids | halves that must be solids, like a knife cut |

Two facts make that table what it is:

- A seam cannot be shared and capped. A shared seam edge would carry the face
  above, the face below and two caps: four faces on one edge. So a cap needs its
  own seam for each half.
- A cap is one flat face on the cut plane, facing away from its own half. The
  cut is a straight line on each face, so the seam is a clean ring and each ring
  gets one cap per half. Cutting a cube in half through the middle gives 12
  faces: 8 from the four cut sides, and 2 caps.
- A cap with a hole is triangulated. Cut rings nest by planar containment: an
  even-depth ring is material outer boundary and its immediate odd-depth
  children are holes; a depth-2 island becomes its own cap region. The outer
  loop runs CCW about the plane normal and holes CW; each hole is bridged to the
  outer loop and the result is ear-clipped. A region with no holes stays one
  n-gon cap per half, so a cube middle slice is unchanged.

`mesh.slice` cuts along a plane. The shell's Slice tool turns a pointer drag
into that plane: the plane holds the eye and both ends of the drag, so it is
edge-on to the view and the cut is exactly the line drawn. Because the plane is
infinite, even a short drag inside the silhouette cuts the whole body. Drag the
line, let go, and the object is two solids. The half on the side of the plane
normal is left selected, and the drag is one undo step.

The rail also has a Draw group: Line, Rect and Circle. A draw drag uses both
ends. The press takes the plane from the face under the pointer, or from the
ground when the pointer misses the mesh. The drag shows the shape as a preview,
and the release runs `mesh.draw`. One drag is one undo step.

A line stroke is cut to the face it started on, so it runs edge to edge: a
stroke that starts or ends in the middle of a face still cuts that face in two,
the same as a knife pulled past the edge. A stroke therefore cuts one face per
drag. Rect and circle take the press as a corner, or as the centre and a rim
point, the same as their commands.

Inference, shown while drawing:

| Target | Cue | Snap |
| --- | --- | --- |
| Endpoint | green dot | exact vertex |
| Midpoint | cyan dot | exact edge midpoint |
| On edge | red square | nearest point on the edge |
| On face | blue diamond | nearest point in the face plane |
| Axis | dashed line, label `X` / `Y` / `Z` | locks the direction; arrow keys lock by hand |

Snapping is a screen-space test (10 px), so it feels the same at every zoom. The
cue shows which target won, so nobody has to guess why a point moved.

The draw tool uses endpoint, midpoint, on-edge and on-face. The order is the
table's: a corner beats a midpoint, which beats a point on an edge, which beats
the free point on the face. Only geometry on the drawing plane is a target,
because a point off that plane would bend the shape and the draw would refuse
it. On face is the last cue and needs no search: the point under the pointer is
already 0 px away.

The axis row is the arrow keys, and it wins over the other four. Right locks X,
Left locks Y, Up locks Z, and the same key again releases the lock. The stroke
then runs along that axis through the press point, still edge to edge on its
face, and the cue is a dashed line in the axis colour with its label at the end
of the stroke. The lock ends with the drag. Two guards: the keys do nothing for
a rectangle or a circle, because those need two directions, and an axis that
leaves the drawing plane is refused, because the draw would refuse the shape.

### 6.4 Topology rule for agents

The manual teaches one rule: keep quads where possible, keep faces planar, keep
each object manifold. `simp check` enforces all three and reports triangle count,
non-manifold edges, n-gons and flipped normals.

---

## 7. Command registry — the spine of the AI package

Every action is one command. One place declares it; the GUI, the CLI and the MCP
dispatch layer use that place, the SIMP plugin uses it too, and the docs read
that place.

```rust
#[derive(Command, Serialize, Deserialize, JsonSchema)]
#[command(id = "mesh.extrude", undo = "delta")]
#[precondition("selection.faces.len() > 0")]
pub struct Extrude {
    #[param(unit = "m", range = -1000.0..=1000.0)]
    pub distance: f32,
    #[param(default = true)]
    pub along_normals: bool,
    #[param(default = false)]
    pub keep_original: bool,
}
```

The four commands that M2b adds follow the same rule. They are the whole draw and
push/pull path, so a script can build the same shape a person draws:

```rust
#[derive(Command, Serialize, Deserialize, JsonSchema)]
#[command(id = "mesh.draw", undo = "delta")]
#[precondition("doc.objects.len() == 1")]
pub struct Draw {
    #[param(default = "rect")]
    pub shape: Shape,          // line | rect | circle | arc | bezier | polyline
    #[param(unit = "m")]
    pub plane_origin: Vec3,
    #[param(unit = "m", default = [0.0, 1.0, 0.0])]
    pub plane_normal: Vec3,
    #[param(unit = "m", min_items = 2)]
    pub points: Vec<Vec3>,     // corners, centre/handles, or the loop for polyline
    #[param(range = 3..=64, default = 8)]
    pub segments: u8,          // circle, arc and Bezier only
    #[param(default = true)]
    pub close: bool,
}

#[command(id = "mesh.split_face", undo = "delta")]
#[precondition("doc.objects.len() == 1")]
pub struct SplitFace {
    #[param(unit = "m", min_items = 3)]
    pub points: Vec<Vec3>,     // closed loop, already on the plane
    #[param(unit = "m")]
    pub plane_normal: Vec3,
    #[param(default = true)]
    pub weld: bool,            // a point on a shared edge becomes one vertex
}

#[command(id = "mesh.push_pull", undo = "delta")]
#[precondition("selection.faces.len() > 0")]
pub struct PushPull {
    #[param(unit = "m", range = -1000.0..=1000.0)]
    pub distance: f32,
    #[param(default = true)]
    pub along_normals: bool,   // per-face normal when the region is bent
    #[param(default = true)]
    pub miter: bool,
}

#[command(id = "mesh.cut", undo = "delta")]
#[precondition("doc.objects.len() == 1")]
pub struct Cut {
    #[param(unit = "m", min_items = 2)]
    pub points: Vec<Vec3>,     // open path across the faces
    #[param(unit = "m")]
    pub plane_normal: Vec3,
    #[param(default = "both")]
    pub keep: Keep,            // both | left | right
}
```

From these types a build script generates:

- `docs/ai/TOOLS.json`: id, title, params with types/ranges/defaults, unit,
  preconditions, undo kind, one example.
- The CLI: `simp cmd mesh.extrude --distance 0.2`. One generic entry point, so a
  new command needs no clap code.
- The MCP tool list: `rmcp` `#[tool]` methods with `schemars` input schemas.
- An inventory test: every `pub struct` with `#[derive(Command)]` appears in the
  docs. A command with no docs, or docs with no command, fails `cargo test`.

### 7.1 M2b command list

This is the list M2b builds against. The inventory test reads it from the derive
macro, writes `TOOLS.json`, and fails if any of the five is missing from either
side.

| Id | Params | Precondition | Undo | Fixture test |
| --- | --- | --- | --- | --- |
| `mesh.draw` | shape, plane_origin, plane_normal, points, segments, close, separate | one object | delta | square on a cube face → 3 faces (the region and its ring); a path across two faces → 4 faces |
| `mesh.split_face` | points, weld, separate | one object | delta | loop floating in a quad → 3 faces; loop sharing a corner → 2 faces |
| `mesh.push_pull` | distance, along_normals, miter | a face or a region | delta | pull a drawn square 0.5 m → closed, 12 faces; bent region → closed, crease mitred |
| `mesh.cut` | points, plane_normal, keep, separate | one object | delta | line across a quad → 7 faces in all; `keep: left` drops the other half |
| `mesh.slice` | point, plane_normal | one object | delta | cube through the middle → 12 faces, 16 verts, no boundary edge, valid |

`draw` and `split_face` run the same op: build the loop, then split every face
it crosses. A loop that floats inside one face gets two short bridges to the
face border, because a polygon has no hole to hold it. A cut that ends inside a
face adds an edge but no face; it must run from one edge to another.

Each row also runs in `tests/props.rs` with a random mesh and a random loop placed
inside it, and gets one CLI line in `MANUAL.md`:
`simp cmd mesh.push_pull --distance 0.5`.

What `TOOLS.json` holds for them, in the shape the build script writes. Every
entry has the same keys, so a generator has nothing to special-case:

```json
{
  "version": 1,
  "commands": [
    {
      "id": "mesh.draw",
      "title": "Draw a line, rectangle, circle, arc or Bezier curve on a face or on the ground",
      "undo": "delta",
      "preconditions": ["doc.objects.len() == 1"],
      "params": {
        "shape":        {"type": "string", "enum": ["line", "rect", "circle", "arc", "bezier", "polyline"], "default": "rect"},
        "plane_origin": {"type": "vec3", "unit": "m"},
        "plane_normal": {"type": "vec3", "unit": "m", "default": [0, 1, 0]},
        "points":       {"type": "vec3[]", "unit": "m", "min_items": 2},
        "segments":     {"type": "int", "range": [3, 64], "default": 8},
        "close":        {"type": "bool", "default": true},
        "separate":     {"type": "bool", "default": false}
      },
      "example": {"id": "mesh.draw", "shape": "rect", "plane_origin": [0, 1, 0], "points": [[0, 1, 0], [0.3, 1, 0]]}
    },
    {
      "id": "mesh.split_face",
      "title": "Split every face a closed loop touches",
      "undo": "delta",
      "preconditions": ["doc.objects.len() == 1"],
      "params": {
        "points":       {"type": "vec3[]", "unit": "m", "min_items": 3},
        "plane_normal": {"type": "vec3", "unit": "m"},
        "weld":         {"type": "bool", "default": true},
        "separate":     {"type": "bool", "default": false}
      },
      "example": {"id": "mesh.split_face", "points": [[0, 1, 0], [0.3, 1, 0], [0.3, 1, 0.3], [0, 1, 0.3]], "plane_normal": [0, 1, 0]}
    },
    {
      "id": "mesh.push_pull",
      "title": "Push or pull a face or a drawn region",
      "undo": "delta",
      "preconditions": ["selection.faces.len() > 0"],
      "params": {
        "distance":      {"type": "float", "unit": "m", "range": [-1000, 1000]},
        "along_normals": {"type": "bool", "default": true},
        "miter":         {"type": "bool", "default": true}
      },
      "example": {"id": "mesh.push_pull", "distance": 0.5}
    },
    {
      "id": "mesh.cut",
      "title": "Cut along a drawn line and keep both sides",
      "undo": "delta",
      "preconditions": ["doc.objects.len() == 1"],
      "params": {
        "points":       {"type": "vec3[]", "unit": "m", "min_items": 2},
        "plane_normal": {"type": "vec3", "unit": "m"},
        "keep":         {"type": "string", "enum": ["both", "left", "right"], "default": "both"},
        "separate":     {"type": "bool", "default": false}
      },
      "example": {"id": "mesh.cut", "points": [[0, 0.5, 0], [1, 0.5, 0]], "plane_normal": [0, 1, 0]}
    },
    {
      "id": "mesh.slice",
      "title": "Slice with a plane into two closed halves",
      "undo": "delta",
      "preconditions": ["doc.objects.len() == 1"],
      "params": {
        "point":        {"type": "vec3", "unit": "m"},
        "plane_normal": {"type": "vec3", "unit": "m", "default": [0, 1, 0]}
      },
      "example": {"id": "mesh.slice", "point": [0, 0, 0], "plane_normal": [0, 1, 0]}
    }
  ]
}
```

One gap to watch: `rmcp`'s `#[tool]` macro wants concrete `#[tool]` methods.
So `simp-mcp` has a thin generated dispatch layer, and the inventory test covers
it too.

---

## 8. Edge smoothing

| Part | What it does | Where |
| --- | --- | --- |
| **Soft normals** | Angle threshold (default 30°). Edges above it are sharp. Split normals written to the vertex buffer. Per-edge override in the UI. | `smooth/normals.rs`, applied at upload |
| **Smooth op / brush** | Taubin smoothing (λ 0.5, μ −0.53) on the selection or under the brush. Taubin avoids the shrink of plain Laplacian. Weights by face area. | `smooth/taubin.rs`, `sculpt/smooth_brush.rs` |
| **Bevel** | Edge bevel with width, segments (1–4) and profile. Updates the half-edge mesh. This is the low-poly way to fake a soft edge. | `mesh/ops/bevel.rs` |
| **Catmull-Clark** | Subdivide faces, on the whole object or the selection. Levels 0–3, cost readout (`6 → 96 faces`), preview in the viewport, bake on export or on demand. Cage stays editable; `Tab` swaps cage and surface. | `smooth/subdiv.rs`, GPU preview optional |

Subdivision is the largest of the four. Plan: mesh-level implementation first
(CPU, for export and for `simp check`), viewport preview second.

---

## 9. Sculpting (fixed topology)

The feel is a blend of two tools. From **Blender** comes the stroke: one brush at
a time, dabs spaced along the pointer path, falloff curves, pressure, mask and
symmetry. From **Wings3D** comes the restraint: the polygon count never changes
while you work, a brush only touches the surface it covers, and the current
selection acts as a soft selection.

| Knob | Value | From |
| --- | --- | --- |
| Brushes | Draw, Grab, Smooth, Flatten, Pinch, Crease. Six, no more | Blender |
| Stroke | Dabs at 0.3 × radius spacing, one undo step per stroke | Blender |
| Falloff | Smooth, sphere, sharp, linear, constant | Blender |
| Selection | A brush moves only the selected area, with a falloff ring into the neighbours | Wings3D |
| Topology | Fixed. No remesh, ever, while a brush is active | Wings3D |

- Stroke = raycast the surface, place dabs at 0.3 × radius spacing along the
  pointer path, apply the brush to each dab.
- Falloff curves: smooth, sphere, sharp, linear, constant. Strength and radius
  from the UI, times `PointerEvent` pressure when the device reports it. A mouse
  reports nothing useful, so the brush falls back to the strength slider.
- Brushes, six only: Draw (push out, `Ctrl` pulls in), Smooth, Pinch, Flatten,
  Grab, Crease. `Shift` while drawing smooths. Each brush is a command
  (`sculpt.stroke` with brush id and dab list), so a script can replay a stroke.
- Symmetry X/Y/Z. Mirrored dabs are snapped to 1e-5 so both halves match exactly.
- Soft selection: with faces or vertices selected, a brush only moves those, plus
  a falloff ring into the neighbours. The ring width is the same slider as the
  brush falloff, so the tool has one knob, not two. `Esc` clears the selection
  and the brush works on the whole surface again.
- Mask: paint a vertex mask, then a brush only moves unmasked vertices. Mask is
  stored per vertex, shown as a dark overlay.
- No remesh in v1. If the user needs more density, they subdivide first, then
  sculpt. The manual says this explicitly.

---

## 10. Texture painting (low to mid level)

- **Unwrap**: xatlas for automatic charts, with manual seam marking feeding it
  as a constraint, or a simple LSCM path on marked seams if xatlas rejects
  constrained input. Decide in spike S1. Pack islands to 1k by default.
- **Layers per channel**: base color (sRGB, 8-bit), roughness (linear, 8-bit),
  metalness (linear, 8-bit), height (linear, 8-bit). Each channel is its own
  layer stack: 3 layers in v1, blend modes Normal / Multiply / Add / Overlay /
  Erase, opacity per layer.
- **Height is the bump map** (D14). The viewport samples the height channel at
  plus and minus one texel and builds a tangent-space normal from the slope. No
  vertex tangents, so no extra attribute in the file and no seam break in the
  normal itself. `paint.height` paints up, `Ctrl` paints down. Islands are padded
  outward after unwrap and at export, so a stroke across a UV seam shows no line.
  A `Height` view mode shows the channel as grayscale for checking.
- **Painting**: dabs are camera-facing quads projected into UV space, drawn into
  the layer's texture with a render pass. 512 samples per stroke is one pass per
  dab; at 1k textures on the RX 550 this holds 60 fps. CPU reference path in
  `paint/` exists for tests and for headless fill.
- **Tools**: brush (size, hardness, flow, color), fill (flood the UV island),
  eraser, eyedropper, UV mirror.
- Smudge, blur and adjustment layers are out of v1. They are in `BACKLOG.md`.

### 10.1 Bones and animation

- **Skeleton**: a tree of named bones, each with a parent, rest head and tail,
  and a local transform. Names follow the usual main set (`hips`, `spine`,
  `chest`, `neck`, `head`, arms and legs with left/right pairs) so presets can
  find them. Bones show as an overlay and are edited in the Animate mode.
- **Auto-bone**: one click builds that tree from the mesh bounds (hips at the
  base, spine to the middle, head at the top, arm and leg chains on both
  sides), then snaps each bone to the nearest surface vertices. A mesh that is
  not tall (a crate, a ball) gets one root bone, which still carries clips as a
  whole. The user moves bones or paints weights to fix a fit.
- **Skin weights**: each vertex holds up to 4 bone weights that sum to 1. Auto
  weights use distance to each bone segment with a falloff, then normalize.
  Weight paint edits one bone at a time. `simp check` fails on a vertex with no
  weight and on a weight sum that is off by more than 1e-4.
- **Pose and deform**: a bone rotation propagates down the tree. Vertex positions
  deform on the CPU for the shown frame and upload through the mesh path;
  30k triangles is cheap. One undo step per pose change.
- **Auto animations**: presets **idle, walk, run, talk, wave**. Each is a short
  loop of rotation keys on the named main bones (walk swings legs and arms
  opposite, talk moves the head and hands, wave lifts one arm). A preset skips
  bones a skeleton does not have and keys the root only for bob. The last frame
  equals the first, so a loop has no jump.
- **Timeline**: play, pause, scrub, loop, clip length, add, delete and drag
  keys per bone with grid snapping and a label that names the moving bone.
  Named timeline markers (`marker.set`, `marker.remove`, `marker.clear`, saved
  in top-level `markers`, cyan flags in Animate) mark Start/Stop sections;
  markers extend the timeline end but do not make a marker-only file a clip.
  One clip per object in v1; clip blending and layers are backlog.
- **Commands**: `rig.auto_bone`, `rig.set_bone`, `rig.paint_weight`,
  `anim.add_preset`, `anim.set_key`, `anim.delete_key`, `anim.delete_clip`,
  `marker.set`, `marker.remove`, `marker.clear`, and `io.export` with
  `animation: true` for GLB. Every one runs from the
  registry, so CLI and MCP get it.
- **Export**: GLB writes skin inverse bind matrices, `JOINTS_0` and `WEIGHTS_0`
  plus each clip as a glTF animation. OBJ writes the mesh in rest pose. The
  imposter card bakes the rest pose (one static shape).

---

## 11. File format and export

**M2 form:** the file is one JSON object — `format`, `version`, `positions`,
`faces`, `selection`, and optional `hair` — written by
`simp_core::io::DocFile`. It stores polygons and rebuilds the half-edge mesh
through `Mesh::from_polygons` on load, so a loaded mesh has the same guarantees
as a built one. Ids the mesh does not have are dropped, so a hand-edited file
cannot crash a tool. The optional `hair` field holds guide points and hair
settings (§28); version 1 adds it, and the loader still reads version 0 files
with an empty hair layer. Painted documents use the zip container below (M5)
to pack `doc.json`, `meta.json` and texture PNGs; unpainted documents stay plain
JSON.

`.simp` = zip container:

```
meta.json        version, units, created/modified, app version
doc.json         scene, transforms, materials, layer stack metadata, skeleton, weights, clips, hair guides and settings
mesh/<id>.bin    typed arrays (positions, indices, uvs, masks, sharp edges)
tex/<id>/<ch>.png   layer bitmaps
preview.png      256 px thumbnail for file managers
```

Export: **GLB** (default, textures embedded, height baked into an RGB
tangent-space **normal map** with island padding; skin weights and animation
clips included when a rig exists), **OBJ + MTL** (rest mesh, no rig), and the
**imposter card** below. SIMP stores **metres**, the same as GLB, glTF and Bevy,
so a model imports at the right size with no conversion. Import v1: GLB only.
STL, OBJ import and island editing are in the backlog.

### 11.1 Imposter card export (D15)

An imposter card is **a shader that draws the model without the model's
polygons**. The export bakes pictures of the mesh into an atlas, then ships a
shader with them. The shader reads the atlas, picks the views nearest the camera,
blends them, shifts them by depth and relights them with the baked normal. The
engine draws 2 triangles instead of thousands, and the card still turns
correctly. This replaces a distant tree, rock or crate.

Three parts ship together, or the card is just a picture: the atlas, the
descriptor JSON, and the shader for your engine.

**What the shader does, in order**

1. **Card**: one quad, 2 × radius wide, at the bounding sphere centre, turning
   about the object's Y axis to face the camera.
2. **Direction**: the view direction in card space becomes azimuth and elevation,
   then a position in the cell grid.
3. **Blend**: the cell is split on a diagonal. The three cells at its corners mix
   by barycentric weights. The weights sum to 1 everywhere, so nothing pops.
4. **Parallax**: depth from channel A moves the sample along the view direction,
   clamped to ±0.18 of a cell. The surface sits inside the card, not on it.
5. **Relight**: the baked normal, turned into world space, takes the scene light.
   The card follows the sun instead of holding one baked light.
6. **Cut**: alpha at 0.5. Mipmaps are made after edge bleed, so distant cards do
   not fringe.
7. **Depth**: the card writes depth at its baked surface, so it sorts with the
   scene instead of cutting holes.

SIMP bakes a plain **azimuth × elevation grid**, not a full octahedral map. It is
easier to explain in the manual, and the blend result is the same idea.

| Setting | Default | Range |
| --- | --- | --- |
| Coverage | Hemisphere (upper half) | Hemisphere or full sphere |
| Views | 8 azimuth × 4 elevation = 32 cells | 4–16 × 2–8 |
| Cell size | 256 px | 128–512 |
| Atlas size | 2048 × 1024 | up to 4096 |
| Maps | `albedo.png` (RGB + alpha), `normal_depth.png` (RGB normal, A depth) | optional split `normal.png`, `depth.png` |
| Gutter | 4 px inside each cell, plus 4 rings of bleed outward | fixed |
| Mipmaps | yes, made after the bleed | on by default |

Two presets keep it simple:

- **Quick card**: one view, one cell. The same shader with blend and parallax
  off. For tiny props seen from one side. Cost: one small PNG and about 40 lines
  of shader.
- **Full card**: the table above. 32 views, normal and depth, blended at run time.

Output folder:

```
impostor/
  albedo.png         colour, alpha = cut-out
  normal_depth.png   normal in RGB, depth in A
  impostor.json      cells, directions, cell px, centre, radius, atlas size
  impostor.wesl      WESL shader for Bevy 0.20
  impostor.wgsl      plain WGSL for other wgpu programs
  bevy_impostor/     example crate: card quad, material, spawn helper
  README.md          how to wire Bevy, and the limits
```

**Shipped shaders**

| Target | File | Tested |
| --- | --- | --- |
| **Bevy 0.20** | `bevy_impostor/` example crate + `impostor.wesl` | yes, CI builds it against Bevy 0.20.1 |
| wgpu / WebGPU | `impostor.wgsl` (plain WGSL, no directives) | yes, every commit, in SIMP's own viewport |
| three.js, Unity, Unreal | — | backlog |

Bevy is the target engine. Its 0.20 release moved shaders to WESL and removed
GLSL, so the card ships a `.wesl` file for Bevy and a plain `.wgsl` for other
wgpu programs. The example crate derives `AsBindGroup`, registers a
`MaterialPlugin`, and spawns the card as one `Mesh3d` plus `MeshMaterial3d`, so a
match is about 10 lines.

Whoever takes the card gets the shader with it. That is the difference between a
card and a screenshot.

**Quality gate**

`simp check --card` draws the mesh and the card from 16 directions at a fixed
size, compares the pixels, and reports the worst angle:

- mean difference under **4/255**, and fewer than 1.5% of pixels differ by more
  than 32;
- every cell has coverage, alpha and normal agree, JSON sizes match the PNGs;
- the parallax shift stays inside its clamp.

The same harness takes a PNG from the Bevy example, so the card is checked inside
the engine it ships to, not only in SIMP.

**Rules that make the card usable**

- It bakes the **final shaded mesh**: colour, roughness, sharp edges and the
  height bump all appear. What the viewport shows is what the card shows.
- The card is relit by the scene light through the baked normal. It does not go
  grey when the sun moves.
- Alpha cuts at 0.5. `impostor.json` carries the bounding sphere, so the engine
  builds the quad without guessing.
- The export dialog draws the card with the **shipped shader**, not a flat image.
- Command: `simp cmd io.export_impostor --views 8x4 --cell 256 --coverage hemi
  --shader wesl`.

**Limits, said plainly in the README and in the panel**

- A card holds one static pose: no animation, no morph targets.
  Animation-aware cards are backlog.
- It casts no correct shadow. Use a simple box as a shadow proxy.
- Parallax works for small depth only; deep holes in the mesh look flat.
- At extreme angles three views blend; a small step can still show.

---

## 12. The AI instruction package

```
AGENTS.md                 how to build/run, hard rules, 1 screen (repo root;
                          updated with lessons from live GUI builds)
docs/ai/MANUAL.md         generated: concepts, coordinate system, selection model,
                          brush semantics, limits, how to verify work
docs/ai/TOOLS.json        generated: every command with JSON Schema params
docs/ai/RECIPES/          hand-written, tested by CI:
  01-block-out-a-chair.md
  02-smooth-a-hard-edge.md
  03-paint-wood-in-4-strokes.md
  04-export-for-bevy.md
  05-fix-non-manifold.md
  06-fine-detail-without-polygons.md
  07-export-an-imposter-card.md
  08-draw-and-pull-a-window.md
  09-rig-and-walk.md
  10-grow-and-comb-hair.md
docs/ai/CHECKS.md         what a good result means, with numbers
```

**The agent loop the manual teaches**

1. Read `TOOLS.json`. Do not guess command names.
2. Write a script (`chair.json`): a list of command objects. Save it next to the
   model. The script *is* the recipe.
3. `simp run chair.json --doc chair.simp --json` → machine-readable result.
4. `simp check chair.simp --json` → topology, planarity, normals, loose and
   empty checks, hair counts, finite data and triangle areas. UV/texture/rig
   fields wait for paint and rigs. Exit code 1 on any failure.
5. `simp shot chair.simp --view iso --out chair.png` → look at the image.
   This is the feedback signal. It renders on the GPU, headless.
6. Repeat. Keep the script; hand it over with the model.

**Example script**

```json
{"version": 1, "commands": [
  {"id": "mesh.add_primitive", "primitive": "cube", "size": 0.5},
  {"id": "select.faces", "by": "normal", "axis": "+Y"},
  {"id": "mesh.extrude", "distance": 0.45},
  {"id": "mesh.inset", "thickness": 0.02},
  {"id": "smooth.bevel", "edges": "sharp_only", "width": 0.01, "segments": 2},
  {"id": "mesh.tessellate", "levels": 1, "target": "whole"},
  {"id": "smooth.shade", "angle_deg": 30},
  {"id": "uv.unwrap", "size": 1024},
  {"id": "paint.fill", "channel": "base", "color": "#8a5a2b"},
  {"id": "paint.height", "brush": "soft", "amount": 0.15, "size": 64},
  {"id": "io.export", "path": "chair.glb", "format": "glb"}
]}
```

**CLI surface — built**

```
simp                             # open the window
simp run <script.json> [--doc file.simp] [--json]
simp check <file.simp> [--json]   # topology, normals, hair, finite and area audit
simp shot <file.simp> [--view iso|front|back|left|right|top|bottom] --out p.png
simp cmd <id> --param value ...   # one command, for probing
simp docs --out docs/ai           # regenerate MANUAL + TOOLS
```

**CLI surface — planned (not built)**

```
simp mcp                          # start the MCP server on stdio
```

**MCP tools — planned surface:** `open_document`, `run_commands`,
`query_document`, `check_document`, `render_preview`, `list_commands`,
`get_command_schema`, `undo`, `save_document`. One open document per session;
autosave to a temp path; never write a user file unless asked.

**MCP dispatch built now** (`simp-mcp::dispatch_tool`): `list_commands`,
`get_command_schema`, `run_commands`, `check_document`, `undo`; `run_command`
is a direct helper, not a dispatch tool name.

**MCP legacy stdio transport built now:** `simp mcp` and the `simp-mcp` binary
serve newline-delimited JSON-RPC 2.0 on stdio (`initialize`, `ping`,
`tools/list`, `tools/call`; notifications get no reply) over one open
document per session. It stays supported for legacy clients and is also the
server the SIMP plugin starts with `simp mcp`.

MCP is deprecated in favor of the SIMP (Simple Integrated Modeling Program)
plugin, which is supported as the portable Agent Plugins 1.0 package in
`plugins/simp/`: it bundles the skill and AI docs, starts the MCP server, and
ships a Claude Code manifest and `.mcp.json` with no project-specific paths.
Codex, Cursor and Grok Build read the portable root manifest directly. MCP
stays supported. `TOOLS.json` and `MANUAL.md` record this status. **Current
build status is in §13.**

**Delivered in M6:** tested recipes `01`–`09` (markdown JSON block equals the
`.json` file; CI runs them and checks the result), `docs/ai/CHECKS.md`
(numeric pass limits), `skills/simp/SKILL.md` (adapted from the Blender LPM
skill for general AI models, current flow and all tools), `select.faces`
(normal axis or face indices, needed by scripted recipes), and the procedural
`poly` option (`"low"` default, `"high"`) on `mesh.generate` and
`mesh.add_primitive`, exposed in the app's Generator panel.

Also ship `skills/simp/SKILL.md` in Agent-Skills format: 1 page that points to
`MANUAL.md` and `TOOLS.json`. It is in v1 scope, because it lets a coding agent
load the manual as a skill.

---

## 13. Milestones

| # | Milestone | Delivers | Acceptance test | Est. |
| --- | --- | --- | --- | --- |
| **M0** | Toolchain + skeleton ✅ | rustup 1.100.1, five crates, spikes S0–S2, window, egui panels, wgpu viewport texture, orbit camera, 10 m grid, spinning cube | **Met**: 60 fps at 1280×749 on Vulkan, 12 tris; `--shot` writes a PNG | 3 d (done) |
| **M1** | Mesh core ✅ | Own half-edge mesh (S0), 5 primitives, 6 edit ops, selection, validate, undo | **Met**: `cargo test -p simp-core` green (83 tests); extrude a cube face gives 10 quads; every op rebuilds through one link builder | 8 d (done) |
| **M2** | Model UI ✅ | Layout A shell, gizmo, hotkeys, `Space` radial picker, `Ctrl+K` command bar, save/load `.simp`, autosave, GLB import | **Met**: first-run screen has 4 buttons and 1 tip; a saved file reopens with its mesh and selection; `--ui-shot` shows the whole shell | 4 d (done) |
| **M2b** | Draw, push/pull, inference ✅ | Draw line / rectangle / circle / arc on a face or across several faces, inference snap (endpoint, midpoint, on-edge, on-face, axis lock), grid snap, `mesh.draw`, `mesh.split_face` (splits every face the loop touches, welds the shared edges), `mesh.push_pull` with a typed distance and a miter on a bent region, `mesh.cut` | Draw a 0.3 m square on a cube face and pull it up 0.5 m: the mesh validates and the square is the new top. Draw a rectangle that straddles the top edge of a cube, then pull it: every crossed face is split, the mesh stays closed, and the bent region keeps its miter. Draw a line across two faces and cut: both sides keep one winding. A shape that leaves the surface is refused | 11 d (done) |
| **M3** | Smoothing + tessellation | Soft normals, smooth brush/op, bevel UI, Catmull-Clark on object or selection, levels 0–3, cost readout, `Tab` cage toggle | Same mesh renders hard or soft by edge flag; 6-face cube at level 2 reports 96 faces; subdivided export has that face count | 5 d |
| **M4** | Sculpt | 6 brushes (Draw, Grab, Smooth, Flatten, Pinch, Crease), falloff, pressure, symmetry, mask, soft selection over a selection | Turn a cube-based blob into a rock; stroke undo is one step; a brush never adds or removes a polygon | 5 d |
| **M5** | Paint | Auto unwrap, 3-layer stacks, brush/fill, 6 channels incl. height, occlusion and emissive, bump shading, normal-map bake with padding, GLB/OBJ textures | Paint a 1k wood texture and a scratch bump; GLB opens in the Khronos glTF Sample Viewer and in Bevy at the right size; memory under 300 MB | 8 d |
| **M5b** | Bones and animation | Bone tree and edit, skin weights with weight paint, **auto-bone** to fit a simple skeleton, **basic auto animations** (idle, walk, run, talk, wave), timeline with keyframes and playback, bone overlay, GLB export with skin and animation clips | A simple blocky person gets a skeleton from auto-bone; the walk preset loops with the feet planted and no vertex left unweighted; the talk preset moves the head and arms; the exported GLB opens in Bevy and plays the walk clip with the mesh in step | 20 d |
| **M6** | AI package ◐ | Command derive macro, docs-gen, `simp` CLI, `simp check`, `simp shot`, `simp-mcp`, recipes | A fresh agent makes the chair from `TOOLS.json` alone, in one pass, no GUI. `cargo test` fails if docs drift | 5 d (partial) |
| **M7** | Imposter card ◐ | Atlas bake, WESL + WGSL card shader drawn in the viewport, Bevy 0.20 example crate, `simp check --card` diff harness | Card draws at 2 triangles; mean pixel diff under 4/255 against the mesh at 16 angles; Bevy example builds and shows no step | 5 d (partial) |
| **M7b** | Hair and fur ◐ | Hair layer, seeded Grow, Comb/Clump/Trim with symmetry and hints, double-sided ribbon renderer, undo, `.simp`, GLB/OBJ/card export with root skin weights, `hair.*` commands and docs | A cube face grows deterministic strands, comb/clump/trim changes them with roots fixed, undo restores, `.simp` round trip holds, GLB opens in Bevy with hair moving on the rig, and 1024 × 8 strands draw at 60 fps | 6 d (partial) |
| **M8** | Ship | Profile, fix leaks, package `.deb` + AppImage for Linux, README + sample page, LICENSE | Clean install runs; 30k tri scene at 60 fps | 3 d |

Total: about **83 working days** for one developer with an AI agent. Row sum:
3+8+4+11+5+5+8+20+5+5+6+3. M5b is 20 days: 6 for bones and weights, 3 for
auto-bone, 4 for the animation presets, 5 for the timeline and 2 for skin and
clip export. It sits after M5 so paint is done, and before M6 so the AI package
documents the rig and animation commands with the rest. M7b is 6 days: 2 for
guide scatter and ribbon build, 1 for commands, undo and `.simp`, 1.5 for Hair
mode tools and picking, and 1.5 for renderer, export and check. It comes after
M7 because the card bake includes hair, and before M8 ship. M1 is 8 days, not 5, because S0 rejected `smesh` and
topology is ours. M2b is 11 days because drawing is not only UI: the core needs
a loop split across many faces, a knife cut along an open path, and a mitered
push for a bent region, and all of it must pass the same property tests as the
other ops. Of the 11, 3 days are the multi-face split and 1 day the miter, which
is the plan's original guess for the backlog row. Order is deliberate: M2b comes
before smoothing, so every later tool has push/pull and draw under it. M6 last
means the AI package documents a stable command set. If you want agents working
on the app earlier, move M6 forward after M2 — costs a rewrite of the docs
generator once. §27 cloth shells is also outside this row sum: it was built as
an accepted extension while the milestones moved forward.

**Status (2026-12-21):** ✅ done: M0, M1, M2, M2b, M3, M4, M5, §27 cloth. ◐ partial:
M6 deliverables complete (docs, `TOOLS.json`, `MANUAL.md`, `CHECKS.md`, skill
`skills/simp/SKILL.md`, recipes 01–10, CLI `cmd`/`run`/`docs`/`check`/`shot`/
`mcp`, MCP dispatch + JSON-RPC stdio transport, `select.faces`, procedural
`poly: low|high` on generators and primitives plus Generator panel control);
only the fresh-agent one-pass acceptance run is not done. M7 deliverables
complete (card atlas bake, WESL + WGSL shaders, Bevy 0.20 example crate,
`simp check --card` diff harness, Export dialog with card preview/export);
final release checks remain. M7b partial (hair commands/UI/renderer/save,
whole-object transforms, GLB/OBJ/card bake, `simp check` totals and 1024 × 8
viewport check; rig/skin weights, pose deformation and GLB hair skin data wait
for M5b). Not started: M5b. M8 partial: AppImage built; `.deb`, README, LICENSE
and profiling remain. Workspace has 549 tests; fmt, clippy, tests,
rustdoc and app build pass. The right panel top has `Import Reference Sheets`
(front, side and back images on the floor with a shared height, see §30), and
Settings has a reference transparency slider. Settings menu: a top-bar cog button opens a modal
with shortcut pickers for all 25 tools (12 Model, 6 Sculpt, 4 Paint, 3 Hair)
and an About section (AcMcCrank, Ko-fi link, engine version); each picker popup
shows a compact 6×4 grid of all 24 assignable keys, shortcuts are unique per
mode, default to G/S/R/D/X for Model Move/Size/Rotate/Draw/Delete, keep F and N
fixed, and persist in `settings.json`. Rail labels and hints in all modes show
the current shortcut; long labels shrink to fit, custom rail/shelf/cog buttons
expose accessible names and selected state, and shortcut metadata comes from
one table. Model Draw options (`Line`, `Rect`, `Circle`, `Arc`, `Poly`) live in
a reusable branching side panel (`crates/simp-app/src/branch_panel.rs`) directly
right of the tool rail while Draw is active; the base Model shelf stays visible,
other tools show no branch panel, and the generic panel API (with scrolling and
its shared button painter in `widgets.rs`) can take options for other tools
later; a module test passes custom `u8` values and checks an empty list hides it.
App test `draw_options_live_in_a_branch_panel_right_of_the_rail` covers
position, fit at 720×480, the N right panel open at 720×480, hints, selection
and hiding; a live Xvfb check at 1280×800 confirmed the panel layout, tooltip
and Circle selection. Camera controls: middle-drag orbits (reversed yaw, 0.004 rad
per point), Ctrl+middle-drag zooms, Alt+middle-drag pans so the model centre
follows the pointer, wheel tilt left/right undoes/redoes (press/release pair
debounced), and right-drag no longer moves the camera; input policy and tilt
debounce live in `crates/simp-app/src/camera_input.rs`, Alt plus vertical wheel
still zooms, and camera/input/interaction tests cover directions, speeds, zoom,
pan, right-drag and tilt. M8 partial: `packaging/build-appimage.sh` builds
`dist/SIMP-0.1.0-x86_64.AppImage` (7.9 MB) with `packaging/simp.desktop`,
128/256/512 px icons, a `.sha256` checksum and `dist/README.md` (from
`packaging/README.md`); direct and extract-and-run launches, CLI, X11 and
Wayland GUI smoke tests, CLI runs and a GUI run in an Ubuntu 22.04 rootfs with
Xvfb and Mesa lavapipe pass (`packaging/check-ubuntu2204.sh` repeats the
rootfs check; the 2026-12-19 manual-review rebuild passed it too; direct FUSE
launch on Ubuntu 22.04 outside `bwrap` is not tested). `.deb`, project README, LICENSE and profiling remain. M5 notes: `simp_core::paint` with xatlas auto unwrap
(resolution 64..=2048, default 1024; one-pass face lookup, rejects faces split
across charts), 6 channels (base, roughness, metalness, height, occlusion,
emissive) × 3 layers,
Normal/Multiply/Add/Overlay/Erase blends, per-layer opacity, coverage
rasterization with 4 px bleed padding, cached painted-texel counts and
height→normal bake (strength 8.0). `paint.unwrap`/`paint.set`/`paint.stroke`/
`paint.fill`/`paint.clear`/`paint.mirror` commands (`paint.fill` and height
stroke take `invert`; other channels ignore invert); live Paint mode with
brush/fill/erase/pick, size, hardness, flow, opacity, layers, colour/value,
height view (Paint mode only) and resolution controls; one undo step per
stroke/drag and per layer-opacity drag. Painted `.simp` files are stored ZIP
containers (`doc.json`, `meta.json` with units/app version/timestamps, 256 px
`preview.png`, PNG layers; save validates paint against the mesh. GLB embeds
base/normal PNGs, `TEXCOORD_0` and VEC4 `TANGENT`; painted occlusion makes
metallic-roughness an ORM PNG (R occlusion, G roughness, B metalness) and adds
`occlusionTexture`; painted emissive adds an sRGB PNG, `emissiveTexture` and
`emissiveFactor: [1, 1, 1]`. OBJ writes `vt` and sibling PNG maps named after
the OBJ stem with `map_Kd`/`norm`/`map_Pr`/`map_Pm`; emissive adds `map_Ke` and
`<stem>_emissive.png` (OBJ has no occlusion map). `simp check` reports paint
resolution, painted layers, UV faces and UV problems. Renderer samples the
sRGB base and emissive (stored as `Rgba8Unorm`, decoded in the shader so the
GL backend needs no view formats) and a linear surface
(roughness/metalness/height/occlusion) texture with derivative-tangent bump
shading, ambient occlusion and added emissive light, plus a grayscale height
view. Live painting uses a GPU paint pass: `set_paint` owns 18 premultiplied
layer slices in one texture array (19 slices allocated, 18 slots used, so the
GL backend keeps it a 2D array), a coverage mask and base/surface/emissive
composite textures at the paint size (89 MB at 1k), reuses them while the size
stays fixed and skips unchanged layers; `paint_dabs` draws instanced brush
quads into the active layer with premultiplied over or erase blending, then a
scissored composite pass refreshes only the dab box plus 4 px padding (local
padding approximation until commit). Layer-opacity drags update the composite
uniforms and run one full-screen GPU composite draw per pointer move
(`update_paint_composite`), with no CPU composite or texture upload until
release. App live strokes stay on the GPU and commit one CPU `paint.stroke`
command on release; Escape, undo/redo, tool changes, and failed or no-op
commits cancel a live stroke or opacity drag and restore the GPU.
`Paint::point_at_uv` maps a UV point back to its face and 3D point (inverse of
`uv_at_point`), and Paint mode shows a separate UV Editor beside the
viewport (active-channel preview texture, grid, UV outlines, hovered u/v
readout, direct painting); hovering an
island draws a round marker on the model at the matching face point, cleared
over UV gaps; points hidden behind the model use a dashed muted ring and a
`hidden` readout from a depth check. The app Paint
UI, `PaintTool` metadata, `PaintUi`/`PaintDrag` state, demo timing and live GPU
sync live in `crates/simp-app/src/paint_ui.rs`; `paint_ready` is shared with
`upload_mesh`. Measured: on Xvfb llvmpipe GL 1280×800
(`--demo-paint`) 198 live frames averaged 19.26 ms (52 fps), 236.0 MB resident
/ 250.8 MB peak; on the RX 550 with Vulkan at 1280×749, offscreen
viewport-only benchmark (3 dabs per frame, no egui or present), 3.13 ms (319
fps) live vs 2.35 ms render-only, 116.7 MB resident / 134.5 MB peak. No full
app frame time on the RX 550 is measured yet. Later the Paint UV map panel became the UV Editor: it shows the active channel texture (sampled at panel width with `Paint::preview_rgba`), takes Brush/Erase/Fill/Pick directly in UV space with one undo step per gesture, shows live strokes started on the model or in the UV Editor, and keeps the hover link to the model. A 256 px UV Editor preview with a lightweight cache key kept Xvfb llvmpipe `--demo-paint` at 18.47 ms mean live frame (54 fps), 232.5 MB RSS / 244.1 MB peak (22.80 ms before the key fix), versus 53.17 ms with a full 1k preview. Tests cover UV Editor brush, fill, pick, erase, gap clicks, undo, live preview from the faces and the UV Editor, live preview refresh when a dab repaints covered texels, preview texture refresh after fill/undo/opacity/channel switch, drag cancel on Escape/tool change restoring preview pixels, preview/composite blend parity on Base/Height across blend modes and opacity, and `preview_rgba` (643 workspace tests); browser smoke paints with Brush and Fill in the UV Editor, checks undo and the saved layer PNG, checks the Generator Random button, Auto random seed, missing Generator kinds, command bar export and the first-run/About/Paint unwrap reminders (32 checks). Live Xvfb check painted a height
stroke, Ctrl-erased, undid, viewed bump shading, dragged layer opacity with
Height view and undid it, saved and reopened; it caught and fixed the GL
backend view-format failure and Escape not cancelling a live paint drag.
Later Xvfb checks (1280×800, llvmpipe GL) with real pointer input confirmed
that a configured Paint Fill shortcut pressed mid-stroke clears the live dab
and Escape pressed mid layer-opacity drag restores the GPU composite and
opacity field; both viewport crops returned to the document baseline and no
history entry was added. A third live Xvfb check (1280×800, llvmpipe GL) on a
#e06030-painted cube hovered UV islands: the UV Editor showed the island
outline and u/v readout, the viewport drew the round amber marker on the
matching cube face, a hidden island drew a dashed muted ring with a `hidden`
readout, the marker cleared over the gap between islands, and the panel stayed
beside the right panel with `N` open and hid in Model mode.
Details in `DIARY.md`.
Known limits: live GPU padding uses a radius-4 average rather than the CPU
diffusion until the exact CPU sync on release, commit still runs one CPU
stroke and full composite upload per gesture, and `.simp` stores polygons in
`doc.json` rather than `mesh/<id>.bin`. Checked in the Khronos glTF Sample
Viewer (release build, Firefox on Xvfb llvmpipe WebGL2) and Bevy 0.15.3
(headless Vulkan offscreen): a 1 m painted cube loads at 1×1×1 m, all six
face colours/UVs and roughness/metalness channels match, and the validator
reports 0 errors, 0 warnings and 0 infos with missing-tangent ignoring off.
The check found and fixed two export defects: the baked normal map green
channel was flipped (raised height looked sunken in both viewers), and GLB
lacked `TANGENT` (validator warning; Bevy generated tangents at load).
`normal_rgba` now uses glTF/OpenGL +Y up, and `export_with_paint` writes
per-vertex VEC4 `TANGENT` (+U tangent, bitangent `cross(N,T)·w` along −V)
when UVs exist. A standalone headless Bevy 0.20.1 check
(`tools/bevy_glb_check/run.sh`, own `[workspace]`, not in the root test path)
builds the 1 m painted cube fixture, exports it with `io.export`, renders it
offscreen and checks exact fixture counts, metre size, textures (all six face
centres and MR values), UVs, tangents, face colours and bump direction (33
checks). Workspace has 549 tests.
M4 notes: fixed-topology sculpt core and app with
all six brushes, five falloff curves, pressure, X/Y/Z symmetry, per-vertex mask
with overlay and soft selection over a selection; `sculpt.stroke`/`sculpt.mask`
commands, `.simp` mask persistence and one undo step per stroke. M3 notes:
plain-language hover hints cover every button, toggle and menu choice (including
disabled controls and popup menus), with the rule recorded in `AGENTS.md` and
enforced by a source guard test; soft normals by angle and per-edge override,
Taubin op, bevel width/segments/profile UI and command (profile 0.25 flat, 0.5
circular arc at right angles, multi-row corner caps split into triangle fans),
Catmull-Clark levels 0–3 on whole mesh or selected faces, live preview with
`Tab` cage/surface swap, bake on demand or export, and soft normals in the
shared export bake. MCP is deprecated but still supported; the preferred SIMP
plugin ships in `plugins/simp/`.

---

## 14. Risks

| Risk | Effect | Plan |
| --- | --- | --- |
| ~~Rust 1.85.1, no rustup~~ (closed) | Nothing builds | Done at M0: rustup + stable 1.100.1, installed with your approval before any crate was added |
| egui pins wgpu 30 while wgpu 31 is current | Stuck on an older GPU API | Pin 30 now. Check again at M8; migration is one version bump |
| RX 550 has 2 GB VRAM and is in use by the desktop | Textures and buffers compete for memory | 1k default, 2k opt-in with a warning, budget display in the UI, `--software` flag falls back to llvmpipe |
| Half-edge ops break on boundaries, n-gons, non-manifold input | Crashes, bad exports | Own mesh (S0). Weld step, invariant checks after every op, `simp check` gate, fuzz targets on bevel, inset, loop cut, draw and cut |
| xatlas binding or constrained seams do not work | No usable UVs → no painting | Spike **S1** (1 day) before M5: build xatlas, unwrap a cube, read back charts. Fallback: LSCM on marked seams |
| Painting quality feels fake | The headline feature misses | Layers + blend modes + per-channel paint land before any effects. Check against a reference image at M5 |
| Card bake is slow or shows seams | Slow export, visible lines | Bake on the GPU, one pass per cell (32 by default, about 1 s); 4 px gutter plus 4 rings of bleed, mips after the bleed |
| Bevy changes its shader dialect or wgpu major | The card example stops building | Pin Bevy 0.20.1 in the example crate and build it in CI; the plain WGSL file is the fallback |
| Generated docs and CLI drift apart | Agents fail silently | Build script is the only source; inventory test fails the build |
| A drawn loop crosses many faces on a bend | Splitting face by face can crack the surface at the shared edges, and a push can fold the miters | Weld the points on a shared edge, split each face with the part of the loop it owns, and refuse a push that would cross itself. Property tests use loops across 1–4 faces and a 16-face cylinder |
| Inference picks the wrong target | A point lands a hair off, and the model is wrong by a small amount | Nearest target wins inside 10 px, the cue shows which one won, arrow keys lock the axis, and every distance can be typed instead of dragged |
| Auto-bone fits badly to an odd shape | A rig looks broken from the start | Fit a simple named tree from the mesh bounds, start weights on distance to bone segments, let the user move bones and paint weights, and make `simp check` fail on an unweighted vertex |
| A preset does not match a custom skeleton | Walk or talk moves the wrong parts | Presets target named main bones and skip any that are missing; only rotations and root bob are keyed |
| Scope creep in modeling | Never ships | The tool list in §6.2 is closed. New ideas go to `BACKLOG.md` |
| MCP server state gets confusing | Agents edit the wrong doc | One document per session, explicit `save_document`, autosave to temp only |

**Spikes to run first, half a day to one day each:**

| Spike | Question | Result |
| --- | --- | --- |
| S0 ✅ | Does `smesh` 0.2.7 cover extrude, bevel and loop cut well enough to use? | **Rejected.** It does not compile without its Bevy 0.17 adapter and has no bevel, inset, loop cut or merge. Topology is ours; M1 goes 5 → 8 days |
| S1 ✅ | Does `xatlas-rs-v2` build and give charts that pack? | **Passed.** 1 m cube → 6 charts, 1110×874 atlas, 24 verts. UVs come back in texel units. No fallback needed |
| S2 ✅ | Does an egui window show a wgpu offscreen texture at 60 fps, and can the same path write a PNG headless? | **Passed.** 60 fps at 1280×749 on the RX 550, Vulkan backend; `--shot` writes the viewport to PNG |
| S3 | Paint dab throughput at 1k and 2k textures on the RX 550 | Not run yet. Fallback: CPU paint at 1k, no 2k |

Spikes run inside M0. If any fails, the plan changes before M1, not after M5.

---

## 15. Testing

| Level | What | Tool |
| --- | --- | --- |
| Unit | Every mesh op on fixed fixtures (cube, plane, cone, 2-tri strip, n-gon) | `cargo test -p simp-core` |
| Property | Ops keep the mesh valid; undo restores exactly; export re-imports to the same counts | `cargo test -p simp-core --test props` (seeded xorshift, 400 cases per op) |
| Bake | Height becomes a normal map that stays continuous across islands; padding present on every edge texel | `cargo test -p simp-core` + pixel check |
| Draw | A loop splits every face it touches and the mesh stays valid and closed; a loop that leaves the surface is refused and the mesh is unchanged; a push of a bent region keeps the surface closed | `cargo test -p simp-core` + `props` |
| Fuzz | bevel, inset, loop cut, draw, cut, unwrap on random meshes | `cargo-fuzz`, 5 targets |
| Perf | BVH build, smooth, subdivision, dab throughput | `criterion`, budgets in `PERF.md` |
| Docs | Command inventory ↔ TOOLS.json ↔ CLI ↔ MCP all match, interface status marks MCP deprecated/supported and the SIMP plugin supported, and the portable plugin manifests, compatibility files, skill and references match their sources. The M2b four (`mesh.draw`, `mesh.split_face`, `mesh.push_pull`, `mesh.cut`) are in the list | `cargo test -p simp-tools docs::tests` |
| Card | Card shader against the mesh: mean pixel diff under 4/255 at 16 angles; every cell has coverage; alpha and normal agree; JSON matches PNG sizes | `simp check --card` + `cargo test -p simp-render` |
| Hair | Guide scatter, ribbons, groom strokes, symmetry, undo, `.simp`, GLB/OBJ/card, `simp check` totals and cap speed (viewport pose waits for M5b) | `cargo test -p simp-core` + app/render tests; `hair_render` covers 1024 × 8 at 1280×749 |
| End-to-end | Recipe scripts produce the expected `simp check` numbers | `simp run docs/ai/RECIPES/*.json` in CI |
| Visual | A few renders compared by mean pixel diff, not exact bytes | `simp shot` + small Rust test |

---

## 16. Settled assumptions

The plan is final on these points. Nothing waits for an answer.

1. **Platform: Linux only in v1.** Debian 13 with RADV on an RX 550 is the test
   machine. Windows and macOS are backlog, not promises.
2. **One object at a time.** The document holds a list, but the UI edits one
   active object. Multi-object layout is backlog.
3. **Units: metres, Y up.** 1 unit = 1 m, the same as glTF and Bevy. GLB needs no
   conversion, so a chair is about 1 m tall and a bevel is 0.01. Grid snaps are
   0.01, 0.05, 0.1 and 0.5 m.
4. **License: MIT.** One short permissive file. Every dependency in §3 is MIT or
   Apache-2.0, so it fits with no compatibility review. M8 adds `LICENSE` and the
   header line in each crate.
5. **Name: SIMP.** Binary `simp`, crates `simp-*`, files `.simp`. The crates.io
   name may be taken and the word is common slang. Both matter only if you
   publish; local builds are unaffected.
6. **No network, no account, no telemetry.** The app never opens a socket.
7. **The AI package is part of v1, not an add-on.** An action the GUI can do and
   the CLI cannot is a bug.

No open design items. Implementation status is in §13; §17–§28 record the
build work.

---

## 17. M0, M1, M2 and M2b done

M0, run on 2026-12-14:

1. ✅ rustup + stable **1.100.1** installed, with your approval.
2. ✅ Workspace with five crates: `simp-core`, `simp-render`, `simp-tools`,
   `simp-app` (bin `simp`) and `simp-mcp`. `cargo check --workspace` is clean.
3. ✅ Spike S2: eframe 0.38 window, egui panels, offscreen wgpu viewport,
   orbit camera, 10 m grid, 1 m cube spinning at 60 fps. `--shot` writes a PNG.
4. ✅ Spike S0: `smesh` rejected. Our cube welds into a closed manifold.
5. ✅ Spike S1: `xatlas-rs-v2` 0.1.4 unwraps a cube into 6 charts.
6. ✅ M0 reviewed with fresh eyes: no warnings under `cargo clippy -D warnings`,
   `Viewport::set_mesh` is the one path that uploads new geometry, the command
   list is a `const` array with `run` / `run_json`, and the grid is one line
   list with a position-only vertex.

M1, run after M0 on 2026-12-14:

1. ✅ `simp_core::mesh::Mesh` is a half-edge polygon mesh: verts, directed
   half-edges, edges and faces, with twin, next and fan walks. Edit ops work on
   `Polys` (positions plus face lists) and rebuild through `Polys::to_mesh`, so
   links are made in one place.
2. ✅ Five primitives: cube, plane, cylinder, cone, icosphere. Quads where they
   fit, outward normals, solids on the ground.
3. ✅ Six edit ops: extrude (region), inset, bevel (width, 1-4 segments), loop
   cut, delete/merge, mirror (X/Y/Z, with or without weld).
4. ✅ Selection with modes, all/none/invert, grow/shrink, linked islands, edge
   loop and edge ring. `validate::check` reports counts and broken links.
5. ✅ Undo and redo: `History` keeps 100 snapshots; a failed command changes
   nothing. All of it runs as commands (`mesh.*`, `select.*`, `edit.*`).

M2, run on 2026-12-14:

1. ✅ Layout A: top bar with the three mode tabs, a 92 px tool rail, a 40 px
   shelf, a right panel behind `N`, and one status line. First run is an empty
   viewport with four buttons (Cube, Sphere, Cylinder, Import) and one tip line.
2. ✅ Hotkeys: `1`/`2`/`3` modes, `N` panel, `Space` brush picker (Sculpt),
   `Ctrl+K` command bar, `Ctrl+Z` / `Ctrl+Shift+Z`, `Ctrl+S` / `Ctrl+O`, `G`
   move tool, `Delete` / `X` delete, `Esc` closes overlays.
3. ✅ Gizmo: three axis handles for move and a centre handle for uniform scale.
   A drag is one undo step, and the shelf grid snap rounds the movement. Rotate
   waits; `mesh.transform` already takes scale and translate.
4. ✅ Click picking on faces, edges and vertices, with `Shift` to add. Selected
   faces are painted over the viewport; faces that point away are skipped.
5. ✅ `.simp` save and load as JSON (`io.save`, `io.load`), autosave every 5 s to
   `<file>.autosave`, and GLB import (`io.import_glb`) with our own container
   reader. `--open` and `--import` load a file at startup.
6. ✅ New commands: `mesh.transform` (translate, scale, pivot), `io.save`,
   `io.load`, `io.import_glb`. Every one runs from the registry, so the CLI and
   MCP get them for free.
7. ✅ `--ui-shot FILE` renders the whole window, panels included, so the shell can
   be checked without a person at the screen. `--shot` still writes the viewport.
8. Known limit at M2b (resolved in M4/M5): the paint rows in the panel were
   placeholders. The Sculpt rail had the live Smooth brush; its other brushes
   waited for M4, and Paint tools waited for M5.

M2b commands, run on 2026-12-14. The draw tools and inference are next; the
four commands below are in, so a script can build what a person draws.

1. ✅ `mesh.split_face` and `mesh.cut`: one op inserts a path into the surface.
   Each crossed face is split as a small planar graph, and the pieces keep the
   face's winding. New corners on a shared edge are sewn into the neighbour, so
   no T-junction is left. A loop inside a face gets two bridges to its border.
2. ✅ `mesh.draw`: line, rectangle, circle, arc, cubic Bezier curve and
   polyline on a plane. Circle and arc become polygons of 3-64 segments; a
   Bezier curve samples into 3-64 straight mesh edges (`points` are exactly
   four: start, two handles and end; `close: true` adds one straight closing
   edge). It builds
   the loop, then runs the same split as `mesh.split_face`, and leaves the
   drawn region selected.
3. ✅ `mesh.push_pull`: a face or a region, along the region normal or along each
   face's own normal. The miter puts a shared corner on the moved planes, and a
   flat region is a plain extrude.
4. ✅ Review of the M2 shell and the new io, GLB and command code with fresh
   eyes: `Mode::name` / `Mode::from_name` in one place, one `PathParams` for the
   three file commands, `Mesh::transform_verts` shared by the tool and the gizmo,
   a padded GLB chunk helper, and accessor readers that work in chunks. The
   1386-line shell lost its copy of the transform loop and its duplicate mesh
   refresh.
5. ✅ A belt cut is a choice, not a guess. `split` takes `separate`: false keeps
   the two sides joined at one seam (10 faces, 12 verts, no boundary edge, one
   piece), true gives each side its own seam (16 verts, two islands of 5 faces,
   open at the seam). A belt around a cube shows both. The old rule, "a loop that
   encloses no face separates the parts", is gone.
6. ✅ `mesh.slice`: a plane cut that caps both halves, so the result is two
   closed solids. The cube through the middle gives 12 faces, 16 verts, no
   boundary edge, two parts of 6 faces, valid. A corner cut gives 11 faces and a
   4-face corner piece. An open surface and a plane that misses are refused, and
   a refused slice leaves the mesh unchanged.
7. ✅ The Slice tool in the rail: drag a line across the viewport and the object
   is cut along that line. The plane holds the eye and both ends of the drag, so
   the cut is the line drawn, like a blade edge-on to the view. One drag is one
   undo step, and the far half is left selected.
8. ✅ The shell runs without a GPU for tests. `Gpu` holds the device, the
   viewport and the texture, and it is optional, so a test builds the whole shell
   and feeds it pointer events through `egui::Context::run_ui` with the same
   click and drag rules a real mouse gets. Clicking picks a face, an edge and a
   vertex; dragging the Y handle moves a face and dragging the centre handle
   scales it; a swipe with the Slice tool cuts the cube in two closed halves;
   each drag is one undo step. `App::frame_ui` is the frame body, and eframe's
   `App::ui` calls it.
9. ✅ The rail has a Draw group: Line, Rect and Circle. A press takes the plane
   from the face under the pointer, or the ground when it misses. The drag shows
   the shape, and the release runs `mesh.draw`. A line stroke is cut to the face
   it started on, so a stroke that starts or ends in the middle of a face still
   cuts it edge to edge. Two shell tests drive it through the pointer: a line
   across the top face gives 7 faces, and a rect gives 8 with the region chosen.
10. ✅ Inference for the draw tool: endpoint, midpoint, on-edge and on-face cues.
   Each is tested in screen space at 10 px, and only against geometry on the
   drawing plane. A press and a drag point inside the reach land exactly on the
   target, so a space right next to a corner reuses that corner. `infer.rs` holds
   the search, with 7 tests of its own.
11. Known limit: a line stroke cuts one face per drag. The two halves of a
   slice stay in place, so the user moves one to see the cut; a gap or a fly-apart
   is backlog. Hollow bodies slice into closed halves with triangulated
   ring-shaped caps.
12. ✅ Object select mode. The shelf offers Object, Vertex, Edge and Face. One
   click in Object mode takes every face of the piece under the pointer, so a
   sliced half can be grabbed and moved in one click. A piece is held as its
   faces, so every face op works on it: push/pull, extrude, delete, the gizmo.
   `select.all` with `mode: object` takes every face, invert flips pieces whole,
   grow takes the pieces that touch, and shrink drops a piece that is not
   selected whole. The status bar counts faces and pieces.
13. ✅ `--demo-draw rect|line|edge` plays a scripted drag through eframe's
   `raw_input_hook`, so `--ui-shot` can capture the draw preview and its cue with
   no hand on the mouse. The points come from the mesh bounds: the middle of the
   top face, then the top corner nearest the view, the midpoint of the top edge
   nearest the view, or a quarter of the way along that edge. Each aim lands three
   or four pixels off its target, so the cue fires. The edge aim sits far from
   both ends and from the middle, so only the edge test can win. The button stays
   down, so the drag is live when the shot is taken.

14. ✅ Axis lock in the draw tool. Right, Left and Up lock the line stroke to X,
   Y and Z, and the same key again releases it. The stroke runs along the axis
   through the press point, edge to edge on its face, so a locked line still
   cuts the face in two. The cue is a dashed line in the axis colour through the
   press point, with the axis label at the end of the stroke. The lock wins over
   inference and ends with the drag. A rectangle or circle ignores the keys, and
   an axis out of the drawing plane is refused with a status message.

15. ✅ Hints on the rail, shelf and top bar. Every rail button, every draw tool,
   each primitive button, the Object/Vertex/Edge/Face pick buttons, the snap
   menu and the top bar Undo, Redo, Open and Save buttons show a short label
   when the pointer rests on them for a moment: what they do, and for the draw
   tools, that you drag on a face. A disabled Undo or Redo still shows its
   hint. `--demo-hover <LABEL>` rests the pointer on a named button, so
   `--ui-shot` can capture a hint. The demo sends the pointer again when the
   button rect moves, because the shelf sits lower on the first frame, before
   the status rows exist.

16. ✅ Tool icons. Each rail button shows a small stroke icon at the left of its
   label, drawn by the painter on a 16 by 16 grid in `crates/simp-app/src/icons.rs`
   (no image files): a pointer for Select, a four-way arrow for Move, a square
   cleaved in two for Slice, a square with an up arrow for Extrude, a square in
   a square for Inset, a square with a cut corner for Bevel, a square with a
   line across it for Loop cut, a trash can for Delete, a stroke with two end
   dots for Line, a rectangle for Rect and a circle for Circle. A click on the
   button picks the tool, and the hints still show.

17. ✅ Primitive icons. The six shelf buttons now carry a stroke icon beside
   the name, drawn by the same 16 by 16 painter: a box seen from a corner for
   cube, a flat diamond for plane, an ellipse on a tube for cylinder, a triangle
   over a half ellipse for cone, a circle with a triangle inside for icosphere,
   and a circle with a square inside for quad sphere. The buttons size themselves
   to the label, and the hints still show. A click on the shelf cone button adds
   a cone.
18. ✅ Quad sphere. `primitives::quad_sphere(radius, segments)` builds a cube
   grid with `segments` cells per side and pushes every corner out to the
   sphere, so every face is a quad. `mesh.add_primitive` takes `quadsphere`
   (default `segments` 2: 26 verts, 48 edges, 24 quads, 48 tris).
19. ✅ Arc and Poly draw tools. The Draw group on the rail has two more buttons,
   with stroke icons: an arc between two end dots for Arc, and a bent line for
   Poly. Arc takes three clicks on one plane (centre, start, end) and shows the
   curve as the pointer moves. Poly takes one click per point and shows the
   path; clicking its first point closes the loop and draws a region, and
   `Enter` finishes an open path. Both use the same inference snap and drawing
   plane as the drag shapes, one command per draw, one undo step, and `Esc` or
   changing tool drops the path.
20. ✅ Push/Pull tool. A rail button with a face and a two-way arrow icon. Drag
   a face along its normal to pull it out or push it in; if the face is part of
   the selected region, the whole region moves with the miter. The mesh
   previews live, the shelf grid snap rounds the distance, a refused push leaves
   the mesh as it was, and the whole drag is one undo step (`mesh.push_pull`).
21. ✅ M2b acceptance pass. A bent rectangle drawn across the top (+Y) and +X
   faces of a cube (one Poly loop with corners on their shared edge) splits both
   faces, selects the two-face region, and pulls with the miter: the mesh stays
   closed and valid, and the moved +Y and +X faces still meet along the moved
   crease edge at (0.7, 0.7, ±0.15). `split` now selects the enclosed region of
   any closed loop, not only a flat one; `mesh.draw` and `mesh.split_face`
   accept paths that cross faces; and the Poly tool places each click on the
   face under the pointer.

Next: finish the partial M6/M7/M7b work and then M5b and M8; see §13 for
current status.

---

## 18. M0 numbers

- Toolchain: rustup 1.100.1 (2026-11-25). Pins held: eframe, egui and
  egui-wgpu 0.38.0, wgpu 30.0.2, glam 0.34.3, png 0.18.
- Window: 1280×749 viewport at 16.5 ms per frame (60 fps) on RADV POLARIS12,
  Vulkan backend, 12-triangle cube, 10 m grid at 0.5 m steps.
- Tests: `cargo test --workspace` → 12 pass, 0 fail, plus the 2 spike tests.
- S1: 1 m cube → 6 charts, 1110×874 atlas, 24 verts, UVs in texel units.
- egui 0.38 API: `App::ui(&mut Ui)` replaces `App::update`, and one `Panel`
  type replaces `TopBottomPanel`/`SidePanel`.
- Not covered yet: the PNG holds the viewport only, not the panels; no save,
  no input remapping, no UI commands.

## 19. M1 numbers

- Tests: `cargo test --workspace` → 92 pass, 0 fail. `cargo clippy --workspace
  --all-targets -- -D warnings` is clean. `cargo test -p simp-core` alone runs
  83 tests (77 unit + 3 end-to-end + 3 spike).
- Closed-manifold counts: cube 8/12/6; cylinder(8 sides) 16 verts, 10 faces;
  cone(8) 9 verts, 9 faces; icosphere level 0 12/30/20, level 1 42 verts.
- Extrude one cube face 0.5 m: 12 verts, 10 faces, closed. Inset 0.1 m: 10
  faces, closed. Bevel one edge 0.1 m: 9 faces, 10 verts. All 12 edges: 26
  faces, 24 verts, Euler 2. Loop cut one ring: 12 verts, 10 faces.
- Bevel is a generalized chamfer: corner copies, shared points across uncut
  edges, strips on cut edges, caps where a bevel ends. No T-junctions. A corner
  with one cut edge slides along the face's other edge, which keeps the point on
  a line the neighbouring face owns. The face across an uncut edge takes that
  point, so its corner is cut instead of a sliver folding between two planes.
- Inset works per face. Insetting all faces of a closed body leaves seams at
  the corners; a region inset is backlog.
- Mirror with weld removes faces that lie in the mirror plane, so a body that
  touches the plane stays closed. A body that crosses the plane is refused
  with a clear error; cutting it first is backlog.
- Window: 1280×749 at 16.7 ms per frame (60 fps), cube built through
  `mesh.add_primitive`, triangle count read from the half-edge fan.
- Review pass after M1: removed `Mesh::vert_faces`, `Polys::face_indices`,
  `Selection::new` and `TriMesh::translate`, which nothing called. Added
  `select.linked`, `select.loop` and `select.ring` so the island, loop and ring
  walks are reachable from a script. The app validates the mesh once and caches
  the report instead of once per frame. Tests: 93 pass.
- Property pass before M2: `tests/props.rs` builds 48 random primitive and
  selection cases per op, plus a 6-step random op chain. Each check is: `Ok`
  keeps every half-edge invariant and passes validation, `Err` leaves the mesh
  byte-identical. The generator is a seeded xorshift, so a failure names the
  seed, and no new dependency was added.
- The property pass found three real defects, all fixed:
  - the fan walk dropped the far edge of an open fan, so `vert_edges` returned
    one edge too few at a border corner;
  - a loop cut that ended at an n-gon left the cap unsplit and cracked the
    surface (the cap now takes the new corner);
  - delete, weld and mirror could leave two fans that meet at one point, which
    every fan walk reads as a single fan (`Polys::split_pinched_vertices` now
    cuts such a point into one vertex per fan).
- Bevel now works on triangle meshes with any edge selection: the neighbour's
  corner is cut and the new faces are oriented by a walk from the rebuilt
  originals, because a crease patch has no reliable normal of its own. The
  cone and icosphere tests also check that every face still points outward.
- Guards that came out of the wider property run: extrude refuses a region whose
  faces cancel out or whose pull runs along an edge of the region; weld refuses
  a distance that would fold the surface; inset leaves a face alone when the
  inner copy or a ring would collapse. Each leaves the mesh unchanged.
- Tests after the pass: 97 in `simp-core` (83 unit, 3 end-to-end, 8 property,
  3 spike), 400 random cases per op. The property suite runs in about 1.5 s.

## 20. M2 numbers

- Tests: `cargo test --workspace` → 137 pass, 0 fail. New this milestone: 10 in
  `simp-app` (command-line parsing, ray hit, transform), 12 in `simp-tools` (the
  four commands), 4 in `simp-render` (project and ray), and 21 in `simp-core`
  (file round trip, id filtering, GLB container, accessors, weld on import).
- Window: 1280×800 at 16.6 ms per frame (60 fps) on Vulkan with a 6-face cube.
  A run that also takes a window shot averages 23.6 ms, because the screenshot
  frames wait for a readback.
- `.simp`: a 1 m cube is 356 bytes of JSON. Loading it rebuilds 8 verts, 12
  edges, 6 faces, valid, with its face selection.
- GLB import: a 580-byte cube of 12 split triangles welds to 8 verts and reports
  12 faces, valid. Node transforms, sparse accessors and non-triangle primitives
  are refused with a message instead of guessed at.
- `--ui-shot` writes the whole window (1280×800), so the shell can be checked
  from a terminal; `--shot` still writes the viewport texture only.
- Not verified by machine: click picking and gizmo dragging need a pointer, so
  they are covered by unit tests on the maths, not by an end-to-end run.

## 21. M2b numbers

- Tests: `cargo test --workspace` → 203 pass, 0 fail. New this milestone: 6 in
  `simp-core` for split and cut, 8 for draw, 6 for push/pull, 2 for a belt cut
  joined or apart, 6 for the plane slice, 5 in `simp-tools` (the four commands,
  `mesh.slice`, and a drawn belt joined or apart), 6 in `simp-app` for inference
  (corner, midpoint, edge, the reach, a far pointer, and a corner off the plane),
  and 8 in `simp-app` that drive the pointer: face, edge and vertex
  clicks, the Y handle, the centre handle, a line stroke, a rectangle, a snapped
  corner, and a slice swipe. Clippy is clean.
- Inference: a press 4 px inside a cube corner lands on the corner, so a drawn
  quarter reuses it: 7 faces and 11 verts, one corner fewer than a free draw
  beside it. A pointer 14 px outside the silhouette snaps to nothing.
- Cues seen on screen, with `--demo-draw` and `--ui-shot` on a 1 m cube:
  `--demo-draw rect` shows the yellow rect preview and a green dot on the top
  front corner, and `--demo-draw line` shows the chord across the top face and a
  cyan dot on the edge midpoint at (0, 1, 0.5). The frames also print the cue and
  its world point, which was checked against the dot's screen position.
  `--demo-draw edge` shows the chord ending a quarter of the way along the front
  top edge, with a red square on that edge, about 75 px from the nearest corner
  and from the midpoint, so the endpoint and midpoint tests cannot fire.
- Hints: a shell test rests the pointer on the rail Slice button, the shelf
  cube button and the top bar Save button, and finds "cut it in two", "Add a
  cube" and "Save the model" in the painted shapes after the delay.
  `--demo-hover Slice`, `--demo-hover cube` and `--demo-hover Save` show the
  hint in a window shot. A second shell test clicks the rail Slice button and
  the rail Line button and checks that each picks its tool.
- Icons: a window shot of the rail shows the eleven stroke icons beside their
  labels, with no label cut off in the 92 px button. A second shot shows the
  shelf cube, plane, cylinder, cone, icosphere and quadsphere icons beside their
  names, in the same style, with no label cut off (`shots/shelf-icons.png`, with
  a 3× crop of the shelf in `shots/shelf-icons-crop.png`). A shell test clicks
  the shelf cone button and gets a cone in 1 undo step.
- Quad sphere: 26 verts, 48 edges, 24 faces (all quads), 48 tris, closed, valid,
  every vertex at radius 1, every normal outward, for `segments` 2. `segments`
  is clamped to 1-16. It is in `by_name`, `mesh.add_primitive`, the shelf, the
  property generator and the op-chain test. `shots/quadsphere.png` shows the
  1 m ball from a saved file with the same geometry, opened in the app: 26
  verts, 24 faces, 48 tris, valid.
- Review of the shelf icon change: `paint_icon_button` now takes the response
  and the `selected` flag, so it picks fill, stroke and ink in one place; the
  rail and shelf buttons no longer resolve colours themselves and the
  7-argument helper is gone. The new test stayed as it was. The property tests
  draw a primitive with a new random stream (six kinds, not five), and that
  exposed a real bevel defect at op-chain seed 24823: a bevel could add a face
  folded onto a line, because the guard in `push_face` tested the normalised
  Newell normal, which has length 1 for any rounding residue. `bevel` now tests
  twice the area (`newell_vector`) against the face span (`is_sliver`), uses that
  test for the corner offsets too, and refuses a result that holds such a face,
  with the same fold error as before.
  Tests after the change: 194 pass, clippy, fmt and doc clean.
- Axis lock: a line drag on the top face of a 1 m cube, with the pointer at
  (0.3, 0.5, 0.3) and the Right arrow pressed, cuts the top face along X at
  z = 0: 7 faces, and no vertex sits at z = 0.3. The lock clears when the drag
  ends. `--demo-draw axis` shows the red dashed X line through the press point,
  the yellow stroke on it, the red `X` label at the end of the stroke, and the
  status "axis X locked".
- Push/Pull tool: the rail test clicks Push/Pull and gets `Tool::PushPull`.
  A drag up the top face of a 1 m cube pulls it to 10 faces (closed, valid),
  records one undo step and last command `mesh.push_pull`. After a 0.3 m
  rectangle is drawn on the top face, a 16 px drag on the region pulls that
  square out: 12 faces, the region above the old top, closed and valid, one
  undo step.
- Arc and Poly tools: the rail test clicks Arc and Poly and gets `Shape::Arc`
  and `Shape::Polyline` with the Draw tool active. An arc with a corner centre
  and two edge midpoints (three snapped clicks, radius 0.5 m) cuts the top face
  into 7 faces, stays closed and valid, in 1 undo step. A closed poly of four
  clicks around 0.3 m, then a click on its first point, gives 8 faces with the
  drawn region selected; an open poly of two edge midpoints finished with
  `Enter` cuts the top face to 7 faces and stays closed and valid. A click near
  the first point of a two-point poly adds nothing and runs no draw.
- Review of Arc, Poly and Push/Pull, with fresh eyes: `target_point` owns the
  snap-or-plane rule for the drag preview, the click path and its preview;
  `near_first` owns the poly close reach; `run_path_draw` borrows its points;
  and the Arc preview and `mesh.draw` share `simp_tools::DRAW_SEGMENTS`. A poly
  click near its first point no longer adds that point twice, and a near-duplicate
  click is ignored. `PushDrag` keeps only the selection (no second face set) and
  restores its base mesh once per frame. Push/Pull now has a test for an inward
  push snapped to 0.1 m and for undo restoring the cube. Tests: 201 pass, clippy,
  fmt and doc clean.
- M2b acceptance pass: a bent rectangle (6 points) across the top (+Y) and +X
  faces of a 1 m cube gives 8 faces, closed and valid, with the 2-face bent
  region selected. Pulling it 0.2 m gives 14 faces (two moved faces and six
  walls), closed and valid, with the moved +Y and +X faces sharing the crease
  edge from (0.7, 0.7, -0.15) to (0.7, 0.7, 0.15) and one undo step. Covered in
  `simp-core/tests/m2b_acceptance.rs`, a `simp-tools` registry test, and a
  `simp-app` shell test that clicks the six Poly corners and drags Push/Pull.
  The shell test also checks that the snapped crease corners keep their exact
  z = ±0.15 span, after fixing edge snapping to find the nearest point on the
  edge in world space from the pointer ray hit on the plane (it used linear
  screen interpolation, which put a click on a long edge about 6 cm off).
  `mesh.split_face` and `mesh.cut` with both sides kept now accept loops or
  paths across faces; a one-sided cut still requires one plane.
- Object mode: a sliced 1 m cube is two pieces of 6 faces. One click on the top
  face in Object mode selects all 6 faces of that half and the status reads
  "6 faces in 1 piece selected". `select.all` with `mode: object` gives 12 faces;
  invert on one piece gives the other 6; shrink drops a partial piece; grow adds
  nothing, because a slice leaves the halves with no shared edge.
- Lint sweep: `cargo build` has no warning, `cargo clippy --workspace
  --all-targets -- -D warnings` is clean, `cargo doc` with `-D warnings` is clean
  after fixing one private-item link in `split`, and `cargo fmt --all --check`
  reports no diff. `clippy::pedantic` is not part of the gate; its ~300 hints are
  mostly `cast_possible_truncation` and `must_use` across the whole workspace, so
  they stay.
- The shell tests drive only the pointer. A command-level test of the drawn belt
  lives in `simp-tools`, so the shell never calls `mesh.draw` by name.
- Review of the new shell code, with fresh eyes: one helper per job. `draw_plane`
  returns the drag state itself, `drag_pair` is the only place that decides the
  two points (so the preview and the command cannot disagree), `closed_shape`
  names the closed-shape rule once, and the preview is one `Shape::line` with its
  closing point. `DrawDrag` is `Copy`, so the frame body holds a copy and no
  borrow of `self` gets in the way. The removed pieces: `drag_points`, the second
  `match` in `finish_draw`, the per-segment preview loop, and a second colour
  constant in the slice drag. The chord test uses `perp_dot`, so it reads as math.
- A line stroke on the top face of a cube, from (-0.2, 0.5, 0.1) to
  (0.3, 0.5, 0.1): 7 faces, no boundary edge, valid. A rect drag of 0.3 m on the
  same face: 8 faces, the drawn region chosen, valid. One undo step each.
- The pointer tests run the real shell with no GPU: 1280×800, `egui::RawInput`
  events frame by frame. A click is move, press, release; a drag is press, hold
  1 s so egui ends its click window, then two moves and a release.
- Belt cut, `separate: false`: 10 faces, 12 verts, no boundary edge, one piece.
  `separate: true`: 16 verts, two islands of 5 faces each that share no corner,
  8 boundary edges, valid.
- Slice a 1 m cube through the middle with `mesh.slice`: 12 faces (8 cut sides
  plus 2 caps), 16 verts, no boundary edge, two closed parts of 6 faces, valid,
  and the upper half is the selection. A corner cut at (0.4, 0.4, 0.4) with
  normal (1, 1, 1): 11 faces, 14 verts, a 4-face corner piece and a 7-face rest.
  One undo step. A slice of a plane (an open surface) and a plane above the cube
  are refused, and the mesh is unchanged.
- A 1 m cube, square of 0.3 m drawn on its top face: 14 verts, 20 edges, 8
  faces (the top face becomes the square and two ring pieces), closed and valid.
  The square is the selection. Four corners and two bridge feet are new.
- Pull that square 0.5 m: 18 verts, 28 edges, 12 faces, no boundary edge, valid.
- A circle of 8 segments on the same face: 18 verts, 8 faces, the ring selected.
- Two adjacent cube faces pulled 0.2 m with the miter: the shared crease lands at
  (0.7, 0.7), where the two moved planes meet.
- A cut across a cube face: 7 faces. `keep: left` leaves 6 faces and opens the
  body along the cut.
- A draw with a point off its plane, a shape that leaves the surface, and a line
  that ends inside a face are all refused and leave the mesh byte-identical.

## 18. M2 tool review: bipedal gown figure as a live physical-tool test

- Plan: test the shelf and each physical rail tool once on a fresh cube, then
  build a figure from the same cube. Profile the gown with five loop-cut rings
  and scale them in place. Extrude the neck, head and cap. Select four corner
  edge loops, orbit to the back, and bevel them. Draw both arms with the command
  bar. Orbit below, draw two legs and two toes, and orbit back. Zoom in and
  model the details with physical Circle, Poly and Rect plus Push/Pull and
  Inset, then the face with two physical Circle eyes and command-bar mouth and
  nose. Frame the whole figure, lower the camera, save the document and keep a
  clean preview image.
- Fixed from the live run:
  - A floating loop bridge in `mesh/ops/split.rs` could attach both bridges to
    one closest corner and leave a face with fewer than three corners. It now
    takes two distinct free feet, with a fallback to another polygon corner.
  - Drag tools started where the pointer crossed the drag threshold instead of
    where the button went down, so small circles and rects lost their centre or
    first corner. Push/Pull, Draw, Slice and the gizmo now start from the press.
  - Push/Pull could grab a lower-index coplanar ring face instead of the drawn
    region under the pointer. `ray_hit` now prefers the selected face on a tie.
  - `ray_hit` tested a triangle fan from the first corner, so concave split
    faces covered their neighbours and stole clicks. It now intersects the face
    plane and runs a 2-D even-odd point-in-polygon test with an edge tolerance.
- Regression tests added for the two bridge feet, the circle press centre, the
  selected coplanar region under Push/Pull, and a click inside a drawn region
  beside a concave ring. Direct ray/polygon tests cover concave notches, edge
  hits, parallel rays and a tiny 1e-6 m face; the polygon normal is normalized
  so the parallel-ray tolerance does not depend on face size. Workspace check:
  210 tests pass, fmt, clippy and doc are clean. M2 live session: 16 physical
  tools and pick modes shown
  on the tour cube, then one cube becomes a 303-face, 389-vertex closed figure
  (0 boundary edges, 0 non-manifold edges, valid) with two arms, two legs and
  toes, a gown profile, medallion, belt buckle, diamond brooch, skirt panel,
  two eyes, nose and mouth.
- Artifacts: `shots/m2-gown-review.mp4` (1280x800, 15 fps, 170 s, real Xvfb
  session), `shots/m2_gown_figure.simp`, and `shots/m2_gown_figure.png`.
  The session used Mesa OpenGL on Xvfb so the ground grid renders cleanly
  without the software-Vulkan line artifacts.

## 19. Re-recorded physical-tool session: bipedal mouse in a gown with a candle

- Request: record a fresh live session where the physical rail tools and mouse
  carry the whole main-body build, not only the tour cube and small details.
  New subject: a bipedal mouse in a gown, carrying a candle in a holder.
- Fix: the Move centre-handle drag had an 8 px floor on the end radius, so a
  drag that started at the centre could not shrink a selection. `scale_drag`
  now floors only the start radius and leaves the end radius free. Test
  `a_centre_drag_can_shrink_the_selection` covers shrink and grow from the
  centre.
- Live build, all main body geometry with rail buttons and mouse drags in a real
  Xvfb window (Mesa OpenGL):
  - Shelf cube -> Move centre scale 2.375 -> Move Y axis +1.1875.
  - Five Loop cut clicks with Move centre scales shape the flared gown.
  - Extrude x3 with centre scales make the collar, neck and head block;
    Push/Pull lifts the head block.
  - Physical Circle + Push/Pull on the face make two eye buttons, a projecting
    snout, a nose cap, two ears and inner-ear rings.
  - Object select + Move Y axis raises the gown 0.85 m.
  - Draw Rect + Push/Pull make the right and left arms (orbit with right-drag
    and left side, then orbit back).
  - On the right arm top face: Circle + Push/Pull -> Move flare makes a dish
    holder; Circle + Push/Pull makes the candle; Push/Pull, Move centre scales
    and two more Push/Pull tiers taper a flame.
  - Orbit below: Draw Rect + Push/Pull make two legs; Circle + Push/Pull +
    Move flare make two rounded foot pads on the ground.
  - Save/Open dialogs only reframe the view and checkpoint the document; no
    command-bar geometry is used.
- Final model: 320 vertices, 528 edges, 210 faces, 636 triangles; 0 boundary
  edges, 0 non-manifold edges; valid. Bounds x,z -1.188..1.188, y -0.006..4.550. Foot pad radii are
  0.214 and 0.189; the candle top tapers to a 0.012 radius tip.
  Face status bar in the last frame shows `valid`, `0 boundary`, `0 non-manifold`.
- Artifacts: `shots/m2-mouse-gown.mp4` (1280x800, 15 fps, 211.7 s, 3175 frames,
  real Xvfb session with ffmpeg x11grab; dialogs only at reframe checkpoints), `shots/m2_mouse_gown.simp`, and
  `shots/m2_mouse_gown.png`.
- Checks: `cargo fmt --all --check` clean, `cargo clippy --workspace
  --all-targets --offline -- -D warnings` clean, `cargo test --workspace
  --offline` 211 passed, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace
  --no-deps --offline` clean.

## 20. Size tool

- Request: add a size tool, instead of hiding resizing on the Move tool.
- `Tool::Size` is a new rail button, `Size (S)`, with a box and diagonal arrow
  icon and the `S` hotkey. `Move (G)` now only moves along the X/Y/Z axis
  handles with round tips and has no centre handle. Select shows no gizmo. Size
  adds X/Y/Z axis handles with square tips for one-axis size and a white centre
  square for even size.
- Dragging one handle length out on a Size axis doubles that axis; dragging in
  shrinks it, clamped to 0.02..50. The centre square grows on outward radial
  drag and shrinks on inward radial drag: 48 px doubles or halves. A press
  within 2 px of the exact centre grows in any drag direction, so a shrink
  press starts a few px off centre and drags inward or across the centre. The
  status line shows the live factor, then `resized the selection`. Each gesture
  is one `mesh.transform` undo step. The snap menu now says move and Push/Pull,
  since scale drags do not snap (the same as the old centre handle).
- `Mesh::scale_verts` scales a vertex set with one factor per axis.
  `gizmo::scale_drag` uses signed radial motion with centre-press growth, and
  `gizmo::axis_scale_drag` computes the axis factor. `move_handle_at` and
  `size_handle_at` share one picker with the centre square only for Size. Move
  has a 7.2 px centre dead zone so a centre press selects instead of resizing.
- Tests: gizmo handle picking, axis scale, centre grow (including a 4 px
  outward drag), centre shrink and move centre skip; shell tests for Move
  centre no-op, Size centre grow and shrink, Size X/Y/Z axis stretch, rail
  click and `G`/`S` hotkeys.
- Live check on Xvfb with Mesa GL: shelf cube, Object select, Size rail, drag X
  square handle to 2x, then Move rail drag the Y axis handle up; undo count 3, status
  `resized the selection` and `moved the selection`, mesh stays valid.
- Checks: `cargo fmt --all --check` clean, `cargo clippy --workspace
  --all-targets --offline -- -D warnings` clean, `cargo test --workspace
  --offline` 219 passed, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace
  --no-deps --offline` clean.

## 21. Tool swap and one Draw tool

- Request: `F` swaps the current and previous tool. Draw is one tool, not five
  rail buttons; `D` selects Draw, and `D` while Draw is active swaps the current
  and previous draw type.
- `App` now tracks `previous_tool` and `previous_draw_shape`. `set_tool` updates
  `previous_tool` only on a real tool change, so pressing the active tool again
  keeps the swap pair. `swap_tool` swaps the pair, so repeated `F` toggles
  between the two tools.
- The rail has one `Draw (D)` button with a new pencil icon. Line, Rect,
  Circle, Arc and Poly moved to a contextual bottom shelf row shown while Draw
  is active; the current draw type is highlighted. `choose_draw_shape` stores
  the old type and clears path, axis and drag state. `D` in Draw swaps the types
  and stays in Draw; switching away and back keeps the current type.
- One-shot rail commands (Extrude, Inset, Bevel, Loop cut, Delete) reset the
  tool to Select after the command and keep the old active tool as previous, so
  `F` returns there and the command status stays visible. Select, Slice and
  Push/Pull now have status hints too, so `F` shows what tool became active.
- Tool keys G/S/D/F and Delete work only in Model mode. Sculpt and Paint keep
  orbit and zoom but no model tool dispatch until M4 and M5. `change_tool` owns
  previous-tool updates and optional silent reset; `set_mode` handles mode
  changes; `cancel_draw_edit` owns Draw state cleanup; `cancel_pointer_edit`
  restores the pre-drag mesh and selection for live Move/Size/PushPull drags
  before a tool or mode change, so no preview edit is left unrecorded.
  `draw_type_label` now derives from `DRAW_TYPES`, and the rail shows a small
  `F swaps tool` hint.
- Tests: rail click picks Size, Slice, Push/Pull, Draw and the shelf draw types;
  `F` swaps Move/Size and preserves the pair after clicking the active tool;
  `D` selects Draw and swaps Rect/Line and a shelf-chosen type, while Draw keeps
  its type across `F`; one-shot Extrude resets to Select with Move as previous
  and `F` returns to Move; G/S/D/F do nothing in Sculpt; `F` during a live gizmo
  drag cancels the preview, restores the mesh and adds no undo step; hints
  include Draw.
- Live check on Xvfb GL: after adding a cube and clicking the new Draw rail
  button, the shelf shows the `Draw type` row with Rect highlighted and the
  status line reads `draw (Rect): drag on a face`.
- Checks: `cargo fmt --all --check` clean, `cargo clippy --workspace
  --all-targets --offline -- -D warnings` clean, `cargo test --workspace
  --offline` 224 passed, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace
  --no-deps --offline` clean.

## 22. File picker, Save As and backups

- Request: Open needs a file picker; Save As also needs one and must be a
  button; Save must copy the current save to a backup, clear older backups to
  the new one, then save the same file with no path prompt.
- New `crates/simp-app/src/picker.rs` holds the in-app picker for Open, Save
  As and Import GLB. It lists folders first and matching files (`.simp` for
  Open/Save As, `.glb` for Import), starts in the document folder or the
  working folder, navigates with folder clicks, `Up` and `Home`, accepts a
  typed file name and shows an error inside the window for missing or wrong
  files. Save As adds `.simp` when missing and warns before replacing an
  existing file. It uses `std::fs` only, so no dependency is added.
- The picker uses `egui::Modal`, so while it is open background hotkeys,
  panels and viewport pointer edits are blocked. Escape closes it (the picker
  handles Escape itself, and `hotkeys` returns early while it is open). Its
  fields stay private behind `purpose()`, `dir()`, `name()` and `set_error()`.
- Top bar buttons are now `Undo`, `Redo`, `Open…`, `Save As…`, `Save`. `Save`
  and `Ctrl+S` save directly to `doc_path`; an untitled document opens the
  Save As picker. `Ctrl+Shift+S` opens Save As and `Ctrl+O` opens Open.
  `App::finish_picker` calls `save_to_path`, `load_path` or `import_path`,
  which return `Result` and update `doc_path`, the unsaved mark and status only
  on success. On failure the picker stays open with the error inside it, so a
  failed save or load does not lose the chosen folder or name.
- `backup_current_save` copies an existing file to `<file>.bak`, deletes older
  backups whose names start with `<file>.bak` except that new backup, and then
  `save_to_path` writes the new save. Save uses backups; Save As also backs up
  an existing target before replacing it and writes a new target with no
  backup. A first save has no backup. Unrelated files and other files' backups
  stay.
- Tests: picker unit tests cover folder-first filtering, Save As extension,
  missing-file error, Up and starting folder; shell tests cover Save with no
  path opening Save As, Ctrl+S direct save, Open/Save As buttons and chosen
  paths, Save As backing up an existing target, modal blocking of rail clicks
  and model hotkeys until Escape, failed open/save keeping the picker open with
  its error, backup of the previous save, removal of older backups, keeping an
  unrelated backup, and the Save As hover hint.
- Live check on Xvfb GL from a temp folder: Open showed `sub/` and `chair.simp`
  only, selecting `chair.simp` and Open loaded it with status `opened ...`;
  adding a cube and clicking Save wrote the file directly and left
  `chair.simp.bak` equal to the file from before the save; Save As opened with
  `chair.simp` selected and the replace warning.
- Checks: `cargo fmt --all --check` clean, `cargo clippy --workspace
  --all-targets --offline -- -D warnings` clean, `cargo test --workspace
  --offline` 235 passed, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace
  --no-deps --offline` clean.

## 23. Selection UI, Rotate tool and hollow slicing

- Request: add the selection UI and Rotate tool, make hollow bodies slice cleanly
  and make a drag cut through the whole body, and fix the stale save notes in
  `AGENTS.md`.
- Selection UI: the Model shelf and right panel now show `All`, `Invert`,
  `Grow`, `Shrink`, `Linked`, `Loop`, `Ring` and `Clear`; each calls the matching
  `select.*` command (`All` passes the current pick mode name). The shelf uses
  compact spacing so all eight fit beside the primitives and snap picker at
  1280 px. The Select tool now supports box selection: drag draws a preview
  rectangle and on release selects projected centres (face centroid or whole
  linked island in Object mode, edge midpoint, vertex), clearing unless Shift
  is held. Tool or mode changes cancel the box.
- Rotate tool: `Tool::Rotate` on the rail with `Icon::Rotate` and hotkey `R`.
  `gizmo.rs` adds `ring_point`, `rotate_handle_at` and `rotate_drag`; rings use
  a right-handed `u × v = axis` basis, picking projects 64-segment rings to the
  screen, and dragging intersects the pointer ray with the ring plane with a
  screen-angle fallback near edge-on. The drag sums the angle step between the
  last and current pointer rays, so one gesture can turn past 180°.
  `Mesh::rotate_verts` rotates selected vertices about the selection centre
  with `Quat::from_axis_angle`; the drag shows live degrees, commits one undo
  step as `mesh.transform`, and reports `rotated the selection`.
  `mesh.transform` also accepts `rotate: [x, y, z]` degrees (Euler XYZ).
- Hollow slicing: `cap_regions` groups seam rings by planar containment. A
  region with no holes keeps the single n-gon cap; a region with holes is
  triangulated by `triangulate_cap` (outer CCW, holes CW, visible bridge to the
  outer loop, ear clipping with repeated bridge corners dropped) and the
  triangles are reversed for the upper half. Each half still gets its own seam
  copy. Slice drags use the infinite plane through the eye and both drag rays,
  so a short drag inside the silhouette cuts the whole body.
- Selection overlay fix: after an angled hollow slice, epaint's feathered
  convex-polygon path normals blew up on a thin projected cap triangle and
  filled the whole viewport with orange. `draw_selection` now fills selected
  faces with an untextured `egui::Mesh` triangle fan and draws face outlines as
  separate line segments, with a regression test that tessellates the overlay
  and checks every vertex stays in the viewport.
- Tests: selection buttons on the shelf, shelf button actions for all eight
  commands, selection box small and whole-body drags in every pick mode plus
  the additive no-hit case, R hotkey, Rotate ring drag with expected corner
  rotation and one undo step, a rotate drag past a half turn, gizmo ring
  picking and drag angle on all axes, mesh and command rotation, hollow cube
  slice (two connected closed halves, 18 faces each, cap area 0.75), hollow cube
  with round cavity, two cavities, nested island and an angled cut, short slice
  drag through the whole cube, hollow-body slice drag, and hollow-slice
  selection overlay bounds.
- Checks: `cargo fmt --all --check` clean, `cargo clippy --workspace
  --all-targets --offline -- -D warnings` clean, `cargo test --workspace
  --offline` 252 passed, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace
  --no-deps --offline` clean.
- Live check on Xvfb GL: opened a cube file, clicked `All` on the shelf and
  dragged the Y ring, which rotated the cube with status `rotated the selection`
  and one `mesh.transform` step; switched to Select, clicked `Clear` and dragged
  a box, which selected all 6 faces. Opened a hollow cube file, clicked Slice and
  dragged a short line inside its silhouette: status showed 32 verts, 64 edges,
  36 faces, 56 tris, 0 boundary, 0 non-manifold and `valid`, with the upper half
  selected and the overlay kept to the viewport.

## 24. Shelf wrap at 720 px and icon-only selection setting

- Request: fix the shelf at the 720 px minimum window width so all selection
  buttons stay reachable, add a focused check for it, and add a settings option
  to reduce the selection buttons to just icons.
- Shelf fix: `Model` mode uses `ui.horizontal_wrapped` at every width with
  small gaps instead of vertical separators, and the panel has a 40 px minimum
  height and grows to fit its rows. All primitives, Object/Vertex/Edge/Face,
  snap and the eight selection buttons sit in two rows at 720 px and one row at
  1190 px, with no blank band. `model_shelf` returns its choices and
  `App::shelf_rect` records the panel rect for tests.
- Settings: the right panel has a `Settings` section with the `Icons only for
  selection buttons` checkbox (`selection_icons_only`, off by default; saved
  since §25). `App::selection_buttons` draws them for the shelf and panel
  through `selection_button`, which picks `small_button` or the inline 22 px
  icon button. The icon button registers
  `WidgetInfo::labeled(Role::Button, true, label)` for assistive tech and gets
  Space/Enter activation from `Sense::click` focus. Hover text shows the action
  name and hint; the hit label stays the action name. New icons: `Icon::All`,
  `Invert`, `Grow`, `Shrink`, `Linked`, `Loop`, `Ring`, `Clear`. The right
  panel is inside a vertical `ScrollArea` so settings and selection buttons
  stay reachable at the 480 px minimum height.
- Tests: `Window` now takes a chosen screen size (`with_cube_at`,
  `new_at_with_settings`, `with_cube_at_settings`).
  `the_shelf_keeps_all_selection_buttons_reachable_at_720_px` sweeps 720, 900,
  1190 and 1200 px at 480 px height. At each width it checks every selection
  button rect is inside both the shelf and the window, checks no two buttons
  overlap, checks the 720 px shelf has at least two rows, checks All and Clear
  still click at 720 px, checks the icon-only layout fits at 720 px, and checks
  the shelf is shorter at 1190 px than at 720 px (auto height, no blank band).
  `the_settings_option_turns_selection_buttons_into_icons` clicks the checkbox
  in the right panel, checks the eight labels are no longer painted as text,
  checks both shelf and panel buttons are 22 px icons, clicks the shelf All
  icon, then turns the setting off and checks the labels return.
- Checks: `cargo fmt --all --check` clean, `cargo clippy --workspace
  --all-targets --offline -- -D warnings` clean, `cargo test --workspace
  --offline` 254 passed, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace
  --no-deps --offline` clean.
- Live check on Xvfb with Mesa GL, window resized to 720x480: the default shelf
  showed two rows with all eight selection buttons visible; after `N` opened
  the right panel, a click on `Icons only for selection buttons` showed the
  eight icon buttons on the shelf and in the right panel, with the checkbox
  ticked. The 1190x480 capture showed a single wrapped row with no blank band.

## 25. Remember the icons-only selection setting

- Request: remember the `Icons only for selection buttons` setting between
  launches so it does not need to be turned on again each time.
- Persistence: new `crates/simp-app/src/settings.rs` holds `Settings`,
  `settings_path`, `load_settings`, `store_settings` and the private
  `config_root_from` helper, using only `std` and `serde_json`. Simp v1 is Linux
  only, so the file is
  `$XDG_CONFIG_HOME/simp/settings.json` when that variable is absolute, else
  `~/.config/simp/settings.json`; a relative `XDG_CONFIG_HOME` is ignored. A
  missing, unreadable, broken or wrongly typed file gives the defaults. `App`
  keeps one `settings: Settings` value and its `settings_file`; `App::new`
  loads the file before `App::start_with`. On a checkbox change
  `App::save_settings` calls `store_settings`, which creates the folder, writes
  the JSON to a temp file in the same folder and renames it into place. A write
  error rolls the checkbox back to its previous value and shows `could not save
  settings: ...` in the status line. Tests use a temporary file through
  `Window::new_at_with_settings` / `with_cube_at_settings`, so the real config
  folder is never touched.
- Tests: `the_icons_only_setting_is_remembered_between_launches` clicks the
  checkbox in a first shell, checks the JSON file and load result, starts a
  second shell from the loaded settings and checks the shelf starts as icons,
  turns the setting off and checks the third launch starts with labels.
  `a_failed_settings_write_rolls_the_checkbox_back` points the settings file
  under a file so the write fails, checks the checkbox stays off, the status
  line has the error and the labels stay. `settings::tests` covers the XDG and
  HOME folder rules (including a relative `XDG_CONFIG_HOME`), missing, broken
  and wrongly typed files, a store/load round trip with exact JSON, and
  write/rename errors leaving no temp file.
- Checks: `cargo fmt --all --check` clean, `cargo clippy --workspace
  --all-targets --offline -- -D warnings` clean, `cargo test --workspace
  --offline` 259 passed, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace
  --no-deps --offline` clean.
- Live check on Xvfb with Mesa GL at 720x480 and `XDG_CONFIG_HOME` pointed at a
  temp folder: the first launch opened the panel, clicked `Icons only for
  selection buttons`, and wrote `{"selection_icons_only":true}` to
  `simp/settings.json` through the temp file and rename. The second launch
  opened the panel with the checkbox already ticked and the shelf and panel
  showing icons, with no click needed.

## 26. Review of the shelf wrap and icon-only selection setting

- Request: review the shelf wrap and icon-only selection setting with fresh
  eyes, switch to a better approach where there is one, simplify the code,
  remove unneeded cases and keep the checks green.
- Shelf: removed the 1200 px `SHELF_WRAP_BELOW` threshold, the exact 40 px wide
  height and the two `horizontal` / `horizontal_wrapped` branches. The Model
  shelf now always uses `ui.horizontal_wrapped` with 4 px gaps instead of
  separators, and the panel uses `min_size(40.0)` so a single row keeps the old
  40 px height and extra rows grow as needed. `model_shelf` reads `tool`,
  `draw_shape` and settings from `App` instead of taking them as parameters.
  Wide §24 geometry is kept, so the miter drag test still passes unchanged.
- Icons: `paint_icon_button` now takes `label: Option<&str>`; `None` centers the
  16 px icon and drops the text. That removed `paint_button_box` and
  `icon_only_button`; `selection_button` builds the 22 px icon button inline.
  `App::selection_buttons` draws, records hits and returns the clicked action
  for both the shelf and the right panel, and `App::settings_checkbox` owns the
  checkbox and its rollback on a failed save.
- Settings: removed the unneeded `Platform` enum, macOS and Windows folder
  cases and the Windows rename special case, because Simp v1 is Linux only.
  `settings.rs` now has one private `config_root_from` helper for the XDG/HOME
  rule, called from `settings_path`, and keeps only `Settings`, `SETTINGS_FILE`,
  `settings_path`, `load_settings` and `store_settings` as the module surface
  used by `main.rs` and tests. `interaction_tests` has one
  `icons_only_toggle` helper for the repeated checkbox lookup.
- Tests: the 720 px sweep still checks 720, 900, 1190 and 1200 px for shelf and
  window containment and non-overlap, says the 720 px shelf has two rows and the
  1190 px shelf has one row, checks the shelf grows only for extra rows and
  checks icon-only fit at 720 px. `settings::tests` now checks the XDG/HOME
  rules instead of three platform branches. All 259 tests pass.
- Live check on Xvfb with Mesa GL: 720x480 capture showed two wrapped shelf rows
  with all eight selection buttons visible; 1280x800 capture showed one 40 px
  row with the same controls in order.

## 27. Cloth shells

- Request: make shells convertible to cloth so they can rest on objects; test it
  with the default cube minus its bottom face and a circle on each of two
  opposing sides, falling onto a sphere.
- Shell model: `crates/simp-core/src/cloth/` defines a shell as a connected
  face island with a boundary edge; a closed island is a fixed object. No cloth
  tag or state is stored in the file. `cloth.convert` sorts islands this way,
  and `cloth.settle` treats every open island as cloth and every closed island
  as an object.
- Conversion: `convert(mesh, selected, resolution)` takes the open islands that
  hold the selected faces, or every open island when no face is selected. It
  triangulates each cloth face with ear clipping (concave n-gons included),
  then splits every edge longer than `resolution` at its midpoint and splits
  triangles to share those points, without T-junctions. Default geometry uses
  `DEFAULT_RESOLUTION` 0.12 m; resolution is clamped to 0.05..2.0 m and more
  than 20,000 cloth triangles is refused. Untouched faces keep their order;
  vertices are compacted; the mesh is built through `validate::check`; the new
  cloth triangles are selected. Closed pieces are untouched.
- Simulation: `settle(mesh, options)` runs position-based Verlet with explicit
  velocities and fixed base step `DT` 1/240 s. Defaults (`ClothOptions`) are
  gravity 9.81, thickness 0.02 m, iterations 8, damping 0.985, friction 0.5,
  seconds 6, rest speed 0.05 m/s. A base step splits into adaptive substeps
  (at most 256) when predicted cloth travel is more than half the contact gap
  (`SUBSTEP_TRAVEL`), so fast drops cannot skip object triangles. Distance
  constraints cover every triangle edge; there is no bending constraint, so the
  cloth folds freely and hangs from its support instead of holding its original
  box shape.
- Collision checks more than vertices. Closed object islands are triangulated,
  flipped outward if their signed volume is negative, and stored in a dense
  grid of base-relative cells with fixed cell and triangle insertion order, so
  runs repeat exactly. Each substep caches nearby object triangles for every
  cloth triangle (reach 1.5 × thickness, leaving half the contact gap as
  refresh margin). If a cloth vertex moves farther than
  that reach minus thickness in any axis since the cache was built, the cache
  rebuilds before the next collision pass. The check compares cached vertex
  positions, not every triangle box: a triangle box can only grow past the
  margin when one of its vertices moved past it. This is conservative and much
  cheaper on every solver iteration; a large move inside a face pass is caught
  at the next iteration, so a new contact can wait one solver iteration. Every
  solver pass then runs a point
  pass: each cloth vertex closer than `thickness` to the nearest object
  triangle is pushed out along the contact normal. A face pass checks every
  cloth triangle against its cached object triangles: it detects triangle
  crossings (cloth or object edges through the other triangle), object corners
  inside or within `thickness` of a cloth face, and cloth-edge/object-edge
  pairs within `thickness`. Box checks skip object corners and edge pairs that
  are more than `thickness` away before the closer tests run, and an object
  triangle that stays more than `thickness` clear of the cloth plane is skipped
  too (with a small round-off margin). A contact moves
  only the cloth corners that carry it; object corners against cloth faces and
  edge pairs catch small objects
  whose vertices are far from any cloth vertex, and edge pairs catch contacts
  that miss both triangles' corners. Cloth corners against object faces stay
  covered by the point pass. A cloth vertex that starts deeper than `thickness`
  inside a closed object is pushed to the nearest surface before constraints
  are solved. A buried cloth triangle is recovered when every corner lies
  behind a face plane by more than `thickness`. A convex object (up to 1024
  triangles) uses the nearest such face when the centroid is inside every face
  plane. Any other object tries its overlapping candidate faces first, then
  every face unless the centroid is in front of an overlapping face plane.
  During the face pass, the centroid-in-front check is tracked early, and the
  face-plane tests run only when no shallow contact was found. Contact
  friction removes normal speed and damps tangent speed once per substep. Rest
  is 24 base steps under `rest_speed`, at least 0.4 s; steps stop at `seconds`
  otherwise. Only cloth vertex positions
  change; topology and object vertices stay fixed. Setup is separate from
  solving: `prepare(mesh, options)` validates settings and builds a
  `ClothSetup` with recovered particle positions, cloth triangles, structural
  constraints, fixed object triangles/normals, collision bounds and the
  collision grid. The setup exposes read access to this shared data and
  `write_back`. `solve` runs the CPU solver on the setup, keeping candidate
  cache scratch local, and updates setup positions; `settle` is prepare, solve,
  then write back, so a GPU solver can share setup without changing CPU
  results. `ClothReport` returns cloth
  vertices, cloth faces, object faces, steps, seconds, resting, contacts and
  max speed. Invalid settings or missing shells are refused before changes:
  damping and friction must be in 0..=1, iterations in 1..=32, thickness,
  seconds and rest speed above zero, and all numbers finite. The edge table is
  ordered, constraint lists are built in fixed order, and grid/candidate order
  is fixed, so the same input gives the same result.
- Commands and UI: `simp-tools` registers `cloth.convert` (optional
  `resolution`, default 0.12) and `cloth.drop` (no params). Both use
  `Document::edit`, so a failure keeps mesh, selection and history unchanged and
  undo works. `cloth.drop` returns an error when the cloth does not rest in
  time (for example with no closed object under it), so a failed drop rolls
  back and is visible in the status line instead of silently succeeding. The
  right panel (`N`) adds a `Cloth` section above the changing report text with
  `Make cloth` and `Let fall`, each with a hover hint and hit rect for tests.
  The panel does not shift those buttons when counts change. Success status
  says `cloth is ready; press Let fall to drop it` or `cloth rests on the closed
  objects`.
- Test scene and tests: the core helper builds the default 1 m cube, deletes
  its bottom face, draws an 8-segment circle of radius 0.25 on the ±X faces and
  deletes both regions, translates the shell up 1.1 m, combines it with
  `icosphere(0.35, 2)` (closed) and converts and settles. It checks validation,
  unchanged topology, fixed sphere vertices, one open cloth island, resting,
  contacts, object face count, no penetration (minimum cloth vertex radius at
  least 0.35), cloth radius over 1.0 from hanging sides, top near sphere top
  plus thickness, and a low point under -0.5. With default settings the
  converted shell has 1763 cloth vertices and 3432 cloth faces and rests before
  the 6 s limit, with contacts, resting true, no penetration and the sides
  hanging below the sphere.
  `a_reversed_solid_still_supports_cloth` covers inverted cube winding;
  `converting_a_shell_adds_cloth_triangles_and_keeps_objects` and
  `a_closed_solid_is_not_a_shell` cover conversion, invalid settings and
  refusals. Collision coverage adds `cloth_edges_catch_small_object_edges` (a
  direct edge-to-edge contact with every triangle vertex far from the other
  triangle), `small_objects_under_face_interiors_hold_cloth` (a 0.3 m sheet
  held by a 0.08 m closed cube under its face interiors while every sheet
  vertex stays over 0.1 m from the cube, which vertex-only collision misses),
  and `a_fast_drop_does_not_tunnel_through_a_thin_object` (gravity 600 m/s²
  from 0.7 m onto a 0.04 m thick closed plate, where a base step moves farther
  than the plate plus both contact gaps without adaptive substeps). Deep
  recovery adds `a_cloth_triangle_inside_a_solid_is_pushed_out` (a triangle at
  the centre of a 0.2 m cube is pushed clear of every face),
  `a_large_buried_triangle_recovers_to_its_nearest_face` (a buried triangle
  with one corner overlapping the +X face box recovers through the nearer +Y
  face) and
  `a_cloth_shell_starting_inside_a_solid_is_pushed_out` (a 0.06 m sheet starts
  inside a 0.2 m cube and no cloth vertex remains inside after settling).
  `a_large_solver_correction_refreshes_the_candidate_cache` moves a cloth
  triangle past the cache safe margin onto an object, checks that the cache
  sees the move, rebuilds, and confirms collision catches the triangle.
  `the_cache_refreshes_when_only_the_last_vertex_moves_past_the_margin`
  checks that one moved vertex triggers a rebuild and the new snapshot is
  saved. `the_cache_refreshes_when_a_vertex_moves_inside_its_triangle_box`
  checks the safe early refresh when a vertex moves past the margin without
  changing the triangle box. `prepared_setup_matches_settle_after_cpu_solve`
  builds a setup, checks its particle, constraint, object and collision grid
  data, and checks that the report and written mesh match `settle` for a
  resting sheet, a fast drop with adaptive substeps, and a sheet starting
  inside a cube with deep recovery.
  `the_solver_refreshes_the_cache_after_a_forced_large_correction` uses an
  internal solver hook to compress a 1 m x 0.3 m strip near a 0.2 m cube
  inside `settle`. With one solver iteration, structural constraints stretch
  the strip over the cube. The strip vertices stay far from the cube, so only
  the face pass can catch it. The test fails with zero contacts when the cache
  refresh call is removed or moved before the constraints.
  `a_top_hole_shell_drapes_over_a_larger_sphere` gives the shell a 0.2 m top
  hole and drops it on a 0.5 m sphere (the hole is smaller than the sphere). It
  checks resting, contacts, no penetration, top height, no flared sides and
  lowest vertices hanging nearly vertical from the sphere edge: the lowest
  vertex sits at horizontal radius about 0.54 m and the lowest 10% average
  about 0.52 m, close to the 0.5 m sphere edge plus thickness. The tools test
  `cloth_commands_convert_and_drop_the_cut_cube_on_a_sphere` checks registry
  calls, undo, a closed cube refusal and a free shell drop that does not rest
  and leaves the document unchanged. The app test
  `the_cloth_controls_convert_and_drop_the_cut_shell_on_a_sphere` clicks both
  panel buttons through the test window and checks the mesh and history.
- Checks: `cargo fmt --all --check` clean, `cargo clippy --workspace
  --all-targets --offline -- -D warnings` clean, `cargo test --workspace
  --offline` 278 passed, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace
  --no-deps --offline` clean. After the collision and recovery reviews, the 17
  cloth tests take about 11 s in the dev profile (about 45 s before) and the
  release top-hole drape test takes about 11 s (about 34 s before).
- Live check on Xvfb with Mesa GL at 1280x800: captures of the converted test
  scene before and after the drop showed the cut shell above the sphere, then
  the cloth draped over the sphere and hanging around it, with 1925 vertices,
  5676 edges, 3752 faces (3752 tris), 96 boundary edges, 0 non-manifold edges,
  0 n-gons and valid. The right panel buttons and the cut/drop workflow are
  covered by the app test; the live capture used the default hidden panel.
- Video: `shots/cloth-collision-demo.mp4` records the real app on an isolated
  Xvfb display. It shows the cut shell converted and dropped onto a 0.14 m
  sphere, then a 0.4 m sheet converted and dropped from 3 m height (a 2.2 m
  fall) onto a 0.05 m post. Both results rest on the small object; the post
  stays visible under the sheet.
  The file is H.264, yuv420p, 1280x800, 30 fps, 28.1 s, with captions and a
  closing title.
- Top-hole drape video: `shots/top-hole-sphere-drape.mp4` shows the converted
  cloth shell (4,224 triangles, 0.12 m spacing) with a 0.2 m top hole above
  `icosphere(0.5, 2)`, then 15 settling poses from 0.30 to 3.64 s (resting at
  3.64 s, 414 contacts), followed by a 7 s zoomed orbit of the settled drape.
  The orbit shows the cloth sides hanging nearly vertical around the sphere.
  Frames come from the live app on an isolated Xvfb display with Mesa GL. The
  file is H.264, yuv420p, 1280x800, 30 fps, 17.3 s (518 frames), with a title
  card and captions.

## 28. Hair and fur

- Request: add low-poly hair and fur to SIMP. Grow guide strands on selected
  faces, groom them with brushes, draw them in the viewport, and save and
  export them with the object.
- Scope: in v1 as milestone M7b (6 days, after M7 and before M8). It adds a
  fifth Hair mode tab and one `hair` layer per document.
- Status: see §13. Pending hair rig/skin weights and pose deformation wait for
  M5b; card shader, Bevy example and `simp check --card` wait for M7; MCP
  stdio transport waits for M6.
- Model: hair is a separate editable layer beside the half-edge mesh. Each
  strand is a guide polyline with `segments + 1` points from a root on the
  surface to a tip. Files store guides and settings, not ribbon triangles;
  ribbons rebuild from guides in fixed order. One guide draws one ribbon.
  Child strands interpolated from guides are backlog. Hair does not change
  mesh topology and is not part of `validate::check` manifold counts.
- Settings and limits: grow count 256 (1..=1024), `segments` 5 (2..=8),
  `length` 0.2 m (0.01..=2.0), `width` 0.008 m (0.002..=0.05), `curl` 0
  (0..=1), `seed` 0, colour `#3b2a1e` (sRGB hex), roughness 0.6 (0..=1). All
  numbers must be finite and in range; bad settings are refused before any
  change. Total guides stay at or below 1024; a Grow that would pass the cap is
  refused. One ribbon has `2 * segments` triangles, so the cap of 1024 guides
  at 8 segments is 16,384 hair triangles. The status line and `simp check`
  count hair triangles with mesh triangles.
- Root scatter: `hair.grow` uses the selected faces, or every face when no face
  is selected, with the current settings. Faces are triangulated with the same
  ear-clipping helper as cloth conversion, so concave faces work. Roots are
  area-weighted, stratified samples in fixed face order using a seeded xorshift
  and a low-discrepancy pair. The same mesh, selection, settings and seed give
  the same roots. The sample index starts at the current guide count, so a
  second Grow on the same faces extends the pattern instead of stacking the
  same roots. Each root stores its position and surface normal in object space.
  A new guide starts straight along the normal; hair has no gravity or
  simulation. Grow uses the selected faces exactly; X/Y/Z symmetry mirrors
  brush dabs, not Grow.
- Grooming: Hair is a fifth mode tab (`5`). Rail tools are Comb, Clump and
  Trim; Shift with Comb or Clump smooths guide points. The bottom shelf shows
  radius, strength, falloff and X/Y/Z symmetry; the right panel has Grow, Clear
  and the hair settings. Each stroke uses dabs at 0.3 × radius spacing and is
  one undo step through `hair.stroke`.
  - Brush hit: cast the pointer ray and pick the guide segment nearest to the
    pointer in screen space within 10 px, then the nearest point on that
    segment. The brush affects guide points within `radius` metres of that hit
    point. The drag plane passes through the hit point across the camera ray,
    and the drag vector is the pointer drag projected onto that plane. If no
    guide is within 10 px, the dab does nothing. This lets brushes groom hair
    that hangs outside the mesh silhouette.
  - Comb moves guide points along the drag vector. Weight is zero at the root
    and grows toward the tip with the falloff curve. Shift smooths the moved
    guide points.
  - Clump pulls guide points under the brush toward the guide tip picked at
    the press, strongest at the tips. Shift smooths the pulled points.
  - Trim cuts each affected guide at the hit point along arc length. The kept
    part is resampled evenly by arc length back to `segments + 1` points, so
    every guide keeps its fixed triangle count. A cut inside the first segment
    is skipped, so every guide keeps at least one segment.
  - A guide root never moves.
- Ribbons: each guide becomes a double-sided triangle strip. The root tangent
  is `normalize(p1 - p0)`, or the root normal when that is zero. Root side is
  `normalize(tangent × root_normal)`; when that is zero (a straight guide along
  the normal), side is `normalize(tangent × least_aligned_world_axis)`. Along
  the guide, side is the previous side projected across the current tangent
  and normalized; if that is zero, the previous side is kept. Strip normal is
  `normalize(side × tangent)`, or the previous normal when zero. The order and
  signs are fixed, so straight and bent guides get the same frame on every
  run. Width tapers from `width` at the root to 0.2 × `width` at the tip,
  split evenly around the centre. `curl` shifts the centre sideways by
  `curl * 0.15 * length * sin(2π t)` along the side vector, one full wave for
  `t` from 0 to 1. The strip has smooth normals, two triangles per segment and
  no caps. Hair uses one solid PBR material (base colour and roughness),
  drawn with back-face culling off. The hair draw path reuses the mesh shader
  with a double-sided variant that flips the normal when `front_facing` is
  false; GLB marks the material `doubleSided`. No new shader file, texture or
  dependency is needed. The ribbon buffer rebuilds only when guides, settings,
  or colour change; pose change joins when M5b lands. Guide lines and the brush
  ring draw in the overlay
  while Hair mode is active.
- Commands and UI:
  | Id | Params | Preconditions | Undo |
  | --- | --- | --- | --- |
  | `hair.grow` | `count` 1..=1024 (default 256) | mesh has faces with area; total guides after Grow ≤ 1024 | snapshot |
  | `hair.stroke` | `tool` comb/clump/trim; `radius` 0.005..=1.0 m (0.08); `strength` 0..=1 (0.5); `falloff` smooth/sphere/sharp/linear/constant (smooth); `smooth` bool (false); `symmetry` X/Y/Z bools (false); non-empty `dabs` of hit point, drag vector and guide index | hair has guides | snapshot |
  | `hair.set` | `length` 0.01..=2.0 m (0.2); `width` 0.002..=0.05 m (0.008); `segments` 2..=8 (5); `curl` 0..=1 (0); `seed` u32 (0); `color` `#rrggbb` (`#3b2a1e`); `roughness` 0..=1 (0.6) | none; empty layer allowed | snapshot |
  | `hair.clear` | none | hair has guides | snapshot |
  All use `Document::edit`, so a failed command leaves mesh, hair and history
  unchanged. `hair.set` leaves roots fixed: a new `segments` resamples every
  guide evenly by arc length, a new `length` scales every guide from its root,
  and other fields rebuild ribbons or material. A new `seed` affects only later
  Grow calls. The right panel `Hair` section shows the grow count, colour,
  roughness, seed, Grow, Clear, and the guide, ribbon and triangle counts.
  Every command
  has a `TOOLS.json` schema, a generated `MANUAL.md` line, a CLI/MCP dispatch
  test and inventory coverage; a recipe grows and combs hair on a sphere.
- Save and undo: `Document` carries `hair: Hair` beside the mesh and selection;
  its edit path and history snapshots include hair, so undo and redo restore
  guides, settings and colour; one stroke is one step. `.simp` adds optional
  `hair` (`#[serde(default)]`) to the flat JSON next to `positions` and `faces`;
  the M5 zip container carries the same field in `doc.json`.
  Version 0 files load with an empty hair layer. `VERSION` becomes 1 so older builds refuse a file that may
  hold hair instead of saving it without hair. Autosave and backups use the
  existing path.
- Placement and rig: hair lives in object space. Built: whole-object Move,
  Size and Rotate apply the same pivot, offset, rotation and scale to every
  guide point and root normal; root normals rotate, use the inverse transpose
  under a non-uniform scale, and stay unit length. `mesh.transform` does this
  when the selection covers every mesh vertex. Partial mesh edits do not move
  roots or guides, so re-grow or trim after a large surface edit; roots do not
  re-bind to edited topology. Pending (M5b): when a rig exists, each ribbon
  vertex copies the skin weights of the nearest surface point at its root;
  viewport pose deformation uses those weights on the CPU, and GLB export
  writes `JOINTS_0`/`WEIGHTS_0`, so hair moves with the head. Hair has no
  secondary motion.
- Export and check: built with the shared `bake::bake` step. GLB appends hair
  ribbons as a second mesh and primitive with a double-sided PBR material
  (`baseColorFactor`, `roughnessFactor`); OBJ + MTL adds hair triangles and a
  `Hair` material; the imposter card bakes hair into the atlas. `simp check`
  reports guides, ribbons, hair triangles and total triangles, and checks
  topology, face planarity, flipped/inside-out/zero-volume shells, loose
  vertices, empty scenes, finite data and zero-area mesh/hair triangles. It
  does not require hair ribbons to be a closed manifold. GLB hair skin data
  (`JOINTS_0`/`WEIGHTS_0`) waits for M5b.
- Determinism and tests: face order, guide order, strand order and ribbon
  vertex order are fixed, so runs and exports repeat. Built tests cover seeded
  Grow counts, repeatability and a second Grow extending the pattern on a cube
  face and a concave face; selection fallback to the whole object; Grow past
  the cap and bad settings refused with nothing changed; roots on the surface
  and normals outward; ribbon count `2 * segments`, taper, curl and finite
  frames for straight and bent guides; root-fixed Comb, Clump, Trim and Shift
  smoothing; Trim keeping `segments + 1` points; hair brush picking outside the
  mesh silhouette; symmetry; one undo step per stroke; undo/redo of hair;
  `.simp` round trip and version 0 load; GLB/OBJ/card bake and material tests;
  imposter bake with hair; `simp check` totals and failure cases; command docs
  inventory, interface status and 720 px Hair layout; and
  `max_hair_layer_rebuilds_and_draws_at_60_fps` in `hair_render.rs`, which
  builds 1024 guides × 8 segments (16,384 triangles), asserts ribbon rebuild
  ≤ 16.67 ms and visible hair pixels, and times 60 frames at 1280×749 in
  ≤ 16.67 ms/frame on hardware adapters. GLB/OBJ/card/check focused tests pass
  (387 workspace tests total). Rig, skin weight and pose tests wait for M5b.
- Limits: no strand simulation, wind, collision or secondary motion; no alpha
  cards or hair textures; no child strands between guides; one hair layer per
  object; hair does not re-bind to mesh edits. These are backlog.

## 29. Edge and vertex pick wiggle room

- Request: give selectable items a slight highlight as the mouse gets close
  enough to select them, and give vertices and edges some extra distance from
  the pointer for easier selection. Faces stay as they are.
- Picking: `PICK_REACH` = 22 px screen-space distance for vertices and edges
  (was 14.4 px through `REACH * 1.6`). In Edge and Vertex modes the nearest
  edge or vertex is searched on the face under the pointer, or across the whole
  mesh when the pointer is just outside the silhouette; clicking there still
  picks within reach instead of clearing the selection. Click and hover share
  `pick_target`, so the highlight always matches the click. The nearest edge or
  vertex within reach gets a slight translucent amber `PICK_HOVER` highlight
  (3 px line or 5 px dot) before the click, drawn under the selection. Hover
  is hidden while dragging and in Draw, Slice and Push/Pull. Face and Object
  picking do not change.
- Tests: `edge_and_vertex_picks_have_wiggle_room_and_hover_highlights` checks
  the edge hover line and an 18 px edge click on the top face, no highlight or
  click 24 px away, no highlight in Draw mode, and a silhouette vertex
  highlight and click 10 px outside the mesh footprint; it also checks Face
  mode shows no pick highlight and clears on a near-silhouette miss. Existing
  face and pick-mode tests still pass. Live Xvfb checks at 1280×800 showed the
  vertex dot and edge line highlights in Vertex and Edge modes.
- Review: `nearest_edge`/`nearest_vert` return only the picked id and
  `draw_pick_hover` checks both targets without a duplicate mode match. No
  behavior drift found.
- Checks: all five pass with 549 tests.

## 30. Import Reference Sheets

- Request: add a turnaround modeling option called `Import Reference Sheets`
  to import front, side and back images, scale them as reference with their
  bottoms level with the floor (y = 0), and add a transparency level option in
  the Settings menu.
- UI: the right panel, directly under the object name at the top, has the
  `Import Reference Sheets` button. It opens the `reference_ui` modal with one
  row each for Front, Side and Back (`Choose…`, `Clear`), a shared `Sheet height`
  field (0.05..=100 m, default 1.0 m), the note `Every sheet keeps its bottom on
  the floor.`, and `Clear all` / `Close`. Every new button and control uses
  `hover_hint`; the dialog is modal, and `hotkeys` returns early while it is
  open. `Choose…` opens the picker with `Purpose::ReferenceImage` (PNG/JPEG,
  title `Choose reference image`, action `Use image`). A good file returns to
  the dialog, a cancel returns to the dialog, and a decode error keeps the
  picker open with the error.
- Sheets (`crates/simp-app/src/reference.rs`): `ReferenceSheets`,
  `SheetSlot::{Front, Side, Back}`, `reference_alpha`. The shared height sets
  every sheet; width = height × image aspect. Bottom corners sit at y = 0 and
  the sheet is centred on the origin. Front faces +Z on z = 0, Side faces +X on
  x = 0, Back faces -Z on z = 0; image UVs keep each image unmirrored. A sheet
  draws only when the camera is on its facing side, `normal.dot(to_eye) >
  to_eye.length() * 0.05`, hiding far-side and nearly edge-on sheets (no front
  or back ghost line in a side view). Images decode with the direct `image`
  crate (`png` and `jpeg` features only) to egui textures, applying EXIF
  orientation so rotated phone JPEGs show upright with the right shape; sheets
  are app-only and not saved in `.simp` files.
- Rendering and transparency: `ReferenceSheets::draw` paints egui textured
  meshes in `viewport_ui` right after the GPU viewport and before mask, hover,
  selection and gizmo overlays. The tint is
  `Color32::from_white_alpha(reference_alpha(transparency))`, where
  transparency 0% is solid (alpha 255), 50% is alpha 128 and 100% is
  invisible. `Settings.reference_transparency` defaults to 50, is saved as
  JSON key `reference_transparency`, and is clamped on load; the Settings modal
  has a `Reference sheets` section with a `transparency` slider 0..=100% and a
  hover hint.
- Tests: 4 unit tests in `reference.rs` cover load/names/errors, JPEG decode
  and EXIF orientation rotation, floor/aspect/unmirrored orientation and
  face-camera culling per slot, and alpha plus tinted mesh draw; picker test
  covers PNG/JPEG matching and a wrong file; settings tests cover the default,
  JSON round trip and clamping; app test
  `reference_sheets_import_scale_floor_transparency_and_clear` covers the
  visible button, dialog controls and hover hints on every Choose/Clear/Clear
  all/Close control, picker flow and bad decode, scaled 2:1 projected corners
  standing on y = 0, default alpha, 0% solid, 100% hidden, Clear all, and the
  Settings transparency slider hint.
- Audit follow-up: `load` now applies JPEG EXIF orientation (a rotated phone
  JPEG would have loaded sideways with the wrong aspect); added a real JPEG
  decode and orientation unit test, explicit error when no reference slot is
  pending, a single match for sheet corners and normal, fixed the stale picker
  module doc, and hover-test every new dialog control. Sheets remain an overlay
  drawn over the 3D view with no depth test (intentional for a see-through
  reference).
- Checks: all five pass with 549 tests.

## 31. File picker icon view and preview pane

- Request: make the file picker more comprehensive. Replace the flat/tree-style
  list with a proper icon view, add a preview window, and use image previews as
  the icons of images.
- Icon grid (`crates/simp-app/src/picker.rs`): one folder at a time in a
  scrollable `horizontal_wrapped` grid of 88×102 tiles (56 px icon area, 2-line
  truncated name). Folders sort first with a painted amber folder icon;
  `.simp`/`.glb` files use a page icon with a type badge; image files
  (`.png`/`.jpg`/`.jpeg`) decode real thumbnails (at most 128 px) through the
  shared EXIF-aware `image_file::decode_image`, with an `IMG` page fallback if
  decoding fails. Visible thumbnails load lazily, at most `THUMBS_PER_FRAME`
  (4) new decodes per frame, then cache per folder in
  `thumbs: HashMap<PathBuf, Option<PickerImage>>`; no new dependency.
- Preview pane: 200 px right column under `Preview`. Selecting an image loads
  a preview texture (at most 480 px) and shows the fitted image, name,
  `Image · W × H pixels`, file size and path; a broken image shows
  `Cannot preview this image.`; folders and `.simp`/`.glb` files show their icon,
  name, type, size and path. With nothing selected it shows a placeholder icon,
  `Select a file or folder to see its preview.`, and `Save as: <name>` for Save
  As. Save As/Import auto-select their prefilled file when it exists so its
  preview opens at once.
- Interaction and layout: icons are custom allocated tiles using `hover_hint`
  and `WidgetInfo::selected` with a focus outline; a single click selects and
  previews (a file fills the name field, a folder clears it so Save/Open cannot
  use a stale name), double-click opens a folder or confirms a file (Save As
  only fills the name), and typing in the name field clears the selection.
  Tab focuses tiles; Enter or Space opens a focused folder or confirms a
  focused file (Save As fills the name only). Nav row has `Up`, `Home`, `Refresh` plus a truncated
  path label with a full-path hover hint. Modal content width is 640 px (grid
  400, preview 200); grid height is `(screen_height - 300).clamp(140, 320)`.
  The column divider is a fixed-height painted line because `ui.separator()` in
  a horizontal layout stretched to the available height and pushed the modal
  past 480 px. Fits 720×480.
- Tests: picker unit tests for folder-first filtering, PNG/JPEG acceptance and
  wrong-file error, Save As extension, missing-file error, Up, Save As
  auto-select, hover hints on Up/Home/Refresh/Open/Cancel and folder/file tiles,
  painted thumbnails plus selected image preview/dimensions/texture, folder
  single-click preview and double-click open, broken-image preview error,
  model file preview details, folder click clears a tile-filled file name,
  default and typed names survive folder navigation, thumbnail decoding spreads
  across frames, and keyboard folder opening. App
  test `picker_icon_grid_preview_fits_720_and_uses_an_image` checks 720×480
  fit, tile selection preview text, and clicking `Use image` loads the front
  reference sheet. Live Xvfb check at 1280×800 confirmed the icon grid with
  folder and image thumbnails, image preview pane (200 × 300 pixels, size,
  path), selection highlight, and loading front.png through the picker.
- Audit follow-up: fixed folder selection leaving the previous file name
  active (a folder click now clears `name`, so Save/Open cannot hit a stale
  target); thumbnails now decode only for visible tiles, at most 4 per frame;
  tiles expose selected state, show a focus outline, and Enter/Space opens a
  focused folder or confirms a focused file; moved the shared EXIF-aware
  decoder into neutral `crates/simp-app/src/image_file.rs` so the picker no
  longer depends on `reference.rs`;   corrected the live-check note about model
  thumbnails.
- Review: added `name_from_tile` so a folder click clears only a name filled by
  a file tile; before, double-clicking a folder wiped the typed or prefilled
  Save As name. Removed the unreachable image arm from `file_kind`, and grid
  and preview error fallbacks now share `file_icon_style`'s IMG badge colour.
  Replaced `extension_lower` with one `has_extension` helper used by matching,
  confirmation, Save As extension and icons; one `IMAGE_EXTENSIONS` list feeds
  the reference picker and image detection. Shared one `ERROR_COLOR` constant
  and merged the duplicated empty/selected preview frame drawing. Added test
  `default_and_typed_names_survive_folder_navigation`, which types through the
  real text field before clicking a folder.
- Checks: all five pass with 549 tests.

## 32. Basic procedural generator

- Request: start the basic procedural generator. Add a deterministic
  `mesh.generate` command with a first set of low-poly plants, trees,
  mushrooms, coral, shells and creature bases, and test that every result
  passes `simp check`.
- Core (`crates/simp-core/src/mesh/generate.rs`, re-exported as
  `simp_core::generate` and `simp_core::mesh::generate`): `KINDS` lists 17
  kinds: `plant`, `fern`, `tree`, `pine`, `mushroom`, `coral`, `shell`,
  `spiral_shell`, `biped`, `quadruped`, `fish`, `snake`, `octopus`, `squid`,
  `spider`, `insect`, `bird`. `generate(kind, seed, size)` uses a small
  deterministic xorshift64 RNG (each u32 seed maps to a distinct nonzero
  64-bit state), builds
  separate closed low-poly parts (tubes, ellipsoids, cones, diamonds and a fan
  shell), orients each part outward by signed volume, grounds the lowest point
  to `y = 0`, scales by `size` clamped to 0.05..=100 m, and validates the
  result with `check::check` before returning. Unknown kinds and non-finite
  sizes are refused; finite sizes outside the range clamp to the nearest limit.
- Command (`crates/simp-tools/src/lib.rs`): `mesh.generate` takes `kind`
  (required string), `seed` (u32, default 0) and `size` (float, default 1.0,
  range 0.05..=100.0). It replaces the mesh, selection, hair guides, mask and
  paint as one undo step through `replace_without_hair` and clears the
  tessellation preview. Docs metadata in `crates/simp-tools/src/docs.rs` derives
  the kind enum and manual list from `simp_core::generate::KINDS` and lists the
  ranges and example; `docs/ai/TOOLS.json` and `docs/ai/MANUAL.md` were
  regenerated with `./target/debug/simp docs --out docs/ai`.
- Tests: core tests cover every kind across several seeds and sizes against
  `check::check`, determinism and seed variation, and refusal of unknown kinds
  and bad sizes. Tools tests cover every kind through the registry with
  `check_document` clean (no holes, non-manifold edges, flipped edges,
  non-planar faces, inside-out or zero-volume parts, loose vertices or
  zero-area triangles), determinism, one undo step, clearing of hair, mask,
  paint and the tessellation preview with undo restoration, and refusal of an
  unknown kind without changing the document. CLI check ran `simp run` then
  `simp check` for all 17 kinds and all passed.
- Audit follow-up: negative `size` no longer uses `abs()` and clamps to 0.05 m
  like other out-of-range finite sizes; the RNG now uses xorshift64 with a
  distinct nonzero state per seed so seed 0 no longer collides with
  `0x9e37_79b9`; docs derive the kind list from `generate::KINDS`; added tests
  for size clamping, distinct seed streams and state clearing/undo.
- Checks: all five pass with 557 tests.
- Visual check: the GUI rendered all 17 kinds on private Xvfb `:97`
  (1280×800, GL) and saved one full-window screenshot per kind to
  `shots/generator/<kind>.png`. Core generator tests (6) and tools generator
  tests (4) passed; CLI `simp run` plus `simp check` passed for all 17 kinds,
  repeated seed 7 runs were byte-identical and seed 8 differed for every kind.
- Screenshot recipe: save each kind at seed 7 and size 1 m with `simp run`,
  then run `simp --open <kind>.simp --frames 20 --ui-shot
  shots/generator/<kind>.png` on a private 1280×800 GL Xvfb display.

## 33. Autosave recovery and atomic saves

- Request: detect a newer `.autosave` file on open or startup and offer Recover
  or Discard with its timestamp; write saves through a temp file and rename.
- Core (`crates/simp-core/src/io.rs`, `io/zip.rs`): `write_atomic` writes bytes
  to a sibling `<file>.<pid>.tmp`, calls `sync_all` and renames it over the
  target; a failed write or rename removes the temp file and leaves the old
  save. `DocFile::save` (JSON) and `zip::write_store` (painted ZIP) use it;
  `save_with_paint` delegates to `save` when paint is inactive.
- App (`crates/simp-app/src/main.rs`): `newer_autosave` offers
  `<file>.autosave` only when it is a file with a modified time strictly later
  than the saved file (or when the save time is unavailable). `AutosaveOffer`
  stores the save and autosave paths, a UTC timestamp formatted
  `YYYY-MM-DD HH:MM:SS UTC`, an action error and an `open_error` for a saved
  file that could not be loaded. Both `--open` startup and `load_path` (picker
  Open) check for a newer autosave, including when the saved file is missing
  or corrupt; the picker closes and the modal shows
  `The saved file could not be opened: ...` so recovery works in the crash
  case. A normal launch with no path has no file to check. The modal
  `Recover autosave` shows `Autosave time: ...`, Recover and Discard with hover
  hints; it blocks hotkeys and stays open on Escape and backdrop clicks.
  Recover loads the autosave, keeps the original save path, marks the document
  dirty and keeps the autosave file until Save. Discard deletes the autosave (a
  missing file counts as discarded). Saved-file load errors and failed autosave
  loads or deletes (`fail_autosave`) show inside the modal and keep it open.
  Autosave is skipped while the prompt is open. `after_save` updates dirty,
  path and timer, removes the target autosave and the previous path's autosave
  on Save As, and closes a matching offer; `save_to_path` and command-bar
  `io.save` both call it.
- Tests: core test covers JSON and painted saves replacing the target by
  rename (inode change on Unix), preserving the old save bytes when the temp
  write fails, no leftover `.tmp` files and temp cleanup after a failed rename.
  App tests cover UTC formatting (including leap day), open via picker and
  `--open` startup offers with timestamps (including corrupt and missing saved
  files), Recover (dirty, path kept, Save removes autosave), Discard, corrupt
  autosave error, failed discard keeping the prompt open, command-bar
  `io.save` path and autosave cleanup, older/equal autosave ignored, 720×480
  fit for open and action errors, blocked hotkeys/Escape and hover hints. Live
  Xvfb at 1280×800 showed the prompt with its timestamp and both buttons.
- Audit follow-up: recovery now also offers the autosave when the main save is
  missing or cannot load; every save path including command-bar `io.save`
  shares `after_save` so stale autosaves are removed and dirty is cleared;
  added tests for old-byte preservation, corrupt/missing saves, discard
  failure, 720×480 error fit and command-bar save; removed a dead test line.
- Checks: all five pass with 568 tests.

## 34. Picker navigation, search, new folder and last folder

- Request: improve the file picker with arrow-key grid navigation,
  type-to-search filtering, a New folder button and remembering the last
  folder. Keep the 720×480 fit and add focused tests.
- Picker (`crates/simp-app/src/picker.rs`): the grid has 4 columns at 400 px
  with 8 px gaps; `grid_ui` measures the first painted row and stores
  `grid_columns` so arrow rows follow the real layout. Arrow keys move the
  selection in sorted order (Left/Right ±1, Up/Down by one grid row using
  `grid_columns`, partial last row clamps, no selection picks first or last);
  the selected tile is focused and scrolled into view, and egui's own
  directional focus move is cleared so it cannot jump into a nearby field.
  Enter on the focused tile opens a folder or confirms a file. The file name
  and folder name fields keep arrows for the caret; Up/Down in the focused
  Search field move the selection into the filtered grid while Left/Right stay
  in the field. A `Search` field filters folders and matching files by
  case-insensitive substring; typing while no text field is focused filters
  directly, and Backspace removes the last filter character. The `New folder`
  button opens an inline `Folder name` prompt with a unique default name
  (`New folder`, `New folder 2`, ...), Create/Enter and Cancel/Escape; the
  prompt focuses the field and selects the whole default name so typing
  replaces it. Names are validated (empty, `.`, `..`, `/`, `\`, existing paths
  rejected); errors keep the prompt open, focus the field again and select the
  failed name so typing a replacement works without clicking the field;
  success clears the search, refreshes and selects the new folder without
  entering it. Closing the prompt surrenders its field focus. Escape cancels
  the prompt, then clears search, then closes the picker. `open_dir` clears
  search and prompt on folder changes. New controls use `hover_hint`.
- Last folder (`crates/simp-app/src/settings.rs`, `main.rs`): `Settings` is now
  `Clone` (not `Copy`) and has `last_folder: Option<PathBuf>`, loaded from JSON
  `last_folder` (non-empty string only) and stored by `store_settings(&Path,
  &Settings)`. `Picker::new(purpose, current, remembered)` prefers a remembered
  folder that still exists, then the current document folder, then the working
  folder. `App::open_picker` passes the setting. `App::finish_picker` calls
  `remember_picker_folder` only for a chosen or cancelled outcome (not on
  every `Outcome::None` frame), which saves through `apply_settings` (rollback
  and status error on a failed write) so a failed write is not retried each
  frame. This persists the folder across launches.
- Layout: the Search row and the inline New folder prompt (including a
  duplicate-name error) fit at 720×480 with the existing grid height, preview
  pane, file name field and action buttons.
- Tests: picker unit tests cover remembered start folder + missing fallback,
  New folder default selection and replacement by typing, Create and Enter
  creation with unique names, clearing search, prompt Cancel, bad/duplicate
  name validation, refocus/select after an error with corrected-name creation,
  arrow navigation rows/columns with measured 4 columns and Enter opening a
  folder, arrow navigation scrolling an offscreen tile into view,
  type-to-search filtering with Backspace and arrows over filtered results,
  Up/Down from the focused Search field selecting the first filtered result;
  updated hover hint and Tab keyboard tests. Settings tests cover `last_folder`
  JSON round trip and bad/empty values. App test
  `picker_controls_fit_720_and_remember_the_last_folder` checks 720×480 fit for
  controls, the New folder prompt and duplicate-name error, Escape cancelling
  only the prompt, type-to-search + arrows + Enter opening a folder, and the
  last folder saved to settings.json and reused by a second launch; the
  existing picker fit test now also checks Search and New folder. Live Xvfb at
  720×480 (GL) with Ctrl+O via XTest showed the picker, Search row and New
  folder button inside the window.
- Audit fixes: the New folder default is selected on open, errors refocus and
  select the name for immediate typing, Up/Down from the Search field hand off
  to the grid, arrow rows use measured `grid_columns`, and the last folder is
  saved only when the picker finishes. Added tests for error retry and
  offscreen scrolling.
- Checks: all five pass with 576 tests.

## 35. Animate core bone and weight model

- Request: start M5b Animate (bone tree, skin weights, auto-bone, presets
  idle/walk/run/talk/wave, timeline, GLB skin/clip export) with the core bone
  and weight model and its tests.
- Built (`crates/simp-core/src/rig/`): `Bone` (name, parent, rest head/tail,
  length, direction), `Skeleton` (one tree, one root, at most 256 bones;
  `add_bone`, `set_bone_rest`, `set_parent`, `find`, `root`, `children`,
  `is_ancestor`, `validate`; rejects empty/duplicate names, unknown parents,
  cycles, a second root, non-finite and zero-length bones). Rest transforms:
  +Y runs head to tail (`Quat::from_rotation_arc`); `rest_world` is the joint
  bind transform, `rest_local` is parent world inverse × world (root uses
  world), `rest_world_matrices` and `inverse_bind_matrices` are in bone order.
  `MAIN_BONES` and the `HIPS` ... `FOOT_R` constants define the 17 main bone
  names in parent-first order for auto-bone and presets.
- Weights: `Influence { bone, weight }` and `SkinWeights` store up to 4
  non-negative influences per vertex in fixed slots, kept in descending weight
  then bone order with zero entries dropped. `new(vertex_count, bone_count)`
  starts unweighted. `set_weights` validates entries (<=4, finite,
  non-negative, unique, in-range bones, at least one positive), normalizes to
  sum 1 and leaves old weights unchanged on error. `set_bone_weight` paints
  one bone 0..=1, scaling the others to share `1 - weight`; weight 1 drops the
  others, weight 0 drops the bone (refused if it was the last), a positive
  weight on a lone influence becomes 1, and a fifth partial bone is refused.
  `set_bone_count` refuses shrinking past a used bone. `validate` detects
  unweighted vertices and weight sums more than `WEIGHT_SUM_TOLERANCE`
  (1e-4) from 1, plus unknown/duplicate bones and bad values.
- `Rig`: holds a skeleton and weights with the same bone count;
  `Rig::new(vertex_count)`, `from_parts`, `add_bone` (keeps weight bone count
  in step), `set_bone_rest`, `set_parent`, `set_weights`, `set_bone_weight`,
  `skeleton`, `weights` and `validate(vertex_count)` (tree, bone count, mesh
  vertex count, all weights). `RigError` wraps both error types and count
  mismatches. `simp-core` re-exports the main types and constants.
- Tests: 14 new tests (`rig/tests.rs`: main names, tree build/query/edit and
  errors, bone limit, rest/local/bind transforms, weight normalization,
  ordering and subnormal safety, out-of-range lookup panic, invalid
  influences keep old weights, one-bone weight painting and renormalizing,
  bone-count changes, unweighted validation, Rig sync and mesh vertex
  validation; `skeleton.rs`: corrupted tree validation; `weights.rs`: tampered
  storage sums/bones/duplicates).
- Fixes after review: `set_weights` divides by the sum instead of multiplying
  by a reciprocal so tiny subnormal weights do not overflow; bone rest checks
  reject finite endpoints whose difference or length is not finite; vertex
  weight lookups panic out of range like slice indexing; the dead root-detach
  branch in `set_parent` is removed.
- Not built yet in M5b: auto-bone and distance weights, pose deformation,
  weight paint UI/commands, presets, timeline, `.simp` rig storage,
  `simp check` rig reporting, GLB joints/weights and animation clips. They
  build on this model.
- Checks: all five pass with 590 tests.

## 36. Reference image crop dialog

- Request: after choosing a character sheet image, a second dialog gives a
  crop option. The same image file must work for different views at the same
  time, each with its own crop.
- Flow: `reference_ui` `Choose…` opens the image picker;
  `finish_picker(PickerOutcome::Chosen)` decodes the file with
  `SheetSource::decode` and opens the `reference_crop_ui` modal without
  loading the slot. Decode errors keep the picker open with the error, as
  before. `Apply` calls `ReferenceSheets::load_source` for the chosen slot,
  closes the crop modal and reopens the Reference dialog; `Cancel`, Escape
  and backdrop clicks return to the Reference dialog without changing the
  slot. Stale crop state is cleared when the picker or Reference dialog
  opens; `hotkeys` returns early while it is open.
- Crop dialog: `Crop Reference Image`, slot and a one-line truncated file
  name, a preview with the trim outside dimmed and a gold crop outline, `Crop
  size: W × H pixels`, four integer percent sliders `Trim
  left`/`Trim right`/`Trim top`/`Trim bottom` (each range caps so the crop
  keeps at least one pixel in both directions), `Reset`, `Apply` and `Cancel`;
  hits `Crop left/right/top/bottom/reset/apply/cancel`; hover hints on every
  control. The constrained sliders keep every crop valid, so `Apply` stays
  enabled; an unexpected load error keeps the crop dialog open and shows in
  the status line.
- Model (`crates/simp-app/src/reference.rs`): `CropRect { left, top, right,
  bottom }` is normalized 0..=1 with `FULL`, `new` validating finite values
  with `left < right` and `top < bottom`, and `pixel_bounds(width, height)`
  rounding the edges and returning `(x, y, width, height)` or `None` when the
  crop leaves no pixels. `SheetSource` holds the decoded name, size and RGBA
  pixels with `decode`, accessors, `preview_texture` and private
  `cropped_pixels`. `ReferenceSheets::load_source` crops into a new RGBA
  texture and size for one slot only, so one decoded source can fill Front,
  Side and Back simultaneously with different crops; each slot keeps its own
  pixel size, aspect geometry, name and texture, and replacing one slot does
  not touch the others. Crop pixel offsets and capacities use `usize`.
- Tests: 2 new `reference.rs` unit tests (`CropRect` validation/pixel
  rounding including sub-pixel empties; the same 20×10 source loaded into
  Front with a 10×10 left crop and Side with a 10×5 right-top crop, distinct
  textures, geometry per crop, replacing Side keeps Front, empty Back crop
  refused unchanged) and 1 new app interaction test importing one file into
  Front and Side with different trims and checking both survive, separate
  textures and each draws from its facing camera; and 1 new app UI test
  `crop_dialog_handles_long_names_slider_reset_and_escape_at_720` checks a long
  file name stays on one line, all labels/hits fit 720×480, a pointer click on
  the left trim slider changes the trim, Reset clears all trims, and Escape
  returns to the Reference dialog without loading. Updated the reference and
  picker app tests for the second dialog (open, Cancel, re-choose, Apply,
  720×480 label fit and hints). Checks: all five pass with 594 tests.
- Follow-up live layout check: ran the app on a private Xvfb display at
  720×480 and 1280×800 with a 114-character
  image name and used real pointer input for slider trims, Reset, Cancel and
  Apply. The crop dialog fit at both sizes, but after Apply the long name in
  the Reference Sheets Front row widened that dialog past both screen edges at
  720×480. The row now reserves button space, truncates the name on one line
  and shows the full name in a hover hint; the status bar's second line also
  truncates with an ellipsis and shows the full text on hover instead of
  clipping. The crop dialog app test now applies the long-named image and
  checks the returned dialog name/buttons fit with no overlap, the status line
  fits, and the full-name hover hint works. Checks: all five pass with 618
  tests.

## 37. Procedural bone animations

- Request: add procedural bone animations with Round Path, Shuffle Path and
  Wiggle. Round Path draws a model-relative loop for selected bones with an
  editable curvature point count, size, direction, tilt, speed, duration, and
  per-bone phase radio roles plus an alternate-by amount and offset. Shuffle
  Path moves bones end to end and back with direction, rotation (shown as a
  pink swirl around the path for rotation speed and distance), length,
  duration and speed. Wiggle gives each selected bone its own wiggle path with
  width, length, duration and speed.
- Scope: core model in `crates/simp-core/src/rig/procedural.rs`, re-exported
  from `rig` and `simp-core`. App UI, commands, skeleton storage and pose
  deformation do not exist yet, so the module supplies all draw data and
  validation an Animate UI or preset builder needs. All offsets are model-space
  metres (`BoneMotion { bone, translation, rotation }`): add `translation` to
  the rest head and apply `rotation` around it; the caller composes the model
  transform, keeping paths relative to the model.
- Time: `duration` is one cycle in seconds at speed 1; `speed` is a positive
  multiplier, so effective period is `duration / speed` and phase at time t is
  `t * speed / duration` (wrapped for loop translation, continuous for shuffle
  rotation). Phase inputs (`alternate_by`, `offset`) are in turns.
- Round Path (`RoundPath`, `RoundPhase`, `PhaseRole`): `size` is the loop
  diameter in metres, `direction` the normalized forward axis contained by
  the loop plane, and `tilt` the plane rotation around `direction` in radians.
  `new(size, direction, tilt, curvature_points)` builds a circle with 3..=64
  `MIN/MAX_CURVATURE_POINTS`. Points are stored in model space through a
  closed uniform Catmull-Rom spline; `sample_at(phase)` evaluates it,
  `preview_points` and `path_for_bone` return draw points. For the Path tool,
  `set_point(index, point)` moves one curvature point, `set_curvature_points`
  resamples the loop to a new count keeping point 0, and `reset_points`
  restores the circle. `set_size` scales points around their centroid;
  `set_direction` rotates them on the shortest arc so direction changes stay
  continuous near model Y, and `set_tilt` rotates them around `direction`;
  edits keep their shape. The shared `frame(direction)` basis owns the
  forward/up/normal axes for circle construction and swirl preview. `RoundPhase` defaults to `alternate_by = 0.5` turns and
  `offset = 0`, with `roles: Vec<PhaseRole>` aligned to selection order;
  `PhaseRole::{Primary, Alternate}` is the per-bone radio choice, missing
  slots act as Primary, `set_role` fills earlier gaps with Primary and refuses
  indices >= `MAX_BONES`. `shift_for(index)` is `offset + (Alternate ?
  alternate_by : 0)`. `sample_selection` adds the shift to each bone's cycle
  phase and returns identity rotation; alternating primary/alternate roles
  with 0.5 gives the two sides of the loop for walking.
- Shuffle Path (`ShufflePath`): normalized `direction`, `rotation` radians per
  cycle (signed), `length` > 0, `duration`, `speed`. The path line is centred
  on the model origin; `translation_at_phase` moves linearly from
  `-direction * length/2` at phase 0 to `+direction * length/2` at 0.5 and back
  by phase 1. `rotation_at_phase` applies `Quat::from_axis_angle(direction,
  rotation * phase)` continuously; `rotation_speed()` is `rotation * speed /
  duration`. `preview_points` draws the straight line. `swirl_radius()` is
  `length * SWIRL_RADIUS_RATIO` (0.08); `swirl_points` is empty when rotation
  is 0, otherwise a helix from end to end with `rotation / TAU` turns at that
  radius around the path. `swirl_points_at(time, samples)` spins the helix
  around the path at `rotation_speed * time`, so speed and duration change its
  motion while length changes the radius and span. `SWIRL_PINK` is the RGBA
  preview colour (255, 105, 180, 255) for the pink swirl marker. All selected
  bones share the translation and rotation.
- Wiggle (`Wiggle`): `width` and `length` are finite >= 0 full spans on model
  X and model Z, with `duration` and `speed`. Each selected bone follows the XZ
  ellipse `(width/2 * cos, 0, length/2 * sin)`, so width=length=0 stays still.
  Selection index i of n gets a phase offset `i / n` turns, moving the wiggle
  across the selection as a wave. `offset_at_phase`, `path_for_bone`,
  `individual_paths` (bone-tagged loops) and `sample_selection` return the
  individual paths and motions.
- Validation, skeleton path bridge and wrapper: every constructor and setter
  checks finiteness and ranges before changing state, so errors
  (`ProceduralError`) leave old values intact; `set_curvature_points` and point
  edits also check finite resulting points. `model_path_for_bone` returns the
  real model-space path (rest head + sampled offset) for a bone, including
  its Round/Wiggle phase; `sample_skeleton` checks the selection (`UnknownBone`
  for out-of-range indices, `DuplicateBone` for repeats) and samples;
  `Wiggle::individual_model_paths` returns bone-tagged rest-head-anchored
  loops. `ProceduralAnimation::{Round, Shuffle, Wiggle}` wraps the three kinds
  with shared `duration`, `speed`, `set_duration`, `set_speed`, `sample`,
  `sample_skeleton` and `model_path_for_bone`; `Rig::sample_procedural` and
  `Rig::procedural_path` delegate through the rig skeleton. Non-finite times
  act as zero; overflowing cycle products and angles fall back to zero/wrapped
  finite values so poses never contain NaN.
- Tests: 15 `procedural.rs` tests cover circle construction and parameter
  errors, spline sampling, point editing and curvature-count resampling,
  size/direction/tilt transforms and reset, direction continuity across the
  near-Y basis fallback, phase roles/alternate/offset/speed/duration sampling,
  shuffle end-to-end ping-pong and preview line, shuffle rotation and swirl
  radius/turns/pink constant/no-rotation empty preview, animated swirl
  response to rotation speed, duration, time and length, wiggle per-bone
  ellipse/phase/individual paths and zero spans, setter no-change on error,
  enum sampling/shared controls, negative/large/non-finite time handling,
  skeleton-anchored model paths and selection validation including the Rig
  bridge, and empty selections. Checks: all five pass with 609 tests.

## 38. Auto-bone, distance weights, pose deformation and weight-paint UI/commands

- Request: add auto-bone that tries to find the body, sets a few bones there,
  and extends bones to any extremities found; add distance weights, pose
  deformation, and weight-paint UI and commands.
- Core auto-bone (`crates/simp-core/src/rig/auto.rs`): `auto_bone(mesh)` reads
  vertex positions, validates finite/non-degenerate extents, picks the body
  axis (Y when the Y extent is at least half the largest extent, else the
  longest axis), measures radial distance from the body centerline, treats
  points within `1.6 ×` the 25th-percentile radius as the body core, and puts
  `hips`, `spine`, `chest`, `head` along the core at 0, 0.3, 0.65, 0.85 and
  1.0 of its axis span. Vertices outside the core are grouped into six
  directions (both axis ends, four lateral directions); each non-empty group
  with an anchor-to-tip length above threshold gets one bone, or two when it
  is longer than 0.35 of the body span. Arms use `arm_l`/`arm_r` or
  `upper_arm_l`/`forearm_l` and `upper_arm_r`/`forearm_r`; other directions
  use `ext_front`/`ext_back`/`ext_top`/`ext_bottom`. Extremities attach to the
  nearest body bone; the tree is validated and `AutoBoneError` reports empty,
  non-finite or degenerate meshes.
- Distance weights (`distance_weights`): for each vertex find the
  `MAX_INFLUENCES` nearest bone segments, weight by `1 / (d + 1e-4)^power`
  with `power` in 1..=8 (default 4), normalize via `SkinWeights::set_weights`
  and validate. `Rig::auto_bone(mesh)` combines skeleton and default weights;
  `Rig::assign_distance_weights(mesh, power)` rebinds an existing skeleton.
- Weight brush (`rig/weights.rs`): `WeightDab { center, radius, strength,
  weight, mode }`, `WeightPaintMode::{Paint, Erase}`, and
  `paint_weights(rig, positions, bone, dabs)`. Each vertex in a dab sphere
  moves toward `weight` (Paint) or 0 (Erase) by smoothstep falloff × strength,
  renormalized through `set_bone_weight`; Erase skips the last remaining bone.
  Inputs are validated before edits; errors are `WeightPaintError`.
- Pose deformation (`rig/pose.rs`): `Pose` holds per-bone local delta rotation
  and translation. `set_rotation_degrees` uses local Euler XYZ degrees.
  `world_matrices` = parent world × rest local × delta; `skin_matrices` =
  world pose × inverse bind; `deform_positions` computes normalized weighted
  sums of `skin × rest position`. `Rig::skin_matrices`/`Rig::deform` and
  `Document::deformed_positions` wrap it. `PoseError` covers count mismatches,
  unknown bones, bad rotations/translations, bad positions and weights.
- Commands: `rig.auto_bone` replaces the rig and binds weights;
  `rig.distance_weights` takes optional `power`; `rig.weight_paint` takes
  `bone`, top-level brush defaults (`radius` 0.15 m, `strength` 0.5, `weight`
  1.0, `mode` paint) and either `center` or a `dabs` list; `rig.pose` sets a
  bone's `rotation` degrees and/or `translation` metres; `rig.reset_pose`
  clears the pose. All run through `Document::edit_rig`, recording one undo
  step and leaving the document unchanged on error. Tool schemas and generated
  docs (`docs/ai/TOOLS.json`, `docs/ai/MANUAL.md`) include all five commands
  and a Rig and weighting section.
- Document and persistence: `Document` stores `rig: Rig` and `pose: Pose`;
  history is an 8-tuple. Mesh edits that change vertex count reset the rig and
  pose; mesh replacement resets them. `.simp` gains optional additive `rig`
  and `pose` fields (`RigFile`, `BoneFile`, `InfluenceFile`, `PoseFile`,
  `PoseBoneFile`), validated on save and load;
  `DocFile::load_with_paint_and_rig` returns all parts and `io.load`/`io.save`
  preserve the rig and pose.
- App weight-paint UI: `Mode::Animate` (top bar button "Animate (6)", key 6,
  shortcut mode disabled so other shortcuts do not fire). Shelf: Auto Bone,
  Distance Weights, bone picker, radius, strength, target weight, Reset Pose.
  Rail: Paint and Erase tools. Right panel: Rig bone/pose summary and action
  buttons. Viewport draws a weight-color face overlay for the selected bone
  (blue 0 to orange 1), a brush ring, and weight strokes: a drag applies dabs
  live through `paint_weights`, cancels cleanly by restoring the pre-stroke
  rig, and on release restores that rig then runs one `rig.weight_paint`
  command so the whole stroke is one undo step; a click paints one dab.
- Tests: 5 new tests in `rig/tests.rs` (auto-bone core/arms/errors, distance
  weights, rig auto-bind + weight brush paint/erase, pose deformation); 1 new
  tools test (all five commands, undo, save/load round trip, errors, mesh
  reset); 1 new app test (Animate mode button, shelf fit at 720 px, Auto Bone,
  valid rig, weight overlay, drag stroke + undo, rail Paint/Erase). Checks:
  all five pass with 618 tests.
- Follow-up fixes: Animate mode now shows the posed mesh (tessellation positions
  come from `Document::deformed_positions`), draws the posed skeleton and joint
  markers, uses posed positions for the weight overlay, brush ring and weight
  hit tests, and adds right-panel X/Y/Z pose angle fields that preview live and
  commit one `rig.pose` command on release or focus loss. `Rig::transform_rest`
  moves rest bones with a whole-object `mesh.transform`; other geometry changes
  that leave the rig untouched clear the rig and pose in `Document::edit_all`
  and `record_drag` (shade angles and edge overrides keep them). Document
  history is the named `DocState` struct, click painting under Erase reports
  "weights erased", and weight-dab JSON uses one helper. New tests cover
  `Rig::transform_rest` and the transform/partial-edit lifecycle (618 tests).

## 39. Rig persistence and rig checks in `simp check`

- Request: persist the rig skeleton and skin weights in `.simp` files and
  include rig checks in `simp check`, with load/save round-trip tests and
  tests for unweighted vertices and bad weight sums.
- Persistence: `.simp` keeps optional `rig` (`RigFile`: bone name/parent/head/
  tail and per-vertex influence lists) and `pose` (`PoseFile`). `RigFile::to_rig`
  now rejects empty influence lists and raw weight sums not 1 within 1e-4
  before `SkinWeights::set_weights` normalizes them, so bad files fail load and
  save. `DocFile::load_with_paint_and_rig` returns the exact rig and pose;
  `DocFile::load_for_check` shares the loader and returns the raw saved rig
  without validation so `simp check` can report bad data.
- Check: `CheckReport` gains `rig_bones`, `rig_weighted_vertices`,
  `rig_unweighted_vertices`, `rig_bad_weight_sums` and `rig_problems`, and
  `summary()` appends rig counts. `check_with_rig_on` checks an in-memory
  `Rig` against the cage vertex count; `check_with_rig_file_on` checks a raw
  `RigFile`. Both validate the bone tree and influence lists (list count,
  four-influence limit, finite/non-negative weights, out-of-range or duplicate
  bones, unweighted vertices, weight sums). `check_with_paint_on` keeps its
  old behavior; `check_with_rig` is a convenience wrapper. `simp check` uses
  the raw loader; tools/MCP `check_document` passes the document rig.
- Tests: core io round trip in plain JSON and painted ZIP plus bad save/load
  refusal; core check valid rig, unweighted vertex and 0.75 weight sum; app CLI
  test on a saved rig and tampered `.simp` JSON with an unweighted vertex and
  a bad weight sum; tools rig test asserts `check_document` rig fields. Manual,
  `docs/ai`, AGENTS and MAP updated. All five checks pass with 622 tests.

## 40. Generator panel in the app

- Request: add a generator panel or shelf in the SIMP app so users can pick a
  `mesh.generate` kind, seed and size without the command bar. Keep the command
  registry as the single geometry path and add focused tests.
- App: `crates/simp-app/src/generator_ui.rs` holds `GeneratorUi` (selected
  `&'static str` kind, u32 seed, f32 size 0.05..=100 m) and `controls`, with
  `label`, `kind_hint` (`a`/`an`) and `status` helpers. The right panel (N)
  gains a Generator section under the Settings checkbox; the Settings checkbox
  moved directly under Import Reference Sheets so it stays above the fold at
  the 480 px minimum height (panel order: Import Reference Sheets, Settings,
  Generator, Cloth, Hair, Shading, Tessellation, Rig). It has a kind
  `ComboBox` over `simp_core::generate::KINDS` (labels from `GeneratorUi::label`),
  seed and size `DragValue` fields, a `Random` button beside the seed that
  picks a fresh seed (clock entropy on desktop, `Math.random` on wasm, always
  different from the current seed), and a Generate button. Generate calls
  `App::run("mesh.generate", ...)` with the current kind, seed and size; the
  registry builds the mesh, frames the view on success and records one undo
  step. Status shows `generated <kind>`. Every control and menu choice has a
  `hover_hint`/`menu_hint`. The empty-document first-run screen also has a
  `Generate…` button that opens the right panel and points at the Generator.
- Tests: app test `generator_panel_builds_through_command_registry_and_undoes`
  opens the panel, checks every kind option and `an` wording, picks tree,
  drags seed and size, types seed and size with 0.05 m and 100 m clamping,
  clicks Random and checks Generate builds the shape for the picked seed and
  another click changes it, compares the mesh with a direct `mesh.generate`
  call, checks `last_command`,
  cleared hair/selection, status and undo. App test
  `generator_panel_fits_at_720_px_and_has_hints` checks first-run Generate at
  720×480 (hint, opens panel, controls fit with no overlap), then on a cube
  window checks all hints, scrolls the kind list to octopus and bird, checks
  the `an octopus` hint, picks bird and generates it. Manual, `docs/ai`, AGENTS
  and MAP updated. All five checks pass with 624 tests.
- Auto random seed option (2026-12-18): added an `Auto random seed` checkbox
  to `GeneratorUi` (off by default) between the size field and Generate. When
  on, each Generate click for an available kind calls `randomize_seed` before
  building and shows the new seed in the seed field; when off, Generate repeats
  the visible seed. The `Random` button stays beside the seed field, and the
  Generate hint explains the auto mode. Added app test
  `generator_auto_random_seed_changes_seed_each_generate_and_keeps_repeat_runs`
  and extended the panel fit/hint test (639 workspace tests). Extended browser
  smoke `check_generator_random` to turn auto seed on, check two different
  saved shapes, turn it off and check the next save repeats, then check Random
  still works (32 checks). Regenerated `docs/ai/MANUAL.md`; updated AGENTS,
  MAP and `packaging/README-web.md`.
- Browser demo notes exercise (2026-12-18): fixed browser missing Generator
  kinds so the chosen kind stays selected instead of resetting to Plant on the
  next frame; the selected label now marks `(Release version only)`. New smoke
  `check_browser_demo_notes` captures the first-run screen and About modal,
  picks the missing `shell` kind and requires Generate to keep the saved cube,
  runs `io.export` from the command bar and requires no file/picker side
  effects, hovers and clicks Paint Auto unwrap and checks the saved painted ZIP
  metadata (1024 px, 18 layers, cube document), scrolls the Paint panel for its
  box-projection note, and captures screenshots 00 and 09–17. Reminder strings
  are shared constants covered by new tests (641 workspace tests, 32 smoke
  checks).

## 41. Headless `simp shot` command

- Request: add the planned `simp shot` command so the CLI can render a `.simp`
  file to a PNG headlessly. Cover it with a focused test and document it in the
  generated manual.
- Renderer: `crates/simp-render/src/shot.rs` adds `SHOT_SIZE` (1280×800),
  `ShotView` (`iso`, `front`, `back`, `left`, `right`, `top`, `bottom`; one
  `ALL` table, case-insensitive `from_name`, and `camera(min, max)` applying
  the view angles and framing the box centre at `diagonal × 1.7`, min 1.0) and
  `HeadlessScene` (mesh, hair ribbons, hair colour, optional paint, camera).
  `render(scene, width, height)` requests a wgpu adapter and device, runs the
  same `Viewport` grid, mesh, paint and hair passes as the app offscreen, and
  returns RGBA8 pixels. No egui or window is created.
- CLI: `CliCommand::Shot { file, view, out }` parses `simp shot <file.simp>
  [--view iso] --out <png>`; `run_shot_file` rejects an `--out` path that
  resolves to the input `.simp` (same spelling, `.`/`..`, symlink or hard
  link), validates the view (case-insensitive, error lists valid views), loads
  the document through `io.load` (validates mesh, hair, paint and rig/pose),
  takes `Document::effective_mesh` (tessellation preview baked; invalid
  previews fail), rejects an empty mesh, applies the saved non-rest pose with
  the shared `apply_display_pose` helper when its vertex count matches the
  preview mesh, frames the mesh bounds, shows paint only when
  `paint.is_active()` and the UV layout matches the mesh (shared `paint_uvs`
  helper), builds hair ribbons with the saved hair colour, renders at
  1280×800 and writes PNG with `write_png` (temp file then rename). Success
  prints `wrote <path> (1280x800)`; failures return exit 1 and write no PNG.
  No output path directory is created.
- Tests: app test `cli_shot_renders_simp_to_png_headlessly` covers clap parsing
  with explicit `--view front` and the default `iso` view, same-path `--out`
  rejection leaving the input bytes unchanged, bad view, missing file and empty
  document errors (no PNG written), a real headless render of a saved cube
  (PNG decodes at 1280×800, visible bright pixels, `iso` and `front` buffers
  differ), a write error, and a painted/haired cube with red paint and green
  hair pixels. The render step skips only when no wgpu adapter/device is
  available. Manual (`crates/simp-tools/src/docs.rs`) lists `simp shot` in the
  CLI surface and `How to verify work` with views, size, pose, same-path rule,
  rendered parts and failure behavior; `docs/ai/MANUAL.md` regenerated. AGENTS
  and MAP updated. All five checks pass with 625 tests.

## 42. Browser editor demo (WebAssembly)

- Request: build a browser editor demo that reuses the shared desktop code
  compiled to WebAssembly, with a limited set of procedural generators, and
  let the browser handle its own file browser.
- Build/runtime: `simp-app` builds on `wasm32-unknown-unknown` with
  `eframe::WebRunner` (`crates/simp-app/src/web.rs`), exporting
  `simp_start` and loading the page's `#simp-canvas`. `web/index.html`,
  `web/style.css` and `web/index.js` provide the full-window canvas and a
  loading card that turns into an error card if startup fails (for example
  no WebGPU/WebGL 2 or `file://`). `packaging/build-web.sh` ensures the wasm
  target and `wasm-bindgen-cli` 0.2.130 (in `target/web-tools`), builds the
  release module and runs `wasm-bindgen --target web --no-typescript` into
  `dist/web/pkg` with the page files copied to `dist/web/`.
- Shared code and platform gates: document byte IO (`DocFile::to_bytes`,
  `load_with_paint_and_rig_bytes`, `zip::store_bytes`) and `Document`
  byte helpers back browser Open, Save and Import GLB; desktop handlers use
  the same helpers. `main.rs` gates CLI/clap, native startup, in-app picker,
  autosave/backup/recovery, shots, PNG writing, memory reporting and load
  helpers with `cfg(not(target_arch = "wasm32"))`; wasm uses
  `web_time::{Duration, Instant}` and has a default `Args` without clap fields. `xatlas-rs-v2` is a non-wasm
  dependency; `Paint::unwrap` uses deterministic 6-chart box projection
  `unwrap_box` on wasm, with the same layout and coverage finish and a native
  test.
- Browser file browser: Open uses `showOpenFilePicker` when available and
  otherwise a hidden `<input type=file>` with the right `accept` filter;
  Import GLB and reference images use the hidden input. Open and Save As
  (`showSaveFilePicker`) keep their file handles in JS and return opaque
  `handleId` values; `App::web_file_handle` stores an id only after a
  successful open or save. Save writes through the current handle, and falls
  back to a Blob download when no handle exists; Save As falls back to a
  download when the picker is absent. Results are polled in `frame_ui`
  (`App::poll_web`), which loads/replaces the document, sets `doc_path`,
  frames the view and updates status. `App::run` intercepts
  `io.save`/`io.load`/`io.import_glb`, refuses export commands with a status
  message, and rejects generator kinds outside the browser set. There is no
  in-app picker, folder memory, `.bak` or desktop `.autosave` files on web.
  `simp_save_file` copies the byte slice into JS memory before awaiting the
  save dialog, fixing stale wasm buffer contents found by the browser check.
- Browser work recovery (2026-12-18): the wasm build keeps one recovery copy
  of unsaved work (untitled documents included) in browser `localStorage` under
  `simp.recovery.v1`. Wasm `App::autosave` runs every `AUTOSAVE` (5 s) while
  `dirty`, with no recovery prompt, bevel preview or pending save, and stores
  `doc.to_simp_bytes()` through `web::store_recovery(name, bytes, untitled)`;
  the JS bridge writes JSON with name, UTC timestamp, untitled flag and base64
  bytes and reports quota or storage errors (shown in the status line). `web::load_recovery` at startup fills `App::web_recovery_offer` and
  `autosave_ui` on wasm shows a modal `Restore unsaved work` with the file name,
  `Recovery copy time:`, and `Restore`/`Discard` buttons (`Recovery Restore`
  and `Recovery Discard` hits, hints via `hover_hint`). The modal blocks
  hotkeys and ignores Escape/backdrop clicks; the modal borrows the offer and
  copies only its display strings, not the byte payload. Restore and Discard
  take the offer. Restore validates the bytes with `doc.load_simp_bytes`, marks
  the document dirty, clears the file handle, restores the saved name or
  untitled state (`doc_path`), reframes and keeps the stored copy until Save or
  Discard. Discard, a successful browser save, a successful Open and GLB import
  call `clear_web_recovery_status` (clear the copy and append a status warning
  on failure); restore and discard errors stay in the modal. Verified in Firefox 162 under Xvfb `:97` with an isolated
  X11 window: a cube created a 1179-byte copy that refreshed every 5 s, reload
  showed the modal, Restore restored the cube and kept it unsaved with the copy
  retained, reload then Discard removed the copy and the next reload had no
  prompt, and after Restore `Ctrl+S` downloaded `untitled.simp` (1179 bytes)
  and cleared the copy. Audit follow-up removed the per-frame byte-payload
  clone in the modal (it borrows the offer and copies only display strings;
  Restore and Discard take the offer), shared the clear-and-warn status helper
  across Save/Open/import, dropped the unused record `version` and the wasm
  `autosave_offer` field. The final Firefox check also covered a quota failure
  (status `could not save recovery copy: QuotaExceededError`, old copy kept),
  painted ZIP recovery (red cube restored; `doc.json`, `preview.png` and
  `tex/base/0.png` matched; re-save cleared the copy), invalid-byte Restore
  (error stayed in the modal; Discard worked) and corrupt-record removal. fmt,
  clippy `-D warnings`, 629 tests, rustdoc, native build, wasm check and
  `packaging/build-web.sh` pass; `dist/web` rebuilt.
- IndexedDB browser recovery (2026-12-18): moved the browser recovery copy
  from `localStorage` to IndexedDB so large painted models do not hit the
  small `localStorage` quota. Inline JS in `web.rs` stores one record in
  database `simp` (version 1), object store `recovery`, key `current`, with
  name, UTC timestamp, untitled flag and raw `Uint8Array` bytes (no JSON/base64
  wrapper). `simp_store_recovery` copies the wasm byte view into JS memory
  synchronously and all recovery operations run on a serialized promise queue
  (`enqueueRecovery`).   `simp_load_recovery` reads the record, deletes corrupt
  records, migrates a legacy `localStorage["simp.recovery.v1"]` record to
  IndexedDB when no valid IndexedDB record exists or the legacy timestamp is
  newer, and removes the legacy key; `simp_clear_recovery` deletes the
  IndexedDB record and the legacy key. The cached DB connection resets on
  close/versionchange or a stale transaction.
  `web::start` awaits `load_recovery()` before starting eframe and saves the
  result in thread-local `STARTUP_RECOVERY`; `App::start_with` takes it with
  `take_startup_recovery()` and puts read errors in the status line.
  `App::autosave` guards on an in-flight store, increments
  `web_recovery_seq`, records `web_recovery_store_op` and calls async
  `web::store_recovery(name, bytes, untitled, op)`; `App::poll_web` handles
  `WebMessage::RecoveryStored` (matching op only) and `RecoveryCleared`.
  `discard_web_recovery` sets `web_recovery_discard` and keeps the modal open
  until the clear result; `clear_web_recovery_status` queues a clear after
  Save/Open/import and clear errors are appended to the status line. Escape or
  a backdrop click closes the error modal so a failed Discard is not a dead
  end. Legacy migration (including newer-copy precedence), a painted 64px ZIP
  restore with matching base texture, a 6 MiB raw bridge copy above the
  localStorage quota, Discard reload persistence and stale-result guards are
  covered in `packaging/smoke-web.py`; Firefox 162 / private Xvfb passed the
  full smoke suite and screenshots 06–08 were checked.
- Recovery flush on hidden/closed pages (2026-12-18): added immediate recovery
  flushes so edits in the last 5-second autosave interval are not lost before a
  reload. `web::start` wraps the wasm `App` in `Rc<RefCell<App>>` with a
  delegating `BrowserApp` eframe wrapper; `install_recovery_flush` keeps a
  wasm-bindgen closure in thread-local `RECOVERY_FLUSH` and registers it
  through inline JS `simp_install_recovery_flush`. The JS hook flushes on
  `document` `visibilitychange` while hidden, `window` `pagehide` and
  `window` `beforeunload`. `App::flush_web_recovery` serializes the dirty
  document immediately through the shared `store_web_recovery` helper unless
  the current revision is already stored or a store for it is in flight;
  `web_recovery_rev` rises in `refresh` and tessellation changes,
  `web_recovery_store_rev` tracks the in-flight revision, and
  `web_recovery_saved_rev` tracks successful stores (reset when a save, open,
  import or discard clears the copy). Audit follow-up: urgent flushes pass
  `urgent=true` to `simp_store_recovery`, bypass the promise queue, and use
  monotonic op tokens so older queued stores/deletes skip once a newer op
  exists; a flush supersedes an ordinary in-flight store for the same
  revision; `requestRecoveryFlush` logs handler errors to the console;
  `beforeunload` stays because a Firefox immediate-reload flush failed without
  it. `packaging/smoke-web.py` checks a simulated hidden page, an immediate
  reload, a real tab close with an observer tab, a painted 64px ZIP flushed on
  immediate reload and restored with matching texture, and urgent-store
  ordering in the inline bridge; all passed on Firefox 162 / private Xvfb.
- Reference images and settings: image bytes decode through shared
  `decode_image_bytes`/`SheetSource::decode_bytes` (EXIF orientation kept),
  then the shared crop dialog; cancelling or failing a pick returns to the
  reference dialog. Settings JSON is shared through `settings_from_text` /
  `settings_to_text` and stored in browser `localStorage` under
  `simp.settings.v1`; startup loads it through the same parser.
- Limited generators: wasm `generator_ui::BROWSER_KINDS` offers `plant`,
  `fern`, `bushy_tree`, `leafy_tree`, `pine`, `mushroom`, `coral`, `fish` and
  `octopus`; native builds keep all `generate::KINDS`. The panel lists every kind so missing features keep their
  place, labels them `(Release version only)`, adds Release-only demo hints
  and a note under the combo when chosen, and `App::run` gates `mesh.generate`
  with `kind_available` and a Release-only demo status.
- Docs/packaging: `packaging/README-web.md` covers build, serve, smoke test
  and differences (including browser work recovery); `packaging/build-web.sh`
  builds the static site. AGENTS, MAP and DIARY updated.
- Cleanup: the desktop `picker` module, `App.picker` field and `picker_ui`
  call are desktop-only via `cfg(not(target_arch = "wasm32"))`; wasm uses a
  local `PickerPurpose` enum plus `picker_open`/`close_picker` helpers and
  `image_file::decode_image` is desktop-only. The fake `settings.json` path is
  gone: `App.settings_storage` is `Option<SettingsStorage>` with
  `File(PathBuf)` on desktop and `Browser` on wasm (`None` in tests without
  storage), `start_with` takes it and `save_settings` matches it; `SETTINGS_FILE`
  is desktop-only. `dist/web` rebuilt; fmt, clippy `-D warnings`, 629 tests,
  rustdoc, native build and wasm check pass.
- Save file handles (2026-12-18): Open and Save As return JS file-handle ids;
  `App::web_file_handle` is set only after a successful open or save, so a
  failed open keeps the old handle and a cancelled Save As keeps the previous
  handle. Save passes the handle to `simp_save_file` and writes through it;
  without a handle it downloads. Verified in Firefox 162 / Xvfb `:97` with
  mocked pickers/handles: `Ctrl+O` via `showOpenFilePicker`, corrupt second
  open kept the old handle, `Ctrl+S` wrote the open handle with no picker or
  download, Save As switched to a new handle and `Ctrl+S` wrote that new
  handle, cancelled Save As kept it, and after reload with picker APIs removed
  Open used the file input and Save downloaded matching bytes. fmt, clippy
  `-D warnings`, 629 tests, rustdoc, native build, wasm check and
  `packaging/build-web.sh` pass; `dist/web` rebuilt.
- Repeatable browser smoke test (2026-12-18): `packaging/smoke-web.py`
  (executable, standard-library Python) serves `dist/web` on an ephemeral
  `127.0.0.1` port, starts a private Xvfb display and temporary Firefox profile,
  speaks Marionette v3 directly, and mocks the file pickers, file handles and
  download anchor in the page. Checks: Open via `showOpenFilePicker` handle;
  Save overwrites the open handle (writes valid 1179-byte cube `.simp`, no
  picker or download); Save As switches to a new handle and Save overwrites it;
  cancelled Save As and failed Open keep the old handle for the next Save; with
  both picker APIs removed, Open uses the hidden file input and Save downloads
  the same cube bytes with no handle; the right-panel "Icons only for selection
  buttons" checkbox writes `simp.settings.v1`, reloads with
  `selection_icons_only: true`, and toggles off to false. After mock results,
  waits use browser animation frames instead of fixed sleeps; state polls fetch
  only counters, and saved bytes are read only when checking a result. Options
  `--web-dir`, `--screenshots DIR`, `--keep`, `--timeout`; success cleans up
  server, Xvfb, Firefox and temp files, failure saves `failure.png` and keeps
  the work folder. Audit follow-up removed dead mock fields, reduced repeated
  save assertions, made process cleanup signal the Firefox process group even
  when its leader already exited, and added the picker-less fallback check.
  Verified against current `dist/web` on Firefox 162 / private Xvfb with WebGL 2
  llvmpipe; ran with `--screenshots`/`--keep` to inspect five step screenshots,
  twice with defaults (clean shutdown) and once with `--timeout 0.1` to check
  the kept failure screenshot and cleanup. No Rust or wasm code changed;
  workspace checks stay at the last passing run (fmt, clippy `-D warnings`, 629
  tests, rustdoc, native build, wasm check, `packaging/build-web.sh`).
  Recovery coverage added 2026-12-18: the script adds a cube to the empty
  document, waits for `simp.recovery.v1` in `localStorage` (1179-byte cube for
  `untitled.simp`), reloads and clicks Restore (the cube returns and autosave
  refreshes the kept copy), then reloads and clicks Discard (the copy is gone
  and the editor is empty), and reloads again to confirm the copy stays gone.
  Autosave waits use at least 8 s even with a smaller `--timeout`. Passed on
  Firefox 162 / private Xvfb against `dist/web` with eight step screenshots
  checked. Updated for IndexedDB recovery (2026-12-18): the script reads the
  record through `async_js` from IndexedDB database `simp`, store `recovery`,
  key `current` (creating the store on upgrade if absent), requires binary
  bytes, checks the legacy localStorage key stays absent during normal saving,
  and seeds a legacy `localStorage` record `legacy.simp` to verify reload
  migrates it into IndexedDB, removes the legacy key, and Discard deletes it.
  Also checks a painted 64px ZIP cube opened, painted, flushed to IDB by an
  immediate reload, restored with matching base texture after reload, and
  discarded; checks hidden-page, immediate-reload and real tab-close flush by
  adding a cube when no autosave copy exists yet and showing that hiding,
  reloading or closing the tab saves the cube before the 5 s autosave; and
  calls the inline bridge directly for a 6,291,456-byte raw store/load/clear,
  legacy precedence (older legacy removed, newer legacy migrated over IDB),
  and urgent-store ordering over a queued store and stale clear. Hardened the
  unload path: JS keeps the open `IDBDatabase` in `recoveryDb` and
  `withRecoveryStore` uses it without an await, so urgent stores start their
  transaction synchronously inside the unload event.
- Real browser picker check (2026-12-18): Chromium-based Google Chrome
  157.0.8103.38 (Flatpak; standalone Chromium was not installed) served
  `dist/web` on `127.0.0.1:8767` under private Xvfb `:92` with a private D-Bus
  session, runtime directory, profile, `xdg-desktop-portal` and
  `xdg-desktop-portal-gtk`. Real GTK dialogs opened from `Ctrl+O` and
  `Ctrl+Shift+S`: Open loaded `cube.simp` (1179 bytes); Save As wrote
  `saveas.simp` (identical bytes) and later `saveas2.simp`; after selecting a
  face, `Ctrl+S` overwrote the file from Open once Chrome's `Save changes to
  cube.simp?` prompt was accepted (1179 to 1192 bytes, selection face `[0]`,
  status `saved cube.simp`), and after Save As `Ctrl+S` overwrote
  `saveas2.simp` with no prompt (selection face `[0]` to `[3]`, status `saved
  saveas2.simp`) while `cube.simp` stayed unchanged. Save opened no picker;
  status showed `saved` (not a download fallback). Input and both saved files
  passed native `simp check`
  (8 verts, 12 edges, 6 faces, 12 tris). No source code changed; scratch
  files and private processes were removed.
- Direct-handle real-Chrome recheck (2026-12-18): repeated the manual real
  picker check after the direct-handle simplification on Google Chrome
  157.0.8103.38 (Flatpak), private Xvfb `:93`, private D-Bus/runtime,
  `xdg-desktop-portal-gtk`, `xdg-desktop-portal` and `xdg-document-portal`.
  Real GTK Open loaded `cube.simp` (515 bytes); Save As wrote `saveas.simp`;
  cancelling Chrome's `Save changes to cube.simp?` prompt left the file
  unchanged and kept the Open handle for retry, which saved 1192 bytes with
  selection face `[0]` and status `saved cube.simp`; Save overwrote the Save
  As handle without a prompt (face `[3]`) while `cube.simp` stayed face `[0]`;
  cancelling the Save As dialog (`save cancelled`) and Open dialog (`cancelled`)
  kept the old handle and document, and the next Save still overwrote
  `saveas.simp`. All saved files passed `simp check`; Save opened no picker and
  did not fall back to a download.
- Verification: core tests `box_unwrap_covers_every_face_inside_the_atlas` and
  `doc_file_bytes_round_trip_plain_and_painted`; app tests
  `sheet_source_decodes_png_and_jpeg_bytes` and
  `desktop_offers_every_generator_kind`; 629 workspace tests pass; fmt, clippy
  `-D warnings`, rustdoc and native build clean. Browser check with Firefox 162
  under Xvfb `:97` (WebGL 2 llvmpipe; headless Firefox had no WebGL 2) via
  Marionette: canvas editor started; mocked browser file input on `Ctrl+O`
  opened a saved cube `.simp`; mocked `showSaveFilePicker` on `Ctrl+Shift+S`
  reported `saved saved-copy.simp`; `Ctrl+S` reported `downloaded
  saved-copy.simp`; saved and downloaded bytes matched the input and passed
  native `simp check`; the Generator dropdown showed exactly the six browser
  kinds; toggling selection icons stored `simp.settings.v1`   in `localStorage` and the checked setting survived a reload; screenshots showed the cube and
  panels. A painted ZIP `.simp` opened with its red cube, saved through the
  browser save dialog and passed native `simp check` (64 px paint, 1 painted
  layer, 6 UV faces); a reference image pick decoded and opened the crop
  dialog, Apply loaded the front sheet (`loaded front reference:
  reference.png`), and Cancel returned to Import Reference Sheets with the
  earlier sheet kept (`reference crop cancelled`). An audit pass also drove
  Import GLB (`imported tri.glb`). The file input, save picker and download
  anchor were mocked in the page; `packaging/README-web.md` lists
  `pkg/snippets/` and documents that Save writes through the file handle from
  Open or Save As and falls back to a download when no handle exists.
- Browser file-handle Save review (2026-12-18): cut the JS `fileHandles` map,
  opaque numeric ids and `SaveOutcome`; `WebMessage::Chosen`/`Saved` carry the
  browser handle as `Option<JsValue>`, `App::web_file_handle` is
  `Option<JsValue>`, and `writeHandle` aborts a failed writable. `WebMessage`
  now separates `Saved { name, handle }` and `Downloaded { name }`.
  `web_save_pending` is `Option<WebSaveState { rev, doc }>` using
  `web_recovery_rev` and a `web_doc_seq` bumped by Open, GLB import and
  Restore; `finish_web_save` ignores results for a replaced document, keeps
  dirty state and recovery when edits arrived during the save, and otherwise
  marks the document clean, switches `doc_path`/handle and clears recovery.
  `open_picker` waits before non-reference pickers while a save is pending.
  Extended `smoke-web.py` to check cancelled Open, failed Save retry, failed
  Save As keeping the old handle, failed `getFile()` read, rejecting pickers
  falling back to the input or a download, abort on failed writes, editing and
  Open during a slow save, and Save As download fallback without a save picker;
  all 26 browser checks and the Rust checks pass.
- Browser demo feature links and notes (2026-12-18): kept the browser entry
  points for missing features and marked them. The Generator combo lists all
  17 kinds (11 marked `(Release version only)` with Release-only demo hints;
  choosing one shows a coloured note; Generate keeps the model and reports
  via `release_only_status`: `<kind> generator is only in the Release version.
  This is a browser demo.`). The command bar still resolves
  `io.export`/`io.export_impostor`, shows `RELEASE_ONLY_NOTE` in the preview,
  and running either reports `release_only_status("export")`. Paint Auto
  unwrap's hint and right panel note say the demo uses box projection and full
  unwrap is only in the Release version. The web loading card (`#demo-note`),
  first-run screen, initial status line and About section name more
  generators, exports and full UV unwrap as Release-only features and remind
  that this is a browser demo. Added two native tests (631 workspace tests);
  `packaging/smoke-web.py` has 32 checks after adding the page-note,
  browser Random-seed, Auto random seed, browser demo-note, command-bar export,
  missing Generator kind, Paint unwrap and UV Editor Brush/Fill checks and passes on Firefox 162 / private Xvfb;
  `dist/web` rebuilt and the right-panel note was checked in a smoke
  screenshot.
- UV Editor paint review (2026-12-18): fixed the UV Editor preview cache
  key so live dabs that repaint already covered texels refresh the preview;
  added the active live dab count to the lightweight key, removed the
  painted-texel count and duplicate resolution fields, merged the model and UV
  Editor stroke/click dispatch in `paint_ui.rs` (one `start_paint_stroke`,
  one `paint_click` and one `paint_uv_at_pointer` with `from_uv_panel`),
  extracted UV Editor test map/UV helpers, and added the app test
  `uv_editor_live_preview_refreshes_when_a_dab_repaints_covered_texels` (plus
  preview-restore checks in the cancel test) and the core parity test
  `preview_rgba_matches_composite_blending_on_covered_texels` for Base and
  Height. Browser smoke now types the exact `paint.unwrap` command and uses
  `ENTER`. All 643 workspace tests, 32 browser smoke checks, fmt, clippy, doc
  and web build pass.
- Web deployment prep (2026-12-18): added the root `freebuff-site.json`
  Freebuff Sites manifest for `dist/web/`, `packaging/web-worker.js` (serves
  assets through `env.ASSETS.fetch`), `web/_headers` (no-cache, `nosniff`,
  no-referrer, copied into `dist/web/_headers`) and
  `packaging/check-web-deploy.py` (strict manifest, worker module, public
  asset names/sizes/count and relative page asset checks). `build-web.sh` runs
  the checker for the default output and `.gitignore` now ignores
  `/freebuff-sites-build/`. This gives the project root the supported site
  manifest that Freebuff Publish detects, so Publish can deploy the existing
  `dist/web` build. Verified the checker, a mocked worker fetch with Bun,
  `./packaging/build-web.sh`, 32 browser smoke checks and full unmodified
  workspace checks. No site was created or published. Updated AGENTS, MAP and
  `packaging/README-web.md`. Audit follow-up hardened the checker against all
  optional manifest fields, comment-only worker fetch spoofing and malformed
  `_headers`; added six checker tests in `packaging/test_check_web_deploy.py`,
  and normalized `OUT_DIR` before the default-output check in `build-web.sh`.
- Web Preview publish (2026-12-18): created the Freebuff Sites project
  "SIMP Browser Demo" (`3fe4d369-aab5-4475-bf77-ea2235961b56`, saved in
  `freebuff-site-id.txt`) from `freebuff-site.json`, deployed the existing
  8-file `dist/web` build (12.02 MiB) through `packaging/web-worker.js`, and
  confirmed Preview `published: true` at
  https://simp-browser-demo-qc2cik-preview.freebuff.site . Production stays
  unpublished. Live checks: `/` HTML matches `dist/web/index.html`; all assets
  return 200; `/pkg/simp_app_bg.wasm` returns `content-type: application/wasm`,
  12,417,056 bytes and the same SHA-256 as the local build; `_headers` applies
  `cache-control: no-cache`, `x-content-type-options: nosniff` and
  `referrer-policy: no-referrer`, and `/_headers` itself returns 404. A local
  browser tab loaded the editor (loading overlay hidden, no error, focused
  576x938 canvas, rendered UI screenshot, all network requests 200, no console
  errors). The computer driver had no display, so the Freebuff desktop Publish
  button itself was not visually checked; the site was created and published
  through Freebuff Sites tools.
- Live Preview checker (2026-12-18): added `packaging/check-web-live.py`
  (default URL https://simp-browser-demo-qc2cik-preview.freebuff.site, `--url`
  and `--dist` options) and `packaging/test_check_web_live.py` (initially six
  tests, now eight). It checks `/` HTML against `dist/web/index.html` after
  removing only Cloudflare's injected analytics script (Freebuff adds that
  script to live HTML), WASM MIME type `application/wasm`, byte size, SHA-256
  and `web/_headers` values on both responses. Extended on 2026-12-19 to check
  every served file in `dist/web` (except the `_headers` config) and deployment
  headers, including nested snippets; new
  `test_other_served_files_must_match` covers changed `index.js` and snippet.
  Documented how to run it after a publish in
  `packaging/README-web.md` (copied to `dist/web/README.md`). Verified against
  the live Preview (`ok:` HTML and WASM lines, 12,417,056 bytes, hash
  `973ea369...`) and all six local tests (including wrong deployment header and
  wrong WASM MIME type failures).
- Live Preview redeploy (2026-12-18): redeployed `freebuff-site.json` to the
  published Preview environment (operation `bb1113c7-ac7c-4681-887b-449656aba975`,
  deployed_at 2026-12-18T23:33:54.976Z) so `/README.md` includes the live-checker
  instructions. Verified live `/README.md` is 11,213 bytes and byte-identical to
  `dist/web/README.md` (SHA-256 `389f9c67...`, after an initial edge cache HIT
  of the old 10,504-byte copy). Reran `packaging/check-web-live.py`: HTML and
  WASM checks and deployment headers pass.
- Live Preview redeploy for the new layout (2026-12-19): deployed
  `freebuff-site.json` to the published Preview environment (first operation
  `1c6a5874-fc9d-4afb-8d39-38f27d744243` at 20:06 UTC; second operation
  `31435006-cf4b-4e1c-8aca-31ee14c69e35`, requestId
  `9d4c1ea8-1d3f-4b6a-9c76-93f4a31e6b10`, deployed_at
  `2026-12-19T20:13:48.841Z`; Preview `published: true`, Production stays
  unpublished). The second deploy followed extending `packaging/check-web-live.py`
  to compare every served file and updating `README-web.md`, so `/README.md`
  also matches. The checker passes: live `/` HTML matches `dist/web/index.html`
  with no-cache, nosniff and no-referrer headers; live `/pkg/simp_app_bg.wasm`
  is `application/wasm`, 12,667,193 bytes, SHA-256
  `cff8d6c76e7f114f81d82ec7389041f6fcd27ea0192d7eb89c025e13722ba59a`; all five
  other served files (`README.md`, `index.js`, `pkg/simp_app.js`, nested
  `inline0.js`, `style.css`) match `dist/web` byte for byte; `/_headers` is
  not served (403/404) as expected because it is the header config file. A
  private Firefox/Xvfb tab loaded the live Preview at 1270x735 without a
  startup error; inspected screenshots show the new rail (`Delete (Del)`,
  `Cloth (C)`, `Hair (H)`), the start screen shapes plus `Generate…`/`Import`,
  and the new right-panel order (`Object`, `Generator`, `Cloth`, `Hair`).
  Temporary browser files and screenshots were removed.
- Generator alignment and rest-pose zero fixes (2026-12-19): `generator_ui`
  now reserves a shared label column as wide as `category`, so the category,
  type, seed and size controls start at the same x and the category dropdown
  no longer sits right of the type dropdown; the app fit test checks aligned
  left edges and equal dropdown widths. `panel_ui` normalizes zero degrees in
  `sync_pose_euler` and pose edits and formats pose angle fields with a custom
  formatter so rest fields show `0°` instead of `-0°`; `.fixed_decimals(0)`
  stays on the fields so drags stay whole degrees. Tests cover the clean
  values, exact rendered `0°` text and a 30.4 px drag staying whole-degree.
  Updated `packaging/smoke-web.py` click offsets for the aligned dropdowns and
  wider label column. Rebuilt `dist/web` (8 public files; wasm 12,640,604
  bytes, sha256 `483a3681...8027cf`), then deployed it to Preview at 22:03 UTC
  (see next bullet). Checks: cargo fmt, clippy `-p simp-app --all-targets`,
  focused cargo tests, `./packaging/build-web.sh` with deploy check, and
  `./packaging/smoke-web.py` (35 checks, 28 screenshots; inspected 10, 11 and
  12) pass.
- Live Preview checker cleanup and Preview publish (2026-12-19): simplified
  `packaging/check-web-live.py` (`fetch` returns only headers and body,
  `content_type` helper, one local file map so each file is read once, removed
  unused status return, dropped non-WASM per-file content-length checks,
  derived the other-file list) while keeping all-file byte checks, WASM
  MIME/size/content-length/SHA-256 and deployment headers on every response.
  `packaging/test_check_web_live.py` (8 tests) now puts `_headers` only in the
  local fixture so its exclusion is tested, asserts the `index.js` header
  failure and checks `test_missing_served_file_fails` (HTTP 404). Deployed `dist/web` to Preview (operation
  `645c975e-5d99-4432-b4cb-242394315bcd`, requestId
  `4f8a2c1d-7b3e-4a95-8c16-2d5e9f0b7a34`, deployed_at
  `2026-12-19T22:03:11.464Z`; Preview `published: true`, Production stays
  unpublished). `python3 packaging/check-web-live.py` passes HTML, WASM
  (12,640,604 bytes, SHA-256 `483a3681...8027cf`) and the five other served
  files with deployment headers.

## 43. UI module split for upcoming UI changes

- Request (2026-12-18): mobile browser support is not ready, especially with
  Chrome's new bottom bar. Do not work on mobile now. Organize the UI code for
  the upcoming changes that will reduce the number of options shown at once;
  the actual UI changes wait for the user's notes.
- Refactor: split the shell out of the 18k-line `main.rs` with no visible
  behavior change. `shell_ui.rs` owns `top_bar`, `status_bar`,
  `selection_buttons` and `branch_panel_ui`. `shelf_ui.rs` owns `shelf` and
  named shelves per mode (`model_shelf`, `sculpt_shelf`, `hair_shelf`,
  `animate_shelf`). `rail_ui.rs` owns `rail` and named rails (`model_rail`,
  `sculpt_rail`, `hair_rail`, `animate_rail`). `panel_ui.rs` owns the right
  panel, its option controls and the ordered `RIGHT_PANEL_SECTIONS` registry:
  `Object`, `Settings`, `Generator`, `Cloth`, `Hair`, `Rig`, `ObjectInfo`,
  `SelectionInfo`, `Shading`, `Tessellation`, `Paint`, `LastCommand`,
  `SelectionButtons`.
- Registry: `right_panel` loops over `RIGHT_PANEL_SECTIONS` with one separator
  between sections and calls `right_panel_section` for each arm. The widget
  order, labels, separators, hints and hit labels stay the same as before.
  Upcoming hiding, grouping or reordering can edit the list and its section
  functions instead of one long closure.
- Guard and parity: the hint-helper source guard now also scans `panel_ui.rs`,
  `rail_ui.rs`, `shelf_ui.rs` and `shell_ui.rs`. A unit test pins the full
  right-panel section order. `RightPanelSnapshot` captures the object name,
  summary, selection lines and last command before sections draw, so a click
  cannot change later sections in the same frame; `shelf_ui.rs` shares the
  falloff picker and symmetry checkboxes between Sculpt and Hair. Mobile stays
  deferred in `BACKLOG.md`.
- Checks: fmt, clippy, workspace tests (644), rustdoc and wasm `cargo check`
  pass. `dist/web` was not rebuilt or redeployed, so Preview still serves the
  previous build. No visual change was made.

## 44. UI review pass: focused Generator, tools, selection and bone paths

- The right panel keeps its normal sections, but clicking `Generate` (from the
  start screen or the panel) sets a focused mode that shows only Generator.
  Pressing N, changing mode or picking another tool restores the full panel.
  The start screen shows the same six base shapes as the shelf (Cube, Plane,
  Cylinder, Cone, Icosphere, Quadsphere) plus `Generate…` and `Import`.
- Generator choices are grouped into `Plants`, `Trees`, `Fungi`, `Sea life` and
  `Creatures`; a second dropdown lists only the kinds in the chosen category.
  `mesh.generate` is additive: it places the new shape right of the existing
  bounds with a gap, selects the new faces and keeps the old vertices first.
  Hair, mask, paint, rig, pose and keyframe paths stay: old mask values keep
  their slots and new vertices start at 0; new vertices weight to the root bone
  when a rig exists; new faces are packed into their own free UV atlas cells
  (non-overlapping cells, with margins around old charts when they fit and
  adaptive smaller cells or tighter margins on small atlases) so old painted
  faces, layer pixels and covered texels stay unchanged; if there is no free
  room for every new face the command fails without changing the document.
  The live tessellation preview resets. On an empty document it fills the scene as before.
- `Icons only for selection buttons` moves into the Settings menu. Default
  shortcuts become Select A, Move G, Size S, Rotate R, Draw D, Slice X,
  Push/Pull P, Extrude E, Inset I, Bevel B, Loop cut L, Cloth C, Hair H and
  Delete Del. Delete is not rebindable (no Delete picker; the settings grid
  shows a fixed `Del` row and physical Del always deletes). Settings files are
  versioned (`version: 2`): legacy files keep custom keys and deliberate
  clears for Move/Size/Rotate/Draw, get the new Model defaults for old `null`
  entries, and ignore the old Delete letter.
- Selection mode buttons convert the current selection before switching pick
  mode: edges expand to touching faces, faces expand to all their edges and
  vertices, vertices expand to touching edges/faces, and Object mode expands
  faces to whole linked pieces.
- Cloth and Hair are separate Model rail tools below a separator, with `C` and
  `H` shortcuts. Their options live in the bottom shelf; clicking an object in
  the viewport applies the active tool to that object. The existing right-panel
  Cloth/Hair controls stay for existing selections. Hair settings add model
  types (strands, patches, leaves, feathers) and a stiffness value (0 soft and
  drooping .. 1 straight). `hair.set` changes only the fields given.
- Animate has rail tools Paint, Erase, Add Bone, Move Bone, Edit Bone and
  Remove Bone with viewport click/drag editing, a shelf timeline with Play/
  Pause, time/length fields, ticks, all-bone key dots, scrubbing and Space
  playback toggle, Set Key/Remove Key/Clear Path, and `rig.add_bone`,
  `rig.edit_bone` (optional `connected`/`part` joined edits), `rig.remove_bone`,
  `rig.set_key` (optional `position` and Euler XYZ `rotation` degrees),
  `rig.remove_key`, `rig.clear_path`, `rig.evaluate`. Add Bone starts on its
  parent's tail; connected Edit Bone drags move joined joints and children;
  Move Bone turns the picked bone around its posed head (Shift-drag moves it),
  poses the skinned mesh and commits one `rig.pose`. Keyframes store model-space
  bone head positions and local delta rotations (`BoneKeyframe { time,
  position, rotation }`), interpolating positions linearly and rotations by
  slerp; paths draw visibly in the viewport and persist in `.simp` (rotation
  defaults to identity for older files) and undo history. Interrupted Edit
  Bone/Move Bone drags restore the pre-drag rest rig or pose without adding
  history.
- Rail overflow scrolls vertically so the extra tools stay reachable at the
  720×480 minimum window size. A clean Xvfb start-screen shot at 1280×800
  confirmed the eight start buttons, new rail section and shortcut labels.
  Checks: fmt, clippy, workspace tests (661), rustdoc and wasm `cargo check` pass.
- Review pass (2026-12-19): all focus clears go through
  `clear_generator_focus`; F tool swap, the Draw shortcut swapping shape and
  picking a Draw shape from the Draw panel restore the focused Generator
  panel like other tool picks. `select_animate_tool` uses the shared
  `cancel_pointer_edit` instead of a duplicate restore; `cancel_weight_stroke`
  is shared by pointer cancellation, bone removal, bone drag start and bone
  picker changes; and `cancel_pointer_edit` restores a live pose preview and
  syncs the displayed pose angles before mode, tool, undo/redo, picker or
  dialog changes. Added app tests for F/Draw/Draw-panel focus clearing,
  switching Animate tools during an Edit Bone drag or live weight stroke, and
  cancelling a live pose preview. Checks: fmt, clippy, workspace tests (672),
  rustdoc, wasm check and a release wasm web build pass.
- AppImage rebuild (2026-12-19): `./packaging/build-appimage.sh` wrote
  `dist/SIMP-0.1.0-x86_64.AppImage` (8,239,608 bytes, sha256
  `478daeff...cc6072e`) for manual review, with its checksum and README.
  Checksum, `--version`, `desktop-file-validate`, CLI `run`/`check`/`shot`,
  clean Xvfb `--open --frames 5 --ui-shot` and
  `./packaging/check-ubuntu2204.sh` all pass.
- Browser demo layout update (2026-12-19): rebuilt `dist/web` with the current
  wasm (new right-panel sections and focused Generator panel, categorized
  Generator menus, Cloth/Hair rail, fixed Delete, Settings menu/version 2 and
  Animate tools): 8 public files, 12.26 MiB, wasm 12,667,193 bytes (sha256
  `cff8d6c7...22ba59a`). Updated `packaging/smoke-web.py` for the Settings
  modal checkbox, category/type menu positions, missing `shell` flow with the
  focused Generator panel, full/focused seed coordinates and additive
  generated-part comparisons (old vertices kept, visible seed repeated).
  Updated   `packaging/README-web.md`. Checks: `packaging/build-web.sh` and its
  deploy check, `test_check_web_deploy.py`, `test_check_web_live.py` and
  `packaging/smoke-web.py` pass (the smoke check also confirms focus hides
  Import GLB and Paint mode restores it); 19 screenshots captured with key
  states inspected. Preview not redeployed.
- Browser Animate bone drag cancellation smoke (2026-12-19): extended
  `packaging/smoke-web.py` with `check_animate_bone_drag_cancellation` (36
  `ok:` checks total). It opens a rigged cube fixture in Animate, picks Edit
  Bone, drags the tail with the mouse held, saves the moved live preview, and
  cancels the drag first with the `1` mode-switch key and then with a Weight
  Erase rail click while the mouse stays down; the rest rig is saved and
  compared both while held and after release. The rail click uses synthetic
  canvas/document PointerEvents because WebDriver cannot press a second mouse
  button during the held drag, and key/save actions avoid `ReleaseActions`.
  Screenshots 28-29 capture the cancelled mode-switch and rail-click states.
  `packaging/README-web.md` and `dist/web/README.md` were left unchanged so
  `packaging/check-web-live.py` stays passing without a Preview deploy. Checks:
  `python3 -m py_compile packaging/smoke-web.py`,
  `./packaging/smoke-web.py --screenshots /tmp/simp-web-smoke-simplify` (36
  `ok:` checks, 30 screenshots; inspected 28-29), `test_check_web_deploy.py`,
  `test_check_web_live.py`, `check-web-deploy.py`, `check-web-live.py` and the
  docs inventory test pass; Preview not redeployed.
- Web README Animate smoke coverage and Preview redeploy (2026-12-19): updated
  `packaging/README-web.md` (copied to `dist/web/README.md`) to describe the
  Animate Edit Bone drag cancellation smoke check and cancelled screenshots in
  the Smoke test section. Redeployed `freebuff-site.json` to Preview
  (operation `3c4e27dd-110f-4934-b6ac-b0a1850039b6`, requestId
  `0cacb675-cbd7-486d-ac67-6db8d1e54d21`, deployed_at
  `2026-12-19T22:58:17.192Z`; Preview `published: true`, Production stays
  unpublished). `python3 packaging/check-web-live.py` passes with all served
  files matching `dist/web` (including updated `README.md`), WASM
  `application/wasm` 12,640,604 bytes SHA-256 `483a3681...8027cf`, and
  deployment headers; deploy/live checker tests (6 and 8), README copy compare
  and `packaging/check-web-deploy.py` pass.
- Animate timeline, connected bones and Move Bone (2026-12-20): added connected
  bone editing in core (`BoneEditPart::{Head,Tail,Whole}`, `JOINT_EPSILON`,
  `Skeleton::is_connected`, `Rig::edit_bone_connected`) and made auto-bone
  extremity chains start on their parent tail. Pose gained
  `rotate_bone_world` (turn about the posed head, keep local translation) and
  `translate_bone_world`. Keyframes now store a local delta rotation beside the
  model-space head, slerp rotations, expose `set_key_pose`/`sample_pose` and
  persist `BoneKeyFile.rotation` with an identity default for old files;
  `rig.edit_bone` accepts `connected`/`part` and `rig.set_key` accepts
  Euler XYZ `rotation` degrees; clearing/removing keys resets pose rotation.
  App Animate rail adds Move Bone (drag turns, Shift-drag translates, one
  `rig.pose` per drag, rest skeleton unchanged, cancellation restores pre-drag
  pose), Add Bone starts on the selected/clicked tail, and Edit Bone drags
  keep connected joints together. The shelf timeline has Play/Pause, Animation
  time and Timeline length (default 2 s), a custom `Timeline` track with ticks,
  all-bone key dots, a draggable white playhead, click/drag scrubbing, looping
  playback from rest and Space toggle. Regenerated `docs/ai` and updated
  README-web for connected Add/Edit, Move Bone and the timeline.
  Checks: fmt, clippy, workspace tests (683), rustdoc, wasm check, native
  build and docs regeneration pass; browser smoke extended to 39 `ok:` checks
  (rotation-key timeline scrub to 45 degrees, Move Bone posing the child bone
  with rest rig unchanged, connected Add Bone; 33 screenshots, inspected
  30-32) and passes. Rebuilt `dist/web` (8 public files, wasm 12,679,480 bytes,
  sha256 `8b22ec0a...49b4ab8`) and deployed Preview at
  `2026-12-20T00:19:23.882Z` (operation
  `d82cf4c7-5dc4-43e9-a1d5-75c6e89ea2e6`, requestId
  `cea2cb97-4cf2-4572-8f4f-cea6c04dc7e5`, `published: true`); Production stays
  unpublished. `check-web-live.py` confirms HTML, WASM and all other served
  files match `dist/web` with headers; deploy/live checker tests (6 and 8)
  pass.
- Animate audit follow-up (2026-12-20): fixed three interaction bugs found by
  review. (1) Add/Edit/Remove Bone now display and pick the rest skeleton and
  Edit Bone drags rest joints through the rest handle, so editing stays under
  the pointer when the rig is posed; Move Bone and weight tools keep using the
  posed skeleton. (2) `rig.set_key`, `rig.remove_key`, `rig.clear_path`
  (optional `time`, default 0 s) and `rig.evaluate` share a rebuild-pose-from-
  rest helper, so clearing a parent path re-solves keyed child translations
  at the right time instead of leaving stale child poses. (3) Escape now
  cancels live Edit Bone, Move Bone, Add Bone and right-panel pose edits and
  restores their pre-drag state without adding history. Clicking a timeline
  key dot now selects its bone and exact key time (extending the timeline if
  the key is beyond it), making Remove Key usable without pixel-precise
  scrubbing. Added app test `animate_rest_edit_while_posed_and_escape_cancels_drags`,
  tools tests `rig_clear_path_reevaluates_remaining_paths_at_time` and
  `keyframe_without_rotation_loads_as_identity`, and extended the timeline
  test for key-dot clicks. Checks: fmt, clippy, workspace tests (686: app 250,
  core 335 + 15 integration, mcp 4, render 13, tools 67), rustdoc, wasm check,
  native build, docs regeneration/inventory and `docs::tests` (7) pass; browser
  smoke 39 `ok:` checks passes on the final build. Rebuilt `dist/web` (8 public
  files, wasm 12,680,186 bytes, sha256 `91fbdd27...3a414b12`) and redeployed
  Preview at `2026-12-20T00:48:40.941Z` (operation
  `5d28420e-1d4f-488c-b5f8-b0e5d3ed5316`, requestId
  `0d31a75d-0bcc-48e1-9ee1-38e6e842a575`; `published: true`, Production
  unpublished). `check-web-live.py` matches HTML, WASM and all other served
  files; `check-web-deploy.py` and checker tests (6 and 8) pass.
- Animate presets (2026-12-20): added `crates/simp-core/src/rig/presets.rs`
  with `AnimationPreset::{Idle,Walk,Run,Talk,Wave}`, `ALL`, `name`, `label`,
  `from_name`, `duration` (Idle 2.0 s, Walk 1.0 s, Run 0.6 s, Talk 2.0 s, Wave
  1.2 s), `build(&Skeleton)`, `replace(&Skeleton, &mut Animation) -> Result<(),
  PresetError>`, `PRESET_SAMPLE_COUNT = 8` (9 keys per bone, last key phase 0
  for an exact loop) and `PresetError`. Presets key ordinary main-bone paths, skip missing
  main bones, key root/hips for the bob and convert world-space rotations to
  local delta rotations through rest frames; Walk/Run key hips, spine, chest,
  head, both leg chains and arm chains (Run has bigger stride/swing, bent
  elbows and forward lean); Idle keys core and arms; Talk keys head, chest,
  spine and both arm/hand chains; Wave raises the right arm chain (left
  fallback) with chest/head sway; extra bones are not keyed. `replace` swaps the
  whole animation and leaves it untouched on error. Added registry command
  `anim.add_preset` (`preset` enum string or label, optional 0..=600 s `time`
  default 0 s): replaces all paths, rebuilds pose from rest, evaluates at
  `time` and records one undo step (out-of-range time refused); docs metadata
  and `docs/ai` regenerated. App Animate shelf first row adds a `preset` label
  and Preset Idle/Walk/Run/Talk/Wave buttons before Set Key (iterated from
  `AnimationPreset::ALL`); applying cancels live pointer edits, runs
  `anim.add_preset`, sets timeline length to the preset duration or requested
  command time when longer, seeks the playhead and reports the keyed bone
  count. When undo/redo changes the animation, the app extends a too-short
  timeline to the restored key end, clamps the playhead and re-evaluates the
  restored clip from rest. Tests: 7 core preset tests, tools
  `anim_presets_replace_keyed_paths_evaluate_persist_and_undo` (also rejects
  600.1 s), app `animate_presets_fill_the_timeline_and_keep_tools_working` and
  `animate_preset_undo_restores_timeline_and_pose` (Wave, scrub, Walk, undo).
  Checks: fmt, clippy, workspace tests (696: app 252 + 2 integration, core 342
  + 15 integration, mcp 4, render 13, tools 68), rustdoc, wasm check, native
  build and docs regeneration/inventory (7) pass. Browser smoke extended to 44
  `ok:` checks and 41 screenshots (00-40): `check_animate_presets` applies all
  five presets with exact path sets, 9-key loops, rest-rig preservation,
  replacement and scrubbing (Wave 1.2 s, Walk 1.0 s incl. feet, Idle 2.0 s,
  Talk 2.0 s, Run 0.6 s); screenshots 33-40 inspected. Rebuilt `dist/web` (8
  public files, wasm 12,732,779 bytes, sha256 `89a1f76b...62b2fb1d`); README
  copies identical. Preview was not redeployed, so the live Preview still
  serves the earlier `91fbdd27...3a414b12` build.
- Timeline key dragging (2026-12-20): core `Animation::move_key` moves the
  nearest key within 0.05 s to 0..=600 s, keeps position/rotation and replaces
  a key within 0.0001 s at the target (`AnimationError::MissingKey` for a
  missing source or bone). Registry command `rig.move_key` (`bone`, `from`,
  `to`, optional `time` default `to`) evaluates from rest and records one undo
  step; docs metadata/prose and `docs/ai` regenerated. App timeline drags a
  key dot (7 px reach) with snapping to one fifth of a tick (0.05 s up to
  2.5 s, 0.1 s up to 10 s, else `ceil(duration/12)/5`; endpoints exact),
  previews the retimed pose, sets the playhead, selects the bone, enlarges the
  dot with a ring/guide and shows `moving <bone> key: <time> s` in the
  timeline and status; release commits one `rig.move_key` and reports `moved
  <bone> key to <time> s`; Escape, mode or tool change cancels and restores
  animation, pose and playhead. Empty-track drag still scrubs and playback is
  unchanged. Tests: core `move_key_retimes_replaces_target_and_reports_missing_keys`,
  tools `rig_move_key_retimes_evaluates_persists_and_undoes`, app
  `animate_key_drag_retimes_snaps_shows_bone_and_undoes`. Browser smoke drags
  the 2 s key to a snapped 1.5 s while held (screenshot 32 inspected) and
  checks the saved rotation. Checks: fmt, clippy, workspace tests (699: app 253
  + 2 integration, core 343 + 15 integration, mcp 4, render 13, tools 69),
  rustdoc, wasm check, native build, docs regeneration/inventory (7), browser
  smoke (45 `ok:` checks, 42 screenshots 00-41; preset shots renumbered 34-41)
  pass on rebuilt `dist/web` (8 public files, wasm 12,754,511 bytes, sha256
  `146d6dd7...e2ea5566`); README copies identical. Preview was published after
  this work (next entry).
  Audit follow-up: dot hits need the pointer inside the key lane so edge
  presses still scrub; stacked keys from multiple bones prefer the selected
  bone's key (presets), unselected dots draw under the selected/moving dot,
  and hovering a dot shows `key <bone>: <time> s`. App test covers a stacked
  second keyed bone for both selected bones, hover text, Escape and
  mode-switch cancel, and edge-press scrubbing; README copies updated.
- Web Preview publish (2026-12-20): published the current `dist/web` build
  with the aligned Generator dropdowns, 0° rest pose fields and Animate
  timeline key dragging to Preview at
  `https://simp-browser-demo-qc2cik-preview.freebuff.site` (`deployed_at`
  2026-12-20T09:17:41.709Z, operation
  `653a8d4d-3761-4f7f-92b6-412d44159aee`, requestId
  `f7937147-e9f9-41f4-82c8-e31e61aaa1d0`; `published: true`, Production
  unpublished). `check-web-live.py` passes: HTML, WASM `application/wasm`
  12,754,511 bytes SHA-256 `146d6dd7...e2ea5566`, and 5 other served files match
  `dist/web` with headers. The live page loaded all assets with HTTP 200 in the
  local Browser panel (no GPU adapter there, so live rendering was not
  visually checked).
- Live Preview smoke and mobile view check (2026-12-20): `packaging/smoke-web.py`
  gained `--url URL` to drive an already running site (no `--web-dir` check and
  no local server; prints `checking live URL ...`) and a new rest-pose step at
  the end of the Animate timeline check (fresh rigged fixture, `6` and `N` open
  the right panel, scrollbar drag from y 150 to 300 at 10 px from the right
  shows `Rig`, `2 bones, pose: rest`, `Pose 1`, `root`, `X 0°`, `Y 0°`,
  `Z 0°`, `Reset Pose`; it captures `42-animate-rig-rest.png`, saves and
  requires the rest rig and identity pose, then reloads; displayed fields were
  confirmed by inspecting the screenshot). The live run against
  `https://simp-browser-demo-qc2cik-preview.freebuff.site/` passed 46 `ok:`
  checks and 43 screenshots (00-42); inspected 10/11/12 (aligned Generator
  dropdowns, missing-kind note), 30, 32 (held key drag label and status), 33
  and 42 (rest pose fields). Mobile views were forced with Firefox BiDi at CSS
  390x844 and 844x390, DPR 1, iPhone UA (touch not enabled, so mouse input
  only): portrait Generator `Sea life`/`Shell` Generate worked, Rig `X/Y/Z 0°`
  showed after a panel scroll, and the timeline right key dot dragged from
  x 373.5 to 284.0 snapped to 1.5 s keeping rotation and rig; landscape
  Generate needed 100 px panel scroll then a click at y 205, Rig needed three
  scrolls, and the timeline dot dragged from x 827.5 to 624.5 snapped to
  1.5 s keeping rotation and rig. Shortcomings: no responsive layout (portrait
  top bar overlap and hidden tabs/buttons, clipped first-run overlay, 30 px
  viewport with rail and panel open, wrapped Animate shelf labels, truncated
  status lines; landscape short right panel and ~233 px viewport with panel
  open, type menu over the shelf), small hit targets (7 px key reach, 12 px
  key lane, 10 px scrollbar, 26 px rail rows) and hover-only hints. README
  copies stay identical and unchanged (not republished); `dist/web` unchanged.

## 45. Compact mobile browser layout

- Request (2026-12-20): fix the mobile browser layout shortcomings found in
  the forced portrait and landscape checks: stop top-bar overlap, keep tabs
  and Save/Settings reachable, fit the first-run overlay, make the viewport
  usable with the panel open, and enlarge timeline, scrollbar and rail hit
  targets. Keep existing smoke checks and docs passing.
- Breakpoints and shared sizes (`main.rs`): `compact_shell` is true below
  600 px width or 460 px height; `narrow_shell` is true below 600 px width.
  Desktop tests at 720×480 and 1280×800 stay on the unchanged desktop layout.
  `rail_button_size` makes compact rail buttons 92×38 px (desktop 92×26) and
  `rail_button_height` gives branch panel rows the same height. `frame_ui`
  wraps the shell in a `ui.scope` that sets compact scrollbars to 18 px
  (`floating_width` 8, handle min length 32).
- Top bar and start screen (`shell_ui.rs`, `main.rs`): desktop stays one row
  with Settings beside Save. Narrow portrait uses three rows: SIMP,
  separator, truncated document name and Settings; wrapped mode tabs; wrapped
  Undo/Redo/Open…/Save As…/Save. All existing hit labels and hints remain.
  The first-run overlay wraps title, subtitle, browser note and hint with
  `painter.layout` and flows the eight start buttons into a measured grid
  inside the viewport. In `narrow_shell` the status bar wraps both its summary
  row and status text, so touch users see the full line without hovering.
- Panels and rails (`panel_ui.rs`, `paint_ui.rs`, `branch_panel.rs`,
  `rail_ui.rs`): narrow portrait shows the right panel as a resizable bottom
  sheet above the shelf (`panel_sheet`) and the UV Editor as a bottom sheet
  (`paint_uv_sheet`), keeping the viewport full width beside the rail. Short
  landscape keeps side panels at 220 px (right panel) and 180 px (UV Editor).
  Branch panel is 96 px wide in narrow shells; rail, branch and Paint rail
  rows use 38 px buttons in compact shells.
- Timeline and checks (`shelf_ui.rs`, `main.rs`): compact timeline is 48 px
  tall with 16 px key reach, 20 px key lane and larger dots; desktop remains
  30 px/7 px/12 px with the same smoke coordinates. New app tests cover
  portrait reflow/first-run fit/rail height, portrait wrapped status text,
  landscape layout and viewport, timeline off-centre key grab at 12 px
  horizontal/15 px vertical offset, and a panel scrollbar drag starting 14 px
  from the right. In the temp build
  `/tmp/simp-web-mobile` existing smoke passed 46 `ok:` checks and 43
  screenshots; local Firefox BiDi probes at 390×844 and 844×390 visually
  confirmed the compact shell and dragged a key to 1.5 s with rotation and rig
  kept. `dist/web` and Preview were not touched; README copies stayed
  identical.

## 46. Compact mobile touch browser smoke

- Request (2026-12-20): add browser smoke coverage for the compact portrait and
  landscape layout with touch input enabled, including timeline key dragging
  and panel scrolling.
- `packaging/smoke-web.py`: `start_firefox` enables touch testing prefs
  (`dom.maxtouchpoints.testing.value` 5, `dom.w3c_touch_events.enabled` 1,
  legacy touch APIs, coarse pointer capabilities) and writes a profile chrome
  `userChrome.css` min-width override so `WebDriver:SetWindowRect` reaches
  exact 390x844 portrait and 844x390 landscape inner viewports. Added
  `set_browser_viewport`, `touch_tap`, `touch_drag`, `touch_release`,
  `require_touch_layout`, touch event probes and `check_mobile_touch_layout`
  at the end of `run_checks`. Both orientations assert the exact viewport,
  full-viewport canvas and coarse touch input (`maxTouchPoints`, `ontouchstart`,
  `(pointer: coarse)`); touch-scrub the timeline to the 45 degree pose;
  touch-drag the panel scrollbar to expose Reset Pose and tap it, requiring
  the pose to return to rest; touch-drag the 2 s key dot to 1.5 s with held
  and dropped screenshots, requiring keys, rotation and rig to be kept; and
  require touchstart/touchmove/touchend plus `pointerType: "touch"` pointer
  event counts. New screenshots are 43-52 (start, Animate, panel scrolled,
  key held, key dropped for each orientation).
- Verification: full smoke against `/tmp/simp-web-mobile` passed 56 `ok:`
  checks and 53 screenshots (00-52); screenshots 43-52 inspected. One
  intermediate full run timed out at the existing painted ZIP immediate-reload
  recovery flush; the rerun passed all 56 checks. Follow-up (2026-12-20):
  `check_painted_recovery` now takes before/after viewport screenshots,
  requires the Paint layout to replace Model (at least 20,000 body pixels,
  retrying one missed 3 key), then requires at least 1,000 changed central
  pixels for the brush stroke (retrying one dropped drag), and raises an
  explicit setup error instead of treating a missed mode key, stroke or
  failed open as a recovery timeout; the recovery wait and ZIP checks stay
  unchanged. Full smoke and injected mode/stroke/open-failure checks passed.
  Packaging checkers and live check pass; `dist/web` and Preview were not
  changed, so the README copies stayed identical and unchanged.

## 47. GitHub publication preparation (2026-12-29)

- Request: get the project up on GitHub. Added root `README.md` (overview,
  work modes, build and run for desktop, AppImage and browser demo, CLI and
  agent tools, docs table, MIT license note) and `LICENSE` (MIT, Copyright
  (c) 2026 AcMcCrank). Added `docs/images/rocket_snail.jpg` and
  `docs/images/cthulhu.jpg` (JPEG copies of `shots/rocket_snail_v4.png` and
  `shots/cthulhu.png`) for the README.
- `.gitignore` now also ignores `*.simp.autosave`, `*.simp.bak`, `/shots/`,
  `/.cloud-attachments/` and `/.freebuff/`, and un-ignores the tracked test
  fixture `crates/simp-app/tests/fixtures/tree-grow.simp` (a copy of
  `shots/tree-grow.simp`) that the two tree-clip timeline tests in
  `crates/simp-app/src/main.rs` now load, so a fresh clone passes them; the
  ignored `vector_base_shader_cthulhu_comparison` in `simp-render` skips when
  the local `shots/cthulhu-animations.simp` is absent.
  `packaging/build-web.sh` and `packaging/build-appimage.sh` no longer pass
  `--offline` to Cargo, so a fresh clone can fetch the crates it needs. M8
  project README and LICENSE are now present; `.deb` and profiling remain.
- Initialized git on branch `main` and made the initial commit. Installed
  GitHub CLI 2.108.0 in `~/.local/bin/gh` (official `linux_amd64` tarball,
  checksum verified), signed in as `pyrestriker` with the device flow
  (`--hostname github.com --git-protocol https --web`), selected `gh` as the
  Git credential helper and set the repo-local identity to `AceMcCrank
  <3858960+pyrestriker@users.noreply.github.com>`. The initial commit author
  was amended to that identity (commit `762df86`) and `main` was pushed to
  the new public repository `https://github.com/pyrestriker/simp` (description
  set, MIT license detected, default branch `main`). The first push to the
  empty repository got HTTP 401 on `git-receive-pack`; a temporary helper
  pushed the first commit, and later `git push` with the gh helper worked.
  Temporary test branches `cred-test` and `cred-test2` were deleted. No
  release was made. Updated `MAP.md` and `DIARY.md`.

## 48. Clippy 1.100 lint fixes in simp-core (2026-12-29)

- Fixed the five lint errors that stopped `cargo clippy --workspace
  --all-targets --offline -- -D warnings` under Rust 1.100.1:
  `explicit_counter_loop` in `mesh/mod.rs` (`to_triangles_visible` now loops
  `for corner in 0..corners`), `type_complexity` in `paint/mod.rs` (new
  private `CoverageAndSamples` alias for `coverage_with_samples`),
  `too_many_arguments` in `paint/mod.rs` (new private `VectorPixelContext`
  carries channel, resolution, default colour, opaque-layer flags, tile lists
  and grid width for `vector_pixel`, `vector_texel_rgb` and their callers; the
  `#[allow(clippy::too_many_arguments)]` on `vector_texel_rgb` was removed),
  and two
  `needless_range_loop` lints in `smooth/normals.rs` (`face_areas` and
  `face_normals` now iterate with `enumerate`). No behaviour change.
- Checks: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets
  --offline -- -D warnings`, `cargo test --workspace --offline --
  --test-threads=1` (909 passed, 0 failed) and `RUSTDOCFLAGS="-D warnings"
  cargo doc --workspace --no-deps --offline` all pass. `MAP.md` updated with
  the 2026-12-29 verified checks and the gh CLI/remote state; `DIARY.md`
  updated.

## 49. GitHub Actions workspace checks (2026-12-29)

- Added `.github/workflows/checks.yml` ("Workspace checks"). On pushes and pull
  requests to `main`, one `ubuntu-24.04` job with read-only `contents`
  permission and a 45-minute timeout installs `libvulkan1` and
  `mesa-vulkan-drivers` (lavapipe), installs Rust 1.100.1 with rustfmt and
  clippy, caches Cargo and build output with `Swatinem/rust-cache@v2`, and
  runs `cargo fmt --all --check`, `cargo clippy --workspace --all-targets
  --locked -- -D warnings`, `cargo test --workspace --locked --
  --test-threads=1` and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace
  --no-deps --locked`. CI uses `--locked` and does not pass `--offline`, so a
  fresh runner can fetch crates.
- Local runner simulation on 2026-12-29: the workspace tests pass with
  `DISPLAY` and `WAYLAND_DISPLAY` unset on Mesa lavapipe (`lvp_icd.json`):
  909 passed, 0 failed, 2 ignored, no GPU-test skips.
- First GitHub Actions run `52571032558` (event `push`, commit `9bd570a`)
  completed with `success` on 2026-12-29: all steps passed with a cold cache
  in 11 min 21 s (clippy 2 min 29 s, tests 7 min 59 s including the test
  build, rustdoc 7 s; the cache was saved afterwards). Workspace tests
  reported 909 passed, 0 failed, 2 ignored, with render suites taking 8.98 s
  and 10.22 s as in the local lavapipe run. URL:
  https://github.com/pyrestriker/simp/actions/runs/52571032558

## 50. Windows x86_64 EXE build and Wine test (2026-12-29)

- Request: build a Windows EXE for Windows users and test it with Wine. The
  workspace already compiled for `x86_64-pc-windows-msvc`. Windows support
  changes: `settings.rs` uses `%APPDATA%\simp\settings.json` (absolute
  `APPDATA`, else `%USERPROFILE%\AppData\Roaming`) through
  `config_root_from_windows`, keeping the XDG/HOME rule on Linux; `picker.rs`
  Home prefers `USERPROFILE` on Windows (Wine also sets `HOME` to a Unix
  path); `vector_export::write_folder` removes an existing empty target folder
  before the staging rename on Windows, because Windows cannot rename a folder
  over an existing folder. File overwrites needed no change: Rust's
  `std::fs::rename` on Windows calls `MoveFileExW` with
  `MOVEFILE_REPLACE_EXISTING`.
- Build: added `packaging/build-windows.sh` and `packaging/README-windows.md`.
  The script installs the `x86_64-pc-windows-msvc` target and `cargo-xwin`
  when missing, finds LLVM `clang`/`lld-link`/`llvm-lib`/`llvm-rc` (wrapping
  `clang` as `clang-cl` when needed), runs `cargo xwin build --release -p
  simp-app --locked --target x86_64-pc-windows-msvc`, copies the 21 MB
  `simp.exe` to `dist/SIMP-0.1.0-windows-x86_64.exe`, writes its `.sha256` and
  copies `README-windows.md` to `dist/`. Local tools: `cargo-xwin` 0.25.0
  built with Rust 1.100.1, LLVM 19.1.7 tools, a `clang-cl` wrapper
  (`clang --driver-mode=cl`) and the xwin CRT/SDK cache in
  `~/.cache/cargo-xwin`. `cargo xwin check --workspace --all-targets --locked
  --target x86_64-pc-windows-msvc` and `cargo fmt --all --check` pass.
- Wine test (2026-12-29): used the installed Lutris Wine-GE 8-26 runner
  (`wine-8.0-3001-g39021e609a2 (Staging)`) with a private prefix under `/tmp`,
  `WINEDLLOVERRIDES=mscoree,mshtml=`, private Xvfb `:97` at 1280x800, Mesa
  lavapipe (`VK_ICD_FILENAMES` and `VK_DRIVER_FILES` set to `lvp_icd.json`),
  `WGPU_BACKEND=vulkan` and `WINEDEBUG=-all`. Passed: `--version` (`simp
  0.1.0`), `--help`, `cmd mesh.add_primitive ... --json`, `run script.json
  --doc model.simp --json` create and overwrite, `check model.simp --json`,
  `check tree.simp` (tracked fixture), `shot model.simp` iso and front plus
  overwriting the existing PNG, `shot tree.simp` (1280x800 PNGs viewed: red
  cube and green tree on the grid), APNG export and overwrite (`anim.apng`, 2
  frames), PNG frame folders new and pre-existing empty, Vector UV export into
  a pre-existing empty folder (the `vector_export` Windows fix), `mcp`
  initialize and `tools/list`, and the GUI with `--open model.simp --frames 8
  --shot --ui-shot` and `--open tree.simp --frames 8 --ui-shot` (12 frames,
  30-32 fps, `wgpu Vulkan`; both 1280x800 window screenshots viewed). Under
  Wine the default wgpu backend fails with `RequestDeviceError ...
  Device(Lost)` (Wine DX12 path), so the window needs `WGPU_BACKEND=vulkan`;
  winevulkan also needs an X display even for headless `shot`. Not tested on
  physical Windows hardware. The EXE is not committed (`dist/` is ignored) and
  no release was published.
- Audit pass: the first EXE imported `MSVCP140.dll` and `VCRUNTIME140.dll`, so
  it would fail on a clean Windows machine without the VC++ Redistributable.
  `build-windows.sh` now links the static MSVC CRT
  (`-C target-feature=+crt-static`), checks the Clang tools before installing
  the Rust target and `cargo-xwin`, and builds the LLVM PATH list without
  unquoted `ls`. The rebuilt EXE (2 min 49 s, sha256
  `924c1c5f2f453c2e363f52580448e66ac3103a5ecada996c94ca12eb52db4b2f`)
  imports only Windows system DLLs (checked with `llvm-readobj
  --coff-imports`: kernel32, ntdll, user32, gdi32, dwmapi, dxgi, ole32,
  oleaut32, shell32, setupapi, opengl32, imm32, uxtheme, bcryptprimitives,
  api-ms-win-core-synch-l1-2-0; no `MSVCP140.dll`, `VCRUNTIME140.dll` or
  `api-ms-win-crt-*`). The one cargo warning is `LNK4099` missing PDB paths
  for `libcmt.lib`/`libvcruntime.lib`; the build succeeds. `main.rs::
  running_under_wine` checks `wine_get_version` in `ntdll.dll` and sets
  `WGPU_BACKEND=vulkan` for GUI startup when the variable is unset; the
  rebuilt EXE's GUI passed under Wine with no backend override (12 frames,
  29 fps, `wgpu Vulkan`, 1280x800 UI screenshot viewed).
  `config_root_from_windows` and its test are now gated `any(windows, test)`
  with absolute temp-dir paths, so the Windows settings-folder rule runs on
  Linux (test count 910); `vector_export::write_folder` recreates the removed
  empty target folder if the Windows rename fails; `packaging/README-windows.md`
  fixes Command Prompt JSON quoting (verified with `cmd /c` under Wine,
  including `echo ... | simp.exe mcp`), lists `clang lld llvm` and shows the
  Xvfb start command. Re-ran on the rebuilt EXE under Wine: `--version`,
  `check model.simp --json`, `run script.json --doc model.simp --json`
  overwrite, Vector UVs export into a pre-existing empty folder, `cmd.bat`
  quoting and MCP pipe, and the GUI without `WGPU_BACKEND`. Linux checks after
  the audit fixes: fmt, clippy, 910 passed/0 failed/2 ignored, rustdoc and
  `cargo xwin check --workspace --all-targets --locked --offline --target
  x86_64-pc-windows-msvc` all pass.

## §51 Settings About links for Linux, Windows and web

- The Settings About section now has one row `Ko-fi · GitHub · Made with
  Freebuff`. `GitHub` opens `https://github.com/pyrestriker/simp` and
  `Made with Freebuff` opens
  `https://freebuff.com/?ref=ref-40f97a48-53f5-4273-af33-de0a243865ab&via=rewards_link`;
  `Ko-fi` stays `https://ko-fi.com/acemccrank`. Each link is an
  `egui::Hyperlink::from_label_and_url(...).open_in_new_tab(true)` with a
  `hover_hint`; the row keeps the 720×480 modal fit. Constants live in
  `crates/simp-app/src/main.rs`: `GITHUB_URL`, `FREEBUFF_URL`,
  `FREEBUFF_LABEL` and the `ABOUT_LINKS` label/URL/hint table.
- `Cargo.toml` enables the eframe `links` feature. Without it native clicks
  only log `Cannot open url - feature "links" not enabled`. `Cargo.lock` adds
  `webbrowser` 1.2.9 plus `url`/`icu_*` crates. Native clicks use
  `webbrowser`; the web build calls `window.open(url, "_blank")` because the
  links open in a new tab.
- Tests: `the_about_links_open_their_pages` replaces the Ko-fi-only test and
  checks the labels `Ko-fi`, `GitHub` and `Made with Freebuff`, their exact
  URLs as literals, hints and `open.new_tab` true; the About text and
  720×480 fit tests cover the row.
- Rebuilt and checked all three versions:
  - Linux AppImage `dist/SIMP-0.1.0-x86_64.AppImage` (sha256
    `d54c58f9bf25e49d9121db4f30530d36c99faf01b5535692e11c3d7fc3477e8c`):
    GUI on private Xvfb `:96` with a `BROWSER` stub; the Settings screenshot
    was viewed and clicking GitHub and Made with Freebuff logged both exact
    URLs.
  - Web `dist/web/`: the rebuilt demo was clicked in a browser on a private
    server; `window.open` got both exact URLs with target `_blank`, and the
    Settings screenshot was viewed.
  - Windows EXE `dist/SIMP-0.1.0-windows-x86_64.exe` (22 MB, sha256
    `6616e531edce9761da249439af7f192f9467ad62ab8cca8ec2ededd4d53865d5`):
    static MSVC CRT; `llvm-readobj --coff-imports` lists only Windows system
    DLLs, now including `shlwapi.dll` (no `MSVCP140.dll`/`VCRUNTIME140.dll`
    or `api-ms-win-crt-*`). Under Wine the Settings screenshot was viewed and
    clicking GitHub and Made with Freebuff passed both exact URLs to a
    registry URL-handler stub.
- The live web Preview was not redeployed at that time; a GitHub release
  followed in §52. Final Linux checks: fmt, clippy, workspace tests (910
  passed, 0 failed, 2 ignored), rustdoc and `cargo xwin check --workspace
  --all-targets --locked --offline --target x86_64-pc-windows-msvc` pass.

## §52 GitHub release v0.1.0

- Published the first public GitHub release `v0.1.0` at
  https://github.com/pyrestriker/simp/releases/tag/v0.1.0 on 2026-12-29.
  `main` and tag `v0.1.0` both point at commit `16a0bea`; the release is
  latest, not draft and not prerelease.
- Assets (all `state: uploaded`; downloaded copies match these SHA-256
  digests):
  - `SIMP-0.1.0-x86_64.AppImage` (9,071,096 bytes, sha256
    `d54c58f9bf25e49d9121db4f30530d36c99faf01b5535692e11c3d7fc3477e8c`)
  - `SIMP-0.1.0-windows-x86_64.exe` (22,150,144 bytes, sha256
    `6616e531edce9761da249439af7f192f9467ad62ab8cca8ec2ededd4d53865d5`)
  - `SIMP-0.1.0-plugin.zip` (82,691 bytes, sha256
    `b55e28a3183a5e205051a151b27da004043c2ace4bc80635ad6ed5eac8f9baf1`):
    `plugins/simp` zipped with top-level `simp/`, 29 files; the extracted copy
    matches `plugins/simp`.
  - `SIMP-0.1.0-source.tar.gz` (2,105,120 bytes, sha256
    `9d016733f4a7daa809208f71c4ee6ed233efd7e6a0d392a186ddd2fdc6e0c6cc`):
    `git archive` of tag `v0.1.0` with top-level `SIMP-0.1.0/`, 311 tracked
    files, no `dist/` or `target/`.
- Release notes list the four files and their full SHA-256 checksums; the
  browser demo is not an asset.

## §53 Windows documentation in README (2026-12-29)

- Expanded the root `README.md` Windows EXE section into full Windows
  documentation: release download, 64-bit Windows console program note,
  PowerShell and Command Prompt examples, `%APPDATA%` settings path, checksum
  check, CLI and stdio MCP examples, `simp.exe` on `PATH` for the agent plugin,
  the Linux cross-build steps and the Wine test note. The intro and status
  mention the portable Windows EXE, the Linux build heading is now `Linux
  desktop app`, and the docs table still points to
  `packaging/README-windows.md`.

## §54 GitHub release v0.1.1 and Preview web update (2027-01-02)

- Bumped the workspace crates, `Cargo.lock`, both plugin manifests and
  current-version docs to `0.1.1`. Checks passed: fmt, clippy `-D warnings`,
  rustdoc `-D warnings`, workspace tests serial (979 passed, 0 failed, 2
  ignored), `sync-plugin.sh --check`, `plugin_package` (3),
  `simp check shots/blurbie-vein.simp` and `packaging/check-ubuntu2204.sh` on
  Ubuntu 22.04.5.
- Windows x86_64 EXE rebuilt on 2027-01-02 with the static MSVC CRT
  (`dist/SIMP-0.1.1-windows-x86_64.exe`, 22,655,488 bytes, sha256
  `13230b868d5da0cbc89e9417bef73d16a3087c39b0b8cd9196b59d31a0af1cf5`; only
  Windows system DLL imports). Tested under Lutris Wine-GE 8-26 with Xvfb and
  lavapipe: `--version` (`simp 0.1.1`), `--help`, `cmd --json
  mesh.add_primitive`, `run`, `check` (`model.simp` and
  `shots/blurbie-vein.simp`), `mcp` initialize/tools/list, headless `shot`
  iso/front and GUI `--open model.simp --frames 8 --shot --ui-shot` (12 frames,
  29 fps, `wgpu Vulkan`). A fresh Wine prefix stalled at the update dialog; the
  existing prefix was reused. Not tested on physical Windows hardware.
- Linux AppImage rebuilt (`dist/SIMP-0.1.1-x86_64.AppImage`, 9,218,552 bytes,
  sha256 `919ecb2c1be2032e8561db8f488605143f1d370c0fcdc28cfe2e12b191a48f26`):
  checksum OK, `--version` `simp 0.1.1`, `check shots/blurbie-vein.simp` OK,
  `desktop-file-validate` OK and the Ubuntu 22.04.5 CLI/MCP/GUI check passed.
- Web `dist/web/` built (9 public files, 13.49 MiB, wasm 13,946,389 bytes,
  sha256 `935275a05d8e057d0d15e16f7bb947aa04876a61bc149680bb17ecb6ee7c2046`).
  `packaging/smoke-web.py` was updated for the three-lane timeline desktop and
  compact landscape/portrait layouts; the full smoke passed locally.
- Committed release changes as `6e25f16` (`Release SIMP 0.1.1`), pushed `main`
  and tag `v0.1.1`, and published public latest release `v0.1.1` (not draft or
  prerelease) at https://github.com/pyrestriker/simp/releases/tag/v0.1.1.
  Assets (all uploaded; downloaded copies match):
  - `SIMP-0.1.1-x86_64.AppImage` (9,218,552 bytes, sha256
    `919ecb2c1be2032e8561db8f488605143f1d370c0fcdc28cfe2e12b191a48f26`)
  - `SIMP-0.1.1-windows-x86_64.exe` (22,655,488 bytes, sha256
    `13230b868d5da0cbc89e9417bef73d16a3087c39b0b8cd9196b59d31a0af1cf5`)
  - `SIMP-0.1.1-plugin.zip` (92,136 bytes, sha256
    `8a9bb4a7b0a328f0d71d3835bc28abf9568d9e18b13462ff62d0bd6d4ba56ba8`):
    `plugins/simp` zipped with top-level `simp/`, 29 files; extracted copy
    matches `plugins/simp`.
  - `SIMP-0.1.1-source.tar.gz` (2,215,180 bytes, sha256
    `00fc3cb7ec075b28c19825740600f2962e9c2c798bba7e4f2c076152f38e49b8`):
    `git archive` of tag `v0.1.1` with top-level `SIMP-0.1.1/`, 313 tracked
    files, no `dist/` or `target/`.
- Release notes list the four files and their full SHA-256 checksums; the
  browser demo is not an asset.
- Deployed `dist/web` to the existing Preview
  (`simp-browser-demo-qc2cik-preview.freebuff.site`) with manifest
  `freebuff-site.json`, requestId `simp-web-20270102-preview-v0-1-1`,
  operation `8707c512-3569-4559-b050-b6ddaa338b83`, deployed_at
  `2027-01-02T03:05:14.670Z`; inspect shows `published: true`. Production
  remains unpublished. `check-web-live.py` passed for HTML, WASM and 6 other
  files, and full `smoke-web.py` against the live Preview passed in 215 s.
