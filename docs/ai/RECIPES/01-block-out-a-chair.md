# 01 — Block out a chair

Start from one 0.5 m cube, lift it so it sits on the ground, draw a strip
across the back of the top face, pull that strip up into a backrest, bevel
every edge and shade the bevel. This is the fast block-out: seat and back
come from one primitive before any detail work.

## Script

The same script is in `01-block-out-a-chair.json`.

```json
{
  "version": 1,
  "commands": [
    {
      "id": "mesh.add_primitive",
      "primitive": "cube",
      "size": 0.5,
      "poly": "low"
    },
    {
      "id": "select.all",
      "mode": "face"
    },
    {
      "id": "mesh.transform",
      "translate": [0.0, 0.25, 0.0],
      "pivot": "selection"
    },
    {
      "id": "select.faces",
      "by": "normal",
      "axis": "+Y"
    },
    {
      "id": "mesh.draw",
      "shape": "rect",
      "plane_origin": [0.0, 0.5, 0.0],
      "plane_normal": [0.0, 1.0, 0.0],
      "points": [[-0.25, 0.5, -0.25], [0.25, 0.5, -0.05]]
    },
    {
      "id": "mesh.extrude",
      "distance": 0.45
    },
    {
      "id": "select.all",
      "mode": "edge"
    },
    {
      "id": "mesh.bevel",
      "width": 0.01,
      "segments": 1,
      "profile": 0.25
    },
    {
      "id": "smooth.shade",
      "angle_deg": 35.0
    }
  ]
}
```

## Run it

With `simp` on PATH, from this folder:

```sh
simp run 01-block-out-a-chair.json --doc /tmp/chair.simp --json
simp check /tmp/chair.simp --json
```

## Expected result

- Seat: 0.5 m wide, 0.5 m deep, 0.5 m tall, bottom at y = 0.
- Backrest: the drawn back strip is 0.5 m wide and 0.2 m deep, pulled up
  0.45 m to y = 0.95.
- Bevel: every edge gets a 0.01 m chamfer (`profile` 0.25, one segment).
- Shading: `smooth.shade` at 35° keeps flat faces faceted and the chamfers
  crisp.
- Mesh: 50 verts, 60 faces, 96 mesh triangles, closed and manifold.

## Check it

- `simp check` exits 0: 0 boundary edges, 0 non-manifold edges, 0 flipped
  edges, 0 non-planar faces, 0 loose verts, 0 zero-area triangles.
- `select.faces` with `by: "normal"` picks faces by world axis. Change
  `axis` to `-Z` to select the back face instead.
- The script has 9 commands; the 6 model-changing commands are undo steps
  (selection-only commands add no history). A failed command leaves the
  document and history unchanged.
