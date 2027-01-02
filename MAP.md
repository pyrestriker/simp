# SIMP agent map (cache)

A compact cache of key files, commands and verified datapoints. Read this before
searching the tree. Update it in the same change whenever you create, move or
rename a file, add a command, or change a key datapoint. If this cache,
`AGENTS.md` or `PLAN.md` disagree with the code, the code and
`simp_tools::COMMANDS` win; fix the cache in that change. `AGENTS.md` holds the
hard working rules and live GUI recipe; `PLAN.md` holds the design.

## Read first

- `README.md`: project overview, work modes, Linux, Windows EXE, AppImage and
  browser demo build and run steps, Windows download, run, settings, CLI and
  MCP notes, CLI and docs table (root entry point for GitHub); `LICENSE`: MIT
  license
  (Copyright (c) 2026 AcMcCrank). `docs/images/` holds the two tracked README
  showcases (`rocket_snail.jpg`, `cthulhu.jpg`).
- `shots/` is the local showcase folder (models, renders, recordings) and is
  ignored by git; `AGENTS.md`, `MAP.md` and `DIARY.md` still name its files.
- `AGENTS.md`: working rules, layout and live GUI recipe.
- `PLAN.md`: design source of truth.
- `BACKLOG.md`: scope gate.
- `VECTOR_UVS_SPEC.md`: shapes-only Vector UVs data, command, bake and
  loss-report contract; core, commands, exports, shared loss preflight, chooser
  and live GUI Vector tools/UV preview are built; generator paint options
  (three labelled colours with defaults, patterns, solid flat faces plus smooth
  cross-face stripe, spot, checker, scale, wave and chevron shapes in Pixel and
  Vector, and Generator
  panel controls) and a live desktop Xvfb GUI check of the Vector tools,
  chooser, UV preview and model viewport live preview are built, the 720x480
  and 390x844 compact Generator paint layouts were visually checked, and the
  Export dialog Baked UVs / Keep Poly Shapes layouts were visually checked at
  1280x800, 720x480 and 390x844; full compact/browser visual checks, tiled
  4k/8k bakes and RX 550/Bevy checks are deferred.
- `LAYOUTS.md`: UI layout notes.
- `DIARY.md`: short log of work done and checks run.

## Build and checks

Use `PATH="$HOME/.cargo/bin:$PATH"`; `/usr/bin/cargo` is too old.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --offline -- -D warnings
cargo test --workspace --offline
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --offline
cargo build -p simp-app --offline
./packaging/build-appimage.sh
./packaging/build-windows.sh
```

`.github/workflows/checks.yml` ("Workspace checks") runs fmt, clippy
(`-D warnings`), workspace tests and rustdoc on pushes and pull requests to
`main` on `ubuntu-24.04` with Rust 1.100.1, `--locked`, and Mesa lavapipe
(`mesa-vulkan-drivers`) so the GPU tests run headless.

Last verified: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets
--offline -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace
--no-deps --offline` and `cargo test --workspace --offline --
--test-threads=1` (979 passed, 0 failed, 2 ignored) passed on 2027-01-02 after
adding the Export dialog Vector paint choice (`Baked UVs` / `Keep Poly Shapes`
for vector-painted documents, exclusive button gating, Baked GLB embedded PNG
and Keep Poly Shapes SVG tests), responsive Export dialog sizing
(`export_dialog_fits_at_compact_sizes_with_vector_paint_choice`; preview
shrink, narrow two-column layout with the worst-angle check below, vertical
scroll fallback, live Xvfb check at 1280x800, 720x480 and 390x844), Model shelf width/colour controls for the picked surface curve's own
style (live preview with white endpoint handles, one undo step per drag or
colour picker session), surface curve style key dots on the Animate timeline
(click to jump, drag to retime with `surface.curve.move_key`, hollow rings
for hidden keys), auto-mesh (`mesh.auto_mesh`,
live preview dialog, right-click action, Object default after adding
objects/generating, shifted/rotated/touching and n-gon fixes) and per-curve
surface curve colour and width (`surface.curve.add`
options and `surface.curve.set_style`, `.simp` old-file defaults, per-curve
shot and Animate drawing, Blurbie's 43 vein curves set to 10 px `#ff3746`, and
Animate shelf draft fallback); `simp check shots/blurbie-vein.simp`, `simp docs
--out docs/ai`, `sync-plugin.sh` (+ `--check`) and `plugin_package` (3 passed)
also passed. Release v0.1.1 was built and checked on 2027-01-02: Windows EXE
(22,655,488 bytes, sha256 `13230b86…`) passed CLI/MCP/shot/GUI checks under
Wine; AppImage (9,218,552 bytes, sha256 `919ecb2c…`) passed checksum,
`--version`, `check` and the Ubuntu 22.04.5 check; web `dist/web` built (9
public files, 13.49 MiB, wasm 13,946,389 bytes) and `smoke-web.py` passed
locally and against the live Preview.
The earlier 2026-12-29 serial run passed 910 after the Windows EXE audit fixes
(PLAN §48 and §50); the extra test is the Windows settings-folder rule, which
now runs on Linux too. An earlier 2026-12-29 run
after the five `simp-core` clippy lints passed 909, as did the same workspace
tests with `DISPLAY` and `WAYLAND_DISPLAY` unset on Mesa lavapipe
(`lvp_icd.json`; 909 passed, 0 failed, 2 ignored, no GPU-test skips) and the
first GitHub Actions run (`52571032558`, push `9bd570a`). GitHub CLI
2.108.0 is installed at `~/.local/bin/gh`, signed in as `pyrestriker` with the
`gh auth git-credential` helper; the public remote is
`https://github.com/pyrestriker/simp` (`main` tracks `origin/main`). Windows
x86_64 EXE built on 2027-01-02 with `cargo-xwin` 0.25.0, Rust 1.100.1 MSVC
target, LLVM 19 and `./packaging/build-windows.sh`; static MSVC CRT
(`-C target-feature=+crt-static`), 22,655,488 bytes
`dist/SIMP-0.1.1-windows-x86_64.exe`, sha256
`13230b868d5da0cbc89e9417bef73d16a3087c39b0b8cd9196b59d31a0af1cf5`.
`llvm-readobj --coff-imports` shows only Windows system DLLs (including
`shlwapi.dll`; no `MSVCP140.dll`/`VCRUNTIME140.dll` or `api-ms-win-crt-*`).
Tested under the Lutris Wine-GE 8-26 runner (wine-8.0 staging) with a private
prefix, Xvfb `:97` and Mesa lavapipe (a fresh `wineboot -u` stalled at the
update dialog, so the prefix was reused after a 20 s boot): `--version`
(`simp 0.1.1`), `--help`, `cmd --json mesh.add_primitive`, `run --json`,
`check` (`model.simp` and `shots/blurbie-vein.simp`), `mcp`
initialize/tools/list, headless `shot` iso/front 1280x800 PNGs, and GUI
`--open model.simp --frames 8 --shot --ui-shot` rendered 12 frames at 29 fps
`wgpu Vulkan` (1180x682 viewport and 1280x800 UI shots viewed).
`main.rs::running_under_wine` (`wine_get_version` in `ntdll.dll`) sets
`WGPU_BACKEND=vulkan` for GUI startup when unset; Wine's Vulkan driver needs
an X display (also for headless `shot`). The Windows settings-folder test runs
on Linux too. The earlier 2026-12-29 v0.1.0 build (sha256
`6616e531edce9761da249439af7f192f9467ad62ab8cca8ec2ededd4d53865d5`) passed
CLI/MCP/shot/GUI and Settings About link checks under Wine. Not tested on
physical Windows hardware.
GitHub release `v0.1.1` (2027-01-02, latest, public, not draft or prerelease):
https://github.com/pyrestriker/simp/releases/tag/v0.1.1, with `main` and tag
`v0.1.1` at `6e25f16` (commit `6e25f161cdfb8cb912924eca4956504758ff6a5f`).
Assets (all `state: uploaded`; downloaded copies match these SHA-256 digests):
`SIMP-0.1.1-x86_64.AppImage` (9,218,552 bytes, sha256
`919ecb2c1be2032e8561db8f488605143f1d370c0fcdc28cfe2e12b191a48f26`),
`SIMP-0.1.1-windows-x86_64.exe` (22,655,488 bytes, sha256
`13230b868d5da0cbc89e9417bef73d16a3087c39b0b8cd9196b59d31a0af1cf5`),
`SIMP-0.1.1-plugin.zip` (92,136 bytes, sha256
`8a9bb4a7b0a328f0d71d3835bc28abf9568d9e18b13462ff62d0bd6d4ba56ba8`,
`plugins/simp`, 29 files, top-level `simp/`) and
`SIMP-0.1.1-source.tar.gz` (2,215,180 bytes, sha256
`00fc3cb7ec075b28c19825740600f2962e9c2c798bba7e4f2c076152f38e49b8`,
`git archive` of the tag, 313 tracked files, top-level `SIMP-0.1.1/`).
Earlier release `v0.1.0` (2026-12-29) is at tag `16a0bea`.
Earlier on 2026-12-26, after fixing Vector opaque compositing seams found by a live GUI
check of generator stripes and spots in Pixel and Vector modes: opaque solid
layers resolve the topmost shape per 4×4 subsample and shape coverage is
normalised to the 4×4 subsamples inside the UV chart, so shared face edges and
chart-edge texels keep solid colour with no dotted seams; UV coverage and
chart sample masks now come from one UV rasterization pass. Pixel mode is
unchanged, and Vector UV Editor previews and a brush commit stayed correct.
Earlier on 2026-12-26 generator paint recipes and settings were added for all
77 kinds and the paint code was cleaned up: each has three labelled colours with
recommended defaults and applicable patterns; `mesh.generate` accepts optional `paint_mode` and `paint` (`true`,
`false` or mode/colors/pattern), validates and fails before generating on bad
options, applies Pixel or Vector Base paint to new faces, uses defaults for
omitted colours and pattern, and keeps old paint on append. Solid paint keeps
flat face-region colours; patterned recipes paint smooth shapes across faces in
both modes (Pixel resolves the same 4×4 in-chart subpixel grid as Vector, each
subsample on the face triangle that owns it, including partial-chart border
texels; Vector adds clipped stripe-band and 32-sided round-spot polygons over
opaque base polygons), covered by `paint::generator` tests for multi-colour
faces, antialiasing, outlines, Pixel/Vector parity at full-chart and
partial-chart border texels, shared-edge continuity, solid flat faces and all
77 high-poly kinds within Vector shape limits, plus a
`vector_uvs` append test that checks old Vector shapes and old Pixel texels stay
unchanged and appended Pixel patterns match a standalone generation. The
private `PatternFrame` now lives in `paint/generator.rs`, one triangle helper
and one tracked clipping routine serve both modes, and the unused public
`face_colors` and `has_paint_recipe` helpers were removed. The Generator panel
offers Paint colors, Pixel/Vector mode, labelled colour pickers that reset on
kind change and pattern selection. Core recipe tests, `vector_uvs` command
tests and a headless egui test cover that path. The paint controls now fit at
720x480 and in the 390x844 compact sheet with Paint colors on: the two
checkboxes share a row, the three labelled colour wells share one row of
columns with labels above, row spacing is tighter inside the Generator section,
and the portrait bottom sheet opens taller while Paint colors is on, using the
same `panel_sheet` id in every mode; toggling Paint colors clears the
remembered `panel_sheet` and `paint_uv_sheet` sizes so the new defaults apply.
In Paint mode the UV Editor sheet starts shorter so the viewport and UV Editor
header stay visible. `generator_paint_controls_fit_at_720_and_compact_sheet`
checks there is no clipping, overlap or scroll at 720x480 and 390x844, checks
toggling Paint colors off and on in Model and Paint modes, checks the 390x844
viewport and UV Editor header, and checks all 77 kinds' colour labels and wells
at both sizes. Isolated Xvfb screenshots at 720x480, 390x844 and 390x844 Paint
mode confirmed the rendered controls. Also simplifying the Vector UVs code (shared core shape JSON,
`Shape::input`, shared 256 px thumbnail, shared shelf colour/value/layer/rail
helpers, typed Vector shapes and fills instead of JSON round trips, and core
bounds reuse) and adding the live GUI Vector tools, first-open Pixel/Vector
chooser and UV preview: core `vector_preview_at` preview-copy test, nine
headless egui tests (chooser/Pixel-Vector exclusivity, Shape/Brush/Gradient
commands and live previews, Select/Erase/Pick/Clear/layers, control fit and
hints at 720×480 and 390×844 with UV preview channel and shape-edit refresh, model
viewport tools, shelf shape kinds/sizes/opacity, rail shortcut labels/keys,
Brush/Select drags staying on UV islands, odd polygon edge placement) and a
`paint_ui` unit test for the layer-channel hash. Clippy also caught and fixed a `wrong_self_convention` name
and a manual clamp; audit fixes added the island-only drag filter and the
channel hash. Generator paint recipes and `paint` options in `mesh.generate`
were added for all 77 kinds with three labelled default colours and patterns,
Pixel/Vector face painting, smooth cross-face stripe and round-spot shapes,
append preservation and Generator panel controls (checked by core recipe and
smooth-pattern tests, `vector_uvs` command tests and a headless egui test). A live desktop Xvfb check (1280x800, GL, 2026-12-25) verified
Escape/backdrop chooser cancel, Auto unwrap, Shape/Brush/Gradient/Select/Erase/
Pick, live previews in the UV Editor and model viewport, Escape cancel restore,
channel/layer switches and undo; it found and fixed a stale yellow selection
box during live Select moves and on layer switches (also clearing selection on
layer change). A separate live Xvfb check on the Generator panel confirmed the
Paint colors toggle, Pixel/Vector choice, Leaves/Stem/Blossom pickers, pattern
menu and both Pixel and Vector painted plants shown on the model.
Previously 840 tests passed after adding focused Vector tests: shape/fill/source validation
and gradient interpolation, gradient/coverage/opacity/blend/bleed pixel values,
and the headless egui route test for the Export Vector UVs disabled hint, folder
picker and shared loss warning; the validation test caught and fixed swapped
sin/cos in ellipse/rect bounds. Previously 830 tests passed on 2026-12-24 after the shapes-only Vector UVs core and exports pass and audit
fixes: Vector paint state, `.simp` save/load, 64..=8192 bakes, `paint.mode`
and `paint.shape.*` commands, `io.export_vector_uvs` SVG folder export, shared
preflight Vector rows only for GLB/OBJ/card (Vector UVs keeps editable paint),
rotated ellipse bounds, chosen mode kept across mesh replacement and topology
clear, atomic folder rename over an empty destination, GUI Vector UVs export
button and regenerated docs/ai (83 commands). Live GUI Vector tools/preview
and RX 550/Bevy checks were not run. Previously 818 tests passed after the export-loss cleanup: OBJ writer
returns the files it wrote, `finish_export` holds the shared confirm gate and
receipt, and a literal `--json` CLI parameter value is not treated as the flag;
previously
817 tests passed after adding the shared pre-export loss warning and
`confirm_loss` flow to GLB/OBJ/card exports, plus targeted export-loss tests
after audit follow-ups (the previous 806-test run passed
on 2026-12-24 after adding occlusion and emissive to pixel paint and the
shared GLB/OBJ export path; the earlier 796-test run passed on 2026-12-23
after the timeline marker frame-step and touch pass and the Scrub boss merged
timeline; the earlier 785-test run on 2026-12-22 covered
the bear/cat seed-variation
pass and the quadruped, biped/critter, sea life and plant/tree/fungi
ground/attachment passes; the default parallel run hit a GPU SIGSEGV in
`simp-render` viewport tests that passes serially).
The 2026-12-24 paint PBR pass added pixel paint channels Occlusion and
Emissive (6 channels × 3 layers, legacy 4-channel/12-layer `.simp` load,
18-layer saves), `BakedPaint::{occlusion,emissive}` and `orm_rgba`, GLB ORM
with `occlusionTexture` and sRGB `emissiveTexture`/`emissiveFactor`, OBJ
`map_Ke`/`<stem>_emissive.png` (occlusion GLB-only), viewport occlusion
ambient and emissive lighting, shelf channel buttons with separate Base and
Emissive brush colours plus scalar values, and regenerated docs. GLB tests
cover occlusion-only and emissive-only branches; the preview parity test covers
all six channels. The composite pass stores 18 premultiplied
layer slices in one texture array (19 slices allocated, 18 slots used, so
wgpu-hal GLES keeps a square array a 2D array instead of a cube-map array)
with two texture bindings (below the 16-sampled-texture stage limit); the
19-slice array costs about 89 MB at 1k.
`packaging/smoke-web.py` now expects `meta.layers == 18`; browser smoke and the
standalone Bevy GLB check were not rerun.
The 2026-12-28 Vector paint GPU pass allocates the layer array (19 slices,
18 slots), composite bind group and dab bindings only for Pixel paint
(`PaintGpu.pixel_layers: Option<PixelLayersGpu>`), saving 76 MiB at 1024 px for
Vector docs (`shots/cthulhu-animations.simp`: persistent paint GPU state
89 MiB -> 26 MiB: 12 MiB composites + 1 MiB coverage + 5.2 MiB shader data +
8 MiB bleed scratch; each shader `set_paint` also builds about 1.2 MiB of
transient shape/point/fill/stop/count/tile-list textures). The default-off
`Viewport::set_vector_base_shader(device, bool)` prototype (`vector_base.rs`,
`vector_base.wgsl`, `vector_bleed.wgsl`; pipelines are created on the first
enable) evaluates Vector Base from RGBA32Float shape/point data textures,
fill records (two texels per shape) and gradient stops (`[at, r, g, b]`),
R32Uint tile counts/lists (16 px tiles, cap 64 shapes per tile combined across
all Base layers) and chart sample masks, then 4 bleed passes. Solid, linear
and radial gradient fills use the same fill math as the CPU (gradients clamp
and round interpolated channels to bytes); gradient fills make a layer
non-opaque, so they take the general over-pixel path. Tiles over the cap,
non-Vector paint, malformed stops and texture limits fall back to the CPU
composite. Cthulhu 1024 px comparison: 267 of 1,048,576 texels differ (one
isolated texel max 7, likely a subsample edge flip; all others 1 LSB), CPU
full composite 75-100 ms, shader `set_paint` 12.5-14.3 ms (about the same for
a layer-change rebuild, 83-107 ms on the default path), default small-shape
edit region update 6.6-7.2 ms, shader `try_render` 11.5-12.8 ms steady.
Gradient-heavy artificial test (512 px, 769 shapes, 513 gradients, 2,691
stops, max 13 shapes per tile): 106 of 262,144 texels differ (max 1 LSB, mean
abs diff 0.000102), CPU full composite 26-27 ms, default layer-change rebuild
28 ms, shader `set_paint` 3.1-4.3 ms, shader `try_render` 2.9-3.3 ms, default
small gradient-shape edit region update 0.8 ms; shader state 3.5 MB vs 18 MiB
layer array. simp-render (23 tests, 2 ignored benchmarks) and simp-core
`paint::` (49 tests) passed on 2026-12-28; the full workspace suite was not
rerun and the AppImage was not rebuilt.
The timeline marker pass added `TimelineMarker`/`MarkerTrack`, `.simp`
top-level `markers`, `marker.set`/`marker.remove`/`marker.clear`, Animate
shelf marker controls and cyan timeline flags, and populated
`shots/scrub-boss-animations.simp` with ten `<clip>_start`/`<clip>_stop`
markers. The follow-up marker pass added 24 fps marker frame snapping
(`TIMELINE_FPS = 24`, `timeline_frame_snap`): Set Marker snaps the playhead
and marker, dragging a flag snaps to frames and commits one `marker.set`
undo step (Escape, the on-screen Cancel control, or a browser touch/pointer
cancel interruption cancels), `Marker -1f`/`Marker +1f` step the selected
marker by whole frames, compact marker controls are 36 px tall, and compact
flags use a 12 px grab reach (desktop 7 px). Marker validation now checks
unique names across the whole track, including non-adjacent duplicates.
Cancelled timeline drags ignore the rest of the pointer gesture until
release, and frame snapping uses the last whole frame when a clip ends
between frames so reported frame and time match. Removed redundant
`marker_count` and shared the post-command marker playhead update.
Repeated clicks or taps on a flag shared by markers at one time (within
0.1 ms) cycle through them in name order; the selected marker is used for
hover, dragging, Remove Marker and frame steps, and the status reports its
position when several share a time (`(2 of 3 at this time)`). Animate shelf
Prev Marker and Next Marker buttons jump the playhead between distinct marker
times without moving markers (co-located times count as one stop; first
sorted name selected). Isolated Xvfb `--ui-shot` views of `shots/scrub-boss-animations.simp` in
Animate mode at 1280×800 and 390×844 (resized) showed the marker row, nudge
buttons, cyan flags and `markers: 10`; docs were regenerated
(`docs/ai/TOOLS.json` and `MANUAL.md` list 77 commands).
The procedural generator change gave `leafy_tree` seed-driven branch counts
(4–6), height, spread, angles, forks and leaf settings, strengthened seed
variation across the other 76 kinds, and added
`every_kind_changes_shape_clearly_with_the_seed` (at least 3% average
pairwise change over seeds 0, 1, 2, 7, 42) and
`leafy_tree_seeds_make_different_trees` (also at least 1.2% RMS for every
same-topology seed pair). A follow-up pass strengthened `bear` and `cat`:
body length, width and height, head size and axes, snout/ear size, leg
length, thickness, stance and paws, and tail reach vary with the seed.
`bear_and_cat_vary_body_head_and_limb_proportions` checks 26 seeds at Low
and High, extent and aspect ranges, average pairwise change above 5%, the
closest pair above 2.5%, planted feet (at least 4 parts touch y = 0) and
attached parts (every closed part's bounds overlap another); bare and furred
seed sheets (0-15, 42) and furred closeups were viewed with `simp shot`
after the final fixes. Planted legs settle real vertices through
`Builder::settle_y_since`, and the cat and bear tails anchor with
`Builder::ellipsoid_extent` so faceted bodies still meet them. The same
ground/attachment checks now cover `dog`, `fox`, `koala`, `capybara` and
`quadruped` via `other_quadrupeds_plant_feet_and_keep_parts_attached` (26
seeds at Low and High): four-legged kinds plant at least 4 parts, koala
plants its two hind feet, and every closed part's bounds must overlap another.
Dog, fox, quadruped and capybara legs use `add_planted_animal_leg` (hovering
paws fixed), dog/fox/quadruped tube tails and the capybara tail anchor with
`Builder::ellipsoid_extent`, and the unused `add_animal_leg` helper was
removed. `bipeds_and_critters_plant_feet_and_keep_parts_attached` checks
`biped`, `biped_man`, `biped_woman`, `biped_sasquatch`, `biped_alien`,
`snake`, `spider`, `insect` and `bird` over the shared 26-seed `CHECK_SEEDS`
list at Low and High: two planted parts for bipeds and bird, one for snake
and alien (one to three legs), eight for spider, six for insect, and
overlapping closed-part bounds. Fixed detached sasquatch fur tufts (now based
inside the upper torso), the alien halo orb (now on a thin stalk) and low-poly
eye placement (scaled by `ellipsoid_extent`), detached bird feet, hovering
spider, insect and bird feet (legs settle real vertices through
`Builder::settle_y_since`), and the bird tail base anchor. Seed sheets (0,
1, 2, 7, 42) for sasquatch, alien, bird, spider and insect plus high seed 42
were viewed with `simp shot`. `sea_life_plant_bases_and_keep_parts_attached`
checks `coral`, `shell`, `spiral_shell`, `fish`, `octopus` and `squid` over
the same seeds: at least 1 planted part for coral, shells and fish, 8 for the
octopus arms and 2 for the squid tentacles, plus overlapping closed-part
bounds (a single-part mesh is attached by definition). Fixed the detached
low-poly fish tail by anchoring its base with `ellipsoid_extent`; octopus
arms now end on a shared ground line and settle real vertices with
`Builder::settle_y_since`. Seed sheets (0, 1, 2, 7, 42) for fish and octopus
plus high seed 42 were viewed with `simp shot`.
`plants_trees_and_fungi_plant_bases_and_keep_parts_attached` checks `plant`,
`fern`, `bushy_tree`, `leafy_tree`, `pine` and `mushroom` over the same 26
seeds at Low and High: 1 planted part for plant, trees and pine, 5 for the
five fern fronds, 3 for the three mushrooms, and overlapping closed-part
bounds. Fern fronds and mushroom stems now settle per frond or mushroom
through `Builder::settle_y_since`, fixing hovering bases. Seed sheets (0, 1,
2, 7, 42) for all six kinds were viewed with `simp shot`. Recipe 09 now reports 12 auto bones for its
high-poly biped seed 3, and `shots/tree_grow_build.py` reads the variable
branch/fork count from the generated mesh. The timeline refactor from the previous pass (`TimelineView`,
tight hit bands, zoom 1..16x, clip-edge clamping, offscreen keys neither drawn
nor hit) was rechecked live on isolated Xvfb with a copy of
`shots/tree-grow.simp` at 1280×800 desktop and 844×390 compact: clicking
below the hair row and above the bone row scrubbed without grabbing a key
(desktop 3.46 s / 1.21 s, compact 3.47 s / 1.20 s, 81 hair keys unchanged);
dragging the 1.00 s hair key to 1.30 s snapped and committed `hair.move_key`
with hair 81 → 80 keys, path 81 keys and one undo step; five Zoom In clicks
from 1x reached 16x with Zoom In disabled, five Zoom Out clicks returned to
1x with Zoom Out and Fit disabled; at 16x mid-clip (view 1.875–2.125 s) only
the 1.90–2.10 s keys drew, hovering the 1.90 s key showed `key hair: 1.90 s`,
the left edge had no offscreen 1.85 s key and clicking it scrubbed to 1.88 s;
at clip end 16x (view 3.75–4.00 s) keys at both view edges drew and hovered as
`key hair: 3.75 s` / `key hair: 4.00 s`, and clicking the left edge selected
the 3.75 s hair key on both layouts. The generator panel was also checked live
at 1280×800: all 12 categories in the category menu, Quadruped subtype menu
(Generic, Dog, Cat, Bear, Fox, Koala, Capybara, Snake) with Koala generating
(158 verts, 248 faces, valid), and Biped → Alien generating two visibly
different figures from random seeds (seed 1388750389 tall and thin, 640 tris;
seed 2978930725 squat with a cone head, valid). The earlier live timeline
passes on the same clip covered 1280×800, 720×480, 590×450 and 844×390 for
Set/Remove/Clear Hair Keys, green dots, scrubbing, playback and hair-key drag
commit/Escape cancel. The previous 770-test run on 2026-12-22 covered the
timeline tight-hit-zone and zoom review; the earlier 766-test run on 2026-12-21
covered hair transform keys and Animate hair keyframing, the Bushy/Leafy Tree
generator update and the tree growth proof. The browser demo was rebuilt and redeployed to Preview on 2027-01-02 for
v0.1.1 (`./packaging/build-web.sh`: 9 public files, 13.49 MiB, deploy check ok;
wasm 13,946,389 bytes, sha256
`935275a05d8e057d0d15e16f7bb947aa04876a61bc149680bb17ecb6ee7c2046`; known
harmless wasm warnings for unused `height` in `simp-core` and dead code
`script_command_count`/`visible_faces_for`). Preview `published: true` was
deployed with operation `8707c512-3569-4559-b050-b6ddaa338b83`, requestId
`simp-web-20270102-preview-v0-1-1`, deployed_at
`2027-01-02T03:05:14.670Z`, URL
https://simp-browser-demo-qc2cik-preview.freebuff.site; Production stays
unpublished. `packaging/smoke-web.py` passed locally and against the live
Preview after updating timeline, preset, panel-scroll and Reset Pose
coordinates for the three-lane timeline on desktop, compact portrait and
compact landscape.
`check-web-live.py` passes (HTML, WASM `application/wasm` size/SHA-256 and 6
other files including `favicon.ico` match `dist/web` with deployment
headers). Chrome 159 (Flatpak) loaded the live Preview on 2026-12-29,
requested `favicon.ico` with HTTP 200 `image/vnd.microsoft.icon`, and logged
no page console errors, uncaught exceptions, log errors or failed responses
(the earlier favicon 404 is gone). Chrome 159 (Flatpak)
ran the live Preview Vector Base flow on 2026-12-29 (WebGL 2 via ANGLE/AMD
RADV, GPU Base shader on, reload, reopen: 3,201/3,201/3,200 green pixels,
setting kept, no page console errors). Chrome also opened the saved Vector
model `shots/rocket_snail_v3.simp` on 2026-12-29 with the shader off, on and
off again (36,004 colored viewport pixels, identical viewport pixels, no page
console errors; only favicon 404 and GL ReadPixels driver messages; 1,754
Base shapes, max 29 per 16 px tile under the 64 cap).
`smoke-web.py` passed all 82 `ok:` checks locally and against the live Preview
after updating for the current UI
(first-open Pixel paint chooser,
focused Generator rows, Restore keeping the stored copy until a selection edit,
dragging the Settings shortcut scrollbar to the fixed `Del` row, and compact
Reset Pose coordinates) and adding a browser Fish and Octopus generation
check with exact seed-0 Low additions (+60 vertices/92 faces for Fish, +194/328
for Octopus; the type menu rows are about 24 px apart and short labels only take
clicks over the label, so the check clicks x = width - 200 at y 278 and 302
after the menu opens). It also runs `check_vector_paint_render`: on the cube
fixture it turns on Generator Paint colors, selects Vector mode and generates
the Plant (seed 0, Low), clears the selection, requires at least 1,500
green-dominant viewport pixels (3,212 on local and live runs), checks the saved
ZIP (`paint_mode` vector, vector_version 1, `vector.json` with 100 Base shapes
in the three plant fill colours, no `tex/` layer files, 76 positions/102
faces), then reloads, reopens the saved ZIP and finds the green render again
(3,211 pixels); screenshots 55/56 show the painted Plant before and after
reopen. It also runs `check_vector_tools_render`: in Paint mode it chooses
Vector, clicks the Vector-shelf Auto unwrap button, picks a red swatch in the
shelf colour picker, adds two Shape circles at the cube centre, moves the top
circle right with Select (the lower circle is the move reference), adds a
Gradient on the right side of the face, removes it with Erase (the centre
probe goes from red to clear and red pixels drop by 2,101, checked before
Brush), then drags a Brush stroke on the face. It requires at least 5,000
red-dominant viewport pixels after Select and Erase (25,407 local, 26,347
live; 0 before tools); the saved ZIP has vector metadata, 18-19 solid
`#f75b49` Base circles and no Gradient (19-20 shapes created, ids 1..max
without erased #3, Shape #2 moved 0.051 UV from #1 with the same radius and
fill), no `tex/` files and the 8-position/6-face cube; after reload and reopen
it checks >=5,000 red pixels in the default Model view (25,397 local, 26,334
live), presses 3 to restore the Paint layout and checks red pixels again
(25,398 local, 26,336 live) and the moved-circle probe red; screenshots 57/58
show the moved circles and Brush before and after reopen.
`check-web-live.py` matched HTML, wasm (MIME/size/SHA-256) and all
five other served files with deployment headers (a first check right after
deploy saw a stale cached README, then matched). Its generator check still
accepts a new part that is larger than the model it was added beside (a later
plant seed can have more vertices).
Seed contact sheets for the changed creatures, plants, sea life, tools,
buildings, platforms and furnishings were rendered with `simp shot` and
viewed; every changed kind differs clearly across seeds.
Rendered dog, koala, capybara, cat, bear, fox, biped, sasquatch, quadruped,
carpet and the other furry generators with `simp shot`: dog shows a brown
fur coat, koala a gray coat, carpet a rust shag top with fringe, and eyes and
noses stay visible on the animal and biped faces; every furry kind passes
`simp check` with its fur at Low and High. A clean Xvfb
`--frames 5 --ui-shot` start-screen run at 1280×800
showed the six base shapes plus Generate… and Import, the updated rail
(Cloth/Hair after a separator, Delete (Del)) and the shelf. There is no git
repository; changes stay in the working tree. Scratch files go in `/tmp` and
are removed when done.

AppImage: `./packaging/build-appimage.sh` builds the release binary and writes
`dist/SIMP-0.1.1-x86_64.AppImage` (9,218,552 bytes for the 2027-01-02 release
build, sha256
`919ecb2c1be2032e8561db8f488605143f1d370c0fcdc28cfe2e12b191a48f26`), its `.sha256`
checksum and
`dist/README.md` (copied from `packaging/README.md`). It downloads
appimagetool, linuxdeploy and the type-2 runtime into `target/appimage-tools`
when missing, uses `target/appimage/SIMP.AppDir`, and clears parent AppImage
variables (`OWD`, `APPIMAGE`, `APPDIR`) before running the tools. The AppDir has
the `simp` binary, `simp.desktop`, and 128/256/512 px icons; `AppRun` is a
symlink to the binary with RUNPATH `$ORIGIN/../lib`. Only the 256 px icon is
installed before linuxdeploy so it picks that icon for the AppDir root; 128 and
512 px are added after. X11, Wayland, xkbcommon and GPU drivers stay on the
host: the build host's copies need GLIBC 2.38 while the binary needs only GLIBC
2.35, so bundling them would reduce compatibility. Verified on 2026-12-17:
direct and `APPIMAGE_EXTRACT_AND_RUN=1` launches, `--version`, `cmd`, `run`,
`check`, `--open`, clean-environment Xvfb GUI run, Wayland GUI run under
headless KWin (`--virtual`), CLI `--version`/`cmd`/`run`/`check` in an Ubuntu
22.04 rootfs (glibc 2.35, libstdc++ 6.0.30) with `bwrap`, checksum check, and
`desktop-file-validate`. GUI also passed in the Ubuntu 22.04 rootfs with Xvfb
21.1.4 and Mesa 23.2.1 lavapipe Vulkan: `--frames 5 --ui-shot` and `--open` of
a cube via `APPIMAGE_EXTRACT_AND_RUN=1`. `packaging/check-ubuntu2204.sh`
repeats the rootfs check and writes `target/ubuntu2204-check.png`. Direct FUSE
mount is blocked by `bwrap`, but the runtime found FUSE 3 `fusermount` and
attempted the mount; direct FUSE launch on Ubuntu 22.04 outside `bwrap` was not
tested. Rebuilt on 2026-12-18 with `simp shot`: checksum OK, `--version`,
`run`/`check`/`shot` under unset DISPLAY/Wayland, and `--open --frames 5
--ui-shot` under clean Xvfb all passed (`shot` wrote a 1280×800 PNG).
`packaging/check-ubuntu2204.sh` also passed on this rebuilt AppImage on
2026-12-18 (Ubuntu 22.04.5 rootfs: libc6 2.35-0ubuntu3.8, libstdc++6
12.3.0-1ubuntu1~22.04, Xvfb 21.1.4, Mesa 23.2.1 lavapipe Vulkan): `--version`
printed `simp 0.1.0`, `run`, `check` and `--open --frames 5 --ui-shot` exited 0,
and `target/ubuntu2204-check.png` (1280×800) shows the normal SIMP window and
cube. Rebuilt again on 2026-12-19 after the UI module split (8,129,016 bytes,
sha256 `eb2127f1…ab6b44`): checksum OK, `--version` printed `simp 0.1.0`, CLI
`run`/`check`/`shot` passed under unset DISPLAY/Wayland, clean Xvfb
`--open --frames 5 --ui-shot` passed and the shot shows the usual intact
layout, and `packaging/check-ubuntu2204.sh` passed again on the same rootfs
versions. Rebuilt on 2026-12-19 for manual review after the UI review pass
(including focused Generator, additive/categorized generation, Cloth/Hair
tools, selection conversion, new shortcuts, Animate bone tools and keyframed
paths): 8,239,608 bytes, sha256 `478daeff...cc6072e`; checksum OK, direct
`--version` printed `simp 0.1.0`, `desktop-file-validate` passed, CLI
`run`/`check`/`shot` passed under unset DISPLAY/Wayland, clean Xvfb
`--open --frames 5 --ui-shot` passed and the screenshot shows the current UI
(Cloth/Hair rail tools, Delete (Del) label and cube), and
`packaging/check-ubuntu2204.sh` passed again on the same rootfs versions
(updating `target/ubuntu2204-check.png`). Rebuilt on 2026-12-22 for manual
review after the generator seed-variation, creature and sea life
ground/attachment, and plant/tree/fungi ground/attachment passes: 8,636,920
bytes, sha256 `d441694d...2ce55929`; checksum OK, direct `--version` printed
`simp 0.1.0`, `desktop-file-validate` passed, CLI `run`/`check`/`shot` passed
under unset DISPLAY/Wayland (generating fern, mushroom and `leafy_tree`),
clean Xvfb `--open --frames 5 --ui-shot` passed and the screenshot shows the
current UI and generated shapes, and `packaging/check-ubuntu2204.sh` passed
again on the same rootfs versions (updating `target/ubuntu2204-check.png`).
Rebuilt on 2026-12-26 for the plugin handoff: the 2026-12-22 AppImage was stale
(74 commands, plugin `pending completion`); the new build is 8,854,008 bytes,
sha256 `d0d32c22…f94eb1f`, and its `simp mcp` `list_commands` equals the debug
build with 83 commands and plugin status `supported`. Checksum OK; `simp mcp`
passed when launched through the plugin `mcp.json` command (an AppImage symlink
named `simp` with `APPIMAGE_EXTRACT_AND_RUN=1`) and by direct FUSE launch in a
clean environment: initialize, ping, 5 tools, list_commands (83),
get_command_schema, run_commands (cube + `marker.set`), check_document (cube,
12 tris), undo and error paths, with only JSON-RPC replies on stdout and empty
stderr. Clean-env CLI `run`/`check` and isolated Xvfb `--open --frames 5
--ui-shot` (1280×800 PNG) passed. `packaging/check-ubuntu2204.sh` now also
checks the AppImage `simp mcp` session and passed on the same Ubuntu 22.04.5
rootfs versions (updating `target/ubuntu2204-check.png`). Rebuilt on 2027-01-01 for
manual review from the current working tree: 9,210,360 bytes, sha256
`e56068e8…27fc86de`; `dist/README.md` recopied. Checksum OK, `desktop-file-validate`
OK, direct FUSE and `APPIMAGE_EXTRACT_AND_RUN=1` `--version` both print
`simp 0.1.0`, clean-env CLI `run`/`check`/`shot` passed (1280×800 PNG), MCP
`list_commands` returned 92 commands matching the debug binary exactly, and
isolated Xvfb GUI `--open cube.simp --frames 5 --ui-shot` passed under both GL
and Vulkan with the reviewed screenshots showing the normal UI, cube and full
floor grid. Audit found the Ubuntu Vulkan screenshot had a broken banded grid:
Lavapipe mis-rasterizes `LineList` segments that cross the view frustum, so
`Viewport::render` now clips grid segments to the full clip-space frustum on
the CPU (`clip_grid_line`) and updates the grid vertex buffer per frame; tests
`clipped_grid_lines_stay_inside_frustum` and
`grid_is_visible_across_the_floor_with_default_camera` cover it (grid tests
share pixel-sampling helpers; the per-frame clipped grid length is read
directly instead of stored as a field). Full checks pass (979 tests). `packaging/check-ubuntu2204.sh` now reads the expected
command-id count from `docs/ai/TOOLS.json` instead of a hardcoded 166 (current
build has 92 commands / 184 ids), and passes on Ubuntu 22.04.5 (libc6 2.35,
Xvfb, Mesa lavapipe Vulkan) with the final artifact; `target/ubuntu2204-check.png`
was reviewed and shows the complete floor grid. Ubuntu 22.04 prints harmless
weak `GLIBC_2.39` loader warnings from Rust std's weak pidfd symbols; all steps
pass. Rebuilt on 2027-01-02 for the v0.1.1 release: 9,218,552 bytes, sha256
`919ecb2c1be2032e8561db8f488605143f1d370c0fcdc28cfe2e12b191a48f26`; checksum
OK, `--version` `simp 0.1.1`, `check shots/blurbie-vein.simp` OK,
`desktop-file-validate` OK, and `packaging/check-ubuntu2204.sh` passed on
Ubuntu 22.04.5 (CLI/MCP/GUI; `target/ubuntu2204-check.png` updated).

Painted GLB export check (standalone, not part of the workspace checks):
`tools/bevy_glb_check/run.sh` builds the 1 m painted cube fixture, exports it
with `io.export`, renders it offscreen in headless Bevy 0.20.1 and runs 33
checks (exact fixture counts, metre size, textures and all-face pixels, UVs,
tangents, face colours, bump direction). The crate has its own `[workspace]`
table; its cache is `target/bevy-glb-check` (about 6 GB, first build several
minutes). `--glb <path>` checks an existing export of the same fixture;
`--png <path>` keeps the render. Last run: 33 checks passed on 2026-12-17
(RX 550 Vulkan).

Imposter card WESL check (standalone, not part of the workspace checks):
`tools/bevy_impostor_check/run.sh` exports the recipe 07 4×2 mushroom card
with `io.export_impostor`, verifies the folder and both `impostor.wesl`
copies, builds the exported `bevy_impostor` example, runs its headless
`--check` view at all 16 card check directions in Bevy 0.20.1 and compares
each 256×256 render with the shipped WGSL card at the card gate. Last run:
16 views passed on 2026-12-26 (RX 550 Vulkan; worst mean 1.647/255, worst
high 0.824%). The crate has its own `[workspace]` table; cache is
`target/bevy-impostor-check` or `CARGO_TARGET_DIR`. `--card <dir>` checks an
existing export; `--png <dir>` keeps the renders.

Plugin port verified on 2026-12-25 in this updated SIMP tree: plugin files,
marketplaces, sync script and tests were applied on top of the current
generator paint and vector UV work; `cargo fmt --all --check`, `cargo test -p
simp-tools --offline` (92 unit + 4 export_loss + 3 plugin + 10 vector_uvs
tests), `cargo test -p simp-mcp --offline` (6), clippy on both crates, and
`./packaging/sync-plugin.sh --check` passed; the full workspace suite was
re-run after the later changes and passed on 2026-12-25. Plugin handoff
re-verified on 2026-12-26: root manifests, skill frontmatter and `mcp.json`
match Agent Plugins 1.0 / Agent Skills rules and the Claude Code, Codex, Cursor
and Grok Build docs; `plugins/simp/README.md` now says to put `simp` on `PATH`
and keep `"command": "simp"` instead of writing an absolute path (Agent Plugins
1.0 §7.2.1 allows only a bare executable name or a `./` path inside the plugin
root). Live Claude Code 2.1.358 (temporary `/tmp` install, isolated HOME, local
mock Anthropic endpoint) loaded the plugin by `--plugin-dir`, by a copied
`.claude/skills/simp` folder and by `claude plugin marketplace add <SIMP>` +
`claude plugin install simp@simp`: `/simp:simp` loaded `SKILL.md`, all 5 MCP
tools appeared, and `list_commands` (83, plugin supported), `run_commands`
(cube + `marker.set`), `check_document` (12 tris) and `get_command_schema`
passed. A symlinked `.claude/skills/simp` folder loaded the skill but Claude
Code 2.1.358 rejected `.mcp.json` (link resolves outside the project), so the
README now says to copy the folder (or use `--plugin-dir`/marketplace) and
warns against the symlink; the updated README was copied to the Scrub project
at `Scrub Test/simp/plugins/simp/README.md`. The project-layout test is now
`copied_project_layout_resolves_manifests_skill_and_references` and copies the
folder instead of symlinking it. `plugin_package` (3), `simp-mcp` (6),
`sync-plugin.sh --check` and the full workspace check chain passed; Codex,
Cursor and Grok Build live clients were not tested.

Plugin reference port to Scrub on 2026-12-26: compared the Scrub project's
74-command plugin copy with this 83-command plugin and ported only the changes
that fit Scrub: the skill now says Base uses `color` and the other paint
channels use scalar `value`, and the `paint.stroke`/`paint.fill` schema
descriptions say which channels use `color` and `value` (adapted to base,
roughness, metalness, height). Updated Scrub's `skills/simp/SKILL.md` and
`crates/simp-tools/src/docs.rs`, regenerated its `docs/ai/TOOLS.json` and
`MANUAL.md` with Scrub's debug `simp docs`, and synced its `plugins/simp/`.
Feature-specific material (vector paint, occlusion/emissive, export loss
preflight, six extra commands, recipe 07 loss text) stayed here. Scrub's fmt,
clippy on simp-tools, `cargo test -p simp-tools` (92 unit + 3 plugin) and
`sync-plugin.sh --check` passed; Scrub's tests and sync checks were unchanged.
Also adapted Scrub's hand-owned `docs/ai/CHECKS.md`, which had pre-existing
83-command-only text: 4 paint channels, no export loss preflight or
occlusion/emissive claims, skin/animation export limits, and no `simp cmd
--json` reports; resynced Scrub's plugin.

Skill update and plugin sync to Scrub on 2026-12-28: updated
`skills/simp/SKILL.md` with the leafwing/Cthulhu lessons (budget and
part-count guidelines with reported deviations, script-built package fields
and Base-channel preview, curved wrap guide frames and eye charts, Vector
shape input JSON, world-axis shot view names, thin shells and bowls,
embedded parts and clearance scope, symmetric side-view tips, builder
delivery, no shipped intersection helpers), corrected the rig step to exclude
push/pull (it adds a ring and clears the rig), and corrected the same wording
in `docs.rs`/`MANUAL.md`. Synced `plugins/simp/`. Ported the fitting
77-command Pixel-only lessons to `Scrub Test/simp` (`skills/simp/SKILL.md`
with an advanced-patterns subset, `docs/ai/CHECKS.md` check gaps and budget
wording), synced its plugin and copied it to `Scrub Test/.claude/skills/simp`;
no Vector paint, rig-preservation or 6-channel claims went to Scrub. Main and
Scrub `sync-plugin.sh --check` and `plugin_package` (3 each) passed.

Plugin install in Scrub on 2026-12-29: replaced the older installed copy at
`Scrub Test/.claude/skills/simp` with the updated 83-command plugin from
`plugins/simp` (at that time the same files as release
`SIMP-0.1.0-plugin.zip`; it now also has the 2026-12-29 pose-clearance skill
rule, while the release asset stays at the earlier skill; README with the
current-`simp` requirement and MANUAL with the Settings About links). The
installed copy matches `plugins/simp` byte for byte and is a real folder, not
a symlink; its manifests and reference set checked, and a `simp mcp` session
from `Scrub Test` (with `~/.local/bin/simp` pointing to the release AppImage)
listed 83 commands, returned `paint.shape.add`, ran cube + `marker.set` and
checked the 12-triangle cube. Scrub's own 77-command `Scrub Test/simp` tree and
its `plugins/simp` stayed unchanged (`sync-plugin.sh --check` passes there).
`Scrub Test/README.md` now notes that `.claude/skills/simp/` is the 83-command
plugin and needs the current `simp` build on PATH, while `simp/plugins/simp/`
is the older 77-command plugin.

Pose and clip clearance skill rule on 2026-12-29: `skills/simp/SKILL.md`
(step 5 check gap, step 8 rig/clip rule, "Check hidden geometry" pose bullet,
"Do not" list) and `docs/ai/CHECKS.md` (check gap and sign-off item 6) now
require keeping limbs, hair and held objects out of other geometry in every
pose and clip frame unless the brief specifies that contact or penetration,
with per-frame skinned-mesh crossing/clearance tests because `simp check`
does not pose-test clips. The Cthulhu laugh clip was the named counter-example
(the trident passed through the character's own head); its builder now
enforces per-frame held-trident clearance (see "Chibi pirate Cthulhu asset
and clips"). Synced `plugins/simp`;
`sync-plugin.sh --check` and `plugin_package` passed; copied the updated
plugin files to `Scrub Test/.claude/skills/simp` and updated the plugin note
in `Scrub Test/README.md`. The local `dist/SIMP-0.1.0-plugin.zip` and the
GitHub v0.1.0 release asset were not rebuilt or re-uploaded, so they still
carry the earlier skill.

Plugin and skill sync to Scrub on 2027-01-01: copied the current 83-command
`plugins/simp` tree (painted-face face-control skill rule and updated
generator-paint docs) over `Scrub Test/.claude/skills/simp`; the installed
copy matches root `plugins/simp` byte for byte (real folder, 83 commands,
manifests valid). Ported the painted-face lesson (Pixel-only wording) to
Scrub's bundled 77-command `Scrub Test/simp/skills/simp/SKILL.md`, synced its
`plugins/simp` with its sync script and updated that plugin's README;
`Scrub Test/README.md` now names the painted-face rule in the installed
plugin note. Root and Scrub `sync-plugin.sh --check` and `plugin_package`
(3 each) passed. No code or command reference changed in either tree.

## Files

| File | What it owns |
| --- | --- |
| `README.md`, `LICENSE`, `docs/images/` | Root project README (overview, work modes, build and run for Linux desktop, Windows EXE, AppImage and browser demo, Windows release download, PowerShell/Command Prompt examples, settings path, checksum check, CLI/MCP, cross-build steps and Wine note, CLI and agent tools, docs table, MIT license note), MIT license (Copyright (c) 2026 AcMcCrank), and two README showcase JPEGs copied from shots: `docs/images/rocket_snail.jpg` from `shots/rocket_snail_v4.png` and `docs/images/cthulhu.jpg` from `shots/cthulhu.png`. |
| `crates/simp-app/tests/fixtures/tree-grow.simp` | Tracked copy of `shots/tree-grow.simp` (340,027 bytes, sha256 `4af42f442a70dd89faed111552046a5a0da15bf8e5fb8a29a7bb34430f7952ff`) loaded by the two tree-clip timeline tests in `crates/simp-app/src/main.rs` (`animate_tree_clip_starts_at_full_duration_and_drags_dense_hair_keys`, `timeline_zoom_separates_dense_keys_and_keeps_scrub_and_hair_drag`) so a fresh clone passes them; `.gitignore` un-ignores it. |
| `.gitignore` | Ignores build output (`/target`, tool targets, `/dist`, `/freebuff-sites-build/`, `__pycache__/`), model files and backups (`*.simp`, `*.simp.autosave`, `*.simp.bak`), tool-local state (`/.cloud-attachments/`, `/.freebuff/`) and the local showcase folder `/shots/`; un-ignores `crates/simp-app/tests/fixtures/*.simp`. |
| `crates/simp-core/src/lib.rs` | Crate modules and re-exports (`Hair`, `HairSettings`, `HairTrack`, `HairKeyframe`, `Guide`, `StrokeOptions`, `StrokeDab`, `StrokeTool`, `Falloff`, `Bone`, `Skeleton`, `SkinWeights`, `Rig`, `Influence`, `MAIN_BONES`, `MarkerTrack`, `TimelineMarker`, `MAX_MARKER_NAME_LEN`, `SurfaceCurves`, `SurfaceCurve`, `FaceFrame`, mesh ids/ops). |
| `crates/simp-core/src/curve.rs` | Surface-layer cubic Bezier curves: `SurfaceCurve` (id, one `FaceId`, four face-local control points, `closed`, own `color`/`width` default red `#ff3746` 4 px), `SurfaceCurves` (stable ids, add/add_with_style/add_with_id/add_saved/set_style/remove/clear/validate), `SurfaceCurveStyle`/`SurfaceCurveTrack` document-wide style keys (visible/opacity/color/width, `set_key`, `remove_key`, `move_key`), `FaceFrame` (centroid, first edge `u`, `v = normal x u`) with world/local conversion, sampling for display/picking, and validation that width is 0..=1024 px, points are finite, have length and stay inside one face. No mesh topology changes. |
| `crates/simp-core/src/mesh/mod.rs` | Half-edge `Mesh`, ids (`FaceId`, `EdgeId`, `VertId`, `HeId`), face/edge queries and edits; shading state (`shade_angle_deg`, `set_shade_angle_deg`, `edge_override`, `set_edge_override`, `edge_is_sharp`); `face_parts` (edge-connected island index per face, numbered from 0 by lowest face); `to_triangles` / `to_triangles_visible` (renderer fan with soft normals from `corner_normals_by_half_edge`, optional per-face visibility mask; pre-reserved buffers, one half-edge walk per face) and `try_to_triangles` (ear-clipped flat-normal triangles). |
| `crates/simp-core/src/mesh/ops/` | Geometry operations: `mod.rs` (`Axis`, `OpError`, re-exports), `draw.rs` (`Draw`, `Shape` with sampled cubic `Bezier`, `draw`, `bake_curves` which samples all surface curves first, extends open ends with straight edges to the nearest face border point, splits faces along the curves, changes nothing if any curve fails and leaves the last split selection), `auto_mesh.rs` (`auto_mesh`, `AutoMeshOptions`/`AutoMeshPoly`/`AutoMeshReport`, bridge distance 0.001..=10 default 0.25, Taubin smoothing 1..=8 default 2, inset opening + tube bridging closest facing pair with orientation alignment, touching recessed holes, planar quad/n-gon triangulation cleanup), `bevel.rs`, `extrude.rs`, `inset.rs`, `loopcut.rs`, `mirror.rs`, `pushpull.rs`, `remove.rs`, `slice.rs`, `split.rs`. |
| `crates/simp-core/src/mesh/validate.rs` | `Report` (verts/edges/faces/triangles, boundary/non-manifold/flipped edges, n-gons), `summary()` and `check()` for mesh topology problems. |
| `crates/simp-core/src/check.rs` | `CheckReport` + `check(mesh, hair)` for `simp check`: topology, flipped edges, non-planar faces (2% of face diameter, min 1e-5 m), inside-out (signed volume < 0) and zero-volume closed shells, loose vertices, empty-scene refusal, ear-clipped mesh triangle checks, hair counts, finite values and zero-area triangle counts; `check_with_paint_on`/`check_with_rig_on`/`check_with_rig_file_on` add paint cage validation and rig skeleton/weight checks (bones, weighted/unweighted vertices, bad weight sums, influence lists); `triangle_problems`/`first_triangle_problem` shared with `bake`. |
| `crates/simp-core/src/bake.rs` | Pre-export bake shared by GLB, OBJ and card: `BakedGeometry`, `bake(mesh, hair)` ear-clips mesh faces, applies soft normals from the mesh angle/edge overrides, rebuilds hair ribbons and rejects malformed hair, non-finite geometry and zero-area mesh/hair triangles. |
| `crates/simp-core/src/material.rs` | Shared material defaults: `MESH_BASE_COLOR` (linear RGB), `MESH_ROUGHNESS`, `linear_to_srgb`, `srgb_to_linear`. |
| `crates/simp-core/src/card.rs` | Imposter card bake: `CardSettings` (quick/full presets, views `AXxEL`, cell, `Coverage::{Hemi,Full}`), `CardBake`, software rasterizer over `bake::bake` triangles and hair ribbons, `impostor.json`, `write_dir_with_shader` writing `albedo.png`, `normal_depth.png`, both shaders, README and `bevy_impostor/`; `CARD_OUTPUT_FILES` (11 output paths); mesh colour/roughness from shared material constants (active paint is not baked). |
| `crates/simp-core/src/export_loss.rs` | Shared pre-export loss contract: `ExportTarget::{Glb,Obj,ImpostorCard,VectorUvs}` (`ALL`, `id`, `label`), `ExportContent { mesh, hair, paint, rig, animation, pose }`, `LossItem`, `LossReport::{confirm_required,plain_text,to_json}`, `preflight(doc,target,content)` in fixed order vector items/mesh/baked maps/occlusion/hair/rig/pose/animation, `vector_uvs_available` (`paint.is_unwrapped_vector()`), active Vector rows for unwrapped Vector paint. Card lists mesh, active paint detail/PBR maps (`baked_pbr_maps`), hair, rig, pose, animation; OBJ lists painted occlusion; GLB/OBJ/card list rig, non-rest pose and animation. |
| `crates/simp-core/src/mesh/generate/paint.rs` | Generator paint recipes for all 77 kinds: `GeneratorColorSpec`, `GeneratorPaintSpec`, `GeneratorPattern::{Solid,Stripes,Spots}`, `GENERATOR_COLOR_COUNT = 3`, `paint_spec` and crate-internal `face_base` (face region indices 0 primary, 1 secondary, 2 accent from private `PaintStyle`). Patterns keep recipe order with the first as default; unknown kinds use a neutral three-colour solid fallback. |
| `crates/simp-core/src/paint/generator.rs` | `Paint::paint_generator_faces(mesh, face_start, kind, colors, pattern)` and private `PatternFrame`: validates recipe/pattern/colours/range, fixes bounds and face regions in generated shape coordinates, then paints only new faces in Base layer 0 through split Vector/Pixel helpers. Solid keeps one flat colour per face region. Stripes are six weighted diagonal bands (accent every fourth, secondary every second); spots sit on a 3×3×3 grid with centres 0.36..0.64 and radius 0.34, so spots stay whole inside their cells and never overlap. Pixel resolves the same 4×4 in-chart subpixel grid as Vector, each subsample on the face triangle that owns it, including partial-chart border texels; blended border texels are bounded by the 32-sided round-polygon approximation. Vector keeps opaque base polygons and adds clipped stripe-band, round-spot, checker, scale, wave and chevron polygons over primary faces (atomic `add_shapes`, so a shape limit leaves paint unchanged). One triangle helper and one tracked clipping routine serve both modes. Tests cover smooth multicolour faces, antialiasing, shape counts/outlines, Pixel/Vector parity at every covered texel (border mean and per-pattern max difference), shared-edge continuity, flat solid faces, invalid input, and all kinds at high poly within Vector shape limits; `vector_patterns_keep_solid_colour_across_face_edges` checks every covered solid Vector texel across face and UV chart edges against its topmost shape colour. |
| `crates/simp-core/src/paint/vector.rs` | Shapes-only Vector paint core: `PaintMode::{Unset,Pixel,Vector}`, `VectorPaint`, `VectorLayer`, `Shape`, `ShapeInput`, `ShapeKind`, `Fill`, `GradientStop`, `Value`; strict JSON, validation (shape bounds, polygon 3..=64 simple contour, linear/radial gradients 2..=8 stops, 4096 shapes/layer, 16384/document, monotonic ids), add/update/remove/pick and hit-test helpers, shared 4×4 `SAMPLE_OFFSETS` and `Shape::sample_mask_at`. |
| `crates/simp-core/src/vector_export.rs` | Vector UVs folder writer: `uv_svg` (all ear-clipped UV faces, `viewBox="0 0 1 1"`, `#808080` fill at 0.35 opacity), `layer_svg` (circle/ellipse/rect/polygon, solid and linear/radial gradient defs with `userSpaceOnUse`, rotation transforms, `fill-opacity`, no strokes), export manifest `vector.json`, shared `paint::preview_png_256`, atomic `write_folder` (new or empty folder only; staged sibling rename; returns files in receipt order). |
| `crates/simp-tools/tests/vector_uvs.rs` | Integration tests (11) for Vector UVs: mode lock/unlock, mode survival across mesh replacement/topology clear, and save/load, rotated ellipse acceptance, shape command batch atomicity/undo/pick/check, shared loss reports (Vector UVs omits the three Vector loss rows) and confirmed GLB/OBJ/card/Vector UVs exports, bake resolution and Pixel override refusal, SVG/manifest/preview contents. |
| `crates/simp-core/src/mesh/selection.rs` | `Selection`, `Mode` (vert/edge/face/object), `Selection::convert_mode` (edge↔face↔vertex expansion, Object expands to whole linked pieces), `Selection::pieces_of` (whole pieces of many faces in one pass over `face_parts()`; used by Object box select, Grow, Linked and convert), `covers_all_vertices` and selection mutations/queries; selection *commands* live in `simp-tools`. |
| `crates/simp-core/src/mesh/primitives.rs` | Cube, plane, cylinder, cone, icosphere and quad-sphere primitives; `by_name` (low) and `by_name_with_poly(name, size, PolyCount)` (high: plane 4x4 grid, cylinder/cone 32 sides, icosphere subdivision 2, quadsphere subdivision 3, cube unchanged). |
| `crates/simp-core/src/mesh/generate/` | Category modules split from one file: `mod.rs` (`Rng`, dispatch, public API), `builder.rs` (shared `Builder`, `signed_volume`, `triple`, plus `position_count`, `settle_y_since` and `ellipsoid_extent` for grounding and anchoring generated parts), `plants.rs`, `trees.rs`, `fungi.rs`, `sea_life.rs`, `creatures/{mod,bipeds,quadrupeds,critters}.rs`, `platforms.rs`, `rocks.rs`, `tools.rs`, `buildings.rs`, `office.rs`, `interior.rs`, `everyday.rs`, `fur.rs` and `tests.rs`; the split kept shapes identical, then `bear` and `cat` got wider seed variation and cat, bear, dog, fox, quadruped and capybara feet use `add_planted_animal_leg`; cat, dog, fox and quadruped tube tails and bear and capybara ellipsoid tails anchor with `ellipsoid_extent` to stay attached. Deterministic procedural generator: `PolyCount::{Low,High}` (`low` default, `high` doubles tube/cone sides, adds one ellipsoid subdivision, doubles shell ribs), `KINDS` (77 kinds: the 18 original kinds with `bushy_tree` for the old `tree` which stays an alias and `leafy_tree`; biped subtypes `biped_man`, `biped_woman`, `biped_sasquatch`, `biped_alien`; quadruped subtypes `dog`, `cat`, `bear`, `fox`, `koala`, `capybara` (`snake` is also a quadruped subtype kind); Platforms `platform`, `stepped_platform`, `ramp_platform`, `round_platform`, `floating_platform`, `bridge_platform`; Rocks & minerals `rock`, `boulder`, `crystal_cluster`, `gem`, `geode`, `ore_cluster`; Tools `hammer`, `wrench`, `screwdriver`, `saw`, `axe`, `shovel`, `pickaxe`; Buildings `house`, `cabin`, `shed`, `tower`, `shop`, `barn`; Office `desk`, `office_chair`, `filing_cabinet`, `computer`, `printer`, `bookshelf`, `desk_lamp`; Building interior `door`, `window`, `stairs`, `fireplace`, `kitchen_counter`, `bed`, `sofa`, `carpet`, `wall_lamp`; Everyday items `mug`, `plate`, `book`, `lamp`, `clock`, `bucket`, `backpack`, `umbrella`), `GeneratedAsset { mesh, hair }`, `generate_asset(kind, seed, size, poly)`, `generate(kind, seed, size)` (low), `generate_with_poly(kind, seed, size, poly)`, closed-part builders (`add_tube`, `add_ellipsoid`, `add_cone`, `add_diamond`, `add_shell`, `add_box`, `add_block`, `add_rock` jittered icosphere, `add_gable`), ground/scale/check validation, core tests. Every generator includes ellipsoid, tube, cone or rock parts so High is denser than Low; seeds change shape, proportions, details and, where applicable, part counts for every kind, not only small jitter (`every_kind_changes_shape_clearly_with_the_seed` requires at least 3% average pairwise change over seeds 0, 1, 2, 7, 42 and at least 1.2% RMS for every same-topology pair), and `biped_alien` varies them widely (height/width, head shape, eyes, antennae, uneven limbs). `bear` and `cat` vary body length, width and height, head size and three axes, snout and ear size, leg length, thickness, stance and paws, and tail reach with the seed (`bear_and_cat_vary_body_head_and_limb_proportions` checks 26 seeds at Low and High, extent/aspect ranges, average pairwise change above 5% and closest pair above 2.5%). `leafy_tree` builds a bare trunk with four to six branches, forks and a top leader; branch count, trunk height, branch angles, spread, forks and leaf length, curl, roughness, stiffness and tint follow the seed (`leafy_tree_seeds_make_different_trees` checks branch count, crown spread and leaf length vary), then grows 96 Hair `Leaves` guides on branch-end faces through `Hair::grow` and checks them with the mesh. Furry kinds (`biped`, `biped_sasquatch`, `quadruped`, `dog`, `cat`, `bear`, `fox`, `koala`, `capybara`) grow a `Fur` coat on faces that do not look down at the ground (tiny faces skipped); `carpet` grows `Fur` on its top face. `Builder::add_bare_spot` marks eye and nose regions: `fur_hair` skips faces whose centre is inside a spot and drops roots inside it so faces stay readable. `biped_man`, `biped_woman` and `biped_alien` stay bare; `carpet` is the only furnishing/everyday kind with fur. Low and High fur passes check (`furry_generators_grow_clean_fur_coats_and_carpet_hair`, which also covers a bare-spot mask). |
| `shots/generator/` | 17 existing full-window 1280×800 generator screenshots (one per old kind, tree.png predates the Bushy Tree rename; the new Leafy Tree proof is `shots/tree-grow.png`). |
| `shots/tree_grow_build.py` | Reproducible Leafy Tree growth proof builder: runs `mesh.generate leafy_tree` seed 7 / size 1 / low through the CLI, reads the trunk, branches, forks and leader from the generated mesh (branch/fork count follows the seed), adds a component rig with weights, 4 s growth keys for trunk, branches, forks and leader (posed heads track parent scale), camera keys and hair keys that grow the 96 leaf guides from 0.0001 to 1 after branches and forks finish. With the current seed 7 output it writes `shots/tree-grow.simp` (158 verts, 240 faces, 96 leaf guides, 10 bones; check clean), `shots/tree-grow.mp4` (24 fps, 4 s, 96 frames, 1280×800 H.264) and `shots/tree-grow.png` (labeled 6-panel proof with an empty 0 s start). `--render` runs `simp shot`, ffmpeg and Pillow. The checked-in `shots/tree-grow.simp` predates the seed-variation generator (185 verts, 12 bones) and was left untouched. |
| `shots/mihao_build.py` | Reproducible builder for the Mihao Cat soup-morph scene: writes `shots/mihao-soup.simp` (painted ZIP, 6074 verts, 7988 faces, 34 parts, 128 px palette texture, cat face with white brows and closed eyes, turned lacquer/gold pedestal, blue soup bowl, 6-bone rig, 4 s camera/bone/visibility keys). `shots/mihao-soup.mp4` is the 24 fps 1280×800 render and `shots/mihao-soup.png` is the labeled 4-panel proof. |
| `shots/scrub_boss_build.py` | Reproducible Scrub boss builder: writes the rigged undead reindeer `shots/scrub-boss.simp`, five clip documents (`-walk`, `-run`, `-charge`, `-slam`, `-rear`) and the merged timeline `shots/scrub-boss-animations.simp`. Procedural skull, 3-layer red eyes, faceted crystal antlers, exposed ribs/spine, layered hide strips; 24-bone rig with normalized weights; shared `motion_table`/`pose_gait` driver for walk/run/charge, IK-planted gallop for run/charge, and keyed slam/rear clips at 24 fps. The merged document shifts each clip by `GAP_FRAMES = 1` frame so camera keys do not collide and stores the clip table in `doc.json` as top-level `animation_clips` (`fps`, `gap_frames`, `note`, per-clip `name`, `start_frame`, `end_frame`, `start`, `end`, `duration`, `loop`) plus top-level `markers` (`<clip>_start`/`<clip>_stop` at each clip `start`/`end`, checked by `verify_merged`); `CLIP_SHEETS` drives the contact-sheet layout. `--render` writes `shots/scrub-boss.png`, per-clip contact sheets and 1280×800 H.264 MP4s and runs `simp check --json` on every document. |
| `shots/scrub-boss*.simp`, `.mp4`, `.png` | Scrub boss deliverables: rigged rest asset (3.000 m, 3,538 verts, 6,532 tris, 24 bones, 136 parts), five animation clips (walk 1.25 s loop, run 0.75 s loop, charge 1.0 s loop, slam 2.5 s, rear 2.417 s), merged `scrub-boss-animations.simp` (194 frames / 8.083333 s at 24 fps; 195 keys/bone; `animation_clips` segment table; ten `<clip>_start`/`<clip>_stop` markers), six-panel preview sheet, five labeled contact sheets and five 24 fps MP4s. |
| `shots/rocket_snail.*` | Rocket-powered snail built from the written description only (no platform, upright planispiral shell equal on both sides, closed and slightly inset centre, two side rockets with nose cones, engine bells and emissive flames): `shots/rocket_snail.simp` (1024 px, 4 paint layers, 1576 faces, 1314 verts, 2840 edges, 2528 tris, 1.96 × 2.17 × 2.62 m, check clean: 16 n-gons, 0 topology problems, 0 paint UV problems), `shots/rocket_snail.json` (435-command recipe: 124 geometry + `paint.unwrap` 1024 + 306 fills + 4 strokes with 64,807 dabs), `shots/rocket_snail.png` (3/4 view) plus `rocket_snail_{front,back,side,top,bottom}.png` (900×900 cropped renders) and `shots/rocket_snail_check.json`. Replaced the earlier `shots/snail_ferry.*` attempt. |
| `shots/rocket_snail_v2.*`, `shots/rocket_snail_compare_*.png` | Second rocket-snail model (sculpt + face group + vector paint) beside `shots/rocket_snail.*`: `shots/rocket_snail_v2.simp` (vector paint mode, 1024 px, 6 layers, 4388 shapes, 1576 faces, 2528 tris, 1.96 × 2.05 × 2.62 m, check clean), `shots/rocket_snail_v2.json` (161-command recipe: 133 geometry + `paint.unwrap` vector 1024 + 6 `paint.set` + 21 `paint.shape.add`; 234-face belly group flattened with 8 sculpt strokes / 128 dabs), `shots/rocket_snail_v2.png` plus `rocket_snail_v2_{front,back,side,top,bottom}.png` (900×900), `shots/rocket_snail_v2_atlas.png` (512 px base-colour bake), `shots/rocket_snail_compare_{iso,front,back,side,top,bottom,zoom}.png` (old left, new right; `.jpg` copies of `iso` and `zoom` are the doc images, since those PNGs pass the 768 KB attach limit) and `shots/rocket_snail_v2_check.json`. |
| `shots/rocket_snail_v3.*`, `shots/rocket_snail_v3_build.py` | Third rocket-snail model (mesh-wrapped body, one body UV chart, vector paint): `shots/rocket_snail_v3_build.py` builds `shots/rocket_snail_v3.simp` from `shots/rocket_snail_v2.simp` (same nine sphere centres/radii, smooth union K 0.12, soft sole cut at y = 0.43 with K 0.06; one closed body mesh of 24 segments × 32 rings + 2 poles = 770 verts, 1536 tris, mapped to one cylindrical chart [0.012,0.012]..[0.612,0.523], seam under belly centre, V tail pole to head pole; v2's 112 scene charts repacked at scale 1.00; 18 whole 32-gon coral spots, 2 analytic pale belly bands and tail cap pieces). `shots/rocket_snail_v3.simp`: vector paint, 1024 px, 18 layers, 6 channels, 2781 shapes (base Body 31 / Shell 1291 / Rocket parts 432, roughness 857, metalness 136, emissive 34), 2392 faces, 3344 tris, 1706 verts, 1.96 × 2.05 × 2.62 m, check clean. Files: `shots/rocket_snail_v3_check.json`, `shots/rocket_snail_v3_atlas.png` (512 px base-colour map), `shots/rocket_snail_v3.png` + `rocket_snail_v3_{front,back,side,top,bottom}.png` (900×900), `shots/rocket_snail_v3_compare_{iso,front,back,side,top,bottom,zoom}.png` (old v1 left, v3 right; doc uses `.jpg` copies of `iso` and `zoom`), `shots/rocket_snail_v3_body_before_after.{png,jpg}` (v2 left, v3 right); doc artifact "Rocket snail side-by-side" revision 5. |
| `shots/rocket_snail_v4.*`, `shots/rocket_snail_v4_build.py` | Latest rocket-snail model (wrapped body + foot frill): `shots/rocket_snail_v4_build.py` reads `shots/rocket_snail_v3.simp` and imports the v3 builder helpers; adds one closed thin frill shell around the foot (root ring at y = 0.60 m inside the lower body flank, 168 segments × 7 rows, 24 scallops, reach 0.08–0.17 m, hem y = 0.45–0.53 m, 1.8 cm thick; 2,688 verts, 5,376 tris, y 0.451–0.600, 0.09 m clear of the rockets, 0 self-intersections, checked in the builder), its own UV chart 0.59 × 0.021 at [0.311,0.872]..[0.901,0.893], base rect `#c3e9df` and roughness 0.55 rect. `shots/rocket_snail_v4.simp`: vector paint, 1024 px, 18 layers, 6 channels, 2783 shapes (base Body 32 / Shell 1291 / Rocket parts 432, roughness 858, metalness 136, emissive 34), 7768 faces, 8720 tris, 4394 verts, 1.96 × 2.05 × 2.62 m, check clean. Files: `shots/rocket_snail_v4_check.json`, `shots/rocket_snail_v4_atlas.png`, `shots/rocket_snail_v4.png` + `rocket_snail_v4_{front,back,side,top,bottom}.png` (900×900), `shots/rocket_snail_v4_compare_{iso,front,back,side,top,bottom,zoom}.png` (v1 left, v4 right; doc uses `.jpg` copies of iso/zoom), `shots/rocket_snail_v4_frill_before_after.{png,jpg}` (v3 left, v4 right; iso/side/bottom crop rows), `shots/rocket_snail_v4_frill_closeup.png`; doc artifact "Rocket snail side-by-side" revision 7; v3 files untouched. |
| `shots/leafwing_serpent.*`, `shots/leafwing_serpent_build.py`, `shots/leafwing_serpent_seed.*` | Leafwing pincer serpent, second revision (built from the user's description and pencil sketch with the advanced patterns; revised to match the sketch's side view): `shots/leafwing_serpent_seed.json` (cube + `paint.unwrap` vector 1024) makes `shots/leafwing_serpent_seed.simp`; `shots/leafwing_serpent_build.py` reads the seed and writes `shots/leafwing_serpent.simp` (ZIP `doc.json`, `meta.json`, `vector.json`, 256 px atlas `preview.png`; vector paint, 1024 px, 18 layers, 6 channels, 649 shapes: base 622 / roughness 27, 1,438,773 bytes). 27 closed triangle parts: 38-station × 12-side snake body on one wrap chart (`u` 0 ventral seam, per-station guide vectors keep the belly on the OUTER side of the loop: top-back of the tail bend, back down the left side, down at the bottom, front at chest/throat; arc 5.528 m, mean perimeter 1.429 m, chart 0.114 × 0.440) with cream belly strip, 19 plate lines, flank/dorsal spots, 2 neck rings; socket ellipsoid; closed thick hooded eyelid shell (cap 58° around up-back, rim 0.53 m, pole 0.72 m, rolled lip, inner gap 0.022 m to the eye); giant eye R 0.415 on a radial chart (gaze 9° to −X, iris half-angle 34°, slit pupil, 15 branching red veins on the sclera); 2 big body leaf-wings (base [±0.12, 1.21, 0.41], 1.55 × 0.92 m, net of 59 pale scale rings on the top face, jagged dark upper-margin band, veins) + 2 head leaf-wings (1.22 × 0.48 m; the right leaf is a little more upright and forward (base [0.11, 2.01, 0.80], dir [0.36, 0.90, -0.24]) and the left a little more swept back (dir [-0.32, 0.82, -0.48]), so both tips and a strip of the far blade read apart in the side view); asymmetric swept upper beak (10 stations, tall top, flatter palate, hooked brown tip at y 0.79, z 2.76) + closed thin toothed bowl lower beak (23 × 8, 0.755 m deep, 11 teeth per rim) + dark mouth corner blob + curling tongue; 2 arms with big claw mitts held beside the beak bowl (palm centre [±0.40, 0.57, 0.80], 0.30 × 0.26 × 0.36 m, 2 fingers of 0.39 m arc + thumb spur, pale tips); tail pincer (palm 0.33 m, 2 curved fingers, palm spike horn); 9-lobe closed thick spiky ruff (centre [0, 1.085, 0.35], 54 × 4 rows, 0.030 m thick, reach 0.05 + 0.21·spike, drop 0.04 + 0.23·spike, spike power 1.3, phase 10° so lobes sit at front and valleys at the arms; teal outer #27877a, dark inner skin #16524a, pale tip band only on the hem edge v 0.46-0.50). Builder checks: topology, 0 self-intersections per part, clearances (min 0.0217 m eyelid–eye, 0.0266 m ruff–arms, 0.0272 m left head wing–eyelid, 0.0301 m tongue–bowl, 0.0326 m ruff–body wings, 0.0535 m right head wing–eyelid; finger tip gaps 0.20 m claws / 0.235 m tail), grounding, atlas packing 62.0% used, shape limits. `simp check --json`: ok true, 3,902 verts, 7,700 faces, 11,550 edges, 0 boundary/non-manifold/flipped/non-planar/inside-out/zero-area/loose, 0 paint UV problems, `dimensions` 1.29 × 3.05 × 5.08 m, `bounds_min` y 0, `ngons` 0. Files: `shots/leafwing_serpent_check.json`, `shots/leafwing_serpent_atlas.png` (512 px), `shots/leafwing_serpent_{iso,left,front,back,top,bottom}.png` (1280×800, all viewed), labeled `shots/leafwing_serpent_sheet.png` 3×2 contact sheet. 7,700 tris is above the 4,000-tri character guideline and below the 8,000 high-poly cap; 27 parts is above 4–12 (reported deviations). |
| `shots/cthulhu.*`, `shots/cthulhu_build.py`, `shots/cthulhu_anim.py`, `shots/cthulhu_sculpt.json`, `shots/cthulhu_seed.{json,simp}` | Chibi pirate Cthulhu and its 5 animation clips (see "Chibi pirate Cthulhu asset and clips (2026-12-27)"): `shots/cthulhu_build.py` builds 104 closed parts (30,216 tris, 4.000 m, 47-bone rig, 15,310 influences), runs a `sculpt.stroke` pass, paints 1024 px Vector paint (2,643 shapes, 6 channels x 3 layers) and writes `shots/cthulhu.simp`; `shots/cthulhu_anim.py` (rig, FK, deform, grounding, poses, clips, merged timeline) then makes `shots/cthulhu-{idle,laugh,jump,swing,faint}.simp` and `shots/cthulhu-animations.simp`, with a per-frame held-trident clearance check. Renders: `shots/cthulhu.png` (6 panels), `shots/cthulhu-<clip>.{png,mp4}` (1280x800, 24 fps), `shots/cthulhu_atlas.png`. |
| `crates/simp-core/src/mesh/poly.rs`, `triangulate.rs` | Polygon round-trip (carries and remaps shading metadata) and ear-clipping triangulation. |
| `crates/simp-core/src/smooth/` | `mod.rs` re-exports; `normals.rs` soft corner normals by angle/override with `corner_normals_by_half_edge` and `corner_normals`/`corner_normals_with_angle` (16 focused tests total across `smooth/`); `taubin.rs` λ 0.5 / μ −0.53 area-weighted smoothing; `subdiv.rs` Catmull-Clark whole/selection, `Tessellation`, `SubdivTarget`, `MAX_SUBDIV_LEVEL = 3`, face cap 262,144. |
| `crates/simp-core/src/tri.rs` | Renderer triangle buffers `TriMesh`. |
| `crates/simp-core/src/cloth/` | Cloth `convert`, `settle`, setup, solver, collision cache/contacts, tests. |
| `crates/simp-core/src/hair/mod.rs` | Hair layer, `HairSettings` (`model: HairModel::{Strands,Patches,Fur,Leaves,Feathers}`, `stiffness` 0..=1 default 1.0), guides, seeded Grow, stiffness droop and per-model ribbon build, `set_settings`, `stroke` grooming, stroke types/constants, `transform` and root-relative `transformed_about_roots` (rotation/scale about each root, translation moves roots, width scales by the geometric mean of scale axes). |
| `crates/simp-core/src/hair/keyframe.rs` | `HairKeyframe { time, translation, rotation, scale }`, `HairTrack` (sorted keys, set/replace within 1e-4 s, remove/move within 0.05 s, clear, end_time, linear/slerp sample, validate), `HairKeyError`; keys apply each transform about every guide root; 3 unit tests. |
| `crates/simp-core/src/hair/tests.rs` | Core hair tests: Grow, ribbons, settings resample/scale, Comb/Clump/Trim, smooth, symmetry, validation. |
| `crates/simp-core/src/rig/mod.rs` | Core Animate rig model: `Rig` (skeleton + weights with matching bone count, `auto_bone`, `assign_distance_weights`, `skin_matrices`, `deform`, `transform_rest`, `validate(vertex_count)`), `RigError`, `MAX_BONES` 256, `MAX_INFLUENCES` 4, `WEIGHT_SUM_TOLERANCE` 1e-4, `MAIN_BONES` (17 main names with `HIPS` ... `FOOT_R` constants), re-exports. |
| `crates/simp-core/src/rig/skeleton.rs` | `Bone` (name, parent, rest head/tail, length, direction), `Skeleton` (one tree/one root, add/move/reparent, `is_connected`, connected `edit_bone_connected` with `BoneEditPart::{Head,Tail,Whole}`, `JOINT_EPSILON` 1e-4, find/children/is_ancestor, validation, `rest_world` +Y along bone, `rest_local`, `inverse_bind_matrices`), `SkeletonError`, `MIN_BONE_LENGTH` 1e-6; rest checks reject non-finite endpoints, extents or lengths; validation tests. |
| `crates/simp-core/src/rig/weights.rs` | `Influence`, `SkinWeights` (fixed 4 slots per vertex, `new(vertex_count, bone_count)`, slice-indexed weights/weight_for that panic out of range, normalized `set_weights` dividing by the sum for subnormal safety, one-bone `set_bone_weight` paint semantics, `push_vertex` atomic append, `set_bone_count`, `validate`), `WeightError`, `WeightDab`, `WeightPaintMode::{Paint,Erase}`, `paint_weights` brush (smooth sphere falloff, normalized edits, erase never drops a vertex's last bone), `WeightPaintError`, storage validation tests. |
| `crates/simp-core/src/rig/auto.rs` | `auto_bone(mesh)`: picks Y for upright models (Y extent >= half the largest extent) or the longest side, finds a radial body core, places `hips`/`spine`/`chest`/`head`, groups protrusions into axial/lateral extremity chains (2 segments for long limbs, `upper_arm_l/r`/`forearm_l/r` for arms) that start at their parent tail, validates the tree; `AutoBoneError`; `distance_weights(skeleton, positions, power)`: four nearest bone segments by inverse-distance falloff, normalized, power 1..=8 default 4. |
| `crates/simp-core/src/rig/pose.rs` | `BonePose { translation, rotation, scale }`, `Pose` (local delta rotations/translations/scale, Euler XYZ degrees, `set_scale` positive finite components, `rotate_bone_world` about the posed head preserving local translation, `translate_bone_world`, `world_matrices`, `skin_matrices` = world pose × inverse bind, `deform_positions`), `PoseError` (including `NonFiniteScale`). |
| `crates/simp-core/src/rig/keyframe.rs` | Keyframed bone paths: `BoneKeyframe { time, position, rotation, scale }` (model-space head plus local delta rotation and scale), `BonePath` (sorted keys, linear position/scale and slerp rotation sample), `Animation` (per-bone paths, `set_key_pose`, `set_key_pose_scale`, `remove_key`, `move_key`, `clear_path`, `sample_keyframe`/`sample_pose`/`sample_pose_scale`, `apply` solves local pose translations and applies rotations and scales, `validate`, `remove_bone`), `AnimationError` (including `MissingKey`, `InvalidScale`), 6 unit tests. |
| `crates/simp-core/src/rig/presets.rs` | Animation presets: `AnimationPreset::{Idle,Walk,Run,Talk,Wave}`, `ALL`, `name`/`label`/`from_name`, `duration()` (Idle 2.0, Walk 1.0, Run 0.6, Talk 2.0, Wave 1.2 s), `build(&Skeleton)` and `replace(&Skeleton, &mut Animation)`, `PRESET_SAMPLE_COUNT` 8 (9 keys per bone, last key reuses phase 0 for an exact loop), `PresetError` (EmptySkeleton/Skeleton/Pose/Animation); keys ordinary main-bone paths only, skips missing main bones, keys root/hips for the bob, Wave uses the right arm chain with left fallback, converts world rotations to local deltas with rest frames, leaves old animation unchanged on replace error; 7 unit tests. |
| `crates/simp-core/src/rig/tests.rs` | Core rig tests: main names, tree build/query/edit/errors, bone cap, rest/local/bind transforms, weight normalize/order/subnormal/errors, out-of-range lookup panic, one-bone painting, bone count changes, unweighted validation, Rig count sync and mesh vertex check, auto-bone body/arm detection, distance weights, weight brush paint/erase, pose deformation and inheritance, whole-object transform of rest bones. |
| `crates/simp-core/src/rig/procedural.rs` | Procedural bone animation model: `ProceduralAnimation::{Round,Shuffle,Wiggle}`, `RoundPath` (closed Catmull-Rom loop, editable curvature points, `set_curvature_points`/`set_point`/`reset_points`, size/direction/tilt, speed/duration, `RoundPhase` with `PhaseRole::{Primary,Alternate}`, `alternate_by`, `offset`, `sample_selection`), `ShufflePath` (end-to-end ping-pong along normalized direction, rotation around direction, length/speed/duration, straight preview, `SWIRL_PINK` helix `swirl_points` with `swirl_radius`), `Wiggle` (per-bone XZ ellipse paths with phase spread across selection, `individual_paths`, width/length/duration/speed), `BoneMotion { bone, translation, rotation }`, skeleton-anchored `model_path_for_bone`/`individual_model_paths`/`sample_skeleton` (validates bone indices/duplicates; `Rig::sample_procedural`/`procedural_path` bridge), animated `swirl_points_at`, safe non-finite time handling, `ProceduralError`, validation and 15 focused tests. |
| `crates/simp-core/src/sculpt/mod.rs` | Fixed-topology sculpt core: six brushes (`Brush`), `SculptOptions`, `MaskOptions`, `SculptDab`, falloff curves, pressure, X/Y/Z symmetry (1e-5 snap), soft selection over vertex/face selection, per-vertex mask paint/erase (`stroke`, `paint_mask`), core tests. |
| `crates/simp-core/src/history.rs` | Undo/redo stack with cap. |
| `crates/simp-core/tests/` | `m1.rs`, `m2b_acceptance.rs`, `props.rs`, `spikes.rs`: milestone, acceptance, property and spike tests. |
| `crates/simp-core/src/camera.rs` | Keyed orbit camera track: `CameraKeyframe { time, target, distance, yaw, pitch }`, `CameraPose` (default target 0, distance 3, yaw 0.7, pitch 0.5, matching `OrbitCamera::default`), `CameraTrack` (`set_key` replacing within 0.0001 s, `remove_key` nearest within 0.05 s, `clear`, linear `sample` with end holds, `end_time`, `validate`), `CameraError`; distance 0.2..=200 m, pitch -1.55..=1.55 rad, finite times >= 0; 4 unit tests. |
| `crates/simp-core/src/visibility.rs` | Keyed part visibility: `PartVisibilityKey { time, visible }`, `PartVisibilityPath { part, keys }`, `PartVisibility` (`set_key` discrete key replacing within 0.0001 s, `remove_key` nearest within 0.05 s, `clear_part`, `clear`, `is_visible` default true before the first key and step-held after each key, `end_time`, `validate(part_count)`), `PartVisibilityError`; 3 unit tests. |
| `crates/simp-core/src/marker.rs` | Named animation timeline markers: `TimelineMarker { time, name }`, `MarkerTrack` sorted by time then name (`markers`, `is_empty`, `end_time`, `marker`, `set_marker` moves an existing name, `remove_marker`, `nearest(time, tolerance)`, `remove_nearest`, `clear`, `validate` checks every time/name plus sorted order and unique names across the whole track (including non-adjacent duplicates), raw `from_markers` for file records), trimmed unique names 1..=64 chars (`MAX_MARKER_NAME_LEN`), times 0..=600 s (`MAX_MARKER_TIME`), `MarkerError` (`NonFiniteTime`, `NegativeTime`, `TooLongTime`, `EmptyName`, `UntrimmedName`, `NameTooLong`, `InvalidOrder`) and 3 unit tests. |
| `crates/simp-core/src/io.rs` | `.simp` JSON (`VERSION = 1`) with optional `hair`, shading (`shade_angle_deg`, `sharp_edges`, `smooth_edges`), tessellation preview (`tessellation_level`, `tessellation_target`), optional per-vertex `mask` (0..=1, vertex count checked on save/load), optional `rig` (`RigFile`: bones + one influence list per vertex; unweighted vertices and weight sums not 1 refused on save/load), optional `pose` (`PoseFile`: quaternion/translation/scale per bone; missing `scale` defaults to `[1,1,1]`), optional `animation` (`AnimationFile`: keyed bone head paths with rotation and scale; missing `scale` defaults to `[1,1,1]`), optional `hair_animation` (`HairAnimationFile`: keyed hair transforms with time/translation/rotation/scale, defaults identity rotation/unit scale, validated on save/load), optional `camera` (`CameraFile`: keyed orbit target/distance/yaw/pitch) optional `part_visibility` (`PartVisibilityFile`: part visibility keys validated against the mesh island count) and optional `markers` (`MarkersFile`: sorted `TimelineMarker` list, unique trimmed names 1..=64 chars, times 0..=600 s; untrimmed, unsorted, duplicate or out-of-range records are refused on save/load and by `load_for_check`); validation on save/load; optional `surface_curves` (`SurfaceCurveFile`: id, face, four local points, `closed`, own `color`/`width` with old-file defaults `#ff3746`/4 px, validated on save/load) and optional `surface_curve_animation` (`SurfaceCurveAnimationFile`: document-wide style keys with visible/opacity/color/width validated on save/load and in `load_for_check`), `with_mask`, `with_rig`, `with_animation`, `with_hair_animation`, `with_camera`, `with_part_visibility`, `with_markers`, `with_surface_curve_animation`, `load_with_tessellation`, `load_with_sculpt`, `load_with_paint_and_rig`, `load_with_paint_and_rig_and_markers`/`load_with_paint_and_rig_bytes_and_markers` (return `RiggedParts` + `MarkerTrack`; older loaders drop markers after validation), `load_for_check` (raw rig for checks); `RiggedParts` is a named struct with `mesh`, `selection`, `hair`, `tessellation`, `mask`, `paint`, `rig`, `pose`, `animation`, `camera`, `part_visibility`, `hair_animation`, `surface_curves` and `surface_curve_animation`. |
| `crates/simp-core/src/io/glb.rs` | GLB mesh import (positions + triangles), `export`/`export_file`: uses `bake::bake` for ear-clipped mesh triangles with soft normals and hair ribbons; mesh material uses shared linear `MESH_BASE_COLOR`/`MESH_ROUGHNESS`, hair is a second double-sided PBR mesh/primitive; refuses malformed hair, non-finite geometry and zero-area/untriangulable triangles; `write_container` helper. |
| `crates/simp-core/src/io/obj.rs` | OBJ + MTL export from `bake::bake`: ear-clipped mesh triangles with soft normals plus hair ribbon triangles, mesh colour from shared linear constant converted to sRGB, `Hair` material (`Kd`, `Pr`), sibling `.mtl` writer; `write`/`write_with_paint` return the written file names in order (OBJ, MTL, paint PNGs) so export receipts come from the writer. |
| `crates/simp-tools/src/lib.rs` | `Document` (including `tessellation`, `mask`, `rig`, `pose`, `animation`, `camera`, `part_visibility`, `hair_animation`, `markers`, `hair_at`, `effective_mesh`, `preview_mesh`, `preview_face_count`, `preview_bevel`, `preview_auto_mesh`, `evaluate_animation_at`, `has_animation_keys`, `animation_end_time`, `visible_faces_at`, `visible_faces_for_mesh` including live tessellation mapping), undo edits (`edit`, `edit_with_hair`, `edit_hair_animation`, `edit_hair_layer`, `edit_rig_and_animation`, `edit_camera`, `edit_part_visibility`, `edit_markers`, `edit_mask`, `append_generated_with_hair` which keeps old vertices first and extends mask/paint/rig and can add foliage hair in one undo step, `replace*`, `record_drag`, `record_drag_with_hair`; history stores mesh/selection/hair/preview/mask/rig/pose/animation/camera/part_visibility/hair_animation/markers; topology changes clear visibility), `COMMANDS` (92 incl. `paint.mode`, `paint.shape.add`/`update`/`remove`/`pick`, `io.export_vector_uvs` for shapes-only Vector paint, `marker.set`/`marker.remove`/`marker.clear` for named timeline markers, `select.faces` by normal/index, `poly` low/high on `mesh.add_primitive`, additive `mesh.append_primitive` and `mesh.generate`, `mesh.auto_mesh`, `io.export`, `io.export_impostor`, `mesh.tessellate`, `smooth.*`, `sculpt.*`, `hair.set` partial fields, `rig.add_bone`/`edit_bone`/`remove_bone`/`set_key` (optional scale)/`remove_key`/`move_key`/`clear_path`/`evaluate`, `rig.pose` (optional scale), `anim.add_preset`, `hair.set_key`/`remove_key`/`move_key`/`clear_keys`, `camera.set_key`/`remove_key`/`clear`, and `part.set_key`/`remove_key`/`clear`, `surface.curve.set_key`/`remove_key`/`move_key`/`clear_keys`), handlers, `check_document`, `finish_export` (shared export confirm gate, write call and receipt), `run_json`/`run_script` (nested and flat calls), tools tests. `mesh.generate` uses `generate_asset`: `leafy_tree` foliage installs with an empty hair layer, or appends to a populated layer of the same Leaves model (keeping its settings, 1024 cap); a populated layer of another model is refused so foliage always renders as Leaves, and the failed command changes nothing. Foliage translates with the mesh when placed beside an existing model. |
| `crates/simp-tools/src/docs.rs` | Per-command schemas/preconditions/examples, interface status (`interfaces_json`), `TOOLS.json`/`MANUAL.md` generators, `write_docs`, docs inventory and recipe tests; manual includes `## Timeline markers` for `marker.set`/`marker.remove`/`marker.clear`, the `markers` file field and Animate flags/shelf controls (Prev/Next Marker playhead navigation, 24 fps frame snapping, drag/Escape/Cancel control and browser pointercancel or touchcancel interruptions, nudge buttons, co-located click/tap cycling, compact touch controls and wider grab band); `param_is_bool` reads a command param's boolean type for CLI parsing. |
| `crates/simp-render/src/lib.rs` | Renderer modules and re-exports (`OrbitCamera`, `Viewport`, `COLOR_FORMAT`); public `shot` module for headless rendering. |
| `crates/simp-render/src/camera.rs` | `OrbitCamera` with orbit, pan and zoom/zoom_by, projection and ray casting; `From<CameraPose>` for keyed camera shots. |
| `crates/simp-render/src/viewport.rs`, `viewport.wgsl` | wgpu viewport, mesh (colour from shared `MESH_BASE_COLOR`), double-sided hair ribbons and a 20 m floor grid at 0.5 m spacing whose alpha fades to zero at the square edge (8..10 m, passed in `globals.params.z/w`) and whose segments are CPU-clipped to the view frustum each frame (`clip_grid_line`). `set_paint` diffs the uploaded paint (`VectorChange`/`vector_change`): Vector shape edits recomposite and write only the changed texel rect (`Paint::vector_region_rect` + `Paint::composite_region_rgba`, +`PADDING_PX` bleed margin, `write_rgba_region`), other edits recomposite only the changed channel group, and a changed UV layout or coverage mask rebuilds every image texture. `paint_live` is set by `paint_dabs` and `update_paint_composite` because those GPU passes touch all three textures (and approximate padding). `paint_dabs` also records each slot's dab rectangle plus the 4 px padding ring in `PixelLayersGpu.live_rects`; the next `set_paint` calls `sync_live_pixel_region` to upload only those rectangles from the CPU layer (premultiplied, 256-byte padded rows), recomposite just that rectangle, clear `live_rects` and mark the new CPU pixels as uploaded, without a full layer upload or CPU composites. The CPU paint copy stays for the UV preview, undo and saves. Cancel recomposites the old dab rectangle on the GPU (covered texels within tolerance, padding ring approximated). Other changed layers, metadata, layout or coverage fall back to the full path; `live_composite_full`, set by `update_paint_composite`, also forces the full path. Vector paint allocates no layer array: the layer texture (19 slices allocated, 18 slots used, so wgpu-hal GLES does not turn a square 18-slice array into a cube-map array), composite bind group and dab bindings live in `Option<PixelLayersGpu>`, built only when `paint.mode() != PaintMode::Vector` (the texture is recreated when resolution or mode changes). `set_vector_base_shader(device, bool)` (default off; shader created on first enable) routes Vector Base uploads to the `VectorBaseShader` prototype, with the CPU composite as fallback. The app drives it from `Settings.vector_base_shader` (Settings checkbox or `--vector-base-shader`) through `App::sync_vector_base_shader`, which cancels a live edit and resends the shown paint. `Viewport::vector_base_shader_used()` reports whether the last Vector Base upload came from the shader (not CPU or fallback). |
| `crates/simp-render/src/vector_base.rs`, `vector_base.wgsl`, `vector_bleed.wgsl` | Default-off Vector Base shader prototype: `build_base_data` packs circle/ellipse/rect/polygon shapes into RGBA32Float shape/point texels, solid colours in the shape record and gradient fill records (two texels per shape) plus stop texels (`[at, r, g, b]`), and 16 px tile lists capped at 64 shapes (`MAX_TILE_SHAPES`), `VectorBaseShader::try_render` runs the composite pass (4×4 subsample masks, opaque-solid top-shape and general over-pixel paths, solid/linear/radial fills, layer blend/opacity, chart masks) plus 4 ping-pong bleed passes and copies to the viewport Base texture; returns false for non-Vector paint, over-cap tiles, malformed stops or texture limits; `stats` reports shape/gradient/stop counts and data/scratch sizes (test only). `vector_base.wgsl` uses portable `bit_count`/`trailing_zeros` helpers instead of `countOneBits`/`countTrailingZeros` because WebGL 2 compiles GLSL ES 3.00 (no `bitCount`/`findLSB`); test `shader_translates_to_glsl_es_300_without_bit_builtins` (naga dev-dependency) checks the emitted GLSL ES 3.00. |
| `crates/simp-render/src/shot.rs` | Headless shot rendering for `simp shot`: `SHOT_SIZE` 1280×800, `ShotView` presets (`iso`, `front`, `back`, `left`, `right`, `top`, `bottom`; single `ALL` table, case-insensitive `from_name`, `camera(min, max)` framing target at box centre with distance `diagonal × 1.7`, min 1.0), `HeadlessScene` (mesh, hair ribbons/colour, optional paint, camera), `HeadlessRenderer` (creates the wgpu device, `Viewport`, hair and paint once; `render(mesh, camera, width, height)` replaces mesh buffers and camera for each animation frame) and `render(scene, width, height)` for one still; `CurveOverlay` and `draw_curve_overlay` paint anti-aliased red surface-curve lines into the RGBA frame with ray-triangle occlusion and a 0.002 surface margin, with three unit tests (visible line, hidden line, own-face margin). |
| `crates/simp-app/src/anim_export.rs` | Native animation writers for `simp shot --fps --duration`: `export_animation(out, width, height, fps, frames, render)` picks a PNG frame folder (new/empty folder or no extension, writes `frame_000000.png` ... into a staged sibling folder), animated PNG (`.apng`/`.png`, png crate APNG chunks, full RGBA frames, plays once, frame delay from fps), or MJPEG AVI (`.avi`, RIFF hdrl/avih/strl/strh/strf, `00dc` JPEG chunks quality 90, `idx1` keyframe index, patches sizes and suggested buffers); staged temp file/folder renamed on success; refuses `.mp4`/`.webm`/`.gif`, non-empty folders and symlink folders; singular/plural frame wording; 5 unit tests cover kind detection, frames, APNG decode/delays and `.png` alias, AVI bytes/JPEG frames/index, symlink/non-empty targets and failed cleanup. |
| `crates/simp-app/src/generator_ui.rs` | Generator panel state (`GeneratorUi`: category id, selected `&'static str` kind, u32 seed, f32 size, `poly: PolyCount`, `Auto random seed`, `paint_enabled`, `paint_mode`, `paint_colors`, `paint_pattern` and private `paint_kind`; `sync_paint_kind` resets colours and pattern to the kind defaults, `paint_params` builds the `mesh.generate` paint object, and test-only `choose_kind_for_test` selects a kind with its recipe), `CATEGORIES` (12 categories: Plants, Trees, Fungi, Sea life, Creatures, Platforms, Rocks & minerals, Tools, Buildings, Office, Building interior, Everyday items; every kind in `KINDS` in exactly one category), `SUBTYPES` (Biped: Generic, Man, Woman, Sasquatch, Alien; Quadruped: Generic, Dog, Cat, Bear, Fox, Koala, Capybara, Snake), `subtypes_for_type`, `type_for_kind`, `type_options` (subtype kinds stay out of the type list), `first_kind_for_type`, `type_menu_label_for`/`type_option_hint_for`/`subtype_menu_label_for`, `BROWSER_KINDS`, category/kind lookup, and `controls(ui, state, hits)`: category `ComboBox` + second type `ComboBox` over `simp_core::generate::KINDS` (browser missing kinds show `(Release version only)`), an optional subtype `ComboBox` row (`Generator subtype`) for grouped types, seed `DragValue` + `Random` button (`randomize_seed`), size `DragValue`, `Low`/`High` poly count selectable labels (hits `Generator low poly`/`Generator high poly`, default Low), `Auto random seed` checkbox sharing a wrapped row with `Paint colors` (`Generator paint`), and Generate button; when Paint colors is on, `mode` Pixel/Vector (`Generator paint pixel`/`Generator paint vector`), three labelled colour wells in three equal columns with the small label above a full-column swatch (`Generator paint color 1..3`, hit box equals the painted well), and a pattern `ComboBox` (`Generator pattern`) when the kind has more than one pattern; `controls` is a wrapper (2 px row spacing) around `generator_controls`; a shared label column as wide as `category` (`control_label_width`/`control_label`) aligns category, type, subtype, poly count, seed and size; `label`, `kind_hint` (`a`/`an`) and `status` helpers; every control and menu choice has a hover hint and hit label. |
| `crates/simp-app/src/branch_panel.rs` | Reusable branching tool-options side panel: generic `BranchOption<T>`, `BranchPanel<T>`, `BranchResult<T>` and `show` draw a 124 px left panel (96 px in `narrow_shell`) right of the tool rail with a heading, scrollable icon buttons (26 px rows desktop, 38 px compact), hover hints, hit labels and optional note; empty options hide it. Used by Model Draw options; a standalone test passes custom `u8` values and checks the hidden empty case. |
| `crates/simp-app/src/shell_ui.rs` | App shell layout methods on `App`: `top_bar` (compact three-row layout in `narrow_shell` using `mode_tabs`, `settings_button` and `top_bar_actions`; desktop single row with right-to-left actions), `status_bar` (wraps summary and status rows in `narrow_shell`), `selection_buttons` (shared by shelf and right panel) and `branch_panel_ui` (Model Draw branch options via `branch_panel::show`, stores `branch_rect`). |
| `crates/simp-app/src/shelf_ui.rs` | Bottom shelf layout: `shelf` builds the panel and dispatches by mode; `model_shelf` (primitives, Bake curves while curves exist, picked-curve own-style width/colour fields when a curve is picked, pick modes, snap, selection, plus Cloth/Hair tool buttons after a separator and their tool options when active), `sculpt_shelf` (brushes, radius, strength, falloff, symmetry, mask), `hair_shelf` (radius, strength, falloff, symmetry) and `animate_shelf` (Play/Pause, Animation time and Timeline length fields, first-row `preset` label with Preset Idle/Walk/Run/Talk/Wave buttons before Set Key, Set Key/Remove Key/Clear Path, Set Hair Key/Remove Hair Key/Clear Hair Keys and `hair: N keys`, `curve_key_shelf` while surface curves exist (curve style controls, `curve: N keys` count and a fixed-height `Curve key readout` label for the selected or hovered curve key's time, visibility, opacity, width and colour), a marker row (`marker` label, `Marker name` field, Set Marker, Remove Marker, `Prev Marker`/`Next Marker` (hit labels `Previous marker`/`Next marker`, enabled via `marker_jump_target` and call `jump_marker`), `marker_time_group` (anchored distinct-time group range shared by click cycling, hover, status counts and navigation), `marker_cancel_rect` drawn as a red 36 px `Cancel` control at the bottom right of the timeline, below the marker flag band, during a marker drag (release over it or a second-finger touch on it cancels; a hover hint is registered without taking the drag), `Marker -1f`/`Marker +1f` (hit labels `Marker previous frame`/`Marker next frame`), Clear Markers and `markers: N`; compact controls are 36 px tall with an 84 px name field), custom `Timeline` track with ticks, an upper bone key-dot row (pink selected bone, gold other bones) and a lower green hair key-dot row, scrubbing playhead and snapping key-dot drags with a moving-key label (`hair.move_key` for hair), Auto Bone, Distance Weights, bone picker, weight brush, Reset Pose); `timeline_tick_step`/`timeline_snap_step`/`timeline_snap_time` share tick and snap grid, `TimelineView` maps the visible view (`x`/`time_at`/`shows`/`lane_y`), lanes, compact flag and hit bands for ticks, dots, playhead, scrubbing, hits and drags, `timeline_key_at` uses `nearest_timeline_key` to hit visible dots within `TIMELINE_KEY_REACH`/`COMPACT_TIMELINE_KEY_REACH` (5/8 px) inside `TIMELINE_KEY_LANE`/`COMPACT_TIMELINE_KEY_LANE` (6/7 px half-height), strip height 46 px desktop / 58 px compact with time, centered key hover/moving label (`timeline_top_label`, long names kept inside the strip) and length in the top row, bone dots in the upper lane at rect center y and hair dots in the lower lane (`timeline_bone_lane_y`/`timeline_hair_lane_y`/`timeline_lane_y`, 8 px below desktop, 11 px compact), the nearer lane wins a key hit and falls back to the other lane when it has no key in reach while stacked bone keys still prefer the selected bone, keys outside the visible view neither draw nor hit, `Zoom In`/`Zoom Out`/`Fit` and `zoom Nx` clamp `timeline_zoom` to 1..16x centred on the playhead (view reset when a document opens), `timeline_view_start` follows the playhead and clamps to the clip, playhead line starting below the labels at y+14 and its round handle near the bottom, hover label `key <bone|hair>: <time> s`, moving dot drawn over the playhead line on its track's lane, cyan marker flags/triangles and vertical lines drawn before keys in the top band (`TIMELINE_FPS = 24`, `timeline_frame_snap` keeps the last whole frame when a clip ends between frames), marker drag state (`begin_marker_drag`/`update_marker_drag`/`finish_marker_drag`/`cancel_marker_drag`: preview follows pointer x snapped to frames, commit via one `marker.set` undo step, same-frame release selects without undo, Escape cancels, active flag line is 2.5 px, label `moving marker <name>: frame N (t s)`), `timeline_marker_at(..., cycle)` hits visible flags inside `TIMELINE_MARKER_REACH`/`COMPACT_TIMELINE_MARKER_REACH` (7/12 px) before keys; markers within `MARKER_SAME_TIME_EPSILON` (1e-4 s) share a flag, `cycle` picks the next marker in name order after the one selected at the playhead (else the first sorted name), and hover/drag without `cycle` picks the selected co-located marker else the first sorted name; marker hover `marker <name>: <time> s`, click jumps the playhead, sets the marker name field and reports `selected marker <name> at <time> s` (with `(<position> of <count> at this time)` when shared), and the marker at the playhead shows the same label when nothing is hovered (`paint_timeline` draws the strip); `falloff_combo` and `symmetry_checkboxes` share Sculpt/Hair option controls. Paint shelf remains in `paint_ui.rs`. |
| `crates/simp-app/src/rail_ui.rs` | Left tool rail layout inside a vertical `ScrollArea` (clipped hits are skipped so Cloth/Hair remain reachable at 720×480): `rail` builds the panel and dispatches by mode; `model_rail` (model tools plus Cloth/Hair after a separator), `sculpt_rail` (6 brushes), `hair_rail` (Comb/Clump/Trim) and `animate_rail` (Paint/Erase weights, Add Bone/Move Bone/Edit Bone/Remove Bone); rail buttons use `rail_button_size`/`rail_button_height` (26 px desktop, 38 px compact). Paint rail remains in `paint_ui.rs`. |
| `crates/simp-app/src/panel_ui.rs` | Right panel layout and option sections: `RightPanelSection` plus ordered `RIGHT_PANEL_SECTIONS` registry (`Object`, `Generator`, `Cloth`, `Hair`, `Rig`, `ObjectInfo`, `SelectionInfo`, `Shading`, `Tessellation`, `Paint`, `LastCommand`, `SelectionButtons`; Settings is only in the settings menu), `right_panel` (side panel 260 px desktop / 220 px compact, bottom sheet `panel_sheet` in `narrow_shell` with `compact_right_sheet_height`: 36% height normally and at least 43% while Generator Paint colors is on so the paint rows and Generate fit without scrolling; toggling Paint colors removes the remembered `PanelState` sizes for `panel_sheet` and `paint_uv_sheet` so the defaults apply), shared `right_panel_contents` loop and `right_panel_section` arms; focused Generator-only panel (`panel_generator_only`, set by the panel's Generate button and Start Generate) hides other sections and restores the full panel on N, mode change, F swap, Draw shape pick, Draw shortcut swap or selecting another tool; section controls (`cloth_controls`, `hair_controls`, `rig_controls`/`pose_controls`, `shading_controls`, `tessellation_controls`/`toggle_cage`); `pose_controls`/`sync_pose_euler` normalize negative zero with `clean_degrees` and format angles with `format_pose_angle` so rest fields show `0°`, never `-0°` (with `.fixed_decimals(0)` so drags stay whole degrees); `RightPanelSnapshot` captures panel header/selection/summary/last-command values before drawing so a click does not change later sections in the same frame; unit tests pin the registry order, focused mode and pose angle text. |
| `crates/simp-app/src/camera_input.rs` | Camera input policy: `drag` (plain orbit reversed/slower, Ctrl zoom, Alt pan), `wheel_zoom`, `TiltGate` (line-tilt filtering and press/release debounce into undo/redo steps), `configure_scroll` (keeps Alt+vertical wheel zoom, stops Alt+tilt remap); unit tests. |
| `crates/simp-app/src/widgets.rs` | Shared painted controls: `paint_icon_button` draws the icon and optional label button box used by the rail, shelf, top bar and branch panel. |
| `crates/simp-app/src/main.rs` | egui shell (CLI `simp cmd --json` prints `{ok,command,report}` and `simp run --json` adds `reports` via `run_cli_command_reported`/`run_script_with_reports`; `extract_json_param`/`parse_cli_params` use `docs::param_is_bool` so a literal `--json` after a non-boolean `--name` stays a value while a bare bool flag before it keeps the JSON flag; picker export routes use `begin_export`/warning modal; hotkeys blocked while warning open): modes/tools, hotkeys (`Tab` swaps cage/preview; configurable tool shortcuts per mode; `F` swaps Model tools and `N` toggles the panel; off while the reference dialog is open), state, viewport input, picking, overlays, dialogs, CLI and tests; shell panels live in `shell_ui.rs` (top/status bars, selection buttons, Draw branch panel), `shelf_ui.rs`, `rail_ui.rs` and `panel_ui.rs` (right panel), reference dialog (`reference_ui`: Front/Side/Back rows, shared sheet height, Clear all/Close, image picker and `finish_picker`), reference crop dialog (`reference_crop_ui`: preview with dimmed outside/crop outline, `Trim left`/`right`/`top`/`bottom` 0..=100% integer sliders, `Reset`/`Apply`/`Cancel`, hits `Crop left/right/top/bottom/reset/apply/cancel`; Escape/backdrop cancel; hotkeys off while open), reference sheet draw in `viewport_ui` after the GPU viewport, settings modal (`settings_ui`: `Icons only for selection buttons` checkbox, `Reference sheets` transparency slider 0..=100% plus shortcut pickers for the 26 rebindable tools grouped by mode and a fixed Delete → Del row, About with AcMcCrank, Ko-fi/GitHub/Made with Freebuff links (new tab) and engine version); Animate connected Add/Edit Bone, Move Bone direct posing (rotate drag, Shift-drag translate, one `rig.pose` per drag), keyframe timeline scrub/playback with Space toggle, key-dot dragging with snapping and moving-bone label (`TimelineKeyDrag`, `begin/update/finish/cancel_timeline_key_drag`, one `rig.move_key` undo step on release, cancel restores animation/pose/playhead), rotation-key preview and visible bone paths, timeline marker state (`marker_name` default `Start`, `MarkerDrag`, `timeline_pointer_cancelled` (Escape cancels a timeline drag and ignores pointer moves until release), `marker_near_playhead` prefers the named marker at the playhead else nearest within 0.05 s, `select_marker` fills the shelf field/status/playhead selection with anchored-group position for clicks and navigation, `marker_jump_target(forward)` is the single source for button enablement and `jump_marker(forward)` (moves the playhead to the previous/next distinct marker-time group anchor, no marker move, stops playback, no undo step), `set_marker` snaps the playhead and marker to the nearest 24 fps frame, `nudge_marker` moves the selected marker by whole frames (`Marker -1f`/`+1f`), shared `marker_placed_at` playhead update, `remove_marker_near_playhead`, frame-number status lines, undo/redo sync; native autosave uses `Document::file_record()` so it keeps `markers` and hair transform keys, and load includes markers), interrupted bone drags restore the pre-drag rest rig or pose; compact shell helpers (`COMPACT_WIDTH` 600, `COMPACT_HEIGHT` 460, `COMPACT_RAIL_BUTTON_HEIGHT` 38, `COMPACT_SCROLL_BAR_WIDTH` 18, `compact_shell`, `narrow_shell`, `rail_button_height`, `rail_button_size`), `frame_ui` compact 18 px scrollbar style scope, wrapped measured-grid `first_run` overlay, focused Generator panel and start screen eight buttons, plain-language hover hints on every control, camera controls (middle-drag orbit, Ctrl+middle-drag zoom, Alt+middle-drag pan, Alt+wheel zoom retained, wheel-tilt undo/redo via `camera_input`), viewport input, picking (`pick_target` shared click/hover lookup, `nearest_edge`/`nearest_vert` with 22 px `PICK_REACH`, `PICK_HOVER` edge/vertex highlight, face picking unchanged; `hair_pick`, `closest_ray_segment`), hair stroke UI/overlay, sculpt mode UI/strokes (`sculpt_ui`, `start_sculpt_stroke`, `sculpt_drag_to`, `end_sculpt_drag`, `draw_sculpt_mask`, six brushes, radius/strength/falloff/symmetry/mask controls, soft selection, command replay), preview upload cache (`preview_faces`, `preview_error`), live bevel preview (`BevelPreview`, `bevel_preview`, `update_bevel_preview`/`clear_bevel_preview`, `Apply bevel`/`Cancel preview` buttons, `Escape` and viewport/selection/tool/command clears; preview mesh takes priority in `upload_mesh` over tessellation/cage), dialogs, CLI subcommands (`cmd`, `run`, `docs`, `check`, `shot`; `check` applies preview and `shot` renders stills or animations headlessly through `run_shot_command` and `anim_export`), tests incl. the hint-helper source guard. |
| `crates/simp-app/src/paint_ui.rs` | M5 Paint UI: `PaintTool` metadata (name, hit, status, action, hint), `PaintUi` state (tools, live UV preview, UV/layer/live-dab fingerprint cache for the UV Editor texture, hover point) and demo timing, `PaintDrag`, `PaintGpuSync`, shelf/rail/panel controls (`paint_rail` uses `rail_button_size`), Paint-only UV Editor (`paint_uv_panel`: 220 px side panel desktop / 180 px compact, bottom sheet `paint_uv_sheet` in `narrow_shell` starting at 17% height while the right panel shows taller Generator paint rows and 28% otherwise, shared `paint_uv_contents`) with active-channel preview texture, direct Brush/Erase/Fill/Pick painting in UV space and hover→model marker, viewport input, live GPU dab/composite sync, paint cancel/restore and `--demo-paint` input. Vector GUI lives here too: first-open Pixel/Vector chooser modal (`request_mode`/`paint_chooser_ui`, Cancel/Escape/backdrop keeps mode Unset and stays out of Paint), `VectorTool`/`VectorShapeKind`/`VectorGradientKind`/`VectorDrag`, `vector_rail`/`vector_shelf` (Shape, Brush, Gradient, Select, Erase, Pick; shape kind, size, aspect/rotation, sides, opacity, gradient end, layer, height view, Auto unwrap, Clear layer/all), `vector_paint_ui`, live drag previews pass the full-resolution `uv_live` paint to the viewport via `set_paint` (viewport region diff) and freeze the UV Editor preview (`sync_uv_preview` returns while `vector_drag` is set) until release; Vector layer-opacity drags skip the viewport composite (`update_paint_composite_live` returns for Vector) and sync once on release while the UV Editor uses `Paint::preview_rgba` at panel resolution, one-command release/update/remove/pick dispatch, Escape drag cancel, Brush/Select drag samples restricted to UV islands, selection outline/pointer ring, and a UV Editor preview cache key (`UvPreviewKey`) that includes mode, layer channel and Vector source fingerprint. |
| `crates/simp-app/src/hints.rs` | `hover_hint` (enabled and disabled controls) and `menu_hint` (popup/context menu items, anchored to the menu row and shown beside it in a tooltip layer because egui hides normal tooltips while a popup is open). |
| `crates/simp-app/src/gizmo.rs` | Gizmo handle hit tests, drags, `screen_of`, `ndc_of`, `segment_distance`. |
| `crates/simp-app/src/infer.rs` | Draw snapping/inference cues. |
| `crates/simp-app/src/icons.rs` | Vector UI icons, including the top-bar `Icon::Cog` settings icon. |
| `crates/simp-app/src/image_file.rs` | Shared PNG/JPEG decoding (`decode_image`) via the direct `image` crate (png + jpeg features) with EXIF orientation applied; used by reference sheets and picker thumbnails/previews. |
| `crates/simp-app/src/picker.rs` | Modal Open/Save As/Import/Reference Image/Export GLB/OBJ/card file picker (`Purpose::{Open,SaveAs,ImportGlb,ReferenceImage,ExportGlb,ExportObj,ExportCard,ExportVectorUvs}`; `ReferenceImage` title `Choose reference image`, action `Use image`, extensions `png`/`jpg`/`jpeg`; export purposes have their own titles and default names, card and Vector UVs exports pick a folder). Icon grid view (folders, `.simp`/`.glb` page icons, real image thumbnails decoded lazily for visible tiles at most 4/frame), Up/Home/Refresh/New folder path bar, inline New folder prompt, type-to-search field and type-anywhere filtering, arrow-key grid navigation (4 columns, measured from the painted row) with focused/scroll selected tile and Enter activation, Up/Down from the Search field hand the selection to the filtered grid, remembered start folder argument, right preview pane (large image + dimensions/size/path, folder or model details, broken-image message, placeholder), single-click select/preview (folder clears a tile-filled name), double-click open folder or confirm file, keyboard Tab/Enter/Space tile activation with selected state and focus outline, typed name field; plain-language hover hints on buttons, tiles, path label, search and text fields. |
| `crates/simp-app/src/reference.rs` | Turnaround reference sheets: `ReferenceSheets`, `SheetSlot::{Front,Side,Back}`, `reference_alpha`, `CropRect` (validated normalized left/top/right/bottom with `FULL` and `pixel_bounds`), `SheetSource` (`decode` via `image_file::decode_image` for PNG/JPEG with EXIF orientation, `preview_texture`, cropped pixel extraction), `ReferenceSheets::load_source` (each slot keeps its own cropped pixels/texture/size, so one source can fill several views), per-slot plane/corners/aspect geometry, camera-facing cull, floor y = 0, egui textured mesh draw; unit tests. |
| `crates/simp-app/src/settings.rs` | Saved settings JSON and config path rules (XDG on Linux, `%APPDATA%` else `%USERPROFILE%\AppData\Roaming` on Windows): `Settings` (Clone, not Copy: `selection_icons_only`, `reference_transparency`, `vector_base_shader`, `shortcuts`, `last_folder: Option<PathBuf>`), `DEFAULT_REFERENCE_TRANSPARENCY` (50), `ShortcutAction` (26 rebindable tools across Model/Sculpt/Paint/Hair; Delete is fixed Del), `ShortcutMode`, `SHORTCUT_KEYS` (24 letters, no F/N), `set_shortcut` (unique key per mode, clears the other tool), `load_settings`/`store_settings(&Path, &Settings)` (writes `{"version":2,"selection_icons_only":bool,"reference_transparency":0..100,"vector_base_shader":bool,"shortcuts":{id:"G"|null},"last_folder":"/path"|null}`; legacy version-1 files keep custom keys and old-default clears, receive the new Model defaults, and ignore `model.delete`; transparency clamped and last_folder validated), tests. Defaults: `vector_base_shader` false; Model Select A, Move G, Size S, Rotate R, Draw D, Slice X, Push/Pull P, Extrude E, Inset I, Bevel B, Loop cut L, Cloth C, Hair H; all others None. |
| `packaging/build-appimage.sh`, `packaging/simp.desktop`, `packaging/simp-{128,256,512}.png`, `packaging/README.md`, `packaging/check-ubuntu2204.sh` | x86_64 AppImage build script, desktop entry, app icons, run note and Ubuntu 22.04 GUI check script (reads expected command-id count from `docs/ai/TOOLS.json`); output is `dist/SIMP-0.1.0-x86_64.AppImage` with `.sha256` and `README.md`. |
| `packaging/build-windows.sh`, `packaging/README-windows.md` | x86_64 Windows cross-build script (`cargo-xwin`, MSVC target, static CRT, LLVM clang-cl wrapper, checks tools then installs missing target/cargo-xwin) and Windows run/Wine note; output is `dist/SIMP-0.1.0-windows-x86_64.exe` (no VC++ runtime DLLs) with `.sha256` and copied `README-windows.md`. |
| `freebuff-site.json`, `freebuff-site-id.txt`, `packaging/web-worker.js`, `web/favicon.ico`, `web/_headers`, `packaging/check-web-deploy.py`, `packaging/test_check_web_deploy.py`, `packaging/check-web-live.py`, `packaging/test_check_web_live.py` | Freebuff Sites manifest and saved site ID (SIMP Browser Demo) for `dist/web/`, static-asset worker (`env.ASSETS.fetch`), no-cache/security headers, deployment checker for strict manifest fields, worker, headers and public asset limits, plus six focused checker tests; live Preview checker for every served file in `dist/web` (HTML ignoring Cloudflare's injected analytics script), WASM MIME/size/SHA-256 and `_headers`, plus eight tests. Preview is published at `https://simp-browser-demo-qc2cik-preview.freebuff.site`; Production is unpublished. |
| `crates/simp-app/tests/hair_render.rs` | Headless GPU tests: Draw/Grow ribbons, undo, save/load redraw, whole-object move redraw, and max hair rebuild/draw check (1024 guides × 8 segments, 16,384 tris, 1280×749, mean ≤ 16.67 ms/frame). |
| `crates/simp-mcp/src/main.rs` | `simp-mcp` binary: runs `simp_mcp::serve` on stdin/stdout (same legacy server as `simp mcp`). |
| `crates/simp-app/src/export_ui.rs` | Export dialog: presets, shader/turntable/angle, GPU card+mesh preview via `CardRenderer`, automatic `check --card`, Vector paint choice `VectorExportMode::{BakedUvs,KeepPolyShapes}` (default BakedUvs; remembered across reopen), Export GLB/OBJ/card/Vector UVs/Cancel, `PreviewCache`, picker flow, hover hints; Keep Poly Shapes needs unwrapped Vector, disables Export GLB/OBJ/card with hints (the card keeps only flat mesh colour and hair) and enables Export Vector UVs; Baked UVs enables GLB/OBJ/card and disables Vector UVs with a hint; `ExportWarning`, `begin_export`/`write_export` (preflight after destination pick, warning modal with Cancel default/Escape/backdrop/Enter cancel and Export anyway, receipt-based status naming path and lost items), `export_file_to`/`export_card_to`/`export_vector_uvs_to` with `confirm` flag, `open_export_dialog`. |
| `crates/simp-tools/src/card_check.rs` | `simp check --card` harness: 16 directions, mean <4/255, high-diff fraction <1.5%, per-angle report, cell coverage, alpha/normal agreement, folder export verify, parallax clamp check, 4 tests including the recipe 07 mushroom. |
| `crates/simp-mcp/src/lib.rs` | MCP dispatch layer (`list_commands`, `get_command_schema`, `run_command`, `run_commands`, `check_document`, `dispatch_tool` undo); wraps `simp_tools::COMMANDS`/`docs`; MCP is deprecated but still supported; `tool_schemas`, `handle_line`, `serve` implement newline-delimited JSON-RPC 2.0 stdio (`initialize`, `ping`, `tools/list`, `tools/call`); `crates/simp-mcp/src/main.rs` is the `simp-mcp` binary, and `simp mcp` runs the same server. |
| `tools/bevy_glb_check/` | Standalone headless Bevy 0.20.1 painted GLB check (`Cargo.toml`, `src/main.rs`, `src/fixture.rs`, `src/bevy_check.rs`, `src/render_check.rs`, `run.sh`, `README.md`, `Cargo.lock`); own `[workspace]` so the root workspace ignores Bevy; builds the 1 m painted cube fixture with `simp-tools`, exports with `io.export`, loads/renders offscreen and runs 33 checks (exact counts, metre size, textures and all-face pixels, UVs, tangents, bump direction); `--glb`/`--png` options. |
| `tools/bevy_impostor_check/` | Standalone headless Bevy 0.20.1 imposter card WESL check (`Cargo.toml`, `src/main.rs`, `src/args.rs`, `src/check.rs`, `run.sh`, `README.md`, `Cargo.lock`); own `[workspace]` so the root workspace ignores it; exports the recipe 07 4×2 mushroom card with `io.export_impostor`, verifies the folder and both `impostor.wesl` copies, builds the exported `bevy_impostor` example, runs its `--check` view mode at all 16 card check directions and compares each 256×256 Bevy/WESL render with the shipped WGSL card at the card gate; `--card`/`--png` options, and `--card` builds a temporary example copy. |
| `docs/ai/TOOLS.json`, `docs/ai/MANUAL.md` | Checked-in generated command schemas, interface status and manual (includes export `confirm_loss` params, loss warnings/receipts and CLI `--json` reports); regenerate with `simp docs --out docs/ai`; inventory tests fail on drift. MCP is deprecated but still supported (`simp mcp` legacy stdio server); the preferred SIMP plugin in `plugins/simp/` is supported. |
| `docs/ai/RECIPES/01`–`10` `.md` + `.json` | Ten tested recipes: 01 chair block-out, 02 smooth bevel, 03 wood paint in 4 strokes, 04 Bevy GLB export, 05 seam/non-manifold weld repair, 06 paint-only detail, 07 imposter card export, 08 drawn and pulled window, 09 rig and walk (high-poly biped), 10 hair grow+comb. Markdown JSON block must equal the `.json`; `docs::tests` runs 01–09 and recipe 10 tests run the hair script. Recipes run from their folder with `simp` on PATH. |
| `docs/ai/CHECKS.md` | Numeric acceptance guide: `simp check` fields and thresholds (planarity 2% min 1e-5 m, zero-area 1e-12 m², weights sum 1e-4, 4 influences; boundary edges and n-gons are counts, non-manifold and flipped edges fail; `ok: true` does not prove a closed shell, and self-intersection, interpenetration and clearance are not checked, nor are posed/animated frames with limbs, hair and held objects), budgets (30k target/100k cap, 2k prop/4k character, low generator <4k, high <8k), paint limits, GLB/OBJ checks, card gate (16 directions, mean <4/255, <1.5% >32/255), shot 1280×800, determinism and sign-off checklist. |
| `skills/simp/SKILL.md` | Agent-Skills format SIMP low-poly modelling skill adapted from `skills/blender-lpm-skill`: workflow (brief/budget → primitive or generator with `poly` low/high → part list → script → run/check → shot → paint/detail → export), all current tool areas, recipes table, numeric checks, MCP/plugin status, do-not rules and an "Advanced patterns" section (script-built Vector `.simp` packages, wrap charts for one continuous texture, Vector shape limits, painted faces that change expression with face-control bones and smooth host weights instead of separate eye parts or paint swaps, closed thin shells, pose and clip clearance for limbs and held objects, extra verification and version comparison). Canonical copy; `plugins/simp/skills/simp/SKILL.md` bundles it with `references/`. |
| `plugins/simp/` | Portable Agent Plugins 1.0 SIMP plugin: `plugin.json` (1.0.0 manifest), `mcp.json` (`simp mcp`, stdio), skill + bundled `references/` (copy of `docs/ai/`), Claude Code `.claude-plugin/plugin.json` + `.mcp.json`, and `README.md`; self-contained, needs only `simp` on PATH. Codex, Cursor and Grok Build read the portable root directly. `crates/simp-tools/tests/plugin_package.rs` checks manifests, metadata, portable recipes, linked layout and sync. |
| `.claude-plugin/marketplace.json`, `.agents/plugins/marketplace.json` | Repo-root marketplace compatibility files pointing at `./plugins/simp` for Claude Code and the Codex repository marketplace. |
| `packaging/sync-plugin.sh` | Copies `skills/simp/SKILL.md` and `docs/ai/` into `plugins/simp/`; `--check` reports drift. |
| `skills/blender-lpm-skill/` | Unchanged copy of the adapted Blender LPM skill; see "Imported reference skill" below. |

## Hair datapoints

- Defaults in `simp_core::hair`: count 256, segments 5, length 0.2 m, width
  0.008 m, curl 0, seed 0, colour `[0x3b, 0x2a, 0x1e]` (`#3b2a1e`), roughness
  0.6, model `Strands`, stiffness 1.0. Ranges: count 1..=1024, segments 2..=8,
  length 0.01..=2.0, width 0.002..=0.05, curl/roughness 0..=1, stiffness
  0..=1. Guide cap 1024; ribbon triangles are `2 * segments` per guide.
  Lower stiffness droops new guides from the tip; Patches, Fur, Leaves and
  Feathers widen/shape ribbons from the same guide topology (Fur is full at
  the root and tapers to a soft point).
- `Hair::set_settings` validates, keeps roots fixed, scales guides from roots
  when length changes, and resamples evenly by arc length to `segments + 1`
  points when segments change. Seed only affects later Grow calls.
- `Hair::stroke` uses `StrokeOptions { tool, radius, strength, falloff, smooth,
  symmetry }` and non-empty `StrokeDab { point, drag, guide }`. Defaults: radius
  0.08 m (0.005..=1.0), strength 0.5 (0..=1), falloff `smooth`, smooth false,
  symmetry false/false/false. Weights are radial falloff times tip ramp; roots
  never move. Clump target is the picked guide tip at stroke start. Trim cuts at
  nearest arc length within radius, skips cuts at/inside the first segment, and
  resamples to `segments + 1` points. Symmetry mirrors dabs across X/Y/Z planes.
- `Hair::transform(pivot, translate, rotation, scale)` transforms all guides in
  mesh order (rotate, scale about pivot, translate); root normals rotate and
  use the inverse transpose for non-uniform scale, then normalize. Translation
  alone leaves normals unchanged. `mesh.transform` and app Move/Size/Rotate
  drags apply it only when `Selection::covers_all_vertices` is true (all mesh
  vertices covered, any mode). Drags hold the pre-drag hair snapshot and record
  it with `Document::record_drag_with_hair` so mesh and hair undo together.
  Partial edits leave hair fixed.
- Commands:
  - `hair.grow`: optional `count` (1..=1024, updates saved grow count); grows on
    selected faces, or every face when no face is selected; refuses empty mesh
    and cap overflow; snapshot undo.
  - `hair.stroke`: required `tool` (`comb`/`clump`/`trim`) and non-empty `dabs`;
    requires guides; snapshot undo; one call is one undo step.
  - `hair.set`: optional fields count, length, width, segments, curl, seed,
    `#rrggbb` color, roughness, `model` (`strands`/`patches`/`fur`/`leaves`/
    `feathers`) and `stiffness` (0..=1); omitted fields keep their previous
    values; empty layer allowed; snapshot. Grow count is preserved unless
    `count` is passed.
  - `hair.clear`: requires guides or hair keys; removes guides and hair transform keys and keeps settings; snapshot. `hair.clear_keys` removes only the keys.
  - Hair keys: `hair.set_key` (time 0..=600 s, optional `translate` metres, `rotate` Euler XYZ degrees, `scale` positive scalar or `[x,y,z]`; omitted fields keep the value sampled at time or defaults zero/identity/one), `hair.remove_key` (nearest within 0.05 s), `hair.move_key` (from/to), `hair.clear_keys`; each is one snapshot undo step. Keys replace within 1e-4 s, interpolate linear translation/scale and slerp rotation, and hold the nearest key before/after. `Document::hair_at(time)` applies `Hair::transformed_about_roots` (rotation and scale act about each guide root, curl scales too, ribbon width scales by the geometric mean of scale axes, translation moves roots; saved hair stays untouched). `has_animation_keys` and `animation_end_time` include hair keys; `.simp` stores optional `hair_animation { keys: [{time, translation, rotation, scale}] }`, validated on save/load and returned in `RiggedParts`; `edit.load_simp_bytes` restores it.
- Failed commands leave mesh, selection, hair, keys, history and `last_command`
  unchanged through `Document::edit`/`edit_with_hair`/`edit_hair_animation`.
- Max hair viewport check (`max_hair_layer_rebuilds_and_draws_at_60_fps`): a
  cube with 1024 guides × 8 segments (16,384 hair triangles) rebuilds ribbons
  in ≤ 16.67 ms, verifies hair pixels, and draws 60 frames at 1280×749 in
  ≤ 16.67 ms/frame on hardware adapters (strict timing is skipped on software
  adapters). Measured on the test adapter (AMD Radeon RX 550, RADV
  POLARIS12): rebuild about 1.4–1.5 ms, mean about 0.7–0.9 ms/frame (about
  1090–1360 fps), visible hair about 69,000 px.

## Hair UI datapoints

- Hair mode is tab 5 (`1` Model, `2` Sculpt, `3` Paint, `5` Hair); `N` toggles
  the right panel.
- Rail: `Comb`, `Clump`, `Trim` (hit labels same). Shelf: radius, strength,
  falloff picker, X/Y/Z symmetry checkboxes; hit labels `Hair radius`,
  `Hair strength`, `Hair falloff`, `Hair sym X/Y/Z`; `horizontal_wrapped` fits
  at 720 px.
- Right panel `Hair` section: hit labels `Hair count`, `Hair colour`,
  `Hair roughness`, `Hair seed`, `Hair segments`, `Hair length`, `Hair width`,
  `Hair curl`, `Hair Grow`, `Hair Clear`. Visible buttons say `Grow hair` and
  `Clear hair` so they do not collide with selection button text. Grow is
  enabled when the mesh has faces; Clear when guides exist. Shows guide, ribbon
  and triangle counts.
- Model rail tool `Hair` (after the separator next to `Cloth`, shortcut `H`, hit label `Hair`) opens the hair shelf instead of the base Model shelf: model picker (`Hair model`), `Hair stiffness`, `Hair count`, `Hair length`, `Hair width`, `Hair segments`, `Hair colour`, `Hair curl`, `Hair seed`, `Hair roughness`, `Hair Grow`, `Hair Clear`. Clicking an object in the viewport grows hair on that object; existing selection still works. The right panel Hair section keeps its own prefixed hit labels; both paths call `hair.set`/`hair.grow`/`hair.clear` through the registry.
- Viewport in Hair mode draws guide polylines and a brush ring. A press picks
  the nearest guide segment within 10 px in screen space using the pointer ray
  and closest point on that segment. Drag dabs follow `0.3 * radius` spacing
  along the drag plane; Shift smooths. Releasing runs one `hair.stroke` command.
  Click runs one zero-drag dab for Clump/Trim. Context-menu `Grow hair` remains
  enabled only with selected faces.
- Top bar uses compact spacing so all four tabs and file buttons fit at 720 px.
  Status bar adds `hair N tris, total M tris` when `hair_triangles > 0`.
- `.simp` version 1 stores optional `hair` (`settings` + guide points/root
  normal) and optional `hair_animation` (hair transform keys); version 0 files
  load an empty hair layer.
- In Animate mode the viewport uploads hair sampled at `animation_time`
  through `Document::hair_at`; Model/Sculpt/Paint/Hair modes upload the saved
  hair. The Animate shelf has `Set Hair Key` (keys the sampled transform at the
  playhead, hit label `Set Hair Key`), `Remove Hair Key` (enabled when a hair
  key is within 0.05 s) and `Clear Hair Keys`, with a `hair: N keys` label;
  hair-only clips enable Play/Space. Hair keys draw as green dots on the
  timeline; clicking jumps to the key time and dragging retimes it with
  snapping through `hair.move_key` as one undo step (Escape restores the
  pre-drag clip, hair track and playhead). Hair key commands resync the
  timeline and status; undo/redo compares the hair track with bones, camera
  and visibility. A timeline click picks the selected bone's key first, then
  a hair key over other bones' keys. The timeline keeps labels, dots and the
  playhead apart: current time, duration and the centered key hover or
  moving-key label use the top row; key dots use the middle lane; the
  playhead line starts below the labels and its round handle sits at the
  bottom. Hints for the Animate tab, Play, Animation time and Timeline mention
  hair keys and the selected-bone-then-hair overlap priority.

## M3 smoothing and tessellation datapoints

- `Mesh` stores `shade_angle_deg` (default 30, range 0..=180) and per-edge
  overrides in `sharp_edges`/`smooth_edges` keyed by sorted vertex-index pairs.
  `smooth::normals::corner_normals` gives one normal per face corner: fans are
  split at sharp edges (angle above threshold unless overridden), and normals
  are area-weighted sums of incident face Newell vectors. `to_triangles` and
  `bake::bake` use these normals; `try_to_triangles` remains flat-normal
  ear-clipping. `corner_normals_by_half_edge` computes every face Newell vector
  once, unions face corners across soft edges in one half-edge union-find pass
  and sums areas per fan; `corner_normals_with_angle` checks each edge's
  sharpness once (`edge_override` or the angle test) and `corner_normals` builds
  the per-face corner lists from the flat result. Plane 200x200 (40k faces):
  `corner_normals` ~7-8 ms, `to_triangles_visible` 7-12 ms (was 40-46 ms).
- `smooth.taubin` / `taubin_selected_verts`: λ 0.5, μ −0.53, 1..=20 iterations
  (default 1), area/sector weights, optional vertex selection. The Smooth brush
  in Sculpt mode (index 2 in the brush list, radius default 0.25) runs one
  Taubin pass on vertices within the brush sphere per drag event and records one
  undo step (`sculpt.smooth`). Dragging the shade angle snapshots once at drag
  start and records one undo step at drag stop; typed values use the command.
- Partial-selection subdivision inserts edge midpoints into unselected
  neighbours; ear clipping skips a leftover collinear final triangle so that
  selection preview/bake/export/check have no zero-area triangles (cube face 0
  selection: level 1 = 9 faces, level 2 = 21 faces; both pass `check` and bake).
  Bevel preserves `shade_angle_deg`; per-edge keys clear when topology changes.
  `mesh.bevel` and `Document::preview_bevel` share `check_bevel`/`bevel_checked`.
  `bevel` takes `profile` 0..=1 (default 0.5): 0.25 is a flat chamfer, 0.5 is a
  circular arc at right angles (rational quadratic curve), lower is concave and
  higher is convex. Multi-row corner caps become triangle fans so curved bevels
  stay planar and check-clean. Profile constants live in `mesh::ops`;
  `mesh.bevel` accepts and validates `profile`.
  `AGENTS.md` has the M3 working note.
- Catmull-Clark (`smooth::subdivide`, `subdivide_with_selection`) takes
  `SubdivTarget::{Whole, Selection}` and level 0..=3, cap 262,144 faces. Cube
  levels: 6 → 24 → 96 → 384 quads. Selection subdivision keeps unselected faces
  and pins region borders/boundary vertices/edge midpoints. `mesh.tessellate`
  params `levels` (0..=3, default 1), `target` (`whole`/`selection`, default
  `whole`), `bake` (default true). `bake:false` sets `Document.tessellation`
  live preview; export, `simp check` and `effective_mesh` bake it; new
  primitives/imports clear preview; save/load/autosave persist it; undo of a
  bake restores the preview state.
- `Document.history` stores `(Mesh, Selection, Hair, Tessellation)`.
  `Document::effective_mesh` / `preview_mesh` / `preview_face_count` produce the
  preview; app fields `preview_faces`/`preview_error` feed the right-panel cost
  readout `N → M faces`.
- Live bevel preview (`Document::preview_bevel(width, segments, profile)`) runs
  the same validation and `ops::bevel` on a copy of the cage, leaving the
  document, selection, history and `last_command` unchanged. Changing `Bevel
  width`/`segments`/`profile` while edges are selected stores a `BevelPreview`
  in `App` as `BevelPreview::{Ready, Refused}` (no undo step); `preview_source`
  and `upload_mesh` show the preview mesh above tessellation/cage (falling back
  to the cage on error), skip the hidden tessellation preview, and suppress the
  selection overlay and gizmo; the panel shows `Bevel preview: N -> M faces` or
  the refusal reason and disables `Apply bevel` on error. `Apply bevel` or rail
  `Bevel` runs `mesh.bevel` as one undo step; `Cancel preview`, `Escape`,
  viewport primary press/click, selection changes, tool/mode changes,
  tessellation/cage changes and successful commands clear it. Pickers keep it
  until a file is chosen. Save, export and autosave wait while a preview is
  active with a status message, so the visible bevel matches disk. The preview
  is app-only and is not saved. `check_bevel`/`bevel_checked` share validation
  and the op between `mesh.bevel` and `preview_bevel`.
- Auto-mesh (`ops::auto_mesh`, `Document::preview_auto_mesh`, `mesh.auto_mesh`)
  merges selected pieces via inset openings on the closest facing faces and a
  quad/triangle tube, Taubin-smoothes new joint vertices, keeps unselected
  pieces and refuses surface curves. It supports shifted, rotated and touching
  pieces (recessed openings), falls back to the closest face pair when no
  facing pair is in range, aligns loops by minimum twist cost and splits bent
  quads and n-gons so Quads output has no n-gons. Options: `bridge_distance`
  (0.001..=10, default 0.25), `smooth`/`smooth_iterations` (1..=8, default 2),
  `poly` `quads`/`tris`. In the app, adding from the Model shelf, first-run
  screen or Generator panel switches Selection Mode to Object; viewport
  right-click offers Auto-mesh for 2+ pieces and opens `AutoMeshDialog` with
  live preview, Bridge distance, Smooth joins, Smoothing iterations,
  Tris/Quads, Apply Auto-mesh/Cancel (Escape/backdrop). Preview replaces the
  document and paint mesh in the viewport, adds no undo step, and blocks
  save/export/autosave; Apply is one undo step.
- Hover hints: every button, toggle, checkbox and menu choice has a plain-language tooltip for new 3D users. `hints::hover_hint` shows the hint on enabled and disabled controls; `hints::menu_hint` shows a tooltip-layer hint beside the menu row for popup/context menu items because egui hides normal tooltips while a popup is open. It prefers the right or left side of the row, then above or below, so the hint stays inside the screen and off the open menu. `AGENTS.md` requires a hint and a hover test for each new control; the source guard test `every_button_and_menu_choice_uses_a_hint_helper` fails on a raw button or menu choice, and `menu_hints_stay_on_screen_and_off_the_open_menu` checks placement near screen edges.
- UI: `N` opens the panel; `Shading & smoothing` has `Shade angle`,
  `Sharp`/`Smooth`/`Auto` edge overrides, `Bevel width`, `Bevel segments`
  (1–4), `Bevel profile` (0–1), `Apply bevel`, `Cancel preview`, the bevel
  preview readout and `Smooth (Taubin)`. `Tessellation (Catmull-Clark)` has
  `Tessellation level`, `Tessellation target`, cost readout, `Bake` and
  `Cage toggle`; `Tab` swaps cage/surface (handled before widget focus, off
  while picker is open or a command bar is active), and the modal picker still
  owns keys. Rail `Bevel` applies the panel width/segments/profile.
- `.simp` optional version-1 fields: `shade_angle_deg`, `sharp_edges`,
  `smooth_edges`, `tessellation_level`, `tessellation_target`; missing fields
  load defaults (30°, none, level 0 whole).
- Command docs: `mesh.tessellate`, `smooth.shade`, `smooth.edge`,
  `smooth.taubin` are in `TOOLS.json`/`MANUAL.md` and CLI examples; docs drift
  test covers them.

## M4 sculpt datapoints

- Core `simp_core::sculpt` (`stroke`, `paint_mask`): Draw moves along area-weighted vertex normals by `DRAW_DEPTH × radius`, invert pulls in; Grab moves by `dab.drag × weight`; Smooth runs weighted Taubin (`LAMBDA`/`MU`); Flatten moves toward the weighted local plane; Pinch pulls tangentially toward the dab centre (`PINCH_RATE`); Crease pushes inward with squared falloff (`CREASE_DEPTH`), invert raises. Pressure scales weight; mask scales by `1 − mask`; selection gives selected verts weight 1 and a falloff ring to others over the brush radius. Symmetry mirrors dabs across object X/Y/Z and snaps to 1e-5; mirrored copies are computed from one snapshot and overlapping moves averaged. Topology is never changed.
- Commands: `sculpt.stroke` and `sculpt.mask` are in `COMMANDS`; docs/ai regenerated with schemas, examples and a Sculpt semantics section (including no-remesh guidance). `sculpt.mask` paint/erase updates `Document.mask`; `clear: true` requires a mesh, ignores dabs and is a no-op when already empty. Refused calls add no history and leave mesh/mask/last_command unchanged.
- `Document.mask` is part of history snapshots and `.simp` files (`mask` optional, validated 0..=1 and vertex-count checked); topology-changing edits clear stale masks; `io.save`/`io.load` and app autosave keep it. App saves/loads clear mask on `replace` then restore loaded mask.
- App Sculpt mode (`2`): shelf/rail offer all six brushes plus radius, strength, falloff menu, X/Y/Z symmetry, Mask toggle and Clear mask; each has `hover_hint`/`menu_hint` and a hover test. Viewport drags raycast the surface, place dabs every `0.3 × radius` (Grab uses one dab with screen-plane drag), read touch `force` pressure (mouse = 1.0), honor Ctrl/Shift, show a dark mask overlay and brush ring, and commit the collected dabs through `sculpt.stroke`/`sculpt.mask` on release as one undo step. `Escape` clears overlays then clears the Sculpt selection without history. Shelf wraps and fits at 720 px; app tests cover all brushes, undo, mask block/overlay/clear, soft selection, symmetry, Escape, hover hints and save/autosave mask.
- Audit follow-up: `paint_mask` averages coincident mirrored copies so dabs on a symmetry plane paint once and zero-pressure dabs keep the mask empty; `Document::edit`/`edit_mask` skip history when state is unchanged; app pressure persists across frames without touch events and resets on touch end or mouse press; app dabs sample and raycast pointer path points before spacing at `0.3 × radius`; `Escape` closes an open popup with `egui::Popup::close_all` before clearing the Sculpt selection; manual notes non-planar sculpted quads can fail `simp check`.
- Acceptance: a subdivided cube (blob) sculpted with several brushes/falloffs/symmetry/mask becomes a rock-like irregular mesh while vertex/edge/face counts stay fixed, every stroke is one undo step and undo restores the prior positions/mask.

## M5 paint datapoints

- Vector paint (2026-12-25): shapes-only Vector UVs core, exports and live GUI tools/UV preview are built. `Paint` stores `PaintMode` and `VectorPaint` (exclusive with Pixel; mode lock error `"clear all paint before changing paint mode"`); vector rasterization resolves the topmost shape per 4×4 subsample in layers of opacity-0 or opaque-solid shapes (other layers composite shape by shape), normalises shape coverage to the 4×4 subsamples inside the UV chart, evaluates fills at the pixel centre, uses Pixel layer blend math and bleeds 4 px; Vector composite speed (2026-12-27): `vector_composite_at` culls each layer's shapes per 64-texel tile (`VECTOR_TILE`, `vector_tile_shapes`; same pixels, paint order kept), returns the channel background straight away for a channel with no shapes, and paints row bands on scoped threads (`fill_rgba_rows`; wasm stays single-threaded); `rasterize_uv_coverage` scans face chunks on scoped threads through `rasterize_uv_faces` with a per-thread OR merge; `preview_png_256` samples `preview_rgba(Base, min(resolution, 256))` for Vector paint instead of a full-resolution composite (Pixel paint keeps its full-resolution composite and nearest downsample, so Pixel thumbnails are unchanged); `Paint::texel_rgb(channel, uv)` gives the RGB of one texel for the Pixel and Vector Pick tools through `vector_texel_coverage` (coverage flag and 4x4 chart mask of one texel; no bleed padding) instead of `composite(channel)`; `ShapeKind::contains`/`to_local`/`point_in_polygon`/`touch_pixel`/`fill_rgb`/`sample_mask_at`/`Value::rgb`/`value_at` carry `#[inline]`; `vector_tile_shapes` clamps shape bounds with saturating arithmetic; `bake_with_paint_at` and GLB/OBJ `_at` variants bake Vector paint at 64..=8192 (default preview size; Pixel rejects the override); Vector `.simp` ZIP stores `doc.json` (`paint_mode`), `meta.json` (`paint_mode`, `vector_version`, `channels`), source `vector.json` and `preview.png`, with no `tex/` or texture fields; `io.export_vector_uvs` uses the shared `finish_export` preflight and writes the Vector UVs folder; GUI Export dialog has an `Export Vector UVs…` button (disabled with a hint unless unwrapped Vector) and folder picker purpose. The GUI Vector pass adds the first-open Pixel/Vector chooser (Paint tab or Paint hotkey calls `request_mode`; Cancel/Escape/backdrop keeps mode Unset and stays out of Paint), Shape/Brush/Gradient/Select/Erase/Pick tools on the UV Editor and model viewport (`vector_rail`/`vector_shelf`/`vector_paint_ui`; Shape click, Brush drag batches separate stamps within limits as one undo step, Gradient shape, Select pick+translate, Erase pick+remove, Pick composite sample+pick, Escape cancels live drags), live drag previews with the model viewport using `Paint::vector_preview_at` (≤256 px) and the UV Editor using `Paint::preview_rgba` at panel resolution, release sending one command and Brush/Select drag samples staying on UV islands, shelf shape kind/size/aspect/rotation/sides/opacity/gradient end/layer/height view/Auto unwrap/Clear, Vector rail shortcuts, selection outline/pointer ring, and a UV Editor preview cache key (`UvPreviewKey`) with mode, layer channel and Vector source fingerprint. Generator paint options: every one of the 77 kinds has a recipe with three labelled colours (recommended defaults) and applicable patterns. `mesh.generate` accepts optional `paint_mode` and `paint` (`true`, `false` or `{mode, colors, pattern}`), validates names, colour keys, hex colours, patterns, conflicting modes and content locks before generating, uses defaults for omitted colours/pattern, keeps old paint on append and paints only new faces. Solid paints each face region flat. Stripe and spot patterns keep the same colours and paint smooth shapes across faces: Pixel samples the 3D pattern per texel with 2×2 antialiasing, and Vector adds editable clipped stripe-band and 32-sided round-spot polygons over the opaque face colours; all 77 high-poly kinds fit the Vector shape limits. Empty documents unwrap at 1024 px and paint in one undo step. The Generator panel offers a Paint colors checkbox, Pixel/Vector mode, three labelled colour pickers that reset on kind change, and a pattern dropdown. A live desktop Xvfb (1280x800, GL) check covered the first-open chooser (Escape and backdrop cancel keep mode Unset), Auto unwrap, all six Vector tools on the model and UV Editor, live previews in both views, Escape restore, channel/layer switches and undo. It caught and fixed a stale yellow UV selection outline during live Select moves and after layer switches (selection now clears when the layer changes). Deferred: compact and browser visual checks, tiled 4k/8k bakes, and RX 550 perf/Bevy level checks. Core/io/tools tests cover Vector save/load and refusal rules, shape commands, rotated ellipse/rect bounds (sin/cos order fixed), 4096/16384 shape limits and id overflow, bake maps and Vector UVs export; `paint::vector` tests cover geometry/fill/source validation and gradient interpolation, `paint` tests cover gradient/coverage/opacity/blend/bleed pixel values and `vector_preview_at` capabilities, and `export_vector_uvs_button_hint_picker_and_warning_flow` covers the disabled hint, folder picker and shared loss warning headlessly; nine new app tests cover the chooser/exclusivity, all Vector tools and live previews, Clear/layers, fit and hints at 720×480 and 390×844 with UV channel and shape-edit refresh, model viewport tools, shelf shape kinds/sizes/opacity, rail shortcuts/labels, island-only Brush/Select drags and odd polygon edge placement, and a `paint_ui` unit test covers the layer-channel hash; `simp-tools/tests/vector_uvs.rs` has 6 tests. `docs/ai` lists 83 commands.
- Export choice (2027-01-01): `ExportDialog.vector_export` (`VectorExportMode::{BakedUvs,KeepPolyShapes}`, default `BakedUvs`, stored in app state across dialog reopen) adds the Vector paint row and notes. `Baked UVs` keeps GLB/OBJ/card enabled and disables Vector UVs with a hint; exported GUI GLB embeds PNG maps at the paint resolution. `Keep Poly Shapes` requires unwrapped Vector paint (disabled hint otherwise), disables GLB/OBJ/card with hints (card keeps flat mesh colour and hair, not paint) and enables Export Vector UVs (`io.export_vector_uvs`) for SVG layer shapes and `vector.json`. Headless tests: `export_vector_paint_option_switches_between_baked_uvs_and_poly_shapes` (choice labels/hints, exclusive buttons, persistence, Baked GLB with embedded 64 px PNGs, disabled Vector UVs in Baked mode) and `export_vector_uvs_button_hint_picker_and_warning_flow` (selects Keep Poly Shapes and writes layer SVGs). Responsive layout (2027-01-01): the Export dialog sizes to the window width and height, shrinks previews at short heights and narrow widths, stacks the worst-angle check below the previews below 555 px, and uses a vertical scroll fallback; `export_dialog_fits_at_compact_sizes_with_vector_paint_choice` checks both choices at 720×480 and 390×844, non-overlapping action buttons, and the short-window scroll fallback. A live Xvfb check at 1280×800, 720×480 and 390×844 found and fixed clipping (the fixed 580 px width overflowed 390×844 and the tall dialog overflowed 720×480).
- Paint speed (2026-12-27, Vector drag and 40k-poly scene): `Paint` caches coverage and 4x4 chart sample masks per resolution in `CoverageCache` (shared by `clone()` and `vector_preview_at`, ignored by `PartialEq`); Vector composite uses 16-texel tiles (`VECTOR_TILE`), precomputed shape bounds (`VectorTiles`/`pixel_touches`), topmost-first resolution of opaque solid layers with early exit, and specialised `sample_mask_at`; `Paint::composite_region_rgba(channel, x, y, w, h)` matches the full composite in a rect (expands by `PADDING_PX` then bleeds the frontier) and `Paint::vector_change(old)` returns `Unchanged`, `Region(channel, bounds)` for one channel of added/updated/removed shapes or `Complex`; `bleed_padding`/`bleed_padding_region` visit only the uncovered frontier beside known texels; Pixel `composite`/`preview_rgba` hoist active layers out of the texel loop; `point_at_uv` rejects faces by UV bounds before walking/triangulating them (~0.07 ms at a serpent face). Serpent live Select/Move drag frame (was ~80-110 ms): clone ~0.5-1 ms + `vector_change` ~0.1 ms + region composite ~4-7 ms for a 128x461 rect (59k texels), small shapes much less; the app skips the live viewport upload for regions over `VECTOR_LIVE_MAX_REGION_TEXELS` (64k texels; 11 of 649 serpent shapes, worst 504x318 = 160k texels at 11-13 ms) so those sync once on release; UV Editor preview is frozen during the drag. `point_at_uv` and all half-edge walks are bounded. Pixel 1024 cube: `base_rgba` 27 -> 16 ms, `surface_rgba` 99 -> 53 ms, `preview_rgba(Base, 1024)` 17 -> 6 ms. 40k-face rigged animated plane (Vector paint 512): `refresh` 40-44 -> 12-15 ms, animate frame 58-67 -> 38-43 ms in the headless harness (includes its ~20 ms egui UI), `paint.shape.add` 52 -> 24 ms; `to_triangles_visible` 40-46 -> 7-10 ms.
- Vector opaque compositing (2026-12-26): a live GUI check of generator stripes and spots found dotted seams where adjacent opaque solid shapes meet at face edges and where UV chart-edge texels mixed with the default background. `Paint::vector_composite_at` now resolves the topmost shape per 4×4 subsample for layers whose shapes are all opacity 0 or opaque solid fill, and normalises shape coverage to 4×4 UV-chart sample masks from the shared `rasterize_uv_coverage` traversal (`rasterize_coverage_and_samples`), ignoring samples outside the chart so covered chart-edge texels keep alpha 1. Translucent and gradient layers keep sequential compositing. Tests: `paint::tests::adjacent_opaque_vector_shapes_share_coverage_without_seams`, `paint::tests::vector_chart_edge_texels_keep_full_colour_and_alpha` (off-center chart rectangle, composite and preview, opaque and translucent layers) and `paint::generator::tests::vector_patterns_keep_solid_colour_across_face_edges` (every covered solid Vector texel across face/chart edges equals its topmost shape colour). Live Xvfb recheck: Vector stripes and appended spots have no seams; Pixel spots/appended stripes, UV Editor previews and Vector brush commit still render correctly.
- Core: `crates/simp-core/src/paint/mod.rs` — `Paint` (shared `Arc<SharedUv>` with `UvLayout { faces, corner_verts }` plus a unique layout version, shared `Arc<CoverageMask>` with bytes plus a unique `coverage_version`; `shares_uv`/`shares_layout` are cheap pointer/version checks, `snapshot_matches` is the app sync check, equality falls back to contents), `UvLayout`, `Channel::{Base,Roughness,Metalness,Height,Occlusion,Emissive}`, `CHANNEL_COUNT = 6`, `LEGACY_CHANNEL_COUNT = 4`, `Channel::is_color` (Base, Emissive), defaults Base `#ced7e5` / Roughness 0.65 / Metalness 0 / Height 128 / Occlusion 255 / Emissive `#000000`, `from_meta` loads legacy 4-channel metadata with empty default Occlusion and Emissive stacks (new saves write 18 layers), `BlendMode::{Normal,Multiply,Add,Overlay,Erase}`, `LAYER_COUNT = 3`, resolution 64..=2048 default 1024, `PaintStrokeOptions`, `PaintFillOptions` (with `invert`), `PaintMeta`, PNG helpers and height→normal bake strength 8.0 (glTF/OpenGL +Y up: green rises toward the image top). `Paint::unwrap` uses xatlas-rs-v2 with a face-indexed triangle lookup, normalizes texel UVs, maps corners by vertex id and rejects a face split across charts; coverage rasterized by UV triangles; cached coverage/sample `CoverageCache` matches entries by shared UV layout pointer; `point_at_uv` maps a UV back to the first containing face and 3D point (inverse of `uv_at_point`, tested on face centres, UV corners and cylinder n-gon caps), and `uv_triangles` triangulates UV faces for drawing; layers are lazy `Arc<Vec<u8>>` RGBA with a cached painted-texel count; `composite` bleeds 4 px into uncovered texels; `preview_rgba(channel, side)` shares the private `blended_pixel` layer loop with `composite` and samples at a smaller side for the UV Editor preview without the padding pass; a parity test checks preview and composite pixels agree on covered texels across blend modes, opacity and all six channels; `surface_rgba` packs roughness/metalness/height/occlusion for the viewport and `metallic_roughness_rgba` packs glTF metallic-roughness; `validate(mesh)` checks strict layout/corner-vertex match, layer names, UV range, layer lengths and opacity. `append_faces(mesh, old_face_count)` keeps existing UV entries, layer pixels and covered texels and packs each new face into its own free square atlas cell: it blocks texels within a padding margin of old coverage (tries 8, 4, 2, 1, 0 px), packs cells bottom-up with an up-height scan, tries cell sizes from the free-area bound down in 10% steps (prefers a cell of 2 px or more even at a tighter margin; keeps the highest-margin 1 px fallback), projects each face onto its plane fitted into its cell (regular-ring fallback for degenerate faces), rasterizes coverage for the new charts and ORs it into old coverage, and refuses when no free cell fits each new face. Tiny 64 px atlases can leave little or no margin around old charts; 1x1 px cells cover triangles and n-gons too. The atlas packing helpers live in `paint/atlas.rs` (`allocate_new_face_cells`, `floor_sqrt`, `dilate_coverage`, `pack_face_cells`, `face_chart_uvs`) and `append_faces` calls them.
- Commands: `paint.unwrap`, `paint.set`, `paint.stroke`, `paint.fill`, `paint.clear`, `paint.mirror`; all go through `Document::edit_paint` (history snapshot includes `Paint`, no-op leaves no history, refused leaves state unchanged). `paint.fill` takes `invert` for height; `paint.stroke` height `invert` flips the value and other channels ignore it. Topology changes clear paint; `mesh.transform`/sculpt keep UV layout and paint; new primitives/imports/load replace it. History is a 6-tuple including mask and paint.
- Persistence: unpainted `.simp` remains JSON v1 (`DocFile::save` refuses paint metadata); painted files use stored ZIP writer/reader `io/zip.rs` (`PK\x03\x04`, CRC32; entries `doc.json`, `meta.json` with units/app version/created/modified, 256 px `preview.png`, `tex/<channel>/<layer>.png`) via `save_with_paint`/`load_with_paint` returning `PaintedParts` (mesh, selection, hair, tessellation, mask, paint). `save_with_paint` validates paint against the mesh first. Loader sniffs ZIP; bare JSON with paint metadata refused; ZIP `meta.json` checks format/version/container/units/layers/resolution; 18 layers (6 channels) are current and 12 layers (4 channels) load as legacy, with mismatched layer counts refused.
- Export/check: `bake_with_paint` returns `BakedPaint { resolution, base, metallic_roughness, normal, occlusion, emissive }` with optional maps only when that channel has painted texels; `BakedPaint::orm_rgba` packs R occlusion (255 when absent), G roughness, B metalness, A 255. GLB `export_with_paint` adds embedded PNG images, textures/sampler, `TEXCOORD_0`, VEC4 `TANGENT` (per-vertex +U tangent, bitangent `cross(N,T)·w` along −V) and PBR texture indices; painted occlusion makes the metallic-roughness image ORM and adds `occlusionTexture` pointing at it, and painted emissive adds an sRGB PNG, `emissiveTexture` and `emissiveFactor: [1, 1, 1]` (otherwise GLB keeps 3 images); OBJ `export_with_paint`/`write_with_paint` adds `vt`, `map_Kd`/`norm`/`map_Pr`/`map_Pm` lines and sibling PNG files named `<stem>_*` from the baked maps (spaces replaced by `_`), plus `map_Ke` and `<stem>_emissive.png` for painted emissive (OBJ has no occlusion map); `write_with_paint` returns the written file names in order (OBJ, MTL, then paint PNGs), and `io.export` sends them straight into the `finish_export` receipt, which also holds the shared confirm gate; `io.export` refuses paint when preview mesh differs from cage UVs and tells the user to set the preview level to 0 (baking clears paint). `CheckReport` adds `paint_resolution`, `paint_layers`, `paint_uv_faces`, `paint_uv_problems` (included in summary) and `check_with_paint_on` validates paint against the cage; `simp check` uses it.
- Repeatable Bevy 0.20 check: `tools/bevy_glb_check/run.sh` (standalone crate, not in the root workspace; modules `main`, `fixture`, `bevy_check`, `render_check`) builds the 1 m painted cube fixture in-process with `simp-tools` (1024 px unwrap, six face colours, front roughness 0.25, right metalness 0.85, raised bar, inverted groove, raised dot), exports it with `io.export`, loads it in headless Bevy 0.20.1 (Vulkan offscreen, pipelined rendering disabled, 900×700 target, screenshot about 120 frames after inspection) and runs 33 checks: 1 scene, 1 mesh, 1 material, 1 mesh entity, 24 verts/36 indices, 1.000×1.000×1.000 m bounds, NORMAL/UV0/TANGENT (unit length, w ±1, perpendicular), UVs in 0..=1, `GltfMaterial` and spawned `StandardMaterial` base/MR/normal textures 1024×1024 (base `Rgba8UnormSrgb`, MR/normal `Rgba8Unorm`), base colour texture at all six face centres, MR texture at all six face centres (front roughness 0.25, right metalness 0.85), flat normal at all six face centres, foreground pixels, face colours (front `[245,56,48]`, right `[26,107,47]`, top `[64,93,240]`), front highlight `[255,255,255]`, raised bar upper edge bright/lower dark, sunken groove left dark/right bright, raised dot upper-left bright/lower-right dark. Default run removes its temp GLB and PNG; failure keeps the PNG if it exists and exits 1; missing `--glb` files or `--png` directories fail immediately. `--glb <path>` checks an existing export of the same fixture; `--png <path>` keeps the render. Verified 2026-12-17 on RX 550 Vulkan (33/33 pass; `--glb` with a flat red painted cube fails 8 checks and exits 1).
- Repeatable Bevy imposter WESL check: the exported `bevy_impostor` example takes `--check <out.png> [azimuth_deg] [elevation_deg]` to render one 256×256 orthographic view headlessly through `impostor.wesl` on a black clear (exits non-zero if the shader asset fails to load or the capture is blank). `tools/bevy_impostor_check/run.sh` (standalone crate, modules `main`, `args`, `check`) exports the recipe 07 4×2 mushroom card with `io.export_impostor`, verifies the folder and both shader copies against `IMPOSTOR_WESL`, builds the example, runs `--check` at all 16 card check directions and compares each render with the shipped WGSL card at the card gate (mean under 4/255, under 1.5% above 32/255). `--card <dir>` checks an existing export; `--png <dir>` keeps renders; default removes temp files and failure keeps them. Verified 2026-12-26 on RX 550 Vulkan (Bevy 0.20.1): 16/16 views pass; 15 views match WGSL exactly (0.000 mean, 0.000% high), 315°/22.5° is worst at mean 1.647/255 and 0.824% high; tool fmt/clippy pass.
- Renderer/app: `TriMesh.uvs`; `Viewport` paint pipeline/bind group with base and emissive stored as `Rgba8Unorm` (sRGB decoded in `viewport.wgsl` so GL needs no view formats) and linear surface (roughness/metalness/height/occlusion in alpha) texture, sampler, `Globals.params`, derivative-tangent bump shading, occlusion-scaled ambient light, added decoded emissive light, height-only view; `set_paint` reuses 18 premultiplied layer slices in one texture array + coverage + base/surface/emissive composites (85 MB at 1k; Pixel paint only since 2026-12-28: Vector paint skips the layer array and has the default-off `set_vector_base_shader` Base shader prototype, see above) and skips unchanged layers; coverage uploads and layout/coverage change checks use the shared UV pointer and `coverage_version` (`uploaded_coverage_version`, no stored coverage copy) instead of deep compares, app paint sync uses `Paint::snapshot_matches`, and the UV Editor preview key uses `uv_version()` instead of hashing UV faces; the composite shader samples the layer array and coverage with two texture bindings to stay under the 16-sampled-texture stage limit; `set_height_view`. GPU paint pass (`paint_dab.wgsl`, `paint_composite.wgsl`): `Viewport::paint_dabs` draws instanced dab quads into the active layer with premultiplied over/erase blend then composites only the dab bbox + 4 px via a scissored fullscreen pass (local padding average); it records the per-slot dab rectangle plus padding in `live_rects`. On Pixel brush release, `set_paint` uses `sync_live_pixel_region` to upload only that rectangle from the CPU layer and recomposite it on the GPU, marking the new pixels uploaded; it avoids a full 4 MiB layer upload and full CPU composites, and falls back when other layers, metadata, layout or coverage changed or `live_composite_full` is set; `update_paint_composite` recomposites the full texture on the GPU for layer-opacity drags with no CPU composite or upload per move, and release syncs once; ~0.8 ms extra per 3-dab frame on RX 550 Vulkan at 1280×749. App `Mode::Paint` (`crates/simp-app/src/paint_ui.rs`) uploads cage + UVs, rail Brush/Fill/Erase/Pick, shelf channel buttons for Base/Rough/Metal/Height/Occlusion/Emissive, colour picker for Base/Emissive, value for scalars, size/hardness/flow/opacity/invert (enabled only for Height)/layer/height view/unwrap, right panel resolution/unwrap/layer chips/blend menu/layer opacity (live GPU composite, drag batches one undo step)/fill/clear/mirror buttons, Paint-only right-side UV Editor panel (active-channel preview texture sampled at panel width via `preview_rgba`, grid, UV outlines, hovered u/v readout, brush ring or pointer circle; hovering an island maps UV→model via `point_at_uv` and draws a round marker on the model in the viewport; depth-checked hidden points use a dashed muted ring and `hidden` readout; Brush/Erase drags and Fill/Pick clicks work directly in UV space on islands, gap clicks show `paint: no UV island under pointer`; live preview updates from strokes started on the model or in the UV Editor), brush ring, live `PaintDrag` (path-sampled dabs every 0.25×radius drawn on the GPU, CPU `paint.stroke` one undo step on release, Escape/undo/redo/tool change cancel a live stroke or opacity drag and restore GPU), click fill/pick; paint commands that keep the UV layout (`id.starts_with("paint.")` and unchanged `Paint::uv_version()`, covering `paint.stroke`/`fill`/`clear`/`mirror`/`set`/`mode`/`shape.*`) run `refresh_paint_only` + `sync_paint_only` and skip `upload_mesh`, reusing the mesh report, GPU vertex/index buffers and paint UV list (only paint textures sync; `paint.unwrap` or any UV-replacing paint command, and an active bevel preview, still run the full refresh); `refresh_paint_only` sets `dirty` only when `Document::revision()` changed (read-only pick and no-op edits stay clean), checked by `paint_only_commands_reuse_the_mesh_buffers_and_uv_list`; height view only applies in Paint mode; every control has a hover hint; `--demo-paint` dev flag scripts live strokes and prints live frame time + RSS. Tests: core paint/io/glb/check (including `preview_rgba`), tools registry paint/undo/save/load/export, renderer paint texture + GPU dab/erase/height/multiply/region-limit/restore tests + all-blend/opacity-update/scalar-invert composite comparison, app hint/UV Editor hover/brush/fill/pick/erase/gap/undo/Escape tests, preview refresh after fill/undo/opacity/channel switch, live preview refresh when a dab repaints covered texels, UV Editor drag cancel on Escape/tool change with preview pixel restore, live preview from faces and the UV Editor, and browser smoke UV Editor Brush/Fill/undo checks that verify the saved layer PNG. Measured: Xvfb llvmpipe GL 1280×800 `--demo-paint` 18.47 ms mean live frame (54 fps), 232.5 MB RSS / 244.1 MB peak with the 256 px UV Editor preview and lightweight cache key (22.80 ms before the cache-key fix; 53.17 ms with a full 1k preview; earlier 19.26 ms run without the UV texture); RX 550 Vulkan offscreen viewport-only benchmark 1280×749 3.13 ms live vs 2.35 ms render-only, 116.7 MB RSS / 134.5 MB peak; no hardware full-app frame time yet. Checked in the Khronos glTF Sample Viewer (release build, Firefox on Xvfb llvmpipe WebGL2) and Bevy 0.15.3 (headless Vulkan offscreen): a 1 m painted cube loads at 1×1×1 m, all six face colours/UVs and roughness/metalness channels match, and the validator reports 0 errors/0 warnings/0 infos with missing-tangent ignoring off. The check fixed a green-flipped normal map (raised height looked sunken) and added GLB `TANGENT` (removes the validator warning and Bevy tangent generation). Workspace has 643 tests; `.simp` stores polygons in `doc.json`. Live Xvfb checks (2026-12-17, 1280×800, llvmpipe GL) with real XTest input confirmed two cancellation paths: a configured Paint Fill shortcut pressed mid-stroke cleared the live dab, and Escape pressed mid layer-opacity drag restored the GPU composite and opacity field; both viewport crops returned to the document baseline with no history change; hovering visible islands showed the solid round marker, a hidden island showed a dashed muted ring with a hidden readout, and gaps cleared the marker. Details in `DIARY.md`.

## M5b rig datapoints

- Scope built: core bone and weight model, procedural motion generators
  (`rig/procedural.rs`), auto-bone and distance weights (`rig/auto.rs`), weight
  paint brush (`rig/weights.rs`), pose deformation (`rig/pose.rs`), keyframed
  bone paths (`rig/keyframe.rs`), animation presets (`rig/presets.rs`:
  `AnimationPreset::{Idle,Walk,Run,Talk,Wave}`), connected bone editing
  (`BoneEditPart`/`Skeleton::is_connected`/`Rig::edit_bone_connected`), world
  pose rotation/translation (`Pose::rotate_bone_world`/`translate_bone_world`),
  commands `rig.auto_bone`/`rig.add_bone`/`rig.edit_bone`/`rig.remove_bone`/
  `rig.set_key`/`rig.remove_key`/`rig.clear_path`/`rig.evaluate`/
  `rig.distance_weights`/`rig.weight_paint`/`rig.pose`/`rig.reset_pose` and
  `anim.add_preset`, app `Mode::Animate` bone tools (including Move Bone and
  connected Add/Edit), weight-paint UI with posed preview, skeleton display,
  shelf timeline with scrubbing/playback, key dots that drag to retime with
  snapping, selected-bone priority on overlapping keys, a hover key label and
  a moving-bone label, Idle/Walk/Run/Talk/Wave preset buttons,
  visible paths, per-bone pose controls, and `.simp` rig/pose/animation fields.
  Core tests cover connected edits, pose world rotation, auto-bone joints,
  keyed rotation and `move_key`; app tests cover timeline scrub/playback
  (`animate_timeline_scrubs_keyed_rotation_and_plays`), key-dot drag snapping,
  label/status, one undo step and Escape cancel
  (`animate_key_drag_retimes_snaps_shows_bone_and_undoes`), Move Bone
  posing and deforming the mesh
  (`animate_move_bone_poses_the_connected_chain_and_skinned_mesh`) and
  connected Add/Edit (`animate_add_and_edit_bones_keep_connected_joints`). App
  tests `mode_switch_cancels_a_live_weight_stroke` and
  `rail_click_cancels_a_live_pose_preview` drive real pointer and key events;
  the first switches mode with key `1`, the second clicks the Weight Erase rail
  button. Whole-object
  mesh transforms move the rest rig; edits that keep the vertex count (partial
  moves, sculpt, push/pull, GUI drags) keep the rig, pose and animation and
  pose from the new rest shape; vertex-count changes clear them. `simp check`
  reports rig bones, weighted/unweighted
  vertices, bad weight sums and rig problems. Remaining M5b slice: GLB
  skin/clip export.
- Animation presets: `AnimationPreset::{Idle,Walk,Run,Talk,Wave}` in
  `rig/presets.rs` turns a skeleton into ordinary keyed main-bone paths with 8
  intervals (9 keys per bone; last key phase 0 for an exact loop) and local
  delta rotations converted from world-space motion. `rig::presets` durations are
  Idle 2.0 s, Walk 1.0 s, Run 0.6 s, Talk 2.0 s and Wave 1.2 s. Walk/run key
  hips, spine, chest, head, both leg chains and arm chains (run has larger
  stride/swing, bent elbows and forward lean); idle keys core and arms; talk
  keys head/chest/spine and both arm/hand chains; wave raises the right arm
  chain (left fallback) with chest/head sway. Missing main bones are skipped and
  extra bones are not keyed. `AnimationPreset::replace` swaps the whole
  animation on success and leaves it unchanged on `PresetError`. Command
  `anim.add_preset` (`preset` enum string or label, optional 0..=600 s `time`
  default 0 s) replaces every path, rebuilds the pose from rest, evaluates at
  `time` and is one undo step; out-of-range time is refused. App Animate shelf
  first row shows `preset` and Idle/Walk/Run/Talk/Wave buttons (iterated from
  `AnimationPreset::ALL`); applying cancels live pointer edits, sets timeline
  length to the preset duration or the requested command time when longer,
  seeks the playhead and reports `"<Label> preset: keyed N bones on the
  timeline"`. When undo/redo changes the animation, the app extends a too-short
  timeline to the restored key end, clamps the playhead and re-evaluates the
  restored clip from rest. Tests: 7 core preset tests, tools
  `anim_presets_replace_keyed_paths_evaluate_persist_and_undo`, app
  `animate_presets_fill_the_timeline_and_keep_tools_working` and
  `animate_preset_undo_restores_timeline_and_pose`.
- Keyframe paths: `BoneKeyframe { time, position, rotation }` and `BonePath`
  store model-space bone head positions and local delta rotations; positions
  sample linearly and rotations slerp between keys. `Animation::apply` computes
  local pose translations and applies sampled rotations so the posed skeleton
  follows the path both in the viewport and in `rig.evaluate`.   `rig.set_key` adds/replaces a key (optional position and Euler XYZ degrees rotation),
  `rig.remove_key` removes one and re-applies remaining paths, `rig.clear_path`
  clears one bone (optional `time`, default 0 s) and `rig.remove_bone` drops
  that path. `rig.set_key`/`remove_key`/`clear_path`/`evaluate` rebuild the
  whole pose from rest before applying remaining paths, so child translations
  are re-solved after a parent path changes. Keyframes persist in `.simp`
  `animation` (`BoneKeyFile.rotation` defaults to identity) and undo snapshots.
  The app draws the selected bone's keyed path and key markers in Animate mode
  (other paths stay hidden so long multi-bone clips stay readable), and its
  timeline shows ticks, key dots merged by key time across all bones and a
  draggable playhead with looping
  Play/Pause (Space in Animate); clicking a key dot selects its bone and exact
  key time (extending the timeline if needed); scrubbing and playback rebuild a
  fresh rest pose before applying keyed motion. Add Bone, Edit Bone and Remove
  Bone display and pick the rest skeleton; Add starts on the selected bone's
  tail and connected Edit moves joined joints and children. Escape cancels any
  live pointer edit including Edit/Move/Add Bone drags. Regression tests cover
  posed rest-handle tracking, Escape cancellation of all three drags, legacy
  files without rotation and clear-path child re-solving.
- Bone tree: `Skeleton` has at most `MAX_BONES` (256) bones and one root when
  non-empty. `Bone` stores name, parent, rest head and tail in object space
  (metres, Y up); zero-length (<= 1e-6 m) and non-finite bones are refused.
  Names are non-empty and unique; parents must exist, cycles and a second root
  are refused. `add_bone`, `set_bone_rest`, `set_parent`, `find`, `root`,
  `children`, `is_ancestor`, `bones` and `validate` cover building and editing.
- Rest transforms: bone +Y runs head to tail (`Quat::from_rotation_arc`);
  `rest_world` = rotation about the rest head, `rest_local` = parent rest world
  inverse × rest world (root uses rest world), `rest_world_matrices` and
  `inverse_bind_matrices` in bone index order. Tests check bone origin and
  direction, parent×local = world and inverse bind × world = identity.
- Weights: `SkinWeights::new(vertex_count, bone_count)` starts with empty
  influence lists. Each weighted vertex has 1..=4 `Influence { bone, weight }`
  entries, stored descending by weight then bone index (zero entries dropped).
  `set_weights` normalizes positive weights to sum 1 (dividing each weight by
  the sum, not multiplying by `1 / total`, so subnormal weights stay finite)
  and rejects >4 entries, duplicate bones, unknown bones, non-finite/negative
  weights and no weight, leaving old weights unchanged on error.
  `weights(vertex)` and `weight_for(vertex, bone)` index like a slice and panic
  out of range; setters return errors. `set_bone_weight` paints one bone
  0..=1: others share `1 - weight`, 1 drops others, 0 drops that bone (last
  bone refused), positive with no other influence becomes 1, a fifth partial
  bone is refused. `set_bone_count` refuses shrinking past a used bone.
  `validate` catches no weight, sum off by more than 1e-4, unknown/duplicate
  bones, non-finite/negative weights and too many stored slots (tampered
  storage tests in `weights.rs` cover off-sum, bad values and duplicates).
  Bone rest checks reject finite endpoints whose difference or length is not
  finite (for example 3e38 and -3e38).
- `Rig::new(vertex_count)` starts empty; `add_bone` adds a skeleton bone and
  resizes weight bone count; `from_parts` requires equal bone counts;
  `set_bone_rest`, `set_parent`, `set_weights`, `set_bone_weight` delegate;
  `validate(vertex_count)` checks tree, bone count, mesh vertex count and all
  weights. `RigError` wraps `SkeletonError`/`WeightError` and count mismatches.
- Auto-bone and distance weights (`rig/auto.rs`): `auto_bone(mesh)` measures
  bbox extents, picks the body axis (Y when the Y extent is at least half the
  largest extent, otherwise the longest side), takes the 25th-percentile radial
  distance × 1.6 as the body core, places `hips`/`spine`/`chest`/`head` along
  the core centerline (fractions 0, 0.3, 0.65, 0.85, 1), groups vertices
  outside the core into six directions (both axis ends and four lateral
  directions), and adds one or two bones from the nearest body bone to the
  farthest point of each significant extremity. Arm groups get
  `arm_l`/`arm_r` or `upper_arm_l`/`forearm_l` and `upper_arm_r`/`forearm_r`;
  other directions use `ext_front`/`ext_back`/`ext_top`/`ext_bottom`. It
  validates the tree and returns `AutoBoneError` for empty, non-finite or
  degenerate meshes. `Rig::auto_bone(mesh)` builds the skeleton and binds
  `distance_weights(..., DEFAULT_DISTANCE_POWER = 4.0)` in one step.
  `distance_weights(skeleton, positions, power)` picks the four nearest bone
  segments per vertex, weights each by `1 / (distance + 1e-4)^power` (power
  1..=8), normalizes and validates; `Rig::assign_distance_weights(mesh,
  power)` keeps the skeleton and checks vertex count.
- Weight brush (`rig/weights.rs`): `paint_weights(rig, positions, bone, dabs)`
  validates the rig and every `WeightDab { center, radius, strength, weight,
  mode }`; each vertex within `radius` moves toward `weight` (Paint) or 0
  (Erase) by smoothstep falloff × strength and is renormalized through
  `set_bone_weight`; erasing never removes the last bone. Errors are
  `WeightPaintError::{Rig,UnknownBone,NonFiniteCenter,Radius,Strength,Weight}`.
- Pose deformation (`rig/pose.rs`): `Pose::new(bone_count)` starts at rest;
  `set_rotation`, `set_rotation_degrees` (local Euler XYZ), `set_translation`,
  `set_bone`, `clear`, `is_rest` validate indices and finiteness.
  `world_matrices` = parent world × rest local × local delta (root rest world ×
  delta); `skin_matrices` = world pose × inverse bind; `deform_positions`
  computes normalized weighted sums `skin × rest position` and returns
  `PoseError` for count, bone, weight, position or finiteness problems.
  `Rig::skin_matrices`/`Rig::deform` and `Document::deformed_positions` wrap it.
- Commands and persistence: `rig.auto_bone` replaces the rig and binds weights;
  `rig.distance_weights` rebinds with optional `power`; `rig.weight_paint`
  accepts one `center` or a `dabs` list with `radius` (0.15 m),
  `strength` (0.5), `weight` (1.0) and `mode` (`paint`/`erase`), applying
  `paint_weights` in `Document::edit_rig`; `rig.pose` sets `rotation` degrees
  and/or `translation` metres on one bone; `rig.reset_pose` clears the pose.
  `rig.edit_bone` accepts optional `connected` and `part` (`head`/`tail`/
  `whole`) for joined edits; `rig.set_key` accepts optional `rotation` degrees
  and resets pose rotation on `rig.clear_path`/`rig.remove_key` removal.
  Document history is an 8-tuple including `Rig` and `Pose`; mesh replacement
  or vertex-count changes reset the rig and pose. `.simp` stores optional
  `rig` and `pose` fields (`DocFile::with_rig`, `load_with_paint_and_rig`),
  validated on save and load; commands and app save/open preserve them.
- App weight-paint UI: `Mode::Animate` (top bar "Animate (6)", key 6, no tool
  shortcuts), shelf Auto Bone / Distance Weights / bone picker / radius /
  strength / weight / Reset Pose, rail Paint and Erase tools, right-panel Rig
  summary/actions and per-bone pose angle fields (X/Y/Z degrees; live posed
  preview, one `rig.pose` command on release/focus loss), viewport weight-color
  face overlay (blue 0 to orange 1), posed skeleton and joint markers (selected
  bone cyan, others orange), brush ring, and drag strokes (`WeightStroke`)
  that paint live through `paint_weights`, restore the pre-stroke rig on
  release/cancel, and commit one `rig.weight_paint` command and undo step per
  stroke; clicks paint one dab and report "weights erased" in Erase mode.
  Animate mode shows the deformed mesh, and weight overlay, brush hit/ring and
  picking use the posed surface; the right panel opens with N.
- Rig lifecycle: whole-object `mesh.transform` and whole-object GUI gizmo
  drags move rest bones with `Rig::transform_rest` / `transform_rest_scaled`
  (`Drag` carries the press-time rig; `record_drag` and
  `record_drag_with_hair` record the press-time rig so undo restores it);
  every edit that keeps the vertex count (partial `mesh.transform`, sculpt,
  push/pull, `edit_all`) keeps the rig, pose and animation, which pose
  cleanly from the edited rest shape; edits that change the vertex count clear
  them. Document history uses the named `DocState` struct.
- Tests: 18 in `rig/tests.rs`, one corrupted-tree test in `skeleton.rs`, one
  tampered-storage test in `weights.rs`, and 15 procedural tests in
  `procedural.rs` (35 rig tests). Tools have the rig command round-trip/undo/
  save-load test and a whole-transform/partial-edit rig lifecycle test; the
  app has the Animate mode/shelf/overlay/skeleton/pose/reset/stroke/erase test.
- Procedural datapoints (`rig/procedural.rs`): all motion is model-space
  (`BoneMotion { bone, translation, rotation }`; translation is added to the
  rest head, rotation applied to rest orientation). `duration` is one cycle in
  seconds at speed 1; `speed` is a positive multiplier; phase values are turns.
  `RoundPath` (`MIN_CURVATURE_POINTS` 3, `MAX_CURVATURE_POINTS` 64) stores a
  closed Catmull-Rom loop; `size` is loop diameter, `direction` the loop's
  forward axis, `tilt` the plane rotation in radians; `set_size` scales around
  the centroid, `set_direction` rotates the loop on the shortest arc (no snap
  near model Y), `set_tilt` rotates around `direction` through the centroid,
  `set_point` edits one curvature point, `set_curvature_points` resamples the
  loop keeping point 0, `reset_points` restores the round loop. `RoundPhase` holds `alternate_by`
  (default 0.5 turn), `offset`, and per-selection `roles` (`PhaseRole::Primary`
  / `Alternate` radio choice; missing slots are Primary; max `MAX_BONES`);
  `set_phase_role` expands gaps with Primary. `sample_at(phase)` wraps,
  `preview_points`/`path_for_bone` build draw points, and `sample_selection`
  uses `time * speed / duration + offset + (Alternate ? alternate_by : 0)`.
  `ShufflePath` has `direction` (normalized), `length` > 0, `rotation` radians
  per cycle (signed), `duration`, `speed`; `translation_at_phase` ping-pongs
  linearly from `-direction * length/2` at phase 0 to `+direction * length/2`
  at 0.5 and back; `rotation_at_phase` spins around `direction` continuously;
  `rotation_speed` = `rotation * speed / duration`;   `preview_points` is the
  straight path; `swirl_points` is empty at rotation 0 and otherwise a helix
  of `rotation / TAU` turns around the path at radius `length * 0.08`
  (`SWIRL_RADIUS_RATIO`), drawn in `SWIRL_PINK` (RGBA 255,105,180,255).
  `swirl_points_at(time, samples)` spins that helix around the path at
  `rotation_speed * time`, so speed and duration change its motion.
  `Wiggle` has `width`/`length` >= 0 finite spans on model X/Z, `duration`,
  `speed`; each selection slot follows an XZ ellipse (`offset_at_phase`) with
  phase offset `index / selection_len` turns; `path_for_bone`,
  `individual_paths` (bone-tagged loops) and `sample_selection` expose them.
  Every parameter setter validates before changing and leaves old state on
  error; invalid params return `ProceduralError`. `ProceduralAnimation` wraps
  the three kinds with shared `duration`/`speed`/setters and `sample`.
  Skeleton bridge: each path has `model_path_for_bone` (rest head plus sampled
  offset; Shuffle uses `preview_points`, Round uses `path_for_bone`, Wiggle
  uses `path_for_bone` with selection index/len), `sample_skeleton` and (for
  Wiggle) `individual_model_paths` returning bone-tagged loops; selection
  indices are checked for range (`UnknownBone`) and duplicates (`DuplicateBone`).
  `ProceduralAnimation` dispatches `sample_skeleton`/`model_path_for_bone`, and
  `Rig::sample_procedural`/`Rig::procedural_path` delegate through its
  skeleton. Non-finite times (NaN/±inf) act as zero; overflowing cycle products
  fall back to zero and angles wrap safely, so motions stay finite.
  Tests (15) cover parameter validation, spline sampling and point/count edits,
  size/direction/tilt transforms including continuity crossing the near-Y
  fallback, phase radio/alternate/offset/cycling, shuffle end-to-end travel and
  sampled endpoints, rotation plus swirl radius/turns/pink constant and
  animated speed/duration/length preview response, wiggle per-bone paths/phase
  and ellipse geometry, setter no-change on error, enum sampling, negative/
  large/non-finite time wrapping, skeleton-anchored model paths and selection
  validation (including the Rig bridge), and empty selections.

## Autosave recovery datapoints

- `AutosaveOffer { save_path, autosave_path, timestamp, error, open_error }` in `main.rs`; `autosave_path(path)` is `<file>.autosave`; `newer_autosave(save_path)` offers a regular autosave only when its modified time is strictly later than the saved file (or when the save time is unavailable). `format_timestamp` shows UTC as `YYYY-MM-DD HH:MM:SS UTC` (tests use epoch, leap day 2000-02-29 and 2023-11-14 22:13:20 UTC). `error` holds a failed Recover/Discard action; `open_error` holds a saved-file load error when only recovery is offered.
- Picker Open (`load_path`) and `--open` startup check `newer_autosave`, including when the saved file is missing or cannot be loaded (the picker closes and the prompt shows `The saved file could not be opened: ...`; a normal launch with no path has nothing to check). The `Recover autosave` modal (`autosave_ui`) shows the save path, `Autosave time: ...` and `Recover`/`Discard` buttons (hit labels `Autosave Recover`/`Autosave Discard`) with hover hints. It blocks hotkeys and stays open on Escape/backdrop. Recover loads the autosave, keeps the original save path, marks the document dirty and keeps the `.autosave` until the next successful save. Discard removes it (missing file counts as discarded). Saved-file load errors and action failures (`fail_autosave`) show in the modal and leave it open. Recover/Discard status keeps the open error after Discard.
- `autosave()` is skipped while the prompt is open, while any pointer button is down in the frame loop, inside the 5 s interval, and when `last_autosave_rev == Some(self.doc.revision())` (nothing changed since the last autosave, save, Open or recovery). A successful autosave records `last_autosave_rev = Some(self.doc.revision())`; a failed one leaves it unchanged so the next interval retries.   `Document` owns `revision: u64` (`Document::revision()`), bumped by real saved-state changes: edit helpers via `record_change`, drag records, selection via `set_selection`/`edit_selection`/`clear_selection` (also viewport clicks, box select, Push/Pull grab, Cloth/Hair tool clicks, Sculpt Escape), tessellation preview via `set_tessellation_preview`, undo, redo, restore, load and GLB import. Live drag previews and cancel/rollback paths do not bump it; commands bump on commit. Read-only and no-op commands do not bump it, and `refresh` does not either. `after_save` updates dirty, `last_autosave_rev`, `doc_path`, `last_autosave`, removes the target's autosave and the previous path's autosave on Save As, and closes a matching offer; `save_to_path` and command-bar `io.save` both call it. Core atomic saves: `write_atomic_with` in `io.rs` writes a sibling `<file>.<pid>.tmp`, syncs and renames it; failure removes the temp file and keeps the old file bytes. `DocFile::save` streams compact JSON to it; `save_with_paint` streams compact JSON and PNG ZIP entries through `zip::Writer` and `Paint::layer_png` one at a time. Saves validate the document and paint before opening the temp file, and `DocWithPaint` borrows document fields instead of cloning. Tests: core JSON and painted saves change inode on Unix (rename), preserve old save bytes when the temp write fails, clean temp files on success and failed rename, assert compact JSON, saved entries equal `to_bytes`, streamed `doc.json` equals `DocFile::to_json`, validation runs before temp creation, and streamed ZIP bytes equal `store_bytes`; app tests cover UTC formatting, open and startup offers (including corrupt and missing saves), Recover, Discard, corrupt autosave, failed discard, command-bar save cleanup, older/equal ignored, 720×480 fit for open/action errors, blocked Escape/hotkeys, hover hints, Save/Save As autosave cleanup, `autosave_writes_only_when_the_document_changed` (no rewrite, no-op commands, throttle, retry, save baseline), `autosave_tracks_a_live_tessellation_change` and `autosave_ignores_a_read_only_pick_and_tracks_a_paint_opacity_drag`. Live Xvfb at 1280×800 showed the prompt with timestamp and both buttons.

## File picker datapoints

- `Picker` keeps `purpose`, `dir`, `name`, `name_from_tile`, `entries` (shown after filter), `all_entries` (all matching files and folders before filter), `query` (type-to-search), `error`, `selected: Option<PathBuf>`, `thumbs: HashMap<PathBuf, Option<PickerImage>>` (decoded at most 128 px), `preview: Option<(PathBuf, Result<PickerImage, String>)>` (decoded at most 480 px), `new_folder_name: Option<String>`, `focus_new_folder`, `focus_grid`, `scroll_selected` and `grid_columns` (measured from the last painted grid row). `refresh` reads `all_entries`, clears selection/thumbs/preview and applies the filter; `apply_filter` clears a selected tile (and a tile-filled name) that no longer matches; `open_dir` clears the query and folder prompt. `new(purpose, current, remembered)` starts in the remembered folder when it exists, else the current document folder, else the working folder, and auto-selects the prefilled Save As / Import file when it exists. Images decode through `image_file::decode_image`, so JPEG EXIF orientation matches the reference sheet. Thumbnails decode lazily only for visible tiles, at most `THUMBS_PER_FRAME` (4) new images per frame, then cache per folder; preview loads once per selection; no new dependency.
- UI: modal content width 640 px; nav row `Up`/`Home`/`Refresh`/`New folder` + truncated path label with hover hint; optional inline `Folder name` prompt row (`Create`/`Cancel`); `Search` row with hint text `Type to filter this folder`; grid column 400 px with fixed-height (screen height − 300, clamped 140..320) scroll area, 8 px item gap and 88×102 tiles (56 px icon slot, 2-line truncated label), 4 tiles per row; preview column 200 px with `Preview` heading. A fixed painted divider separates the columns. Tile clicks select and show the preview: a file fills `name` and marks it tile-filled; a folder clears only a tile-filled `name` so Save/Open cannot use a stale file name, while typed and prefilled names survive folder navigation. Double-click opens a folder or confirms a file except Save As; typed name clears selection. Tiles use `WidgetInfo::selected(Role::Button, ...)` and paint a focus outline; Tab focuses tiles, Enter/Space opens a focused folder or confirms a focused file (Save As fills the name only). Hover hints on tiles: folder `Open this folder...`, file `Select this file...` (Save As `Use this file name.`). All buttons/fields use `hover_hint`.
- Search and arrows: Search filters folders/files by case-insensitive name substring. `grid_keys` runs before widgets: with no text field focused, printable `Event::Text` appends to `query`, Backspace pops a character, and arrows call `navigate_grid`. Left/Right move ±1 in sorted order; Up/Down use `grid_columns` (4 at first, then measured by `grid_ui` from the first painted row), stay above/below in the column, clamp to the last item in a partial row, and hold in the top/last row where there is no tile. With no selection, Down/Right pick the first tile and Up/Left the last. Navigation selects the tile, sets `focus_grid`/`scroll_selected`, focuses and centers it, and calls `move_focus(FocusDirection::None)` so egui's directional focus move cannot jump to another field. Up/Down in the focused Search field also call `navigate_grid` and hand focus to the selected tile; Left/Right remain in that field. The file name and folder name fields keep arrows for the caret. Enter on the focused tile opens a folder or confirms a file using the existing tile keyboard path.
- New folder: `next_folder_name` picks `New folder`, `New folder 2`, ...; opening the prompt focuses the field and selects the whole default name (via `TextEditState` cursor range) so typing replaces it. `create_new_folder` trims the name, rejects empty/`.`/`..`/`/`/`\` and existing files or folders through `fail_new_folder`, which keeps the prompt open, shows the error and sets `focus_new_folder` so the next frame focuses and selects the name again; on success it clears the query, refreshes, selects the new folder. Escape cancels the prompt first, then clears a non-empty query, then returns `Outcome::Cancelled`. `Picker::ui` surrenders the prompt field focus whenever the prompt is closed.
- Remembered folder: `App::open_picker` passes `settings.last_folder`; `App::finish_picker` calls `remember_picker_folder` only for a chosen or cancelled outcome (not on `Outcome::None` frames), which clones settings, stores the shown directory and calls `apply_settings` (rollback and status error if saving fails). Settings JSON stores `last_folder`; a missing folder falls back on the next picker open.
- Preview: selected image draws the large texture fitted in a dark panel and shows `<name>`, `Image · W × H pixels`, file size, and truncated path; broken image shows `Cannot preview this image.`; folder shows folder icon, `Folder`, `Double-click the icon to open this folder, or press Enter.`, path; `.simp`/`.glb` shows page icon, `SIMP model`/`GLB model`, size, path. No selection: placeholder icon, `Select a file or folder to see its preview.`, and `Save as: <name>` for Save As. Save As still shows the `.bak` replace warning below the name field.
- Tests (picker.rs): filtering/folders-first, PNG/JPEG acceptance/error, Save As extension, missing file, Up, remembered folder start + missing-folder fallback, new Save As starts in doc folder and selects existing file, hover hints for Up/Home/Refresh/New folder/Search hint/Open/Cancel/folder tile/file tile, icon grid paints thumbnails and selecting an image shows dimensions + preview texture, folder single-click preview + double-click open, broken image error in preview, model file preview details, folder click clears a tile-filled file name, default and typed names survive folder navigation while typing in the name does not filter, thumbnail decoding spreads across frames, keyboard folder open with Tab, new folder prompt focuses/selects the default so typing replaces it, creates folders via Create and Enter, clears the search, cancels without creating, rejects bad/duplicate names, error refocuses/selects the name so typing a corrected name creates the folder, arrow grid navigation by rows/columns (measured 4 columns) and Enter opens a folder, arrow navigation scrolls an offscreen tile into view, type-to-search filtering + Backspace + arrows on the filtered grid + Up/Down in the Search field selecting the first filtered result. App tests `picker_icon_grid_preview_fits_720_and_uses_an_image` (720×480 fit with Search/New folder, tile click preview and `Use image`) and `picker_controls_fit_720_and_remember_the_last_folder` (720×480 fit for controls, New folder prompt and duplicate-name error, Escape cancels only the prompt, type-to-search + arrows + Enter opens a folder, last folder saved to settings.json and used by the next launch). Live Xvfb at 720×480 showed the picker with the Search row and New folder button.

## Reference sheets datapoints

- Right panel top (under the object name) button label/hit `Import Reference Sheets`; opens the `reference_ui` modal `Import Reference Sheets`. Rows Front/Side/Back show file name or `no image`, hit labels `Reference Front`/`Reference Side`/`Reference Back` for `Choose…` and `Reference Front clear`/etc. for `Clear`; `Sheet height` `DragValue` hit label `Reference height`, range 0.05..=100 m, speed 0.05, suffix ` m`, default 1.0 m; `Every sheet keeps its bottom on the floor.`; hit labels `Reference clear all` and `Close references`. Every control has a `hover_hint`.
- `ReferenceSheets` (app-only, not saved): shared `height`; width = height × image aspect; centred on origin with bottom corners at y = 0. Front faces +Z at z = 0, Side faces +X at x = 0, Back faces -Z at z = 0, with image UVs top-left..bottom-left so no sheet is mirrored. A sheet is drawn only when `normal.dot(to_eye) > to_eye.length() * 0.05`; far-side and nearly edge-on sheets are hidden.
- Draw: `ReferenceSheets::draw` adds one egui textured mesh per visible quad with `Color32::from_white_alpha(reference_alpha(transparency))` in `viewport_ui` after `gpu.show(...)` and before mask/hover/selection/gizmo overlays. Images decode with EXIF orientation applied through `image_file::decode_image` (`ImageDecoder::orientation` + `DynamicImage::apply_orientation`), so rotated phone JPEGs get the right shape. `reference_alpha` maps transparency 0..=100% to alpha 255..0; `Settings.reference_transparency` defaults to 50 (alpha 128), is saved as JSON key `reference_transparency`, and is clamped to 100 on load. Settings modal has strong `Reference sheets` label, `transparency` slider 0..=100% with hit label `Reference transparency` and hint `How see-through the reference images are. 0% is solid and 100% is invisible. The choice is saved for the next launch.`
- Picker `Purpose::ReferenceImage`: title `Choose reference image`, action `Use image`, extensions `png`/`jpg`/`jpeg`, empty default name, name hint `front.png`; choosing a file loads it and returns to the dialog, Cancel returns to the dialog, decode failure keeps the picker open with the error. `image` 0.25 is a direct `simp-app` dependency with only `png` and `jpeg` features.
- Crop dialog: after the picker returns a valid file, `prepare_reference_crop` decodes `SheetSource` and opens the `reference_crop_ui` modal `Crop Reference Image` (Reference dialog closes; the slot stays unchanged until Apply). It shows the slot and one-line truncated file name, a preview with the outside of the crop dimmed and a gold outline, `Crop size: W × H pixels`, and four integer percent sliders `Trim left`/`Trim right`/`Trim top`/`Trim bottom` (0..=max leaving at least one pixel; range shrinks to keep at least one pixel on the other edge too), hits `Crop left/right/top/bottom`; `Reset` (hit `Crop reset`) clears trims, `Apply` (hit `Crop apply`) loads the cropped pixels into that slot and reopens the Reference dialog, `Cancel` (hit `Crop cancel`), Escape and backdrop close return to the Reference dialog without changing the slot. Every control has a `hover_hint`; decode errors still keep the picker open. The Reference Sheets Front/Side/Back rows reserve button space and truncate a long image name on one line (hover shows the full name), so Apply with a long file name keeps the dialog inside 720×480; the status bar's second line truncates with a hover hint too. `open_picker`/`open_reference_dialog`/`finish_picker` clear stale crop state; `hotkeys` returns early while the crop dialog is open.
- Tests: 6 unit tests in `reference.rs` (load/names/errors, actual JPEG decode plus EXIF orientation 6 swapping 20×10 to 10×20, floor/aspect/culling per slot, alpha and tinted mesh draw, `CropRect` validation/rounding, and one decoded source loaded into Front and Side with different crops at once including independent textures/pixel sizes/geometry, replacing one slot keeping the other and refusing an empty crop) plus app tests `reference_sheets_import_scale_floor_transparency_and_clear` (button/dialog/picker, crop dialog open/Cancel/re-choose/Apply, bad decode, 2:1 projected corners with floor at y = 0, alpha 128 default, 0% solid/100% invisible, Clear all, hover hints on Import, height, every Choose/Clear/Clear all/Close and the Settings slider), `picker_icon_grid_preview_fits_720_and_uses_an_image` (crop dialog labels fit 720×480 and hints), and `same_reference_image_imports_for_two_views_with_independent_crops` (same file for Front and Side with different trims, both kept, separate textures, each drawn from its facing camera), and `crop_dialog_handles_long_names_slider_reset_and_escape_at_720` (long file name stays on one line, all labels/hits fit 720×480, pointer click on Trim left changes the trim, Reset clears all trims, Escape cancels without loading, applying the long-named image keeps the returned Reference dialog and buttons inside 720×480 with no name/button overlap, the status line fits, and hovering the truncated name shows the full name); picker test `image_picker_accepts_png_and_jpeg_and_keeps_the_picker_on_a_wrong_file`; settings tests cover default, JSON round trip and load clamping.

## Settings menu datapoints

- Top bar: a 24×24 icon-only cog button (`Icon::Cog`, hit label `Settings`, accessible label and open state via `WidgetInfo::selected(Role::Button, ...)`) sits at the far right beside Save/Open. It opens the `settings_ui` modal; opening the picker closes the menu and opening the menu closes the picker, radial picker and command bar. `hotkeys` returns early while the menu is open; the modal closes on Close, Escape or a backdrop click.
- Settings menu also holds `Icons only for selection buttons` (hit `Icons only`; not in the right panel), and a `Vector paint` section with the checkbox `Use the GPU Base shader (prototype)` (hit `Vector Base shader`, saved as `vector_base_shader`, off by default) whose hint says shapes the shader cannot draw use the CPU and that edits and undo work as usual. The modal scroll height is `(window height - 450).clamp(60, 360)` so the extra checkbox still fits at 720×480.
- Vector Base shader app toggle: `Settings.vector_base_shader` is loaded from `settings.json` and applied in `App::start_with` before the first `set_paint`; `--vector-base-shader` forces it on for that launch without writing the file. `App::apply_settings` calls `App::sync_vector_base_shader` when the value changes: it cancels a live paint/Vector edit, calls `Viewport::set_vector_base_shader`, and re-uploads the shown `doc.paint` so Base switches between the shader and CPU composite at once. Edits, undo, redo and tool cancels keep using the normal `upload_paint` / `sync_paint_after_mesh_upload` paths; with the shader on, Base shape changes re-render the whole Base channel (`VectorChange::Region` on Base sets `upload_base = true`). Tests: `the_vector_base_shader_setting_toggles_and_is_remembered`, `the_vector_base_shader_flag_turns_the_setting_on_for_launch`, `vector_edits_and_undo_stay_correct_with_the_shader_setting_on`, `vector_base_shader_toggle_switches_the_gpu_viewport_live` (headless wgpu `App`: toggle on re-renders Base with the shader, edits/undo/redo keep it on, toggle off switches to CPU, failed save rolls back and leaves it off), renderer `vector_base_shader_edit_undo_redo_restores_base`, and `crates/simp-app/tests/vector_base_shader.rs` (`vector_base_shader_edits_and_undo_render_like_the_default_path`, real wgpu device, asserts `vector_base_shader_used` on every shader-path render). WebGL 2 compiles GLSL ES 3.00, which lacks `bitCount`/`findLSB`; WGSL `countOneBits`/`countTrailingZeros` made `VectorBaseShader::new` panic on pipeline creation in browsers and the saved settings then halted every reload. `vector_base.wgsl` now uses portable `bit_count`/`trailing_zeros` helpers; renderer test `shader_translates_to_glsl_es_300_without_bit_builtins` (naga dev-dependency) checks the GLSL ES 3.00 output, and browser smoke `check_vector_paint_render` toggles the GPU Base shader on with Vector paint, reloads/reopens, and toggles it off.
- Shortcut options: 26 rebindable tools (13 Model incl. Select/Cloth/Hair, 6 Sculpt, 4 Paint, 3 Hair) have a `ComboBox` picker; the Model grid also shows a fixed `Delete` → `Del` row (hit `model.delete`, not a picker), and physical Del always deletes. Each popup shows `None` and a compact 6×4 grid of the 24 assignable letters A–Z except fixed `F` (swap tool) and `N` (panel), so every key is visible without scrolling. Defaults: Model Select `A`, Move `G`, Size `S`, Rotate `R`, Draw `D`, Slice `X`, Push/Pull `P`, Extrude `E`, Inset `I`, Bevel `B`, Loop cut `L`, Cloth `C`, Hair `H`; all others `None`. A key is unique per mode; assigning it clears the other tool in that mode, while different modes may share a key. Changes save to `settings.json` immediately through `App::apply_settings`; a failed save rolls back and shows `could not save settings: ...`. `ShortcutMode::ALL` lists the four modes; `ShortcutAction` metadata comes from one `SHORTCUTS` table; `shortcut_key` uses `egui::Key::from_name`; `apply_settings` returns `()`. Settings files carry `"version":2`; legacy files without a version keep custom keys and deliberate clears for Move/Size/Rotate/Draw, get new Model defaults instead of old `null` placeholders, and ignore the old `model.delete` letter.
- Reference sheets: strong `Reference sheets` label and a `transparency` slider (0..=100%, default 50, hit label `Reference transparency`) with hint `How see-through the reference images are. 0% is solid and 100% is invisible. The choice is saved for the next launch.`; changing it calls `apply_settings` and saves `reference_transparency`.
- Saved last folder: `Settings.last_folder` stores the file picker's last shown folder in `settings.json` as `last_folder` (string or null). `load_settings` ignores empty/wrong values; the picker falls back to the document folder or working folder when the remembered path is gone. `App::finish_picker` saves it only when the picker is chosen or cancelled (not on each open frame). `store_settings` takes `&Settings`; `apply_settings` clones for rollback; settings tests cover round trip and bad/empty values.
- About: `Online name: AcMcCrank`, one row `Ko-fi · GitHub · Made with Freebuff` of clickable `egui::Hyperlink`s built from the `ABOUT_LINKS` table (label, URL, hint): `Ko-fi` → `https://ko-fi.com/acemccrank`, `GitHub` → `https://github.com/pyrestriker/simp`, `Made with Freebuff` → `https://freebuff.com/?ref=ref-40f97a48-53f5-4273-af33-de0a243865ab&via=rewards_link`; each emits `OpenUrl` with `new_tab: true` from `open_in_new_tab(true)` and has a `hover_hint`), `Engine: SIMP 0.1.0 (Rust, wgpu, egui)` and `Simple Integrated Modeling Program`. The row fits the 720×480 modal. `Cargo.toml` enables the eframe `links` feature: native builds open URLs with `webbrowser` 1.2.9, the web build calls `window.open(url, "_blank")`. Without `links`, native `OpenUrl` only logs `Cannot open url - feature "links" not enabled`. The settings hit labels are `Ko-fi`, `GitHub` and `Made with Freebuff`.
- Rail: Model tool hit labels are base names (`Move`, `Size`, `Rotate`, `Draw`, etc.); displayed labels and hints append the current shortcut dynamically, e.g. `Move (G)`. Long labels shrink to fit the 92 px button. Sculpt, Paint and Hair rail buttons also append their current shortcut to the displayed label and hint while keeping base hit labels; shelf labels stay unchanged. Custom rail and shelf buttons expose accessible names and selected state via `WidgetInfo::selected`.
- Branch panel: while Model Draw (D) is active, `branch_panel::show` adds a 124 px left panel directly right of the 100 px rail with `Draw options`, Line/Rect/Circle/Arc/Poly buttons (same hit labels and hints, current type highlighted) and the note `D swaps the type`; the base Model shelf (primitives, pick modes, snap, selection actions) stays visible. Other tools show no branch panel (`branch_rect == Rect::NOTHING`) and the viewport keeps the width. The panel is generic (`BranchOption<T>`, `BranchPanel<T>`), scrolls long option lists, and so other tools can add options through `App::branch_panel_ui`; its standalone module test passes custom `u8` values and checks empty options hide it. App test `draw_options_live_in_a_branch_panel_right_of_the_rail` checks position, fit, hints, selection, hiding, 720×480 fit and the layout with the N right panel open; a live Xvfb check at 1280×800 confirmed the Draw layout and Circle selection.
- Generator panel: `generator_ui::controls` sits in the right panel; clicking Generate sets `panel_generator_only`, so only the Generator section remains visible until N, a mode change or selecting any tool clears it (rail clicks, shortcuts, F swap, Draw shape picks and the Draw shortcut swapping its shape all clear it). The full panel order is Object, Generator, Cloth, Hair, Rig, ObjectInfo, SelectionInfo, Shading, Tessellation, Paint, LastCommand, SelectionButtons (no Settings). The category `ComboBox` (`Generator category`) lists 12 categories: `Plants` (plant, fern), `Trees` (bushy_tree, leafy_tree, pine), `Fungi` (mushroom), `Sea life` (coral, shell, spiral_shell, fish, octopus, squid), `Creatures` (biped, quadruped, fish, octopus, squid, spider, insect, bird as types; Biped subtypes Man/Woman/Sasquatch/Alien; Quadruped subtypes Dog/Cat/Bear/Fox/Koala/Capybara/Snake), `Platforms` (platform, stepped_platform, ramp_platform, round_platform, floating_platform, bridge_platform), `Rocks & minerals` (rock, boulder, crystal_cluster, gem, geode, ore_cluster), `Tools` (hammer, wrench, screwdriver, saw, axe, shovel, pickaxe), `Buildings` (house, cabin, shed, tower, shop, barn), `Office` (desk, office_chair, filing_cabinet, computer, printer, bookshelf, desk_lamp), `Building interior` (door, window, stairs, fireplace, kitchen_counter, bed, sofa, carpet, wall_lamp) and `Everyday items` (mug, plate, book, lamp, clock, bucket, backpack, umbrella). The second `Generator kind` `ComboBox` lists that category's types (subtype kinds stay out, so `Creatures` shows biped, quadruped, fish, octopus, squid, spider, insect, bird), and changing category picks its first kind. For grouped types a third `Generator subtype` `ComboBox` row appears with Generic plus the subtype choices; it is hidden for ungrouped types. Labels are title-like (`Spiral shell`); category labels are sentence case (`Rocks & minerals`, `Building interior`, `Everyday items`); hit labels include `Generator category`, `Generator kind`, `Generator subtype`, `Generator seed`, `Random`, `Generator size`, `Auto random seed` and `Generate`. Defaults are Plants → plant, seed 0, size 1.0 m; seed is u32, size 0.05..=100 m, and the seed `DragValue` has a fixed 96 px width. `Random` picks a fresh seed (clock/`Math.random`), Auto random seed starts off. `Generate` runs `App::run("mesh.generate", {kind, seed, size})`;   generation is additive beside existing bounds and keeps hair, mask, paint, rig, pose and keyframe paths (new mask vertices 0; new rig vertices weighted to root; new faces get their own free UV atlas cells with old paint and layers kept (cells and margins shrink to fit small atlases; no room fails cleanly); tessellation preview resets). Empty-document generation of `leafy_tree` installs the generated 96-guide Leaves hair; beside existing geometry an empty hair layer adopts it and a populated layer keeps its settings and gains the guides up to 1024, with hair offset with the mesh in the same undo step. `tree` stays a command alias of `bushy_tree`; the Trees menu offers Bushy Tree, Leafy Tree and Pine. The first-run screen's `Generate…` button (`Start Generate` hit) opens the focused Generator panel. Every control has a hover hint; kind hints choose `a` or `an`. A shared label column as wide as `category` aligns the category, type, subtype, seed and size controls; the subtype row fits at 720×480 and in the 390×844 compact bottom sheet. App tests cover categories/types, subtype dropdowns (creature → quadruped → koala, biped → alien, tools hides the subtype row), the subtype row fitting at 720×480 and in the 390×844 compact bottom sheet, seed/size clamping, Random, auto seed, additive placement, undo, focused panel restore, first-run entry, 720×480 fit, hint coverage, aligned dropdown/field left edges and generating a bird.
- Tests: settings unit tests cover defaults, per-mode conflicts, fixed F/N, lowercase/invalid keys, missing entries, null clearing, version-2 round trip, legacy v1 defaults migration (while keeping custom keys and Delete letter ignored), and shortcut table order; app tests cover the cog button position/size, About text, all 26 controls plus the fixed Del row, all 24 keys visible in the picker grid, rebinding via the picker, persistence, per-mode shortcuts, one-shot Extrude, new defaults and physical Del, conflict clearing via the picker, failed-save rollback, Ko-fi/GitHub/Made with Freebuff `OpenUrl` with `open.new_tab` against literal URLs, backdrop-click close, hotkeys off while open, Settings `Icons only` checkbox, Sculpt/Paint/Hair rail labels and hints, Model rail label fit with shortcuts, the Draw hint when its shortcut is cleared, reference sheets transparency slider fit/hint/0–100% alpha/100% hidden, 720×480 modal fit and picker fit, and hints.

## Docs, CLI and MCP datapoints

- `TOOLS.json` version 1: `{version, interfaces, commands: [{id, title, undo,
  preconditions, params, example}]}` in `COMMANDS` order. `interfaces` marks the
  CLI as supported, MCP as `deprecated` with `supported: true`, and the SIMP
  (Simple Integrated Modeling Program) plugin as `supported` with
  `preferred: true`. The manual plugin bullet wraps `PLUGIN_NOTE` at 78
  columns with `push_manual_bullet`. Params use simplified types (`float`, `int`, `bool`,
  `string`, `vec3`, `vec3[]`, `object`, `object[]`, and unions such as
  `bool or object`) with `enum`, `range`, `default`, `unit`, `min_items`,
  `pattern`, `properties` and `additionalProperties`. `MANUAL.md` has an `Agent
  interfaces` section with the same status.
- Hair schemas: `hair.grow` count 1..=1024 default 256; `hair.stroke` tool
  comb/clump/trim, radius 0.005..=1.0 default 0.08, strength 0..=1 default 0.5,
  falloff smooth/sphere/sharp/linear/constant default smooth, smooth bool false,
  symmetry X/Y/Z bools, non-empty dabs with point/drag/guide; `hair.set` length,
  width, segments, curl, seed, color `^#[0-9a-fA-F]{6}$`, roughness plus optional
  count extension; `hair.clear`, `hair.clear_keys` none; `hair.set_key` time 0..=600 plus optional translate vec3, rotate vec3 deg and scale vec3; `hair.remove_key` time; `hair.move_key` from/to. All eight use snapshot undo. `mesh.generate` kind enum comes from the 77 `KINDS` (including biped/quadruped subtypes, `carpet`, and the platform, rock, tool, building, office, interior and everyday kinds) with `bushy_tree`/`leafy_tree`, and the description notes the `tree` alias, leaf foliage, and the furry creatures and `carpet` that grow Hair > Fur.
- `simp-tools/src/docs.rs` is the only metadata source beside `COMMANDS`; tests
  check equal command ids/order, interface status values, schema keys,
  example/default values against declared types/enums/ranges/patterns, example
  params exist in schemas and reach handlers without `bad params`, hair schema
  details, manual sections (agent interfaces, concepts, selection, hair
  brushes, limits, verify) and CLI lines, checked-in file equality, and the
  recipe.
- CLI (`simp-app`): `simp cmd [--doc file.simp] <id> [--param value ... |
  JSON]` (new document, or load a copy when `--doc` is given; never writes;
  a literal `--json` value after a non-boolean `--name` stays a value, while
  a standalone `--json` or one after a bare bool flag turns on JSON output
  through `docs::param_is_bool`),
  `simp run <script.json> [--doc file.simp] [--json]` (load if present, save
  after success), `simp docs [--out docs/ai]`, and `simp shot <file.simp>
  [--view iso|front|back|left|right|top|bottom] [--time seconds]
  [--fps fps --duration seconds] --out path` (headless 1280×800 still PNG or
  native animation to a frame folder/APNG/MJPEG AVI, default view `iso`, no
  window). `run_json` accepts both
  `{"id","params":{...}}` and flat `{"id", ...params}` calls; `run_script`
  accepts a call array, `{version:1, commands:[...]}`, or one call.
- Headless shot (`simp shot`): `run_shot_file` rejects `--out` when it
  resolves to the input `.simp` (same spelling, `.`/`..`, symlink or hard
  link), validates the view (case-insensitive; error lists valid names), loads
  the `.simp` via `io.load` (validates mesh, hair, paint, rig and pose), takes
  `Document::effective_mesh` (so the tessellation preview is visible and
  invalid previews fail), rejects an empty mesh, and with `--time T` (finite,
  0..=600 s) evaluates keyed bone paths from rest at T through `rig.evaluate`.
  `--time` needs at least one keyed bone path, hair key, camera key or part
  visibility key. At that time, `Document::hair_at(T)` supplies the hair
  layer (defaulting to the saved hair without `--time`); a non-empty camera
  track supplies the shot camera through
  `OrbitCamera::from`, overriding `--view` framing so frames do not auto-zoom;
  without camera keys `--view` frames the visible posed mesh. Part visibility
  is sampled at `--time` (or 0 s without `--time`); hidden cage faces are
  skipped in triangles and painted UVs, and live tessellation previews inherit
  cage-face visibility. Without `--time`, the saved non-rest pose is
  applied through the shared `apply_display_pose` helper when its vertex count
  matches the preview mesh (the app uses the same helper in Animate mode),
  and `ShotView::camera` frames the visible mesh bounds. Paint is attached only when
  `paint.is_active()` and the UV layout matches the mesh (the shared
  `paint_uvs_visible` helper, same rule as the app), builds hair ribbons with the saved
  hair colour, renders through `simp_render::shot::render` at 1280×800 and
  writes RGBA PNG through the temp-file-then-rename `write_png`. Success
  prints `wrote <path> (1280x800)`; missing files, empty meshes, bad views,
  same-path output, GPU errors and write errors return exit 1 and write no
  PNG. App test `cli_shot_renders_simp_to_png_headlessly` covers clap parsing
  (explicit `front`, `--time 1.5` and defaults), same-path output rejection
  with input bytes unchanged, bad view, bad time, missing file, empty mesh and
  no-keyed-animation errors, PNG dimensions 1280×800, visible cube pixels,
  different pixel output for `front` vs `iso`, a write error, and a
  painted/haired cube with red paint and green hair pixels. Test
  `cli_shot_time_poses_bones_and_uses_keyed_camera_without_auto_zoom` checks
  `--time` moves an animated cube under a fixed camera, camera keys make
  `--view front` and `--view iso` render identical pixels, and camera-only
  keys zoom between frames. `cli_shot_part_visibility_hides_parts_in_stills_and_frames`
  checks hidden parts remove pixels in a fixed-camera still and animation
  frames, and that visibility-only keys allow `--time`. Both skip the render
  only when no wgpu adapter exists. Manual (`docs.rs`) documents the command,
  views, time, camera keys, part visibility, pose and same-path rule in the
  generated CLI section and `How to verify
  work`.
- App viewport visibility: hidden parts are skipped by `ray_hit`, edge/vertex
  picking, box selection, selection and weight overlays, the sculpt mask and
  weight brush hits via shared face/edge/vert visibility helpers. The Animate
  shelf Play button and Space playback use `Document::has_animation_keys`, so
  visibility-only clips play; opening, recovering or importing a document
  resets the playhead to 0 and grows the timeline to `animation_end_time`.
  Hair guides stay visible when a part is hidden. Test
  `hidden_parts_do_not_block_picking_and_opening_resets_the_timeline` checks
  picking through a hidden near part and the playhead/timeline reset on open.
- App startup and selection (2026-12-27): `App::start_with` creates an empty
  initial viewport (`TriMesh::default()`) and calls `upload_mesh()` once at
  the end, so the first frame matches the document (hidden parts hidden,
  paint shown, preview readout set) and startup tessellates the document only
  once. Whole-piece expansion is linear: `Selection::pieces_of(mesh, faces)`
  takes the piece of every given face in one pass over `face_parts()`, and
  Object-mode box select (`finish_box_select`), `Selection::grow` (Object),
  `select_link` and `convert_mode` (Object) all use it (Object Grow took 17 s
  and Linked 5 s on the 30k-face Cthulhu mesh before; now no longer than a
  plain load). A whole-object GUI gizmo drag (`Drag` keeps the press-time rig)
  moves the rest bones with the mesh through `Rig::transform_rest` and
  `Rig::transform_rest_scaled` (per-axis scale for Size drags), and
  `record_drag` / `record_drag_with_hair` record the press-time rig so undo
  puts it back. Tests `object_box_select_takes_each_touched_piece_once`,
  `moving_part_of_a_rigged_mesh_keeps_the_rig_and_keys`,
  `whole_object_drag_moves_the_rest_rig_and_undo_restores_it` and
  `pieces_of_takes_each_touched_island_once`.
- Native animation (`simp shot --fps --duration`): `run_shot_command` sends
  still shots to `run_still_shot` and animations to `run_animation_shot`.
  `--fps` (1..=240) and `--duration` (greater than 0, at most 600 s) must be
  given together and cannot be combined with `--time`. Frame count is
  `ceil(duration * fps)` (minimum 1, limit 36000). Frames sample bones from
  rest at `i / fps` through `Document::evaluate_animation_at`, hair keys
  through `Document::hair_at` and part visibility at `i / fps`; static hair
  ribbons are built once outside the frame loop; hidden parts
  are skipped before mesh upload, and at least one keyed bone path, hair key,
  camera key or part visibility key is required. Camera keys supply each
  frame's camera; without camera keys the first frame's visible `--view`
  framing is held for the whole clip so motion does not auto-zoom (`--view` is
  not re-framed per frame). One `HeadlessRenderer` is reused for the whole
  clip (device, pipelines, paint and hair are built once; `HeadlessRenderer::set_hair`
  uploads sampled hair when hair is animated; mesh buffers and camera update
  per frame). `anim_export::export_animation` streams frames to: a new/empty
  folder (`frame_000000.png` ...), `.apng`/`.png` (lossless APNG, plays
  once, delay `1/fps`), or `.avi` (MJPEG AVI, JPEG quality 90, `idx1`
  index); `.mp4`, `.webm`, `.mov`, `.mkv`, `.gif` are refused with a message
  naming `.apng`, `.avi` and folders. Output is staged in a sibling temp file
  or folder and renamed on success, so failures leave nothing at `--out`.
  Verified with `ffprobe` (AVI: mjpeg 1280×800, 2/1 fps, 3 frames, 1.5 s;
  APNG: apng 1280×800, 2/1 fps, 3 frames) and an extracted AVI frame matched
  the matching PNG frame at PSNR 41.8 dB (upright, not flipped). App test
  `cli_shot_animation_exports_frames_apng_and_avi_natively` covers clap
  flags, validation errors, static-file refusal, frame folder frames equal
  `--time` sampling, fixed camera keys keep motion visible, APNG frames equal
  folder PNG pixels, AVI RIFF/JPEG/index structure, and skips only when no
  wgpu adapter exists. `cli_shot_animation_handles_no_camera_and_camera_only_clips`
  covers fixed first-frame framing for bone-only clips and camera-only zoom
  clips; all headless GPU shot tests take a shared `SHOT_TEST_LOCK` mutex
  because several parallel software-GPU devices crashed Mesa llvmpipe.
  `anim_export` unit tests cover the writers without a GPU.
- MCP (`simp-mcp`): `list_commands`, `get_command_schema`, `run_command`,
  `run_commands`, and `dispatch_tool` (`undo` plus the tool names); same
  `Document` and `run_json` path. `list_commands` includes the `interfaces`
  status. MCP is deprecated in favor of the SIMP plugin in `plugins/simp/` but
  still supported. Legacy stdio transport is wired: `simp-mcp` binary or `simp mcp`
  serves newline-delimited JSON-RPC 2.0 (`initialize`, `notifications/initialized`
  ignored, `ping`, `tools/list`, `tools/call`; one open `Document` per session,
  errors -32700/-32600/-32601/-32602 and tool errors as `isError: true`).
- Recipes 01–09 and skill: `docs::tests::recipes_01_to_09_match_their_json_and_run_check_clean`
  verifies markdown/JSON equality, runs every script, checks clean and asserts
  per-recipe outcomes (05 seam 8→0 boundary edges, 04 glTF magic, 07 card
  folder files, 09 10-bone rig). `select.faces` supports `by: normal` with
  `axis`/`tolerance_deg` and `by: index` with `indices`, `extend` optional.
  Generator/primitive `poly` defaults to `low` (unchanged output); `high` is
  check-clean and denser. `skills/simp/SKILL.md` and `docs/ai/CHECKS.md` are
  static hand-written docs.
- Recipe: 96 guides on a 1 m icosphere, 5 segments (960 hair triangles),
  length 0.3, width 0.012, curl 0.2, seed 7, then one comb dab at [0, 0.9, 0]
  radius 0.4 strength 0.8; roots stay fixed; one undo step.

## Export, card and check datapoints

- Bake before export: `simp_core::bake::bake(mesh, hair)` is the shared step for
  GLB, OBJ and card. It ear-clips every polygon face into triangles with flat
  face normals (concave faces keep their winding and area), rebuilds hair
  guides into ribbon triangles, and rejects malformed hair, non-finite
  geometry and zero-area mesh/hair triangles (threshold `1e-12` m²) as well as
  untriangulable faces. Everything is recomputed in memory at export time. The
  document holds shading state and the live subdivision preview; soft normals
  are baked into export triangles, and export bakes the preview mesh. It holds
  no rig/clips; painted exports use `bake_with_paint` and carry UVs +
  base/metal-rough/normal textures (GLB embedded PNGs; OBJ sibling PNG maps),
  while unpainted exports keep the shared default material with no textures.
- Mesh material: `MESH_BASE_COLOR = [0.62, 0.68, 0.78]` (linear RGB) and
  `MESH_ROUGHNESS = 0.65` live in `simp_core::material`. GLB and the viewport use
  them directly as linear values; OBJ/card convert the colour to sRGB.
- `io.export`: params `path`, optional `format` (`glb`/`obj`, default `glb`).
  Non-undo. GLB writes ear-clipped mesh triangles as mesh 0 with the shared
  mesh PBR material; non-empty hair appends mesh 1/primitive `Hair` with
  `doubleSided: true`, `baseColorFactor` converted sRGB→linear,
  `metallicFactor: 0`, `roughnessFactor` from settings; POSITION/NORMAL/
  indices accessors use u32 indices. OBJ writes ear-clipped mesh triangles then
  hair ribbon triangles with `usemtl Hair`/`o Hair`, and the sibling `.mtl`
  gets `newmtl Hair` with `Kd` sRGB colour, `Pr` roughness and a double-sided
  comment. Both refuse non-finite geometry, zero-area/untriangulable faces or
  triangles, malformed/zero-area hair ribbons (`bake::bake` /
  `Hair::ribbon_problem`) or an empty scene.
- `io.export_impostor`: params `path`, optional `views` (`AXxEL`, default `8x4`,
  4..16 × 2..8), `cell` (128..=512, default 256), `coverage` (`hemi` default or
  `full`), optional `shader` (`bevy` default, alias `wesl`, or `wgsl`). Non-undo.
  Bakes mesh triangles plus hair ribbons into orthographic cell atlases:
  `albedo.png` (RGBA), `normal_depth.png` (RGBA normal/depth), `impostor.json`
  (views, cell, atlas size, centre/radius, counts, cells, shader map), both
  `impostor.wgsl` and `impostor.wesl`, `README.md` and `bevy_impostor/` example
  crate. Atlas sides cap at 4096; empty/unbounded scenes refused.
- `simp check <file.simp> [--json]`: loads `.simp` (with paint and raw rig),
  runs `check::check_with_rig_file_on(mesh, hair, paint, cage, rig)`. JSON
  fields `ok`, `verts`, `edges`, `faces`, `mesh_triangles`,
  `boundary_edges`, `non_manifold_edges`, `flipped_edges`, `ngons`,
  `non_planar_faces`, `inside_out_components`, `zero_volume_components`,
  `loose_verts`, `zero_area_triangles`, `guides`, `ribbons` (guides with ≥2
  points), `hair_triangles`, `total_triangles`, `paint_resolution`,
  `paint_layers`, `paint_uv_faces`, `paint_uv_problems`, `rig_bones`,
  `rig_weighted_vertices`, `rig_unweighted_vertices`, `rig_bad_weight_sums`,
  `rig_problems`, `problems`. Checks paint UV/layer validity against the cage
  when a preview is shown, topology, face planarity (deviation ≤ max(2% of
  face diameter, 1e-5 m) for quads/ngons), flipped-normal edge conflicts,
  inside-out closed components (signed volume < 0), zero-volume closed shells,
  loose vertices, an empty mesh+hair scene, mesh/hair finite positions/normals,
  guides with fewer than 2 points, mesh and ribbon triangle area > 1e-12 m²,
  built ribbon count vs expected, and rig bone tree/influence lists against the
  cage: each vertex needs at least one weight, weights must sum to 1 within
  1e-4, bones must be in range and influence lists unique and within the four
  bone limit. Raw saved weights are checked before normalization so unweighted
  vertices and bad weight sums are reported instead of silently fixed. Open
  meshes and n-gons are valid and only counted. Exits 1 on any problem; human
  output adds a summary with rig counts and `check ok`/`check failed`. All six
  built-in primitives pass (quadsphere stays within the 2% planarity limit).
- `validate::Report` now exposes `flipped_edges` (same-direction twin edges)
  and its `summary()` includes the flipped count; the validate problem text
  says `faces have flipped normals (twin runs the same way, ...)`.
- MCP/tools `check_document` returns the same `CheckReport`, including rig
  checks; all `io.export` variants run through `run_commands`.
- Rig persistence and check: `.simp` keeps optional `rig` (`RigFile`: bones
  with name/parent/head/tail and per-vertex influence lists) and `pose`
  (`PoseFile`); `RigFile::to_rig` rejects unweighted vertices and weight sums
  not 1 before `SkinWeights::set_weights` can normalize them, so save/load
  round trips keep exact skeleton and weights. Core io tests cover plain and
  painted round trips and bad-save/load refusal; check and CLI tests cover
  valid rigs, an unweighted vertex and a 0.75 weight sum.

## Imported reference skill

- `skills/blender-lpm-skill/` is a verbatim copy (61 files, 354,856 bytes) from
  project `7d16b7c8-89e5-4d84-8964-e45979ce4e7d/skills/blender-lpm-skill`; it is
  not adapted to SIMP yet. **The rules in its `SKILL.md` and `PROJECT.md` are
  source-project rules; do not apply them to SIMP until adapted.**
- Contents: `SKILL.md` (flat-shaded low-poly rules: silhouette first, one
  palette, real metres, 2k prop / 4k character budgets, no decimation or
  generated meshes, EEVEE verification, GLB + ORM export), `PROJECT.md` (source
  pipeline), `examples/`, `project_web.py`, `references/` (budgets, QA, recipes),
  `scripts/` (`lpm.py`, `lpm_kit.py`, render/inspect/gate tools, plus a stale
  `__pycache__`), `_upstream-not-used/`, `LICENSE` and `UPSTREAM-README.md`.
- It assumes the source project's `tools/lpm_run.py`, `tools/lib` and
  `tools/build_assets.py`, which SIMP does not have; inspect and adapt before
  running anything.

## Browser demo (WebAssembly)

- `crates/simp-app/src/web.rs`: wasm-only browser entry/bridge.
  `web::start` creates `eframe::WebRunner` for `#simp-canvas`, stores it in a
  thread-local `RUNNER`, stores the live app in `LIVE_APP`, and starts
  `Rc<RefCell<App::new(cc, Args::default())>>` inside a delegating `BrowserApp`
  eframe wrapper. Exported `simp_pointer_cancel` calls
  `App::cancel_browser_pointer_interruption` (same cancel path as Escape,
  without keyboard focus) for `web/index.js` pointercancel/touchcancel
  listeners, which also dispatch a synthetic pointerup to release egui. `install_recovery_flush`
  registers a wasm-bindgen closure (kept in thread-local `RECOVERY_FLUSH`)
  through inline JS `simp_install_recovery_flush`; the JS listeners call
  `App::flush_web_recovery` on `visibilitychange` while hidden, `pagehide`,
  and `beforeunload`.
  `PickKind` (Open, ImportGlb, ReferenceImage) sets the input `accept` list.
  Inline JS `simp_pick_file(accept, want_handle)` uses `showOpenFilePicker` for
  Open when present and returns the handle object with the bytes; otherwise
  it reads a hidden file input. `simp_save_file(name, bytes, choose, handle)`
  copies bytes into JS memory before `await`; with `!choose` and a handle it
  writes through that handle (`writeHandle` returns the saved `handle`, or
  aborts a failed writable and returns an error), with `choose` it uses
  `showSaveFilePicker` when available and falls back to a Blob download when no
  handle is used or the picker fails; it returns `saved` (with `handle`),
  `downloaded` or `cancelled`.
  `simp_load_storage`/`simp_store_storage` wrap `localStorage`.
  Work recovery uses IndexedDB database `simp` (version 1), object store
  `recovery`, key `current`; `simp_store_recovery(name, bytes, untitled)`
  copies the bytes into JS memory before awaiting and stores name, UTC
  timestamp, untitled flag and raw `Uint8Array` bytes via a promise queue
  (`enqueueRecovery`) that serializes store/load/clear; `simp_load_recovery`
  returns a record or `{error}`, deletes corrupt records, moves a legacy
  `localStorage["simp.recovery.v1"]` JSON record (base64 bytes) into IndexedDB
  then removes the legacy key, and when both exist keeps the newer UTC
  timestamp; `simp_clear_recovery` deletes the IDB record and the legacy key.
  The cached connection (`recoveryDb`) resets on `versionchange`/`close` and
  on a stale transaction; `withRecoveryStore` uses it without an await so an
  urgent unload store starts its transaction synchronously in the page event.
  Recovery ops take monotonic tokens: `simp_store_recovery(name, bytes,
  untitled, urgent)` starts an urgent store at once (bypassing the queue), and
  `withRecoveryStore` skips an older queued store/delete once a newer op
  exists, so urgent flush wins over older autosave/clear work. Rust
  wrappers `load_recovery` (awaited in `web::start` before eframe starts,
  result saved in thread-local `STARTUP_RECOVERY`), `store_recovery(..., op,
  urgent)` and `clear_recovery` (both fire async tasks) return `RecoveryCopy`
  or report errors. Results go into thread-local `INBOX` as
  `WebMessage` variants (`Chosen` and `Saved` carry `Option<JsValue> handle`,
  plus `Downloaded { name }`, `PickCancelled`, `PickFailed`, `SaveCancelled`,
  `SaveFailed`, `RecoveryStored { op, name, error }`,
  `RecoveryCleared { error }`) drained by `web::take_messages`. Settings stay
  in `localStorage`.
- `crates/simp-app/src/main.rs`: `#[cfg(target_arch = "wasm32")] mod web;`,
  exported `#[wasm_bindgen] pub async fn simp_start()`, empty wasm `main`, a
  default `Args` without clap fields, `wasm_bindgen::JsValue`,
  `web_time::{Duration, Instant}`, `App::web_save_pending:
  Option<WebSaveState>` (`WebSaveState { rev, doc }`), `App::web_file_handle:
  Option<JsValue>`, `web_doc_seq`, and `web_recovery_offer:
  Option<WebRecoveryOffer>` (name, timestamp, bytes,
  untitled flag, error), plus `web_recovery_seq`, `web_recovery_store_op`,
  `web_recovery_discard`, `web_recovery_saved_rev`,
  `web_recovery_store_rev` and `web_recovery_store_urgent`.
  Autosave and recovery compare `Document::revision()`, which bumps only on
  real saved-state changes; desktop `autosave` skips when
  `last_autosave_rev == Some(self.doc.revision())` and desktop
  save/load/recovery set that baseline; web Restore and clears record
  `web_recovery_saved_rev = self.doc.revision()`; `store_web_recovery(urgent)`
  serializes and sets `web_recovery_store_op`/`web_recovery_store_rev`/urgent
  flag; `flush_web_recovery` stores urgently on page hide/unload unless the
  revision is already saved or an urgent store for it is in flight, and it
  supersedes an ordinary autosave in flight for the same revision;
  `RecoveryStored` records `web_recovery_saved_rev` on success and ignores
  stale ops. `App::poll_web` handles browser results:
  `open_web_document` (`load_simp_bytes`, refresh, frame, status `opened`; bumps
  `web_doc_seq`; sets `web_file_handle` only on a successful load; clears
  recovery), `import_web_glb` (`import_glb_bytes`, refresh, frame; bumps
  `web_doc_seq`; clears recovery), `open_web_reference`
  (`SheetSource::decode_bytes` then shared `apply_reference_source`), save
  results through
  `finish_web_save` (`Saved { name, handle }` / `Downloaded { name }`: ignores a
  replaced document; updates `doc_path`/`web_file_handle`; if `rev` changed
  keeps dirty/recovery and reports `document changed during save`; otherwise
  clears dirty/recovery and reports `saved`/`downloaded`), cancels, errors,
  `RecoveryStored { op, name, error }` (only
  when `op` matches the in-flight store; updates status only while dirty with
  no offer) and `RecoveryCleared { error }` (closes the offer and reports
  `discarded unsaved work for …` after a Discard; fails in the modal on a
  discard error; otherwise appends a clear warning to status). Wasm `autosave`
  runs every `AUTOSAVE` (5 s) while dirty, only when `web_recovery_saved_rev`
  differs from `self.doc.revision()`, with no recovery offer, bevel preview, save
  or recovery store pending, and calls `store_web_recovery(false)`.
  `store_web_recovery` increments `web_recovery_seq`, sets
  `web_recovery_store_op`/`web_recovery_store_rev`/urgent flag, and calls
  `doc.to_simp_bytes()` then `web::store_recovery(doc_name, bytes,
  doc_path.is_none(), op, urgent)`. `start_with` takes `web::take_startup_recovery()`
  (loaded in `web::start` before eframe starts) into `web_recovery_offer` or
  puts a read error in status; wasm
  `autosave_ui` shows the modal `Restore unsaved work` (`Recovery Restore` and
  `Recovery Discard` hits) and borrows the offer without copying its bytes;
  `restore_web_recovery` validates bytes; `discard_web_recovery` sets
  `web_recovery_discard`, clears the store guard, queues `web::clear_recovery`
  and keeps the modal until `RecoveryCleared`; `fail_web_recovery` shows
  errors (restore keeps dirty, clears the handle and restores untitled state
  or the saved name). Escape/backdrop close the modal only when it shows an
  error. `clear_web_recovery_status` clears the offer/store guard and queues a
  clear after Save/Open/import; clear failures arrive as a status warning.
  `recovery_prompt_open` blocks hotkeys. `open_picker` on wasm waits before
  non-reference pickers while `web_save_pending` is set, calls `web::pick_file`
  or `web_save(true)`; `save()`
  calls `web_save(doc_path.is_none())`; `web_save` validates no bevel preview,
  normalizes `.simp`, encodes `doc.to_simp_bytes()`, records
  `WebSaveState { rev: self.doc.revision(), doc: web_doc_seq }` in
  `web_save_pending`, and calls `web::save_file` with
  `web_file_handle.as_ref()`. `App::run` on wasm intercepts `io.save`/`io.load`/
  `io.import_glb`, refuses `io.export*` with `release_only_status("export")`
  (`export is only in the Release version. This is a browser demo.`), and
  gates `mesh.generate` with `generator_ui::kind_available` and
  `release_only_status` for the generator. The command bar keeps
  `io.export`/`io.export_impostor` entries and shows `RELEASE_ONLY_NOTE` in
  the preview when resolved on wasm. Paint's Auto unwrap hint and right-panel
  note say the demo uses box projection and full unwrap is only in the
  Release version; the web loading card note, first-run screen, initial
  status and About section name more generators, exports and full UV unwrap as
  Release-only features and remind that this is a browser demo. Native CLI, startup, autosave/backup, the
  `picker` module and `App.picker` field/UI, shot, PNG and memory code are
  cfg-gated; wasm defines a local `PickerPurpose` enum and
  `picker_open`/`close_picker` helpers, desktop `autosave_ui`, and per-target
  `autosave` functions. Settings storage is `SettingsStorage::{File(PathBuf) on desktop,
  Browser on wasm}` in `App.settings_storage: Option<SettingsStorage>` (`None`
  in tests without storage); `start_with` takes it, `save_settings` matches it
  and writes `settings::settings_to_text` through `web::store_settings_text` on
  wasm; `App::new` on wasm loads `web::load_settings_text` through
  `settings::settings_from_text`. `SETTINGS_FILE` is non-wasm only.
- `crates/simp-core/src/paint/mod.rs`: `Paint::unwrap` dispatches to native
  `unwrap_xatlas` or wasm `unwrap_box` (deterministic 6-chart box projection),
  sharing layout/triangulation/coverage finish; `xatlas-rs-v2` is a non-wasm
  dependency.
- `crates/simp-core/src/paint/atlas.rs`: private paint atlas packing helpers
  (`allocate_new_face_cells`, `floor_sqrt`, `dilate_coverage`,
  `pack_face_cells`, `face_chart_uvs`) and the degenerate-cell unit test, moved
  out of `paint/mod.rs` without behavior changes.
- `crates/simp-core/src/io.rs` + `io/zip.rs`: compact JSON saves (no pretty
  printing) via `DocFile::to_json` and ZIP entries `doc.json`/`meta.json`/
  `vector.json`; borrowed `DocWithPaint` view overrides paint fields without
  cloning; `write_simp` streams entries one at a time into `zip::Writer`,
  `save` writes JSON directly to the atomic temp file and `save_with_paint`
  streams the ZIP to it (one layer PNG at a time via crate-private
  `Paint::layer_png`), so the file is not built twice in memory; validation
  runs before the temp file is opened; `DocFile::to_bytes(paint)` uses the
  same writers into one Vec for browser bytes; `load_with_paint_and_rig_bytes`
  shares `load_doc_and_parts_from_bytes`; `zip::store_bytes` is a test-only
  wrapper; `unix_now`/pid fallbacks on wasm. Tests assert compact JSON, saved
  ZIP entries equal `to_bytes` entries, streamed `doc.json` equals
  `DocFile::to_json`, validation wins over a blocked temp path, and streamed
  bytes equal `store_bytes`.
- `crates/simp-tools/src/lib.rs`: `Document::revision()` counts real
  saved-state changes (`record_change`, `set_selection`/`edit_selection`/
  `clear_selection`, `set_tessellation_preview`, restore/load/import);
  read-only and no-op commands leave it alone. `Document::file_record`, `to_simp_bytes`,
  `load_simp_bytes`, `import_glb_bytes` wrap the byte IO and command handlers.
- `crates/simp-app/src/image_file.rs`, `reference.rs`: `decode_image_bytes`
  and `SheetSource::decode_bytes` serve wasm and tests; `decode_image` and
  `SheetSource::decode` are desktop-only path loaders (EXIF orientation applied
  through the shared reader) feeding the shared crop dialog.
- `crates/simp-app/src/settings.rs`: `settings_from_text`/`settings_to_text`
  shared by desktop file storage and browser local storage; `SETTINGS_FILE`,
  `settings_path`, `load_settings` and `store_settings` are non-wasm only.
- `crates/simp-app/src/generator_ui.rs`: `BROWSER_KINDS` (nine wasm kinds:
  plant, fern, bushy_tree, leafy_tree, pine, mushroom, coral, fish, octopus),
  `RELEASE_ONLY_NOTE`, `available_kinds` (all `KINDS`, so the browser lists
  missing kinds too), `kind_available`, `kind_menu_label` and
  `kind_option_hint` (missing browser kinds get `(Release version only)` and
  the Release-only demo note); the Generator panel shows a note under the
  combo when a missing kind is chosen. Grouped types stay in the type list:
  `type_menu_label_for` marks Biped and Quadruped release-only when none of
  their subtypes can build, `type_option_hint_for` says `Choose Biped, then
  pick a subtype to generate.` and `subtype_menu_label_for` marks missing
  subtype choices; the subtype row shows Generic plus every choice. Tests
  cover both desktop kinds, category/type/subtype labels and browser-only
  labels/notes.
- `web/` and `packaging/`: `web/index.html` (canvas + loading/error overlay,
  `<link rel="icon" href="favicon.ico">`), `web/favicon.ico` (16/32/48 px ICO
  from `packaging/simp-128.png`), `web/style.css`, `web/index.js` (`init()` then `simp_start()`, hides overlay,
  tracks the primary pointer and on pointercancel/touchcancel calls
  `simp_pointer_cancel()` plus a synthetic pointerup to end interrupted drags,
  shows startup errors and browser requirements), `web/_headers` (no-cache,
  `nosniff`, no referrer); `packaging/build-web.sh`
  installs/uses wasm-bindgen-cli 0.2.130 under `target/web-tools`, runs
  `cargo build --release -p simp-app --target wasm32-unknown-unknown --locked
  --offline`, runs `wasm-bindgen --target web --no-typescript --out-name
  simp_app`, copies `web/*` plus `packaging/README-web.md` into `dist/web/`,
  and for the default `dist/web` output runs `packaging/check-web-deploy.py`.
  `freebuff-site.json` (root) and `packaging/web-worker.js` supply the
  Freebuff Sites manifest and asset worker so Publish can deploy `dist/web/`;
  `packaging/check-web-deploy.py` mirrors the strict manifest field/module/cache
  rules, ignores JS comments in the worker, validates `_headers` and checks
  asset names/sizes/counts and snippets; `packaging/test_check_web_deploy.py`
  covers valid, invalid and oversized fixtures. `packaging/check-web-live.py`
  checks the published Preview URL against every served file in `dist/web`
  (except `_headers`; HTML normalized only for Cloudflare's injected analytics
  script), WASM MIME type/byte size/SHA-256 and deployment headers on every
  response; `packaging/test_check_web_live.py` (8 tests) covers matching,
  changed HTML/WASM, changed `index.js` and nested snippet, same-size WASM
  hash change, beacon injection, `_headers` exclusion and a missing served
  file (HTTP 404). The Freebuff site ID is in
  `freebuff-site-id.txt`; Preview
  `https://simp-browser-demo-qc2cik-preview.freebuff.site` is published from
  the current `dist/web` build (rebuilt and redeployed 2026-12-29 with the
  WebGL 2 Vector Base shader fix and `favicon.ico`; `deployed_at`
  2026-12-29T04:56:01.491Z, operation
  `a76a608b-3c0f-4839-b904-61b877094b17`, requestId
  `simp-web-20261229-preview-favicon`, `published: true`; Production
  unpublished), with WASM `application/wasm` (13,720,557 bytes, SHA-256
  `889fabacb4a7b3e7751606211f0ef7561513933cd2749731e9455ea260a201a6`),
  `favicon.ico` (6,558 bytes, `image/vnd.microsoft.icon`, SHA-256
  `308bc44dd24d787e133a6538ddaf11c59c5f67116f77e4dc8adbf8b6da58e979`) and
  the three `_headers` values served; `check-web-live.py` passes with all
  served files matching `dist/web`. The live HTML has Cloudflare's analytics
  script injected in addition to local `dist/web/index.html`. `packaging/smoke-web.py` is the repeatable browser smoke test:
  standard-library Python serves `dist/web/` on an ephemeral `127.0.0.1` port,
  starts a private Xvfb display and Firefox profile, speaks Marionette directly,
  mocks `showOpenFilePicker`/`showSaveFilePicker`/handles/download capture in
  the page, and checks Open, Save overwrite, Save As handle switch, cancelled
  Save As/Open and failed Open/read handle retention, failed Save and Save As
  writes aborting and keeping the handle for retry, edit and Open during a slow
  save, rejecting Open/Save pickers falling back to the input or a download,
  file input Open and Save/Save As download fallback with pickers removed,
  the page's browser-demo/Release-version note, Generator category/type menus
  and focused Generator panel, additive browser Random and Auto random seed
  additions (visible seed repeated, old vertices unchanged), missing Generator
  kinds, command bar export, first-run/About/Paint unwrap reminders with
  browser box-projection unwrap, the Settings-menu icons-only checkbox (version
  2) across reload, the fixed Delete key (Del row hint, saved settings omitting
  `model.delete`, and physical Del deleting one selected face), the Cloth rail
  tool in the new layout (shelf, open-shell conversion and selected cloth
  faces), the Hair rail tool (shelf, cube click growing 256 guides, and shelf
  Clear hair removing them), Animate timeline scrub of a rotation key (45
  degree pose at 1 s), Move Bone posing the skinned child bone, connected Add
  Bone joining its parent's tail, Wave preset keying the right arm with a pose
  change on scrub, Walk preset replacing those paths with an alternating-leg
  clip that includes the feet and also scrubs, Idle/Talk/Run preset loops and
  scrubs, and Edit Bone drag cancellation (live tail
  drag saved, then cancelled with the `1` mode switch or a Weight Erase rail
  click while the mouse stays down; rest rig restored and kept after release),
  and browser work recovery (unsaved cube recovery copy wait in
  IndexedDB database `simp` store `recovery` key `current`, reload and
  Restore, reload and Discard removing the record and another reload keeping
  it removed, hidden-page, immediate-reload and real tab-close flush saving a
  cube edited less than 5 seconds earlier (checked before any autosave copy
  exists; tab close opens an observer tab, closes the dirty tab, and reloads
  the observer), a painted 64px ZIP cube flushed on immediate reload then
  restored with its base texture, a legacy `localStorage` copy `legacy.simp`
  moving to IndexedDB and being removed from `localStorage`, and a 6 MiB raw
  copy plus legacy timestamp precedence and urgent-store ordering through the
  real inline bridge); options
  `--web-dir`, `--screenshots DIR`, `--keep`, `--timeout`. Verified on Firefox
  162 / private Xvfb against `dist/web` (WebGL 2 llvmpipe): all checks passed,
  including the recovery flow (and a further reload stayed clear), and
  nineteen screenshots were captured (key states inspected: Settings modal,
  category/type menus, missing kind, focused Generator panel, Paint panel
  note). Extended on 2026-12-19 to 35 `ok:` checks with fixed Delete and the
  Cloth/Hair rail tools: it toggles Icons only twice to own its version-2
  settings write, asserts no `model.delete` entry and C/H Cloth/Hair
  shortcuts, shows the Settings Del row hint (`Delete uses the fixed Del key
  and cannot be rebound.`), clicks `Del` with no picker opening, removes a
  selected face with the physical Del key, converts a 5-face open shell with
  the Cloth rail click and again with the shelf `Make cloth` button after
  undo, and grows 256 guides with the Hair rail click then clears them with
  the shelf `Clear hair` button; 28 screenshots (00-27) inspected, including
  the   new states 19-27. Extended later on 2026-12-19 to 36 `ok:` checks with
  Animate Edit Bone drag cancellation: a rigged cube fixture's live tail drag
  is saved with the mouse held, then cancelled by the `1` mode-switch key or a
  Weight Erase rail pointer click (synthetic PointerEvents while WebDriver
  holds the drag), with the rest rig saved and compared both while held and
  after release; later extended to 39 `ok:` checks with the Animate timeline,
  Move Bone and connected Add Bone check, with 33 screenshots (00-32, new 30-32
  inspected showing the timeline, scrubbed pose and Move Bone pose), then to
  44 `ok:` checks and 41 screenshots (00-40) with Wave, Walk, Idle, Talk and
  Run preset loops, replacement and scrubbing across all five presets (33-40
  inspected: before, Wave, Wave scrubbed, Walk, Walk scrubbed, Idle scrubbed,
  Talk, Run scrubbed), then to 45 `ok:` checks and 42 screenshots (00-41) with
  a held timeline key-dot drag snapping the 2 s key to 1.5 s (`32-animate-
  key-drag.png` inspected; later preset shots shifted to 34-41). Rebuilt for the
  2026-12-19
  layout structure (8 public files, 12.26 MiB, wasm 12,667,193 bytes, sha256
  `cff8d6c7...22ba59a`): smoke updated for the Settings-menu checkbox, category
  `Sea life`/type `Shell` missing-kind flow, focused Generator panel (Import
  GLB hidden by focus and restored by Paint mode), full vs focused seed
  controls and additive generated-part comparisons.   Rebuilt again after the
  Generator alignment and rest-pose fixes (8 public files; wasm 12,640,604
  bytes, sha256 `483a3681...8027cf`), with aligned smoke click offsets
  (`GENERATOR_TYPE_FROM_RIGHT`/`GENERATOR_SHELL_FROM_RIGHT` 132,
  `GENERATOR_RANDOM_FROM_RIGHT` 56); smoke passed all 35 checks and 28
  screenshots. The Preview was redeployed on 2026-12-19 at 20:06 UTC, 20:13 UTC,
  22:03 UTC and 22:58 UTC, and on 2026-12-20 at 00:19 UTC and 00:48 UTC after
  the Animate timeline/connected-bone/Move Bone/rotation-key work and its
  audit fixes (8 public files, final wasm 12,680,186 bytes, sha256
  `91fbdd27...3a414b12`, operation
  `5d28420e-1d4f-488c-b5f8-b0e5d3ed5316`, requestId
  `0d31a75d-0bcc-48e1-9ee1-38e6e842a575`); live `check-web-live.py` passes,
  all seven served files match `dist/web`, and the smoke screenshots confirmed
  the new rail and timeline.   Rebuilt and redeployed the published Preview on 2026-12-20 at 09:17 UTC
  with the Animate timeline key dragging build (8 public files, wasm
  12,754,511 bytes, sha256 `146d6dd7...e2ea5566`, operation
  `653a8d4d-3761-4f7f-92b6-412d44159aee`, requestId
  `f7937147-e9f9-41f4-82c8-e31e61aaa1d0`); `check-web-live.py` passes, all
  served files match `dist/web`, and the live page loaded every asset with
  HTTP 200. `packaging/README-web.md` documents build, serve, deploy,
  smoke test and differences (same layout, browser file choose/save, six
  generators with category/type and focused panel, no exports/`.bak`/in-app
  picker, browser recovery in IndexedDB with legacy localStorage migration,
  box unwrap fallback, version-2 localStorage settings with fixed Delete).
  On 2026-12-20 `--url URL` was added (drives an already running site instead
  of serving `dist/web`) and the Animate timeline check now ends with a
  rest-pose step: open a fresh rigged fixture, press `6` and `N`, drag the
  panel scrollbar to the Rig section, capture `42-animate-rig-rest.png` (Rig,
  `2 bones, pose: rest`, Pose 1, root, `X 0°`, `Y 0°`, `Z 0°`), save and
  require the rest rig and identity pose, then reload. The live Preview run
  passed 46 `ok:`
  checks and 43 screenshots (00-42); 10/11/12/30/32/33/42 inspected. Compact
  touch checks (2026-12-20) extended `smoke-web.py` to 56 `ok:` checks and 53
  screenshots (00-52) against `/tmp/simp-web-mobile`: Firefox touch prefs
  (`dom.maxtouchpoints.testing.value` 5,
  `dom.w3c_touch_events.enabled` 1, legacy touch APIs and coarse pointer
  capabilities) plus a chrome `userChrome.css` min-width override let
  `WebDriver:SetWindowRect` produce exact 390x844 and 844x390 inner viewports.
  Both orientations assert full-viewport canvas and coarse touch, touch-scrub
  the timeline to the 45 degree pose, touch-drag the panel scrollbar to Reset
  Pose and tap it, touch-drag the 2 s key dot to 1.5 s (held and dropped
  screenshots), and check saved pose/keys/rig plus touch and touch-pointer
  event counts. Screenshots 43-52 were inspected (compact start screens,
  Animate, scrolled panel with Reset Pose, held moving-key label and dropped
  key). Extended on 2026-12-23 to 64 `ok:` checks and 55 screenshots with
  compact touch timeline markers in both orientations: tap timeline and Set
  Marker at 0.5 s, rename the field to Stop, add Stop at 1.5 s and require
  both saved markers; touch-drag the Start flag from 0.5 s to 0.83 s and
  require snap to 24 fps frame 20 (0.8333 s); tap Marker +1f then -1f and
  require frames 21 then 20; hold a Start flag touch drag, press Escape while
  held, release, and require Start stays on frame 20. Smoke coordinates were
  updated after the new Prev/Next Marker buttons changed the shelf: desktop
  `ANIMATE_TIMELINE_Y` 645→620, `ANIMATE_KEY_DRAG_Y` 637→613,
  `ANIMATE_PRESET_Y` 578→552; compact portrait/landscape scrub, timeline key,
  panel scrollbar/Reset Pose and marker row coordinates now follow the
  current layout (portrait status-bar wrapping is handled by separate
  first-marker coordinates, and saved portrait marker tests stay in the
  single-digit undo layout before the final +1f/-1f increases the digit).
  The cancel check saves while the drag is held (Start moved to 1.25 s),
  saves again while still held after Escape (Start restored to frame 20),
  then releases and saves (still frame 20). Extended again on 2026-12-23 to 72
  `ok:` checks and 57 screenshots with the red on-screen Cancel control and
  browser interruptions: a held drag moves onto Cancel (bottom right, below
  the marker flag band so right-end flag drags still commit) and releases
  there; a second finger taps Cancel while the first finger keeps dragging; a
  pointercancel and then a touchcancel DOM event are dispatched mid-drag
  (saved held state proves Start moved, saves after the cancel prove frame 20
  restored, release saves again, and later taps/drags prove touch still
  works); a final Stop drag from 1.5 s to 1.8 s at flag-band height commits to
  frame 43 instead of hitting Cancel. Screenshots 53/54 show the Cancel
  control in portrait/landscape. The local `dist/web` was rebuilt
  (`78a4f150...`); Preview was not republished. One intermediate full run timed out at the existing painted ZIP
  immediate-reload recovery flush; the rerun passed all 56 checks. Follow-up
  (2026-12-20): `check_painted_recovery` compares before/after viewport
  screenshots, requires Model-to-Paint layout change of at least 20,000 body
  pixels (retrying one missed 3 key), then at least 1,000 changed central
  pixels for the stroke (retrying one dropped drag), and fails explicitly on a
  missed mode key, stroke or failed open instead of waiting on reload
  recovery. Full smoke and injected mode/stroke/open-failure checks passed.
  README copies stayed identical/unchanged because
  `dist/web/README.md` is served live; `dist/web` and Preview were not
  touched. Mobile
  views at CSS 390x844 and 844x390 (Firefox BiDi, DPR 1, iPhone UA, mouse
  input only) confirmed Generator, 0° Rig fields and timeline key dragging
  (snapped 1.5 s, rig kept) in both orientations, and found no responsive
  layout: portrait top bar overlap with hidden tabs and Save/Settings, clipped
  first-run overlay, 30 px viewport with rail and panel open, wrapped shelf
  labels, truncated status; landscape right panel ~233-265 px tall needing
  scroll for Generate and Rig, ~233 px viewport with panel open, type menu
  over the shelf; both have small hit targets (7 px key reach, 12 px key
  lane, 10 px scrollbar, 26 px rail rows) and hover-only hints. README copies
  were left identical and unchanged because `dist/web/README.md` is served
  live and Preview was not republished.
- Real-picker check (2026-12-18): Chromium-based Google Chrome 157.0.8103.38
  (Flatpak; standalone Chromium was not installed) on private Xvfb `:92` with
  private D-Bus, `xdg-desktop-portal` and `xdg-desktop-portal-gtk`. Real GTK
  dialogs from `Ctrl+O`/`Ctrl+Shift+S`: Open loaded `cube.simp`; Save As wrote
  `saveas.simp`/`saveas2.simp`; `Ctrl+S` overwrote the Open handle after
  Chrome's `Save changes to cube.simp?` prompt and overwrote the Save As handle
  without a prompt, changing selection bytes, no new picker (status `saved`),
  and valid `simp check` output. Repeated on Xvfb `:93` after the direct-handle
  simplification: cancelling Chrome's write prompt left the file unchanged and
  kept the Open handle for retry; Save As overwrite and `save cancelled` /
  Open `cancelled` kept the old handle working; every save passed `simp check`
  and no download fallback occurred.

## Scrub boss asset datapoints (2026-12-22)

- `shots/scrub-boss.simp`, five clips and `shots/scrub-boss-animations.simp`
  are painted ZIP documents written by `python3 shots/scrub_boss_build.py`
  (`--render` adds previews). All seven pass
  `./target/debug/simp check <file> --json`: `ok: true`, `problems: []`,
  6,532 mesh triangles, 3,538 weighted verts, 24 bones, 136 closed parts,
  0 paint UV problems, 0 rig problems. Rest bounds are 3.000 m tall.
- Merged timeline `shots/scrub-boss-animations.simp` (`doc.json` extra
  top-level `animation_clips`, ignored by SIMP's `DocFile` loader): 24 fps,
  `gap_frames` 1; segments `walk` frames 0..30 / 0..1.25 s loop, `run` 31..49 /
  1.291667..2.041667 s loop, `charge` 50..74 / 2.083333..3.083333 s loop,
  `slam` 75..135 / 3.125..5.625 s, `rear` 136..194 / 5.666667..8.083333 s;
  total 194 frames (8.083333 s), 195 keys per bone, 18 shifted camera keys.
  Each merged segment's key slice equals its standalone clip exactly
  (positions, rotations, scales; frame-grid times). Within each clip the first
  and last keys match; walk/run/charge start and end at their loop (phase-0)
  pose, not rest, while slam/rear start and end at rest. Adjacent clips
  interpolate from the prior last key to the next first key over the
  1-frame gap (1/24 s). The same document stores top-level `markers` with ten
  entries: `walk_start` 0.0, `walk_stop` 1.25, `run_start` 1.291667, `run_stop`
  2.041667, `charge_start` 2.083333, `charge_stop` 3.083333, `slam_start`
  3.125, `slam_stop` 5.625, `rear_start` 5.666667, `rear_stop` 8.083333;
  `merged_markers` writes them and `verify_merged` checks one start/stop
  marker per clip at the clip-table times.
- Look: bare skull with dark sockets, jaw/teeth, 3-layer glowing red eyes
  (`eye_red`/`eye_hot`/`eye_core`), faceted 5-sided crystal antler branches
  with sharp tips reaching 3.0 m, 12 exposed ribs, 8 spine spikes, 4 cloven
  hooves, and a blackened hide cloak of long strips widened 1.35x with 3 torn
  overlay strips per side, collar/throat/brisket strips and 3 tail strips.
- Clips (24 fps, all 24 bones keyed, first/last keys identical):
  `walk` 1.25 s / 30 intervals, IK 4-beat walk (offsets LF .25, RF .75, LH 0,
  RH .5, duty .68, stride 0.52/0.48 m,
  `root_y = -0.090 + 0.015*cos(4*pi*p - 0.5)`); `run` 0.75 s / 18
  intervals, gallop with hind pair offsets 0/0.08 and front pair 0.50/0.58,
  duty 0.30, two flight gaps, explicit body arc
  `root_y = -0.115 + 0.040*cos(4*pi*p - 5.529)`; `charge` 1.0 s / 24
  intervals, same footfall with longer stride (front 0.62, hind 0.56 m),
  `root_y = -0.150 + 0.032*cos(4*pi*p - 5.529)`, lowered torso/neck/head and
  antlers forward; `slam` 2.5 s / 60 intervals (rear at .60, alternating
  front kicks at .82/1.08/1.32 with hooves ~0.95-1.20 m up, dive 1.74,
  impact 1.84 with front soles at 0.0000 m and skinned min y 0.0000 m,
  recover); `rear` 2.417 s / 58 intervals (peak 1.05: front hooves 1.52/1.31
  m up, antler tips 3.64 m, pawing 1.35/1.65, settle).
- Walk/run/charge legs use two-bone sagittal IK (`solve_leg_pose` + Newton
  polish against FK); `flat_hoof_euler` holds hooves world-flat (or X-pitched
  in swing) so leg spread and torso roll cannot tip hoof corners into the
  ground. Slam/rear states flatten grounded hooves the same way. Stance
  planted-sole error <= 0.00002 m; root acceleration max 11.2 m/s² (run) and
  5.1 m/s² (charge) at 480 Hz sampling. `build_clip` checks skinned mesh
  minimum y on every frame: all five clips report 0.0000 m and fail below
  -0.012 m (the earlier walk dipped to -0.055 m before the IK/flat-hoof fix).
- `--render` verified: 1280×800 stills; `shots/scrub-boss.png` (3×2: iso,
  front, left, back, skull close-up, antler close-up); labeled per-clip sheets
  (`shots/scrub-boss-{walk,run,charge,slam,rear}.png`; 2×2 for the loops, 3×3
  for slam, 3×2 for rear) and H.264 MP4s (30/18/24/60/58 frames, 24 fps).
  Refactor cleanup removed unused helpers/imports, unified gait through
  `motion_table`/`pose_gait` and sheet layout through `CLIP_SHEETS`; rebuilt
  standalone docs (`doc.json`, `preview.png`, texture), sheets and MP4 bytes
  match the pre-refactor versions exactly. Merged-file sample renders match
  standalone frames (only tiny f32 edge sampling differences at shifted camera
  key times). No core code changed; no fmt/clippy/test/doc/web rebuild was needed.

## Open PLAN §28 work not built here

Hair skin weights/pose deformation and skinned GLB clip export are not built
yet. Card shaders (`impostor.wgsl`/`.wesl`), Bevy 0.20 example, `simp check
--card`, MCP stdio transport, `select.faces`, procedural `poly` low/high,
recipes 01–10, `CHECKS.md`, `skills/simp/SKILL.md`, GLB/OBJ/card hair export,
whole-object transforms, docs/CLI/MCP dispatch and the hair recipe are done.
`simp check` covers topology, planarity, flipped/inside-out/zero-volume
shells, loose vertices, empty scenes, hair counts, rig bones/weights, finite
values, triangle areas and (with `--card`) the 16-direction card gate; clip
checks wait for rig export. See `PLAN.md` §28 and `DIARY.md` before starting
the rest.

## M6 AI package / M7 card additions (2026-12-21)

- `PolyCount` lives in `simp_core::mesh::generate` (re-exported as
  `simp_core::generate::PolyCount`); `PolyCount::from_name("low"|"high")`,
  `name()`, default `Low`. Low output is byte-identical to earlier generator
  output; high is check-clean, denser for all 77 kinds, under 8,000 triangles.
  `mesh.generate`, `mesh.add_primitive` and `mesh.append_primitive` accept
  `"poly": "low"|"high"` (unknown values fail with `unknown poly count` and
  leave the document unchanged). App Generator panel stores `GeneratorUi.poly`
  and sends it in `mesh.generate`; `panel_ui` includes `"poly"`; test clicks
  `Generator high poly` and compares against the command output. `select.faces`
  and additive `mesh.append_primitive` (optional `translate`; auto-places +X of
  current bounds when omitted, selects new faces) are registered in `COMMANDS`
  (64 commands); docs generated in TOOLS.json/MANUAL.md.
- Legacy MCP stdio tested via `simp_mcp::handle_line` and `serve` over
  `Cursor` (6 mcp tests pass); `echo '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' | ./target/debug/simp mcp`
  returns a JSON-RPC tools array.
- Card export folder files are `albedo.png`, `normal_depth.png`,
  `impostor.json`, `impostor.wgsl`, `impostor.wesl`, `README.md`,
  `bevy_impostor/{Cargo.toml,src/main.rs,assets/...}`. Recipe 07 uses
  `views: "4x2"`, `cell: 128` for fast CI; `simp check --card` constants are
  16 directions, mean limit 4.0, high diff >32, fraction limit 1.5%.

## Snail ferry asset and plugin gap fixes (2026-12-26)

- Scrub's next asset (`Scrub Test/docs/character-sheets/README.md`) is the
  rocket sea-snail ferry; built with the 77-command Scrub SIMP plugin installed
  at `Scrub Test/.claude/skills/simp/` through its MCP server (`run_commands`,
  `check_document`, `io.save`). Deliverables in `shots/snail_ferry.*`;
  `Scrub Test/simp/shots/` untouched.
- Doc gap fixes from the build, in this tree and ported to the Scrub
  77-command tree (`Scrub Test/simp/crates/simp-tools/src/docs.rs`,
  `skills/simp/SKILL.md`, regenerated `docs/ai`, synced `plugins/simp/` and
  `Scrub Test/.claude/skills/simp/`):
  - `PLUGIN_NOTE` and the skill plugin bullet: MCP starts with one empty
    document and has no open or save tool; use `io.save` `{path}` and
    `io.load` `{path}` through `run_commands`.
  - Mesh edit semantics: `mesh.push_pull` moves only selected faces and splits
    coplanar neighbours (cross-shaped box unless all coplanar faces are
    selected with `select.faces by: "normal"`); a negative distance sinks the
    face; `mesh.transform` `scale` is uniform only and `pivot: "selection"` is
    the vertex average.
  - Paint semantics and skill step 7: xatlas makes many small charts per part;
    `paint.fill` with `uv` floods one chart and fails on uncovered points;
    `paint.stroke` dabs are not clipped to one island; UV mapping lives in
    saved `doc.json` `paint.uv.faces` / `paint.uv.corner_verts`.
  - Procedural generators and skill step 2: `mesh.generate` on a non-empty
    model uses the `mesh.append_primitive` +X gap rule (0.05 m or 10% of
    `size`) and has no `translate` param; `spiral_shell` is a flat coil about Y
    (142 faces low, about 0.5–0.6 m across and 0.29 m thick at size 1).
- Tests: this tree docs (10) + `plugin_package` (3) + `sync-plugin.sh --check`
  pass; Scrub tree docs (10) + `plugin_package` (3) + sync check pass.
  Re-running the 286-command recipe through the 77-command build (installed
  plugin and `~/.local/bin/simp`) reproduces byte-identical `doc.json`,
  textures and iso render; this tree's 83-command CLI gives identical
  textures and preview, and its `doc.json` adds the two extra paint channels
  (`occlusion`, `emissive`).

## Rocket snail rebuild (2026-12-26)

- Rebuilt the asset from the user's description only: slug body (9 overlapping
  icospheres), white eyes on stalks, upright `spiral_shell` seed 2 scaled 3.15
  with a quadsphere centre boss (size 0.32), two side rockets (pushed cylinders, cone nose
  cones, cone engine bells, emissive flame cones); no platform. Painted at
  1024 px: per-chart fills for base, roughness, metalness and emissive (silver
  metal rockets, coral nose cones, dark bells, cream shell with terracotta
  sunburst stripes, teal body with coral spots and pale belly, white eyes,
  dark pupils with highlights, orange emissive flames).
- Deliverables `shots/rocket_snail.{simp,json,png,sheet.png,_check.json}`; the
  earlier `shots/snail_ferry.*` files were removed. `shots/rocket_snail.json`
  replays byte-identical with `target/release/simp`.
- Note from this build: `simp run --doc out.simp` loads `out.simp` when it
  exists before running the script, so delete the target first for a clean
  replay.
- Enlarged the shell after user feedback ("shell is way too small for that wide of a
  body"): scale 2.2 to 3.15, raised so the coil centre sits at y 1.72, z -0.35
  (shell spans y 0.66..2.48, z -1.06..0.62, thickness 0.90 m), boss 0.24 to 0.32;
  repainted and re-rendered; same files and doc artifact updated.
- Shell symmetry fix after user feedback ("shell is sticking out on the one side.
  Both sides should be equal, with the center slightly inset"): the generated
  `spiral_shell` rises 0.18 along its coil axis (a low spire), so once upright
  it leaned to +X. Added `select.all` + `mesh.mirror` (`axis: x`, `weld: false`)
  on the placed shell: `mesh.mirror` duplicates the selection mirrored across
  X=0, giving a second closed shell that balances the first (284 shell faces
  total, bounds x ±0.452). Repainted from the new unwrap (61,606 dabs) and
  scored 1362 faces / 1800 tris; renders delivered as separate 900×900 cropped
  view images in the doc artifact instead of one sheet (the app cannot zoom).
- Shell rebuilt clean after user feedback ("Clean the shell overlap, and the
  side view reveals a hole straight through the shell"): the mirrored
  `spiral_shell` pair (overlapping ribbons, open tube centre) was replaced by
  one swept planispiral tube built from SIMP commands: a 16-sided cylinder is
  extruded 30 times along a log-like spiral in the YZ plane (`mesh.extrude`
  plus `mesh.transform` rotate/scale/translate per ring, computed in
  `/tmp/sh/build_shell.py`), so the tube is symmetric by construction, the
  whorls overlap into one surface, the outer end tucks into the body and a
  `quadsphere` knob (r 0.21) closes the spiral centre. Note: the turtle sweep
  needs the extrude cap rotated to the true path tangent and the axes picked
  by face index (not by normal, which also catches the new shell's end cap).
  Warped tube quads can make xatlas split a face during `paint.unwrap`; the
  kept parameters (N 30, rho 0.13..0.293) unwrap clean (0 splits). Repainted
  (64,807 dabs), scored 1576 faces / 2528 tris, `simp check` clean; six 900×900
  view images replaced in the doc artifact, `shots/rocket_snail.*` updated.

## Chibi pirate Cthulhu asset and clips (2026-12-27)

- Request: test Model, Sculpt, Paint and Animate with Vector layers on a 30k
  poly chibi crazed Cthulhu, 4 m tall, shiny green freckled mucus skin, pirate
  outfit, turquoise hooked trident, with five bouncy clips (idle, maniacal
  laugh, jump with a ground lightning ring on trident impact, wacky wind-up
  trident swing, faint with X eyes).
- Build: `python3 shots/cthulhu_build.py [--fast] [--render]` (deterministic;
  reads `shots/cthulhu_seed.{json,simp}`, writes `shots/cthulhu_sculpt.json`).
  `cthulhu_anim.py` holds rig, FK, numpy LBS deform, grounding, all poses,
  visibility keys, markers, cameras, clip and merged assembly, checks and
  renders; `cthulhu_build.py` imports it inside `main()`. `cthulhu_anim.seat_teeth(doc,
  parts)` applies `TEETH_OFFSET = (0.0, 0.0, -0.045)` to all 11 tooth parts
  (286 verts) on the base document before the rig and the clip/merged docs
  are built from it.
- Geometry: 104 closed triangle parts, 15,310 verts, 30,216 tris; 4.000 m
  tall; bounds x -1.552..1.702, y 0..4.000, z -1.325..1.770; 0 boundary /
  non-manifold / n-gons / flipped. Head: big green octopus head with two
  mismatched bulging eyes (X-eye pair parts 5-8 hidden until the faint),
  brows (one high, one low), open mouth with teeth/tongue, 8 face tentacles,
  side fins, small bat wings with ribs, slouchy purple tricorn (crown, brim,
  feather), slime drips. Body: pot belly, plum coat with lapels/buttons/gold
  trim, cream shirt, sash, belt and gold buckle, epaulettes, collar, coat
  tails, cuffed sleeves, green mitten hands (3 fingers + thumb), baggy
  trousers, buckled boots. Trident: turquoise shaft, collar, gem, butt, 3
  curved prongs with barbs (all weighted to the `trident` bone). Ring: 10
  zig-zag bolts + 2 bands (parts 92-103) hidden except during the jump.
- Atlas / paint: atlas density 0.1024, 62.0% area used; 1024 px Vector paint,
  2,643 shapes over 16 layers in 6 channels (base 171/1064/348,
  roughness 105/86/13, metalness 19/32/15, emissive 56/3/2, height 436,
  occlusion 227/63/3). Mucus skin: low-roughness gloss streaks, beads,
  freckles, drips, glossy eyes. Lightning ring is cyan (#42d8ff / #1fb6f2).
- Sculpt: 11-command `sculpt.stroke` pass on the work doc
  (`shots/cthulhu_sculpt.json`, `--fast` skips the check only): belly push
  (2 dabs), smooth, cheek puff, hat crown dent; 585 verts moved, max 0.0240 m,
  0 self-intersections over all parts (a stronger first belly dab folded the
  thin buckle plate, so it was lowered and softened).
- Rig: 47 bones: root, hips, spine, chest, neck, head, jaw, hat, feather,
  eye_L/R, fin_L/R, wing_L/R, coattail_L/R, 8 face tentacles with 2 bones
  each (tent_must_L/R, tent_beard_L1/L2/R1/R2, tent_lip_L/R), arms
  (upperarm/forearm/hand L/R), trident, legs (thigh/shin/foot L/R), ring;
  15,310 influences. Key semantics: key `position` = model-space bone head
  target (grounding is baked per frame); `rotation` = rest-local delta
  `conj(REST) * R_world * REST` (euler = world axes); `scale` = rest-local
  about the posed head, inherited by children. Poses use `rot` (local euler),
  `wrot` (world-axis euler, used for the trident), `scl`, `off`, `lift`,
  `ground` ("sole" default, "mesh" for the faint), `drop` (world-space
  release of `hat` and `trident` with a smoothed blend; child bones follow).
- Clips at 24 fps (standalone docs + merged `cthulhu-animations.simp`, 359
  frames = 14.916667 s, 1-frame gap, `animation_clips` table, 26 markers):
  idle 0..48 (2.0 s loop: breathing, belly, tentacle sway, trident tap);
  laugh 49..121 (3.0 s: four "ha" bounces, head tossed back, jaw wide,
  hat hops 0.2 m, trident out to the side); jump 122..206 (3.5 s: deep
  crouch, takeoff f16, rising tuck with the left arm out, apex f28 with the
  trident held overhead, slam down f37-40, trident tip 0.013 m above ground
  f40..f60, ring scale 0.04 -> 1.16 -> 1.0 visible f40..f59, landing squash
  f40 + 3 bounces, recover); swing 207..285 (3.25 s: wacky wind-up with crossed eyes and a
  raised boot, yaw keys 0 -> +52 -> -44 deg whip f32-40, trident sweep,
  follow-through and wobble); faint 286..358 (3.0 s: shock stretch, dizzy
  sway, X eyes swap at f16 (12.583 s merged), stiff backward plank fall,
  impact f27, bounce, settle lying on the coat with boots and knees up, X
  eyes facing the camera, hat lands beside the head (release 0.72 s, landed
  1.10 s), trident lands on the floor in front (release 0.80 s, landed
  1.08 s), leg and arm twitches until 2.78 s).
- Grounding: `body_mask` excludes the ring; dropped bones' verts are masked
  from grounding; `ring` bone key always pinned to its rest head position;
  body mesh min-y: idle 0, laugh -0.007 (coat tails), swing -0.001, jump 0,
  faint 0.
- Checks: `simp check` ok on all 7 docs (30,216 tris, 47 bones, 0 rig
  problems, 0 paint UV problems, 2,643 shapes); builder 0 self-intersections;
  `verify_merged` checks the clip table (frames, start, end, duration), that
  every standalone key appears in the merged paths at its global frame with
  identical values, the camera key count, unique sorted markers, and strictly
  increasing visibility key times. Merged visibility is built from the same
  `clip_visibility()` as the standalone docs (global jump/faint frame
  offsets, keys merged per part). Held-trident clearance:
  `held_trident_hits()` in `cthulhu_anim.py` tests every frame of every clip
  (trident triangles vs precomputed part triangles over a 0.25 m spatial
  grid). Each visible non-holding part must stay at least
  `HELD_CLEARANCE_MARGIN = 0.01` m from the trident. A triangle crossing or a
  closer gap raises `RuntimeError` with clip, frame, time, part and gap.
  Candidate pairs are collected out to `HELD_CLEARANCE_GATE = 0.08` m so the
  printed minimum gap is exact when below 0.08 m (else `>= 0.08 m`).
  Excluded: `TRIDENT_HOLD_PARTS` (right hand, three fingers, thumb, cuff and
  forearm sleeve), the ground lightning ring effect, and hidden eye/X-eye
  parts per `clip_visibility`. `build_clip` fails before writing on any hit;
  `build_all` first runs `self_test_held_clearance()` (synthetic crossing and
  sub-margin pairs must fail). All clips pass: idle 0.0128 m, laugh 0.0509 m,
  jump 0.0622 m, swing 0.0337 m, faint 0.0218 m.
- Renders (`--render`, all written by `render_review`): `shots/cthulhu.png`
  (3x2: iso, front, left, back, head close-up, trident close-up),
  `shots/cthulhu-<clip>.png` (contact sheets) and `shots/cthulhu-<clip>.mp4`
  (1280x800, h264, yuv420p, 24 fps, 48/72/84/78/72 frames). Cameras are keyed
  per clip: default `CAM0 = ((0, 2.0, 0.15), 7.8, 0.52, 0.12)`; jump pulls
  back to 10.4 at the apex; faint swings to yaw 1.26, pitch 0.37, distance
  8.6 to view the lying body.
- GUI smoke (Xvfb, copy of `cthulhu-animations.simp`): 44 frames in 0.89 s,
  mean 22.10 ms (45 fps), 30,216 tris, wgpu Vulkan, valid, exit 0. The old
  note that the hidden ring showed in the live window at rest is fixed:
  `App::start_with` calls `upload_mesh()` before frame 1.
- Teeth (2026-12-27): `cthulhu_anim.TEETH_OFFSET = (0.0, 0.0, -0.045)` moves
  all 11 tooth parts (`tooth_u0..u5`, `tooth_l0..l4`; 286 verts, faces
  6868..7395) back in Z through `seat_teeth(doc, parts)`, called in
  `cthulhu_build.py` before `setup_rig`. X and Y stay, so the teeth show as a
  pointed row in the mouth opening, but they now sit behind the lip tentacles
  and mustache instead of poking out in front of the face. The offset was
  chosen by rendering mouth close-ups from -0.02 to -0.0747 m: 0 is the old
  in-front position and the autosave's -0.0747 hides the teeth fully. A full
  rebuild (`python3 shots/cthulhu_build.py --render`, Dec 27 21:42; 0
  self-intersections, all seven docs `check ok`) rewrote `cthulhu.simp`, the
  five `cthulhu-<clip>.simp`, `cthulhu-animations.simp`, the stills sheet
  `cthulhu.png`, the contact sheets `cthulhu-<clip>.png`, the clips
  `cthulhu-<clip>.mp4`, `cthulhu_atlas.png` (unchanged bytes) and
  `cthulhu_sculpt.json` (unchanged bytes). Compared with the previous docs
  only `positions` differs: the 286 teeth vertices, dz -0.045, rounded to 5
  decimals; `vector.json` and `preview.png` stay byte-identical. The
  leftover `cthulhu-animations.simp.autosave` (-0.0747 on 9 teeth) is
  superseded and untouched.
- Held trident clearance fix (2026-12-29): all five clips had frames where
  the trident crossed character geometry, including the laugh clip's tines
  through the hat and head. `pose_laugh` now holds the trident upright on
  the right side with reduced right-arm bounce and a recovery shaft-slide
  lift so the butt stays above the floor (min butt 0.012 m); `pose_faint`
  reduces the right-arm flinch and adds trident world rotation for shock/flat
  before the drop; `pose_jump` adds right-arm `arm_out`, `arm_air` and
  `arm_yaw` tracks plus an early outward trident `rz` track, preserving the
  ground impact frames; `pose_swing` reduces the right upper-arm coil, keeps
  it raised through the f34 whip and adds early/late outward trident `rz`
  tracks. Rebuilt (`python3 shots/cthulhu_build.py --render`, Dec 29): 0
  self-intersections, all 7 docs `check ok`, new `.simp`/`.mp4`/`.png`
  outputs; the contact sheets were viewed and the laugh trident stays clear
  of the hat and head. Minimum trident gaps: idle 0.0128, laugh 0.0509,
  jump 0.0622, swing 0.0337, faint 0.0218 m (laugh body min-y -0.0071 m,
  coat tails).
- AppImage: `./packaging/build-appimage.sh` rebuilt
  `dist/SIMP-0.1.0-x86_64.AppImage` (8,903,160 bytes, Dec 28 01:29, sha256
  `b204d924…e846532`) and its `.sha256` after the full release workspace test
  suite passed (903 passed, 2 ignored, 0 failed). The extracted AppImage
  passed checksum, `--version` (`simp 0.1.0`) and `check` on
  `cthulhu-animations.simp`. The GUI and `simp mcp` checks were not rerun for
  this build.
- AppImage rebuild (2026-12-28 10:26): `./packaging/build-appimage.sh`
  rebuilt `dist/SIMP-0.1.0-x86_64.AppImage` from the current tree with the
  paint-only refresh skip (8,899,064 bytes, sha256
  `edd236b400c87c203c36816352162d09ab417832b176eee6c41db3f0954c0de1`), its
  `.sha256` and `dist/README.md`. `sha256sum -c` OK; with
  `APPIMAGE_EXTRACT_AND_RUN=1`, `--version` printed `simp 0.1.0` and `check
  shots/cthulhu-animations.simp` printed `check ok` (30,216 tris, 47 bones,
  0 rig problems, 0 paint problems). The GUI and MCP were not rerun.
- OpenGL layer-array fix (2026-12-28 16:51): `PixelLayersGpu.layers`
  allocates `PAINT_GPU_SLOTS = 19` slices (18 slots used) so wgpu-hal GLES
  does not treat the square 18-slice layer array as a cube-map array (see
  DIARY). `headless_device()` honors `WGPU_BACKEND`; test
  `pixel_layer_array_uploads_and_composites_on_gl` checks layer readback and
  the GPU composite. `cargo test --release -p simp-render` passed under
  `WGPU_BACKEND=gl` (30 passed, 2 ignored) and `vulkan`; fmt and
  `clippy -p simp-render --no-deps` passed. Rebuilt
  `dist/SIMP-0.1.0-x86_64.AppImage` (8,899,064 bytes, sha256
  `3160471fe8d7365bad4b3bcb7a4dc7b322632aa47472b11c57fdfb7e4f5693ba`):
  checksum OK, `--version` `simp 0.1.0`, `check shots/cthulhu-animations.simp`
  `check ok`; Xvfb GL `--demo-paint --frames 43 --ui-shot --shot` exit 0
  (`wgpu Gl`, `status: paint stroke done`) with the orange stroke on the cube
  in both shots, and the Vulkan demo passed too. Plugin
  `sync-plugin.sh --check` and `plugin_package` (3) passed; plugin README
  notes the current `simp` build requirement (the runtime fix is in the
  AppImage).
- Generator paint patterns (2026-12-31): `mesh.generate` and the Generator
  panel offer `checker` (`checks`), `scales` (`shingles`), `waves` (`wave`)
  and `chevrons` (`chevron`) beside solid, stripes and spots, on fitting
  recipes only. Pixel and Vector both evaluate one 3D `PatternFrame`
  (checker 3x3x3 cells, a dense 8x8x8 lattice of overlapping 32-sided scale
  discs with three colours, triangle-wave bands split into slabs, chevrons
  folded over a straight seam). `paint/generator.rs` tests all six patterned
  cases across every covered texel and asserts the pattern palette: pure
  palette texels must match exactly, and partial-chart border texels stay
  within a 16-level channel bound for band patterns or 64 for 32-sided round
  spots and scales, with a mean difference of at most 1.0. Pattern dropdown
  hints name each pattern's colours.
  `docs/ai` regenerated and plugin references synced; fmt, clippy, rustdoc,
  workspace tests with `--test-threads=1` (911 passed, 0 failed, 2 ignored),
  `sync-plugin.sh --check` and `plugin_package` (3) passed.
- Generator paint tool schema (2027-01-01): `mesh.generate` `paint` is typed
  `bool or object` with `properties` for `mode` (`pixel` or `vector`),
  `colors` (map of the kind's three recipe colour keys to `#rrggbb`, with a
  description and `additionalProperties` colour pattern) and `pattern`
  (`enum` from `GeneratorPattern::ALL`: solid, stripes, spots, checker,
  scales, waves, chevrons; aliases in the description). Added docs test
  `generator_paint_schema_accepts_bool_or_object_with_pattern_and_colour_details`.
  `docs/ai` and plugin references regenerated; fmt, clippy, rustdoc, workspace
  tests with `--test-threads=1` (913 passed, 0 failed, 2 ignored),
  `sync-plugin.sh --check` and `plugin_package` (3) passed.
- Blurbie surface-curve test (2027-01-01): Borrowed Scrub's `blurbie.simp` as `shots/blurbie.simp`; `simp check` passed (4144 verts, 8264 faces, 0 rig/paint problems). `shots/blurbie-vein.simp` is the working copy with four GUI-drawn Bezier surface curves (ids 1..4, faces 3503, 3375, 3500 and 3372 around forehead vertex 1751) and a close camera key. In the GUI, Draw > Bezier created curves, Select picked them, Delete removed one after setting X11 input focus and Undo restored it, save/reload kept all four curves, and Animate playback showed them following the posed forehead. Tuning found: dense small faces plus the 10 px snap made clicks land on edges or coplanar neighbor faces and return `the curve must stay on one face`; curves have no color, width, visibility keys or animation, so the mark stays static; each curve is limited to one face; the rail Delete button deletes mesh selection, not curves. Added `CurveOverlay`/`draw_curve_overlay` in `crates/simp-render/src/shot.rs` and Animate-mode curve drawing on the posed mesh in `crates/simp-app/src/main.rs`; shared `draw_shot_surface_curves` draws red 4 px curves on both stills and animation frames from the posed rendered mesh and skips them when a tessellation preview (`tessellation_level > 0`) changes the face count (documented caveat). App curves stay cyan. Rendered 144 frames at 24 fps for 6 s and trimmed blast frames 91..138 to `shots/blurbie-vein-blast.mp4` (1280x800 H.264, 48 frames, 2 s). Docs regenerated, plugins synced; fmt, clippy, rustdoc, workspace tests serial (939 passed, 0 failed, 2 ignored) and `plugin_package` (3) passed.
- Blurbie vein tuning (2027-01-01): Replaced the four small forehead curve strokes in `shots/blurbie-vein.simp` with a larger 3-stroke anger mark made of 43 face-local Bezier curves on 43 forehead faces, following the supplied reference (two upper hooks and one lower arch). Changed the shot camera key to target `[0.05, 1.02, 0.16]`, distance 0.92 m, yaw 0.58 rad and pitch 0.52 rad for a closer, more frontal forehead view that stays clear of the horn and brows through the blast. Raised `CURVE_SHOT_WIDTH` from 4 px to 10 px so shot curves read as bold marks, and updated the manual prose to match. Rerendered `shots/blurbie-vein-blast.mp4` (1280x800 H.264, 24 fps, 48 frames, 2.000 s) from blast frames 91..138.
- Surface curve style keys and Blurbie pop-in (2027-01-01): Added a document-wide `SurfaceCurveTrack` in `simp-core` with keys for `visible`, `opacity`, `color` and pixel `width`; width, opacity and colour interpolate linearly while visibility holds stepwise, default style stays visible opaque red `#ff3746` at 10 px, and keys save in optional `surface_curve_animation`. Added `surface.curve.set_key`, `surface.curve.remove_key` and `surface.curve.clear_keys`, wired undo/history, bake/last-curve clearing, Animate-mode preview sampling, `CurveOverlay` opacity and time-sampled shot rendering. Animated `shots/blurbie-vein.simp` so the 43-curve anger mark is hidden before 4.0 s, pops bright and wider (14 px) at the blast impact, settles to 10 px by 4.125 s, holds, then fades to transparent from 4.75 s to 5.75 s and hides by 5.791667 s. Rerendered the blast clip from frames 91..138 and inspected frames across pop-in, hold and fade. Hardened after review: `simp check` validates `surface_curve_animation`, saved key times closer than 0.0001 s are refused instead of silently replaced, duplicate handler validation was removed, and a headless Animate-mode test checks hidden and sampled visible style strokes.
- Surface curve key shelf controls (2027-01-01): While surface curves exist, the Animate shelf shows a `curve` row with `Curve visible`, `Curve opacity`, `Curve width`, `Curve colour`, `Set Curve Key`, `Remove Curve Key`, `Clear Curve Keys` and a `curve: N keys` label. The app stores a `CurveKeyDraft` synced to `surface_curve_style_at(animation_time)` when the playhead or track changes, previews manual edits in the Animate viewport, pauses playback when a field is clicked or changed, sends all four fields on Set through `surface.curve.set_key`, enables Remove within 0.05 s of a key, enables Clear with any keys, and adds curve key commands to the timeline/preview resync list. Docs, generated references, plugins and `DIARY.md` were updated. Headless test `animate_shelf_sets_removes_and_clears_surface_curve_style_keys` covers the shelf hit labels, draft edits, playback pause, live draft preview, keying at two times, scrubbing resync, Remove, Clear and default draft reset. Full workspace serial tests passed (945 passed, 0 failed, 2 ignored).
- Surface curve timeline key dots (2027-01-01): `TimelineTrack::Curve` adds a violet third key lane below bone and hair keys on the Animate timeline; surface curve style keys draw as dots, hover names `key curve: T s`, clicking jumps to the key time and drags retime with snapping through the new `surface.curve.move_key` command (`from`/`to`, one undo step; undo/redo and history comparison include the curve track). `SurfaceCurveTrack::move_key` moves the nearest key within 0.05 s, preserves its style and replaces a key within 0.0001 s at the target. Timeline height grew to 64 px desktop / 80 px compact; Escape cancels a live curve drag and restores the track. Docs, generated references, skill (92 commands), plugins, MAP and `DIARY.md` were updated. Headless test `animate_timeline_shows_clicks_and_retimes_surface_curve_keys` covers dots at both key times, hover label, click jump, snapped drag, style preservation, one undo step, undo restore and Escape cancel; core/tools tests cover `move_key` and its command errors.
- Animate shelf curve key readout (2027-01-01): Added a compact fixed-height `Curve key readout` label under the curve style controls when surface curves exist. It shows the hovered timeline curve key's time and current style (`visible`/`hidden`, opacity, width and `#rrggbb` colour), else the selected curve key's values persisted after the pointer leaves, else `curve key: hover or select a key`. Timeline clicks select a curve key, blank clicks/markers/other key tracks clear it, dragging updates the selected time, Set Curve Key selects the new key, history sync and document resets clear stale selection, and marks/keys are matched within 0.0001 s. Updated the timeline hint, MAP and this diary. Tests `animate_shelf_reads_selected_and_hovered_surface_curve_key_styles`, `curve_key_readout_fits_compact_shelves` and `curve_key_selection_clears_when_curves_are_removed_or_baked` cover hover, selected persistence, hover precedence, live draft values at the playhead, key replacement, blank-click clearing, drag/cancel/undo/remove/clear/bake selection cleanup, and fit including the longest `600.00 s` / `1024.0 px` / `#ffffff` values at 720×480 and 390×844. Audit follow-up added `prune_curve_key_selection` after every successful command so `surface.curve.remove`/`bake` clear stale selection, a full-value tooltip on the truncated label, and the shared `SURFACE_CURVE_KEY_TIME_EPSILON` core constant. Xvfb visual check at 1280×800 confirmed the hovering readout line sits in the Animate shelf without clipping. Full checks passed: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (976 passed, 0 failed, 2 ignored), `simp check shots/blurbie-vein.simp`, `simp docs --out docs/ai`, `sync-plugin.sh --check` and `plugin_package` (3).
- Floor grid fade (2027-01-01): The floor grid lines were straight; the distortion came from `fs_line` fading by radial `length(world_pos.xz)` from 6 to 12 m while the grid is a 10 m square. That removed corners early and cut edge lines while still 26% opaque, so zooming out made the floor look like a distorted oval or bowl. The grid now fades by square edge distance `max(abs(world_pos.x), abs(world_pos.z))` from 8 to 10 m, with `GRID_FADE_START`/`GRID_HALF` passed in `globals.params.z/w`. Added headless viewport test `grid_fade_follows_square_edge_not_circle` checking that grid intersections at a square corner and edge midpoint fade together and that the 10 m edge line is transparent; confirmed default, zoomed-out and below-floor Xvfb/GL views show straight square fading edges. Audit follow-up updated the Rust `Globals.params` comment and tightened the test with the square-corner symmetry and boundary transparency checks. Later AppImage review found Lavapipe/Vulkan mis-rasterized grid lines crossing the frustum; `Viewport::render` now CPU-clips grid segments to the full clip-space frustum per frame (`clip_grid_line`), with tests `clipped_grid_lines_stay_inside_frustum` and `grid_is_visible_across_the_floor_with_default_camera`, and Vulkan/GL/Ubuntu screenshots show the complete grid. Full checks passed: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (979 passed, 0 failed, 2 ignored), `simp check shots/blurbie-vein.simp`, `simp docs --out docs/ai`, `sync-plugin.sh --check` and `plugin_package` (3).
- Per-curve surface curve colour and width (2027-01-01): Added `color` (default `#ff3746`) and `width` (default 4 px, validated 0..=1024 px) to `SurfaceCurve`; `surface.curve.add` accepts optional `color`/`width`, and `surface.curve.set_style` changes one curve by id with undo. `.simp` stores both fields with old-file defaults and `simp check` validates them. With no `surface_curve_animation` keys, `simp shot` and the Animate viewport draw each curve in its own colour and width; non-empty style keys still override every curve. With no keys, the Animate shelf draft starts from the selected/first curve's own style. Updated `shots/blurbie-vein.simp` so its 43 vein curves carry `#ff3746` at 10 px while keeping its keys. Updated docs, skill (90 commands), generated references, plugins and `DIARY.md`. Full checks passed: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (949 passed, 0 failed, 2 ignored), `simp check shots/blurbie-vein.simp`, docs regeneration, `sync-plugin.sh --check` and `plugin_package` (3).
