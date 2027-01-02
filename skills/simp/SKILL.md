---
name: simp
description: SIMP low-poly modelling skill for any AI model. Build deterministic, game-ready low-poly or high-poly assets from primitives and procedural generators, then edit, paint, sculpt, grow hair, rig, animate, check and export GLB/OBJ or an imposter card with the SIMP CLI, app or MCP server. Use for "make a low-poly X", "generate a plant/creature", "paint wood", "rig and walk", "export for Bevy", "export an imposter card" or "fix non-manifold" in any project. Command ids and params always come from TOOLS.json (`references/TOOLS.json` in this skill, `docs/ai/TOOLS.json` in a SIMP checkout), never from memory.
---

# SIMP Low Poly Modelling Skill

Low-poly is a discipline, not a decimate button: **silhouette first, real scale,
every triangle earns its place, numbers before opinions.** SIMP is one command
registry (92 commands) shared by the desktop app, CLI, scripts and MCP.
This skill adapts the Blender LPM workflow to SIMP and general AI models.

Read these first (paths relative to this skill folder; they are bundled copies
of SIMP's `docs/ai/`):

- `references/TOOLS.json` — every command id, param schema, ranges and example.
- `references/MANUAL.md` — concepts, coordinates, selection, brush and paint
  semantics, limits and verification.
- `references/CHECKS.md` — pass limits and numbers (check, budgets, paint, card).
- `references/RECIPES/01`–`10` — tested scripts and prose to copy.

If the SIMP checkout is available, `docs/ai/` has the same files and
`simp docs --out <dir>` regenerates `TOOLS.json` and `MANUAL.md` from the
installed command registry.

## Interfaces and current flow

- **SIMP plugin (preferred):** this portable Agent Plugins package. It bundles
  this skill and a `simp` MCP server (`simp mcp`) exposing `list_commands`,
  `get_command_schema`, `run_commands`, `check_document` and `undo` over one
  open document per session. It needs the `simp` binary on PATH. The session
  starts with an empty document and has no open or save tool: run the script
  with `run_commands`, then run `io.save` with a `path` through
  `run_commands` to write the `.simp` package, and run `io.load` with a
  `path` through `run_commands` to load an existing file.
- **CLI (supported):** `simp run`, `simp cmd`, `simp check`, `simp shot`,
  `simp docs`, `simp mcp`. Use the CLI for scripts, shots, checks and probes
  when MCP is not connected.
- **MCP (deprecated, still supported for legacy clients):** `simp mcp` or
  `simp-mcp` starts the same newline-delimited JSON-RPC 2.0 stdio server; the
  plugin launches `simp mcp`. Same commands and checks as the CLI.
- **Desktop app:** same command registry through panels; Generator has a
  Low/High poly count choice and the Export dialog exports GLB, OBJ or card, with a Vector paint choice between Baked UVs and Keep Poly Shapes (Vector UVs SVG folder).

## Procedure

1. **Brief → budget.** State asset, real size in metres, triangle budget,
   `low` or `high` poly, target (game, Bevy, card, web) and deliverables
   (closed mesh, paint, hair, rig, card). Review budgets: props/kit modules
   under 2,000 tris, hero props 800–1,500, characters/vehicles under 4,000;
   PLAN design target 30,000 per object, hard cap 100,000 (not enforced by
   `simp check`). These review budgets are starting guidelines, not hard
   caps: a detailed hero character can use the 8,000-tri `poly: "high"`
   ceiling or more (the frilled rocket-snail reference is 8,720 tris), and a
   complex creature can need more than 12 closed parts (24–27 in the
   leafwing serpent). State the budget and part count in the brief, and
   report every deviation instead of hiding it.
2. **Part list.** Split the object into 4–12 parts, top-down (a block-out
   guideline; detailed creatures may need more, see step 1). For each part
   pick a base tool, colour and mirroring, and which faces you must select.
   - **Primitives** (`mesh.add_primitive`): `cube`, `plane`, `cylinder`,
     `cone`, `icosphere`, `quadsphere`; params `size`, `poly: "low"|"high"`.
     Replaces the whole mesh and clears the selection. `size` is the cube
     edge, plane side (X and Z), cylinder/cone height (base radius = size/2)
     or sphere diameter. Cube and spheres are centred on the origin and span
     `-size/2..size/2` on Y; plane lies at y = 0 facing +Y; cylinder and cone
     stand on y = 0 around Y. All are centred on X and Z. To ground a cube or
     sphere, `select.all` then `mesh.transform` up by `size/2`.
     `mesh.append_primitive` adds another primitive to the same mesh: with
     `translate` it moves from the primitive's normal origin placement;
     without `translate` it goes right (+X) of the current bounds and sits on
     y = 0. New faces become selected, so `mesh.transform` moves that part
     alone; use it for multi-part props (separate legs, seat, back).
     Low is default (game-ready); high gives the plane a 4×4 grid,
     cylinder/cone 32 sides, icosphere subdivision 2, quadsphere subdivision
     3; cube stays 12 triangles.
   - **Procedural generators** (`mesh.generate`): 77 kinds in 12 categories:
     Plants (`plant`, `fern`), Trees (`bushy_tree`, `leafy_tree`, `pine`),
     Fungi (`mushroom`), Sea life (`coral`, `shell`, `spiral_shell`, `fish`,
     `octopus`, `squid`), Creatures (Biped: `biped` plus `biped_man`,
     `biped_woman`, `biped_sasquatch`, `biped_alien`; Quadruped: `quadruped`
     plus `dog`, `cat`, `bear`, `fox`, `koala`, `capybara`, `snake`; plus
     `spider`, `insect`, `bird`), Platforms (`platform`, `stepped_platform`,
     `ramp_platform`, `round_platform`, `floating_platform`,
     `bridge_platform`), Rocks & minerals (`rock`, `boulder`,
     `crystal_cluster`, `gem`, `geode`, `ore_cluster`), Tools (`hammer`,
     `wrench`, `screwdriver`, `saw`, `axe`, `shovel`, `pickaxe`), Buildings
     (`house`, `cabin`, `shed`, `tower`, `shop`, `barn`), Office (`desk`,
     `office_chair`, `filing_cabinet`, `computer`, `printer`, `bookshelf`,
     `desk_lamp`), Building interior (`door`, `window`, `stairs`,
     `fireplace`, `kitchen_counter`, `bed`, `sofa`, `carpet`, `wall_lamp`) and
     Everyday items (`mug`, `plate`, `book`, `lamp`, `clock`, `bucket`,
     `backpack`, `umbrella`); params `kind`, `seed`, `size`,
     `poly: "low"|"high"`. Same kind, seed, size and poly always give the
     same mesh; sits on the ground; passes check. Every seed changes shape,
     proportions, details and, where applicable, part counts (not only small
     jitter). Low is under 4,000 tris;
     high doubles tube and cone sides, adds one ellipsoid subdivision and
     doubles shell ribs, stays under 8,000 tris. Choose low for game meshes,
     high for close-ups or baking. On a non-empty model the shape is added
     beside the existing +X bounds by the same rule as
     `mesh.append_primitive` without `translate` (gap 0.05 m, or 10% of
     `size` when larger) and its faces become selected; there is no
     `translate` param, so translate the selection to cancel that offset
     before placing it. `bushy_tree`
     is the former `tree`; `tree` still works as an alias. `leafy_tree` builds
     a bare trunk with four to six branches, forks and a top leader; branch
     count, tree height, branch spread and angles and leaf length, curl,
     roughness, stiffness and tint follow the seed. It grows 96 Hair > Leaves
     guides on the branch ends as its foliage (an empty hair layer adopts it;
     a populated Leaves
     layer keeps its settings and gains the guides up to 1024; a populated
     layer of another model is refused so the foliage stays Leaves). Furry
     quadrupeds (`quadruped`, `dog`, `cat`, `bear`, `fox`, `koala`,
     `capybara`), `biped`, `biped_sasquatch` and `carpet` grow a Hair > Fur
     coat (`carpet` is a shag rug and grows fur on its top; same append and
     model-conflict rules as Leaves, and the fur moves with the shape). Eyes
     and noses stay bare. `biped_man`, `biped_woman` and `biped_alien` stay
     bare, and `carpet` is the only furnishing/everyday kind with fur.
     `spiral_shell` rises about 0.18 m along its coil axis, so an upright
     shell leans to one side: render front and back. If a generated part
     misses the brief (a lean, a hole, overlapping ribbons), rebuild that part
     from primitives, commands or a script. `mesh.mirror` mirrors the whole
     mesh across the origin plane and ignores the selection (`weld: false`
     keeps both copies, `weld: true` shares on-plane vertices).
   - **Other build tools:** `cloth.convert`/`cloth.drop` on open shells;
     `hair.set`/`hair.grow`/`hair.stroke` for ribbons (max 1024 guides × 8
     segments); `mesh.tessellate` + `sculpt.stroke`/`sculpt.mask` for organic
     shaping (fixed topology). To flatten a resting face on blobby parts,
     select the contact faces with `select.faces` `by: "index"`, run several
     `sculpt.stroke` `brush: "flatten"` passes (radius about 0.4 m, strength
     0.85), then `brush: "smooth"` passes; a selection limits the brush and
     the topology stays fixed.
3. **Selection.** Commands act on the current selection. Use `select.all`
   (`vert`, `edge`, `face`, `object`), `select.faces` (`by: "normal"` with
   `axis: "+X".."-Z"`, `tolerance_deg` 0–90 default 10; or `by: "index"` with
   `indices`; `extend: true` adds), and grow/shrink/invert/linked/loop/ring.
   After appending primitives, select one part's faces with `by: "index"`, not
   `by: "normal"`, so other parts with the same facing stay still.
   `mesh.draw` takes world points on one plane for `rect` (two opposite
   corners), `circle` (centre + rim point), `arc` (centre + start + end) and
   `bezier` (exactly four points: start, two handles and end):
   `plane_origin`/`plane_normal` define the plane; `line`/`polyline` take a
   path across faces (a two-point `line` needs `close: false`, and
   `plane_normal` must be non-zero); `segments` sets circle sides, arc steps
   or Bezier steps (3–64, default 8; a Bezier curve becomes that many straight
   mesh edges, so there are no live handles); `close` joins line/polyline ends
   and adds one straight closing edge to a Bezier region. A closed shape leaves
   the new faces inside it selected; an open line/arc/Bezier leaves the new cut
   faces
   selected. `surface.curve.add` stores a cubic Bezier curve on one face as
   `face` plus four face-local `[u, v]` control points (start, two handles,
   end) without changing mesh topology; each curve carries its own `color`
   (`#rrggbb`, default `#ff3746`) and `width` (0..=1024 px, default 4 px).
   `surface.curve.add` accepts optional `color` and `width`,
   `surface.curve.set_style` changes one curve by `id`, and
   `surface.curve.remove` removes one by `id`. `surface.curve.set_key` keys
   one document-wide style for every curve at a time: optional `visible`,
   `opacity` 0..=1, `color` `#rrggbb` and `width` 0..=1024 px;
   `surface.curve.remove_key` removes the nearest key within 0.05 s,
   `surface.curve.move_key` retimes that nearest key to a new time (replacing
   a key already at the target time), and `surface.curve.clear_keys` clears
   them. With no style keys, each curve
   draws in its own colour and width; style keys override colour and width
   for every curve. Opacity, colour and width interpolate between keys while
   visibility holds stepwise; keys save in `surface_curve_animation`, and
   Animate mode and `simp shot` sample them per time. `surface.curve.bake` splits every face along its surface curves into
   sampled straight mesh edges, clears the curves and their style keys, and leaves the faces made
   by the last split selected; open curves that end inside their face get one
   straight edge from each end to the nearest border point, and undo restores
   the old mesh and the curves. The face-local origin is the face centroid,
   `u` runs along the face's first edge and `v` is the face normal cross `u`;
   the sampled curve
   must stay inside that face. Curves save in the optional `surface_curves`
   field and keep their ids. While any surface curve exists,
   `mesh.push_pull` and `mesh.bevel` fail and ask to bake the curves first,
   and run again after baking; other in-place edits that change face or
   vertex counts or invalidate a curve also refuse, while
   `mesh.append_primitive` and `mesh.generate` append new faces and keep
   existing curves. In the app, Draw > Bezier stores a surface curve on the
   clicked face (no split), Select picks a front-facing curve and Delete
   removes it, and the Model shelf shows a Bake curves button while curves
   exist. Picking a curve also shows width and colour controls in the Model
   shelf for that curve's own style (`surface.curve.set_style`, one undo step
   per width drag or colour picker session), and the picked curve previews
   its own colour and width with white endpoint handles in Model mode. In
   Animate mode, with no style keys, the viewport previews each
   curve's own colour and width; the shelf has curve visible, opacity, colour
   and width fields plus Set Curve Key, Remove Curve Key and Clear Curve Keys
   for the shared style track; editing a field previews the document-wide
   style and pauses playback. Surface curve style keys draw as violet dots on
   the bottom row of the Animate timeline (hidden keys draw as hollow rings);
   click a dot to jump to its key time and drag it to retime with snapping.
   `mesh.extrude` pulls selected faces along their area-weighted
   region normal: positive out, negative in, non-zero distance (zero leaves
   zero-area side faces); the moved top faces stay selected. Bevel and loop
   cut need edge selection: after a face extrusion, run `select.all` with
   `mode: "edge"` before `mesh.bevel`. `mesh.push_pull` moves only the
   selected faces and adds a ring around them whose walls lie coplanar with
   the neighbouring sides, so a box pushed on one axis leaves extra coplanar
   faces: push every coplanar face with `select.faces` `by: "normal"` (it
   scans the whole mesh), or push each axis while that box is the only
   geometry, and use `by: "index"` for a one-face cap such as a cylinder end. `mesh.transform` `scale` is one
   uniform float; `pivot: "selection"` rotates and scales about the average
   of the selected vertex positions, not the bounds centre (`pivot: "origin"`
   uses the world origin).
4. **Script.** Write `{"version": 1, "commands": [...]}` with flat params
   (`{"id": "mesh.extrude", "distance": 0.2}`) copied from `TOOLS.json`. Keep
   the script next to the model: the script is the recipe. Metres, +Y up,
   +Z front, degrees. `paint.unwrap` before any paint command. `simp run
   script.json --doc model.simp` loads an existing `model.simp` before it
   runs, so a rerun adds to the old model: delete the output or use a new path
   to rebuild from scratch.
5. **Run and check.** `simp run script.json --doc model.simp --json` must exit
   0 with `"ok": true`; a refused command exits 1 and leaves the document
   unchanged. `simp check model.simp --json` must exit 0 with `"ok": true`.
   Closed static meshes need zero `boundary_edges`, `non_manifold_edges`,
   `flipped_edges`, `non_planar_faces`, `inside_out_components`,
   `zero_volume_components`, `loose_verts`, `zero_area_triangles`. Boundary
   edges and n-gons are reported counts, not problems (open cloth is valid),
   while non-manifold and flipped edges fail the check; `ok: true` therefore
   does not prove a closed shell, so read `boundary_edges` and
   `non_manifold_edges` and require 0 for closed static meshes. `simp check`
   also does not test self-intersection, interpenetration or clearance
   between parts, or between posed limbs, held objects and other geometry:
   check those in the builder when parts are thin, layered or posed (see
   "Advanced patterns" below). Paint needs `paint_uv_problems` 0;
   rigs need 0 unweighted verts, 0 bad weight sums, 0 rig problems. Quote exact
   JSON values. `simp check --json` also gives `bounds_min`, `bounds_max` and
   `dimensions` (`[x, y, z]` metres, mesh only; `null` if the mesh is empty),
   so check ground contact, centring and size before export. Welding:
   `mesh.merge_by_distance` closes open seams (e.g.
   0.001 m); if a weld would make an edge belong to >2 faces it is refused, so
   `select.faces` by `index` + `mesh.delete` the duplicate sheet first.
   Other mesh ops: extrude, inset, auto-mesh, bevel, loop cut, draw, split face,
   push/pull, cut, slice, mirror, merge by distance, transform; shade with
   `smooth.shade`, `smooth.edge`, `smooth.taubin`. `mesh.auto_mesh` merges the
   selected pieces into one shape across gaps up to `bridge_distance` metres
   (default 0.25) with optional Taubin joint smoothing and a `quads` or `tris`
   poly preference; in the app, select two or more objects and right-click the
   selection to open its live preview dialog.
6. **Look at it.** `simp shot model.simp --view iso --out /tmp/preview.png`
   writes 1280×800; read the PNG. Check silhouette, real proportions, readable
   parts, missing or black faces from at least two views (`iso`, `front`,
   `back`, `left`, `right`, `top`, `bottom`). `left` looks from −X at the −X
   side (the camera looks along +X), `right` from +X at the +X side, `front`
   looks along −Z at the +Z face and `back` along +Z at the −Z face; the
   names use world axes, not the creature's own sides. Fix and repeat; 3
   iterations is normal, >5 means the part list or budget was wrong. If you
   cannot view the image, say so; do not claim it looks right.
7. **Paint detail.** `paint.unwrap` (256 quick, 1024 default, 2048 max) gives
   `base`, `roughness`, `metalness`, `height`, `occlusion` and `emissive`,
   3 layers each (blend/opacity via `paint.set`). Pixel mode is the default:
   `paint.fill`, `paint.stroke` (UV dabs, radius 0.001–0.5; use 0.008–0.03
   for lines), `paint.clear`, `paint.mirror`. Pixel dabs are many and
   per-texel (rocket-snail v1 used 64,807 `paint.stroke` dabs). For crisp
   flat paint, use Vector mode: `paint.unwrap` with `mode: "vector"`, or
   `paint.mode` on empty unwrapped paint. `paint.fill`, `paint.stroke` and
   `paint.mirror` are Pixel-only and fail in Vector mode; Vector uses
   `paint.shape.add` (a batch of `circle`, `ellipse`, `rect` or `polygon`
   shapes), `paint.shape.update`, `paint.shape.remove` and `paint.shape.pick`
   (rocket-snail v2: 4,388 shapes in 21 `paint.shape.add` calls). Base and
   Emissive use `color`; the other channels use scalar
   `value` (occlusion 1 is open, 0 is dark). Height bakes to normal at slope
   8.0. xatlas splits each part into several small charts: `paint.fill` with
   `uv` floods one whole chart (give a point well inside a face), while
   `paint.stroke` dabs are not clipped to one chart and paint any covered
   texel within `radius`; the saved `doc.json` lists the mapping in
   `paint.uv.faces` and `paint.uv.corner_verts`. Put engraving, wear, grain
   and panel lines in paint (recipe 06 keeps a 12-triangle cube); add
   geometry only where silhouette or shading needs it. When a pattern must
   stay whole across a curved or moving part, use the wrap-chart patterns
   under "Advanced patterns" below. Layered shading: bevel edges
   (`mesh.bevel`, width 0.01–0.05, 1–3 segments, profile 0.25–0.5) and shade
   with `smooth.shade` 30–50°.
8. **Rig and hair (optional).** Rig: `rig.auto_bone` (builds and weights),
   `rig.distance_weights` (`power` 1–8, default 4), `rig.weight_paint`,
   `rig.add_bone`/`edit_bone`/`remove_bone`, `rig.pose`/`reset_pose`,
   `rig.set_key`/`remove_key`/`move_key`/`clear_path`, `anim.add_preset`
   (`idle`, `walk`, `run`, `talk`, `wave`), `rig.evaluate`. A whole-object
   `mesh.transform` moves the rig. Edits that keep the vertex count (moves,
   sculpting) keep the rig, pose and paths; the pose is applied to the edited
   rest shape. Edits that change the vertex count, such as push/pull, clear
   them. Adding geometry with `mesh.generate` or `mesh.append_primitive` is
   the exception: it extends the weights to the new vertices on the root bone
   and keeps the rig, pose and paths. Rig the mesh after topology is final,
   or run `rig.auto_bone` again after a topology change. `rig.set_key` and
   `rig.pose` take an optional `scale` (one positive number or `[x, y, z]`);
   keyed scales interpolate linearly and grow or shrink skinned parts around
   the bone head. Part visibility: `part.set_key` (`part` optional: defaults to
   the selected connected parts; `time` 0–600 s; `visible` true/false),
   `part.remove_key`, `part.clear`. Parts are edge-connected mesh islands
   numbered from 0 in face order; keys hold stepwise and parts are visible
   before their first key. Visibility hides mesh faces only; hair guides stay
   visible (animate them with hair keys). Camera:
   `camera.set_key` (target, distance, yaw, pitch in radians; 0–600 s),
   `camera.remove_key`, `camera.clear`. `simp shot file.simp --time T --view
   iso --out frame.png` poses bones and samples hair keys, part visibility
   and camera keys at T; camera keys replace `--view` framing so frames do
   not auto-zoom. **Keep limbs and held objects out of other geometry.**
   Unless the brief specifies that contact or penetration, keep arms, hands,
   legs, feet, hair and held objects (weapons, tools, props) from entering
   the space of other geometry in every pose and clip frame. An intended
   grip, foot contact or seat may touch or sink slightly and stay hidden
   inside the contact; every other surface stays outside with a visible
   gap. A held object moves with the hand bone (or its own prop bone
   parented to the hand), so an arm key carries the whole prop. Test the
   posed frames in the builder and render some with `simp shot ... --time T`
   (see "Check hidden geometry, then compare versions" below); `simp check`
   does not test poses or clips. When a frame clips, lower or turn the arm,
   rotate the prop outward on its bone, or shorten the motion. Render a clip
   natively
   with `simp shot file.simp --fps 24 --duration 2 --out clip.apng` (lossless
   APNG), `--out clip.avi` (MJPEG AVI) or a new/empty folder path for PNG
   frames (`frame_000000.png` ...); no temporary `.simp` frames or ffmpeg
   are needed. Hair: `hair.set`
   (count, length, width, segments 2–8, curl, seed, colour, roughness, model
   strands/patches/fur/leaves/feathers, stiffness), `hair.grow` (selected faces or
   all), `hair.stroke` (comb, clump, trim with dabs), `hair.clear` (clears
   guides and hair transform keys); roots stay fixed and `hair_triangles =
   2 × segments` per guide. Hair keys: `hair.set_key` (time, optional
   translate metres, rotate Euler XYZ degrees, scale one positive number or
   `[x, y, z]`), `hair.remove_key`, `hair.move_key`, `hair.clear_keys`.
   Keys
   act about every guide root: rotation and scale keep roots fixed, scale
   shrinks or grows each ribbon from its root (width and curl scale with the
   geometric mean of the scale axes), and translation moves roots. Keyed hair
   saves in `hair_animation` and shows in Animate (shelf Set Hair Key / Remove
   Hair Key / Clear Hair Keys; green timeline dots drag to retime), `simp shot
   --time` and animation frames; scaling leaves from 0.0001 to 1 grows foliage
   from branch ends.
9. **Export or deliver.**
   - **GLB for Bevy:** `io.export` `format: "glb"` writes binary glTF 2.0,
     +Y up, metres, mesh plus hair ribbons, paint as `TEXCOORD_0`/`TANGENT`
     with embedded base colour and normal PNGs. Painted occlusion adds ORM
     (R occlusion, G roughness, B metalness) and `occlusionTexture`; painted
     emissive adds an sRGB emissive PNG and `emissiveTexture`. Set
     tessellation preview to 0 before exporting painted models. OBJ
     (`format: "obj"`) writes `.obj` + `.mtl` + texture files, with `map_Ke`
     and `<stem>_emissive.png` for painted emissive; OBJ has no occlusion map.
     Rigid/skinned GLB skin/clip export is not built yet; keep rigged work as
     `.simp`.
   - **Vector paint choice:** The Export dialog offers Baked UVs (default:
     GLB, OBJ and card with fixed PNG texture maps) and Keep Poly Shapes
     (Vector UVs folder with editable SVG polygon shapes and `vector.json`).
     Keep Poly Shapes needs unwrapped Vector paint, disables Export GLB/OBJ/card
     with hints, and enables Export Vector UVs; Baked UVs restores the three
     model buttons and disables Export Vector UVs. Scripts choose `io.export`
     for Baked UVs or `io.export_vector_uvs` for Keep Poly Shapes.
   - **Loss warning:** GLB, OBJ and card exports run a shared preflight first.
     Card exports lose mesh geometry, active paint detail (they keep the flat
     mesh colour and hair), hair guides, rig, pose and animation. OBJ loses a
     painted occlusion channel. GLB/OBJ/card lose rig, a non-rest pose and
     animation clips. Scripts and CLI need `confirm_loss: true` to accept the
     listed loss and write once; without it the export fails, lists every lost
     item and writes nothing. `simp cmd --json <id>` returns `{ok, command,
     report}`; `simp run file.json --json` adds `reports` with 1-based index,
     id and report. The GUI shows the same list after the destination pick:
     Cancel is the default (Escape/backdrop cancel), Export anyway writes.
   - **Imposter card:** `io.export_impostor` (defaults `views: "8x4"`,
     `cell: 256`, `coverage: "hemi"`, `shader: "bevy"`; alias `"wesl"`) writes
     `albedo.png`, `normal_depth.png`, `impostor.json`, `impostor.wgsl`,
     `impostor.wesl`, `README.md`, `bevy_impostor/`. `coverage: "full"` keeps
     the row count and spans -90°..+90°. Verify with
     `simp check model.simp --card --json`: 16 directions, mean diff under
     4/255, under 1.5% of pixels above 32/255, all cells covered, alpha and
     normal agree, JSON sizes match PNGs, exported folder and shaders verify,
     parallax inside clamp. One static pose only; no correct shadow; shallow
     parallax only. Card export dialog button does the same preflight, asks
     before writing when items are lost, and runs the same bake and check.
   - **Deliver:** script JSON (or the builder script and its seed files for a
     script-built package), `.simp`, check JSON, a preview PNG you viewed,
     and a GLB or card folder when asked. Report triangles vs budget, part
     count, `dimensions`, `poly` choice, check values and any deviation.

## Advanced patterns: script-built models, wrap charts and thin shells

These patterns came out of four versions of a rocket-snail model (command
recipes, Vector paint, wrapped body, foot frill). Use them when the command
registry alone cannot reach the result.

### Script-built `.simp` packages

- Unpainted documents save as JSON. Painted Vector documents are a ZIP with
  `doc.json`, `meta.json`, `vector.json` and `preview.png`, and no `tex/`
  entries. `doc.json` holds `positions`, `faces`, `paint.uv.faces` (one UV per
  face corner, same order as `faces`) and `paint.uv.corner_verts`;
  `vector.json` holds `version: 1`, `next_shape_id` and 18 layers
  `{channel, layer, shapes}`.
- `paint.uv.corner_verts` holds one list per face: the vertex ids of that
  face's corners, parallel to `paint.uv.faces`; rebuild it with any edit
  that changes the corner list, such as turning seed quads into triangles
  (the leafwing builder sets `"corner_verts": faces`). `faces` may hold
  triangles or quads, and only faces with more than 4 corners count as
  n-gons in `simp check`; triangulate in the builder when easy planarity is
  required.
- `paint.shape.add` adds a batch of shapes per call; a command recipe can
  carry thousands of Vector shapes in a few batches (4,388 shapes in 21
  calls for rocket-snail v2). Prefer commands when they can make the mesh and
  UVs. For a mesh, UV layout or shape count the registry cannot express, write
  `doc.json` and `vector.json` from a deterministic script kept beside the
  model, then run `simp check --json` and `simp shot`. A builder can read the
  previous version's `.simp` and append or replace parts, so earlier versions
  stay untouched.
- A script-written Vector package must pass the same load checks as a saved
  one. `doc.json` needs top-level `paint_mode: "vector"` and paint metadata
  for 6 channels; `meta.json` needs `paint_mode: "vector"`, `vector_version:
  1`, `channels: 6`, `layers: 18` and the same resolution as `doc.json`; there
  must be no `tex/` entries or texture fields. Safe recipe: save an unwrapped
  Vector file first (`paint.unwrap` `mode: "vector"`), then edit its
  `doc.json`, `vector.json` and `preview.png` and keep `meta.json`.
- Draw a schematic atlas map of the Vector layers (filled polygons and
  ellipses, 512 px) from the builder for inspection and keep it beside the
  model. The package `preview.png` is the 256 px Base-channel preview of the
  paint, not a 3D render of the model; a builder may write its own 256×256
  PNG there, such as that schematic atlas map.

### One mesh wrap for one continuous texture

- Overlapping primitives are fine for block-out, but xatlas splits every part
  into small charts, and each primitive has its own seam and intersection.
  Spots or stripes painted across them get cut. When a pattern must stay whole
  on a moving part, replace the overlapped primitives with one closed mesh on
  one chart.
- Sample that mesh from the smooth union of the primitive spheres (quadratic
  smooth-min, k about 0.1–0.15 m on a 1 m part) and cut the flat base with
  smooth-max (k about 0.05 m). A 24-segment × 32-ring grid with 2 poles gives
  770 verts and 1,536 tris for a 2.36 m body.
- Map the part to one rectangular cylindrical chart: U around the part from a
  seam on the underside, V from tail pole to head pole. Set chart height =
  width × length / mean perimeter for near-uniform texel density (0.60 ×
  0.511 UV for a 2.36 m body on a 1024 px atlas).
- On a curved or twisting path, do not assume a straight cylinder. Carry an
  explicit guide frame at every station (a ventral reference point and
  tangent, or two-segment guide vectors) so the U seam stays on the belly
  through bends and the V axis does not twist. On a loop, let the guide wrap
  the seam to the outer side.
- For a giant eye, use a radial chart centred on the pupil, set the iris
  circle radius from the chart radius and iris half-angle (leafwing: 34°
  half-angle with 0.497 UV chart radius), aim the gaze slightly toward a
  side view where the iris should show (9° to −X), and verify that render.
- Paint in wrap UV: one rectangle for the base colour, then analytic bands
  and spots on top. Size spots in the surface metric (metres radius, local
  dz/ds and dθ/ds), use 32-gons, and assert each spot stays 0.002 UV units
  (2 texels at 1024 px) inside the chart, away from the seam, poles and belly
  cut. The spots then read as round, whole shapes from every view.
- A colour cut at a 3D height y (a belly line) is a curve in wrap UV, not a
  straight edge. Solve the crossing per angle with about 400 samples along z
  plus bisection; coarse sampling leaves a visible sawtooth staircase. Stop
  the band at the first and last quad ring: the pole caps use fan UVs, so
  clip their pale part per face in UV space against the y plane.
- To keep existing parts, find their charts (faces joined across shared mesh
  edges that share both corner UVs), pack new charts into free atlas space
  with a 0.008 gap at unchanged scale, and move every old Vector shape with
  its owning chart (find the chart from the shape's centre point; polygon
  points and ellipse centres take a uniform scale and translate, ellipse
  radii scale too).

### Vector shapes, edges and limits

- Vector shapes are resolution-independent and rasterised with 4×4
  subsamples per texel. In each layer the last shape is on top. Solid shapes
  that share an edge join cleanly when the same shape wins every subsample:
  cover each chart edge to edge from the bottom with a rectangle and layer
  patches on top.
- Polygon limits: 3–64 points, simple contour, area above 1e-9 UV², no
  repeated points; every point and the shape bounds stay inside the 0..1 UV
  square. Keep area at least 1e-7 UV² (about 0.1 texel² at 1024 px): f32
  rounding makes small slivers unstable. There are no holes, clip paths or
  strokes. Clip overlap polygons yourself with Sutherland–Hodgman against each
  half-plane in UV space, carrying any scalar field value along the clipped
  edge; never derive clip points through a 3D map, which left 1–2 texel
  cracks.
- Shape input JSON has `kind`, geometry, `fill` and optional `opacity`
  (0..=1, default 1.0); it has no `id` (update takes `id` beside `shape`).
  Geometry: `circle` (`center`, `radius`), `ellipse` (`center`, `radii`,
  `rotation` radians), `rect` (`center`, `half_size`, `rotation` radians),
  `polygon` (`points` of 3–64 `[u, v]` pairs). Rotations stay in -π..π.
  `fill` is `{type: "solid", color}` for base/emissive or `{type: "solid",
  value}` for scalar channels; gradients are `{type: "linear", from, to,
  stops}` or `{type: "radial", center, radius, stops}` with 2–8 stops
  `{at, color|value}` in 0..=1, first at 0, last at 1 and increasing.
  Unknown fields are refused.
- Shape ids must be unique across the document and below `next_shape_id`.
  Limits: 4,096 shapes per layer, 16,384 per document.
- Scalar channels: one rectangle over a dedicated chart gives the whole part
  one roughness or metalness value. When a scalar layer must cover many
  existing small charts, add one shape per face or chart (1,576 shapes in
  rocket-snail v2; 857 after the body became one chart rectangle) and stay
  under 4,096.

### Painted faces that change expression

When a creature has one painted face on a body mesh, do not add separate eye,
brow or expression parts or paint-layer swaps to show happy and angry moods.
Deform the host surface with a few non-geometry face-control bones instead:

- Paint the neutral face once as Vector shapes on the host mesh front faces:
  eye sockets, sclera, pupils, glints, brows. Keep the UVs fixed so the paint
  moves with the surface when the body deforms.
- Add one leaf bone per painted feature under the body bone, with its head at
  the feature centre on the surface (Blurbie: `face_eye_l/r` and
  `face_brow_l/r`, 4 bones, no geometry, parent `body`).
- Weight only the host mesh to these bones. Use a compact radial falloff per
  feature: full weight inside an inner radius, smoothstep to 0 at an outer
  radius, remainder on the body bone. Blend at most 4 influences, normalize,
  and keep the outer radius clear of host seams (Blurbie eye falloff
  0.060..0.250 m, brow 0.020..0.110 m; horn-socket seam counts unchanged).
- Raise the host surface resolution until a squashed feature curves smoothly
  (Blurbie body 64 × 32 cells, 2050 verts, up from 44 × 24). Weight only the
  host mesh, never a separate overlay or detached attachment.
- Key the feature bones in the clips: rest is neutral; scale Y around the eye
  head squashes the painted eye into a slit (Blurbie happy 0.32, angry 0.52),
  slight X widen and Y shift curve the happy eye up, and brow Y shift lifts it
  while opposite Z rotations (Blurbie ±24 degrees) tilt the angry brows inward.
  The same rig keys drive `simp shot --time`, clip frames and runtime players.
- A painted warp cannot redraw the face (for example, open round eyes into
  dark closed arcs): it can squash, stretch, curve and tilt one drawing, and
  pupils and glints compress with the eye. Design the neutral paint so the
  squashed and narrowed shapes still read, and state this limit in the README.
- Check expressions as rig data and as renders. Add checkpoints for eye scale
  and brow tilt per clip frame (Blurbie: neutral eye scale Y above 0.95, happy
  at most 0.40, angry at most 0.65 with brow quaternion Z at least 0.14), keep
  an honest edge-stretch cap, and check seam growth and new collisions over all
  samples (Blurbie happy squash 0.68 gives 1.871x max stretch, under 1.9x).
  Render front and three-quarter closeups of each expression; if a forehead
  crease or dent shows, widen the outer falloff or lower the amplitude.

### Thin closed shells: frills, skirts, fins, collars

- Build a frill as a closed thin shell: outer skin off the part, inner skin
  offset inward by the thickness, hem rim, and a root rim buried in the part
  (root ring inset about 0.03 m). Share rim vertices so the shell has 0
  boundary and 0 non-manifold edges.
- Build a thin-shell bowl (lower beak, scoop) with visible inner skin: model
  outer and inner skins with a rolled or toothed rim, paint both skins
  separately, and run the self-intersection test on the complete closed shell.
- When the root is exposed, take the root ring from the part's signed-distance
  slice at root height (rays from an interior point to the surface, then
  inset along the normal), not from the tessellated mesh, so it follows the
  smooth shape. When the root rim is buried inside another part, such as a
  collar in a neck, a simple fitted ring inset inside that part is enough.
- Keep the thickness below the local radius of curvature of the hem. An
  inward offset folds through itself at concave points: a 24-lobe hem with
  0.17 m reach crossed itself at 2.2 cm thickness (28 triangle pairs) and was
  clean at 1.8 cm. Assert 0 self-intersections in the builder with a
  triangle–triangle test; `simp check` does not test this.
- Ruffle shape: scallop wave (0.5 + 0.5 cos(nφ))^p with p about 0.75 gives
  wide round lobes and narrow valleys. Tie reach and hem height to the same
  wave so lobes flare and lift together. Tuned result on the rocket-snail
  frill: 24 lobes, 168 segments × 7 rows. Keep the hem above the sole plane
  and check clearance to other parts with a vertex–triangle distance (0.09 m
  on the rocket-snail frill).
- Give the shell its own rectangular chart in free atlas space (search with
  the 0.008 gap; shrink the chart width in 0.01 steps, keeping its aspect, if
  no slot fits) with one base rectangle and one scalar rectangle; no
  per-face shapes are needed.

### Check hidden geometry, then compare versions

- `simp check` does not test self-intersection, interpenetration or clearance
  between parts; add builder checks (triangle–triangle crossings,
  vertex–triangle distance) and assert the expected values. No intersection
  helpers ship with SIMP; put compact copies in the builder script.
- Posed and animated frames need the same test. Evaluate the skinned mesh at
  every frame (or a dense sample plus every key extreme) and test held
  objects and limbs against the body and scene: assert 0 triangle–triangle
  crossings and a gap on visible surfaces. A held prop moves with the hand
  and its own bone, so an arm key swings its full length, and interpolation
  between two clean keys can still sweep it through geometry. Fix the arm or
  hand angle, the prop-bone rotation, the grip or the motion range, then
  render the frames with `simp shot ... --time T` and look at them. The
  Cthulhu laugh clip failed this rule: the trident passes through the
  character's own head.
- Parts meant to embed or nearly touch (wing roots, an eyelid on an eye,
  finger roots in a palm, a mouth-corner blob) do not need positive clearance.
  Assert the intended overlap or containment, measure clearance only on
  visible surfaces, and check finger pairs by tip gap. Keep a mouth-corner
  blob small, inside the lips and cheeks, and paint the visible gape dark.
- Print the builder's own measurements (verts, tris, bounds, minimum triangle
  area, crossing count) and compare them with `simp check --json` before
  rendering. For a new version that must not disturb old parts, assert that
  the `positions[:N]` and `faces[:M]` prefixes match the old file.
- Keep every older model file. Compare versions with the same view list
  (iso, front, back, left or right, top, bottom) and pair renders side by
  side with a divider. Raw shots leave empty grid around the model; crop
  each render to its non-background mask and pad by the same rule (square,
  about 12% margin) so both sides fill the frame at the same scale.
- For a detail added late, add a before/after sheet from three views (iso,
  left, bottom) and one close-up crop. View every composite you deliver.

## Style rules

- **Silhouette > surface.** Spend triangles where the outline changes; flat
  regions stay single quads. Do not subdivide to fake roundness a bevel or
  16–32 side primitive can give.
- **Low/high is a parameter, not a rebuild.** Pick `poly: "low"` for game
  meshes and `poly: "high"` for close-ups, sculpt bases or bakes; do not sneak
  high poly into a low-poly brief.
- **Explicit shading.** Hard edges stay faceted; soft curves come from bevels
  and `smooth.shade` angle. Keep quads where engine tools expect quads.
- **Real scale and grounding.** 1 unit = 1 m, models sit on y = 0, centred
  unless the brief says otherwise; check `bounds_min`, `bounds_max` and
  `dimensions` from `simp check --json` before export.
- **Coherent materials, closed shells.** Use paint channels for wood, metal,
  stone and wear; avoid coplanar overlapping faces (sink/raise parts ≥ 2 mm).
  Static game props should have zero boundary and non-manifold edges.
- **Break mirror symmetry where a side view must show two tips.** A mirror
  pair of appendages (leaves, horns, claws, fins) projects to one silhouette
  from an exact orthographic side view. When the sketch shows two separate
  tips, give the left and right parts a slightly different tilt or sweep (a
  few degrees; keep both plausible from front and top) and check every view.
- **Determinism and honesty.** Same script/seed/size/poly gives the same
  model; keep seeds in the script. Never claim a command or render you did not
  run/view. Only use commands in `TOOLS.json`; backlog items (booleans, torus,
  UV sphere, follow-me sweep, manual UV editor, modifier stack, animation-aware
  cards, skinned GLB) are not available.

## Recipes (tested in CI)

`01-block-out-a-chair` (cube, select.faces, draw+extrude backrest, bevel) ·
`02-smooth-a-hard-edge` (bevel + shade angle) · `03-paint-wood-in-4-strokes`
(unwrap, layers, strokes, roughness) · `04-export-for-bevy` (painted GLB) ·
`05-fix-non-manifold` (separate cut seam 8 boundary edges → weld 0; honest
open-seam case) · `06-fine-detail-without-polygons` (height/base paint detail
on 12 tris) · `07-export-an-imposter-card` (mushroom card folder) ·
`08-draw-and-pull-a-window` (draw rect, push/pull recess, inset frame) ·
`09-rig-and-walk` (high-poly biped, auto bone, weights, walk preset evaluate;
saves rigged `.simp`, no skinned GLB) · `10-grow-and-comb-hair` (seeded hair,
comb, fixed roots). Read each `.md` in `references/RECIPES/` for the script
and expected numbers (run them from the folder that holds the recipe with
`simp` on PATH).

## Do not

- Do not guess command ids, params or defaults; read `TOOLS.json`.
- Do not call missing roadmap tools or commands that are not in `TOOLS.json`.
- Do not skip checks because MCP or a script "succeeded"; MCP is deprecated
  and calls the same registry and checks.
- Do not decimate a dense mesh and call it low-poly; use `poly: "low"` or
  rebuild from primitives.
- Do not add polygons for detail paint can carry, or export painted models
  with a baked tessellation preview.
- Do not accept one flattering view, and do not omit the script from delivery.
- Do not write `.simp` packages by hand when commands can do the job, and do
  not treat `ok: true` as proof of a closed shell or of no self-intersection.
- Do not let a limb, hair or held object enter the space of other geometry in
  a model, pose or clip unless the brief specifies that contact or
  penetration; test posed frames, not only the rest mesh.
- Do not paint a pattern across overlapping primitives when it must read as
  one whole texture; use one mesh and one chart.
- Do not add separate eye or brow parts, or swap expression paint layers, to
  show moods on a painted face; use face-control bones with smooth host
  weights and key them in the clips (see "Painted faces that change
  expression" above).
