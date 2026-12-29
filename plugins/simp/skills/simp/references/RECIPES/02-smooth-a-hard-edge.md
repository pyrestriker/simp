# 02 — Smooth a hard edge

A 1 m cube has 90° edges that catch every highlight. Bevel all twelve edges
into a three-segment round, then let `smooth.shade` smooth only the faces
that meet under 50°: the round reads soft while the six flat sides stay
flat.

## Script

The same script is in `02-smooth-a-hard-edge.json`.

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
      "id": "select.all",
      "mode": "edge"
    },
    {
      "id": "mesh.bevel",
      "width": 0.05,
      "segments": 3,
      "profile": 0.5
    },
    {
      "id": "smooth.shade",
      "angle_deg": 50.0
    }
  ]
}
```

## Run it

With `simp` on PATH, from this folder:

```sh
simp run 02-smooth-a-hard-edge.json --doc /tmp/rounded-cube.simp --json
simp check /tmp/rounded-cube.simp --json
```

## Expected result

- Bevel: 0.05 m wide, 3 segments, `profile` 0.5 (a circular arc at a right
  angle). All twelve cube edges are selected with `select.all` in edge mode.
- Shading: `smooth.shade` with `angle_deg` 50 smooths the bevel strips and
  keeps the 90° turns between flat sides sharp.
- Mesh: 80 verts, 114 faces, 156 mesh triangles, closed and manifold.

## Check it

- `simp check` exits 0 with 0 boundary edges, 0 non-manifold edges, 0
  flipped edges and 0 non-planar faces (each bevel quad is planar).
- Lower `angle_deg` below 45 to keep the bevel faceted; raise `segments` to
  4 for a rounder highlight. Each change is one parameter in the script.
- Keep `width` well below half the smallest edge (0.5 m here) so bevels on
  neighbouring edges do not collide.
