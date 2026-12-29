# 04 — Export for Bevy

Build a small bevelled, painted crate and write a binary glTF (`.glb`) for
Bevy. The GLB carries the painted base colour and roughness textures, the
UVs, the normals and any hair ribbons.

## Script

The same script is in `04-export-for-bevy.json`.

```json
{
  "version": 1,
  "commands": [
    {
      "id": "mesh.add_primitive",
      "primitive": "cube",
      "size": 0.6,
      "poly": "low"
    },
    {
      "id": "select.all",
      "mode": "edge"
    },
    {
      "id": "mesh.bevel",
      "width": 0.015,
      "segments": 2,
      "profile": 0.5
    },
    {
      "id": "paint.unwrap",
      "resolution": 256
    },
    {
      "id": "paint.fill",
      "channel": "base",
      "layer": 0,
      "color": "#9c6b3a"
    },
    {
      "id": "paint.fill",
      "channel": "roughness",
      "layer": 0,
      "value": 0.7
    },
    {
      "id": "io.export",
      "path": "/tmp/simp-recipe-04-bevy.glb",
      "format": "glb"
    }
  ]
}
```

## Run it

With `simp` on PATH, from this folder:

```sh
simp run 04-export-for-bevy.json --doc /tmp/crate.simp --json
ls -l /tmp/simp-recipe-04-bevy.glb
```

## Expected result

- Mesh: 0.6 m cube, 56 verts, 78 faces, 108 mesh triangles, closed and
  manifold. Edges bevelled 0.015 m in 2 segments.
- Paint: 256 px atlas, base `#9c6b3a` and roughness 0.7 (2 painted layers).
- File: `/tmp/simp-recipe-04-bevy.glb` is a binary glTF 2.0 file with one
  mesh, embedded textures and no external files.
- Axes: SIMP is right-handed with +Y up and units in metres; glTF is +Y up
  and metres, so no scale or axis conversion is needed.

## Check it

- `simp check` exits 0 with 0 boundary edges and 0 non-manifold edges.
- `io.export` with `"format": "obj"` writes an `.obj` and `.mtl` instead.
- In Bevy, load the GLB with `AssetServer::load`; standard PBR materials pick
  up the base colour and roughness textures. For trees, grass and props, the
  impostor card in recipe 07 is lighter than a full mesh.
- `simp shot /tmp/crate.simp --view iso --out /tmp/crate.png` renders the
  same document on the GPU for a visual check.
