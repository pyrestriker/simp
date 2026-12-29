# 05 — Fix non-manifold

Broken imports and separate cuts create duplicated vertices along a seam.
The shared edge then belongs to two disconnected copies, or overlapping
sheets make edges that belong to more than two faces. The first repair is
always `mesh.merge_by_distance`: it welds vertices that sit closer than its
distance and closes the seam.

This script reproduces the fault with a `separate: true` rectangle drawn on
a cube top: the drawn part and the outer face get their own copies of the cut
edge, giving 8 open boundary edges. `mesh.merge_by_distance` welds them back.

## Script

The same script is in `05-fix-non-manifold.json`.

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
      "id": "select.faces",
      "by": "normal",
      "axis": "+Y"
    },
    {
      "id": "mesh.draw",
      "shape": "rect",
      "plane_origin": [0.0, 0.25, 0.0],
      "plane_normal": [0.0, 1.0, 0.0],
      "points": [[-0.1, 0.25, -0.1], [0.1, 0.25, 0.1]],
      "separate": true
    },
    {
      "id": "mesh.merge_by_distance",
      "distance": 0.001
    }
  ]
}
```

## Run it

With `simp` on PATH, from this folder:

```sh
simp run 05-fix-non-manifold.json --doc /tmp/welded-cube.simp --json
simp check /tmp/welded-cube.simp --json
```

To see the fault before the fix, stop the script after `mesh.draw`: the
document has 18 verts, 8 faces and 8 boundary edges.

## Expected result

- Before welding: 18 verts, 8 faces, 8 boundary edges (two copies of the
  4-edge cut loop), 0 non-manifold edges.
- After `mesh.merge_by_distance` with distance 0.001 m: 14 verts, 8 faces,
  0 boundary edges, 0 non-manifold edges.
- The 0.2 m square stays a real face split on the 0.5 m cube top.

## Check it

- `simp check` exits 0 with 0 boundary edges, 0 non-manifold edges, 0 flipped
  edges and 0 zero-area triangles.
- Use the smallest weld distance that closes the seam (0.001 m for metre
  scale). A large distance can collapse thin features.
- `select.faces` with `by: "index"` selects exact faces for deletion of
  duplicate sheets; `mesh.delete` removes them. If a weld would make an edge
  belong to more than two faces, `merge_by_distance` refuses it: select and
  delete the duplicate sheet first, then weld the remaining seam.
- This recipe shows the open-seam case (8 boundary edges, 0 non-manifold
  edges before welding). Overlapping non-manifold sheets use the same
  select-by-index + delete + weld order, but no built-in command creates
  them from a clean primitive today.
- `simp check --json` reports `boundary_edges` and `non_manifold_edges`
  separately; both must be 0 for a closed game-ready mesh.
