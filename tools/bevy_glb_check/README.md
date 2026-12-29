# Bevy 0.20 painted GLB check

A small headless Bevy 0.20.1 check for painted GLB exports. It builds the 1 m
painted cube fixture (1024 px unwrap, six face colours, front roughness 0.25,
right metalness 0.85, raised bar, inverted groove, raised dot), exports it with
`io.export`, loads it in Bevy 0.20.1, renders it offscreen and runs 33 checks:

- exact fixture counts (1 scene, 1 mesh, 1 material, 1 mesh entity, 24
  vertices, 36 indices) and metre size (1×1×1 m bounds);
- base colour, metallic-roughness and normal textures (1024×1024, loaded,
  expected formats) and their pixels at all six face centres (six face
  colours, front roughness 0.25, right metalness 0.85, flat normal);
- UVs (present and inside 0..=1);
- tangents (present, unit length, perpendicular to normals, `w` = ±1);
- bump direction (raised bar and dot, sunken groove, front highlight).

Run it from the repository root:

```sh
tools/bevy_glb_check/run.sh
```

The first build takes several minutes and about 6 GB in
`target/bevy-glb-check`. The crate has its own `[workspace]` table, so
`cargo test --workspace` does not build Bevy.

Options:

- `--glb <path>` checks an existing export of the same painted cube fixture
  instead of building it.
- `--png <path>` keeps the offscreen render at that path.

The check exits 0 when every check passes and 1 when a check fails. On failure
the render is kept and its path is printed if it exists. A missing `--glb`
file or a missing `--png` directory fails immediately.
