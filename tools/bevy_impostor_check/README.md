# Bevy 0.20 imposter card WESL check

A small headless Bevy 0.20.1 check for the exported `impostor.wesl` shader
and the exported `bevy_impostor/` example. It tests the Bevy path outside the
WGSL `simp check --card` render.

Without options it builds the recipe 07 mushroom card (4×2 views, 128 px cells,
hemisphere coverage) with `io.export_impostor`, checks the exported folder and
shader files, builds the exported example with Cargo, then runs the example's
headless `--check` view mode in Bevy 0.20.1 for every card check direction.
Each 256×256 Bevy render is compared with the shipped WGSL card shader drawn
from the same exported atlases at the same gate as `simp check --card`:

- mean pixel difference under 4/255;
- fewer than 1.5% of pixels differ by more than 32/255 in any channel.

It also checks that the root `impostor.wesl` and
`bevy_impostor/assets/impostor/impostor.wesl` both match the shipped WESL
source.

Run it from the repository root:

```sh
tools/bevy_impostor_check/run.sh
```

The first build takes several minutes and several GB in
`target/bevy-impostor-check`, or in `CARGO_TARGET_DIR` if set. The crate has
its own `[workspace]` table, so the root workspace test path does not build it.
In offline environments set `CARGO_NET_OFFLINE=true` and reuse a populated
Bevy 0.20 target cache if one exists.

Options:

- `--card <dir>` checks an existing exported card folder instead of building
  the mushroom fixture. The folder must contain `impostor.json`, both atlases,
  `impostor.wesl` and `bevy_impostor/`. The example is built from a temporary
  copy, so the inspected folder stays unchanged.
- `--png <dir>` keeps the 256×256 Bevy renders in that directory.

The default run removes its temporary export and renders. On failure the
renders are kept and their directory is printed. The check exits 0 when every
check passes and 1 when a check fails.
