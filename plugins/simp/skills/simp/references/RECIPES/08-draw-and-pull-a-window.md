# 08 — Draw and pull a window

Draw a 0.6 m × 0.5 m rectangle on the front face of a 1 m cube, push it
inward 0.06 m, inset the recessed face 0.03 m and push it in another 0.02 m
for a stepped window frame. This is the Draw → Push/Pull loop that replaces
knife-and-extrude workflows for openings.

## Script

The same script is in `08-draw-and-pull-a-window.json`.

```json
{
  "version": 1,
  "commands": [
    {
      "id": "mesh.add_primitive",
      "primitive": "cube",
      "size": 1.0,
      "poly": "low"
    },
    {
      "id": "select.faces",
      "by": "normal",
      "axis": "+Z"
    },
    {
      "id": "mesh.draw",
      "shape": "rect",
      "plane_origin": [0.0, 0.0, 0.5],
      "plane_normal": [0.0, 0.0, 1.0],
      "points": [[-0.30, -0.25, 0.5], [0.30, 0.25, 0.5]]
    },
    {
      "id": "mesh.push_pull",
      "distance": -0.06
    },
    {
      "id": "mesh.inset",
      "thickness": 0.03
    },
    {
      "id": "mesh.push_pull",
      "distance": -0.02
    },
    {
      "id": "smooth.shade",
      "angle_deg": 30.0
    }
  ]
}
```

## Run it

With `simp` on PATH, from this folder:

```sh
simp run 08-draw-and-pull-a-window.json --doc /tmp/window-wall.simp --json
simp check /tmp/window-wall.simp --json
```

## Expected result

- Mesh: 26 verts, 20 faces, 48 mesh triangles, closed and manifold.
- Window: outer opening 0.6 × 0.5 m on the +Z face, recessed 0.06 m; inner
  frame 0.03 m wide and a further 0.02 m deep.
- `mesh.draw` returns the drawn region as the selection, so `mesh.push_pull`
  and `mesh.inset` act on it without another selection command.
- Shading: `smooth.shade` at 30° keeps the frame edges sharp.

## Check it

- `simp check` exits 0 with 0 boundary edges, 0 non-manifold edges, 0
  non-planar faces and 0 zero-area triangles.
- All draw points must lie on the plane given by `plane_origin` and
  `plane_normal`; the rectangle's two points are opposite corners.
- Use `mesh.extrude` instead of `mesh.push_pull` when the new face should
  move along its own normal regardless of neighbouring faces.
