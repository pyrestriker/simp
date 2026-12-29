# 07 — Export an imposter card

Generate a seeded mushroom, bake a 4 × 2 view card (Hemi coverage: two
elevation rings) at 128 px per cell, and write the shaders plus a Bevy
project folder. The card is a camera-facing billboard that shows a prelit
image of the model from any yaw in the card range.

## Script

The same script is in `07-export-an-imposter-card.json`.

```json
{
  "version": 1,
  "commands": [
    {
      "id": "mesh.generate",
      "kind": "mushroom",
      "seed": 7,
      "size": 1.0,
      "poly": "low"
    },
    {
      "id": "io.export_impostor",
      "path": "/tmp/simp-recipe-07-card",
      "views": "4x2",
      "cell": 128,
      "coverage": "hemi",
      "shader": "bevy",
      "confirm_loss": true
    }
  ]
}
```

## Run it

With `simp` on PATH, from this folder:

```sh
simp run 07-export-an-imposter-card.json --doc /tmp/mushroom.simp --json
ls /tmp/simp-recipe-07-card /tmp/simp-recipe-07-card/bevy_impostor
simp check /tmp/mushroom.simp --card --json
```

## Expected result

- Mesh: seeded `mushroom` (seed 7, size 1 m, low poly): 81 verts, 126
  faces, 138 mesh triangles, closed and manifold.
- Card folder `/tmp/simp-recipe-07-card` holds `albedo.png` and `normal_depth.png` (4×2 grid, 128 px cells →
  512 × 256), `impostor.json` (grid, cell, coverage, azimuth/elevation
  angles), `impostor.wgsl`, `impostor.wesl`, `README.md` and the
  `bevy_impostor/` crate with `spawn_card`.
- `shader: "bevy"` picks the WESL shader for Bevy 0.20; both shader files
  always ship. The alias `"wesl"` is accepted.
- `simp check /tmp/mushroom.simp --card --json` passes the default 8×4 full
  card gate: 16 directions with mean pixel difference under 4/255, fewer than
  1.5% of pixels above 32, every cell covered, alpha and normal agree, and the
  parallax shift stays inside its clamp. It also checks mesh topology (0
  boundary edges, 0 non-manifold edges).

## Check it

- Card files are deterministic for the same mesh, settings and seed.
- Production settings are `"views": "8x4"`, `"cell": 256`; the quick script
  uses 4×2 at 128 px so CI stays fast. `coverage: "full"` keeps the same
  number of elevation rows but spans -90°..+90° instead of 0°..+90°, so it
  also covers the underside.
- The card export loses the mesh geometry (it becomes one quad) and any
  active paint detail, hair guides, rig, pose and animation. The script sets
  `"confirm_loss": true` to accept that loss; without it the export fails
  and lists the lost items.
- The export dialog's **Export card…** button runs the same preflight, asks
  before writing when anything is lost, and runs the same automatic check
  inside the app.
