# SIMP imposter card

This folder is a self-contained imposter card exported by SIMP. A card draws
the model from every baked direction with one quad (2 triangles), relit by the
scene light.

## Files

| File | Purpose |
| --- | --- |
| `albedo.png` | Unlit base colour atlas (RGB) and coverage (alpha, cut at 0.5). |
| `normal_depth.png` | Object-space normal (RGB, 0..1 encoded) and depth (A, 0.5 is the card plane, lower is nearer). |
| `impostor.json` | Views, cell size, atlas size, bounding sphere, cell directions and counts. |
| `impostor.wesl` | Shader for Bevy 0.20 (WESL). |
| `impostor.wgsl` | Plain WGSL shader for wgpu/WebGPU programs. |
| `bevy_impostor/` | Runnable Bevy 0.20 example crate with the atlas and shader copied into its `assets/impostor/` folder. |
| `README.md` | This file. |

## Bevy 0.20

```sh
cd bevy_impostor
cargo run --release
```

To render one 256 × 256 view headlessly to a PNG from the exported example
(for shader checks), run:

```sh
cargo run --release -- --check view.png 45 22.5
```

The azimuth and elevation are degrees; the view uses an orthographic camera
fitted to the card and a black clear colour. It exits non-zero if the shader
fails to load or the capture is blank. Run it from `bevy_impostor/` so the
`assets/` files load.

`src/main.rs` derives `AsBindGroup`, registers `MaterialPlugin`, and spawns one
`Mesh3d` (a 2 × 2 quad) with `MeshMaterial3d` through its `spawn_card` helper.
Put the atlas files and `impostor.wesl` in your own `assets/impostor/` folder,
copy `ImpostorMaterial`, `ImpostorParams` and `spawn_card` into your game, and
call `spawn_card` at the bounding centre. The exporter has already set the
bounding centre, radius, view grid, cell size, flags and light values in
`ImpostorParams`:

- `center_radius`: bounding sphere centre (xyz) and radius (w), metres.
- `grid`: azimuth views, elevation views, cell pixels, flags (bit 0 blend,
  bit 1 parallax, bit 2 full sphere).
- `light`: unit direction to the light (xyz) and intensity (w), world space.
- `shade`: parallax limit in cell units, ambient, diffuse, specular.

Load `normal_depth.png` with `ImageLoaderSettings { is_srgb: false, .. }`;
load `albedo.png` with the default sRGB setting. The shader cuts alpha below
0.5, blends the three views that meet at a diagonal split, and clamps the
parallax shift to the limit in `shade.x`.

`impostor.json` holds the same values (`center`, `radius`, `views`, `cell`,
`atlas`, `gutter_px`, `parallax_max`, `alpha_cutoff`, `preset`, `flags`,
`shade`, `shaders` and `example`), so an engine can build the quad from the
descriptor without guessing.

## Plain WGSL

`impostor.wgsl` exposes `vs_card` and `fs_card`:

- Vertex stage: no vertex buffer; draw 6 vertices (`0..6`) as a triangle list.
- Bind group 0 binding 0: `CardGlobals` uniform (see the shader).
- Bindings 1 and 3: albedo (sRGB) and normal/depth (linear) textures; binding 2:
  a linear sampler.
- Colour target: sRGB RGBA8; depth target: 32-bit float. Alpha below 0.5 is
  discarded. The fragment stage also writes `@builtin(frag_depth)` so the card
  sorts at its baked surface.

## Limits

- One static pose: no animation or morph targets.
- The card casts no correct shadow. Use a simple box as a shadow proxy.
- Parallax works for small depth only; deep holes look flat.
- At extreme angles three views blend; a small step can still show.
- Use the Quick card preset (1 × 1 cell, blend and parallax off) for tiny props
  seen from one side.
