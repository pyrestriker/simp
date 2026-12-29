# LPM in this project

Project-adapted copy of [ozanzeng/blender-LPM-skill](https://github.com/ozanzeng/blender-LPM-skill)
(MIT; upstream README and licence kept in this folder). Read this file and
`SKILL.md` before the upstream material. Where they disagree, this file and
`AGENTS.md` win.

## What changed from upstream

| Upstream | Here |
| --- | --- |
| Unity URP: FBX + BaseColor/MaskMap | Three.js/WebGL: binary **GLB**, +Y up, baseColor + glTF **ORM** metallicRoughness |
| Render engine optional (Cycles allowed) | **EEVEE only** for new viewport/preview/render; the legacy game texture bake is frozen |
| 8,000-triangle character budget | Project ceiling **4,000** (props **2,000**); use LPM's stricter class target when lower |
| fal.ai / local Hunyuan / generated meshes | **Never.** Build from primitives; `_upstream-not-used/` holds the disabled scripts |
| `scripts/bl.py` runs Blender directly | `scripts/bl.py` is a compatibility shim; `tools/lpm_run.py` injects the vendored numpy and refuses Cycles |
| `lpm.export_unity(...)` | the upstream function is renamed `export_unity_upstream` and **raises**; use `lpm.save(...)` + `project_web.py` |

The hardware is Blender 4.3.2 on an AMD Radeon RX 550 (radeonsi, Mesa 26.1.4).
EEVEE Next works headless. There is no second engine fallback: if EEVEE fails,
fix the scene or driver, do not switch to Cycles.

## Why the runner is required

Blender's embedded Python here has no numpy, and Blender ignores `PYTHONPATH`.
The glTF exporter and `render_views.py`'s contact sheet import numpy. (The old
FBX exporter is now a raising stub and imports nothing.) The game build inserts
`tools/lib` itself; LPM scripts do not. Run every LPM script through:

```bash
python3 tools/lpm_run.py --script <script.py> -- <script args>
```

It inserts `tools/lib` into the Blender process before the script, exits if the
arguments ask for `--engine CYCLES`, and refuses any script under
`_upstream-not-used/`. `scripts/bl.py` is a compatibility shim that delegates
here, so either name reaches the same runner.

## Tool map

| Path | Use |
| --- | --- |
| `scripts/lpm.py` | primitives, palette, `finish`, `save`, collision proxy |
| `scripts/lpm_kit.py` | Roman/kit builders (banner, column, plinth, …) |
| `scripts/render_views.py` | five views + contact sheet, EEVEE |
| `scripts/inspect_scene.py` | measured JSON (tris, bounds, parts, gates) |
| `scripts/gate_report.py` | PASS/WARN/FAIL report from that JSON |
| `project_web.py` | palette MaskMap → glTF ORM, GLB export, optional single-sided |
| `scripts/beauty_render.py`, `scripts/turntable.py` | optional presentation renders, EEVEE only |
| `scripts/compare_silhouette.py` | compare a render with a supplied concept image |
| `scripts/asset_card.py` | optional prompt/recipe/metrics card |
| `_upstream-not-used/` | disabled generation/bake/Unity/reference-to-mesh scripts |

## Procedure

### 1. Brief, budget, palette

Write one line: asset, real size in metres, triangle budget, palette cells,
target (SCRUB game or standalone WebGL app). Choose the lower of the LPM class
target and the project ceiling:

| Asset class | Project ceiling | LPM target |
| --- | --- | --- |
| Prop / kit module | **2,000 tris** | 800 (hero weapon 1,200; shield/helmet 1,500) |
| Character / vehicle | **4,000 tris** | upstream says 8,000 — **does not apply** |

Real scale: 1 unit = 1 m, base on z=0, centred on x=0, front = −Y in Blender.
`+Y` up is the glTF export convention, not the Blender authoring convention.

### 2. Recipe

Build 4–12 primitive parts from `box`, `prism`, `lathe`, `sweep`, `plate`, then
`bend`/`taper`/`mirror_x`/`rotate`/`move`. Metres, flat shading, no subdivision.
A recipe can live under `_work/lpm/<asset>/recipe.py`; run it from the project
root so the skill path resolves:

```python
import os, sys
sys.path.insert(0, os.path.abspath("skills/blender-lpm-skill/scripts"))
import lpm

lpm.reset()
P = lpm.Palette([
    ("steel", "#c9ccd1", 1.0, 0.30),
    ("wood",  "#7a4a22", 0.0, 0.75),
])
body = lpm.box("body", (0.4, 0.3, 0.25), at=(0, 0, 0.125), color=P["wood"])
band = lpm.box("band", (0.42, 0.32, 0.03), at=(0, 0, 0.08), color=P["steel"])
asset = lpm.finish("SM_Crate", [body, band], P, budget=2000)
lpm.save("_work/lpm/crate/SM_Crate.blend")
```

`finish()` joins the parts, welds only inside each part, applies transforms,
grounds the base at z=0, centres x, writes palette UVs, assigns one material and
checks the budget. It does **not** weld separate shells together; intentional
closed shells (rings, bands, a guard) remain separate and may show as "loose
parts" in the gate.

Do **not** end with `export_unity_upstream(...)` or look for `export_unity`: the
Unity FBX exporter is upstream-only and renamed. The runnable project example is
`examples/project_gladius.py`; the other upstream recipes are quarantined in
`_upstream-not-used/examples/` and are construction references only.

```bash
python3 tools/lpm_run.py --script _work/lpm/crate/recipe.py
```

### 3. Look at it — EEVEE

Five views + contact sheet at 512 px per view, 24 samples:

```bash
python3 tools/lpm_run.py --script skills/blender-lpm-skill/scripts/render_views.py -- \
  --input _work/lpm/<asset>/<Name>.blend \
  --out /tmp/<asset>_views --size 512 --engine EEVEE --samples 24
```

Judge silhouette (front/side), proportion against the brief's metres, part
read-ability by colour, and wasted facets. Three iterations is normal; more than
five means the part list was wrong.

The workflow's exact verification image is a 512×512 three-quarter view at
`/tmp/<asset>_preview.png`:

```bash
python3 tools/lpm_run.py --script skills/blender-lpm-skill/scripts/render_views.py -- \
  --input _work/lpm/<asset>/<Name>.blend \
  --out /tmp/<asset>_preview --views quarter --size 512 --engine EEVEE \
  --samples 24 --no-sheet
cp /tmp/<asset>_preview/quarter.png /tmp/<asset>_preview.png
```

A supplied concept image may be compared with `compare_silhouette.py`. Do not
generate a turnaround or a mesh: no fal.ai, no local Hunyuan, no diffusion.

### 4. Gates

```bash
python3 tools/lpm_run.py --script skills/blender-lpm-skill/scripts/inspect_scene.py -- \
  --input _work/lpm/<asset>/<Name>.blend --out /tmp/<asset>_inspect.json

python3 skills/blender-lpm-skill/scripts/gate_report.py /tmp/<asset>_inspect.json \
  --class static-prop --budget 2000
```

Use `--class static-prop` (or `hard-surface`) for LPM's flat-shaded meshes and
pass the project ceiling. Do **not** use `--class character` for a flat-shaded
LPM character: that class requires smooth shading and will fail by design.

Required: budget, transforms applied, base at z=0, UVs, no empty material slots,
no degenerate faces, no loose vertices, no non-manifold/boundary edges on closed
shapes. `loose parts` may warn for intentional closed shells; inspect the count
and record it. Any other warning is a fix, not a pass.

### 5. Web material + GLB

`project_web.py` converts the LPM Unity mask (R=metallic, G=AO, A=smoothness) to
glTF ORM (R=AO, **G=roughness, B=metallic**), wires it through a Separate Color
into the Principled BSDF, sets single-sided for closed meshes, and exports +Y up:

```bash
python3 tools/lpm_run.py --script skills/blender-lpm-skill/project_web.py -- \
  --input _work/lpm/<asset>/<Name>.blend --object <Name> \
  --out assets/models/<asset>.glb \
  --save _work/lpm/<asset>/<Name>.web.blend
```

Use `--double-sided` only for genuinely thin cards/leaves. Then inspect:

```bash
python3 tools/inspect_glb.py assets/models/<asset>.glb
```

Expected: one mesh, one material, `baseColorTexture` + `metallicRoughnessTexture`,
no extensions, no animations/cameras/lights. The ORM image's G is roughness and
B is metallic (steel cells B=255, wood/leather B=0). A Three.js load must report
`material.map`, `material.metalnessMap` and `material.roughnessMap` true, and no
console errors.

### 6. Ship it inside SCRUB

The standalone GLB is not loaded by the game. Add its runtime name and build
path to `LPM_SHIPS` in `tools/build_assets.py`:

```python
LPM_SHIPS = [
    ("prop_lpm_buoy", "assets/lpm/prop_lpm_buoy.glb"),
]
```

Then run the fast contract check before the normal game asset build:

```bash
blender --background --factory-startup \
  --python tools/build_assets.py -- --check-lpm
```

It validates the GLB's one-mesh/one-material/texture contract without building
the procedural models. The full build imports the GLB into the one authored
scene and `game.glb`; no runtime loader or separate download is added. The checked-in
`examples/project_buoy.py` and [`docs/lpm-shipping.md`](../../docs/lpm-shipping.md)
walk through the full recipe → gate → GLB → register → verify path.

### Viewing a GLB

The project has a small external-GLB viewer (not part of the game):

```bash
python3 tools/serve.py 8787
# open http://127.0.0.1:8787/tools/lpm-viewer.html
```

The review viewer opens a GLB from disk, drag-and-drop or a URL, shows triangles,
UV sets, texture sizes and dimensions, and uses the type selector to set the
runtime prefix and import rule. For Platform and
Prop it can stage the reviewed GLB in `assets/lpm/` and append `LPM_SHIPS` through
the local dev server; Enemy, Pickup and Boss remain review-only until their actor
code knows the root. It exposes `window.__LPM_VIEWER` (`ready`, `tris`, `meshes`,
`materials`, `error`) for checks. It is a verification harness; no inline GLB and
no runtime game changes; Import only stages build inputs. The existing
`docs/stage1-viewer.html` and `tools/sample_viewer.html` are fixed-content; this
one takes a model URL. It is a tool page, not a game entry: its module is external
in `tools/lpm-viewer.js`, while game pages keep their logic in `src/*.js`. A
separate app can point it at its own `public/models/<asset>.glb` if that path is
served. A verified sample is at `/public/models/SM_Gladius.glb`.

Paths:

- **SCRUB game:** `src/main.js` loads `assets/models/game.glb` (the SCRUB-authored
  set); `src/assets.js` also loads three optional licensed kits
  (`aquarium.glb`, `goblet_fill.glb`, `midnight_city.glb`). A new authored prop
  goes through the game's builder (`tools/build_assets.py` or a module it imports)
  and a `game.glb` rebuild; do not add a loader or a second model for it. An LPM
  GLB alone is not loaded by the game; it is a standalone/verification asset
  until its construction is folded into the game builder. The licensed kits are
  not LPM targets.
- **Standalone WebGL app:** `public/models/<asset>.glb` under that app's
  `public/`. This repo now has a README-only `public/models/` drop point; the
  game itself uses `assets/models/`. The viewer can load
  `/public/models/<asset>.glb` when that path is served.
- **Deliverable:** the `.blend`, the GLB, the 5-view sheet, the 512 preview and
  the gate report. No FBX, no Unity texture sidecars.

## Web constraints (all assets)

- No monolith HTML: minimal `index.html`, ES modules in `src/*.js`, external
  `.glb` through `GLTFLoader`. Never inline GLB bytes, base64 or geometry arrays.
- `dist/SCRUB.html` is the intentional offline single-file build (it inlines the
  GLB). It is an exception to the no-monolith rule; do not use it as a template
  and do not "fix" it.
- Standard Principled BSDF sockets only: Base Color, Metallic, Roughness,
  Emission. No custom shader trees, no Unity mask maps in the delivered GLB.
- Triangle budgets are per asset. `game.glb` is the SCRUB-authored set, not a
  single-asset comparison; the stage-1 props are a frozen legacy set,
  grandfathered at their existing densities and not remeshed by this workflow.

## Bans and legacy

- **No Cycles for a viewport, preview or asset render.** New asset work uses
  EEVEE. The existing `tools/build_assets.py` texture bake (`paint_atlas`,
  `_bake_clean_scene`) is the sole frozen exception: a bake, not a render, and
  not part of this asset workflow. Do not copy or extend it.
  `tools/render_previews.py` / `tools/render_stage1.py` are legacy stage-1
  Cycles review tools; do not run them for new work.
- **No local or paid neural 3D.** No fal.ai, Hunyuan, TRELLIS generation or
  diffusion. The scripts are quarantined; use primitives and recipes. Cloud AI
  in this project is for code/text only.
- **No decimation as low-poly.** Rebuild from primitives.
- **No normal map on a flat-shaded asset** and no generated textures presented as
  palette PBR.

## Smoke test (2026-12-01)

The runnable [project gladius example](examples/project_gladius.py), built
headless on this machine:

- 268 tris / 1,200 LPM budget → OK; gate **PASS**, 0 hard failures, one
  intentional `loose parts = 10` warning for the sword's separate shells.
- EEVEE Next, 24 samples: 512×512 three-quarter preview and 5-view sheet.
- Web export: 20,168-byte GLB, 506 vertices, 1 mesh, 1 material; ORM image
  128×32 with G=roughness and B=metallic (steel 255, wood/leather 0).
- Three.js/GLTFLoader: no console errors; `map`, `metalnessMap`, `roughnessMap`
  true; `side = FrontSide`.

The build writes `_work/lpm/gladius/SM_Gladius.blend`; the web export writes
`_work/lpm/gladius/SM_Gladius.glb` (or `assets/models/` when delivering). `_work/`
is disposable: remove it after verification; the example recreates it.
