# What a good result means, with numbers

Every claim about a model must come from a command you ran. This page lists the
numbers behind "clean", "low-poly", "painted", "rigged" and "matches". Use
`--json` output and quote exact values; do not describe a render you did not
look at.

## 1. `simp check` must pass (exit code 0, `"ok": true`)

`simp check model.simp --json` exits 1 on any failure. A closed, game-ready
static mesh must have:

| Field | Good | Meaning |
| --- | --- | --- |
| `ok` | `true` | no problem in `problems` |
| `boundary_edges` | `0` | closed mesh; open cloth and planes report > 0 and are valid only when intended |
| `non_manifold_edges` | `0` | no edge shared by more than two faces |
| `flipped_edges` | `0` | neighbouring faces have consistent winding |
| `non_planar_faces` | `0` | each face is within 2% of its widest corner pair, minimum 1e-5 m |
| `inside_out_components` | `0` | closed shells face outward |
| `zero_volume_components` | `0` | every closed shell has volume |
| `loose_verts` | `0` | no vertex outside a face |
| `zero_area_triangles` | `0` | no triangle at or below 1e-12 m² |
| `ngons` | reported | n-gons are valid; keep quads and triangles where a game engine needs them |

Open meshes and n-gons are counts, not automatic failures; non-manifold and
flipped edges are problems and fail the check. `ok: true` therefore does not
prove a closed shell: read `boundary_edges` and `non_manifold_edges` and
require 0 for a closed static mesh. `mesh.check` audit of finiteness of
positions and normals is part of the same report. An empty document fails.

- Not checked by `simp check`: self-intersection of a shell, interpenetration
  and clearance between parts. Test these in the build script or a geometry
  test when parts are thin, layered or close: assert 0 self-intersections
  (triangle–triangle crossings) and measure clearance (vertex–triangle
  distance). A closed thin shell (frill, skirt, fin, collar) with 0 boundary
  edges can still fold through itself when its thickness exceeds the local
  radius of curvature of its hem.
- Not checked by `simp check`: posed and animated frames. Keep limbs, hair
  and held objects (weapons, tools, props) from entering the space of other
  geometry in every frame unless the brief specifies that contact or
  penetration; an intended grip, foot contact or seat may touch or overlap
  slightly and stay hidden inside the contact. Evaluate the deformed mesh at
  every frame (or a dense sample plus every key extreme), test limb and
  held-object triangles against the body and scene (triangle–triangle
  crossings, vertex–triangle clearance), and fix the arm, hand, prop-bone or
  motion range until crossings are 0 and visible surfaces keep a gap.
- Planarity limit: 0.02 × face width, never tighter than 0.00001 m. Sculpted
  faces can exceed it; that is a real check failure, not a warning.
- After `mesh.generate`, `boundary_edges`, `non_manifold_edges`, `flipped_edges`,
  `non_planar_faces`, `inside_out_components`, `zero_volume_components`,
  `loose_verts` and `zero_area_triangles` must all be 0.
- After `paint.unwrap`: `paint_resolution` is 64..=2048, `paint_uv_problems` is
  0, and `paint_uv_faces` equals the mesh face count.
- After a rig: `rig_unweighted_vertices` is 0, `rig_bad_weight_sums` is 0,
  `rig_problems` is 0, and every vertex has 1–4 influences that sum to 1
  within 0.0001.
- Hair adds triangles but not mesh topology: `total_triangles` =
  `mesh_triangles + hair_triangles`; `hair_triangles = 2 × segments` per guide.

## 2. Triangle budgets

- Design guideline (PLAN D9; not enforced by `simp check` and not yet shown
  in the UI): editor target **30,000 triangles** per object, hard cap
  **100,000**.
- Low-poly prop / kit module: **under 2,000 triangles**. Hero prop or weapon:
  **800–1,500**. Character or vehicle: **under 4,000**. These are review
  budgets, not check failures.
- Procedural generator `poly: "low"` (default): every kind stays **under 4,000
  triangles** and deterministic for `(kind, seed, size, poly)`. Typical
  low-poly kinds are 100–1,000 triangles.
- Procedural generator `poly: "high"`: every kind stays **under 8,000
  triangles** (tests enforce this), is denser than low with the same seed and
  size, and still passes `simp check`. Typical high-poly kinds are roughly
  1.5–3× low.
- Primitive `poly: "high"` versus `low`: plane 1 → 16 quads (4×4 grid),
  cylinder/cone 16 → 32 sides, icosphere 80 → 320 triangles, quadsphere
  2 → 3 subdivisions; cube stays 6 quads / 12 triangles.
- When a model is over budget, remove a bevel segment, lower generator `poly`,
  or move detail into paint. Do not decimate as a first move.

## 3. Scale, units and orientation

- Units are metres (m), angles are degrees. +Y is up, +X right, +Z front.
- `simp check --json` reports the mesh bounds in metres as `bounds_min` and
  `bounds_max` (`[x, y, z]`), plus `dimensions` = `bounds_max - bounds_min`.
  Hair is not counted; all three are `null` for an empty mesh. Use these to
  check ground contact, centring, height and footprint before export.
- Models sit on the ground: lowest point y = 0 (±1e-4 m for generators), base
  centred at the origin unless the brief says otherwise.
- Real sizes: chair seat ~0.45 m high, door 2.0–2.2 m, mug 0.08–0.1 m, tree
  2–6 m. Set them from the brief before adding detail.
- `mesh.transform` uses one scalar `scale` > 0, plus per-axis `translate`
  (metres) and `rotate` (degrees). Rename the part list if a floor is uneven.

## 4. Paint checks

- `paint.unwrap` resolution: default 1024 px; 256 px for tests and quick
  props; maximum 2048 px. The atlas has 6 channels (`base`, `roughness`,
  `metalness`, `height`, `occlusion`, `emissive`), 3 layers each (`Base`,
  `Detail`, `Accent` defaults). Base and Emissive take a `color`; the other
  channels take a `value` (occlusion 0..=1, 1 is open). Older 4-channel files
  still load.
- After painting, `paint_resolution` > 0, `paint_layers` ≥ 1 (each painted
  layer counts), `paint_uv_problems` = 0. `simp check` does not score paint
  beauty; use `simp shot` to look at the result.
- `paint.stroke` radius is in UV units 0.001..=0.5 (use 0.008–0.03 for
  grain/grooves). Dabs must list at least one `{ "uv": [u, v] }` in 0..=1.
  Painting only changes covered UV texels; 4 px padding bleeds seams.
- Height-to-normal bake uses slope strength 8.0 and glTF/OpenGL convention
  (+X right, +Y up; flat normal is RGB 128, 128, 255).
- `io.export` with active paint requires tessellation preview level 0 and
  paint UVs matching the mesh. Baking a preview clears paint.
- Fine detail (engraving, wear, panel lines) belongs in paint when it would
  cost more than a few hundred triangles: recipe 06 keeps a 12-triangle cube.

## 5. Export checks

- `io.export` and `io.export_impostor` run the shared loss preflight before
  writing. Card exports lose mesh geometry (one quad), active paint detail and
  PBR maps (the card keeps the flat mesh colour and hair), hair guides, rig,
  current pose and animation clips. OBJ loses a painted occlusion channel.
  GLB, OBJ and card lose rig, a non-rest pose and animation clips. Pixel GLB
  and OBJ keep mesh, hair and the painted base/roughness/metalness/height maps
  (GLB also keeps occlusion and both keep emissive).
- Without `confirm_loss: true`, a lossy export exits 1, writes nothing and
  lists every lost item; with `confirm_loss: true` it writes once and returns
  a receipt (`target`, `path`, `files`, `bake_resolution` for painted GLB/OBJ,
  `confirmed_loss`, `lost`). The GUI asks after the destination pick:
  Cancel is the default (Escape and backdrop also cancel) and leaves the path
  untouched; Export anyway writes and the status names the path and lost
  items. `simp cmd --json <id>` prints `{ok, command, report}`; `simp run
  --json` adds `reports: [{index, id, report}]`; failures include `error` and
  `report` and exit 1.
- `io.export` GLB: file starts with `glTF` magic, is glTF 2.0 binary, has one
  mesh (plus a second double-sided hair mesh when hair exists), +Y up, metres,
  no external files. With paint: `TEXCOORD_0`, `TANGENT`, embedded base
  colour, metallic-roughness and normal PNGs. Painted occlusion switches the
  surface map to ORM (R occlusion, G roughness, B metalness) and adds
  `occlusionTexture`; painted emissive adds an sRGB emissive PNG,
  `emissiveTexture` and `emissiveFactor` `[1, 1, 1]`. Hair also exports as
  ribbons.
- `io.export` OBJ: writes `.obj` plus `.mtl`; paint adds `vt` lines and
  `map_Kd` / `norm` / `map_Pr` / `map_Pm` textures named after the OBJ.
  Painted emissive adds `map_Ke` and `<stem>_emissive.png`. OBJ has no
  occlusion map.
- The Bevy example (`crates/simp-core/assets/bevy_impostor/` and the exported
  `bevy_impostor/` folder) targets Bevy 0.20.1, builds with `cargo check`, and
  renders the card headless; a screenshot from the engine is real verification,
  a check report alone is not. Inside `bevy_impostor/`, `cargo run --release --
  --check view.png 45 22.5` renders one 256×256 view headlessly with
  `impostor.wesl` and exits non-zero if the shader fails or the capture is
  blank. `tools/bevy_impostor_check/run.sh` exports the recipe 07 card, builds
  the exported example, runs its `--check` view mode for every card check
  direction, compares each Bevy/WESL render with the shipped `impostor.wgsl`
  card shader at the same gate (mean under 4/255, fewer than 1.5% of pixels
  above 32/255), and prints the Bevy output for a failed direction. `--card
  <dir>` builds a temporary copy of the example so the export folder stays
  unchanged.

## 6. Imposter card checks (`simp check --card`)

- Card geometry: 8 × 4 views (full card) at 256 px cells by default; quick card
  is 1 × 1 view at 256 px. Coverage `hemi` spans elevations 0°..90°; `full`
  keeps the same row count and spans -90°..+90° (also the underside). Primary
  shader is `bevy` (default, alias `wesl`) or `wgsl`.
- `simp check --card` draws the mesh and the card from **16 directions** at a
  fixed size and compares pixels. Pass requires, at every angle:
  - mean pixel difference **under 4/255**;
  - fewer than **1.5%** of pixels differ by more than **32/255** in any
    channel.
- Every cell has coverage; alpha and normal agree (unit normals); JSON sizes
  match the PNGs; the exported folder and both shaders verify; the parallax
  shift stays inside its clamp.
- Folder files: `albedo.png` (alpha = cut-out at 0.5), `normal_depth.png`,
  `impostor.json` (bounding sphere, grid, angles), `impostor.wgsl`,
  `impostor.wesl`, `bevy_impostor/`, `README.md`. Baked from the flat mesh
  colour and hair ribbons; active paint (including height bump and sharp
  edges) is not baked into the current Pixel card.
- A card is one static pose: no animation or morph targets. It casts no correct
  shadow (use a box proxy) and parallax works for shallow depth only.

## 7. Preview renders (`simp shot`)

- `simp shot model.simp --view iso --out shot.png` writes a **1280×800** PNG
  with no window; views: `iso` (default), `front`, `back`, `left`, `right`,
  `top`, `bottom`. It exits 0 and prints `wrote <path> (1280x800)`; failures
  write nothing and exit 1.
- Read the image. Check silhouette from at least two views, proportion in
  metres, part readability, and that no face is black or missing. One
  flattering view is not enough. Three fix-and-render iterations is normal;
  more than five means the part list or budget was wrong.
- `--out` must not be the input `.simp`. A saved non-rest pose is applied when
  its vertex count matches the preview mesh.

## 8. Determinism, undo and refusal

- Same commands, seed, size and `poly` give the same mesh, paint strokes and
  card. Generator output is deterministic per `(kind, seed, size, poly)`;
  `poly: "low"` with default parameters equals earlier SIMP output.
- One command or stroke is one undo step; history keeps **100 steps**. Undo
  restores mesh, selection, hair, paint, rig, pose and keys together.
- A refused command leaves the mesh, selection, hair, history and
  `last_command` unchanged and returns a non-zero exit in `simp run`.
- `simp run script.json --doc model.simp --json` prints
  `{"commands": n, "doc": "...", "ok": true}` and exits 0; keep the script next
  to the model: the script is the recipe.

## 9. Sign-off checklist

1. `simp run <script> --doc <model>.simp --json` → exit 0, `"ok": true`.
2. `simp check <model>.simp --json` → exit 0, `"ok": true`, no failing field
   above; for closed static meshes `boundary_edges` and `non_manifold_edges`
   are 0, and script checks for self-intersection and clearance pass when parts
   are thin or layered.
3. `simp shot <model>.simp --view iso --out <preview>.png` → view the image;
   repeat for a second view if silhouette matters.
4. Budget checked; generator/primitive `poly` chosen on purpose; report any
   deviation from the guideline.
5. Paint/rig/card specific check fields pass (sections 4–6).
6. For a pose or clip: posed-frame clearance checks pass for limbs, hair and
   held objects against the body and scene (intended contacts only; see
   section 1), and `simp check` does not test posed frames.
7. Export or save; reload or re-import when the format allows; report the
   script, model, preview, check report and any deliberate deviation.
