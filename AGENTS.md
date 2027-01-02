# AGENTS.md — instructions for agents working on SIMP

Read `PLAN.md` for the design and `BACKLOG.md` before adding scope. This file is
the short working guide for agents that build, test or drive the app.

## Agent memory files

- `MAP.md` is the compact cache of key files, commands and verified datapoints.
  Read it before searching the tree. Whenever you create a new file, or move,
  rename or change the role of a key file or command, update `MAP.md` in the
  same change. Do not re-read the whole tree when `MAP.md` already answers the
  question.
- `DIARY.md` is the short running log of steps and what was checked. Append a
  brief entry after each meaningful task. Keep entries factual and short.

## Project map

`MAP.md` lists the crates, key files, commands and datapoints. Start there
instead of reading the whole tree.

- `simp-core`: mesh, edit ops, selection, procedural generator, cloth, hair,
  rig core (skeleton, skin weights), validation, check, imposter card bake,
  undo, I/O (`.simp`, GLB export/import, OBJ + MTL).
- `simp-render`: `OrbitCamera`, the wgpu viewport and headless shot rendering
  (`shot.rs`).
- `simp-tools`: `COMMANDS` registry, `Document`, and generated command docs
  (`docs.rs`); source of truth for commands.
- `simp-app`: `simp` binary (egui shell, tools, picking, dialogs, CLI `cmd`/`run`/
  `check`/`shot`/`docs`, tests). Shell UI is split into `shell_ui.rs`
  (bars, selection buttons, branch panel), `shelf_ui.rs`, `rail_ui.rs` and
  `panel_ui.rs` (right panel sections).
- `simp-mcp`: MCP dispatch layer wrapping `simp_tools::COMMANDS`; never copy the
  command list. MCP is deprecated but still supported; the preferred SIMP
  agent plugin is the portable package in `plugins/simp/` (skill, bundled AI
  docs, `simp mcp`).
- `plugins/simp`: portable Agent Plugins 1.0 package (skill, bundled AI docs,
  `mcp.json`, Claude Code manifest and `.mcp.json`); Codex, Cursor and Grok
  Build read the portable root manifest. Root marketplace manifests point at
  it. `packaging/sync-plugin.sh` syncs the skill and docs. Keep `mcp.json`
  `command` as the bare name `simp`: Agent Plugins 1.0 allows only a bare
  executable name or a `./` path inside the plugin root. Claude Code rejects a
  symlinked skills-directory plugin's `.mcp.json`; install by copying the
  folder, with `--plugin-dir`, or from the SIMP marketplace.

## Build and checks

Use `PATH="$HOME/.cargo/bin:$PATH"`. Run these after a code change:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --offline -- -D warnings
cargo test --workspace --offline
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --offline
```

CI runs the same checks in `.github/workflows/checks.yml` on pushes and pull
requests to `main`, with Rust 1.100.1, `--locked` instead of `--offline`, and
Mesa lavapipe (`mesa-vulkan-drivers`) so the GPU tests run headless.

Build or run with `cargo build -p simp-app --offline` and `./target/debug/simp`.
Check a saved document with `./target/debug/simp check file.simp --json`.
Render a saved document headlessly with `./target/debug/simp shot file.simp
--view iso --out shot.png`.

Build the x86_64 AppImage with `./packaging/build-appimage.sh`; it writes
`dist/SIMP-0.1.1-x86_64.AppImage`, its `.sha256` checksum and `dist/README.md`
(copied from `packaging/README.md`). The first run downloads appimagetool,
linuxdeploy and the AppImage runtime into `target/appimage-tools`. The AppImage
uses `packaging/simp.desktop` and `packaging/simp-{128,256,512}.png` and keeps
X11, Wayland, xkbcommon and GPU drivers on the host. Test it with
`./dist/SIMP-0.1.1-x86_64.AppImage --version`, a GUI run under Xvfb or headless
KWin (`kwin_wayland --virtual`), a `simp mcp` JSON-RPC session (see
`packaging/README.md`) and `sha256sum -c`; use `APPIMAGE_EXTRACT_AND_RUN=1` when
FUSE is not available. The GUI and MCP session were also verified in an Ubuntu
22.04 rootfs (glibc 2.35) with Xvfb and Mesa lavapipe; repeat that check with
`./packaging/check-ubuntu2204.sh` (the v0.1.1 release build passed it too). The
script uses
`APPIMAGE_EXTRACT_AND_RUN=1` because `bwrap` blocks FUSE mounts, so direct FUSE
launch on Ubuntu 22.04 outside a sandbox is not covered.

Build the x86_64 Windows EXE from x86_64 Linux with
`./packaging/build-windows.sh` (`cargo-xwin` 0.25.0, Rust target
`x86_64-pc-windows-msvc`, LLVM `clang`/`lld-link`/`llvm-lib`/`llvm-rc`; the
script checks the tools first, installs the target and `cargo-xwin` if
missing, wraps `clang` as `clang-cl` when needed, and links the static MSVC
CRT with `-C target-feature=+crt-static` so the EXE needs no VC++
Redistributable DLLs). It writes `dist/SIMP-0.1.1-windows-x86_64.exe`, its
`.sha256` and `dist/README-windows.md`. Wine test recipe (2027-01-02): use the
Lutris Wine-GE runner
(`~/.local/share/lutris/runners/wine/wine-ge-8-26-x86_64/bin/wine64`) with a
private `WINEPREFIX` under `/tmp` and `WINEDLLOVERRIDES=mscoree,mshtml=`;
Wine's Vulkan driver needs an X display, so start a private
`Xvfb :97 -screen 0 1280x800x24` and set `DISPLAY=:97`,
`VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json`, `VK_DRIVER_FILES`
and `WINEDEBUG=-all`. On Windows `main.rs::running_under_wine` finds
`wine_get_version` in `ntdll.dll` and sets `WGPU_BACKEND=vulkan` for GUI
startup when the variable is unset, because Wine's DX12 path gives a lost
device; `WGPU_BACKEND=vulkan` can also be set explicitly. `simp.exe shot ...`
renders with `wgpu Vulkan`; the GUI runs with `--frames 8 --shot file.png
--ui-shot file.png`.

Painted GLB export check (standalone, not in the workspace checks):
`tools/bevy_glb_check/run.sh` builds the 1 m painted cube fixture, exports it
with `io.export`, renders it offscreen in headless Bevy 0.20.1 and runs 33
checks (exact fixture counts, metre size, textures and all-face pixels, UVs,
tangents, face colours, bump direction). It has its own `[workspace]` table
and caches in `target/bevy-glb-check` (about 6 GB, first build several
minutes). Run it after changes to painted GLB export. `--glb <path>` checks an
existing export of the same fixture; `--png <path>` keeps the render.
After changing `COMMANDS` or `crates/simp-tools/src/docs.rs`, regenerate
`docs/ai/TOOLS.json` and `docs/ai/MANUAL.md` with
`./target/debug/simp docs --out docs/ai`; inventory tests fail on drift.
See `MAP.md` for the latest verified test count and state.

## Vector paint status

- Shapes-only Vector paint core (`simp-core/src/paint/vector.rs`), `.simp`
  save/load, 64..=8192 Vector bakes, commands (`paint.mode`,
  `paint.shape.add`/`update`/`remove`/`pick`, `io.export_vector_uvs`), the
  Vector UVs folder export (`simp-core/src/vector_export.rs`), the Export
  dialog Vector paint choice (`Baked UVs` / `Keep Poly Shapes`), the first-open
  Pixel/Vector chooser and live GUI Vector tools/UV preview are built. Pixel
  and Vector are exclusive modes; both use 6 channels × 3 layers. Vector UVs
  export needs unwrapped Vector paint and follows the shared preflight.
  Validation, gradient/blend/coverage/bleed pixel tests, a headless egui test
  for the disabled hint, folder picker and shared loss warning, the Export
  dialog Baked UVs / Keep Poly Shapes headless test, the Export dialog compact
  fit test at 720×480 and 390×844 (including non-overlapping action buttons
  and short-window scroll fallback, plus a live Xvfb check at 1280×800, 720×480
  and 390×844), nine headless
  egui tests for the chooser, Vector tools, shelf controls, shortcuts, live
  drag previews, UV preview, island-only Brush/Select drags and odd polygon
  edge placement, and a `paint_ui` channel-hash unit test cover that path.
  Vector compositing resolves the topmost overlap per 4×4 subsample for layers
  that hold only opacity-0 or opaque solid shapes; other layers composite shape
  by shape. Shape coverage is normalised to the 4×4 subsamples inside the UV
  chart, so a chart-edge texel whose in-chart samples are covered keeps full
  alpha and its solid colour with no channel-default seam.
  `paint::tests::adjacent_opaque_vector_shapes_share_coverage_without_seams`,
  `paint::tests::vector_chart_edge_texels_keep_full_colour_and_alpha` (off-center
  chart, opaque and translucent layers, composite and preview) and
  `paint::generator::tests::vector_patterns_keep_solid_colour_across_face_edges`
  cover shared face edges and UV chart edges.
- Generator paint: every one of the 77 kinds has a recipe with three labelled
  colours (recommended defaults) and patterns that fit it. `mesh.generate`
  accepts optional `paint_mode` plus `paint` (`true`, `false` or an object
  with `mode`, `colors` and `pattern`). Enabled paint needs a mode unless the
  document has one; bad names, colour keys, colours, unsupported patterns,
  conflicting modes and content mode locks fail before generating. Omitted
  colours and pattern use the recipe defaults. Paint applies only to the new
  faces. Solid paints each face region flat. Patterned recipes (stripes,
  spots, checker, scales, waves and chevrons) keep the recipe colours and
  paint smooth shapes across faces: Pixel resolves the same 4×4 in-chart
  subpixel grid as Vector, each subsample on the face triangle that owns it,
  including partial-chart border texels; Vector adds editable clipped stripe,
  wave and chevron bands, checker cells and 32-sided round-spot and scale
  polygons over opaque base polygons (all 77 high-poly kinds stay within the
  Vector shape limits). Empty documents unwrap at
  1024 px and paint in one undo step; append keeps old paint and packs new
  faces, and patterns use the generated shape's own coordinates so placement
  does not shift them. The Generator panel has a Paint
  colors checkbox, Pixel/Vector choice, three labelled colour pickers that
  reset to the new kind's defaults, and a pattern dropdown. Auto random seed
  and Paint colors share a row; the three labelled colour wells share one row
  of columns (label above swatch) and Generator rows use 2 px spacing so the
  paint controls fit at 720x480. On the 390x844 portrait compact sheet, Paint
  colors opens the same `panel_sheet` taller (`compact_right_sheet_height`,
  43% height, in every mode) so the controls and Generate stay in view without
  scrolling; toggling Paint colors removes the remembered `panel_sheet` and
  `paint_uv_sheet` sizes so the defaults apply. In Paint mode the UV Editor
  sheet starts shorter (17% height) so the viewport and UV Editor header stay
  visible. Colour wells fill their column, so the click and hover box matches
  the painted swatch. Covered by core recipe tests, `vector_uvs` command tests,
  a headless egui paint test, `paint::generator` smooth-pattern, parity,
  shared-edge continuity, solid and all-kind Vector shape-limit tests, a
  `vector_uvs` pattern-append preservation/placement test, and
  `generator_paint_controls_fit_at_720_and_compact_sheet` (all controls fit at
  both sizes, toggling Paint colors off/on in Model and Paint modes works,
  the 390x844 viewport and UV Editor header stay visible, and all 77 kinds'
  colour labels and wells stay in their columns at both sizes);
  `generator_paint_mode` holds the missing-mode and content-lock rule.
- Vector paint skips the Pixel layer array: `PaintGpu` holds the layer texture
  (18 slots, 19 slices allocated so wgpu-hal GLES keeps it a 2D array),
  composite bind group and dab bindings in `Option<PixelLayersGpu>`, allocated
  only when `paint.mode() != PaintMode::Vector` (76 MiB saved at 1024 px;
  `update_paint_composite` and `paint_dabs` return false for Vector).
  A default-off prototype behind `Viewport::set_vector_base_shader(device,
  bool)` (pipelines created on first enable) evaluates Vector Base on the GPU
  from RGBA32Float shape/point data textures, fill records and gradient stops,
  per-tile shape lists (16 px tiles, max 64 shapes per tile combined across
  all Base layers) and chart sample masks, then runs 4 padding-bleed passes.
  Solid, linear and radial fills are supported; gradient layers are not
  opaque. Over-cap tiles, non-Vector paint, malformed stops and texture limits
  fall back to the CPU composite. Data textures (~1.2 MiB) are rebuilt on each
  shader Base sync. Tests: `vector_paint_skips_pixel_layer_array`,
  `vector_base_shader_matches_cpu_composite`,
  `vector_base_shader_handles_gradient_fills`,
  `vector_base_shader_falls_back_for_unsupported_paint`,
  `vector_base_shader_edit_undo_redo_restores_base` (shader edits, undo and
  redo match CPU and restore the exact earlier Base images) and the ignored
  `vector_base_shader_cthulhu_comparison` and
  `vector_base_shader_gradient_comparison` (gradient-heavy artificial test).
  The app can turn the shader on for live GUI checks: Settings → Vector paint →
  `Use the GPU Base shader (prototype)` (`Settings.vector_base_shader`, saved in
  `settings.json`, default off) or the `--vector-base-shader` launch flag.
  `App::start_with` applies it before the first `set_paint`; `App::apply_settings`
  calls `sync_vector_base_shader` (`paint_ui.rs`), which cancels a live edit,
  calls `Viewport::set_vector_base_shader` and re-uploads the shown paint. App
  tests: `the_vector_base_shader_setting_toggles_and_is_remembered`,
  `the_vector_base_shader_flag_turns_the_setting_on_for_launch`,
  `vector_edits_and_undo_stay_correct_with_the_shader_setting_on` (interaction
  tests, no GPU), `vector_base_shader_toggle_switches_the_gpu_viewport_live`
  (headless wgpu `App`: mid-session toggle, edits/undo/redo with the shader on,
  toggle off, failed-save rollback) and
  `crates/simp-app/tests/vector_base_shader.rs`
  `vector_base_shader_edits_and_undo_render_like_the_default_path` (real wgpu:
  command-registry add/update/remove, undo and redo render like the CPU path,
  undo restores the exact earlier images, and every step checks
  `Viewport::vector_base_shader_used()` so a silent CPU fallback fails the
  test). The WGSL shader uses portable `bit_count` and `trailing_zeros`
  helpers instead of `countOneBits`/`countTrailingZeros`: WebGL 2 compiles
  GLSL ES 3.00, which lacks `bitCount`/`findLSB`, so the old builtins made
  `VectorBaseShader::new` panic on pipeline creation in browsers and the saved
  `vector_base_shader` setting then halted every reload. Renderer test
  `shader_translates_to_glsl_es_300_without_bit_builtins` translates the
  shader with naga and checks the GLSL ES 3.00 output; browser smoke
  `check_vector_paint_render` toggles the GPU Base shader on with Vector
  paint, reloads/reopens with the setting saved, and toggles it off.
- Live desktop Xvfb check (1280x800, GL, 2026-12-26): generator stripes and
  spots in Pixel and Vector modes and shape append were checked, along with
  the UV Editor preview and a Vector brush commit. Vector stripes showed
  dotted seams on shared face and UV chart edges; the compositing fix removed
  them in Vector spots and appended stripes. Pixel spots, appended Pixel
  stripes, UV Editor previews and the Vector brush commit still render
  correctly; all live Vector drag previews were verified in the earlier
  2026-12-25 check.
- Live desktop Xvfb check (1280x800, GL, 2026-12-25): verified the first-open
  chooser (Escape and backdrop cancel keep mode Unset), Auto unwrap, Shape,
  Brush, Gradient, Select, Erase and Pick on the model and UV Editor, live
  previews in both views, Escape restore, channel/layer switches and undo. It
  found and fixed a stale yellow UV selection outline during live Select moves
  and after layer switches (selection now clears when the layer changes).
- Deferred: full compact/browser Vector visual checks, tiled 4k/8k bakes, and
  RX 550 perf/Bevy level checks.

## Hard rules

- No new dependencies unless needed; no `sudo`; never touch the user's desktop
  (`DISPLAY=:1`, `WAYLAND_DISPLAY=wayland-0`).
- All geometry changes go through `simp_core` ops, `Document::edit` and
  `validate::check`. A refused command must leave the mesh unchanged and add no
  history.
- The command registry is the spine (`PLAN.md` §7): GUI, command bar, CLI and
  MCP call the same commands. The SIMP agent plugin in `plugins/simp/` uses the
  same commands through `simp mcp`. Do not add a GUI-only geometry path.
- Topology rule (`PLAN.md` §6.4): keep faces planar, keep each object manifold
  and closed, prefer quads. Check boundary edges, non-manifold edges, n-gons and
  `valid` before you call a model done.
- Fixes need a focused test beside the code. Keep fmt, clippy, tests and docs
  green.
- Exports share `simp_core::export_loss::preflight`: `io.export` and
  `io.export_impostor` run through `finish_export`, which stores the loss
  report and refuses without `confirm_loss: true` before `write` runs, then
  stores the receipt after success. Do not add a separate GUI/CLI loss list;
  use `export_loss_report`, `run_with_report`, `run_script_with_reports` and
  `simp cmd --json` / `simp run --json`. The OBJ writer returns the files it
  wrote so receipts cannot drift. `io.export_vector_uvs` shares the same gate,
  and the preflight Vector rows are active for unwrapped Vector paint. In
  `simp cmd`, a literal `--json` value after
  a non-boolean `--name` stays a value; a bare bool flag before `--json` keeps
  the JSON flag (`docs::param_is_bool`).
- Do not run CPU-heavy builds or tests during a timed GUI recording; they can
  change pointer event timing.
- Keep scratch files and recordings in `/tmp` unless the user asks for them in
  the repo.

## Rig core

- `crates/simp-core/src/rig/` holds the Animate foundation: `Bone` (name,
  parent, rest head/tail), `Skeleton` (one tree, one root, max 256 bones,
  `rest_world`/`rest_local`/`inverse_bind_matrices`), `Influence`,
  `SkinWeights` (up to 4 normalized influences per vertex, empty at `new`),
  and `Rig` (skeleton and weights kept at the same bone count). `MAIN_BONES`
  and the `HIPS` ... `FOOT_R` constants define the 17 main bone names.
- Bone rest frames use +Y along head-to-tail. `rest_world` is the joint bind
  transform; `rest_local` is `inverse(parent rest_world) * rest_world` (a root
  uses `rest_world`); inverse bind matrices are `rest_world.inverse()`.
- `SkinWeights::set_weights` ignores zero entries, rejects over 4 entries,
  duplicates, negative/non-finite weights and out-of-range bones, normalizes
  positive weights to sum 1 and sorts descending by weight then bone.
  `set_bone_weight` paints one bone 0..=1: other influences share `1 - weight`,
  weight 1 drops others, weight 0 drops the bone, a positive weight with no
  other influence becomes 1, and adding a fifth partial influence is refused.
  Normalization divides by the sum directly so tiny subnormal weights do not
  overflow. `weights(vertex)` and `weight_for(vertex, bone)` panic on an
  out-of-range vertex like slice indexing; setters return errors instead.
  `validate` fails on no weight, a sum off by more than
  `WEIGHT_SUM_TOLERANCE` (1e-4), bad bones, duplicates and non-finite or
  negative weights. Bone rest checks reject endpoints whose difference or
  length is not finite, such as `3e38` and `-3e38`.
- Procedural bone motion lives in `crates/simp-core/src/rig/procedural.rs`:
  `ProceduralAnimation::{Round,Shuffle,Wiggle}` each sample model-space
  `BoneMotion { bone, translation, rotation }` for a selected bone list.
  `duration` is one cycle in seconds at speed 1, `speed` is a positive rate
  multiplier (effective period `duration / speed`), and phase values are turns.
  `RoundPath` is a closed Catmull-Rom loop with `size` diameter, normalized
  `direction` forward axis and `tilt` radians around it; `set_point` edits one
  curvature point, `set_curvature_points` (3..=64) resamples keeping point 0,
  `reset_points` restores the circle, `set_size` scales existing points around
  their centroid, `set_direction` turns them on the shortest arc (continuous
  near model Y), and `set_tilt` rotates them around `direction`. `RoundPhase` has `alternate_by`
  (default 0.5 turn), `offset`, and per-selection `PhaseRole::{Primary,
  Alternate}` radio roles (missing slots Primary, at most `MAX_BONES`);
  `set_phase_role` fills gaps with Primary. Sampling wraps phase and adds
  `time * speed / duration + phase.shift_for(selection_index)`.
  `ShufflePath` moves bones linearly end to end and back along normalized
  `direction` (start `-direction * length/2`, far end at phase 0.5), with
  `rotation` radians per cycle around `direction` and continuous
  `rotation_at_phase`; `rotation_speed()` includes speed and duration.
  `swirl_points` returns an empty list at rotation 0, otherwise a helix of
  `rotation / TAU` turns around the path at radius `length * 0.08`
  (`SWIRL_RADIUS_RATIO`); draw it in `SWIRL_PINK` (255,105,180,255).
  `swirl_points_at(time, samples)` spins it at `rotation_speed * time` so speed
  and duration change the preview. `Wiggle` gives each selected bone its own XZ
  ellipse (`width` on model X, `length` on model Z, both finite >= 0) with
  phase offset `index / selection_len` turns; `offset_at_phase` is
  `(width/2 * cos, 0, length/2 * sin)`, and `path_for_bone`/`individual_paths`
  return drawable loops. Every setter validates first and keeps old state on
  error (`ProceduralError`).
- Path previews that must match where bones travel use the skeleton-aware
  methods: `model_path_for_bone` returns rest head + sampled offset (per-bone
  phase included), `sample_skeleton` validates the selection and returns
  motions, and `Wiggle::individual_model_paths` returns bone-tagged loops
  anchored at each rest head. Invalid bone indices return `UnknownBone`, and
  duplicate selection bones return `DuplicateBone`. `ProceduralAnimation`
  dispatches these, and `Rig::sample_procedural` / `Rig::procedural_path`
  delegate through the rig's skeleton. Non-finite times act as zero and
  overflowing cycle/angle products safely fall back to finite values.
- Connected bone editing lives in `rig/skeleton.rs`: `JOINT_EPSILON` (1e-4),
  `BoneEditPart::{Head,Tail,Whole}`, `Skeleton::is_connected(parent)`
  (head within epsilon of parent tail) and `Rig::edit_bone_connected`. A
  connected head edit moves the parent tail, attached sibling heads and the
  subtree; a connected tail edit moves connected child heads; a whole-bone edit
  moves the subtree and attached parent joint. Edits work on a clone and
  validate before replacing the rig.
- Auto-bone and binding live in `rig/auto.rs`: `auto_bone(mesh)` picks the body
  axis (Y when upright, else the longest side), places hips/spine/chest/head
  along the body core and adds extremity chains from the nearest body bone
  (arm direction names `upper_arm_l`/`forearm_l` etc.). Extremity chains start
  at their parent bone's tail, so auto-generated rigs are connected.
  `distance_weights` takes
  the four nearest bone segments per vertex weighted by
  `1 / (distance + 1e-4)^power` (power 1..=8, default 4), normalized and
  validated. `Rig::auto_bone` builds and binds in one call;
  `Rig::assign_distance_weights` rebinds an existing skeleton.
- The weight brush lives in `rig/weights.rs`: `WeightDab`, `WeightPaintMode::{
  Paint, Erase }`, `paint_weights(rig, positions, bone, dabs)`. Dabs affect
  vertices inside a model-space sphere with smoothstep falloff × strength. Other
  bones rescale to keep sums at 1; Erase never removes the last bone. Errors use
  `WeightPaintError`.
- Pose deformation lives in `rig/pose.rs`: `Pose` stores per-bone local delta
  rotations (quats or Euler XYZ degrees) and translations. `world_matrices`
  inherit parent pose times rest local times delta; `skin_matrices` are world
  pose × inverse bind; `deform_positions` returns weighted rest positions.
  `Pose::rotate_bone_world` turns a bone around its posed head by a world
  rotation and keeps its local translation; `Pose::translate_bone_world` moves
  the posed bone in world space.
  `Rig::deform`/`Rig::skin_matrices` and `Document::deformed_positions` wrap it;
  `PoseError` reports bad counts, indices, values or non-finite results.
  `Rig::transform_rest` moves rest bones with a whole-object transform. In the
  app, Animate mode shows the posed mesh, posed weight overlay/hit tests and
  skeleton/joints; right-panel X/Y/Z angle fields pose the selected bone live
  and commit one `rig.pose` on release or focus loss.
- `.simp` stores optional `rig` (`RigFile`: bones + per-vertex influence lists),
  `pose` (`PoseFile`) and `animation` (`AnimationFile` keyed bone paths),
  validated on save and load through `DocFile::with_rig` and
  `load_with_paint_and_rig`; unweighted vertices and weight sums not 1
  (tolerance 1e-4) are refused. `DocFile::load_for_check` returns the raw
  saved rig without normalization so `simp check` can report bad data.
  Document history uses the named `DocState` struct including rig, pose and
  animation. Mesh replacement/vertex-count changes reset them; whole-object
  transforms (CLI `mesh.transform`, GUI gizmo drags) move the rest rig with
  `Rig::transform_rest` / `transform_rest_scaled`; edits that keep the vertex
  count (partial transforms, sculpt, push/pull, GUI drags) keep the rig, pose
  and animation, which pose from the edited rest shape.
- Keyframe paths live in `rig/keyframe.rs`: `BoneKeyframe { time, position,
  rotation }` stores a model-space bone head position and a local delta
  rotation; `BonePath` holds sorted keys for one bone; positions interpolate
  linearly and rotations slerp; `Animation::apply` solves local pose
  translations per bone from the model-space positions and applies the keyed
  rotations. Adding, editing or removing bones keeps paths valid (`remove_bone`
  drops that path). Saved `BoneKeyFile.rotation` defaults to the identity
  quaternion for older files. Commands: `rig.add_bone` (name, optional parent,
  head, tail; the first manual bone auto-binds distance weights),
  `rig.edit_bone` (name, head, tail or parent, optional `connected` and `part`
  for joined edits), `rig.remove_bone`, `rig.set_key` (bone, time, optional
  position and Euler XYZ `rotation` degrees; defaults to the current posed head
  and local rotation), `rig.remove_key` (bone, time), `rig.move_key` (bone,
  `from`, `to`, optional `time` default `to`; moves the nearest key within
  0.05 s, keeps its position and rotation, replaces a key within 0.0001 s at
  the target, re-evaluates from rest and records one undo step),
  `rig.clear_path` (bone, optional `time` default 0 s) and `rig.evaluate`
  (time). Key edits and evaluation rebuild the whole pose from rest before
  applying all remaining paths, so clearing or removing a parent key re-solves
  child translations.
- Animation presets live in `rig/presets.rs`: `AnimationPreset::{Idle,Walk,
  Run,Talk,Wave}`, `ALL`, `name`/`label`/`from_name`, `duration()` (Idle 2.0,
  Walk 1.0, Run 0.6, Talk 2.0, Wave 1.2 s), `build(&Skeleton)` and
  `replace(&Skeleton, &mut Animation)`. `PRESET_SAMPLE_COUNT = 8` gives 9 keys
  per keyed bone, with the last key reusing phase 0 for an exact loop. Presets
  key ordinary main-bone paths only: they skip missing main bones, key
  root/hips for the vertical bob, and Wave raises the right arm chain (left
  chain if the right is missing); world-space rotations become local delta
  rotations through the rest frames. `replace` leaves the old animation
  untouched on error (`PresetError`: empty skeleton, skeleton, pose or
  animation). Command `anim.add_preset` (`preset` enum string or label,
  optional 0..=600 s `time` default 0 s) replaces every path, rebuilds the pose
  from rest, evaluates at `time` and records one undo step. The Animate shelf
  first row has a `preset` label and `Preset Idle/Walk/Run/Talk/Wave` buttons
  before Set Key (iterated from `AnimationPreset::ALL`); applying cancels live
  pointer edits, runs `anim.add_preset`, sets the timeline length to the preset
  duration or the requested command time when longer, seeks the playhead and
  reports the keyed bone count. When undo/redo changes the animation, the app
  extends the timeline if the restored keys run past its end, clamps the
  playhead and re-evaluates the restored clip from rest.
- Commands: `rig.auto_bone`, `rig.distance_weights` (optional `power`),
  `rig.weight_paint` (`bone`, optional `center` or `dabs`, `radius`, `strength`,
  `weight`, `mode`), `rig.pose` (`bone`, `rotation` degrees and/or
  `translation` metres), `rig.reset_pose`. The app has `Mode::Animate` (top bar,
  key 6): rail Paint, Erase, Add Bone, Move Bone, Edit Bone and Remove Bone;
  shelf timeline with Play/Pause, time and length fields, ticks, bone key dots
  and green hair key dots you can click or drag to retime and a draggable
  playhead, Set Key/Remove Key/Clear Path, Set Hair Key/Remove Hair Key/
  Clear Hair Keys and a `hair: N keys` count, Auto Bone,
  Distance Weights, bone picker, brush fields and Reset Pose; right-panel Rig
  controls and pose angles; posed skeleton, weight-color face overlay, brush
  ring and visible keyframed bone paths. Weight tools and Move Bone display and
  pick the posed skeleton; Add/Edit/Remove Bone display and pick the rest
  skeleton they edit, so rest handles stay under the pointer when posed. Drag
  strokes commit one `rig.weight_paint` command and undo step on release; Add
  Bone clicks or drags to add and starts on the selected/clicked bone's tail;
  Edit Bone drags the head, tail or whole bone with connected joints and
  children following; Move Bone drags turn the picked bone in the view plane
  around its posed head (Shift-drag translates), pose the skinned mesh and
  commit one `rig.pose` on release without editing the rest skeleton; Remove
  Bone deletes the picked bone. Scrub, playback and Set Key apply keyed
  positions and rotations with a fresh rest pose each time; clicking a
  timeline key dot selects its bone and exact key time (extending the timeline
  if needed); dragging a key dot retimes that key with snapping (`tick_step /
  0.05` = 0.05 s up to 2.5 s, 0.1 s up to 10 s, else `ceil(duration/12)/5`,
  endpoints exact), previews the moved pose, marks the selected bone, enlarges
  its dot with a ring and guide, and shows `moving <bone> key: <time> s` in
  the timeline and status; release commits one `rig.move_key` undo step and
  reports `moved <bone> key to <time> s`; hair key dots use the same drag
  with snapping, preview the sampled hair, and release commits `hair.move_key`
  (`moving hair key` / `moved hair key to <time> s`) with Escape restoring
  the saved hair track; dragging an empty track still
  scrubs; playback loops 0..=timeline length and Space toggles it in Animate.
  The timeline strip is 46 px on desktop and 58 px in the compact shell: time,
  the centered key hover/moving-key label and length use the top row; bone
  keys (pink selected bone, gold other bones) use the upper lane and green
  hair keys use the lower lane (8 px below on desktop, 11 px compact), so
  dense clips with keys at the same times keep both rows visible and
  draggable. Key hits stay tight so empty track scrubs: 5 px horizontal reach
  and a 6 px vertical lane half-height on desktop, 8 px reach and 7 px lane on
  compact. The nearer lane wins a key hit and falls back to the other lane
  only when it has no key in reach; stacked bone keys still prefer the
  selected bone. The playhead line starts below the labels at y+14 with its
  round handle near the bottom; the moving dot draws over the line on its
  track's lane. `Zoom In`, `Zoom Out` and `Fit` buttons after the length field
  change `timeline_zoom` (clamped 1..16x, centred on the playhead, shown as
  `zoom Nx`); `timeline_view_start` scrolls the zoomed view so the playhead
  stays visible and clamps to the clip (both reset when a document opens).
  `TimelineView` maps the visible view, lanes and hit bands for ticks, dots,
  playhead, scrubbing, hits and drags (`paint_timeline` draws the strip); keys
  outside the visible view neither draw nor hit, and long bone names in the
  hover/moving label stay inside the strip. Opening a keyed clip with `--open`
  starts the timeline at `animation_end_time()` (clamped 0.5..600 s), not the
  2 s default, so playback and every key dot cover the full clip. Hints for
  the Animate tab, Play, Animation time, Timeline and the zoom buttons name
  hair keys, the two key rows or timeline zoom.
  Markers are named timeline points saved in the optional top-level `.simp`
  `markers` field (`{"markers":[{"name":"Start","time":0.0}]}`); names are
  trimmed, unique, 1..=64 chars, times 0..=600 s, markers sort by time then
  name, and bad, untrimmed, unsorted, duplicate (including non-adjacent) or
  out-of-range markers are refused on save/load and by `simp check`.
  `marker.set`, `marker.remove` and `marker.clear` are the commands
  (`marker.remove` takes a name, or a time alone to remove the nearest marker
  within 0.05 s; name+time requires that marker within 0.05 s). The Animate
  shelf has a marker row (label `marker`, `Marker name` field, default
  `Start`, Set Marker, Remove Marker, `Prev Marker`/`Next Marker` (hit
  labels `Previous marker`/`Next marker`), `Marker -1f`/`Marker +1f`, Clear
  Markers, `markers: N`); compact controls are 36 px tall. Prev Marker and
  Next Marker jump the playhead to the previous or next distinct marker-time
  group without moving any marker, stop playback and add no undo step; the
  first sorted name in the target group is selected. `marker_jump_target` is
  the single source for both button enablement and `jump_marker`; each button
  is disabled when no group lies that way. `marker_time_group` anchors each
  group on its earliest marker within `MARKER_SAME_TIME_EPSILON`, so chained
  near times spanning more than the epsilon stay reachable and click cycling,
  status counts and navigation agree. Set Marker snaps
  the playhead and marker to the nearest 24 fps animation frame
  (`TIMELINE_FPS = 24`, `timeline_frame_snap`), and `Marker -1f`/`+1f` move
  the selected marker by one frame. A clip that ends between frames snaps to
  the last whole frame, so the reported frame and stored time match. Selected means the marker named in the
  shelf field when it is at the playhead, else the nearest marker within
  0.05 s. Markers draw as cyan flags and vertical lines at the top of the
  timeline (hover `marker <name>: <time> s`; click jumps the playhead, fills
  the marker name field and reports `selected marker <name> at <time> s`;
  the marker at the playhead shows its label when nothing is hovered); drag
  a flag to retime it snapped to frames with one `marker.set` undo step on
  release, same-frame release selects without undo, Escape cancels, and the
  strip shows `moving marker <name>: frame N (t s)`. Markers at one time
  (within 0.1 ms) share one flag; repeated clicks or taps cycle through them
  in name order after the marker selected at the playhead (else the first
  sorted name), and the status reports the position when several share a time
  (`(2 of 3 at this time)`). Hover, dragging, Remove Marker and the frame
  steps use the selected marker (the cycled marker when it is at the playhead,
  else the first sorted name at that time). After Escape cancels a marker or
  key drag, pointer moves are ignored until the button is released so the
  gesture cannot scrub time.
  Marker hits take priority over keys in the top band, with a 7 px desktop /
  12 px compact grab reach. Native autosave calls `Document::file_record()` so recovery
  copies keep markers and hair transform keys. `animation_end_time()`
  includes markers, but `has_animation_keys()` does not, so a marker-only
  file is not a playable clip or `simp shot` animation. App tests
  `animate_markers_set_jump_hover_remove_clear_and_persist`,
  `animate_marker_navigation_jumps_between_marker_times`,
  `animate_marker_navigation_keeps_chained_near_markers_reachable`,
  `animate_colocated_markers_cycle_on_click_and_hover` and
  `animate_markers_compact_touch_adds_and_retimes_to_frames` cover the shelf,
  Prev/Next Marker playhead navigation (disabled ends, co-located time as one
  stop, first sorted name selected, between-marker jumps, no marker move and
  no undo step), hover/click, co-located click/tap cycling (three markers,
  wrap in name order, hover label, status position, dragging the cycled
  marker, near-time grouping, removing it), frame nudge, frame-snapped
  drag with undo/Escape (including a move while still held after Escape),
  remove/clear, compact 390×844 touch-sized controls, add via tap/name
  typing, tap nudge and drag at the wider compact reach, save/load and
  autosave;
  `timeline_frame_snap_keeps_frame_and_time_consistent_inside_the_clip`
  checks snapping at sub-frame clip ends; tools test
  `marker_commands_set_move_remove_clear_persist_and_undo` covers the
  commands.
  Clicking in Erase mode reports "weights erased". `cancel_pointer_edit`
  restores live weight strokes, Edit Bone drags, Move Bone drags (pre-drag
  pose), Add Bone drags, pose previews, timeline key drags and marker drags;
  switching Animate tools uses it too, and Escape cancels any live pointer edit (with
  `key move cancelled` for a timeline key drag), so
  interrupted previews leave no unrecorded rig or pose change (and the pose
  angle fields follow the restored pose) and refresh the mesh. App tests
  cancel a live weight stroke through the `1` mode key and a live pose preview
  through a rail click, using real pointer and key events rather than direct
  helper calls; `animate_rest_edit_while_posed_and_escape_cancels_drags`
  covers posed rest-handle tracking and Escape on Edit/Move/Add Bone drags.
- `simp check` reports rig bones, weighted/unweighted vertices, bad weight
  sums and rig problems, and fails on rig problems (bad skeleton, influence
  lists, unweighted vertices or weight sums not 1). GLB skin/clip export is
  not built yet. It builds on this module.

## UI organization

- `shell_ui.rs`: `top_bar`, `status_bar`, `selection_buttons` and
  `branch_panel_ui`.
- `shelf_ui.rs`: `shelf` dispatches by mode to `model_shelf`, `sculpt_shelf`,
  `hair_shelf` and `animate_shelf`; the Paint shelf is `paint_shelf` in
  `paint_ui.rs`, which uses `pixel_shelf` in Pixel mode and `vector_shelf` in
  Vector mode (channels, colour/value, shape kind, size, aspect/rotation,
  sides, opacity, gradient kind/end, layer, height view, Auto unwrap). Model shelf also hosts the Cloth (`C`) and Hair (`H`) tool
  buttons after a separator; when Cloth or Hair is the active Model tool the
  shelf shows that tool's options (`Make cloth`/`Let fall`; Hair model,
  stiffness, count, length, width, segments, colour, curl, seed, roughness,
  Grow/Clear). Animate shelf shows the timeline, bone tools and keyframe
  buttons.
- `rail_ui.rs`: `rail` dispatches by mode to `model_rail`, `sculpt_rail`,
  `hair_rail` and `animate_rail`; the Paint rail is `paint_rail` in
  `paint_ui.rs` (Pixel) and `vector_rail` in Vector mode (Shape, Brush,
  Gradient, Select, Erase, Pick). The rail is inside a vertical `ScrollArea` so Cloth and Hair
  stay reachable at 720×480; clipped rail hits are skipped.
- `panel_ui.rs`: `RIGHT_PANEL_SECTIONS` lists the right-panel sections in
  display order and `right_panel_section` draws each one. After Generate is
  clicked (`panel_generator_only`) the panel shows only Generator; changing
  mode, pressing N or choosing a tool (rail, shortcut, F swap, Draw shape
  pick or the Draw shortcut swapping shape) restores the full panel.
  The start screen shows the six shelf base shapes (Cube, Plane, Cylinder,
  Cone, Icosphere, Quadsphere) plus `Generate…` and `Import`.
- Compact browser layout: `compact_shell` fires below 600 px width or 460 px
  height, and `narrow_shell` below 600 px width (`main.rs`). Desktop shells at
  720×480 and wider keep the normal layout. In `narrow_shell` the top bar has
  three rows (title, truncated document name and Settings; wrapped mode tabs;
  file and history buttons), the right panel is a bottom sheet (`panel_sheet`)
  and the UV Editor is a bottom sheet (`paint_uv_sheet`), so the viewport
  keeps the rail width. `compact_right_sheet_height` starts `panel_sheet` at
  43% height while Generator Paint colors is on (36% otherwise) and removes the
  remembered sheet sizes on each Paint colors toggle; in Paint mode
  `paint_uv_sheet` starts at 17% height while those paint rows are shown (28%
  otherwise) so the viewport and UV Editor header stay visible. Short landscape keeps one top-bar row and side panels
  (220 px right panel, 180 px UV Editor). Compact shells use 18 px scrollbars
  (`COMPACT_SCROLL_BAR_WIDTH`), 38 px rail and branch rows
  (`rail_button_height`/`rail_button_size`), a 96 px branch panel in narrow
  shells, and a 58 px timeline with 8 px key reach and 7 px key lane. The
  first-run overlay wraps its text and flows the eight start buttons into a
  measured grid. In `narrow_shell` the status bar wraps both the summary row
  and the status text instead of cutting them at the right edge.
  `smoke-web.py` covers both compact touch layouts with real touch input:
  exact 390×844 portrait and 844×390 landscape viewports, timeline scrubbing,
  panel scrollbar dragging to Reset Pose, timeline key dragging, and timeline
  markers (add Start/Stop, drag flag to snapped frame, Marker ±1f, Escape
  cancel, the red on-screen Cancel control by release or second-finger tap,
  and browser pointercancel/touchcancel interruption of a held drag).

## Hover hints and tooltips

- Every button, toggle, checkbox and menu choice has a short hover hint in
  plain words for a new 3D user. Say what it does and what it acts on. Explain
  any 3D term (for example Taubin smoothing, bevel or tessellation) instead of
  repeating the label. Do not use command ids or milestone names in hints.
- Use `hover_hint(response, "…")` from `crates/simp-app/src/hints.rs` for
  buttons, toggles and fields. It shows the hint on hover and on disabled
  controls, so a disabled button still tells the user what it does. Use
  `menu_hint(response, "…")` for items inside a popup menu or context menu,
  because egui hides normal tooltips while a popup is open.
- When you add or change a button or menu choice, add or update its hint and a
  hover test. The source guard test
  `every_button_and_menu_choice_uses_a_hint_helper` scans `main.rs`,
  `branch_panel.rs`, `paint_ui.rs`, `panel_ui.rs`, `picker.rs`, `rail_ui.rs`,
  `shelf_ui.rs` and `shell_ui.rs` and fails when a raw button or menu choice is
  added without one of the helpers.

## Camera and view

- World is Y up, front is +Z. Default camera: yaw 0.7, pitch 0.5 rad, distance
  3, target origin. Pitch clamps at ±1.55 rad.
- Middle-drag orbits. Drag right moves the camera right (the model appears to
  turn left); drag down lowers the camera. Orbit speed is `ORBIT_SPEED` =
  0.004 rad per point (slower than the old 0.01). Ctrl+middle-drag zooms: drag
  up zooms in and drag down zooms out (exponential, `DRAG_ZOOM_SPEED` = 0.004
  per point). Alt+middle-drag pans the target so the model centre follows the
  pointer. Right-drag no longer moves the camera; right-click still opens the
  viewport context menu. Modifier drag dispatch is `camera_input::drag` in
  `crates/simp-app/src/camera_input.rs`. egui drops a few pixels before a drag
  starts, so raw pointer travel differs slightly from effective orbit. Orbiting out and back
  leaves a small yaw/pitch residual; finish a stage on the new camera instead
  of assuming default orientation came back.
- Tilt the wheel left for undo and right for redo. Only discrete mouse-wheel
  line notches (horizontal `Event::MouseWheel`) count; Ctrl/Alt tilts and
  trackpad point swipes are ignored. X11 sends a press and release event per
  tilt, so `camera_input::TiltGate` collapses the same direction within
  `TILT_DEBOUNCE` (0.15 s) into one step. It uses the same undo/redo path as
  Ctrl+Z and Ctrl+Shift+Z.
- Wheel zoom is multiplicative per spaced notch (about 0.85). Rapid bursts get
  egui scroll smoothing and zoom less than the sum of notches. For exact zoom,
  use single notches with pauses and track the distance. Alt plus vertical
  wheel still zooms; `camera_input::configure_scroll` disables egui's
  vertical-scroll modifier so Alt plus horizontal tilt is not remapped to zoom
  (it stays ignored by the tilt gate).
- A wide skirt hides legs and feet from a high camera. Lower the pitch to about
  −0.08 rad for a hero view that shows the feet and face.
- Top faces foreshorten at low pitch. Zoom in until small faces are big enough
  for reliable drags and circles.

## Save, open and verification

- `Open…` uses the in-app file picker and frames the whole mesh: target =
  bounding-box centre, distance = diagonal × 1.7. It keeps yaw and pitch.
- `Save`, `Ctrl+S` and command-bar `io.save` save directly to `doc_path` with no
  picker. An untitled document opens the Save As picker instead. `Save As…` and
  `Ctrl+Shift+S` open the Save As picker; `Open…` and `Ctrl+O` open the Open
  picker.
- A save to an existing file first copies it to `<file>.bak` and deletes older
  backups of that file, keeping only the new one; Save As over an existing
  target does the same. A new target and a first save have no backup. Details
  are in `Files, pickers and backups` below.
- Autosave writes `<doc_path>.autosave` atomically without a dialog every 5 s,
  but only when the document is dirty, has a path, no recovery prompt is open
  and the document changed since the last autosave (`Document::revision()`
  differs from `last_autosave_rev`; read-only and no-op commands do not bump
  it; a failed autosave is retried on the next interval);
  it reports `autosaved …` in the status line. On Open or `--open`
  startup, a newer `<file>.autosave` (modified time later than the save) shows
  a modal with its UTC timestamp and `Recover` and `Discard`: Recover loads it,
  keeps the save path and marks the document unsaved; Discard deletes it;
  saving removes the autosave. Escape and backdrop clicks do not dismiss the
  prompt. A normal launch with no path has no file to check.
- Browser work recovery: every 5 s while the document is dirty (including
  untitled documents), the document changed since the last stored copy
  (`web_recovery_saved_rev != Document::revision()`), and no recovery prompt,
  bevel preview or save is pending, the wasm build stores one copy as raw
  bytes in IndexedDB (database
  `simp`, store `recovery`, key `current`) through `web::store_recovery`, so
  large painted models do not use the small `localStorage` quota. A legacy
  `localStorage` copy (`simp.recovery.v1`) is moved to IndexedDB at startup and
  removed. When the page becomes hidden or is about to unload, the wasm page
  hooks flush unsaved edits immediately, so edits from the last 5-second
  interval are not lost before a reload. After a reload, a modal `Restore unsaved work` offers `Restore` and
  `Discard` (hit labels `Recovery Restore` and `Recovery Discard`, hints via
  `hover_hint`); Escape and backdrop clicks do not dismiss it while there is
  no error, but close it after a failed Restore or Discard. Restore loads the
  copy, marks the document dirty, restores its saved name or untitled state
  (with no file handle) and keeps the stored copy until Save or Discard.
  Discard, a successful browser save, a successful Open and GLB import clear
  the copy; storage errors show in the status line or inside the modal. Details
  are in `Browser demo` below.
- If the saved file is missing or cannot be opened but a newer autosave
  exists, the same prompt shows with `The saved file could not be opened: …`;
  Recover loads the autosave and sets the save path. A successful Save, Save As
  or command-bar `io.save` runs `after_save`: clear dirty, set the path, remove
  the new and previous paths' autosaves, and close a matching offer.
- `.simp` saves (plain JSON and painted ZIP) write compact JSON with no
  indentation (`DocFile::to_json`, `doc.json`, `meta.json`, `vector.json`).
  `DocFile::save` writes JSON straight to a buffered sibling `<file>.<pid>.tmp`
  file; `save_with_paint` streams ZIP entries to that file one at a time
  through `zip::Writer` (`Paint::layer_png` encodes one layer PNG at a time),
  so the file is not built twice in memory. A borrowed `DocWithPaint` view
  supplies the paint fields for serialization instead of cloning the
  document. Saves validate the document and paint before they open the temp
  file. Both sync the temp file and rename it over the target; a failed write
  or rename removes the temp file and leaves the old save. In-memory bytes for
  the browser use the same writers (`to_bytes`).
- Use Open to reframe at checkpoints. Save writes in place without a dialog;
  Open and Save As use a modal picker that hides the viewport, so keep those at
  real checkpoints when recording.
- Verify from the status bar or the saved `.simp`: vertices, edges, faces,
  triangles, boundary edges, non-manifold edges, n-gons and `valid`. `.simp` is
  JSON with `format`, `version`, `positions`, `faces`, `selection`.

## Selection, gizmo and tools

- Object/Vertex/Edge/Face mode buttons convert the current selection:
  `Selection::convert_mode` expands an edge to its touching faces, a face to
  all its edges/vertices (and an edge to its endpoints or vertices to their
  edges/faces as the target requires), and Object selects whole connected
  pieces. Object-mode conversion, `Linked`, Object `Grow` and Object box select
  take whole pieces with `Selection::pieces_of`, which walks the mesh once
  (never call `linked_faces` per face on a dense mesh: that is quadratic and
  freezes the GUI). Changing mode with nothing selected just switches pick
  mode.
- Selection buttons sit on the bottom shelf while in Model mode, and in the
  right panel (`N`) in every mode: `All`, `Invert`, `Grow`, `Shrink`, `Linked`,
  `Loop`, `Ring`, `Clear`. Each button calls the matching `select.*` command
  registry op.
  `All` selects every item in the current Object/Vertex/Edge/Face pick mode.
  `Linked` needs a face, `Loop` and `Ring` need an edge; an empty input leaves
  the mesh and history unchanged and shows the command error in the status line.
- The Model shelf always uses `ui.horizontal_wrapped` with 4 px gaps instead
  of separators. The shelf panel has a 40 px minimum height and grows to fit
  its rows, so there is no width threshold, no fixed wrapped height and no
  blank band when the row fits on one line. Every selection button stays
  inside the shelf and clickable down to the 720 px minimum width; the row keeps
  the primitives, pick modes, snap picker and selection actions in the same
  order, including while Draw is active (Draw options live in the branch panel
  below). `model_shelf` returns its choices and `shelf` stores the panel rect in
  `shelf_rect` for tests.
- Branching side panel: `crates/simp-app/src/branch_panel.rs` is a standalone
  reusable panel (`BranchOption<T>`, `BranchPanel<T>`, `BranchResult<T>`, `show`)
  that pops out directly right of the tool rail when the active tool has extra
  options. `show` uses an exact 124 px `egui::Panel::left`, scrolls long option
  lists, draws icon buttons with the shared `paint_icon_button` from
  `widgets.rs`, hints each through `hover_hint`, records hit labels and returns
  the chosen value plus the panel rect (`Rect::NOTHING` when the option list is
  empty). Call it after `rail` and before the viewport. `App::branch_panel_ui`
  stores `branch_rect` and currently shows Model Draw's Line/Rect/Circle/Arc/Poly
  options; other tools add their own options there later. App test
  `draw_options_live_in_a_branch_panel_right_of_the_rail` checks the panel sits
  right of the rail and left of the viewport, fits and hides at 720×480, stays
  usable with the N right panel open, keeps the Model shelf visible, has hints,
  selects Circle, and closes when another tool is chosen; the module test passes
  custom `u8` values and checks an empty list hides the panel. Live Xvfb at
  1280×800 confirmed the Draw layout.
- The `Icons only for selection buttons` checkbox (`selection_icons_only`, off
  by default) lives in the Settings menu, not the right panel. When it is on,
  shelf and panel selection buttons show a 22 px icon only; the hover text has
  the action name and hint, and the hit label stays the action name.
  `App::selection_buttons` draws all eight buttons for both places through
  `selection_button`, which picks `small_button` or the inline 22 px icon
  button. The icon button registers `WidgetInfo::labeled(Role::Button)` so
  assistive tech reads the action name, and Space/Enter work through
  `Sense::click` focus. `paint_icon_button` takes an `Option<&str>` label:
  `None` centers the icon for an icon-only button. Selection icons are
  `Icon::All`, `Invert`, `Grow`, `Shrink`, `Linked`, `Loop`, `Ring` and
  `Clear`. The right panel scrolls vertically so its selection buttons stay
  reachable at the 480 px minimum height. The full panel order is Object,
  Generator, Cloth, Hair, Rig, ObjectInfo, SelectionInfo, Shading,
  Tessellation, Paint, LastCommand and SelectionButtons.
- Settings persistence lives in `crates/simp-app/src/settings.rs` (`Settings`,
  `ShortcutAction`, `ShortcutMode`, `SHORTCUT_KEYS`, `settings_path`,
  `load_settings`, `store_settings`, private `config_root_from` on Linux and
  `config_root_from_windows` on Windows). On Linux the folder follows the XDG
  rule: `$XDG_CONFIG_HOME/simp/settings.json` when that variable is absolute,
  else `~/.config/simp/settings.json`; a relative `XDG_CONFIG_HOME` is ignored.
  On Windows it is `%APPDATA%\simp\settings.json` when `APPDATA` is absolute,
  else `%USERPROFILE%\AppData\Roaming\simp\settings.json`; the picker Home
  button prefers `USERPROFILE` on Windows.
  `App` stores one `settings: Settings` value plus `settings_storage:
  Option<SettingsStorage>` (`File(path)` on desktop, `Browser` on wasm, `None`
  in tests without storage); `App::new` loads the file through `settings_path`
  and `load_settings` before `App::start_with` on desktop, and loads browser
  local storage on wasm. A missing, unreadable, broken or wrongly typed file gives
  the defaults (`selection_icons_only` false; `reference_transparency` 50;
  `vector_base_shader` false; Model Select `A`, Move `G`, Size `S`, Rotate `R`, Draw `D`, Slice `X`,
  Push/Pull `P`, Extrude `E`, Inset `I`, Bevel `B`, Loop cut `L`, Cloth `C`,
  Hair `H`; Delete is fixed to Del and has no rebindable action; all other
  tool shortcuts `None`) and never stops startup. `Settings` is `Clone` and
  holds `selection_icons_only`, `reference_transparency: u8` (0..=100,
  default `DEFAULT_REFERENCE_TRANSPARENCY` 50), `vector_base_shader: bool`
  (the Vector Base GPU shader prototype, default false), `shortcuts:
  [Option<char>; 26]` and `last_folder: Option<PathBuf>` (the last folder
  shown by the picker);
  `set_shortcut` accepts only the 24 letters in
  `SHORTCUT_KEYS` (A–Z except fixed `F` swap and `N` panel), uppercases them,
  and clears any other tool in the same mode that used the key. Different modes
  may share a key. `settings_to_text` writes `"version": 2`. Legacy files
  without a version keep custom keys and deliberate clears for
  Move/Size/Rotate/Draw, get the new Model defaults for old `null`
  placeholders, and ignore the old `model.delete` letter. Version 2 clears on
  explicit `null`. `load_settings` keeps defaults for missing entries, ignores
  invalid keys, clamps `reference_transparency` over 100 to 100, uses the
  default for wrong types, and accepts lowercase letters.
  `last_folder` accepts a non-empty string and ignores wrong types or an empty
  string (it becomes `None`). `store_settings(path, &settings)` creates the
  folder, writes
  `{"version":2,"selection_icons_only":bool,"reference_transparency":0..100,"vector_base_shader":bool,"shortcuts":{action_id:"G"|null,...},"last_folder":"/path"|null}` to a
  temp file in the same folder and renames it into place, so a crash cannot
  leave half a settings file. If the write fails, `App::apply_settings` restores
  the previous settings and `App::save_settings` shows `could not save settings:
  ...` in the status line; both `App::settings_checkbox` and `App::settings_ui`
  use that helper. Tests pass a temporary path through `App::start_with` so they
  never touch the real config folder.
- Settings menu: the top bar has a 24×24 icon-only cog button (`Icon::Cog`, hit
  label `Settings`, accessible label `Settings` via `WidgetInfo::labeled`) at the
  far right beside Save/Open. It opens the `settings_ui` modal with a
  `Reference sheets` section (`transparency` slider 0..=100%, default 50, hint
  `How see-through the reference images are. 0% is solid and 100% is
  invisible. The choice is saved for the next launch.`),
  `Icons only for selection buttons` checkbox, `Vector paint` section checkbox
  `Use the GPU Base shader (prototype)` (hit `Vector Base shader`, saved as
  `vector_base_shader`), shortcut pickers for the 26
  rebindable tools grouped by mode (`ShortcutMode::ALL`: Model tools, Sculpt
  brushes, Paint tools, Hair tools), a fixed `Delete` → `Del` row and an About
  section (`Online name:
  AcMcCrank`; one row `Ko-fi · GitHub · Made with Freebuff` of clickable
  `egui::Hyperlink`s that open in a new tab: `https://ko-fi.com/acemccrank`,
  `https://github.com/pyrestriker/simp` and
  `https://freebuff.com/?ref=ref-40f97a48-53f5-4273-af33-de0a243865ab&via=rewards_link`
  (`ABOUT_LINKS` holds each label, URL and hint);
  `Engine: SIMP <version> (Rust, wgpu, egui)`, `Simple Integrated Modeling
  Program`). The workspace `eframe` features include `links`; without it
  native clicks only log that links are not enabled. Native builds open URLs
  through `webbrowser`; the web build calls `window.open(url, "_blank")`.
  Each
  picker popup shows `None` and a compact 6×4 grid of all 24 assignable keys, so
  no key needs scroll-hunting. Every picker and menu choice uses
  `hover_hint`/`menu_hint`. The modal closes on Close, Escape or a backdrop
  click; `hotkeys` returns early while it is open, and opening the picker closes
  the menu (and the reverse). Model rail hit labels stay base names (`Move`,
  `Size`, `Rotate`, `Draw`, etc.) while displayed labels and hints append the
  current shortcut dynamically, e.g. `Move (G)`. Sculpt, Paint and Hair rail
  buttons also append their current shortcut to the displayed label and hint
  while keeping base hit labels; shelf labels stay unchanged. Tests cover the
  button position/size, About text, all 26 controls plus the fixed Del row, all
  24 keys visible in the picker grid, rebinding via the picker, legacy settings
  migration, persistence, per-mode shortcuts, one-shot Extrude, new defaults
  and physical Delete, conflict clearing via the
  picker, failed-save rollback, Ko-fi/GitHub/Made with Freebuff `OpenUrl` with
  `open.new_tab` against literal URLs, backdrop-click close, hotkeys
  off while open, Sculpt/Paint/Hair rail labels and hints, Model rail and
  Cloth/Hair tool label fit with shortcuts, the Draw hint when its shortcut is
  cleared, 720×480 modal fit
  and picker fit, and hints. Long rail labels shrink to fit; custom rail, shelf
  and cog buttons expose accessible names and selected state; shortcut metadata
  comes from one table.
- `Selection::centre` is the average of selected vertices, not the bounding-box
  centre. Dense face features pull it toward them in Object mode. Place handle
  presses from this real centre.
- Tools are separate. Select shows no gizmo: click geometry to pick it, or drag
  a box. A click on empty space clears unless Shift is held; Shift-click toggles
  a face or adds an edge/vertex. A box drag clears the selection unless Shift is
  held, then adds. Box selection tests projected centres: face centroid (linked
  islands in Object mode), edge midpoint, and vertex position. A tool or mode
  change cancels a live box drag.
- Vertex and edge picks have `PICK_REACH` = 22 px of screen-space slack around
  the projected vertex or edge. They search the hit face's edges/vertices, or
  the whole mesh when the pointer is just outside the silhouette. Click and
  hover share `pick_target`, so the highlight matches the click. Edge mode
  slightly highlights the nearest edge and Vertex mode highlights the nearest
  vertex with `PICK_HOVER` before a click; there is no hover highlight while
  dragging or in Draw, Slice or Push/Pull. Face and Object picking are
  unchanged.
- Move (G) shows only the X/Y/Z axis handles with round tips and moves. Size (S)
  shows X/Y/Z axis handles with square tips for one-axis size and a white centre
  square for even size. Rotate (R) shows three rings at radius
  `handle_length` around the selection centre, one in each axis plane: X uses
  `(Y, Z)`, Y uses `(Z, X)` and Z uses `(X, Y)`, so `u × v = axis`. Grab a ring
  within `REACH` pixels; each frame adds the angle between the last and current
  pointer rays on the ring plane, so one drag can turn past 180°. Near edge-on,
  a screen-angle step is the fallback. Size and Rotate show live factor or
  degrees in the status line; Move has no live readout. Each drag is one
  `mesh.transform` undo step, and its final status says `moved`, `resized` or
  `rotated` the selection.
- Gizmo handle length is `0.12 × camera distance`; axis drags measure pointer
  travel in screen space along the projected handle. On a Size axis, dragging
  one handle length out doubles that axis and dragging in shrinks it. The Size
  centre square grows on outward radial drag and shrinks on inward radial drag:
  48 px doubles or halves the selection. A press within 2 px of the exact
  centre grows in any drag direction, so a shrink press starts a few px off
  centre and drags inward or across the centre. Factors clamp to 0.02..50.
  Move has no centre handle.
- Draw (D) is one rail tool with a pencil icon. Its Line, Rect, Circle, Arc and
  Poly options sit in the branching side panel directly right of the tool rail
  while Draw is active, with the current type highlighted and the note `D swaps
  the type`. Pressing F swaps the current tool and the previous tool;
  pressing the active tool again does not erase that pair. Pressing D selects
  Draw; while Draw is active, D swaps the current and previous draw types and
  stays in Draw. Choosing a type in the branch panel also stores the old type for D.
  Switching away from Draw and back keeps the current type. One-shot rail
  commands reset to Select and keep the old active tool as previous. The
  status line names the active draw type, for example `draw (Rect): drag on a
  face`. G, S, R, D, F and Delete apply only in Model mode; the rail shows a
  small `F swaps tool` hint. A tool or mode change cancels a live drag and
  restores the mesh and selection from the press, so no preview edit can go
  unrecorded.
- Object/Vertex/Edge/Face picking works with Select; Move, Size and Rotate also
  pick geometry when a press misses a handle. Select owns box drags; Push/Pull,
  Draw and Slice own viewport gestures while active. One-shot rail defaults:
  Extrude 0.2 m, Inset 0.05 m, Bevel 0.02 m with profile 0.5, Loop cut 0.5.

## Cloth

- `simp-core/src/cloth/` defines a shell as an open face island (an island with
  a boundary edge); closed islands are fixed objects. No cloth tag is stored:
  `cloth.settle` treats every open island as cloth and every closed island as
  an object.
- `simp_core::cloth::convert` triangulates selected open islands (or all open
  islands when no face is selected), splits every edge over `resolution`
  (default `DEFAULT_RESOLUTION` 0.12 m; clamped to 0.05..2.0) at shared
  midpoints, keeps untouched faces, validates the mesh and selects the new
  cloth triangles. Closed pieces stay as they are. More than 20,000 triangles
  is refused.
- `simp_core::cloth::settle` defaults: gravity 9.81, thickness 0.02 m,
  iterations 8, damping 0.985, friction 0.5, seconds 6, rest speed 0.05 m/s.
  `prepare` and `solve` split shared setup from solving: `prepare(mesh, options)`
  validates settings and builds immutable `ClothSetup` data (particle map,
  recovered positions, cloth triangles, structural constraints, fixed object
  triangles/normals, collision bounds, triangle bounds and grid, with read-only
  accessors for solvers); `solve(&mut setup)` runs the CPU solver with its
  candidate cache scratch local and updates setup positions; `settle` is
  prepare, solve and write back. Keep CPU results the same when refactoring
  either half.
  It runs position-based Verlet with explicit velocities and a fixed 1/240 s
  base step. When predicted travel in one base step is over half the contact
  gap, that step splits into adaptive substeps (up to 256) so fast cloth cannot
  jump across an object. Each substep caches nearby object triangles per cloth
  triangle (reach 1.5 × thickness), runs structural edge constraints, contact
  friction, and collision.
  There is no bending constraint, so the cloth folds freely and its sides hang.
  If a solver correction moves a cloth vertex more than the cache reach minus
  thickness in any axis since the cache was built, the cache rebuilds before
  the next collision pass; a move inside a face pass can delay a new contact
  by one solver iteration. This vertex check is conservative: a triangle box
  can only grow past that margin when one of its vertices moved past it. It
  avoids rebuilding every triangle box on every solver iteration.
- Collision is not vertex-only. Object islands are oriented outward by signed
  volume, triangulated and stored in a dense spatial grid that preserves fixed
  cell/triangle order, so runs repeat exactly. A point pass pushes cloth
  vertices out of nearby object triangles. A separate face pass checks every
  cloth triangle against nearby object triangles: triangle crossings (cloth or
  object edges through the other triangle), object corners inside or within
  `thickness` of a cloth face, and cloth-edge/object-edge pairs. Box checks
  skip object corners and edge pairs that are more than `thickness` away, and
  an object triangle more than `thickness` clear of the cloth plane is skipped
  too (with a small round-off margin). It
  moves only the cloth corners that carry the contact and returns contact
  normals for friction. Cloth corners against object faces stay covered by the point pass.
  A cloth vertex that starts deeper than `thickness` inside a closed object is
  pushed to the nearest surface before constraints are solved. A buried cloth
  triangle is recovered when every corner lies behind a face plane by more than
  `thickness`. A convex object (up to 1024 triangles) uses the nearest such
  face when the centroid is inside every face plane. Any other object tries
  its overlapping candidate faces first, then every face unless the centroid
  is in front of an overlapping face plane. During the face pass, the
  centroid-in-front check is tracked early, and the face-plane tests run only
  when no shallow contact was found. Corrective face contacts are kept active
  in every solver iteration. Object vertices and all open cloth topology never
  move.
- It stops when the fastest vertex stays under rest speed for 24 base steps (at
  least 0.4 s), writes only cloth vertex positions and returns `ClothReport`.
  Damping and friction must be in 0..=1, iterations in 1..=32,
  thickness/seconds/rest speed above zero, and all numbers finite; bad settings
  are refused. Keep the edge table, constraint order, grid order and candidate
  order fixed so runs repeat exactly.
- Commands: `cloth.convert` (optional `resolution`) and `cloth.drop` (no
  params), both through `Document::edit`, so undo and failure rules apply.
  `cloth.drop` refuses and rolls back when the cloth does not rest within the
  time limit (for example with no closed object under it). Cloth is a Model
  rail tool after a separator (shortcut `C`). Its shelf shows `Make cloth` and
  `Let fall`; clicking an object in the viewport applies it (Make cloth converts
  that object's open shell, Let fall settles it). The right panel (`N`) keeps a
  `Cloth` section with the same buttons and changing report text so existing
  selections still work; success status says the cloth is ready or rests on
  the closed objects.
- Test scene: default 1 m cube, delete the bottom face, draw an 8-segment circle
  radius 0.25 on the ±X faces and delete both regions, translate the shell up
  1.1 m, combine with `icosphere(0.35, 2)`, convert with default resolution and
  settle. The shell gets 1763 cloth vertices and 3432 cloth faces; with current
  defaults it rests before the 6 s limit, has contacts, stays outside radius
  0.35, rests its top near 0.37 and hangs a side under -0.5. Exact step counts
  can change when solver defaults are tuned.
  Core tests cover the scene, conversion, a closed cube refusal, a reversed
  cube, a direct cloth-edge/object-edge contact, a coarse sheet held by a
  0.08 m closed cube under its face interiors while its vertices stay far from
  the cube, and a fast drop (gravity 600 m/s² from 0.7 m) onto a 0.04 m thick
  closed plate that must not tunnel through. They also cover deep recovery, a
  large solver correction that moves a triangle past the cache safe margin, a
  test that moving only the last vertex past the margin refreshes the cache, a
  test that a vertex move inside an unchanged triangle box still refreshes
  safely, a solver-hook test that compresses a 1 m x 0.3 m cloth strip and lets
  structural constraints stretch it over a 0.2 m cube inside one solver
  iteration, failing when the cache refresh is removed or moved before
  constraints, and a box shell with a 0.2 m top hole draping over a 0.5 m
  sphere (hole smaller
  than the sphere; lowest vertices hang nearly vertical at radius about 0.54).
  Tools test
  `cloth_commands_convert_and_drop_the_cut_cube_on_a_sphere`; app test
  `the_cloth_controls_convert_and_drop_the_cut_shell_on_a_sphere`.

## Hair

Read `MAP.md` for detailed hair datapoints, commands, ranges, UI hit labels and
picking rules. Keep these hard invariants:

- One hair layer per document; roots never move.
- Hair is a Model rail tool after the separator with Cloth (shortcut `H`). Its
  shelf holds every procedural setting: model type (`strands`, `patches`,
  `fur`, `leaves`, `feathers`), stiffness (0 soft/drooping .. 1 straight), count,
  length, width, segments, colour, curl, seed, roughness and Grow/Clear.
  Clicking an object grows hair on that object (or uses the existing
  selection); the right-panel Hair section stays available for existing
  selections.
- Every hair command uses `Document::edit`/`edit_with_hair` (hair keys use
  `edit_hair_animation`; `hair.clear` clears guides and keys in one undo
  step), so a failed call changes nothing and one call/stroke is one undo
  step. `hair.set` changes only the fields given in its params and keeps the
  rest.
- Hair transform keys live in `Document::hair_animation` (`HairTrack`) and the
  optional `.simp` `hair_animation` field. `hair.set_key`/`remove_key`/
  `move_key`/`clear_keys` edit them; each key applies translation, Euler XYZ
  rotation and scale about every guide root via
  `Hair::transformed_about_roots`, and scales ribbon width and curl by the
  geometric mean of the scale axes. `Document::hair_at(time)` previews them
  in Animate and in `simp shot --time`/animation frames; saved hair settings
  stay untouched. `has_animation_keys`/`animation_end_time` include hair
  keys. The Animate shelf has Set Hair Key, Remove Hair Key and Clear Hair
  Keys; hair keys draw as green timeline dots, can be clicked and dragged
  with snapping (`hair.move_key`), and hair-only clips play in Animate. App
  tests `animate_shelf_keys_previews_retimes_and_clears_hair_without_bones`
  and `animate_hair_timeline_keeps_labels_playhead_and_key_markers_clear`
  cover the shelf controls, green dots, scrubbed width sampling, playback,
  key drag/undo, clearing, hair hints, top-row labels and playhead/handle
  clearance.
- `HairSettings` adds `model: HairModel` and `stiffness` (default 1.0); lower
  stiffness droops new guides, and patches, fur, leaves and feathers build
  wider or shaped ribbons from the same guides (fur is full at the root and
  tapers to a soft point).
- `set_settings` validates first, keeps roots fixed, scales from roots on length
  changes and resamples evenly by arc length on segment changes. Seed affects
  only later Grow calls.
- Stroke weights are radial falloff times `i / segments`; Comb, Clump, Trim,
  smooth and symmetry follow `Hair::stroke`. Multiple dabs run in deterministic
  order.
- `hair.grow` uses selected faces, or every face when nothing is selected.
- Whole-object Move, Size and Rotate (and `mesh.transform` when the selection
  covers every mesh vertex) move, rotate and scale every guide point and root
  normal with the mesh. Partial mesh edits leave hair in place. One drag or
  command is one undo step for both mesh and hair.
- Keep hair panel hit labels prefixed `Hair` so they do not collide with
  selection button text. Top bar tabs and shelf must fit at 720 px.

## Push/Pull, Draw and snapping

- Drags start at the press origin. egui needs about 6 px of travel before a
  drag starts, so a very small Push/Pull distance does nothing. Zoom in so the
  on-screen drag is at least about 12–15 px; pixel rounding distorts short drags.
- Push/Pull ray-hits the face under the pointer and prefers the selected face on
  a tie, then pushes the selection along its average normal. Press on the
  intended face; pressing a different face can switch the selection. Faces that
  face opposite ways are refused. The new cap stays selected.
- Press Move or Size axis handles on the handle line, or a Rotate ring on the
  projected circle; press the Size centre square within about 7 px of the
  projected centre. The three Rotate rings can cross on screen; grab a part of
  the ring away from the other two. If a gizmo drag does nothing, the handle was
  missed; reframe or use the saved cap centre instead of repeating the same
  pixels. For Push/Pull, use the saved cap centre only to choose a reliable
  point on the intended face.
- Draw snaps within 10 px in screen space to vertices, midpoints, edges and
  coplanar edges. The snap dropdown only affects Move/PushPull grid snap; Draw
  snapping cannot be turned off. Keep corners and circle rims 10 px from other
  edges, or shapes merge or shift. Add crowded features one at a time and push
  each out before the next.
- A Circle is an 8-gon by default. After Push/Pull it is the selected cap; take
  its real centre from the saved mesh for the next Move, Size or Push/Pull.

## Slice

- The Slice tool drags a red line from the press origin. On release,
  `slice_along` builds the cut plane from the eye and the camera rays at both
  drag ends: `normal = start_ray × end_ray`, point = eye. That plane is
  infinite, so a short drag fully inside the object silhouette still cuts
  through the whole body. The cut is edge-on in the viewport, so it follows the
  line drawn.
- `mesh.slice` cuts every crossed face and caps each seam ring on both halves.
  Each half keeps its own copy of the seam corners so the halves come apart as
  closed solids. The half on the normal side stays selected. A plane that
  misses, an open surface or an unclean opening is refused and leaves the mesh
  unchanged; the drag is one undo step. The two halves stay in place.
- Rings are grouped by planar containment. A ring at even nesting depth is a
  material outer loop; its immediate children (odd depth) are its holes. An
  island at depth 2 becomes its own capped region with its direct odd children
  as holes. A region with no holes keeps the existing single n-gon cap per half
  (a cube middle slice still has a degree-4 cap and 12 faces). A region with
  holes is triangulated: outer loop CCW about the plane normal, holes CW, holes
  bridged to the outer loop and ear-clipped. Triangles face the lower half as
  generated and are reversed for the upper half. A hollow cube gives two closed
  connected halves of 18 faces and 32 vertices in total, with cap area 0.75 per
  half; a hollow cube with a round cavity, a hollow cube with two cavities,
  and a hollow cube with a nested island also cap cleanly; an angled cut of a
  hollow cube stays closed with equal cap areas.
- Keep the short-drag and hollow-body tests: a short drag inside the silhouette
  cuts the whole cube, and a drag on a hollow cube cuts both walls into two
  closed pieces.

## Files, pickers and backups

- `Open…`, `Save As…`, Import GLB and reference image Choose open the in-app
  picker in `crates/simp-app/src/picker.rs`. It shows one folder at a time as an
  icon grid: folders first, then files with the wanted extension (`.simp` for
  Open and Save As, `.glb` for Import, `.png`/`.jpg`/`.jpeg` for Reference
  Sheets). Folders use a folder icon, model files use a page icon with their
  type badge, and images use real thumbnails (EXIF orientation applied via
  the shared `image_file::decode_image`). Visible thumbnails decode lazily, at
  most 4 new ones per frame, so a folder with many large images stays
  responsive; failures show the `IMG` page icon. A preview pane on the right
  shows the selected
  image large with its pixel size, file size and path; folders show their name
  and path; `.simp`/`.glb` files show their type, size and path; broken images
  show `Cannot preview this image.`. With nothing selected the pane shows a
  placeholder and, for Save As, the typed save name.
- Navigation: `Up`, `Home`, `Refresh` and `New folder` buttons plus a truncated
  path label with a full-path hover hint. A single click selects a tile and previews it:
  selecting a file fills the file name; selecting a folder clears only a name
  that came from a file tile, so the action cannot use a stale file, while
  typed names and the Save As/Import default survive folder selection and
  navigation. Double-click a folder to open it; double-click a file to choose
  it for Open/Import/Reference (Save As double-click only fills the name).
  Tiles report their selected state with `WidgetInfo::selected` and show a
  focus outline; with keyboard focus, Enter
  or Space opens a folder and confirms a file (Save As fills the name only).
  Typing in the file name clears the selection. Save As and Import start with
  their default name selected when that file exists, so the preview shows it.
  Save As adds `.simp` when the name lacks it. `Ctrl+O` opens Open,
  `Ctrl+Shift+S` opens Save As. The grid uses `std::fs` plus the existing `image`
  dependency; no crate is added.
- Search and keyboard: a `Search` field below the nav row filters the grid by
  case-insensitive name substring. When no text field has focus, typing
  printable text filters the grid directly and Backspace removes the last
  filter character. Arrow keys move the selection through the filtered grid:
  Left/Right step through the sorted list, Up/Down stay in the grid column,
  and nothing selected picks the first or last tile. The grid is 4 columns at
  400 px with 8 px gaps; `grid_ui` measures the first painted row and stores
  `grid_columns`, which Up/Down use. Arrow navigation clears egui's own
  directional focus move, focuses and scrolls the selected tile; Enter then
  opens a folder or confirms a file as with Tab focus. Up/Down in the focused
  Search field move the selection into the filtered grid; Left/Right stay in
  that field. The file name and folder name fields keep arrows for the caret.
  Escape cancels the New folder prompt first, clears a non-empty search next,
  and closes the picker only when both are clear.
- New folder: `New folder` opens an inline `Folder name` prompt with a unique
  default (`New folder`, `New folder 2`, ...), `Create` (or Enter) and `Cancel`
  (or Escape). The field is focused and the whole name is selected so typing
  replaces it. Names cannot be empty, `.`, `..` or contain `/` or `\`; bad or
  existing names keep the prompt open with an error, focus the field again and
  select the name for typing a replacement. Creating a folder clears the
  search, refreshes the folder and selects the new folder without entering it.
  Closing the prompt surrenders its field focus.
- Remembered folder: `Picker::new(purpose, current, remembered)` starts in the
  remembered `Settings.last_folder` when it is still a folder, else the current
  document folder, else the working folder. `App::finish_picker` saves the
  shown folder through `remember_picker_folder` and `apply_settings` when the
  picker is chosen or cancelled (not on each open frame, so a failed settings
  write is not retried every frame); a missing remembered folder falls back at
  the next launch.
- Layout: modal content width 640 px, grid column 400 px, preview column
  200 px, tiles 88×102 px with 56 px icon area; thumbnails are decoded at most
  128 px (visible tiles only, at most 4 decodes per frame) and the selected
  preview at most 480 px. Grid height is
  `(screen_height - 300).clamp(140, 320)`. The column divider is a fixed-height
  painted line, not `ui.separator()` inside a horizontal layout (that stretched
  the modal past 480 px). The picker, its Search row and the New folder prompt
  (including an error) must fit 720×480. Every button, tile and field uses
  `hover_hint`; `picker.rs` is scanned by the hint source guard.
- The picker is modal (`egui::Modal`): while it is open, background hotkeys,
  panels and viewport pointer edits are blocked. Escape cancels the New folder
  prompt or clears the search first, then closes the picker. If Open, Save As
  or Import fails, the picker stays open and shows the error inside its window
  so another name or folder can be picked.
- Top bar buttons are `Undo`, `Redo`, `Open…`, `Save As…`, `Save`. `Save` and
  `Ctrl+S` save directly to `doc_path` with no picker; an untitled document
  opens the Save As picker instead.
- Before `Save` replaces an existing file, and before `Save As` replaces an
  existing target, the file is copied to `<file>.bak` and older backups with
  the same `<file>.bak` prefix are deleted, keeping only the new backup. A
  first save has no backup. `Save As` to a new path writes no backup; later
  Save calls on it make backups. Backup helpers are `backup_path` and
  `backup_current_save` in `main.rs`.
- Autosave recovery uses `autosave_path`, `newer_autosave`, `format_timestamp`
  and `AutosaveOffer` in `main.rs`. `autosave_ui` is a modal `Recover autosave`
  dialog with `Autosave time: YYYY-MM-DD HH:MM:SS UTC`, buttons `Recover` and
  `Discard` (hit labels `Autosave Recover` and `Autosave Discard`) and hover
  hints. It blocks hotkeys and stays open on Escape and backdrop clicks; a
  saved-file load error (`open_error`) or a failed autosave load or delete
  shows inside the modal and keeps it open. Recover loads the autosave, keeps
  the original save path, marks the document dirty and leaves the `.autosave`
  file until Save. Discard removes it. Successful saves remove the target
  autosave and the previous path's autosave on Save As; command-bar `io.save`
  sets the path, clears dirty and removes stale autosaves too. `Document` owns a
  `revision: u64` (`Document::revision()`) bumped by every real saved-state
  change: edit helpers (`record_change` used by `DocState` edits, drag records,
  `edit_with_hair`, `edit_paint` and similar), selection changes through
  `set_selection`/`edit_selection`/`clear_selection` (also used by viewport
  click, box select, Push/Pull grab, Cloth/Hair tool clicks and Sculpt Escape),
  tessellation preview changes through `set_tessellation_preview`, undo, redo,
  restore, `load_simp_bytes` and `import_glb_bytes`. Live drag previews and
  cancel/rollback paths do not bump it; commands bump on commit. Read-only and
  no-op commands leave it unchanged; the app does not bump it in `refresh`. A successful save, Open, recovery and autosave
  record `last_autosave_rev = Some(self.doc.revision())` (wasm uses
  `web_recovery_saved_rev` against `self.doc.revision()`), so a paused or
  no-op document is not autosaved again. Tests:
  `document_revision_tracks_only_real_document_changes`,
  `autosave_writes_only_when_the_document_changed` (no rewrite without a
  change, no-op commands, interval throttle, retry after failure, save
  baseline), `autosave_tracks_a_live_tessellation_change` and
  `autosave_ignores_a_read_only_pick_and_tracks_a_paint_opacity_drag`.

## Reference sheets

- The right panel, directly under the object name at the top, has an
  `Import Reference Sheets` button. It opens the `reference_ui` modal: one row
  each for Front, Side and Back with the file name or `no image` and `Choose…`
  and `Clear` buttons, a shared `Sheet height` `DragValue` (0.05..=100 m, speed
  0.05, default 1.0 m, suffix ` m`), the note `Every sheet keeps its bottom on
  the floor.`, and `Clear all` / `Close`. `Choose…` opens the image picker; a
  cancel returns to the dialog, a decode error keeps the picker open with the
  error, and a valid file opens the second crop modal `Crop Reference Image`
  (`reference_crop_ui`) before the slot changes. The crop modal previews the
  source with a dimmed outside and crop outline, shows the slot and a one-line
  truncated file name, `Crop size: W × H pixels`, has integer percent sliders
  `Trim left`/`Trim right`/`Trim top`/`Trim bottom` (hits
  `Crop left/right/top/bottom`), and `Reset`/`Apply`/`Cancel` (hits `Crop
  reset/apply/cancel`). Trim ranges keep at least one pixel in each
  direction; `Reset` clears trims, `Apply` loads only the
  cropped pixels into the chosen slot and returns to the Reference dialog,
  and `Cancel`, Escape or a backdrop click return without changing the slot.
  `hotkeys` returns early while the Reference dialog, picker or crop dialog is
  open.
- `crates/simp-app/src/reference.rs` holds `ReferenceSheets`, `SheetSlot::{Front,
  Side, Back}`, `reference_alpha`, `CropRect` (normalized 0..=1 `left`, `top`,
  `right`, `bottom`, validated `new`, `FULL`, `pixel_bounds`) and `SheetSource`
  (one decoded source with `name`, `width`, `height`, RGBA pixels,
  `preview_texture` and cropped pixel extraction). Images (PNG or JPEG via the
  direct `image` crate with only `png` and `jpeg` features) decode through
  `crates/simp-app/src/image_file.rs` (`decode_image`), which applies their
  EXIF orientation; the picker uses the same decoder for thumbnails and
  previews. `ReferenceSheets::load_source` makes a new cropped texture and
  size for one slot, so the same source file can fill Front, Side and Back at
  the same time with independent crops, names and aspects; replacing one slot
  leaves the others alone. A crop with no pixels is refused and leaves the
  slot unchanged. Sheets are app-only and are not saved in `.simp` files.
- Each sheet has the shared height and width = height × image aspect ratio. Its
  bottom corners sit at y = 0 and it is centred on the origin: Front faces +Z
  on z = 0, Side faces +X on x = 0, Back faces -Z on z = 0. A sheet draws only
  when the camera is on its facing side with `normal.dot(to_eye) >
  to_eye.length() * 0.05`, which hides far-side and nearly edge-on sheets so
  images are never mirrored and a side view does not flash a thin line.
- `ReferenceSheets::draw` paints egui textured meshes in `viewport_ui` right
  after the GPU viewport and before mask, hover, selection and gizmo overlays.
  The tint is `Color32::from_white_alpha(reference_alpha(transparency))`:
  0% transparency is solid and 100% is invisible. Settings stores
  `reference_transparency` and the viewport reads it each frame.
- The picker has `Purpose::ReferenceImage` (title `Choose reference image`,
  action `Use image`, extensions `png`, `jpg`, `jpeg`, empty default name,
  name hint `front.png`).
- Tests: `reference.rs` unit tests cover load/names/errors, JPEG decode and
  EXIF orientation rotation, floor/aspect/unmirrored orientation and
  face-camera culling per slot, transparency alpha plus tinted mesh draw,
  `CropRect` validation/rounding, and one decoded source loaded into Front and
  Side with different crops at once (separate textures, pixel sizes, geometry,
  replacing one slot keeps the other, empty crop refused); picker test covers
  PNG/JPEG matching and a wrong file;
  `reference_sheets_import_scale_floor_transparency_and_clear` covers the
  button, dialog, picker, crop dialog (open, Cancel, re-choose, Apply), bad
  decode, on-floor/2:1 projected corners, Settings transparency slider at 0%
  and 100%, Clear all, and hover hints on the Import button, Sheet height,
  every Choose/Clear/Clear all/Close control and the Settings slider;
  `picker_icon_grid_preview_fits_720_and_uses_an_image` checks the crop
  dialog labels fit at 720×480 and its hints; and
  `same_reference_image_imports_for_two_views_with_independent_crops` imports
  one file for Front and Side with different trims, checks both stay loaded
  with separate textures and draw from their facing cameras; and
  `crop_dialog_handles_long_names_slider_reset_and_escape_at_720` checks a long
  file name stays on one line, all labels and hits fit 720×480, a pointer
  click on Trim left changes the trim, Reset clears all trims, Escape returns
  to the Reference dialog without loading the sheet, and applying the
  long-named image keeps the returned Reference dialog, buttons and status
  line inside 720×480, with no name/button overlap and a full-name hover hint
  on the truncated name. The Reference row reserves space for its Clear and
  Choose buttons and truncates the name on one line; the status bar's second
  line truncates with a hover hint.

## Code rules that prevent bugs

- Shelf primitives and `mesh.add_primitive` replace the whole mesh and clear the
  selection. Build one connected object from one primitive.
- `ray_hit` intersects the face plane and runs a 2-D even-odd point-in-polygon
  test with an edge tolerance, preferring the selected face on ties.
  `ray_polygon` normalizes the face normal first so the parallel-ray tolerance
  does not depend on face size. Keep the concave, edge, parallel and tiny-face
  tests.
- Loop-cut bridging in `mesh/ops/split.rs` must choose two distinct feet, with
  a fallback to another corner, so no face gets fewer than three corners.
- Size uses `Mesh::scale_verts` with one factor per axis. Axis scale is an
  affine scale about the selection centre and must keep factors positive.
- Drag tools (Draw, Push/Pull, Slice, Select box, gizmo) take the press origin,
  not the point where the drag threshold was crossed. Keep those tests.
- Rotate uses `Mesh::rotate_verts` with `Quat::from_axis_angle`. The
  `mesh.transform` command takes optional `translate`, `rotate: [x, y, z]` in
  degrees (Euler XYZ) and `scale`, about `pivot`: `origin` or `selection`
  (default). Invalid or non-finite input is refused and changes nothing.
- `draw_selection` fills faces with a plain `egui::Mesh` triangle fan and draws
  each outline as separate line segments. Do not use epaint's feathered
  `convex_polygon` path for selection faces: its edge normals can blow up on a
  thin projected cap triangle and fill the viewport. Keep the overlay viewport
  test.
- Slice capping must keep single-loop caps as one n-gon and triangulate only
  caps with holes; bridge visibility must avoid all outer, current-hole and
  remaining-hole edges and keep sample points outside holes.
- A closed single-cube build should stay one connected piece with 0 boundary and
  0 non-manifold edges and sit at y ≈ 0. Check all three, not topology alone.

## Live GUI test and recording

1. Fresh Xvfb: `Xvfb :99 -screen 0 1280x800x24 +extension GLX +render -noreset -nolisten tcp &`
2. Mesa GL launch: `setsid env -u WAYLAND_DISPLAY DISPLAY=:99 WGPU_BACKEND=gl ./target/debug/simp >/tmp/simp.log 2>&1 </dev/null &`.
   Software Vulkan on Xvfb draws blocky grid artifacts; GL is clean.
3. Dry-run the gesture script with save checkpoints. Recorded builds use physical
   rail tools and mouse gestures for geometry, not command-bar geometry.
   Open/Save As pickers are only for reframing checkpoints and the final save;
   Save writes in place without a dialog.
4. For video, start `ffmpeg -y -f x11grab -video_size 1280x800 -framerate 15 -i :99 -c:v libx264 -preset veryfast -crf 23 -pix_fmt yuv420p -movflags +faststart out.mp4 &`
   before the script and stop it with `SIGINT`. Check with `ffprobe`, inspect
   sample frames and validate the `.simp`. Log progress with `python3 -u`; never
   pipe a command so its exit status is hidden.

## Procedural generators

- `simp_core::generate` (`crates/simp-core/src/mesh/generate/`: `mod.rs` for
  `Rng`, dispatch and public API, `builder.rs` for the shared polygon
  accumulator and winding helpers; category modules `plants.rs`, `trees.rs`,
  `fungi.rs`, `sea_life.rs`, `creatures/` (`bipeds.rs`, `quadrupeds.rs`,
  `critters.rs`), `platforms.rs`, `rocks.rs`, `tools.rs`, `buildings.rs`,
  `office.rs`, `interior.rs`, `everyday.rs`; plus `fur.rs` and `tests.rs`)
  builds deterministic low-poly bases for `mesh.generate`. `KINDS` has 77 kinds: the
  original 18 (`plant`, `fern`, `bushy_tree`, `leafy_tree`, `pine`,
  `mushroom`, `coral`, `shell`, `spiral_shell`, `biped`, `quadruped`, `fish`,
  `snake`, `octopus`, `squid`, `spider`, `insect`, `bird`), biped subtypes
  (`biped_man`, `biped_woman`, `biped_sasquatch`, `biped_alien`), quadruped
  subtypes (`dog`, `cat`, `bear`, `fox`, `koala`, `capybara`; `snake` is a
  subtype kind too), and 49 category kinds: Platforms (`platform`,
  `stepped_platform`, `ramp_platform`, `round_platform`, `floating_platform`,
  `bridge_platform`), Rocks & minerals (`rock`, `boulder`, `crystal_cluster`,
  `gem`, `geode`, `ore_cluster`), Tools (`hammer`, `wrench`, `screwdriver`,
  `saw`, `axe`, `shovel`, `pickaxe`), Buildings (`house`, `cabin`, `shed`,
  `tower`, `shop`, `barn`), Office (`desk`, `office_chair`, `filing_cabinet`,
  `computer`, `printer`, `bookshelf`, `desk_lamp`), Building interior (`door`,
  `window`, `stairs`, `fireplace`, `kitchen_counter`, `bed`, `sofa`, `carpet`,
  `wall_lamp`) and Everyday items (`mug`, `plate`, `book`, `lamp`, `clock`,
  `bucket`, `backpack`, `umbrella`). Every kind includes ellipsoid, tube, cone
  or rock geometry so High poly is denser; shared helpers `add_box`,
  `add_block`, `add_rock` (jittered icosphere) and `add_gable` keep the builds
  compact. Seeds change shape, proportions, details and, where applicable,
  part counts of every kind, not only small jitter; `biped_alien` varies them
  widely (height/width, head shape, eyes, antennae, uneven limbs). `bear` and
  `cat` vary body length, width and height, head size and three axes, snout
  and ear size, leg length, thickness, stance and paws, and tail reach with
  the seed; legs use `add_planted_animal_leg` and `Builder::settle_y_since`
  to put real foot vertices on the ground, and the cat tail base and bear
  tail anchor with `Builder::ellipsoid_extent` so faceted bodies still meet
  them.
  `bear_and_cat_vary_body_head_and_limb_proportions` checks 26 seeds at Low
  and High, extent and aspect ranges, average pairwise change above 5%, the
  closest pair above 2.5%, at least 4 planted parts per mesh and that every
  closed part's bounds overlap another (no detached tails or paws).
  `other_quadrupeds_plant_feet_and_keep_parts_attached` checks `dog`, `fox`,
  `koala`, `capybara` and `quadruped` over 26 seeds at Low and High: at least
  4 planted parts (2 hind feet for koala) and overlapping closed-part bounds;
  their legs use `add_planted_animal_leg` and tube/ellipsoid tails anchor with
  `Builder::ellipsoid_extent`. `bipeds_and_critters_plant_feet_and_keep_parts_attached`
  checks `biped`, `biped_man`, `biped_woman`, `biped_sasquatch`,
  `biped_alien`, `snake`, `spider`, `insect` and `bird` over 26 seeds at Low
  and High: at least 2 planted parts for bipeds and bird, 1 for snake and
  alien, 8 for spider, 6 for insect, and overlapping closed-part bounds.
  Sasquatch fur tuft bases sit inside the upper torso; alien halo orbs attach
  with a thin stalk and eye positions scale by `Builder::ellipsoid_extent`;
  spider, insect and bird legs settle real vertices with
  `Builder::settle_y_since`; the bird tail anchors with `ellipsoid_extent`.
  `sea_life_plant_bases_and_keep_parts_attached` checks `coral`, `shell`,
  `spiral_shell`, `fish`, `octopus` and `squid` over 26 seeds at Low and High:
  at least 1 planted part for coral, shells and fish, 8 for octopus arms, 2
  for squid tentacles, and overlapping closed-part bounds (one closed part is
  attached by definition). The fish tail base anchors with
  `Builder::ellipsoid_extent`; octopus arms end on a shared ground line and
  settle real vertices with `Builder::settle_y_since`.
  `plants_trees_and_fungi_plant_bases_and_keep_parts_attached` checks `plant`,
  `fern`, `bushy_tree`, `leafy_tree`, `pine` and `mushroom` over 26 seeds at
  Low and High: at least 1 planted part for plant, trees and pine, 5 for fern
  fronds, 3 for mushroom stems, and overlapping closed-part bounds. Fern
  fronds and mushroom stems settle each frond or mushroom with
  `Builder::settle_y_since` so every base touches the ground. All
  grounded/attachment tests share `CHECK_SEEDS`, `min_max`, `part_bounds`, `boxes_overlap` and
  `check_planted_parts`. The core
  test `every_kind_changes_shape_clearly_with_the_seed` requires at least 3%
  average pairwise change over seeds 0, 1, 2, 7 and 42 for every kind (RMS
  relative to diameter for equal vertex counts, bounds change when part counts
  differ), and at least 1.2% RMS for every same-topology pair.
  `bushy_tree` is the old `tree` (the `tree` id is kept as an alias);
  `leafy_tree` builds a bare trunk with four to six branches, forks and a top
  leader, and grows its foliage as 96 Hair > Leaves guides on branch-end faces
  via `GeneratedAsset { mesh, hair }`/`generate_asset`. Branch count, trunk
  height, branch angles, spread, forks and leaf length, curl, roughness,
  stiffness and tint follow the seed; `leafy_tree_seeds_make_different_trees`
  checks branch count, crown spread and leaf length vary. Furry creatures (`biped`, `biped_sasquatch`, `quadruped`,
  `dog`, `cat`, `bear`, `fox`, `koala`, `capybara`) grow a Hair > Fur coat on
  faces that do not look down at the ground (tiny faces skipped); `carpet` (a
  low shag rug with fringe) grows Fur on its top face. Each generator marks
  eye and nose regions with `Builder::add_bare_spot`; `fur_hair` skips faces
  whose centre is inside a spot and drops roots inside it, keeping faces
  readable. `biped_man`, `biped_woman` and `biped_alien` stay bare; `carpet`
  is the only furnishing/everyday kind with fur. Generated fur settings live
  on the asset's hair layer and pass `check` in Low and High poly.
- Same `kind`, `seed` and `size` must give the same mesh. `size` is clamped to
  0.05..=100 m; unknown kinds and non-finite sizes are refused. Results sit on
  the ground (lowest point at y = 0), use closed outward components and pass
  `simp_core::check::check` with their generated hair before they are returned.
- `mesh.generate` is additive: it builds the requested shape (closed parts,
  existing geometry untouched), places it to the right of the
  current bounds with a gap, merges it into the document and selects the new
  faces as one undo step. Generated hair (Leafy Tree foliage, or the Fur coat
  of furry creatures and carpet) installs with its settings when the hair
  layer is empty, or appends its guides to a populated layer of the same hair
  model keeping that layer's settings (up to 1024 guides); a populated layer
  of another model is refused so the generated hair keeps its model, and the
  document and history stay unchanged. On an
  empty document it replaces the hair layer, and it moves with the mesh
  offset. Existing hair, mask, paint, rig, pose and keyframe
  paths stay: old mask values are kept and new vertices start at 0, new
  vertices weight to the root bone when a rig exists, and new faces are packed
  into free atlas cells of their own (with margins around old charts when they
  fit; small atlases fall back to tighter margins and smaller cells, down to
  1x1 px, and 64 px atlases can leave little or no margin around old charts)
  while old face UVs, layer pixels and covered texels stay identical. If the
  atlas has no free space for every new face, generation fails and changes
  nothing. The live
  tessellation preview resets. On an empty document it
  behaves as before. Keep the docs metadata enum in
  `crates/simp-tools/src/docs.rs` in sync with `generate::KINDS`.
- App: clicking Generate from the panel or `Generate…` on the start screen
  opens the focused Generator panel (only Generator is shown); N, a mode
  change or selecting another tool restores the full panel. `generator_ui.rs`
  has a category dropdown (12 categories: `Plants`, `Trees`, `Fungi`,
  `Sea life`, `Creatures`, `Platforms`, `Rocks & minerals`, `Tools`,
  `Buildings`, `Office`, `Building interior`, `Everyday items`), a second
  type dropdown listing that category's types (subtype kinds stay out), an
  optional third subtype dropdown for grouped types (Biped: Generic, Man,
  Woman, Sasquatch, Alien; Quadruped: Generic, Dog, Cat, Bear, Fox, Koala,
  Capybara, Snake), then a u32 seed field with a `Random` button, a size field
  (0.05..=100 m), an `Auto random seed` checkbox (off by default) and
  Generate. Changing category selects its first type and subtype. When Auto
  random seed is on, Generate picks a fresh seed; when off, Generate repeats
  the visible seed. Generate sends the concrete kind, seed and size through
  `App::run("mesh.generate", ...)`; it frames the view on success. Hints use
  the right article. The category, type, subtype, seed and size rows share one
  label column as wide as `category`, so all controls start at the same x
  position. On the empty-document screen, the `Generate…` button opens the
  focused panel. Every control uses `hover_hint`/`menu_hint`. App tests cover
  category/type/subtype dropdown selection (creature → quadruped → koala,
  biped → alien, tools hides the subtype row), seed/size clamping, Random,
  auto seed, additive placement, undo, focused panel, first-run entry,
  720×480 fit, the subtype row fitting at 720×480 and in the 390×844 compact
  bottom sheet, hint wording and generating a bird;
  `cloth_and_hair_tools_show_shelf_options_and_click_objects` also selects the
  Fur model in the Hair shelf and grows fur with it; `hair_mode_has_rail_shelf_and_panel_controls`
  opens the right-panel Hair model menu, picks Fur and switches back to Strands.

## Smoothing and tessellation

- Shading lives on `Mesh` (`shade_angle_deg`, per-edge `sharp_edges`/`smooth_edges`); `Mesh::to_triangles` and `bake::bake` use `smooth::normals::corner_normals`. `try_to_triangles` stays flat-normal ear-clipping.
- Catmull-Clark (`smooth::subdivide*`) supports levels 0–3 whole or face selection; `Document.tessellation` is a live preview over the editable cage. Export, `simp check` and `Document::effective_mesh` bake it; `mesh.tessellate` bakes by default, `bake:false` sets the preview. New primitives/imports clear preview; `.simp` persists shading and preview fields; undo history includes preview state.
- App: `Tab` swaps cage/surface for the preview (handle before widget focus in `hotkeys`), right panel has shading/bevel/tessellation controls and cost readout. Sculpt mode has all six M4 brushes with radius, strength, falloff, X/Y/Z symmetry, mask paint/erase and Clear mask; each stroke commits through `sculpt.stroke`/`sculpt.mask` as one undo step (see `## Sculpt (M4)` below). Paint mode adds M5 auto unwrap, a UV Editor that shows the active channel texture and takes direct UV painting, 4-channel 3-layer painting and height view (see `## Paint (M5)` below).
- Bevel `profile` is 0..=1: 0.25 flat chamfer, 0.5 circular arc at right angles, lower concave, higher convex. `mesh::ops` holds the profile constants; `mesh.bevel` defaults `profile` to 0.5, and the panel and rail send it. Multi-row corner caps are triangle fans so curved bevels stay planar and check-clean.
- Live bevel preview: changing `Bevel width`/`segments`/`profile` with selected edges calls `Document::preview_bevel` (shared `check_bevel`/`bevel_checked` validation and op on a cage copy, no document/history change) and stores `BevelPreview::{Ready, Refused}` in `App`. `preview_source`/`upload_mesh` draw the preview over tessellation/cage, skip the hidden tessellation preview, and the panel shows the face cost or error (Apply disabled on error); `Apply bevel` or rail `Bevel` commits via `mesh.bevel` as one undo step. `Cancel preview`, `Escape`, viewport press/click, selection/tool/mode changes, tessellation/cage changes and successful commands clear the preview; pickers keep it until a file is chosen. Save/export/autosave wait while a preview is active. It is app-only and never saved.

## Sculpt (M4)

- `crates/simp-core/src/sculpt/mod.rs`: fixed-topology `stroke` and `paint_mask`. Brushes are Draw (`invert` pulls in), Grab (`dab.drag`), Smooth (weighted Taubin), Flatten, Pinch and Crease (`invert` raises). Falloff reuses `simp_core::hair::Falloff`; weight = falloff × strength × pressure × soft-selection ring × (1 − mask). Symmetry mirrors dabs across object X/Y/Z and snaps coordinates to 1e-5; mirrored copies apply from one base snapshot and average overlap so both halves match. Soft selection accepts selected verts or faces: selected verts get 1, unselected neighbours get a falloff ring over `radius`.
- `Document.mask` is a per-vertex `Vec<f32>` in 0..=1 (empty = unmasked); `edit_mask` records one history step, `edit` preserves a same-length mask and clears stale masks on topology changes, `replace` clears it, and `.simp` stores optional `mask` via `with_mask`/`load_with_sculpt` (app autosave also writes it).
- Commands: `sculpt.stroke` (`brush`, `radius` 0.02..=2.0 default 0.25, `strength` 0..=1 default 0.5, `falloff`, `symmetry` object/list, `invert`, non-empty `dabs` with `point`/`drag`/`pressure`) and `sculpt.mask` (`clear`, `mode` paint/erase, same brush settings, `dabs`; `clear: true` ignores dabs and requires a mesh). Refused calls leave mesh/mask/history unchanged.
- App Sculpt mode: raycasts the surface under the pointer, samples and raycasts the pointer path, and places dabs every `0.3 × radius` (Grab uses one dab with drag vector). Pen pressure comes from `egui::Event::Touch.force` and persists between touch events (resets on touch end or mouse press); mouse uses 1.0. Ctrl pulls in/erases and Shift smooths while Draw is active. The stroke replays through the command on release so one undo step is recorded by `Document::edit`/`edit_mask`; unchanged strokes add no history. `Escape` closes an open popup first, then clears overlays, then clears the Sculpt selection with no undo step. Mask is shown as a dark face overlay; Clear mask is disabled when unmasked. Mirrored mask copies are averaged so a symmetry-plane dab paints once. Every shelf control uses `hover_hint`/`menu_hint` and has hover tests; shelf wraps and fits at 720 px. The manual warns that strongly sculpted non-planar quads can fail `simp check` planarity.
- No remesh: brushes never change vertex/edge/face counts; the manual says to subdivide first (`mesh.tessellate` with `bake: true`). Tests: core sculpt unit tests, tools registry tests (all brushes, topology, one-step undo, mask/block/clear/erase/roundtrip, bad input, symmetry, soft selection), app viewport/undo/mask overlay/save-autosave/Escape/hover/720 tests.

## Paint (M5)

- `crates/simp-core/src/paint/mod.rs`: `Paint` holds a shared `Arc<SharedUv>` (`UvLayout { faces, corner_verts }` plus a unique layout version; clones and sync snapshots share one allocation, `shares_uv` is a pointer check, equality falls back to contents), 6 channels (`Base`, `Roughness`, `Metalness`, `Height`, `Occlusion`, `Emissive`), 3 lazy layers per channel (`Arc<Vec<u8>>` RGBA, empty = transparent; coverage `res*res` in a shared `Arc<CoverageMask>` of bytes plus a unique `coverage_version`, so mask and version always change together, cached painted-texel count; `CoverageCache` matches entries by shared UV pointer; `shares_layout` checks the shared UV pointer and coverage version, `snapshot_matches` is the cheap app sync check over layout, mask version, layer metadata, shared pixel buffers and Vector source), resolution 64..=2048 (default 1024), blend modes Normal/Multiply/Add/Overlay/Erase and per-layer opacity 0..=1. `Paint::unwrap` runs xatlas-rs-v2, builds the face lookup and triangulation in one pass, maps output vertices to face corners by vertex id, rejects a face split across UV charts, normalizes texel UVs, and rasterizes coverage with triangle UV winding. `point_at_uv(mesh, uv)` is the inverse of `uv_at_point` (first face whose UV triangle contains the point, with interpolated 3D point; rejects gaps, out-of-range and non-finite UVs) and `uv_triangles` triangulates the UV faces for drawing (core round-trip tests cover cube face centres, UV corners and cylinder n-gon caps). `Channel::is_color` marks Base and Emissive (colour channels); defaults are Base `#ced7e5`, Roughness 0.65, Metalness 0, Height 128, Occlusion 255 and Emissive `#000000`; `from_meta` also loads legacy 4-channel metadata with empty default Occlusion and Emissive stacks (new saves write 18 layers). `stroke` and `fill` write layer pixels (height `invert` lowers; other scalar channels ignore it); `mirror` copies across U/V; `composite` bleeds uncovered texels 4 px outward; both `composite` and `preview_rgba(channel, side)` use one private `blended_pixel` layer loop, and the preview samples at a smaller side for the UV Editor without the padding pass; a core parity test compares preview and composite pixels on covered texels across blend modes, opacity and all six channels. `normal_rgba` bakes height to a glTF/OpenGL +Y-up normal map (strength 8.0, flat `128,128,255`); `surface_rgba` packs roughness/metalness/height/occlusion for the viewport and `metallic_roughness_rgba` packs glTF metallic-roughness for export. `validate(mesh)` checks resolution, layer names (1–64 chars), layer sizes, opacity, strict corner-vertex UV layout match and finite in-range UVs. Atlas packing helpers (`allocate_new_face_cells`, `floor_sqrt`, `dilate_coverage`, `pack_face_cells`, `face_chart_uvs`) live in `crates/simp-core/src/paint/atlas.rs`; `paint/mod.rs` calls them.
- Save/load: unpainted `.simp` stays JSON (`VERSION` 1); painted files use the stored ZIP container `crates/simp-core/src/io/zip.rs` (`doc.json`, `meta.json`, `tex/<channel>/<layer>.png`, CRC32 checked) through `DocFile::save_with_paint` / `load_with_paint` (6-tuple, `PaintedParts`). JSON is compact (no pretty printing), `DocWithPaint` serializes the document without cloning it, saves validate before opening the temp file, and `save_with_paint` streams entries into the file one at a time (pixel layer PNGs through crate-private `Paint::layer_png`). Bare JSON carrying paint metadata is refused. `save()` refuses paint metadata; `save_with_paint` on inactive paint writes plain JSON. `Document.paint` is in history snapshots (`edit_paint`, `record_drag_with_paint`); topology changes clear paint, selection/geometry-only edits keep it, undo restores it.
- Commands: `paint.unwrap` (`resolution`), `paint.set` (`channel`, `layer`, `name`, `blend`, `opacity`), `paint.stroke` (`channel`, `layer`, `color` #rrggbb default `#ced7e5`, `value`, `radius`, `hardness`, `flow`, `opacity`, `erase`, `invert`, non-empty `dabs` with `uv`/`pressure`), `paint.fill` (`channel`, `layer`, `color`, `value`, `erase`, `invert`, optional `uv` island point; no `uv` fills all covered texels), `paint.clear` (optional `channel`; no channel clears all), `paint.mirror` (`channel`, `layer`, `axis` u|v). All six paint commands go through `edit_paint`; refused calls leave state and history unchanged and no-op calls add no history.
- Export/check: `bake_with_paint` returns optional `BakedPaint { resolution, base, metallic_roughness, normal, occlusion, emissive }`; `BakedPaint::orm_rgba` packs R occlusion (255 when absent), G roughness, B metalness, A 255. GLB embeds PNG images, textures/sampler, `TEXCOORD_0` and VEC4 `TANGENT` (per-vertex +U tangent, bitangent `cross(N,T)·w` along −V); normal maps use glTF/OpenGL +Y up (green rises toward the image top). With painted occlusion the metallic-roughness image is ORM and `occlusionTexture` points at the same texture; with painted emissive GLB adds an sRGB emissive PNG, `emissiveTexture` and `emissiveFactor: [1, 1, 1]` (without either channel it keeps the 3 images). OBJ writes `vt`, `map_Kd`/`norm`/`map_Pr`/`map_Pm` and sibling PNGs named `<stem>_base_color.png`, `<stem>_normal.png`, etc. from the baked maps (`<stem>` is the OBJ file stem, spaces replaced by `_`); painted emissive adds `map_Ke` and `<stem>_emissive.png`, and OBJ has no occlusion map. `save_with_paint` validates paint against the mesh and stores `doc.json`, `meta.json` (units metres, app version, timestamps), `preview.png` (256 px base thumbnail) and `tex/<channel>/<layer>.png`. `io.export` refuses paint when the tessellation preview differs from the cage and tells the user to set the preview to 0 (baking clears paint). `check_with_paint_on(mesh, hair, paint, paint_mesh)` validates paint against the cage (`paint_mesh`) while checking displayed mesh counts; `check_with_paint` delegates with the same mesh. `tools/bevy_glb_check/run.sh` is the repeatable headless Bevy 0.20.1 check for painted GLB exports (33 checks: exact fixture counts, metre size, textures and all-face pixels, UVs, tangents, face colours, bump direction); it is outside the root workspace.
- App Vector Paint UI also lives in `crates/simp-app/src/paint_ui.rs`: first-open Pixel/Vector chooser (`request_mode`; Paint tab and Paint mode hotkeys call it, Cancel/Escape/backdrop leaves mode Unset and stays out of Paint); `VectorTool`, `VectorShapeKind`, `VectorGradientKind`, `VectorDrag`; Vector shelf/rail; Shape click adds one shape, Brush drag batches separate stamps within limits as one undo step, Gradient adds a gradient shape, Select picks then translates, Erase picks then removes, Pick samples the composite and calls `paint.shape.pick`, and Escape cancels a live drag before any command. Live drags keep the document unchanged; the model viewport previews through `Paint::vector_preview_at` at ≤256 px and the UV Editor previews through `Paint::preview_rgba` at panel resolution. Release sends one command. Geometry is clamped to 0..1, Vector UV Editor input starts on an island, Brush and Select drag samples must stay on a UV island, and the UV Editor preview cache key includes mode, layer channel and Vector source fingerprint. Tests cover chooser/exclusivity, all six tools and live previews, Clear/layers, fit and hints at 720×480 and 390×844, model viewport, shelf shapes/sizes/opacity, shortcuts/rail labels, UV channel and shape-edit refresh, island-only Brush/Select drags, odd polygon edge placement and the layer-channel hash.
- App Paint UI lives in `crates/simp-app/src/paint_ui.rs`: `PaintTool` holds its rail metadata (name, hit, status, action, hint); `PaintUi` holds the tool, channel, brush settings, active drag, opacity snapshot, UV hover point, live UV preview, cached UV Editor texture (sampled at panel size with `Paint::preview_rgba`, invalidated by a lightweight UV/layer/opacity/blend fingerprint plus active live dab count so live dabs keep their layer buffer in place and still refresh the preview) and demo timing (settings and demo timing used only in the module are private, with `has_live_edit`, `is_demo`, `record_live_frame` and `live_mean` methods); `PaintDrag` records the stroke options, dabs and whether it started in the UV Editor; `PaintGpuSync` holds the uploaded paint, `matches_shown` and `live` flags, and computes `matches_shown` from paint and mesh; `upload_paint` and `sync_paint_after_mesh_upload` use `Paint::snapshot_matches` so app sync does not deep-compare UV or coverage data, and `uv_preview_key` uses `uv_version()` instead of walking UV faces. `App` methods there draw the shelf/rail/panel controls and the Paint-only `UV Editor` panel (active-channel preview texture, grid, UV outlines, hovered u/v readout, brush ring or pointer circle), handle viewport and UV Editor input (Brush/Erase drags and Fill/Pick clicks in UV space on islands; a gap click shows `paint: no UV island under pointer`; live dabs update both the GPU viewport and the UV Editor preview, and release commits one `paint.stroke` or `paint.fill` command and one undo step), draw the round model marker for the hovered UV island (solid amber when visible; dashed muted ring with a `hidden` readout when depth-tested behind nearer geometry; `paint_uv_marker` exposes its screen position for tests), run live GPU dabs and composite updates, and sync or restore the viewport paint textures. Escape, undo/redo and selecting a Paint tool cancel a live stroke or opacity drag; `paint_ready` is shared with `upload_mesh`. Live Xvfb checks confirmed that a configured Paint Fill shortcut pressed mid-stroke clears the live dab, and Escape pressed mid layer-opacity drag restores the GPU composite and opacity field; both return to the document state with no history change; hovering a visible island in the UV Editor showed the solid round marker on the model, a hidden island showed the dashed muted marker with a `hidden` readout, and gaps cleared the marker. App tests `paint_works_in_the_uv_editor_for_brush_fill_pick_erase_and_gaps` and `paint_live_strokes_show_in_the_uv_editor_from_faces_and_the_map` cover direct UV Editor painting, undo, picking, erasing, gap status and live preview from both the faces and the UV Editor; `preview_rgba` has a core test.
- Renderer/app: `TriMesh.uvs` drives a vertex UV attribute; viewport has a group-1 paint bind group (base and emissive stored as `Rgba8Unorm` and decoded from sRGB in `viewport.wgsl` so the GL backend needs no view formats; linear surface roughness/metalness/height/occlusion texture with occlusion in alpha; sampler), `Globals.params` (`has_paint`, `height_view`), derivative-tangent bump shading from height, ambient light scaled by occlusion, added decoded emissive light and a grayscale height view. `Viewport::set_paint` keeps 18 premultiplied RGBA8 layer slices in one texture array (19 slices allocated, 18 used, so wgpu-hal GLES keeps the square array a 2D array; Pixel paint only since 2026-12-28; Vector paint allocates no layer array and has the default-off `set_vector_base_shader` Vector Base shader prototype, see "Vector paint status"), an R8 coverage mask and base/surface/emissive composite textures for the current paint size (89 MB at 1k for Pixel paint; dropped when paint is inactive, resized or switched to Vector), reuses them across syncs and skips layers whose CPU pixels did not change. Coverage uploads and layout/coverage change checks use the shared UV layout pointer and `coverage_version` (stored as `uploaded_coverage_version`, with no stored coverage copy) instead of deep comparisons. Live painting has a GPU pass: `Viewport::paint_dabs` renders instanced dab quads (`paint_dab.wgsl`) into the active layer with premultiplied one/one-minus-source-alpha over blending or zero/one-minus-source-alpha erase blending, then runs a scissored composite pass (`paint_composite.wgsl`) over the dab box plus 4 px only, matching the CPU layer blend math and using a radius-4 covered-neighbour average for padding. It tracks the dab rectangle per layer slot in `PixelLayersGpu.live_rects`. On Pixel brush release, `set_paint` calls `sync_live_pixel_region`: it uploads only those dab rectangles plus the 4 px padding ring from the CPU layer (premultiplied, rows padded to 256 bytes), recomposites just their rectangle on the GPU, and marks the new CPU pixels as uploaded. The CPU `doc.paint` copy stays the source for the UV preview, undo and saves, not for the viewport re-upload after a live dab. The viewport keeps the GPU composite and its padding approximation; a cancel recomposites the old dab rectangle on the GPU, so covered texels match the old CPU composite within GPU tolerance but padding-ring texels keep the GPU average instead of the CPU bleed. A `live_composite_full` flag is set by `update_paint_composite`; if another layer, layer metadata, UV layout or coverage changed, or `live_composite_full` is set, `set_paint` falls back to the full path and restores exact CPU composites. The composite pass binds the layer texture array and coverage as two textures, staying under the 16-sampled-texture stage limit. `Viewport::update_paint_composite` updates the blend/opacity uniforms and runs one full-screen GPU composite draw per layer-opacity drag move; release syncs one exact CPU composite. The app's `PaintDrag` records dabs, draws each fresh batch on the GPU, and on release replays all dabs through `paint.stroke` (one undo step); `Escape`, undo/redo, and failed or no-op commits cancel the live drag and partial-sync the old layer region back. Paint commands that keep the UV layout (`id.starts_with("paint.")` and unchanged `Paint::uv_version()`, e.g. `paint.stroke`, `fill`, `clear`, `mirror`, `set`, `mode`, `shape.*`) call `refresh_paint_only` and `sync_paint_only`: they skip `upload_mesh`, so the mesh report, GPU vertex/index buffers and paint UV list are reused, and only the paint textures sync; `paint.unwrap` or any paint command that replaces the UV layout keeps the full refresh, and an active bevel preview falls back to the full refresh so the preview clears. `refresh_paint_only` marks the document dirty only when `Document::revision()` changed, so read-only `paint.shape.pick` and no-op paint edits leave the dirty flag alone. App test `paint_only_commands_reuse_the_mesh_buffers_and_uv_list` checks every paint command, unwrap rebuilds the mesh and UV list, paint commands leave the upload counts unchanged and keep the GPU paint sync matching, read-only pick leaves the dirty flag and revision alone, stale Vector selection clears on remove and clear, a failed command changes nothing, a bevel preview falls back to the full refresh, and a mesh command still rebuilds the buffers. Renderer tests: `live_pixel_dab_commit_and_cancel_sync_only_the_dab_region` (commits and then reverts to the old paint; checks exact layer bytes, covered CPU tolerance, untouched outside texels), `live_dab_commit_uploads_only_the_dab_rectangle` (also reads the layer slice to prove a far CPU layer change was not uploaded before a full sync), `live_dab_falls_back_to_a_full_sync_when_another_layer_changed`, and `live_dab_falls_back_to_full_sync_on_metadata_or_full_composite`. App Paint mode shows the cage; rail has Brush/Fill/Erase/Pick, shelf has channel, colour/value, size/hardness/flow/opacity, invert (disabled unless Height), layer, height view and unwrap; right panel has resolution/unwrap, layer chips, blend menu, layer opacity (live GPU composite, one undo step), fill/clear/mirror buttons. Paint mode also has a separate right-side UV Editor panel between the viewport and the right panel; it shows the active channel texture and takes the same Brush, Erase, Fill and Pick tools directly in UV space, with a live preview of strokes started on the model or in the UV Editor. Hovering its unwrapped islands draws a round amber marker on the model at the matching face point (a dashed muted ring when the point is hidden behind the model). Height view only applies in Paint mode. Brush and Erase drags sample the pointer path, raycast each sample on the model (or map panel samples directly to UV) and place dabs every `0.25 × radius` in UV space. Fill and Pick act on click on the model or in the UV Editor (Fill passes `invert`); Pick samples the composite base colour. `--demo-paint` enters Paint mode and scripts live strokes for screenshots/timing, printing live frame time and RSS with `--frames`. Every control uses `hover_hint`/`menu_hint` and has hover tests. Renderer tests compare GPU dabs (base, erase, height, multiply layer) to CPU strokes, check the composite update stays inside the dab box + padding, check restore, and compare the full GPU composite against the CPU for all five blend modes, an opacity-only update, and scalar invert; app tests cover Escape, tool change and undo cancelling a live stroke, preview pixel restore after cancel, live preview refresh when a dab repaints covered texels, and the shared stroke/click dispatch for the model and UV Editor. Measured live frames: Xvfb llvmpipe GL 1280×800 18.47 ms (54 fps), 232.5 MB RSS / 244.1 MB peak with the 256 px UV Editor preview and lightweight cache key (22.80 ms before the cache-key fix; 53.17 ms with a full 1k preview; earlier 19.26 ms run without the UV texture); RX 550 Vulkan 1280×749 offscreen viewport-only benchmark (3 dabs/frame, no egui or present) 3.13 ms live vs 2.35 ms render-only, 117 MB RSS / 135 MB peak; no hardware full-app frame time yet. Checked in the Khronos glTF Sample Viewer and Bevy 0.15.3: a 1 m painted cube loads at 1×1×1 m, face colours/UVs and roughness/metalness match, validator 0 errors/0 warnings with missing-tangent ignoring off; fixed the green-flipped normal map and added GLB `TANGENT`. Workspace has 643 tests.

## Browser demo (WebAssembly)

- Request: reuse the desktop editor code in a browser demo compiled to
  WebAssembly, with a small generator set, and let the browser handle its own
  file browser. The web build is `simp-app` on `wasm32-unknown-unknown` with
  `eframe::WebRunner` in `crates/simp-app/src/web.rs`; the page lives in `web/`
  (`index.html`, `style.css`, `index.js`, `favicon.ico`, loading/error overlay,
  canvas `#simp-canvas`, plus `_headers`) and `packaging/build-web.sh` writes
  `dist/web/` (`index.html`, `style.css`, `index.js`, `favicon.ico`, `_headers`,
  `README.md`, `pkg/simp_app.js`, `pkg/simp_app_bg.wasm`, bindgen snippets). The root
  `freebuff-site.json` manifest and `packaging/web-worker.js` static-asset
  worker make the project deployable from Freebuff Sites; the build runs
  `packaging/check-web-deploy.py` to check the manifest, worker, public files
  and asset limits. The Freebuff site ID is kept in `freebuff-site-id.txt`;
  Preview `https://simp-browser-demo-qc2cik-preview.freebuff.site` serves the
  `dist/web` build rebuilt and published on 2026-12-29 with the WebGL 2 Vector
  Base shader fix and `favicon.ico` (9 public files, 13.28 MiB, deploy check
  ok; wasm unchanged 13,720,557 bytes, sha256
  `889fabacb4a7b3e7751606211f0ef7561513933cd2749731e9455ea260a201a6`;
  `favicon.ico` 6,558 bytes, `image/vnd.microsoft.icon`, sha256
  `308bc44dd24d787e133a6538ddaf11c59c5f67116f77e4dc8adbf8b6da58e979`;
  deployed_at `2026-12-29T04:56:01.491Z`, operation
  `a76a608b-3c0f-4839-b904-61b877094b17`, requestId
  `simp-web-20261229-preview-favicon`) and Production is unpublished.
  `smoke-web.py` (82 `ok:` checks) passes against the local build and the live
  Preview; `packaging/check-web-live.py` passes after the deploy (all 6 other
  served files including `favicon.ico` match `dist/web`). Chrome 159 (Flatpak)
  loaded the live Preview on 2026-12-29, requested `favicon.ico` (HTTP 200),
  and logged no page console errors, uncaught exceptions, log errors or failed
  responses; the earlier favicon 404 is gone. Chrome 159
  (Flatpak) also passed the live Preview Vector Base flow on 2026-12-29:
  WebGL 2 (ANGLE/AMD RADV), Settings GPU Base shader on, reload and reopen
  (3,201/3,201/3,200 green pixels, setting kept, no page console errors).
  Chrome also opened the saved Vector model `shots/rocket_snail_v3.simp` on
  the live Preview on 2026-12-29 with the GPU Base shader off, on and off
  again: 36,004 colored viewport pixels each time, identical viewport pixels
  and no page console errors (only the favicon 404 and GL ReadPixels driver
  messages; 1,754 Base shapes, max 29 per 16 px tile under the 64 cap).
  After a publish, `packaging/check-web-live.py` checks every served file in
  `dist/web` (except the `_headers` config) byte for byte, the WASM MIME
  type/size/hash, and `_headers` values on every response (ignoring only
  Cloudflare's injected analytics script); `packaging/test_check_web_live.py`
  tests it (8 tests).
  `packaging/README-web.md` is the run/serve/deploy and differences note. Serve `dist/web/` over HTTP (`python3 -m
  http.server`); `file://` and browsers without WebGPU/WebGL 2 show the startup
  error. `packaging/smoke-web.py` repeats the browser smoke check: it serves
  `dist/web/` on a private `127.0.0.1` port, starts a private Xvfb display and
  Firefox profile, installs in-page picker/handle/download stand-ins, and
  checks Open, Save overwrite, Save As handle switching/keeping, the file
  input/download fallback with pickers removed, the settings reload, the fixed
  Delete key (Del row hint and selected-face deletion), the Cloth rail tool
  (shelf and open-shell conversion), the Hair rail tool (shelf, cube growth
  and Clear hair), the Animate tools (timeline scrub of a rotation key, Move
  Bone posing, connected Add Bone, and Edit Bone drag cancellation by a mode
  key or rail click), and browser work recovery (unsaved cube copy in IndexedDB, reload/Restore,
  reload/Discard, a reload proving the copy stays removed, hidden-page,
  immediate reload and real tab-close flush saving an edit made less than
  5 seconds earlier, a painted ZIP restored with its texture after an
  immediate-reload flush, a legacy `localStorage` copy moving to IndexedDB,
  and a 6 MiB raw copy plus legacy precedence and urgent ordering through the
  bridge) through Marionette; the painted immediate-reload check first
  requires the Paint layout to replace Model (at least 20,000 body pixels,
  retrying one missed 3 key), then requires the brush stroke to change at
  least 1,000 central viewport pixels (retrying one dropped drag), so a missed
  mode key or clean document fails as an explicit setup error, not a recovery
  timeout. `--screenshots DIR`, `--keep` and `--web-dir DIR` control output
  and cleanup.
  Compact touch checks (`check_mobile_touch_layout`): the Firefox profile sets
  touch testing prefs (`dom.maxtouchpoints.testing.value` 5,
  `dom.w3c_touch_events.enabled` 1, legacy touch APIs and coarse pointer
  capabilities) and a chrome `userChrome.css` min-width override so
  `WebDriver:SetWindowRect` yields exact 390x844 portrait and 844x390
  landscape inner viewports. Each orientation asserts the exact viewport, a
  full-viewport canvas and coarse touch input (`navigator.maxTouchPoints`,
  `ontouchstart`, `(pointer: coarse)`), then uses `pointerType: "touch"`
  actions to scrub the timeline to the 45 degree pose, touch-drag the panel
  scrollbar to Reset Pose and tap it, and touch-drag the 2 s key dot to 1.5 s
  with a held and dropped screenshot. Saved pose, keys and rig are checked,
  along with touch events and `pointerType: "touch"` pointer events. The
  original window rect is restored in a `finally` block. `--url` needs a
  build with the compact layout; the current live Preview passes all 82
  checks. On 2026-12-22 the smoke click coordinates for
  the full and focused Generator panel, the Animate preset row, the timeline
  bone-row key drag (`ANIMATE_KEY_DRAG_Y`) and the compact portrait/landscape
  Reset Pose and timeline positions were updated to the current layout; the
  smoke then passed all 56 `ok:` checks and 53 screenshots (00-52) against the
  rebuilt local `dist/web`; it passed again after the Fur/carpet rebuild and
  the audit-fix rebuild (56 `ok:` checks, 55 screenshots). On 2026-12-23 the
  smoke was extended to 64 `ok:` checks (55 screenshots) with compact touch
  timeline marker checks in both orientations: tap timeline + Set Marker at
  0.5 s, rename to Stop and add at 1.5 s, touch-drag the Start flag to 0.83 s
  and require snap to frame 20, tap Marker +1f/-1f to frames 21/20, then hold
  a flag drag, press Escape while held, release and require Start stays on
  frame 20. Desktop `ANIMATE_TIMELINE_Y`/`ANIMATE_KEY_DRAG_Y`/`ANIMATE_PRESET_Y`
  (620/613/552) and the compact portrait/landscape scrub, key drag, panel
  Reset Pose and marker row coordinates were updated for the taller marker
  row; portrait status-bar wrapping uses separate first-marker coordinates.
  All touch marker steps passed; the smoke proves the held drag moved Start to
  1.25 s, Escape restored frame 20 while still held, and release kept frame
  20.   On 2026-12-23 a red on-screen `Cancel` control was added at the bottom
  right of the timeline, below the marker flag band, while a marker drag is
  active: releasing the pointer on it or tapping it with a second finger
  cancels the drag; it also has a hover hint and a hit-list entry. `web/index.js`
  tracks the primary pointer and handles browser `pointercancel`/`touchcancel`
  (matching the active touch id) by calling exported `simp_pointer_cancel`
  (`App::cancel_browser_pointer_interruption`, same restore path as Escape,
  works without keyboard focus) and dispatching a synthetic pointerup to
  release egui; `timeline_pointer_cancelled` stays set until all touches and
  pointers are up; its `lastTouch` id is cleared at gesture end so a new
  gesture cannot reuse a stale touch id. `handle_shortcuts` and the browser
  interruption share `cancel_pointer_edit_with_status`. The smoke was
  extended to 74 `ok:` checks and 57 screenshots: held drag released on
  Cancel, second-finger tap on Cancel, DOM `pointercancel` then `touchcancel`
  while held, each with saved held-state proof and later touch taps proving
  input still works, plus a right-end Stop drag from 1.5 s to 1.8 s that must
  commit to frame 43 rather than release on Cancel. Screenshots 53/54 were
  viewed and show the Cancel control below the flag band in both orientations. The Hair check now
  opens the Hair shelf model menu, selects Fur, grows 256 guides and requires
  saved `hair.settings.model == "fur"` before Clear hair.
  Flush check (2026-12-18): after adding a cube and confirming no recovery copy
  exists yet, a simulated `visibilitychange` with `document.hidden` true makes
  the copy appear immediately; a second cube added after reload and reloaded
  at once saves through the real `visibilitychange`/`pagehide`/`beforeunload`
  path; a third cube in a real tab is saved when `WebDriver:CloseWindow`
  closes that tab, and an observer tab reloads and Discard removes each copy.
  Removing `beforeunload` made the Firefox immediate-reload check fail, so all
  three listeners stay.
- Platform gating: `main.rs` declares the desktop `picker` module only with
  `cfg(not(target_arch = "wasm32"))`; on wasm `App` has no `picker` field and
  a small local `PickerPurpose` enum drives browser file flows, while
  `picker_open`/`close_picker` keep shared callers working (no `picker_ui`
  stub; that call and `image_file::decode_image` are desktop-only). CLI/clap,
  native window startup, desktop autosave/backup/recovery, `write_png`,
  `load_document`, `process_memory` and save-shot code stay behind
  `cfg(not(target_arch = "wasm32"))`; `web.rs` is declared only on wasm.
  `web_time::{Duration, Instant}` replace `std::time` on wasm; `clap`, `png` and
  `anyhow` are non-wasm target dependencies. `simp-core` moves
  `xatlas-rs-v2` to non-wasm target dependencies.
- Byte-level document IO shared by browser and desktop: `simp-core::DocFile::to_bytes`
  and `load_with_paint_and_rig_bytes` build/read compact plain JSON or painted
  stored-ZIP bytes; `io/zip.rs::Writer` streams entries to any writer
  (`store_bytes` is a test-only in-memory wrapper), and `save`/`save_with_paint`
  stream to the atomic temp file after validating the document and paint;
  `simp-tools::Document` adds `revision()` (saved-state change counter),
  `file_record`, `to_simp_bytes`, `load_simp_bytes(bytes, label)` and
  `import_glb_bytes`; native `io.save`/`io.load`/`io.import_glb` handlers call
  the same helpers.
- Browser pointer cancellation: `crates/simp-app/src/web.rs` keeps the live
  `App` in thread-local `LIVE_APP` and exports `simp_pointer_cancel`, which
  calls `App::cancel_browser_pointer_interruption` (cancel marker/key/bone/
  paint drags without a keyboard Escape event). `web/index.js` tracks the
  primary pointer and, on `pointercancel` or a matching `touchcancel`, calls
  that export, sends a synthetic pointerup so egui releases its pointer and
  (for pointercancel) a synthetic touchcancel so egui drops the touch state.
- Browser file bridge (`crates/simp-app/src/web.rs`): inline JS opens a
  browser file picker or hidden `<input type=file>` for Open (`.simp`),
  Import GLB (`.glb`) and reference images (`.png,.jpg,.jpeg`). Open uses
  `window.showOpenFilePicker` when present and falls back to the file input;
  Save As uses `window.showSaveFilePicker` when present. Both return the
  chosen file handle directly to `App::web_file_handle: Option<JsValue>`;
  Open sets it only after the document loads and Save As only after the write
  succeeds, so failed/cancelled opens and failed/cancelled Save As keep the
  old handle. Save calls `simp_save_file(name, bytes, false, handle)`, which
  writes through that handle when present (`writeHandle` returns the saved
  handle, or aborts its writable on error and returns an error); without a
  handle it falls back to a Blob download. Save As and Save on an untitled document pass `choose=true`, store
  the new handle on success, and fall back to a download when the picker is
  absent or fails. `simp_save_file` copies the Rust byte slice into a JS
  `Uint8Array` before any `await` (the wasm memory view is not stable across
  awaits). Results return through a thread-local inbox polled by `App::poll_web`:
  `Saved { name, handle }` or `Downloaded { name }` clear the pending save,
  update `doc_path`/`web_file_handle` and clear recovery only when the save's
  `WebSaveState { rev, doc }` still matches `self.doc.revision()` and
  `web_doc_seq` (bumped by Open, GLB import and Restore); edits during a save
  keep the document dirty and its recovery copy, and results for a replaced
  document are ignored. `open_picker` on wasm waits before non-reference
  pickers while a save is pending. `App::run` intercepts
  `io.save`/`io.load`/`io.import_glb` to open browser flows, refuses
  `io.export`/`io.export_impostor` with a status message, and refuses
  `mesh.generate` kinds outside the browser set. Open replaces the document and
  sets `doc_path` to the chosen file name; Save As sets it to the browser's
  saved name; errors show in the status line. No in-app picker, folder memory,
  `.bak` or `.autosave` files on web; browser work recovery uses IndexedDB.
- Browser work recovery: while the document is dirty (untitled documents too)
  and no recovery prompt, bevel preview, save or recovery store is in flight,
  wasm `autosave` (every `AUTOSAVE`, 5 s, and only when
  `web_recovery_saved_rev != self.doc.revision()`) writes compact
  `doc.to_simp_bytes()` through `web::store_recovery(name, bytes, untitled, op)`. The JS bridge copies the
  bytes into JS memory before awaiting and stores one record in IndexedDB
  database `simp` (version 1, object store `recovery`, key `current`) with
  name, UTC timestamp, untitled flag and a raw `Uint8Array` (not base64, so
  large painted models avoid the `localStorage` quota). A promise queue
  (`enqueueRecovery`) serializes store, load and clear operations; failures
  return errors that arrive as `WebMessage::RecoveryStored` /
  `RecoveryCleared`. Startup (`web::start`) awaits `web::load_recovery()` before
  starting eframe and puts the result in thread-local `STARTUP_RECOVERY`;
  `App::start_with` takes it with `web::take_startup_recovery()` into
  `App::web_recovery_offer` (a load error goes in the status line).
  Inline JS `simp_install_recovery_flush(callback)` stores a wasm-bindgen
  closure and listens on `document` `visibilitychange` (when hidden),
  `window` `pagehide` and `window` `beforeunload`; each event calls
  `App::flush_web_recovery` (a handler error is logged to the console).
  `web::start` wraps `App` in `Rc<RefCell<App>>` with a delegating
  `BrowserApp` eframe wrapper and keeps the callback closure in thread-local
  `RECOVERY_FLUSH`. `flush_web_recovery` skips when the document is clean, an
  offer/discard is open, the current revision is already stored, or an urgent
  store for the current revision is in flight; an ordinary autosave in flight
  for the same revision is superseded by an urgent flush. It serializes
  `doc.to_simp_bytes()` through `store_web_recovery(true)` without waiting for
  the 5 s timer. `Document::revision()` bumps only on real saved-state changes
  (edit helpers, drag records, selection and tessellation setters, undo/redo,
  restore, load, GLB import); `refresh` and no-op/read-only commands do not
  bump it; `web_recovery_store_rev` records the in-flight revision,
  `web_recovery_store_urgent` marks an urgent in-flight store, and
  `web_recovery_saved_rev` records a successful store so duplicate hidden/
  pagehide events do not write the same snapshot twice; stale results are
  still ignored by `op`. Inline JS `simp_store_recovery(name, bytes, untitled,
  urgent)` assigns a monotonic op token; an urgent store bypasses the promise
  queue and starts at once, and `withRecoveryStore` skips a queued store or
  delete whose token is older than the latest op, so a flush cannot wait
  behind—or be overwritten by—older autosave/clear work. `beforeunload` stays
  because the immediate-reload smoke check failed without it in Firefox.
  `simp_load_recovery` reads the IDB record, deletes a corrupt record, and if
  no valid record exists moves a legacy `localStorage["simp.recovery.v1"]` copy
  (name, UTC timestamp, untitled flag, base64 bytes) into IndexedDB and removes
  the legacy key. When both copies exist it keeps the newer UTC timestamp (a
  newer legacy copy is migrated to IDB; an older one is removed). `openRecoveryDb`
  drops the cached connection on versionchange/close or a stale transaction so
  the next operation reopens it. `simp_clear_recovery` deletes the IDB record
  and the legacy key. Quota or access errors show `could not save recovery
  copy: …` in the status line or in the modal. `autosave_ui` on wasm shows the
  modal with `Recovery copy time:` and `Restore`/`Discard`; it borrows the offer
  and copies only display strings, not the byte payload.   Restore validates
  through `doc.load_simp_bytes`, marks the document dirty, restores the saved
  name or untitled state (`doc_path`) with `web_file_handle` cleared, reframes,
  and keeps the stored copy until Save or Discard. Restore records
  `web_recovery_saved_rev = self.doc.revision()`, so the restored copy is not
  stored again until the document changes. Discard sets
  `web_recovery_discard` and keeps the modal open until `RecoveryCleared`
  finishes; a failure stays in the modal via `fail_web_recovery`. Escape or a
  backdrop click closes the modal only when it shows an error, so a failed
  Discard or Restore is not a dead end; the copy stays in storage. Discard, a
  successful browser save, a successful Open and GLB import call
  `clear_web_recovery_status`, which clears the offer/store guard and queues a
  clear; a clear failure is appended to the status line. `recovery_prompt_open`
  blocks hotkeys; `web_recovery_store_op` carries the sequence number of the
  in-flight store so stale results are ignored.
- Reference image bytes reuse `image_file::decode_image_bytes` and
  `SheetSource::decode_bytes`, then the shared crop dialog and
  `apply_reference_source`; a cancelled or failed reference pick reopens the
  Import Reference Sheets dialog. Settings text is shared through
  `settings::settings_from_text` / `settings_to_text`; the browser stores the
  JSON in `localStorage` under `simp.settings.v1` and loads it at startup
  through `SettingsStorage::Browser` (`SettingsStorage::File(path)` on desktop,
  `None` in tests without storage). Wasm has no fake `settings.json` path and
  `SETTINGS_FILE` is desktop-only.
- Browser demo feature entries and notes: the browser keeps the entry points
  for features that only run in the Release version, with notes. The Generator
  category, type and subtype combos list every `generate::KINDS` value (type
  menus hide subtype kinds and show their grouped type); `BROWSER_KINDS` is the
  nine wasm kinds (`plant`, `fern`, `bushy_tree`, `leafy_tree`, `pine`,
  `mushroom`, `coral`, `fish`, `octopus`). Missing kinds and missing subtype
  choices stay selected, show `(Release version only)` in the menu and selected
  label,
  a menu hint ending in `Only in the Release version. This is a browser demo.`,
  and a coloured note under the combo when chosen; `kind_available` gates
  `mesh.generate` in `App::run` on wasm with `release_only_status` (`<kind>
  generator is only in the Release version. This is a browser demo.`), so
  Generate keeps the model and Auto random seed leaves the seed alone. The
  command bar still resolves `io.export` and `io.export_impostor`, shows the
  `RELEASE_ONLY_NOTE` const in its preview, and `App::run` refuses them with
  `release_only_status("export")`. Paint's Auto unwrap hint (`UNWRAP_WEB_HINT`)
  and right panel note (`UNWRAP_WEB_NOTE`) say the demo uses box projection and
  full unwrap is only in the Release version. Demo reminders naming more
  generators, exports and full UV unwrap show on the web loading card
  (`#demo-note`), the first-run screen (`BROWSER_FIRST_RUN_SUBTITLE`,
  `BROWSER_FEATURES_NOTE`), the initial status line
  (`BROWSER_INITIAL_STATUS`) and the settings About section.
- Web UV unwrap fallback: `Paint::unwrap` calls `unwrap_xatlas` natively and
  deterministic 6-chart box projection `unwrap_box` on wasm (xatlas C++ needs
  `clang++`, C++ stdlib and threads, which the wasm build lacks); both share
  the face lookup, triangulation, chart splitting, normalization and coverage
  finish. Native test `box_unwrap_covers_every_face_inside_the_atlas` covers
  the fallback.
- Tests/verification: added core test `doc_file_bytes_round_trip_plain_and_painted`,
  app tests `sheet_source_decodes_png_and_jpeg_bytes` and
  `desktop_offers_every_generator_kind` (629 workspace tests). Built
  `dist/web/` with `packaging/build-web.sh` (wasm-bindgen-cli 0.2.130 in
  `target/web-tools`; release wasm ~12 MB). Browser check in Firefox 162
  under Xvfb `:97` with WebGL 2 llvmpipe driven by Marionette: page started
  with no overlay error, `Ctrl+O` with a mocked browser file input opened
  `simp-cube.simp` (cube visible), `Ctrl+Shift+S` saved through a mocked
  `showSaveFilePicker` with status `saved saved-copy.simp`, `Ctrl+S` produced a
  download with status `downloaded saved-copy.simp`; both saved files were byte
  identical to the input and passed native `simp check`. The Generator
  dropdown showed exactly the browser kinds (then six); toggling selection icons
  wrote `simp.settings.v1` to `localStorage` and the choice survived a page
  reload. A painted ZIP `.simp` opened with its red cube, saved through the
  browser save dialog and passed native `simp check` (64 px paint, 1 painted
  layer, 6 UV faces); a reference image pick decoded and opened the crop
  dialog, Apply loaded the front sheet (`loaded front reference: reference.png`),
  and Cancel returned to the Import Reference Sheets dialog with the earlier
  sheet kept (`reference crop cancelled`). An audit pass also drove Import GLB
  (`imported tri.glb`). Headless Firefox had no WebGL 2 on this host, so the
  GUI checks used Xvfb; the file input, save picker and download anchor were
  mocked in the page. `packaging/README-web.md` lists `pkg/snippets/` and
  documents that Save writes through the file handle from Open or Save As and
  falls back to a download when no handle exists. Firefox 162 / Xvfb `:97`
  handle check (mocked pickers and handles): `Ctrl+O` used
  `showOpenFilePicker`; a corrupt second Open kept the first handle; `Ctrl+S`
  overwrote the open handle with no picker or download; `Ctrl+Shift+S` saved
  through a new handle and later `Ctrl+S` overwrote that new handle; a
  cancelled Save As kept the previous handle; after reload with picker APIs
  removed, Open used the file input and Save downloaded the same bytes with
  status `downloaded simp-handle-cube.simp`. Firefox 162 / Xvfb `:97` recovery
  check (isolated X11 window): adding a cube stored a 1179-byte recovery copy
  that updated every 5 s; reload showed `Restore unsaved work`; Restore
  restored the cube, kept the copy and marked it unsaved; reload and Discard
  removed the copy and the next reload showed no prompt; after Restore, `Ctrl+S`
  downloaded `untitled.simp` (1179 bytes) and cleared the copy, and the next
  reload showed no prompt. Audit follow-up: the modal borrows the offer and
  copies only display strings; Restore/Discard take the offer; Save/Open/import
  share `clear_web_recovery_status` with a warning on failure; the unused
  record `version` and wasm `autosave_offer` field are gone. Final Firefox
  check covered a quota error (`could not save recovery copy: QuotaExceededError`
  with the old copy kept), painted ZIP recovery (red cube restored; `doc.json`,
  `preview.png`, texture equal; re-save cleared the copy), invalid-byte Restore
  (error stayed in the modal; Discard still worked) and corrupt-record cleanup.
  fmt, clippy `-D warnings`, 629 tests, rustdoc, native build, wasm check and
  `packaging/build-web.sh` pass; `dist/web` rebuilt. The repeatable
  `packaging/smoke-web.py` script passed against `dist/web` from Firefox 162 /
  private Xvfb with WebGL 2 llvmpipe: it served the folder itself, opened
  `cube.simp` through a mocked file handle, confirmed Save overwrote it without
  a picker or download, Save As switched handles and Save overwrote the new
  handle, cancelled Save As and a failed Open kept the handle, the hidden file
  input Open and Save download fallback matched the cube bytes with pickers
  removed, and the icons-only setting saved, reloaded as on and toggled off.
  Recovery check (2026-12-18): the script also adds a cube to the empty
  document, waits for the IndexedDB record `current` in database `simp` store
  `recovery` (1179-byte raw-byte cube for `untitled.simp`) and confirms the
  legacy `localStorage` key is absent, reloads and clicks Restore (the cube
  returns, the copy keeps its name and untitled flag, and autosave advances
  the timestamp), then reloads and clicks Discard (the IndexedDB record is
  removed, stays removed after another reload, and the editor is empty), and
  seeds a legacy `localStorage` copy `legacy.simp` to check that reload moves
  it to IndexedDB, removes the legacy key, and Discard removes it. It also
  checks a painted 64px ZIP cube opened, painted, saved to IDB, restored with
  its base texture through reload, and discarded, and calls the real inline
  bridge to store/load/verify a 6,291,456-byte raw copy (above the localStorage
  quota) and check legacy timestamp precedence (older legacy copy removed,
  newer legacy copy migrated over IDB). Screenshots 06–08 show the saved copy,
  restored cube and discarded empty editor. The current script runs all these
  IndexedDB recovery checks. `--screenshots`
  captured eight step screenshots (open/save, handle, fallback, settings,
  recovery copy, restored, discarded); `--keep` kept temp logs for inspection
  and the default run cleaned up its server, Xvfb and Firefox. Real-picker check (2026-12-18): Chromium-based
  Google Chrome 157.0.8103.38 (Flatpak; standalone Chromium was not
  installed) on private Xvfb `:92` with private D-Bus,
  `xdg-desktop-portal` and `xdg-desktop-portal-gtk`. Real GTK dialogs from
  `Ctrl+O` and `Ctrl+Shift+S`: Open loaded `cube.simp`; Save As wrote
  `saveas.simp` and `saveas2.simp`; `Ctrl+S` overwrote the Open handle after
  Chrome's `Save changes to cube.simp?` prompt was accepted and overwrote the
  Save As handle without a prompt, with changed selection bytes, no new
  picker (status `saved`), and valid `simp check` output. Scratch files and
  private processes were removed.
- Direct-handle real-Chrome recheck (2026-12-18): repeated the manual real
  picker check on Google Chrome 157.0.8103.38 (Flatpak) under private Xvfb
  `:93` after the direct-handle Save simplification, with private D-Bus/runtime,
  `xdg-desktop-portal-gtk`, `xdg-desktop-portal` and `xdg-document-portal`
  (document portal started first). Real GTK Open loaded `cube.simp`; Save As
  wrote `saveas.simp`; `Ctrl+S` cancelled at Chrome's `Save changes to
  cube.simp?` prompt left the 515-byte file unchanged and kept the open handle
  for a retry that overwrote it (1192 bytes, selection face `[0]`, status
  `saved cube.simp`); `Ctrl+S` then overwrote the Save As file without a prompt
  (face `[3]`) while `cube.simp` stayed face `[0]`; Escape in the Save As
  dialog (`save cancelled`) and Open dialog (`cancelled`) kept the old handle
  and document, and the next `Ctrl+S` still overwrote `saveas.simp`. All saves
  passed `simp check`; no picker opened during Save and no download fell back.
- File-handle Save review smoke (2026-12-18): extended `packaging/smoke-web.py`
  to 26 `ok:` checks and verified it on Firefox 162 / private Xvfb: cancelled
  Open, failed `getFile()` read, rejecting Open picker falling back to the
  hidden file input, failed Save and Save As writes aborting their writable
  and keeping the old handle for retry, editing during a slow save keeping the
  document dirty and its recovery copy while Ctrl+O waits, Open resolving
  during a save keeping the new document and handle, rejecting Save picker
  falling back to a download and clearing the old handle, and Save As download
  fallback without a save picker.
- Demo feature entries check (2026-12-18): extended `packaging/smoke-web.py` to
  27 `ok:` checks, adding a check that the page note says this is a browser
  demo with more generators, exports and full UV unwrap only in the Release
  version; verified on Firefox 162 /
  private Xvfb and inspected the right-panel screenshot (`Browser demo: 6
  low-poly kinds; more are only in the Release version.`). Added native tests
  `browser_demo_keeps_missing_kinds_with_release_only_notes` and
  `release_only_commands_keep_their_command_bar_entry_and_note` (631 workspace
  tests).
- Generator Random seed (2026-12-18): the Generator panel has a `Random` button
  beside the seed field; `GeneratorUi::randomize_seed` mixes clock entropy on
  desktop or `js_sys::Math::random` on wasm and always changes the current
  seed. The seed `DragValue` has a fixed 96 px width so `Random` stays in place
  for ten-digit seeds; size moved to its own row to fit the 260 px panel. Smoke now has 28
  `ok:` checks after clicking Random and Generate twice in the browser and
  requiring two different saved shapes (wasm entropy path); 633 workspace
  tests pass.
- Browser demo notes exercise (2026-12-18): fixed missing Generator kinds in
  the browser so a chosen Release-only kind stays selected (it previously
  reset to Plant on the next frame) and the selected label marks `(Release
  version only)`. Smoke check `check_browser_demo_notes` opens `notes.simp`,
  picks the missing `shell` kind, runs Generate and checks the saved model is
  still the cube, opens the command bar with `io.export` (preview shows
  `RELEASE_ONLY_NOTE`; Enter leaves files, pickers and the cube untouched),
  hovers and clicks the shelf Auto unwrap on the cube and checks the saved
  painted ZIP metadata (resolution 1024, 18 layers) from browser box
  projection, and takes screenshots of the first-run screen (`00`), About
  modal (`09`), missing-kind note/status, export preview/status and Paint
  mode/hint/panel note (renumbered in the 2026-12-19 layout update: category
  and type menus `10`–`11`, missing kind and focused Generator panel `12`–`13`,
  export `14`–`15`, Paint `16`–`18`). Unit tests
  `browser_demo_reminders_cover_generators_exports_and_uv_unwrap` and
  `browser_unwrap_reminders_name_box_projection_and_release_limits` guard the
  reminder text. Smoke now has 32 `ok:` checks and 643 workspace tests pass.
- Browser demo layout update (2026-12-19): rebuilt `dist/web` with the current
  wasm (UI module split and new layout: right panel sections `Object` through
  `SelectionButtons`, focused Generator panel, categorized Generator menus,
  Cloth/Hair rail, fixed Delete `Del`, Settings menu with version-2 saved
  settings, and Animate tools). The wasm is 12,667,193 bytes (sha256
  `cff8d6c7...22ba59a`), 8 public files and 12.26 MiB total. Updated
  `packaging/smoke-web.py`: the Settings cog now opens the modal whose `Icons
  only` checkbox is clicked (version 2 saved and reloaded); the missing-kind
  check selects category `Sea life` then type `Shell` (with screenshots of
  both menus), runs Generate and captures the focused Generator-only panel;
  the generator seed check uses full-panel coordinates for the first Generate
  and focused-panel coordinates after it, and compares the normalized appended
  vertices (old vertices stay unchanged, Random and Auto seed change the
  appended shape, Auto off repeats the visible seed). Renumbered step
  screenshots 10-18. Updated `packaging/README-web.md`: same-layout note,
  category/type generator behavior and focused panel, additive generation,
  Settings version 2 and fixed Delete. Checks: `packaging/build-web.sh` and
  its deploy check (8 public files, 12.26 MiB), `test_check_web_deploy.py`,
  `test_check_web_live.py` and `packaging/smoke-web.py` all pass. The smoke
  check also asserts the focused panel hides Import GLB and Paint mode restores
  the full panel by clicking Import GLB. Nineteen screenshots were captured;
  inspected the Settings modal, category/type menus, missing-kind selection,
  focused Generator panel and Paint panel note. The published Preview was not
  redeployed.
- Browser fixed Delete and rail tools smoke (2026-12-19): extended
  `packaging/smoke-web.py` to 35 `ok:` checks. The check toggles the Settings
  `Icons only` checkbox twice to write its own version-2 settings, then
  asserts `model.cloth` C and `model.hair` H stay and `model.delete` is absent.
  With the Settings modal open it captures the fixed `Del` row hint, clicks
  `Del` and captures that no picker opens (Escape must close the modal so the
  next cube click selects a face), then deletes that face with the physical
  Del key and saves the 5-face result. It clicks the new-layout Cloth rail
  button (50,418 at 1270x735), captures the Cloth shelf, clicks a 5-face open
  shell and saves the 2560 selected cloth faces; undo restores the shell, and
  the shelf `Make cloth` button at (510,657) converts it again. It clicks the
  Hair rail button (50,448), captures the Hair shelf, clicks the cube, saves
  the 256 guides, then clicks the shelf Clear hair button and saves the
  6-face cube with no guides. Screenshots 19-27 cover these states (Del hint,
  Del click, deleted face, Cloth rail, converted shell, shelf Make cloth,
  Hair rail, grown hair and cleared cube); all 35 checks and 28 screenshots
  passed against `dist/web`, and `README-web.md` was updated.
- Browser demo Preview publish (2026-12-19): deployed `freebuff-site.json` to
  the published Preview environment `3fe4d369-aab5-4475-bf77-ea2235961b56`
  (first operation `1c6a5874-fc9d-4afb-8d39-38f27d744243` at 20:06 UTC), then
  extended `packaging/check-web-live.py` to verify every served file and
  redeployed so `/README.md` matches too (final operation
  `31435006-cf4b-4e1c-8aca-31ee14c69e35`, requestId
  `9d4c1ea8-1d3f-4b6a-9c76-93f4a31e6b10`, deployed_at
  `2026-12-19T20:13:48.841Z`); Preview `published: true`, Production stays
  unpublished. The checker passes: live `/` HTML matches `dist/web/index.html`
  with deployment headers, `/pkg/simp_app_bg.wasm` is `application/wasm`,
  12,667,193 bytes, SHA-256
  `cff8d6c76e7f114f81d82ec7389041f6fcd27ea0192d7eb89c025e13722ba59a`, and the
  other five served files match `dist/web` (`README.md`, `index.js`,
  `pkg/simp_app.js`, the snippet `inline0.js`, `style.css`); `/_headers` is
  not served (403/404) as expected because it is the header config file.
  `test_check_web_live.py` now has 7 tests (new
  `test_other_served_files_must_match` covers `index.js` and a nested snippet).
  Added `__pycache__/` to `.gitignore` and removed the stray
  `packaging/__pycache__`. A private Firefox/Xvfb tab loaded the live Preview
  at 1270x735 with no startup error, and inspected screenshots show the new
  layout: rail `Delete (Del)`, `Cloth (C)` and `Hair (H)`, start screen
  shapes plus `Generate…`/`Import`, and the right panel order `Object`,
  `Generator`, `Cloth`, `Hair`. Live screenshots and the temporary script were
  removed.
- Generator alignment and rest-pose field fixes (2026-12-19):
  `generator_ui::controls` reserves a label column equal to the width of
  `category` (`control_label_width`/`control_label`) so category, type, seed
  and size start at the same x; `generator_panel_fits_at_720_px_and_has_hints`
  asserts the dropdown left edges and widths match and the fields align with
  them.   `panel_ui` normalizes zero degrees (`clean_degrees` in
  `sync_pose_euler` and pose edits) and formats angle values with
  `format_pose_angle` so a rest field shows `0°`, never `-0°`; the angle
  `DragValue`s keep `.fixed_decimals(0)` so drags stay whole degrees. Tests
  `pose_angles_never_show_negative_zero`,
  `rest_pose_angle_fields_render_without_negative_zero` (exact `0°` text),
  `rail_click_cancels_a_live_pose_preview` (a 30.4 px drag stays whole-degree)
  and the animate test cover the value and rendered text. Updated
  `packaging/smoke-web.py` click offsets for the aligned dropdowns and wider
  label column (`GENERATOR_TYPE_FROM_RIGHT` and
  `GENERATOR_SHELL_FROM_RIGHT` 132, `GENERATOR_RANDOM_FROM_RIGHT` 56).
  Rebuilt `dist/web` (8 public files; wasm 12,640,604 bytes, sha256
  `483a3681...8027cf`), updated `dist/web/README.md`, and later deployed it to
  Preview at 22:03 UTC (see the checker cleanup entry). Checks: focused cargo
  tests, clippy `-p simp-app --all-targets` with `-D warnings`,
  `cargo fmt --all -- --check`, `./packaging/build-web.sh` with deploy check,
  and `./packaging/smoke-web.py --screenshots /tmp/simp-web-smoke-shots5` (35
  checks, 28 screenshots; inspected 10, 11 and 12) pass; smoke was rerun
  against the final rebuild (35 checks) and passed.
- Live Preview checker cleanup and Preview publish (2026-12-19): simplified
  `packaging/check-web-live.py` (`fetch` returns only headers and body,
  `content_type` helper, one local file map so each file is read once, removed
  the unused status return, dropped non-WASM per-file content-length checks
  and derived the other-file list) while keeping byte-for-byte checks for
  every served file, WASM MIME/size/content-length/SHA-256 and deployment
  headers on every response. `packaging/test_check_web_live.py` (8 tests) now
  writes `_headers` only in the local fixture so its exclusion is exercised,
  checks another file's header failure (`index.js header
  x-content-type-options`) and checks that a missing served file reports HTTP
  404 (`test_missing_served_file_fails`).
  Deployed the rebuilt `dist/web` to Preview (operation
  `645c975e-5d99-4432-b4cb-242394315bcd`, requestId
  `4f8a2c1d-7b3e-4a95-8c16-2d5e9f0b7a34`, deployed_at
  `2026-12-19T22:03:11.464Z`; Preview `published: true`, Production stays
  unpublished). `python3 packaging/check-web-live.py` passes: HTML matches,
  WASM is `application/wasm`, 12,640,604 bytes, SHA-256
  `483a3681...8027cf`, and the other five served files match `dist/web` with
  deployment headers.
- Animate bone drag cancellation smoke (2026-12-19): extended
  `packaging/smoke-web.py` with `check_animate_bone_drag_cancellation` (36
  `ok:` checks total). A rigged cube fixture (one `root` bone head 0,-0.5,0
  tail 0,0.5,0, full influences) opens in Animate, selects Edit Bone, drags the
  tail while keeping the mouse button down, and saves the moved live preview;
  it then cancels with the `1` mode-switch key while the mouse stays down. A
  second fixture cancels the same live drag with a Weight Erase rail pointer
  click. Each scenario saves the rest rig while the pointer is still held and
  again after release, requiring exact rig equality both times. The rail click
  dispatches synthetic canvas/document PointerEvents because WebDriver cannot
  press a second mouse button while the drag is held; key and save actions do
  not call `ReleaseActions` so the held drag stays live, and their module-level
  helpers are shared with the rail-tool check. With `--screenshots`, 28-29
  capture the cancelled mode and rail states.
  Checks: `python3 -m py_compile packaging/smoke-web.py`,
  `./packaging/smoke-web.py --screenshots /tmp/simp-web-smoke-simplify` (36
  `ok:` checks, 30 screenshots; inspected 28-29),
  `python3 packaging/test_check_web_deploy.py`,
  `python3 packaging/test_check_web_live.py`,
  `python3 packaging/check-web-deploy.py`, `python3 packaging/check-web-live.py`,
  docs inventory test, and README copies identical. `packaging/README-web.md`
  and `dist/web/README.md` were left unchanged so the live Preview doc check
  stays green; Preview was not redeployed.
- Web README Animate smoke coverage and Preview redeploy (2026-12-19): updated
  `packaging/README-web.md` (copied to `dist/web/README.md`) to describe the
  Animate Edit Bone drag cancellation smoke check and cancelled screenshots in
  the Smoke test section. Redeployed `freebuff-site.json` to Preview
  (operation `3c4e27dd-110f-4934-b6ac-b0a1850039b6`, requestId
  `0cacb675-cbd7-486d-ac67-6db8d1e54d21`, deployed_at
  `2026-12-19T22:58:17.192Z`; Preview `published: true`, Production stays
  unpublished). `python3 packaging/check-web-live.py` passes with all served
  files matching `dist/web` (including updated `README.md`), WASM
  `application/wasm` 12,640,604 bytes SHA-256 `483a3681...8027cf`, and
  deployment headers; deploy/live checker tests (6 and 8), README copy compare
  and `packaging/check-web-deploy.py` pass.
- Timeline key dragging (2026-12-20): added core `Animation::move_key`
  (`AnimationError::MissingKey`) and registry command `rig.move_key` (nearest
  key within 0.05 s moves to 0..=600 s keeping position/rotation, replaces a
  key at the target, re-evaluates from rest, one undo step). The app timeline
  starts a `TimelineKeyDrag` from a primary press on a dot (within 7 px),
  previews the retimed clip/pose/playhead with grid snapping, highlights the
  selected bone and moving dot with label and guide, commits one `rig.move_key`
  on release and restores animation/pose/playhead on Escape, mode/tool change.
  Empty-track drag still scrubs; playback unchanged. New tests:
  `move_key_retimes_replaces_target_and_reports_missing_keys`,
  `rig_move_key_retimes_evaluates_persists_and_undoes`,
  `animate_key_drag_retimes_snaps_shows_bone_and_undoes`; browser smoke drags
  the 2 s key to a snapped 1.5 s (held screenshot 32) and checks saved rotation.
  Checks: fmt, clippy, workspace tests (699: app 253 + 2 integration, core 343
  + 15 integration, mcp 4, render 13, tools 69), rustdoc, wasm check, native
  build, docs regeneration/inventory (7), browser smoke (45 `ok:` checks, 42
  screenshots 00-41; 32 inspected) pass against rebuilt `dist/web` (8 public
  files, wasm 12,754,511 bytes, sha256 `146d6dd7...e2ea5566`). README copies
  identical. Preview was published after this work (next entry).
  Audit follow-up: `timeline_key_at` now requires the pointer inside the dot
  lane (over the track still scrubs), prefers the selected bone's key when
  dots stack at the same time (presets), draws unselected dots first and the
  moving dot topmost, and shows a hover label `key <bone>: <time> s`; the
  helper also shares timeline x geometry and `timeline_bone_name`. The app
  test now stacks a second keyed bone on the same times and checks selected
  bones win for root and child drags, hover text, Escape and mode-switch
  cancel, and edge presses scrubbing; docs prose and README-web mention
  selected-bone priority on overlapping keys.
- Web Preview publish (2026-12-20): published the current `dist/web` build
  (aligned Generator dropdowns, 0° rest pose fields, Animate timeline key
  dragging, 8 public files, wasm 12,754,511 bytes, sha256 `146d6dd7...e2ea5566`)
  to the published Preview `https://simp-browser-demo-qc2cik-preview.freebuff.site`
  at `2026-12-20T09:17:41.709Z` (operation
  `653a8d4d-3761-4f7f-92b6-412d44159aee`, requestId
  `f7937147-e9f9-41f4-82c8-e31e61aaa1d0`, `published: true`; Production stays
  unpublished). `sites inspect` confirms published; `check-web-live.py` passes
  with HTML, WASM (application/wasm, size/SHA-256) and 5 other files matching
  `dist/web` with headers. Opened the live URL: all assets returned HTTP 200
  and the canvas mounted; the local Browser panel reported no GPU adapter, so
  live rendering was not visually checked there (the same build passed the
  Firefox smoke test).
- Animate timeline, connected bones, Move Bone and audit fixes (2026-12-20):
  added `BoneEditPart::{Head,Tail,Whole}`, `JOINT_EPSILON` (1e-4),
  `Skeleton::is_connected`, `Rig::edit_bone_connected` (connected head/tail/
  whole edits move joined joints and children on a clone before validation)
  and connected auto-bone extremity roots. Pose gained `rotate_bone_world` and
  `translate_bone_world`. `BoneKeyframe`/`BoneKeyFile` store local `rotation`
  (slerp; identity serde default for old files), `set_key_pose`/`sample_pose`
  support rotation, `rig.edit_bone` accepts `connected`/`part` and
  `rig.set_key` accepts Euler XYZ `rotation`. `rig.set_key`, `rig.remove_key`,
  `rig.clear_path` (optional `time`) and `rig.evaluate` rebuild the whole pose
  from rest and reapply remaining paths. `docs/ai` regenerated. App Animate
  rail adds Move Bone (drag turns about posed head, Shift-drag translates, one
  `rig.pose`, cancel restores pre-drag pose) plus rest-skeleton Add/Edit/Remove
  tools with connected joints; shelf timeline adds Play/Pause, Animation time,
  Timeline length, `Timeline` ticks with clickable key dots (select bone and
  exact time), draggable playhead, click/drag scrubbing, looping playback and
  Space toggle. `cancel_pointer_edit` and Escape cancel live Edit/Move/Add
  drags. New tests cover connected edits, world pose rotation, keyed rotation
  save/load, legacy rotation-less files, clear-path child re-solving, timeline
  scrub/key-click/playback, Move Bone deformation and posed rest edits/Escape.
  Checks: fmt, clippy, workspace tests (686), rustdoc, wasm check, native build
  and docs regeneration/inventory pass. Browser smoke is 39 `ok:` checks
  including timeline rotation key, Move Bone and connected Add Bone (33
  screenshots 00-32, inspected 30-32); passes against the final build. Rebuilt
  `dist/web` (8 public files; wasm 12,680,186 bytes, sha256
  `91fbdd27...3a414b12`) and deployed Preview at
  `2026-12-20T00:48:40.941Z` (operation
  `5d28420e-1d4f-488c-b5f8-b0e5d3ed5316`, requestId
  `0d31a75d-0bcc-48e1-9ee1-38e6e842a575`; `published: true`, Production
  unpublished). `check-web-deploy.py`, `check-web-live.py` (all served files,
  WASM MIME/size/SHA-256 and headers) and checker tests (6 and 8) pass.
- Live Preview smoke, rest-pose capture and mobile view check (2026-12-20):
  `packaging/smoke-web.py` gained `--url URL` to drive an already running site
  (skips `--web-dir` validation and its local server; prints `checking live
  URL ...`). `--url` is in the argparse description and module docstring, but
  not yet in `packaging/README-web.md` because `dist/web/README.md` is served
  live and Preview was not republished (the two README copies stay identical).
  Added a rest-pose step at the end of the Animate timeline check: open a
  fresh rigged fixture, press `6`, open the right panel with `N`, drag its
  scrollbar (10 px from right, y 150 to 300), capture `42-animate-rig-rest.png`,
  save and require the fixture rig and identity 0 degree pose, print `ok:
  Animate rest pose panel saved the rest rig with a 0 degree pose`, then
  reload (the displayed `2 bones, pose: rest` and `X/Y/Z 0°` fields were
  confirmed by inspecting screenshot 42). The `30-animate-timeline.png`
  baseline is unchanged because the panel opens after it. Ran
  `python3 packaging/smoke-web.py --url
  https://simp-browser-demo-qc2cik-preview.freebuff.site/ --screenshots
  /tmp/simp-live-smoke-shots2 --timeout 30`: all 46 `ok:` checks and 43
  screenshots (00-42) passed. Inspected 10/11/12 (Generator category/type
  `Sea life`/`Shell` menus share one left edge; missing-kind note), 30
  (timeline), 32 (held drag label `moving root key: 1.50 s`, status
  `moving root key: 1.50 s (snap 0.05 s)`, ring and guide), 33 (saved pose)
  and 42 (`Rig`, `2 bones, pose: rest`, `Pose 1`, `root`, `X 0°`, `Y 0°`,
  `Z 0°`, `Reset Pose`). Mobile view was forced separately in Firefox BiDi
  at CSS 390x844 (portrait) and 844x390 (landscape), DPR 1, iPhone UA. BiDi
  DPR 3 was rejected for layout checks (it changes JS `devicePixelRatio` but
  not the canvas backing size, so egui rendered 3x too large). Touch could
  not be enabled (`navigator.maxTouchPoints` stayed 0, `ontouchstart` false),
  so mobile checks used mouse clicks and drags at phone-sized viewports.
  Portrait: `Sea life`/`Shell` Generate worked (y 305) and focused the
  Generator panel; Rig fields showed `X/Y/Z 0°` after one panel scroll;
  timeline dots at x 15.5 and 373.5 (y 731) were dragged to x 284.0 with the
  held label, snapping to 1.5 s (saved keys 0.0/1.5, rotation kept, rig
  unchanged). Landscape: the type menu overlays the shelf; Generate sat below
  the panel fold and needed 100 px panel scroll, then a click at y 205; Rig
  fields needed three scrolls; timeline dots at x 15.5 and 827.5 (y 301) were
  dragged to x 624.5, snapped to 1.5 s with the held label and kept the rig.
  Shortcomings: no responsive layout. Portrait: the top bar overlaps and
  clips (`Model (1` under Undo/Redo; Sculpt/Paint/Hair/Animate tabs hidden;
  Save and Settings off-screen), the first-run overlay text is clipped by
  the rail/window, the 100 px rail plus 260 px panel leaves 30 px of viewport
  when the panel is open, the Animate shelf is about 145 px tall with wrapped
  labels, and status lines are truncated. Landscape: the right panel is only
  about 233-265 px tall so notes, buttons and Rig fields need scrolling, the
  viewport is about 233 px tall with the panel open, and the type menu
  overlays the shelf. Both: small hit targets (timeline key reach 7 px,
  12 px key lane, 10 px scrollbar, 26 px rail rows) and hover-only hints
  unavailable to touch. No Preview republish; `dist/web` unchanged.
- Browser web rebuild and generator unlock (2026-12-28): `BROWSER_KINDS` now
  has nine kinds with `fish` and `octopus` added, and the Generator panel
  browser note uses the count; `packaging/README-web.md` lists them. Rebuilt
  `dist/web` with the current tree (Vector paint etc.) and updated
  `packaging/smoke-web.py` for the current UI: Pixel paint chooser click,
  measured focused Generator row Y values, Restore keeping the stored copy
  until a selection edit makes autosave refresh it, dragging the Settings
  shortcut-list scrollbar to the fixed Del row, and compact portrait/landscape
  Reset Pose coordinates; added `check_browser_generator_kinds` (selects Sea
  life > Fish and Octopus, generates, and checks the exact seed-0 low-poly
  additions beside the cube: Fish 60 vertices/92 faces, Octopus 194/328). The
  type menu rows are about 24 px apart and short labels only take clicks over
  the label, so after the menu opens it clicks x = width - 200 at y 278 (Fish)
  and y 302 (Octopus); the earlier guessed rows and right-side clicks missed
  Fish and left Coral selected.
  Build/deploy check passes (8 public files, 13.27 MiB; wasm 13,719,661
  bytes, sha256
  `d8a9680de4f1178f45ddbdb0140c17f717ef91cf4cef0c0ad98de8de0a781431`); smoke
  passes 77 `ok:` checks both locally and against the live Preview; Preview
  deployed (operation `c6ec04db-beec-4f78-9a79-02dedb1014a9`, requestId
  `simp-web-20261228-preview-fish-octopus`, deployed_at
  `2026-12-28T17:39:51.218Z`, published true), Production stays unpublished,
  and `check-web-live.py` passes after a first check hit an old cached README
  then matched. `test_check_web_deploy.py` (6 tests) and
  `test_check_web_live.py` (8 tests) pass.
- Browser Vector paint smoke check (2026-12-28): added
  `check_vector_paint_render` to `packaging/smoke-web.py` (now 77 `ok:`
  checks). It opens `vector-paint.simp` (cube), presses N, turns on Generator
  `Paint colors` (x = width - 85, y 263), selects `Vector` (x = width - 105,
  y 285), clicks Generate (y 378), and runs `select.none` from the command bar
  so the selection overlay does not cover the paint. It requires at least
  1,500 green-dominant viewport pixels (3,212 observed on local and live runs;
  the unpainted cube has 0), saves and checks the ZIP has `meta.json`
  `paint_mode: vector`, `vector_version: 1`, resolution 1024, 6 channels/18
  layers, `vector.json` with 100 Base shapes in plant fills
  `#5c9c46`/`#4f6b32`/`#f0c04f`, no `tex/` layer files, and `doc.json`
  `paint_mode: vector` with 76 positions/102 faces; then reloads, reopens the
  saved bytes and again requires the green render (3,211 pixels). New
  screenshots `55-vector-paint.png` and `56-vector-paint-reopened.png` were
  inspected. Full smoke passed 77 checks locally and against the live Preview;
  no site files changed and Preview was not redeployed.
- Browser Paint-mode Vector tools smoke check (2026-12-28): added
  `check_vector_tools_render` to `packaging/smoke-web.py` (now 81 `ok:`
  checks). It opens the cube fixture fresh, presses 3, chooses Vector at
  (w/2 - 41, h/2 + 42), clicks the Vector shelf Auto unwrap button at
  (w - 262, 658), and picks red in the shelf colour swatch (swatch 389, 658;
  popup hue bar 383, 628; saturation/value triangle 636, 352; then clicks the
  blank rail at 10, 300 to close the popup). Two Shape clicks at the cube
  centre make circles #1 and #2 at the same point. Select on rail row
  (53, 129) drags the top circle from (cx, cy) to (cx + 24, cy), moving shape
  #2 while shape #1 stays as the move reference; the 9x9 probe box at
  (cx + 40, cy) stays under 5 red pixels before the drag and must reach at
  least 20 after it. Gradient on row (53, 101) drags (cx + 65, cy - 20) to
  (cx + 95, cy - 20) for shape #3, then Erase on row (53, 157) clicks the
  Gradient centre (cx + 65, cy - 20) to remove #3; measured right after
  Erase before Brush, the centre probe drops from red to under 5 pixels and
  the red viewport count drops by 2,101. Brush on row (53, 73) then drags
  (cx - 40, cy + 60) to (cx + 20, cy + 80) (16-17 stamps across runs) and the
  canvas is hovered at 10, 300 so the cyan tool ring is outside the
  comparison. It requires at least 5,000 red-dominant viewport pixels
  (25,407 local, 26,347 live; 0 before tools) and checks the saved ZIP has
  `paint_mode: vector`, `vector_version: 1`, resolution 1024, 6 channels/18
  layers, `vector.json` with 18-19 Base solid `#f75b49` circles and no
  Gradient (19-20 shapes created, ids 1..max without erased #3; Shape #2 is
  0.051 UV from #1 with the same radius and fill), no `tex/` layer files, and
  unchanged cube geometry (8 positions/6 faces). After reload it reopens the
  saved bytes and requires >=5,000 red pixels in the default Model view
  (25,397 local, 26,334 live), presses 3 to show the Paint/UV Editor layout
  and again requires >=5,000 red pixels (25,398 local, 26,336 live) and at
  least 20 red pixels in the moved-circle probe. Screenshots
  `57-vector-tools.png` and `58-vector-tools-reopened.png` were inspected.
  Full smoke passed 81 checks locally and against the live Preview; no site
  files changed and Preview was not redeployed.
- Browser Preview redeploy (2026-12-29): published the rebuilt `dist/web`
  with the WebGL 2 Vector Base shader fix to Preview (operation
  `e903959c-4627-4b4d-88d9-66c84aa6e2c1`, requestId
  `simp-web-20261229-preview-vector-base-fix`, deployed_at
  `2026-12-29T00:09:20.766Z`, `published: true`); Production stays
  unpublished. `check-web-deploy.py` passes (8 public files, 13.27 MiB, wasm
  13,720,557 bytes, sha256
  `889fabacb4a7b3e7751606211f0ef7561513933cd2749731e9455ea260a201a6`).
  `check-web-live.py` passes: HTML, WASM (`application/wasm`, size/SHA-256)
  and 5 other files match `dist/web` with deployment headers.
  `smoke-web.py --url https://simp-browser-demo-qc2cik-preview.freebuff.site`
  passes all 82 `ok:` checks, including the Vector Base GPU shader toggle,
  reload, reopen and toggle off.
- Live Preview Chrome check (2026-12-29): Chrome 159.0.8154.112 (Flatpak) on
  private Xvfb `:96` with a private D-Bus, runtime dir and profile, plus
  `--enable-unsafe-swiftshader` for WebGL 2 (ANGLE/AMD RADV, GLSL ES 3.00;
  `navigator.gpu` had no adapter), opened the live Preview at 1270x735 and ran
  the Vector Base flow. It opened the cube fixture, generated the Vector
  paint plant (0 green before, 3,201 CPU), turned Settings -> Vector paint ->
  `Use the GPU Base shader (prototype)` on (`vector_base_shader: true`, 3,201
  green, 0 viewport pixels different from CPU), reloaded (clean boot, setting
  kept, recovery prompt shown, Discard cleared the copy) and reopened the
  saved Vector model (3,200 green, setting kept). No page console errors (only
  favicon 404 and GL driver performance warnings). The user's Chrome was not
  touched and all test processes/files were removed.
- Browser demo favicon and Preview redeploy (2026-12-29): added
  `web/favicon.ico` (6,558 bytes, 16/32/48 px ICO from
  `packaging/simp-128.png`, sha256 `308bc44d...58e979`), linked it from
  `web/index.html` with `<link rel="icon" href="favicon.ico">`, and installed
  it in `packaging/build-web.sh`. Rebuilt `dist/web` (9 public files, 13.28
  MiB, deploy check ok; wasm unchanged 13,720,557 bytes, sha256
  `889fabac...a201a6`) and deployed Preview (operation
  `a76a608b-3c0f-4839-b904-61b877094b17`, requestId
  `simp-web-20261229-preview-favicon`, deployed_at
  `2026-12-29T04:56:01.491Z`; `published: true`; Production unpublished).
  `check-web-live.py` passes with 6 other files including `favicon.ico`; a
  direct GET returned HTTP 200 `image/vnd.microsoft.icon`, 6,558 bytes.
  Chrome 159 loaded the live Preview in a private profile: the icon link
  pointed to `favicon.ico`, Chrome requested it with HTTP 200
  `image/vnd.microsoft.icon`, and there were no page console errors,
  uncaught exceptions, log errors or failed responses. The previous
  favicon.ico 404 is gone. All test processes/files were removed.

## Where to look

- `PLAN.md` §6.4 topology rule, §7 commands, §12 AI package, §18–§19 live
  physical-tool sessions and their fixed bugs, §27 cloth shells.
- `crates/simp-tools/src/lib.rs`: `COMMANDS` and `Document`; do not guess command
  names or invent params.
- `PLAN.md` is the design source of truth; `BACKLOG.md` is the scope gate.
