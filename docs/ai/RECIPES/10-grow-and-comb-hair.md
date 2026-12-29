# 10 — Grow and comb hair on a sphere

Build a 1 m icosphere, grow a seeded hair layer over every face, and comb the
top with one brush stroke. The roots stay on the sphere and the stroke changes
the guide points, not the mesh.

## Script

The same script is in `10-grow-and-comb-hair.json`.

```json
{
  "version": 1,
  "commands": [
    {
      "id": "mesh.add_primitive",
      "primitive": "icosphere",
      "size": 1.0
    },
    {
      "id": "select.all",
      "mode": "face"
    },
    {
      "id": "hair.set",
      "count": 96,
      "length": 0.3,
      "width": 0.012,
      "segments": 5,
      "curl": 0.2,
      "seed": 7,
      "color": "#3b2a1e",
      "roughness": 0.6
    },
    {
      "id": "hair.grow"
    },
    {
      "id": "hair.stroke",
      "tool": "comb",
      "radius": 0.4,
      "strength": 0.8,
      "falloff": "smooth",
      "smooth": false,
      "symmetry": {
        "x": false,
        "y": false,
        "z": false
      },
      "dabs": [
        {
          "point": [0.0, 0.9, 0.0],
          "drag": [0.15, 0.0, 0.05],
          "guide": 0
        }
      ]
    }
  ]
}
```

## Run it

With `simp` on PATH, from this folder:

```sh
simp run 10-grow-and-comb-hair.json --doc /tmp/hair-sphere.simp --json
```

## Expected result

- Mesh: a valid closed icosphere, 1 m across, with no change after Groom.
- Hair: 96 guides, 5 segments each, 960 ribbon triangles
  (`2 * segments` per guide).
- Settings: `length` 0.3 m, `width` 0.012 m, `curl` 0.2, `seed` 7, colour
  `#3b2a1e`, roughness 0.6.
- `hair.stroke` is one undo step. Every root stays fixed; the comb moves guide
  points under the stroke within 0.4 m of the hit point `[0, 0.9, 0]`.

## Check it

- `hair.grow` refuses an empty mesh and refuses going past 1024 guides.
- `hair.clear` removes guides but keeps the settings.
- Undo restores the guides and settings from before the stroke.
