---
name: blender-lpm-skill
description: Project-adapted Blender Low Poly Modelling Skill — build stylized, flat-shaded, game-ready low-poly assets (weapons, shields, props, modular architecture, stylized characters) from primitives with a fixed triangle budget, a single palette material, EEVEE verification renders, palette-to-glTF PBR conversion and a measured gate loop. Use for "make a low-poly X", "flat-shaded game asset", "palette texture" or "under 2000 tris" in this project. Unity FBX, Cycles, fal.ai/local Hunyuan and generated meshes are out of scope.
---

# Blender Low Poly Modelling Skill (LPM) — project edition

Low-poly is a discipline, not a decimate button: **silhouette first, one palette
material, every triangle earns its place, numbers before opinions.** The toolkit
(`scripts/lpm.py`) turns a brief into a measured asset in one headless run. This
copy is adapted for this project's Three.js/WebGL pipeline; read
[PROJECT.md](PROJECT.md) for exact commands, paths and the glTF bridge.

## Project constraints (override upstream)

- **EEVEE only.** `BLENDER_EEVEE_NEXT` on Blender 4.2+; never `CYCLES`. Render
  verification at 512 px and 16–32 samples. `tools/lpm_run.py` refuses
  `--engine CYCLES`.
- **GLB, not FBX.** Binary glTF, +Y up, applied transforms, no animations,
  cameras or lights. Use `project_web.py` (converts the LPM Unity mask to glTF
  ORM); the upstream Unity export raises and is not used.
- **Budgets.** Props/kit modules < 2,000 tris; characters/vehicles < 4,000. Use
  LPM's stricter class target when it is lower (prop 800, hero weapon 1,200,
  shield/helmet 1,500). The upstream 8,000-triangle character budget does not
  apply.
- **No generated geometry.** No fal.ai, local Hunyuan, TRELLIS or diffusion. The
  disabled upstream scripts are quarantined in `_upstream-not-used/`.
- **Blender has no numpy here.** Run every LPM script through
  `python3 tools/lpm_run.py --script ... -- ...`; it injects `tools/lib`.
  `scripts/bl.py` is a compatibility shim that delegates to the project runner.

## Procedure

1. **Brief → budget.** Write one line: asset, real size in metres, triangle
   budget, palette cells, target (SCRUB game or standalone WebGL app). Pick the
   lower of the LPM class target and the project ceiling.
2. **Part list.** Decompose the object into 4–12 primitive parts, top-down (a
   gladius = blade, ridge, guard, grip, rings, pommel, rivet). Give each part a
   palette colour. Note which parts are mirrored.
3. **Recipe script.** Use `box`, `prism`, `lathe`, `sweep`, `plate`, then
   `bend` / `taper` / `mirror_x` / `rotate` / `move`. Metres, Z up, front = −Y.
   Finish with `lpm.finish(name, parts, palette, budget)` and `lpm.save(...)`.
   Do not use `export_unity`; that is the quarantined Unity FBX path. The
   runnable project example is `examples/project_gladius.py`; upstream recipes
   are in `_upstream-not-used/examples/` for construction reference only. Run
   from the project root through `tools/lpm_run.py` (PROJECT.md has the exact
   command).
4. **Look at it.** Run the five-view 512 px EEVEE contact sheet through
   `tools/lpm_run.py` (PROJECT.md has the flags). Read the sheet. Judge
   silhouette (front, side), proportion against the brief in metres, read-ability
   of parts (do colours separate parts?), facet count (is any curve wasting
   triangles?). Fix the recipe, re-run. Three iterations is
   normal; more than five means the part list was wrong.
5. **512 verification image.** A three-quarter 512×512 view at
   `/tmp/<asset>_preview.png`: add `--views quarter --no-sheet --out
   /tmp/<asset>_preview`, then copy `quarter.png` to
   `/tmp/<asset>_preview.png`.
6. **Reference overlay.** Only if the brief supplies a concept image:
   `compare_silhouette.py --ref concept.png --render views/front.png` →
   IoU ≥ 0.90, aspect diff ≤ 3 %. Do not generate a turnaround or a mesh.
7. **Gates.** Inspect the blend, then run the report:
   `inspect_scene.py --input <Name>.blend --out <Name>.inspect.json`, then
   `gate_report.py <Name>.inspect.json --class static-prop --budget 2000`.
   PASS required: budget, transforms applied, base at z = 0, UVs present, no
   empty slots, no degenerate faces, no loose vertices, no non-manifold/boundary
   edges on closed shapes. `loose parts` may warn for intentional closed shells;
   inspect it. Any other warning is a fix.
8. **Web export.** Run `project_web.py` on the blend to build the glTF ORM
   material, set single-sided for closed meshes, and write the GLB (+Y up).
   Verify with `tools/inspect_glb.py` and a Three.js load: one mesh, one material,
   `baseColorTexture` + `metallicRoughnessTexture`, `material.map`,
   `metalnessMap`, `roughnessMap` true, no console errors.
9. **Deliver.** `<Name>.blend`, `<Name>.glb`, the 5-view sheet, the 512 preview
   and the gate report. Report triangles vs budget, dimensions, and any
   deliberate deviation. No FBX, no Unity texture sidecars.

## Style rules

- **Flat shading everywhere**; curvature comes from facet count: 6–8 sides for
  grips and rivets, 8–12 for domes and shafts, 10–16 for hero wheels and
  shields. Never subdivide.
- **Silhouette > surface.** Spend triangles where the outline changes (tips,
  guards, crests, capitals); flat regions are single quads.
- **PBR = palette definitions, not baked surface-detail maps.** One material,
  one palette atlas (`Closest` interpolation), each face's UV in the centre of
  its cell. Every cell is a definition: `(name, baseColor, metallic, roughness[,
  emission])`. The base atlas and the ORM texture are channel definitions
  generated from the palette, not painted detail maps; no high-poly bake. Detail
  like rings, bands and rivets is *geometry* so it shows in the palette.
  `project_web.py` turns the definitions into a glTF-correct ORM texture
  (R=AO, G=roughness, B=metallic) before export.
- **Real scale.** 1 unit = 1 m; a gladius is 0.65 m, a scutum 1.05 m, a helmet
  0.30 m, a door 2.2 m. Base on z = 0, centred on x = 0, pivot at the base
  centre (props) or the snapping corner (kit modules).
- **Read-ability at 3 m**: contrast between neighbouring parts (wood next to
  steel next to bronze); avoid two similar mid-greys touching.
- **Symmetry by mirror**, never by remodeling; asymmetric details only when the
  brief has them.
- **No coplanar faces between parts**: sink a part ≥ 2 mm into its neighbour or
  let it stand ≥ 2 mm proud. Coplanar twins z-fight and render black.
  `finish()` welds only inside each part for the same reason.
- **Kit modules** sit on a metric grid (0.5 / 1 m), share the palette, and have
  flat contact faces.
- **Project visual rules still apply.** SCRUB's existing smooth/cartoony art
  direction is separate from this low-poly path. LPM's flat shading is a
  deliberate low-poly brief, not a licence to facet the shipped cartoony props.

## Toolkit summary (`scripts/lpm.py`)

| Call | Makes |
| --- | --- |
| `Palette([(name, "#hex", metallic, roughness), …])` / `PALETTE_ROMAN` | palette cells; `P["steel"]` → index |
| `box(name, (x, y, z), at, color, taper)` | block, optional top taper |
| `prism(name, sides, r, h, at, color, radius_top, rotate)` | n-gon column / ring / rivet |
| `lathe(name, [(r, z), …], segments, at, color)` | revolved profile (pommel, boss, dome, base) |
| `sweep(name, [(x, z), …], depth, at, color, axis)` | extruded outline (blade, plate, crest, cheek) |
| `plate(name, w, h, t, corner, at, color)` | rounded rectangular plate (shield body) |
| `bend(ob, radius, axis)` · `taper(ob, f, z0, z1)` · `mirror_x(ob)` · `rotate` · `move` · `scale` | deformers |
| `finish(name, parts, palette, budget)` | join, weld (per part), ground, centre, palette UVs, single material, budget check |
| `collision_box(ob)` | 12-tri collision proxy `<name>_COL` (parented, wire, hidden in renders) |
| `save(path)` | save the `.blend` (creates the folder) |

Kit: `scripts/lpm_kit.py` (Roman set builders). Companion scripts:
`render_views.py` (5 views + sheet), `beauty_render.py` (presentation render),
`turntable.py` (360° MP4 + 8-frame sheet), `inspect_scene.py`,
`gate_report.py` (ignores `_COL`/LOD helpers), `compare_silhouette.py`,
`asset_card.py`, and the project bridge `project_web.py` (`to_web_pbr`,
`export_glb`). The runnable example is `examples/project_gladius.py`; the other
upstream recipes are quarantined in `_upstream-not-used/examples/` as
construction references only. Do not copy their Unity export line.

## With Blender MCP instead of headless

Paste the recipe into `execute_blender_code` after
`sys.path.insert(0, "<skill>/scripts")`; use the server's screenshot/render tool
instead of `render_views.py`. The procedure does not change. MCP must still use
EEVEE, the project budgets and the GLB bridge; do not use its Cycles option.

## Do not

- Do not decimate a high-poly mesh and call it low-poly; rebuild from primitives.
- Do not call generators, fal.ai, local Hunyuan or any neural/diffusion 3D tool.
- Do not run the quarantined `_upstream-not-used/` scripts.
- Do not use Cycles, the upstream Unity exporter, FBX or the Unity mask map for
  a delivered asset.
- Do not add a normal map to fake detail on a flat-shaded asset.
- Do not accept an asset from one flattering view; side and top expose thickness
  and proportion errors.
- Do not exceed the budget "just a little": remove a facet ring, merge two parts,
  or drop a rivet.
- Do not inline the GLB or its geometry in HTML; keep `index.html` minimal and
  load the external `.glb` with `GLTFLoader`.
