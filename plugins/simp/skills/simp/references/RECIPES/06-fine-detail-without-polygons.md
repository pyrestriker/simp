# 06 — Fine detail without polygons

Engraved lines, wear and panel grooves do not need triangles. Paint them in
the height and base channels of a 0.8 m cube, then bake the height map into
a normal map. The mesh stays at 12 triangles.

## Script

The same script is in `06-fine-detail-without-polygons.json`.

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
      "color": "#b9b2a6"
    },
    {
      "id": "paint.set",
      "channel": "height",
      "layer": 1,
      "name": "Engraving",
      "blend": "multiply",
      "opacity": 1.0
    },
    {
      "id": "paint.fill",
      "channel": "height",
      "layer": 1,
      "value": 0.55
    },
    {
      "id": "paint.stroke",
      "channel": "height",
      "layer": 1,
      "value": 0.15,
      "radius": 0.012,
      "hardness": 0.7,
      "flow": 1.0,
      "dabs": [
        {"uv": [0.25, 0.20]},
        {"uv": [0.25, 0.35]},
        {"uv": [0.25, 0.50]},
        {"uv": [0.25, 0.65]},
        {"uv": [0.25, 0.80]}
      ]
    },
    {
      "id": "paint.stroke",
      "channel": "height",
      "layer": 1,
      "value": 0.15,
      "radius": 0.012,
      "hardness": 0.7,
      "flow": 1.0,
      "dabs": [
        {"uv": [0.65, 0.20]},
        {"uv": [0.65, 0.35]},
        {"uv": [0.65, 0.50]},
        {"uv": [0.65, 0.65]},
        {"uv": [0.65, 0.80]}
      ]
    },
    {
      "id": "paint.set",
      "channel": "base",
      "layer": 1,
      "name": "Wear",
      "blend": "multiply",
      "opacity": 0.6
    },
    {
      "id": "paint.stroke",
      "channel": "base",
      "layer": 1,
      "color": "#6f675d",
      "radius": 0.008,
      "hardness": 0.6,
      "flow": 0.8,
      "dabs": [
        {"uv": [0.25, 0.20]},
        {"uv": [0.25, 0.35]},
        {"uv": [0.25, 0.50]},
        {"uv": [0.25, 0.65]},
        {"uv": [0.25, 0.80]}
      ]
    }
  ]
}
```

## Run it

With `simp` on PATH, from this folder:

```sh
simp run 06-fine-detail-without-polygons.json --doc /tmp/engraved-cube.simp --json
simp check /tmp/engraved-cube.simp --json
```

## Expected result

- Mesh: unchanged 0.8 m cube, 8 verts, 6 faces, 12 mesh triangles.
- Paint: 256 px atlas; base `#b9b2a6`; base layer 1 `Wear` (multiply, 0.6)
  with a dark line; height layer 1 `Engraving` (multiply, 1.0) filled at
  0.55 and grooved to 0.15 along two vertical lines.
- `simp check` reports 3 painted layers and 0 paint problems. The height
  channel bakes to a tangent-space normal map at 8.0 slope strength.

## Check it

- Triangles before and after are equal: compare `mesh_triangles` in two
  `simp check --json` runs, or run the script with and without paint.
- Keep groove dabs narrow (`radius` 0.008–0.012) and sharp (`hardness` 0.6–0.8)
  for crisp lines. Use roughness strokes for polish and damp patches.
- Height and base channels are independent stacks of 3 layers each (base,
  Detail, Accent titles are just defaults; `paint.set` renames them).
