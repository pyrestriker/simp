# 03 — Paint wood in 4 strokes

Unwrap a 0.8 m cube, fill the base colour, add a named overlay layer, then
lay four long grain strokes across the atlas. A roughness fill finishes the
surface. The mesh never changes: all the wood lives in the paint channels.

## Script

The same script is in `03-paint-wood-in-4-strokes.json`.

```json
{
  "version": 1,
  "commands": [
    {
      "id": "mesh.add_primitive",
      "primitive": "cube",
      "size": 0.8,
      "poly": "low"
    },
    {
      "id": "paint.unwrap",
      "resolution": 256
    },
    {
      "id": "paint.fill",
      "channel": "base",
      "layer": 0,
      "color": "#8a5a2b"
    },
    {
      "id": "paint.set",
      "channel": "base",
      "layer": 1,
      "name": "Grain",
      "blend": "overlay",
      "opacity": 0.85
    },
    {
      "id": "paint.stroke",
      "channel": "base",
      "layer": 1,
      "color": "#4a2c17",
      "radius": 0.025,
      "hardness": 0.4,
      "flow": 0.7,
      "dabs": [
        {"uv": [0.20, 0.15]},
        {"uv": [0.21, 0.30]},
        {"uv": [0.19, 0.45]},
        {"uv": [0.20, 0.60]},
        {"uv": [0.22, 0.75]},
        {"uv": [0.21, 0.88]}
      ]
    },
    {
      "id": "paint.stroke",
      "channel": "base",
      "layer": 1,
      "color": "#4a2c17",
      "radius": 0.022,
      "hardness": 0.4,
      "flow": 0.6,
      "dabs": [
        {"uv": [0.40, 0.12]},
        {"uv": [0.41, 0.27]},
        {"uv": [0.39, 0.42]},
        {"uv": [0.40, 0.58]},
        {"uv": [0.42, 0.73]},
        {"uv": [0.40, 0.86]}
      ]
    },
    {
      "id": "paint.stroke",
      "channel": "base",
      "layer": 1,
      "color": "#3d2412",
      "radius": 0.020,
      "hardness": 0.5,
      "flow": 0.65,
      "dabs": [
        {"uv": [0.60, 0.16]},
        {"uv": [0.59, 0.31]},
        {"uv": [0.61, 0.47]},
        {"uv": [0.60, 0.62]},
        {"uv": [0.58, 0.77]},
        {"uv": [0.60, 0.90]}
      ]
    },
    {
      "id": "paint.stroke",
      "channel": "base",
      "layer": 1,
      "color": "#3d2412",
      "radius": 0.020,
      "hardness": 0.5,
      "flow": 0.65,
      "dabs": [
        {"uv": [0.80, 0.14]},
        {"uv": [0.81, 0.29]},
        {"uv": [0.79, 0.44]},
        {"uv": [0.80, 0.60]},
        {"uv": [0.82, 0.75]},
        {"uv": [0.80, 0.88]}
      ]
    },
    {
      "id": "paint.fill",
      "channel": "roughness",
      "layer": 0,
      "value": 0.72
    }
  ]
}
```

## Run it

With `simp` on PATH, from this folder:

```sh
simp run 03-paint-wood-in-4-strokes.json --doc /tmp/wood-block.simp --json
simp check /tmp/wood-block.simp --json
```

## Expected result

- Mesh: unchanged 0.8 m cube, 8 verts, 6 faces, 12 mesh triangles.
- Paint: 256 × 256 px atlas; base layer 0 filled `#8a5a2b`; base layer 1
  named `Grain`, blend `overlay`, opacity 0.85, painted by 4 separate
  `paint.stroke` commands with dark `#4a2c17` / `#3d2412` dabs.
- Roughness: layer 0 filled with value 0.72.
- Each stroke is one undo step; `paint.clear` or `paint.unwrap` resets it.

## Check it

- `simp check` exits 0 and reports `paint 256px, 3 painted layers, 6 UV
  faces, 0 paint problems`.
- A dab is a UV point in 0..=1. The atlas packs the six cube faces, so long
  strokes cross several islands. Keep `radius` small (0.02–0.03) for grain
  lines and use `hardness`/`flow` for soft edges.
- For a painted export, keep the tessellation preview at 0: `io.export`
  refuses paint that does not match a baked tessellation preview.
