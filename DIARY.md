# SIMP work diary

Short factual log of steps and checks. Append a brief entry after each
meaningful task. Update `MAP.md` with file, command or datapoint changes.

- Earlier sessions: built the half-edge mesh core, primitives and edit ops
  (draw, push/pull, split/slice, bevel, loop cut, mirror, delete/selection),
  cloth conversion/settling, command registry and `Document` undo, egui shell
  with tools/gizmo/pickers/settings, `.simp`/GLB I/O, and the hair model
  (seeded Grow, guide ribbons, double-sided renderer, right-click Grow and
  `.simp` v1 hair save/load with undo).
- 2026-12-16: Added hair grooming. Core `Hair::set_settings` and
  `Hair::stroke` now handle root-fixed length scaling, arc-length segment
  resampling, Comb/Clump/Trim, smooth, all falloffs and X/Y/Z symmetry. Added
  `hair.stroke`, `hair.set`, `hair.clear`; `hair.grow` takes optional count and
  falls back to every face when nothing is selected. Added core, tools and app
  tests for these rules.
- 2026-12-16: Added Hair mode UI (tab 5): Comb/Clump/Trim rail, radius/strength/
  falloff/symmetry shelf, right-panel Hair settings/counts/Grow/Clear, guide
  lines, brush ring, ray-based 10 px guide picking, drag spacing dabs, Shift
  smooth, trim/clump click, one undo step per stroke, and status-bar hair/total
  triangle counts. Compacted top bar spacing so all tabs fit at 720 px. Updated
  `AGENTS.md` with Hair notes.
- 2026-12-16: Ran an audit, then fixed two spec gaps: `hair.grow` no-selection
  fallback and ray-to-segment brush picking. Added tests for panel fallback Grow
  and symmetry toggle. Verified Hair mode on isolated Xvfb (`:98`): top bar at
  720 px, rail/shelf/panel, guide overlay and brush ring visually checked; full
  fmt, clippy, workspace tests, docs and app build passed (325 listed tests).
- 2026-12-16: Added `MAP.md` (key-file/command/datapoint cache) and this diary;
  pointed `AGENTS.md` to both and added the rule to update `MAP.md` whenever a
  new file is created. Next open PLAN §28 scope: command docs/TOOLS/MANUAL/CLI/
  MCP coverage, hair export and check totals.
- 2026-12-16: Audit pass on the memory docs. Made `MAP.md` the single detailed
  cache with code/`COMMANDS` as the tie-breaker, added missing test-suite and
  render rows, corrected GLB import-only, op ownership, selection and status
  wording, and trimmed duplicated tables and Hair detail from `AGENTS.md` to
  pointers plus hard invariants. Checked all referenced paths exist; fmt,
  clippy, workspace tests (325), docs and app build all pass.
- 2026-12-16: Found the adapted Blender LPM skill in project
  `7d16b7c8-89e5-4d84-8964-e45979ce4e7d/skills/blender-lpm-skill` and copied it
  verbatim to `skills/blender-lpm-skill` (61 files; `diff -qr` clean). Left it
  unchanged for now and recorded it in `MAP.md` as a modeling/sculpting
  reference for later adaptation, with a warning that its source-project rules
  do not apply to SIMP yet.
- 2026-12-16: §28 whole-object transforms. Added `Hair::transform` (rotate,
  scale about the pivot, translate; root normals rotate and use the inverse
  transpose for non-uniform scale). `mesh.transform` and the app Move/Size/Rotate
  drags now transform guides and normals when the selection covers every mesh
  vertex; partial edits leave hair fixed. Drag undo stores the pre-drag hair
  snapshot via `Document::record_drag_with_hair`. Added core, tools and app tests
  and updated `PLAN.md` §28, `AGENTS.md` and `MAP.md`. Full checks pass (330
  tests).
- 2026-12-16: Audit follow-up on §28 transforms. Added shared
  `Selection::covers_all_vertices`, vertex-mode all-vertices and
  one-missing-vertex tests in tools and app, slanted-normal axis Size coverage,
  and a GPU redraw check after a whole-object move. Pure translation now leaves
  loaded custom normals unchanged. Full checks pass (332 tests).
- 2026-12-16: Added command docs and dispatch for §28. `simp-tools/src/docs.rs`
  now holds metadata and generators for all 33 commands; generated and checked
  in `docs/ai/TOOLS.json` (including detailed hair schemas) and `MANUAL.md`.
  `run_json` accepts nested and flat calls; `run_script` runs scripts. Added
  CLI `cmd`/`run`/`docs`, MCP dispatch layer (`list_commands`,
  `get_command_schema`, `run_command`, `run_commands`, `dispatch_tool`), and the
  sphere Grow+Comb recipe in `docs/ai/RECIPES/10-grow-and-comb-hair.md` plus
  `.json`. Tests cover every schema/example through docs, CLI and MCP, manual
  drift, and the recipe through tools, CLI and MCP. Updated `MAP.md` and
  `AGENTS.md`.
- 2026-12-16: Audit follow-up. Fixed `mesh.transform.scale` schema (removed the
  wrong zero-inclusive range, noted it must be > 0), expanded generated
  `MANUAL.md` with concepts, selection, hair brush semantics, limits and
  verification sections, and added schema type/enum/range/pattern checks for
  examples and defaults. Added `simp cmd --doc file.simp <id>` probing on a
  loaded copy without writing. Cleaned up MCP dispatch tests. Full checks pass
  (346 tests); CLI recipe and `cmd --doc` run confirmed with the built binary.
- 2026-12-16: Hair export and check. Added GLB export (`glb::export`,
  `export_file`) with mesh triangles plus hair ribbons as a second mesh and
  double-sided PBR `Hair` material; OBJ + MTL export (`io::obj::export`,
  `write`) with mesh and hair triangles and `Hair` material; imposter card bake
  (`card::bake`, `CardSettings`, `CardBake::write_dir`) with mesh + hair
  triangles and PNG/JSON output; and `check::check` / `CheckReport` with mesh
  and hair counts, finite checks and zero-area checks. Added registry commands
  `io.export` and `io.export_impostor`, CLI `simp check <file.simp> [--json]`,
  MCP `check_document`, docs metadata and regenerated `TOOLS.json`/`MANUAL.md`.
  Core, tools, MCP and CLI tests cover counts, materials, card atlas changes
  from hair, valid/invalid checks and exit behavior; binary recipe export,
  card and check runs confirmed. Full checks pass (363 tests).
- 2026-12-16: Audit follow-up. Added `Hair::ribbon_problem` and
  `TriMesh::is_finite`: GLB, OBJ and card exports now refuse incomplete or
  malformed hair guides instead of silently dropping ribbons, and `simp check`
  reports guides with fewer than 2 points. Aligned `io.export` default format
  with the schema (`glb`), added an exported-mesh GLB import round-trip test,
  and removed the unused duplicate `Serialize` derive from card types. Full
  checks pass (367 tests).
- 2026-12-16: Full GLB export bake. Added `Mesh::try_to_triangles` with
  ear-clipping and flat face normals; GLB, OBJ and card now bake concave
  faces correctly and refuse non-finite, zero-area or untriangulable faces.
  `simp check` uses the same ear-clipped triangles for area checks (with a
  fan fallback on failure). GLB tests cover a concave L face (4 triangles,
  area 3 m², +Z normals, import round-trip), non-finite/zero-area refusal and
  a hair-only export. Checked feature bake needs: only polygon triangulation
  and hair ribbons exist to bake; textures/UV paint, smooth normals, subdivision
  and rig/clips are not in the document yet. Updated manual export notes and
  regenerated docs. Full checks pass (372 tests).
- 2026-12-16: Audit follow-up. Added shared `bake::bake`/`BakedGeometry` for
  GLB, OBJ and card; it now also rejects zero-area hair ribbon triangles (GLB
  export and `simp check` now agree on a collinear ribbon fixture). Shared
  `material.rs` defines `MESH_BASE_COLOR` linear and `MESH_ROUGHNESS`; GLB and
  viewport use the same linear colour (fixing the GLB colour mismatch), while
  OBJ and card convert it to sRGB. Added bake/material tests and a GLB
  zero-area-hair refusal test; fixed a duplicated doc line on `to_triangles`.
  Full checks pass (377 tests); recipe check/export/card and zero-area hair
  refusal confirmed with the built binary. Updated MAP.
- 2026-12-16: Full `simp check`. Added `non_planar_faces` (quads/n-gons;
  deviation limit max(2% of face diameter, 1e-5 m)), `flipped_edges` (from
  `validate::Report`), `inside_out_components` (closed components with negative
  signed volume), `loose_verts` and `zero_area_triangles`; updated summary,
  problems (flipped-normal message), CLI help, manual docs and tests. All six
  primitives pass (including non-planar-but-within-limit quadsphere); reversed
  face, inside-out cube, lifted quad, loose vertex and zero-area mesh/hair cases
  fail with exit 1. Binary smoke checks confirmed JSON/human output for all
  cases. Full checks pass (383 tests); MAP and generated docs updated.
- 2026-12-16: Check audit follow-up. Empty mesh+hair documents now fail `simp
  check`; closed shells with zero signed volume (duplicate opposite faces) fail
  with `zero_volume_components`. Moved triangle finite/area checks to shared
  `check::triangle_problems`/`first_triangle_problem` used by `bake`; added
  `flipped_edges` to `validate::Report::summary()`. Expanded CLI test to cover
  flipped, inside-out, zero-volume, loose-vertex, non-planar and empty
  documents (JSON fields and exit status), and MCP test for new JSON fields.
  Full checks pass (385 tests); regenerated docs; binary smoke checks confirm
  empty and zero-volume failures.
- 2026-12-16: Interface status docs. Marked MCP as deprecated but still
  supported in favor of the SIMP (Simple Integrated Modeling Program) plugin,
  which is pending completion. Added `interfaces` metadata to `TOOLS.json`,
  an `Agent interfaces` section to `MANUAL.md`, matching notes in the hair
  recipe and `AGENTS.md`, and `interfaces` in MCP `list_commands`; updated
  `simp-mcp` docs and check doc comment. Added docs status assertions/test.
  Audit follow-up: recipe now refers to the MCP dispatch layer, `AGENTS.md`
  uses future tense for the plugin, and `PLAN.md`, `BACKLOG.md` and the
  `simp-mcp` crate description match the deprecation/support status. Full
  checks pass (386 tests); regenerated `TOOLS.json` and `MANUAL.md`.
- 2026-12-16: Remaining test sanity check. Ran focused GLB (14), OBJ (5),
  card (3), check (14), CLI check, tools export/check, MCP and hair render
  tests; all pass. Added `max_hair_layer_rebuilds_and_draws_at_60_fps` in
  `crates/simp-app/tests/hair_render.rs`: 1024 guides × 8 segments (16,384
  triangles) rebuild and 60 frames at 1280×749 stay under 16.67 ms/frame.
  Measured rebuild 1.41 ms, mean 0.92 ms/frame (~1090 fps) on the headless
  wgpu adapter. Audit follow-up: the test asserts the rebuild budget, checks
  visible hair pixels (69,168 px in the final run), prints adapter info, and
  applies the strict timing assertion only on hardware adapters (RX 550 RADV
  POLARIS12 measured 1.48 ms rebuild, 0.74 ms/frame). Workspace now lists 387
  tests; full checks pass.
- 2026-12-16: Memory docs update. PLAN.md marks M2b done and M6/M7/M7b
  partial, records built vs pending hair/AI/card work and the MCP
  deprecation/plugin status, and refreshes export/check/test status and test
  commands. BACKLOG.md adds the hair/fur v1 limits and AI-package/MCP status
  note. Audit follow-up: marked unbuilt CLI/MCP/check surface as
  planned, M5 zip and pose rebuild as future, shortened status duplication to
  §13, removed test measurements from PLAN's test contract, and removed the
  MCP transport table row from BACKLOG. Docs-only change; focused docs test
  passes.
- 2026-12-16: M3 smoothing + tessellation. Added `simp-core::smooth`
  (`normals`, `taubin`, `subdiv`) with soft corner normals by angle and
  per-edge overrides, Taubin smoothing, Catmull-Clark levels 0–3 on the whole
  mesh or selected faces, and `Tessellation` preview. `Mesh` stores shade angle
  and edge overrides; `.simp` v1 adds optional shading and preview fields;
  `bake::bake` now writes soft normals while still ear-clipping polygons.
  Commands `mesh.tessellate` (bake default, preview with `bake:false`),
  `smooth.shade`, `smooth.edge`, `smooth.taubin`; undo includes preview state;
  new primitives/GLB imports clear a preview. App adds shading and bevel
  controls, Tessellation panel with cost readout, Bake, cage toggle and `Tab`
  swap, and the Smooth sculpt brush with one-step undo. Acceptance checked:
  cube level 2 = 96 quads, preview export = 192 OBJ/GLB triangles, soft/hard
  normals in viewport and bake. Memory docs, docs/ai and AGENTS notes updated.

- 2026-12-16: Added the bevel profile parameter. Core `bevel` takes `profile`
  0..=1 (default 0.5): 0.25 is a flat chamfer, 0.5 is a circular arc at right
  angles via a rational quadratic curve, lower is concave and higher is convex.
  Profile constants live in `mesh::ops`; `mesh.bevel` accepts and validates
  `profile`; docs metadata and regenerated `docs/ai` show it. The right panel
  adds `Bevel profile` and the Bevel rail tool sends it. Tests cover profile
  geometry, circle arc, endpoints, range validation, all profiles and segment
  counts on all-edge cube bevels through `check`, random bevel invariants, the
  command, the rail path and a panel drag.

- 2026-12-16: Bevel profile audit follow-up. Multi-row corner caps now use a
  triangle fan around the ring centre, so curved profiles are planar and pass
  `simp check` for all segments 1–4 and profiles 0..1; this also removes the
  zero-area triangles from flat multi-row caps. Workspace has 424 tests.

- 2026-12-16: Added plain-language hover hints for new 3D users across every
  button, toggle, checkbox and menu choice: mode tabs, shelf/rail tools, sculpt
  brushes, Paint placeholders, hair controls, shading/bevel/tessellation fields,
  first-run buttons, radial brush picker, context menu, file picker and menu
  options. `hover_hint` covers enabled and disabled controls; `menu_hint` uses a
  tooltip layer for popup/context menu items because egui hides normal tooltips
  while a popup is open. The Taubin button explains that the method evens the
  surface without shrinking the model. Added hover tests for panel terms,
  disabled controls, menu choices, first-run/radial buttons and the picker, and
  recorded the rule in `AGENTS.md`. Audit follow-up moved the helpers to
  `hints.rs`, removed the last jargon hints (quadsphere, vertex, poly), added
  menu-choice tests for hair falloff, tessellation target and the enabled
  context item, and added a source guard test that fails when a raw button or
  menu choice lacks a hint helper. Workspace has 432 tests; all five checks pass.

- 2026-12-16: Tooltip live check. Anchored `hints::menu_hint` to the open
  menu row instead of the pointer and ordered side placements (right, left,
  then below or above), so hints stay inside the screen and do not cover the
  open menu or clip its text. Added
  `menu_hints_stay_on_screen_and_off_the_open_menu` for a right-edge target
  choice, a right-edge disabled context choice and a bottom-shelf snap choice.
  Checked live on Xvfb at 1280x800 and 720x480, including disabled Undo, Paint
  and panel controls. Workspace has 433 tests.

- 2026-12-16: M3 audit follow-up. Fixed partial-selection subdivision exposing
  zero-area triangles by skipping a leftover collinear final ear in
  `triangulate.rs`; added check/bake/export regression tests for levels 1–2.
  Bevel now keeps `shade_angle_deg`; dragging the shade angle records one undo
  step; cage status reports preview errors; stale export-normal text in
  `docs.rs`, GLB comments and generated `docs/ai` was corrected. Full checks
  pass with 418 tests.

- 2026-12-16: Added the live bevel preview. `Document::preview_bevel` runs the
  same profile/selection validation and `ops::bevel` on a cage copy without
  changing the document, selection, history or `last_command`. Changing the
  panel `Bevel width`/`segments`/`profile` with selected edges builds an
  app-level `BevelPreview`; `upload_mesh` shows it above tessellation/cage,
  hides the selection overlay and gizmo, and the panel shows `Bevel preview: N
  -> M faces` or the refusal reason. `Apply bevel` and rail `Bevel` commit one
  undo step; `Cancel preview`, `Escape`, viewport primary press/click,
  selection/tool/mode changes, pickers, cage/tessellation changes and commands
  clear it. Used the same `hover_hint` and tests for the two new buttons.
  Live-checked on isolated Xvfb `:99` (1280x800): drag width and segments
  updated the preview with no undo step, Apply committed 150 faces as one undo
  step, Cancel/Escape/viewport click restored the cube, and disabled hint text
  stayed on screen. Full checks pass with 436 tests.

- 2026-12-16: Live bevel preview audit follow-up. Made `BevelPreview` a typed
  `Ready`/`Refused` enum, extracted `preview_source` so the viewport prefers a
  ready preview over tessellation/cage and skips the hidden tessellation
  computation during preview, shared `check_bevel`/`bevel_checked` between
  `mesh.bevel` and `preview_bevel`, switched the bevel readout/status to ASCII
  `->`, and disabled panel Apply on a refused preview. Save, export and autosave
  now wait while a preview is active with a clear status; pickers keep the
  preview until a file is chosen. Added tests for the error panel, preview
  priority, clearing on tool/mode/tessellation/cage/command changes, and
  save/autosave/picker behavior. Workspace has 440 tests; all five checks pass.

- 2026-12-16: Added M4 Sculpt. New `simp_core::sculpt` module with `stroke`
  (Draw, Grab, Smooth, Flatten, Pinch, Crease), five falloff curves copied from
  the hair falloff, pressure scaling, X/Y/Z symmetry snapped to 1e-5 with
  mirrored dabs averaged from one snapshot, soft selection over selected verts
  or faces, and `paint_mask` for per-vertex mask paint/erase. Added
  `Document.mask` to history snapshots and `edit_mask`; topology edits preserve
  same-length masks and clear stale ones; `.simp` stores optional `mask` with
  `with_mask`/`load_with_sculpt`, and app save/autosave keep it. Added
  `sculpt.stroke` and `sculpt.mask` commands with docs/schemas/examples and
  regenerated `docs/ai` (manual now says sculpt never remeshes; subdivide
  first). App Sculpt mode now has all six brushes, radius/strength/falloff,
  X/Y/Z symmetry, Mask toggle, Clear mask, dark mask overlay, 0.3-radius dab
  spacing, pen pressure via `Event::Touch.force` with 1.0 mouse fallback,
  Ctrl pull-in/erase and Shift-smooth while drawing, and commits each gesture
  by replaying the collected dabs through the command as one undo step;
  `Escape` clears the Sculpt selection without history. Live-checked on
  isolated Xvfb `:99` (1280x800): opened a level-2 subdivided cube blob, pressed
  `2`, cleared selection with `Escape`, dragged all six brushes (each changed
  the mesh with counts still 98 verts/192 edges/96 faces and one undo step,
  `undo 2` through `undo 7`), painted a mask (dark overlay, `undo 8`), undid it,
  repainted and cleared it (`undo 10`, `sculpt mask cleared`), toggled X
  symmetry and drew (`undo 11`), opened the falloff menu showing all five
  choices, hovered Grab to see its hint, and saved through Save As; the saved
  `blob.simp` has a 98-value mask with 20 painted vertices and 96 faces.
  Workspace has 467 tests; all five checks pass.

- 2026-12-16: M4 audit follow-up. Fixed mirrored mask paint doubling on a
  symmetry plane by averaging coincident mirrored dabs, and kept zero-pressure
  mask paint from allocating an empty mask. `Document::edit`/`edit_mask` now
  skip history when a command changes nothing, so masked or out-of-range dabs
  add no undo step. App strokes now sample pointer path positions and raycast
  each sample before spacing dabs at 0.3 x radius; pen pressure persists
  between touch events (touch force field) and resets on touch end or mouse
  press; Escape closes an open popup (sculpt falloff dropdown) before clearing
  the Sculpt selection. Added core/tools/app tests for symmetric mask, no-op
  history, pressure persistence, Escape menu closing and brush-order alignment;
  updated the manual with the non-planar quad limit for `simp check`. All five
  checks pass with 467 tests.

- 2026-12-16: Added M5 Paint. `simp_core::paint` adds xatlas-rs-v2 auto unwrap
  (corner UVs matched by vertex id, resolution 64..=2048), 4 channels (Base,
  Roughness, Metalness, Height) with 3 lazy layers each, Normal/Multiply/Add/
  Overlay/Erase blends, per-layer opacity, coverage rasterization with 4 px
  bleed padding, height→normal bake (strength 8.0) and PNG encode/decode.
  Commands `paint.unwrap`, `paint.set`, `paint.stroke`, `paint.fill`,
  `paint.clear`, `paint.mirror` go through `Document::edit_paint` (one undo step
  per change; refused or no-op calls add no history) and clear when topology
  changes. Painted `.simp` files save as a stored ZIP (`doc.json`, `meta.json`,
  `tex/<channel>/<layer>.png`); unpainted files stay JSON. GLB export embeds
  base/metallic-roughness/normal PNGs plus `TEXCOORD_0`; OBJ export writes `vt`
  and sibling PNG maps. `simp check` reports `paint_resolution`,
  `paint_layers`, `paint_uv_faces`, `paint_uv_problems` and checks paint against
  the cage when a tessellation preview is shown. Viewport paints the mesh with
  sRGB base plus linear surface textures, derivative-tangent bump shading and a
  height-only view; app Paint mode has rail tools (Brush/Fill/Erase/Pick),
  shelf channel/tool settings and right-panel layer stack/actions, a brush ring,
  live strokes committed on release as one undo step, and hover hints on every
  control. Regenerated `docs/ai`. Checked with CLI script save/export/check plus
  Python `zipfile` + GLB JSON inspection. Workspace has 487 tests; all five
  checks pass. Not checked live at that time: 1k paint frame time, Khronos glTF
  Sample Viewer and Bevy import (all checked later; see the 2026-12-16 entries).

- 2026-12-16: M5 Paint audit follow-up. Fixed height view leaking into
  Model/Sculpt/Hair after an upload, disabled the Down checkbox outside the
  height channel, made height `invert` affect only Height and added `invert` to
  `paint.fill` (command schema/docs and app Fill), and batched layer-opacity
  drags into one undo step using `record_drag_with_paint`. Strengthened
  `UvLayout::matches_mesh` to require corner-vertex ids, added layer-name
  checks, validated paint on `save_with_paint`, made `Paint::unwrap` build its
  face lookup in one pass and reject faces split across charts, and cached
  painted-texel counts per layer so right-panel readouts no longer scan every
  layer each frame. OBJ now writes `norm` for the baked normal map and names
  textures after the OBJ stem to avoid collisions; the export refusal now says
  to set the preview level to 0 because baking clears paint. Painted `.simp`
  meta adds units, app version and timestamps plus a 256 px `preview.png`, and
  loading checks units/layers/resolution. Corrected stale GLB/AGENTS/MAP/manual
  text and `simp check` help. Strengthened core fill/mirror/invert/UV tests.
  Workspace has 488 tests; all five checks pass. Still not done: GPU paint pass
  and incremental texture upload (CPU path with full uploads), `mesh/<id>.bin`
  container layout, and live 1k timing/external viewer checks.

- 2026-12-16: M5 GPU live paint pass, 1k measurements, and Xvfb check. Added
  `paint_dab.wgsl` (instanced dab quads with premultiplied over and erase
  blend) and `paint_composite.wgsl` (four-channel layer stack blend matching
  the CPU math, 4 px local padding average). `Viewport::set_paint` now owns
  12 premultiplied layer textures, an R8 coverage mask and base/surface
  composite textures (57 MB at 1k), reuses them while resolution is fixed and
  skips unchanged layers; `Viewport::paint_dabs` draws new dabs into the active
  layer and runs the composite pass scissored to the dab box + 4 px, so no
  full-texture CPU composite or upload happens per pointer move. App
  `PaintDrag` draws live batches on the GPU and commits the collected dabs as
  one CPU `paint.stroke` on release; GPU live state is restored on cancel,
  Escape, no-op or failed commit. Added `PaintStrokeOptions::resolved_color`
  and `paint::channel_default_rgb` for shared CPU/GPU colour rules. Live Xvfb
  `:99` (1280×800, llvmpipe GL) found and fixed two issues: view-formats
  reinterpretation was unsupported on the GL backend, so the base map is now
  `Rgba8Unorm` with sRGB decoded in the viewport shader; Escape did not cancel
  a live paint drag, now it restores the GPU and records no history. Re-ran
  live with real mouse input: Height stroke with Height view, Ctrl erase, undo,
  Height view off showing bump shading, Ctrl+S save, reopen; `simp check`
  passed on the saved ZIP (`tex/height/0.png`, 1024 px, 1 painted layer).
  Added `--demo-paint` dev flag (scripted live strokes; prints live frame time
  and RSS with `--frames`). Measured 1k live painting: Xvfb llvmpipe GL
  1280×800 198 live frames mean 19.26 ms (52 fps), 236.0 MB RSS / 250.8 MB
  peak; RX 550 Vulkan offscreen 1280×749 with 3 dabs/frame 3.13 ms (319 fps)
  vs 2.35 ms render-only, 116.7 MB RSS / 134.5 MB peak, 57 MB paint textures.
  Renderer tests now cover GPU dab position, erase, height, multiply layer,
  region-limited composite and restore; app test covers Escape cancelling a
  stroke without history. Workspace has 491 tests; all five checks pass.

- 2026-12-16: M5 follow-up after review. Layer-opacity drags no longer run the
  full CPU composite and two texture uploads per pointer move: new
  `Viewport::update_paint_composite` updates the blend/opacity uniforms and
  runs one full-screen GPU composite draw per move, and release syncs one
  exact CPU composite. Undo/redo now cancels an active live paint stroke
  before running, so cancelled dabs cannot be re-applied on release. Removed
  the redundant paint snapshot from `PaintDrag` and the duplicate mesh bind
  group in `PaintGpu`. Added a renderer test that compares the full GPU
  composite with the CPU result for all five blend modes, an opacity-only
  update and inverted height/ignored roughness invert (GPU close to CPU on
  every covered texel), and an app test for Ctrl+Z during a live stroke.
  Live Xvfb `:99` (1280×800, llvmpipe GL) check dragged Height layer opacity
  to 0.22 in Height view: the stroke dimmed live during the drag, stayed dim
  after release (history grew by one), and Ctrl+Z restored opacity 1.00 and
  the bright stroke. Workspace has 493 tests; all five checks passed.

- 2026-12-16: Painted GLB viewer check. Built a 1 m painted cube (1024 px
  unwrap, six face colours, front roughness 0.25, right metalness 0.85,
  raised bar, inverted groove, raised dot) and checked it in the Khronos
  glTF Sample Viewer release (Firefox on Xvfb `:99`, llvmpipe WebGL2) and
  Bevy 0.15.3 (headless Vulkan offscreen render to an image target on the
  RX 550; pipelined rendering disabled for the offscreen loop). Both load
  the GLB at 1×1×1 m, show the correct face colours/UVs and roughness/
  metalness channels, and showed the same two defects: the baked normal map
  green channel was flipped (raised bars looked sunken and the groove
  looked raised), and the GLB had no `TANGENT` (Khronos validator warning
  `MESH_PRIMITIVE_GENERATED_TANGENT_SPACE`; Bevy generated tangents at
  load). Fixed `Paint::normal_rgba` to use glTF/OpenGL +Y up (green rises
  toward the image top) and added per-vertex VEC4 `TANGENT` export in
  `glb.rs` (+U tangent, bitangent `cross(N,T)·w` along −V, computed from
  UV derivatives when UVs exist). Added tests for the red/green normal-map
  signs and for tangent unit length, perpendicularity, +U direction and
  −V bitangent direction. Re-exported and re-checked: Khronos validator
  reports 0 errors, 0 warnings, 0 infos with "Ignore Missing tangents" off;
  raised bars look raised and the groove looks sunken in both viewers;
  Bevy loads the exported tangents and reports 1.000×1.000×1.000 m bounds.
  Added a degenerate-UV tangent fallback test and checks that unpainted and
  hair primitives omit `TANGENT`. Workspace has 496 tests; all five checks
  passed.

- 2026-12-16: M5 Paint review cleanup. OBJ export now uses the `BakedPaint`
  maps from `bake_with_paint` instead of recomputing base, normal, roughness
  and metalness; the roughness and metalness PNGs are extracted from the
  baked metallic-roughness map. Removed unused `Paint::export_pngs` (it
  duplicated map generation), shared the paint helpers (`resolved_rgb`,
  `validate_layer_value`, `valid_layer_name`, `valid_opacity`, `Layer::clear`,
  `pack_channels`), removed duplicate channel parsing in the paint commands,
  and merged the GLB float buffer helpers into one generic `push_floats`.
  Updated stale docs (`TANGENT` in the manual, +Y-up `normal_rgba`, removed
  `export_pngs`, M4/M5 status) and regenerated `docs/ai`. Added an OBJ test
  that compares its PNG maps with the baked maps. Workspace has 497 tests;
  all five checks pass.

- 2026-12-17: Extracted the M5 Paint UI from `crates/simp-app/src/main.rs`
  into `crates/simp-app/src/paint_ui.rs`. Moved `PaintTool`, the paint hints
  and labels, `PaintDrag`, the paint shelf/rail/right-panel controls, viewport
  paint input, click fill/pick, live GPU dab and composite sync, paint
  cancel/restore, and `--demo-paint` input. Added `PaintUi` for the paint
  settings, drag, opacity snapshot and demo timing, and `PaintGpuSync` for the
  uploaded paint, `matches_shown` and `live` flags. App tests now reach the
  state through `window.app.paint.*`; behavior and test assertions are
  unchanged. `main.rs` is about 1,050 lines shorter. Workspace has 497 tests;
  all five checks pass. No live GUI run this pass.

- 2026-12-17: Live Xvfb Paint check after the `paint_ui` extraction. On a
  256 px unwrapped cube in Paint mode: Brush painted a red stroke on the
  front face; Fill filled the front UV island red; Pick restored the red
  colour after setting the swatch blue; Height channel plus Height view showed
  a grayscale cube with the raised stroke; dragging layer opacity to 0.75
  dimmed the stroke live and committed one undo step on release; Escape during
  a live Height stroke removed the preview, kept the undo count, and the
  release did not commit. Autosave checked with `simp check`: 2 painted
  layers, 0 paint problems, height layer opacity 0.75. No issue found; no code
  change.

- 2026-12-17: Reviewed the `paint_ui` extraction. Simplified `PaintDrag` to
  hold one `PaintStrokeOptions` instead of ten copied brush fields; removed
  the dead non-channel arms from the paint hint map and matched `Channel`
  directly; shared the unwrap and Height view hint strings and the `#rrggbb`
  colour formatter; removed a duplicate pressure update in `paint_ui` (already
  run each frame in `frame_ui`); avoided the double surface hit on a Brush or
  Erase click; made the internal `PaintUi` settings private and added
  `PaintUi::new` and `select_paint_tool` so `main.rs` no longer uses struct
  update syntax or clears the drag directly. The surface hit now returns only
  the UV point (the unused face and world point are gone); shared readiness and
  surface status messages, a `drags_stroke` tool helper, shared shelf/panel
  unwrap and Height view controls, and one layer hit-name helper. Extended the
  hover-hint source guard test to scan `paint_ui.rs` too, since the extraction
  had left its controls outside the guard. Behavior and test assertions are
  unchanged; workspace has 497 tests, all five checks pass.

- 2026-12-17: Re-ran the painted GLB check after the GLB helper refactor.
  Built the 1 m painted cube (1024 px unwrap, six face colours, front
  roughness 0.25, right metalness 0.85, raised bar, inverted groove, raised
  dot) with the CLI; `simp check` reported 1024 px, 4 painted layers, 6 UV
  faces, 0 paint problems. Khronos validator 2.0.0-dev.3.10: 0 errors,
  0 warnings, 0 infos, 0 hints. GLB: 24 verts, 12 tris, one mesh/material,
  NORMAL/POSITION/TANGENT/TEXCOORD_0, 1×1×1 m bounds, three embedded
  1024×1024 PNGs; tangents unit length, perpendicular to normal, +U, bitangent
  −V; base colour centres, MR channels (front 0.25/0, right 0.70/0.85),
  normal-map signs and height layer samples all match. Khronos glTF Sample
  Viewer release (Firefox on Xvfb `:99`, llvmpipe WebGL2): front and two 3/4
  views (yaw ±40, pitch 28) show red front, yellow left, green right, blue
  top, raised bar/dot and sunken groove. Bevy 0.15.3 (headless Vulkan
  offscreen render on RX 550, pipelined rendering disabled): loads the GLB,
  1 mesh entity, 1.000×1.000×1.000 m bounds, 24 verts/36 indices, tangents
  present (unit length, w ±1), base/metallic-roughness/normal textures
  1024×1024; offscreen render shows the same colours, relief and sharp front
  highlight. No code change. Back and bottom faces were checked in the
  texture maps, not viewed in the viewers.

- 2026-12-17: Bevy 0.20.1 painted GLB check. Rebuilt the same 1 m painted
  cube (1024 px unwrap, six face colours, front roughness 0.25, right
  metalness 0.85, raised bar, inverted groove, raised dot) with the CLI;
  `simp check` reported 1024 px, 4 painted layers, 6 UV faces, 0 paint
  problems. Bevy 0.20.1 (headless Vulkan offscreen render on RX 550,
  pipelined rendering disabled, WESL shaders): loads the GLB, 1 mesh entity,
  1.000×1.000×1.000 m bounds, 24 verts/36 indices, NORMAL/UV0/TANGENT
  present (24 tangents, unit length, w ±1), and both the `GltfMaterial` and
  the spawned `StandardMaterial` have base colour, metallic-roughness and
  normal textures 1024×1024 (base `Rgba8UnormSrgb`, MR/normal `Rgba8Unorm`).
  Offscreen render matches the 0.15.3 result: red front, green right, blue
  top, raised bar/dot, sunken groove and sharp highlight on the front bar
  edge; sampled face pixels front (245,56,48), right (26,107,47), top
  (64,93,240), highlight (255,255,255). The first screenshot at frame 23 was
  blank; waiting 120 frames gave the full render. No code change.

- 2026-12-17: Added a repeatable headless Bevy 0.20.1 painted GLB check in
  `tools/bevy_glb_check/` (own `[workspace]`, not in the root test path):
  `Cargo.toml`, `src/main.rs`, `src/fixture.rs`, `src/bevy_check.rs`,
  `src/render_check.rs`, `run.sh`, `README.md`, `Cargo.lock`; `.gitignore` adds
  `tools/bevy_glb_check/target`. The binary builds the 1 m painted cube fixture
  in-process with `simp-tools` (1024 px unwrap, six face colours, front
  roughness 0.25, right metalness 0.85, raised bar, inverted groove, raised
  dot), exports with `io.export`, loads it in headless Bevy 0.20.1 (Vulkan
  offscreen, pipelined rendering disabled), renders about 120 frames after
  inspection and runs 33 checks: 1 scene, 1 mesh, 1 material, 1 mesh entity,
  24 verts/36 indices, 1.000×1.000×1.000 m bounds, NORMAL/UV0/TANGENT (unit
  length, w ±1, perpendicular), UVs in 0..=1, `GltfMaterial` and spawned
  `StandardMaterial` textures 1024×1024 (base `Rgba8UnormSrgb`, MR/normal
  `Rgba8Unorm`), base colour texture at all six face centres, MR texture at
  all six face centres (front roughness 0.25, right metalness 0.85), flat
  normal at all six face centres, foreground pixels, face colours (front
  `[245,56,48]`, right `[26,107,47]`, top `[64,93,240]`), front highlight
  `[255,255,255]`, raised bar upper edge bright/lower dark, sunken groove left
  dark/right bright, raised dot upper-left bright/lower-right dark. `--glb
  <path>` checks an existing export of the same fixture; `--png <path>` keeps
  the render; default run removes its temp GLB and PNG, failure keeps the PNG
  if it exists and exits 1; missing `--glb` files or `--png` directories fail
  immediately. Verified on RX 550 Vulkan: standalone crate fmt and build
  passed; `run.sh` passed 33/33 checks (first build 14m10s, cache about 6 GB in
  `target/bevy-glb-check`), default run cleaned up, missing inputs exited 1
  immediately, and `--glb` with a flat red painted cube failed 8 checks and
  exited 1. Workspace code unchanged; the five workspace checks were not
  rerun.

- 2026-12-17: Added the settings menu. A 24×24 icon-only cog button (`Icon::Cog`)
  sits at the far right of the top bar beside Save/Open and opens a modal with
  shortcut pickers for all 25 tools (12 Model, 6 Sculpt, 4 Paint, 3 Hair) and
  an About section (`Online name: AcMcCrank`, clickable Ko-fi link
  `https://ko-fi.com/acemccrank`, engine version/stack and app name). Shortcuts
  are unique per mode, keep defaults G/S/R/D/X for Model Move/Size/Rotate/Draw/
  Delete, exclude fixed F/N, and persist in `settings.json` as
  `{"selection_icons_only":bool,"shortcuts":{id:"G"|null}}`; failed saves roll
  back. Rail labels/hints in all modes show the current shortcut dynamically
  while hit labels stay base names. Added settings unit tests and app
  interaction tests (button/About, rebinding via picker + persistence, per-mode
  shortcuts, one-shot Extrude, default X and physical Delete, 720×480 fit and
  hints). After the audit: the picker popup is a compact 6×4 grid showing all 24
  keys without scrolling, the cog has an accessible `Settings` label, Sculpt/
  Paint/Hair rail labels and hints show shortcuts, `ShortcutMode::ALL` and
  `App::apply_settings` remove duplication, `shortcut_key` uses
  `egui::Key::from_name`, and tests cover all keys visible, conflict clearing
  via the picker, failed-save rollback, Ko-fi `OpenUrl`, backdrop-click close,
  hotkeys off while open and rail labels/hints. Review pass: simplified the
  modal close path with `ui.close()`, pushed hits directly into `self.hits`,
  made `apply_settings` return `()`, reused `activate_tool` from
  `activate_shortcut`, replaced the four `ShortcutAction` matches with one
  `SHORTCUTS` metadata table, fixed the Draw rail hint when its shortcut is
  cleared, and added a 720×480 picker-fit test. After the audit: long rail
  labels shrink to fit the 92 px button, custom rail/shelf/cog buttons expose
  accessible names and selected state via `WidgetInfo::selected`, and tests
  cover Model rail label fit with shortcuts, the Draw hint when cleared, and
  shortcut table order. Workspace has 515 tests; fmt, clippy, tests, rustdoc and
  app build pass.

- 2026-12-17: Built the x86_64 AppImage. Added `packaging/build-appimage.sh`,
  `packaging/simp.desktop` and 128/256/512 px icons. The script builds the
  release binary, downloads appimagetool, linuxdeploy and the type-2 runtime
  into `target/appimage-tools` when missing, creates
  `target/appimage/SIMP.AppDir`, and writes
  `dist/SIMP-0.1.0-x86_64.AppImage` (7.4 MB). It clears parent AppImage
  variables (`OWD`, `APPIMAGE`, `APPDIR`) before running the tools. X11,
  Wayland, xkbcommon and GPU drivers stay on the host because the build host's
  copies need GLIBC 2.38 while the binary needs only GLIBC 2.35. Verified direct
  and `APPIMAGE_EXTRACT_AND_RUN=1` launches, `--version`, `cmd`, `run`, `check`,
  `--open`, a clean-environment Xvfb GUI run, and `desktop-file-validate`.
  Workspace still has 515 tests.

- 2026-12-17: AppImage audit pass. Refactored the three tool downloads into
  `fetch_tool`/`fetch_file` helpers, installed only the 256 px icon before
  linuxdeploy so it picks the AppDir root icon (128/512 px added after), and
  added `packaging/README.md` (copied to `dist/README.md`) plus a `.sha256`
  checksum. Verified Wayland under headless KWin (`kwin_wayland --virtual`) and
  CLI `--version`/`cmd`/`run`/`check` in an Ubuntu 22.04 rootfs (glibc 2.35,
  libstdc++ 6.0.30) with `bwrap`. Rebuilt and rechecked direct and
  extract-and-run launches, X11 GUI, desktop file, icons and checksum.

- 2026-12-17: Ran the AppImage GUI in an Ubuntu 22.04 rootfs (glibc 2.35,
  libstdc++ 6.0.30) with Xvfb 21.1.4 and Mesa 23.2.1 lavapipe Vulkan. Installed
  Xvfb, Mesa, Vulkan, X11/Wayland/xkbcommon and FUSE 3 in the rootfs and ran
  the AppImage with `APPIMAGE_EXTRACT_AND_RUN=1` under `bwrap`. `--version`,
  `run`, `check`, `--frames 5 --ui-shot` and `--open` of a cube all exited 0;
  the screenshots show the normal SIMP window and cube. Direct FUSE mount is
  blocked by `bwrap` (`mount failed: Operation not permitted`), but the runtime
  found FUSE 3 `fusermount` and attempted the mount. No packaging issue was
  found; the AppImage is unchanged.

- 2026-12-17: Added `packaging/check-ubuntu2204.sh` to repeat the Ubuntu 22.04
  rootfs GUI check. It downloads the Ubuntu 22.04.5 base rootfs, installs Xvfb,
  Mesa, Vulkan, X11/Wayland/xkbcommon and FUSE 3, runs `--version`, `run`,
  `check` and `--open` with `--frames 5 --ui-shot` under `bwrap` with
  `APPIMAGE_EXTRACT_AND_RUN=1`, and writes `target/ubuntu2204-check.png`. The
  script passed from a clean rootfs and removed its work directory. Updated
  `packaging/README.md` and `dist/README.md` with the Ubuntu 22.04 result and
  the FUSE 3 guidance; direct FUSE launch on Ubuntu 22.04 outside `bwrap` was
  not tested because `bwrap` blocks FUSE mounts. The AppImage is unchanged.

- 2026-12-17: Fresh-eyes review of the `paint_ui` extraction. Moved `PaintTool`
  rail metadata (name, hit, status, action, hint) into one impl with an `ALL`
  constant; `paint_rail` uses it. Shared `paint_ready` with `upload_mesh`.
  `select_paint_tool` now calls `cancel_paint_edit`, so changing tools during a
  live stroke or opacity drag restores the GPU and document state. Removed the
  per-frame `hex_color` allocation when Fill layer is not clicked and simplified
  the shelf layer assignment. Added
  `selecting_a_paint_tool_cancels_a_live_stroke_without_history`. Workspace has
  516 tests; all five checks pass.

- 2026-12-17: Follow-up from the paint UI review. Escape now cancels a live
  layer-opacity drag as well as a live stroke (`PaintUi::has_live_edit`), with
  a test for the opacity path. Moved `--demo-paint` timing/reporting into
  `PaintUi` methods and made its fields private. `PaintGpuSync::new` now
  computes `matches_shown` from paint and mesh, and `paint_ready` uses the same
  helper. Removed the per-sample `matches_mesh` check from `paint_drag_to`,
  shared the ray-hit helper between `paint_uv_at` and `draw_paint_ring`, shared
  the readiness/no-surface status helpers, and extracted the layer-opacity
  control. Cleared a stale opacity snapshot when paint is not ready. Workspace
  has 517 tests; all five checks pass.

- 2026-12-17: Live Xvfb interaction check of tool-change cancellation. On a
  private 1280×800 Xvfb display (llvmpipe GL), opened a cube painted #e06030,
  switched to Paint mode, and used XTest to press and drag a real brush stroke
  across the left face. The live GPU dab was visible in the viewport (11,605
  changed pixels against the baseline crop) and the status said `paint: drag to
  paint`. With the button still held, pressed `E`, configured as the Paint Fill
  shortcut: the rail switched to Fill, the status changed to `paint: click a UV
  island to fill it`, and the viewport crop matched the baseline with 0 changed
  pixels. Releasing the button and moving the pointer off the viewport kept 0
  changed pixels; the status bar had shown `undo 1 · io.load` after the tool
  switch, so no history entry was added. No source files changed; tests remain
  517 (verified with `cargo test --workspace --offline -- --list`).

- 2026-12-17: Live Xvfb interaction check of layer-opacity Escape cancellation.
  On a private 1280×800 display (llvmpipe GL), opened a cube painted #e06030,
  switched to Paint mode, opened the right panel (`N`), scrolled to the Paint
  section, and used XTest to drag the layer-opacity field from 1.00 to 0.50.
  Mid-drag the live GPU composite lightened the cube (135,644 changed viewport
  pixels against the baseline crop) and the field showed 0.50. With the button
  still held, pressed Escape: the field returned to 1.00, the viewport crop and
  opacity-value pixels matched the baseline (0 changed pixels), the status
  changed to `paint edit cancelled`, and the status bar still showed
  `undo 1 · io.load`. Releasing the button in place and moving the pointer away
  kept 0 changed viewport and opacity-value pixels, so no history entry was
  added. Production code did not change. The headless test
  `escape_cancels_a_live_paint_opacity_drag_without_history` was extended to
  move the pointer after Escape before release; egui aborts dragging on
  Escape, so opacity stays 1.00 and no undo step is added. Tests remain 517.

- 2026-12-17: Added the Paint-mode UV map panel and hover link to the model.
  `Paint::point_at_uv` maps a UV point to the first containing face's
  interpolated 3D point (inverse of `uv_at_point`), and `Paint::uv_triangles`
  triangulates the UV layout for drawing; core test
  `uv_point_mapping_round_trips_and_rejects_gaps` checks every cube face
  centroid round-trips and uncovered, out-of-range and non-finite UVs return
  `None`. `paint_ui.rs` adds a Paint-only resizable right panel `UV map`
  (`paint_uv_panel`; drawn before the viewport so it sits between viewport and
  the N-toggled right panel) with a 4×4 grid, filled UV triangles, island
  outlines, an amber pointer ring and a `u`/`v` readout; when the pointer is
  over an island the matching world point is stored in `PaintUi::uv_hover` and
  `draw_paint_uv_hover` draws a round amber halo/ring/dot marker on the model.
  Hidden points are depth-checked against the nearest ray hit and get a dashed
  muted ring (no amber dot), a muted UV pointer ring and a ` · hidden` readout.
  The panel shows an Auto unwrap prompt before paint is ready and has a
  plain-language hover hint. App test
  `paint_uv_panel_marks_the_model_under_the_hovered_island` checks the square
  panel layout, marker position (within 1 px of the projected face centroid),
  painted amber ring and centre-dot circle shapes, readout text, a back-facing
  island's hidden readout and dashed style, clearing over a UV gap and pointer
  leave, and absence in Model mode; the hint test includes `UV Editor`. Core
  test `uv_point_mapping_round_trips_and_rejects_gaps` also checks every UV
  corner and a 16-side cylinder with two n-gon caps. Live Xvfb check (1280×800,
  llvmpipe GL) on a #e06030-painted cube: hovering the top-left island at
  (1100, 95) showed `u 0.15  v 0.22` in the panel and the round amber marker
  at (665, 316) on the right cube face; hovering the gap at (1134, 95) removed
  the viewport marker and restored the prompt; hovering the middle island at
  (1150, 95) showed the marker at (645, 447) on the lower right face and the
  hint tooltip did not clear it. A follow-up live check hovered the bottom row:
  the left island gave the solid amber marker on the visible top face at
  (577, 241) with u/v 0.15/0.74, the middle island gave the dashed muted ring
  with the muted UV pointer ring over the model at (505, 455), and the right
  island gave the solid amber marker on the visible front face at (478, 418).
  Pressing `N` kept the UV panel left of the right panel; pressing `1` hid it
  in Model mode. Scratch files and Xvfb were removed. Workspace has 519 tests;
  all five checks pass.

- 2026-12-17: Moved the Model Draw options into a reusable branching side panel.
  Added `crates/simp-app/src/branch_panel.rs` with generic `BranchOption<T>`,
  `BranchPanel<T>`, `BranchResult<T>` and `show(...)`: it draws an exact 124 px
  `egui::Panel::left` to the right of the tool rail with a title, icon buttons
  using `paint_icon_button`, hover hints via `hover_hint`, hit labels, an
  optional note, and returns the clicked value plus panel rect; empty options
  hide it. `App::branch_panel_ui` calls it after `rail` and before the viewport
  and stores `branch_rect`; currently only Model + Draw shows the `Draw options`
  panel with Line/Rect/Circle/Arc/Poly and `D swaps the type`, using the same
  hit labels and hints as before. Removed the old Draw branch from
  `model_shelf` so the base Model shelf (primitives, pick modes, snap, selection
  actions) stays visible while Draw is active. Added `branch_panel.rs` to the
  hint-helper source-guard scan and added app test
  `draw_options_live_in_a_branch_panel_right_of_the_rail` checking the panel is
  absent for other tools, sits right of the 100 px rail and meets the viewport,
  options fit and do not overlap, the Model shelf stays visible, the Circle hint
  works, clicking changes the shape and stays in Draw, switching to Move closes
  the panel and widens the viewport, and everything fits at 720×480. Live Xvfb
  check (1280×800, llvmpipe GL) on a cube: pressing D showed `Draw options`
  directly right of the rail with the five buttons, `Rect` selected, the viewport
  shifted 124 px right and the base shelf visible; hovering Circle showed `Drag
  on a face to draw a circle`; clicking Circle selected it and the status read
  `draw (Circle): drag on a face`; pressing 2 hid the branch panel in Sculpt
  mode. Two existing Draw tests now recompute their screen points after a tool
  switch because closing the branch panel widens the viewport. Scratch files and
  Xvfb were removed. Workspace has 520 tests; all five checks pass.

- 2026-12-17: Follow-up from the audit of the branch panel. Moved the shared
  `paint_icon_button` painter out of `main.rs` into `crates/simp-app/src/widgets.rs`
  so `branch_panel.rs` no longer depends on the root app module; rail, shelf and
  branch panel use the same function. The branch panel now wraps its content in
  a vertical `ScrollArea` and sizes option buttons to the available width so
  long option lists for other tools scroll at small heights. Added module test
  `branch_panel::tests::branch_panel_returns_custom_values_and_hides_when_empty`
  passing a custom `u8` choice type through `show` and checking an empty option
  list returns `Rect::NOTHING`; extended the app branch test to open the `N`
  right panel at 720×480 with the branch panel visible and check the viewport
  still has usable width. Workspace has 521 tests; all five checks pass (one
  full test run hit a transient SIGSEGV in unrelated `simp-render` GPU tests;
  the rerun passed).

- 2026-12-17: Camera controls rework. Middle-drag now orbits instead of
  right-drag; horizontal orbit is reversed (drag right moves the camera right,
  so the model appears to turn left) and slowed from 0.01 to 0.004 rad per
  point (`ORBIT_SPEED`). Ctrl+middle-drag zooms exponentially by vertical drag
  (`DRAG_ZOOM_SPEED`, 0.004 per point; drag up zooms in), Alt+middle-drag pans
  the camera target so the model centre follows the pointer at the target
  depth (`OrbitCamera::pan`), and right-drag no longer moves the camera.
  Added `OrbitCamera::zoom_by`.
  Tilt the wheel left/right for undo/redo via raw horizontal line
  `MouseWheel` events; trackpad point swipes and Ctrl/Alt tilts are ignored.
  Live XTest under Xvfb showed X11 sends a press and release wheel event per
  tilt, which ran two undo steps; added `TILT_DEBOUNCE` (0.15 s) collapsing the
  same-direction pair into one step and updated the interaction test to send
  press/release pairs. Added camera tests for `zoom_by` and `pan` and app tests
  for reversed/slower orbit, right-drag inert, Ctrl zoom, Alt pan following the
  pointer, and tilt undo/redo debounce. Live Xvfb checks with XTest confirmed
  middle-drag orbit, Ctrl+middle zoom in, Alt+middle pan, and tilt undo/redo
  one step each. Workspace has 528 tests; all five checks pass. Scratch files
  and Xvfb were removed.

- 2026-12-17: Camera controls audit follow-up. Moved camera input policy out of
  `main.rs` into `crates/simp-app/src/camera_input.rs`: `drag` (modifier
  dispatch), `wheel_zoom`, `TiltGate` (tilt event filtering and press/release
  debounce) and `configure_scroll`. Fixed Alt disabling ordinary vertical
  wheel zoom: `configure_scroll` sets egui's `vertical_scroll_modifier` to
  `NONE` so Alt plus vertical wheel still zooms while Alt plus horizontal tilt
  stays horizontal and is ignored, instead of being remapped to zoom. Added
  unit tests pinning exact orbit speed (0.004 rad/point), reversed horizontal
  direction, downward pitch, Ctrl zoom, Alt pan, wheel zoom and tilt gate
  behavior, plus an interaction test for Alt+wheel zoom and Alt+tilt no-zoom;
  tightened the orbit interaction test to 0.4 rad per 100 px and added a
  vertical drag check. Workspace has 533 tests; all five checks pass. Scratch
  files and Xvfb were removed.

- 2026-12-17: Camera controls review pass. No behavior drift found. Simplified
  `camera_input`: call `configure_scroll` once in `App::new` instead of every
  `raw_input_hook`, drop the no-op zero guard in `wheel_zoom`, add an orbit
  sign comment, and cover a same-frame tilt press/release pair in the gate
  test. Workspace has 533 tests; all five checks pass.

- 2026-12-17: Edge and vertex picking wiggle room and hover highlight.
  Raised the hit distance from 14.4 px (`REACH * 1.6`) to `PICK_REACH` = 22 px
  screen-space points for vertices and edges. `nearest_edge`/`nearest_vert`
  now take an optional hit face and fall back to the whole mesh when the
  pointer is just outside the silhouette, so clicks there still pick instead
  of clearing. Added `draw_pick_hover` for a slight translucent amber
  `PICK_HOVER` edge line (3 px) or vertex dot (5 px), drawn under the selection
  and shown only outside drags and Draw/Slice/Push/Pull. Face and Object
  picking are unchanged. Added
  `edge_and_vertex_picks_have_wiggle_room_and_hover_highlights` covering the
  edge highlight, an 18 px edge click, and a silhouette vertex highlight and
  click 10 px outside the mesh footprint. Live Xvfb checks at 1280×800 showed
  the vertex dot and top edge highlight. Workspace has 534 tests; fmt, clippy,
  tests, docs and build pass (one full test run hit the known transient
  `simp-render` GPU-test SIGSEGV; rerun passed). Scratch files and Xvfb were
  removed.

- 2026-12-17: Edge and vertex picking review pass. No behavior drift found.
  `nearest_edge`/`nearest_vert` now return only the picked id and track the
  best distance directly. A new `pick_target` shares the face, edge and vertex
  lookup between `click_select` and `draw_pick_hover`, so the highlight always
  matches the click; `draw_pick_hover` checks both targets without a duplicate
  mode match. Extended
  `edge_and_vertex_picks_have_wiggle_room_and_hover_highlights` with a 24 px
  beyond-reach miss, Draw-mode hover suppression, and a Face-mode check that
  near-silhouette misses show no highlight and still clear. Workspace has 534
  tests; all five checks pass (one full test run hit the known transient
  `simp-render` GPU-test SIGSEGV; the rerun passed).

- 2026-12-17: Import Reference Sheets. Added `crates/simp-app/src/reference.rs`
  with `ReferenceSheets`, `SheetSlot::{Front,Side,Back}` and
  `reference_alpha`: front +Z at z = 0, side +X at x = 0 and back -Z at z = 0
  sheets with shared height (default 1.0 m, range 0.05..=100 m), width from
  image aspect, bottom corners at y = 0 and origin-centred; near-edge-on sheets
  are culled with `normal.dot(to_eye) > to_eye.length() * 0.05`. Images decode
  as PNG/JPEG with a direct `image` 0.25 dependency (png + jpeg features) and
  draw as tinted egui textured meshes over the viewport after the GPU pass.
  Added the right-panel top button `Import Reference Sheets` and modal
  `reference_ui` (Front/Side/Back Choose/Clear rows, Sheet height, Clear all,
  Close), picker `Purpose::ReferenceImage` (PNG/JPEG, `Use image`), Settings
  `reference_transparency` slider 0..=100% (default 50, saved as JSON key,
  clamped on load). Added 3 reference unit tests, a picker test, settings
  coverage and the app test
  `reference_sheets_import_scale_floor_transparency_and_clear`; all new
  controls have hints and hover tests. Workspace has 539 tests; fmt, clippy,
  tests, docs and build pass.

- 2026-12-17: Import Reference Sheets audit follow-up. Applied JPEG EXIF
  orientation in `ReferenceSheets::load` (`ImageDecoder::orientation` +
  `DynamicImage::apply_orientation`) so rotated phone JPEGs keep the right
  orientation and aspect, and added
  `jpeg_images_load_and_exif_orientation_rotates_them` with a real JPEG decode
  (orientation 6 swaps 20×10 to 10×20). Replaced the silent
  `unwrap_or(SheetSlot::Front)` fallback with an explicit error, folded the
  duplicated slot match in `world_corners`, fixed the stale picker module doc,
  and extended `reference_sheets_import_scale_floor_transparency_and_clear` to
  hover-check Side/Back Choose, Clear, Clear all and Close hints as well as
  Import, height and the Settings slider. Sheets stay an egui overlay over the
  viewport with no depth test by design; app-only and not saved. Workspace has
  540 tests; all five checks pass.

- 2026-12-17: File picker icon view and preview pane. Replaced the vertical
  list in `crates/simp-app/src/picker.rs` with a 400 px icon grid (88×102 tiles:
  amber folder icon, page icons with SIMP/GLB/IMG badges, real image thumbnails
  decoded at ≤128 px through the shared EXIF-aware `reference::decode_image`),
  plus a 200 px `Preview` pane with a placeholder, a fitted image preview
  (≤480 px) with name, `Image · W × H pixels`, size and path, folder/model
  details, and `Cannot preview this image.` for broken files. Added
  single-click select and preview, double-click folder open/file confirm, typed
  name clearing selection, `Refresh` button, truncated path label with hint,
  and auto-selection/preview of the prefilled Save As/Import file. Fixed modal
  height growth by replacing the horizontal-layout `ui.separator()` with a
  fixed-height divider; modal fits 720×480. Added four picker unit tests and
  app test `picker_icon_grid_preview_fits_720_and_uses_an_image`. Live Xvfb
  check at 1280×800 confirmed thumbnails, preview pane and loading front.png
  through the picker; scratch files and Xvfb were removed. Workspace has 545
  tests; fmt, clippy, tests, docs and build pass.

- 2026-12-17: File picker audit follow-up. Applied the useful findings from the
  audit: selecting a folder now clears the file name so Save/Open cannot act on
  the previously selected file; thumbnails decode lazily only for visible tiles
  and at most 4 per frame, so large photo folders do not decode everything on
  the first frame; tiles report `WidgetInfo::selected`, paint a focus outline,
  and support keyboard Enter/Space to open a folder or confirm a file; moved
  `decode_image` from `reference.rs` to a neutral `image_file.rs` shared by
  reference sheets and the picker. Added picker tests for folder name
  clearing, spread-out thumbnail decoding and keyboard folder opening, and
  fixed the PLAN live-check note that claimed a model thumbnail in the image
  picker. Workspace has 548 tests; all five checks pass.

- 2026-12-17: File picker icon view review. Fixed a behavior drift: selecting a
  folder cleared the file name even when it was typed or prefilled, so
  double-clicking into a folder lost the Save As name. `name_from_tile` now
  records a name filled by a file tile; folder selection clears only that
  name, while typed and prefilled names survive folder navigation. Removed
  the dead image arm from `file_kind`, shared `file_icon_style`'s IMG fallback
  colour and one `ERROR_COLOR`, replaced `extension_lower` with one
  `has_extension` helper and one `IMAGE_EXTENSIONS` list, and merged the
  duplicate preview frame drawing. Test
  `default_and_typed_names_survive_folder_navigation` types through the real
  text field. Workspace has 549 tests; all five checks pass.

- 2026-12-17: Basic procedural generator. Added
  `crates/simp-core/src/mesh/generate.rs` with 17 deterministic low-poly kinds
  (`plant`, `fern`, `tree`, `pine`, `mushroom`, `coral`, `shell`,
  `spiral_shell`, `biped`, `quadruped`, `fish`, `snake`, `octopus`, `squid`,
  `spider`, `insect`, `bird`), closed-part builders, ground/scale handling and
  `check::check` validation. Wired `mesh.generate` into `COMMANDS` with
  `kind`, `seed` (default 0) and `size` (default 1.0, clamped 0.05..=100 m),
  added docs metadata and regenerated `docs/ai/TOOLS.json` and
  `docs/ai/MANUAL.md`. Added core and tools tests; CLI `simp run` + `simp
  check` passed for all 17 kinds. Workspace has 555 tests; all five checks
  pass.

- 2026-12-17: Procedural generator audit follow-up. Removed `abs()` from the
  size clamp so negative sizes clamp to 0.05 m; switched the RNG to xorshift64
  with a distinct nonzero 64-bit state per seed, closing the seed 0 and
  `0x9e37_79b9` collision; derived the docs kind enum and manual list from
  `generate::KINDS`; shared the default-size helper. Added tests for size
  clamping, distinct seed streams, and generation clearing hair, mask, paint
  and the tessellation preview with undo restoration. Workspace has 557 tests;
  all five checks pass.

- 2026-12-18: Procedural generator visual check. Core generator tests (6) and
  tools generator tests (4) passed. CLI `simp run` plus `simp check` passed for
  all 17 kinds; repeated seed 7 runs gave identical `.simp` files and seed 8
  differed for every kind. Rendered all 17 kinds in the GUI on private Xvfb
  `:97` (1280×800, GL) and saved full-window shots to
  `shots/generator/<kind>.png`; every run logged `valid: true` and all shapes
  were recognizable in the inspected overview.

- 2026-12-18: Autosave recovery and atomic saves. `.simp` JSON and painted ZIP
  saves now write a sibling temp file, sync it and rename it over the target;
  a failed write or rename removes the temp file and leaves the old save. App
  Open and `--open` startup check for a newer `<file>.autosave` (strictly later
  modified time) and show a modal with its UTC timestamp and Recover/Discard
  buttons; Recover loads it and marks the document unsaved, Discard deletes it,
  and successful saves remove the autosave. Added core and app tests, checked
  the dialog live on private Xvfb `:97` at 1280×800, and updated MAP/PLAN/
  AGENTS. All five checks pass with 564 tests.
- 2026-12-18: Audit follow-up on autosave recovery. Recovery now also appears
  when the saved file is missing or corrupt (the picker closes and the modal
  shows the saved-file open error); `after_save` is shared by Save, Save As and
  command-bar `io.save` so path, dirty mark and stale autosaves stay in sync.
  Added tests for preserving old save bytes on a failed temp write, corrupt and
  missing saved files, failed Discard, 720×480 error fit and command-bar save,
  and removed a dead test line. All five checks pass with 568 tests.
- 2026-12-18: File picker navigation, search, new folder and last folder. The
  picker grid now has arrow-key navigation by row and column with focused and
  scrolled selection, type-to-search filtering (type anywhere or use the
  Search field, Backspace removes a character), and a New folder button with
  an inline validated name prompt and unique default names. The last shown
  folder is saved in settings.json (`last_folder`, `Settings` now `Clone`
  instead of `Copy`, `store_settings` takes `&Settings`) and reused at the next
  picker open, with fallback when the folder is gone. Added focused picker,
  settings and app tests for 720×480 fit including prompt error, keyboard
  navigation, filtering, creation/cancel/validation, remembered folder across
  launches; updated hover hint and Tab tests. Audit fixes: the New folder
  prompt selects the default name so typing replaces it, errors focus and
  select the failed name for immediate retry, Up/Down in the focused Search
  field select the first filtered result while Left/Right stay in the field,
  arrow rows use the measured grid column count, and the last folder saves
  only when the picker finishes (not every open frame). Added tests for error
  retry and offscreen scroll into view; 576 tests. Live Xvfb `:97` at 720×480
  (GL) showed the picker with the Search row and New folder button. All five
  checks pass with 576 tests.
- 2026-12-18: Start M5b Animate with the core bone and weight model in
  `crates/simp-core/src/rig/` (`mod.rs`, `skeleton.rs`, `weights.rs`,
  `tests.rs`). Added `Bone` and validated one-root `Skeleton` (max 256 bones,
  add/move/reparent, queries, rest world/local and inverse bind transforms
  with +Y along the bone), 17 `MAIN_BONES` name constants, `Influence` and
  `SkinWeights` (up to 4 normalized influences per vertex, one-bone weight
  paint preserving sum 1, bone-count changes, validation of empty vertices,
  sums off by >1e-4 and bad bones/values), and `Rig` tying the two with count
  validation against a mesh. 14 focused core tests. Review fixes: subnormal
  weight normalization divides by the sum instead of overflowing the
  reciprocal; rest checks reject finite endpoints whose difference or length
  is not finite; vertex weight lookups panic out of range like slice indexing;
  the dead root-detach branch is removed. Auto-bone, pose, presets, timeline,
  `.simp` storage, check reporting and GLB skin/clips are not built yet.
  Updated AGENTS/MAP/PLAN §35. All five checks pass with 590 tests.
- 2026-12-18: Reference image crop second dialog. After a reference image is
  chosen in the picker, the decoded source opens a `Crop Reference Image`
  modal with a preview (dimmed outside, gold crop outline), `Crop size` readout,
  four percent trim sliders `Trim left/right/top/bottom`, `Reset`, `Apply` and
  `Cancel`; Apply loads the cropped pixels and reopens the Reference dialog,
  while Cancel/Escape/backdrop return unchanged. Added `CropRect` and
  `SheetSource` plus `ReferenceSheets::load_source`, giving each slot its own
  cropped texture, size, aspect and name so the same image file can fill
  Front, Side and Back at once with independent crops. Updated reference and
  picker app tests and added a two-view simultaneous-crop test. Audit
  follow-up: removed the unreachable error label/disabled Apply path, used
  `usize` crop pixel offsets, truncated the crop dialog file line, and added a
  720×480 test for a long file name, pointer slider click, Reset and Escape.
  Updated AGENTS/MAP/PLAN §36. All five checks pass with 594 tests.
- 2026-12-18: Procedural bone animations core in
  `crates/simp-core/src/rig/procedural.rs`: model-space `BoneMotion` offsets
  and `ProceduralAnimation::{Round,Shuffle,Wiggle}`. Round Path has an
  editable closed Catmull-Rom loop (3..=64 curvature points, `set_point`,
  `set_curvature_points`, `reset_points`), size/direction/tilt transforms,
  speed/duration, and per-bone `RoundPhase` radio roles (`Primary`/`Alternate`)
  with `alternate_by` and `offset` in turns. Shuffle Path ping-pongs end to end
  along a direction with `rotation` around the path, `rotation_speed` and a
  pink `SWIRL_PINK` helix preview (`swirl_points`, radius from path length).
  Wiggle creates an individual XZ ellipse path per selected bone with phase
  spaced across the selection. All setters validate without changing old
  state. Audit follow-up: `set_direction` rotates on the shortest arc so
  changes stay continuous near model Y; shared frame basis for round paths and
  swirl; swirl preview spins with rotation speed and scales with length;
  non-finite times idle safely; added skeleton-anchored `model_path_for_bone`,
  `sample_skeleton`, Wiggle `individual_model_paths`, `Rig` bridge methods,
  and selection validation (`UnknownBone`/`DuplicateBone`). 15 tests, re-exports
  and AGENTS/MAP/PLAN §37. All five checks pass with 609 tests.
- 2026-12-18: Auto-bone, distance weights, pose deformation and weight-paint
  UI/commands. Added `rig/auto.rs` (`auto_bone`, `distance_weights`,
  `AutoBoneError`), weight brush types and `paint_weights` in `rig/weights.rs`,
  and `rig/pose.rs` (`Pose`, `BonePose`, `PoseError`, skinning and deformation).
  Added commands `rig.auto_bone`, `rig.distance_weights`, `rig.weight_paint`,
  `rig.pose`, `rig.reset_pose` with schemas and regenerated docs/ai; Document
  now stores Rig and Pose in an 8-tuple history, resets them on mesh changes,
  and `.simp` files store/load optional rig and pose. Added app `Mode::Animate`
  with Auto Bone/Distance Weights/bone picker/brush shelf, Paint/Erase rail,
  right-panel rig controls, weight-color overlay, brush ring, and one-undo
  drag/click weight strokes. New tests: 5 core rig, 1 tools, 1 app. All five
  checks pass with 618 tests. Follow-up: Animate mode shows deformed mesh,
  posed skeleton and posed weight overlay/hit tests; right-panel pose angle
  fields preview live and commit one command; whole-object transforms move the
  rig (`Rig::transform_rest`) and other geometry changes clear stale rig/pose;
  history uses named `DocState`; click erase status fixed; added core
  transform test and tools lifecycle test (618 tests).
- 2026-12-18: Crop dialog layout check on a private Xvfb display at 720×480
  and 1280×800 with a 114-character image name, real pointer input for trims,
  Reset, Cancel and Apply. Found that Apply widened the Reference Sheets dialog
  off screen at 720×480 because the long Front file name had no width limit.
  Fixed the row to reserve button space and truncate the name (hover shows the
  full name), and truncated the status bar's second line with a hover hint.
  Extended `crop_dialog_handles_long_names_slider_reset_and_escape_at_720` to
  apply the long-named image and check the returned dialog, buttons, status
  line, name/button spacing and full-name tooltip. Verified the final layout
  visually at 720×480 and 1280×800. All five checks pass with 618 tests.
- 2026-12-18: Rig persistence and `simp check` rig checks. `.simp` rig
  skeleton and per-vertex weights round-trip in plain JSON and painted ZIP;
  `RigFile::to_rig` now rejects unweighted vertices and raw weight sums not 1
  so load/save do not normalize bad data. `DocFile::load_for_check` returns the
  raw rig; `CheckReport` gains five rig fields and a summary line, and
  `check_with_rig_on`/`check_with_rig_file_on` validate the skeleton and
  influence lists (unweighted vertices, bad sums, out-of-range/duplicate/
  non-finite weights) against the cage; CLI and tools/MCP `check_document` use
  them. Tests: 2 core io, 1 core check, 1 app CLI; tools test extended. All
  five checks pass with 622 tests.
- 2026-12-18: Generator panel in the app. The right panel (N) now has a
  Generator section in `crates/simp-app/src/generator_ui.rs` (`GeneratorUi`
  state plus `controls`, `label`, `kind_hint`, `status`) with a kind dropdown
  over `generate::KINDS`, u32 seed and 0.05..=100 m size fields and a Generate
  button. Generate runs `mesh.generate` through `App::run` (the command
  registry stays the only geometry path), frames the view and records one undo
  step. Kind hints use `a`/`an` (`Generate an octopus.`). The Settings checkbox
  moved directly under Import Reference Sheets so it stays above the fold at
  720×480, and the first-run screen gained a `Generate…` button that opens the
  right panel. Two app interaction tests cover kind/seed/size drags and typed
  entry with 0.05/100 m clamping, command parity, undo, first-run entry,
  720×480 fit, hint wording, scrolling the kind list to octopus and bird, and
  generating a bird. Manual, `docs/ai`, AGENTS, MAP and PLAN §40 updated. All
  five checks pass with 624 tests.
- 2026-12-18: Headless `simp shot` command. Added
  `crates/simp-render/src/shot.rs` (`SHOT_SIZE` 1280×800, `ShotView` presets in
  one `ALL` table and camera framing, `HeadlessScene`, wgpu `render`) and CLI
  `simp shot <file.simp> [--view iso] --out <png>` in `simp-app`
  (`run_shot_file`): rejects `--out` resolving to the input `.simp`, loads and
  validates `.simp` via `io.load`, uses the effective/preview mesh, applies a
  saved non-rest pose through the shared `apply_display_pose` helper, shows
  matching paint through shared `paint_uvs` and saved hair, renders without a
  window and writes PNG through temp-file-then-rename `write_png`. Bad view,
  same-path output, missing file, empty mesh, GPU and write errors exit 1
  without writing. Added app test `cli_shot_renders_simp_to_png_headlessly`
  (clap parse/default view, same-path rejection, error cases, 1280×800 PNG,
  visible cube, iso vs front pixels, write error, painted/haired cube).
  Generated manual and `docs/ai`, AGENTS, MAP and PLAN §41 updated. Verified the
  real binary under unset DISPLAY/Wayland on a saved cube and inspected   the 1280×800 PNG. All five checks pass with 625 tests.
- 2026-12-18: Remade the AppImage with the current code (including `simp shot`).
  `./packaging/build-appimage.sh` wrote `dist/SIMP-0.1.0-x86_64.AppImage` (7.8
  MB, 8,124,920 bytes, sha256 `3511b731…77b307`), `.sha256` and `dist/README.md`.
  Verified checksum OK, `--version`, and, under unset DISPLAY/Wayland with
  `APPIMAGE_EXTRACT_AND_RUN=1`, `run`/`check`/`shot` of a cube (`shot` wrote a
  1280×800 PNG); a clean Xvfb `--open --frames 5 --ui-shot` GUI run also passed
  and wrote a 1280×800 PNG. MAP and PLAN sizes updated.
- 2026-12-18: Ran `packaging/check-ubuntu2204.sh` on the rebuilt AppImage. It
  downloaded a clean Ubuntu 22.04.5 rootfs (libc6 2.35-0ubuntu3.8, libstdc++6
  12.3.0-1ubuntu1~22.04, Xvfb 21.1.4, Mesa 23.2.1 lavapipe Vulkan) and exited
  0: checksum OK, `--version` printed `simp 0.1.0`, `run`/`check` and the Xvfb
  `--open --frames 5 --ui-shot` GUI run passed (`wrote /work/shot.png
  (1280x800)`, rendered 9 frames in 0.78 s, status `opened /work/cube.simp`).
  `target/ubuntu2204-check.png` (1280×800) shows the normal window and cube;
  the `/tmp` work directory was removed. No source or packaging files changed.
- 2026-12-18: Browser editor demo on WebAssembly. Added wasm-only
  `crates/simp-app/src/web.rs` (eframe `WebRunner`, hidden file input for Open/
  Import GLB/Reference, `showSaveFilePicker` with Blob-download fallback,
  localStorage settings, result inbox), `web/index.html`, `style.css`,
  `index.js`, `packaging/build-web.sh` and `packaging/README-web.md`; cfg-gated
  native CLI/window/picker/autosave/shot code in `main.rs` with a wasm
  `simp_start` export, default `Args` and `web_time::Instant`. Added shared
  byte document IO (`DocFile::to_bytes`, `load_with_paint_and_rig_bytes`,
  `zip::store_bytes`, `Document::{file_record,to_simp_bytes,load_simp_bytes,
  import_glb_bytes}`), settings text helpers, image/reference byte decoders,
  and deterministic wasm 6-chart box unwrap in `Paint::unwrap` (xatlas stays
  native). Browser generators limited to plant, fern, tree, pine, mushroom and
  coral via `AVAILABLE_KINDS`/`kind_available` with a browser note in the panel.
  Added four tests (629 workspace tests). Built `dist/web/` (wasm-bindgen-cli
  0.2.130 in `target/web-tools`; release wasm ~12 MB). Browser check in
  Firefox 162 under Xvfb `:97` with WebGL 2 llvmpipe driven by Marionette:
  page started; `Ctrl+O` through a mocked browser file input opened a cube
  `.simp`; `Ctrl+Shift+S` via mocked `showSaveFilePicker` reported `saved
  saved-copy.simp` and `Ctrl+S` reported `downloaded saved-copy.simp`; both
  files were byte identical to the input and passed native `simp check`; the
  Generator dropdown showed exactly the six kinds; toggling selection icons
  wrote `simp.settings.v1` to localStorage and survived reload. The first
  save test exposed stale wasm memory in the async save bridge; fixed by
  copying bytes to a JS `Uint8Array` before any await and rebuilt. Headless
  Firefox had no WebGL 2 here, so the GUI check used Xvfb. All native checks
  (fmt, clippy -D warnings, 629 tests, rustdoc, build) and wasm check pass;
  AGENTS, MAP and PLAN §42 updated.
- 2026-12-18: Browser demo audit follow-up. Fixed `packaging/README-web.md`
  to list `pkg/snippets/` (imported by `simp_app.js`) and to state that Save
  on a named document downloads while Save As (and Save on an untitled file)
  uses `showSaveFilePicker` when present; copied the note to `dist/web/README.md`.
  Ran extra Firefox 162 / Xvfb `:97` Marionette checks: a painted ZIP `.simp`
  opened showing the red cube, saved through the mocked save picker to a 6,789
  byte ZIP that passed native `simp check` (64 px paint, 1 painted layer, 6 UV
  faces); choosing `packaging/simp-256.png` with `Import Reference Sheets` ->
  Front Choose showed the crop dialog, Apply loaded the front sheet (`loaded
  front reference: reference.png`) and the sheet drew in the viewport, and a
  second pick with Cancel returned to the dialog with the old sheet kept
  (`reference crop cancelled`). The auditor also verified GLB import
  (`imported tri.glb`) in Firefox. No source changes after the save-buffer fix;
  AGENTS, MAP and PLAN §42 updated with these checks.
- 2026-12-18: Removed wasm-only scaffolding in the browser demo. `mod picker`,
  `App.picker`, the `picker_ui` call and `image_file::decode_image` are now
  desktop-only (`cfg(not(target_arch = "wasm32"))`); wasm uses a small local
  `PickerPurpose` enum and `picker_open`/`close_picker` helpers, and the
  `picker_ui` wasm stub is gone. Replaced `App.settings_file:
  Option<PathBuf>` with `App.settings_storage: Option<SettingsStorage>`
  (`File(PathBuf)` on desktop, `Browser` on wasm, `None` in tests without
  storage); `start_with` and `save_settings` use it, so wasm no longer creates
  a fake `settings.json` path, and `SETTINGS_FILE` is desktop-only. Rebuilt
  `dist/web`. fmt, clippy `-D warnings`, 629 tests, rustdoc, native build and
  wasm check pass; AGENTS, MAP and PLAN §42 updated.
- 2026-12-18: Browser work recovery audit follow-up. Fixed the modal copying
  the whole recovery byte buffer every frame: `autosave_ui` now borrows the
  offer and clones only name/timestamp/error, while Restore and Discard take
  the offer. Added `clear_web_recovery_status` so Save, Open and GLB import
  clear the copy and append a warning on storage failure. Removed the unread
  record `version` field and the wasm-only `autosave_offer` phantom field.
  Rebuilt `dist/web`; all checks pass (fmt, clippy `-D warnings`, 629 tests,
  rustdoc, native build, wasm check, `packaging/build-web.sh`). Isolated
  Firefox 162 / Xvfb `:97` check passed: quota failure showed `could not save
  recovery copy: QuotaExceededError` and kept the old copy; untitled restore
  and discard worked; painted ZIP recovery restored the red cube with matching
  `doc.json`, `preview.png` and `tex/base/0.png`; Save downloaded
  `painted-cube.simp` and cleared the copy; invalid-byte Restore kept the modal
  with the error and Discard worked; corrupt records were removed. AGENTS, MAP
  and PLAN §42 updated.
- 2026-12-18: Added browser work recovery. Wasm `App::autosave` keeps one
  recovery copy of unsaved changes (untitled documents too) in browser
  `localStorage` under `simp.recovery.v1` every 5 s via `web::store_recovery`
  (JSON with name, UTC timestamp, untitled flag and base64 `.simp` bytes; quota
  errors go to the status line). Startup loads the copy into
  `App::web_recovery_offer` and shows a `Restore unsaved work` modal with
  `Restore`/`Discard`; Restore loads it, marks it dirty, clears the file handle
  and keeps the copy until Save or Discard. Discard, successful Save/Open and
  GLB import clear the copy. Updated `packaging/README-web.md` and rebuilt
  `dist/web`. Firefox 162 / Xvfb `:97` isolated X11 smoke test passed: cube
  created a 1179-byte recovery copy that refreshed every 5 s, reload showed the
  modal, Restore brought the cube back with the copy kept, discard flow removed
  it and the next reload showed no prompt, and after Restore `Ctrl+S` downloaded
  `untitled.simp` (1179 bytes) and cleared the copy (next reload showed no
  prompt). fmt, clippy `-D warnings`, 629 tests, rustdoc, native build, wasm
  check and `packaging/build-web.sh` pass; AGENTS, MAP and PLAN §42 updated.
- 2026-12-18: Browser Save now overwrites the current `.simp` file through a
  file handle from Open (`showOpenFilePicker`) or Save As
  (`showSaveFilePicker`), and downloads only when no handle exists. The JS
  bridge stores handles in a map and returns opaque `handleId`s; `App` keeps
  `web_file_handle` only on a successful open or save, so failed opens and
  cancelled Save As dialogs keep the old handle. Updated `packaging/README-web.md`
  and rebuilt `dist/web`. Firefox 162 / Xvfb `:97` Marionette check with mocked
  pickers/handles passed: Open via picker, corrupt second open kept the old
  handle, Save overwrote the open handle (no picker/download), Save As switched
  handle and Save overwrote the new handle, cancelled Save As kept it, and with
  picker APIs removed after reload Open used the file input and Save downloaded
  identical bytes. fmt, clippy `-D warnings`, 629 tests, rustdoc, native build,
  wasm check and `packaging/build-web.sh` pass; AGENTS, MAP and PLAN §42 updated.

- 2026-12-18: Added repeatable browser smoke script `packaging/smoke-web.py`.
  It serves `dist/web/` on a private `127.0.0.1` port, starts its own Xvfb
  display and temporary Firefox profile, drives Firefox through Marionette
  with only the Python standard library, and mocks the file pickers, handles
  and download capture in the page. Checks Open via picker handle, Save
  overwriting the open handle, Save As switching handles, cancelled Save As
  and failed Open keeping the old handle, hidden file input Open and Save
  download fallback with pickers removed, and the icons-only setting saving,
  reloading as on and toggling off. Updated `packaging/README-web.md`,
  `AGENTS.md`, `MAP.md` and `PLAN.md` §42. Ran the script on Firefox 162 /
  private Xvfb with WebGL 2 llvmpipe against current `dist/web`: all checks
  passed, five step screenshots confirmed the UI states, and the default run
  cleaned up its server, Xvfb, Firefox and temp files. Audit follow-up made
  waits frame-driven, split counter polling from saved-byte reads, removed
  unused mock fields and repeated assertions, signalled the Firefox process
  group even after its leader exits, and added the picker-less file input and
  download fallback check; re-ran default and short-timeout failure checks.
- 2026-12-18: Real browser picker check. Used Chromium-based Google Chrome
  157.0.8103.38 (Flatpak; standalone Chromium is not installed) on private
  Xvfb `:92` with a private D-Bus session, runtime directory, profile,
  `xdg-desktop-portal` and `xdg-desktop-portal-gtk`. Real GTK dialogs opened
  from `Ctrl+O` and `Ctrl+Shift+S` against `dist/web` served on
  `127.0.0.1:8767`: Open loaded `cube.simp`; Save As wrote
  `out/saveas.simp` (1179 bytes, identical to the cube) and later
  `out/saveas2.simp`; `Ctrl+S` after selecting a face overwrote the Open
  handle's `cube.simp` after accepting Chrome's `Save changes to cube.simp?`
  prompt (1179 to 1192 bytes, selection face `[0]`, status `saved cube.simp`),
  and after Save As overwrote `saveas2.simp` without a prompt (selection face
  `[0]` to `[3]`, status `saved saveas2.simp`) while `cube.simp` stayed
  unchanged. Save opened no picker; status showed `saved` (not a download
  fallback). All three files passed native `simp check` (8 verts, 12 edges, 6 faces, 12 tris). No source
  code changed; docs and `dist/web/README.md` updated. Scratch folder, Xvfb,
  server, Chrome, private portal processes and D-Bus were removed; the user's
  desktop and existing browser processes were not touched.
- 2026-12-18: Extended `packaging/smoke-web.py` with browser work recovery
  checks. After the settings reload the empty editor gets a cube from the
  bottom shelf; the script waits for `simp.recovery.v1` in `localStorage`
  (`untitled.simp`, `untitled: true`, timestamp and 1179-byte cube bytes),
  reloads and clicks Restore (modal button offset from viewport center), waits
  for autosave to refresh the kept copy to prove the restored document is
  dirty, then reloads and clicks Discard and requires the localStorage key to
  be gone. Added three screenshots (`06-recovery-copy.png`, `07-recovery-
  restored.png`, `08-recovery-discarded.png`). Ran on Firefox 162 / private
  Xvfb against `dist/web`: all checks passed, status lines showed `saved
  recovery copy for untitled.simp` and `discarded unsaved work for untitled.simp`,
  and the screenshots showed the cube, restored cube and empty editor. Updated
  `packaging/README-web.md`, `dist/web/README.md`, `AGENTS.md`, `MAP.md` and
  `PLAN.md` §42. No Rust or wasm code changed.
- 2026-12-18: Smoke-web recovery audit follow-up. Extracted `check_recovery`
  and shared `viewport_size`/`reload_editor` helpers; checked restored copy
  metadata (`untitled.simp`, `untitled: true`) and an advancing UTC timestamp;
  checked the copy stays removed after another reload following Discard; gave
  recovery autosave waits an 8 s floor. Ran `./packaging/smoke-web.py
  --timeout 4` and default `./packaging/smoke-web.py`: all checks passed, exit
  0, no temp leftovers. No Rust or wasm code changed.
- 2026-12-18: Moved browser work recovery from `localStorage` to IndexedDB so
  large painted models do not hit the browser storage quota. `web.rs` now
  stores one raw `Uint8Array` record in IndexedDB database `simp` (version 1),
  object store `recovery`, key `current`, with name, UTC timestamp and
  untitled flag; JS copies the byte slice synchronously and serializes store,
  load and clear on a promise queue. `simp_load_recovery` deletes corrupt
  records and migrates a legacy `localStorage["simp.recovery.v1"]` JSON copy to
  IndexedDB before removing the legacy key; `simp_clear_recovery` removes both.
  `web::start` awaits recovery load before eframe starts and passes the result
  through thread-local `STARTUP_RECOVERY`; Rust wrappers return async results
  as `WebMessage::RecoveryStored` and `RecoveryCleared`. `App` gained
  `web_recovery_seq`, `web_recovery_store_op` and `web_recovery_discard`,
  guards autosave while a store is in flight, ignores stale store results, and
  keeps the discard modal open until the IndexedDB delete finishes; Escape or
  a backdrop click closes the modal only when it shows an error. Updated
  `packaging/smoke-web.py` to read IndexedDB with async JS, require binary
  bytes, check the legacy key stays absent, and test a seeded legacy copy
  `legacy.simp` migrating on reload and clearing on Discard. Audit follow-up:
  kept the newer UTC timestamp when both IDB and legacy copies exist, reset
  the cached DB connection on close/stale transactions, and added repeatable
  checks for a painted 64px ZIP cube restored with its base texture and for a
  6,291,456-byte raw copy plus legacy precedence through the real inline
  bridge. Rebuilt `dist/web`; full smoke passed on Firefox 162 / private Xvfb
  with screenshots 06–08 checked; docs updated.
- 2026-12-18: Added a browser recovery flush on hidden and closing pages so
  edits from the last 5-second interval are not lost before a reload.
  `web.rs` wraps the wasm `App` in `Rc<RefCell<App>>` with a `BrowserApp`
  eframe wrapper, keeps a wasm-bindgen closure in `RECOVERY_FLUSH`, and
  registers it with inline JS `simp_install_recovery_flush`; listeners call
  Rust on `visibilitychange` while hidden plus `pagehide` and `beforeunload`.
  `App::flush_web_recovery` uses the shared `store_web_recovery` helper and
  skips writes when `web_recovery_saved_rev` or an in-flight
  `web_recovery_store_rev` already matches `web_recovery_rev` (bumped in
  `refresh` and tessellation changes), so duplicate unload events write once.
  Extended `packaging/smoke-web.py` with `check_recovery_flush`: a simulated
  hidden page flushes a fresh cube copy immediately, and a reload right after
  adding a cube flushes through the real unload path; both tested with no
  autosave copy present first. Ran the full smoke test on Firefox 162 /
  private Xvfb; all checks passed. Docs and `dist/web/README.md` updated.
- 2026-12-18: Recovery flush audit follow-up. Made flushes urgent: Rust passes
  `urgent` to `simp_store_recovery`, which bypasses the promise queue, and JS
  assigns monotonic op tokens so older queued stores/deletes skip once a newer
  op exists; an in-flight ordinary autosave for the same revision is superseded
  by an urgent flush. Kept `beforeunload` after removing it made the Firefox
  immediate-reload check fail. Logged recovery flush handler errors to the
  console. Extended `packaging/smoke-web.py` with a real tab-close check using
  an observer tab, an immediate-reload flush check for the painted ZIP (then
  Restore with matching base texture), and an urgent-store-over-stale-clear
  bridge check. Rebuilt `dist/web`; full smoke passed on Firefox 162 / private
  Xvfb. Hardened the unload path after a flaky painted immediate-reload miss:
  the JS bridge caches the open `IDBDatabase` in `recoveryDb`, and
  `withRecoveryStore` uses it without an await so urgent stores start their
  IndexedDB transaction synchronously inside the unload event; the Firefox
  close-tab script-timeout warning disappeared and repeated full smoke runs
  passed.
- 2026-12-18: Reviewed and simplified the browser file-handle Save change.
  Removed the JS `fileHandles` map, numeric handle ids, `result_handle_id` and
  `SaveOutcome`: the browser handle crosses the bridge directly as
  `Option<JsValue>` in `Chosen`/`Saved` messages and `App::web_file_handle`,
  and downloaded saves use a separate `Downloaded { name }` message.
  `writeHandle` no longer takes a handle id and aborts its writable on failure.
  Save state now captures `WebSaveState { rev, doc }` in `web_save_pending`
  (with `web_doc_seq` bumped by Open, GLB import and Restore): results for a
  replaced document are ignored, edits during a save keep the document dirty
  and its recovery copy with status `document changed during save`, and normal
  saves update `doc_path`/handle and clear recovery. `open_picker` reports
  `wait for the save to finish` while a save is pending. Extended
  `packaging/smoke-web.py` with cancelled Open, failed Save retry, failed Save
  As keeping the old handle, failed `getFile()` read, rejecting Open/Save
  pickers falling back to the input or a download, abort on failed writes,
  editing and Open during a slow save, and Save As download fallback; all 26
  browser checks passed on Firefox 162 / private Xvfb. Docs and
  `dist/web/README.md` updated.
- 2026-12-18: Kept browser demo entry points for missing features and added
  Release-version demo notes. `generator_ui` now lists every kind in the
  browser combo; `BROWSER_KINDS` kinds run, the others show `(Release version
  only)` in the label/menu hint, add a coloured note under the combo when
  chosen, and `mesh.generate` refuses them with `release_only_status`
  (`<kind> generator is only in the Release version. This is a browser
  demo.`). The command bar keeps `io.export`/`io.export_impostor` entries and
  shows `RELEASE_ONLY_NOTE` in the preview; `App::run` refuses them with
  `release_only_status("export")`. The selected combo label stays short
  (`Shell`) while the full note appears below it. Paint Auto unwrap hints and
  right-panel note say the demo uses box projection and full unwrap is only in
  the Release version. Added demo reminders naming more generators, exports
  and full UV unwrap to the web loading card (`#demo-note`), first-run screen,
  initial status line and About section. Added native tests
  for browser kind labels/notes and release-only command entries (631 tests);
  extended `smoke-web.py` to 27 checks with the page-note check. Rebuilt
  `dist/web`; Firefox 162 / private Xvfb smoke passed and the right-panel
  screenshot showed the demo note.
- 2026-12-18: Added a `Random` button beside the Generator seed field. It
  calls `GeneratorUi::randomize_seed`, mixing clock entropy on desktop or
  `Math.random` on wasm so the new seed always differs from the current one;
  the numeric seed stays visible so a shape can be repeated. Split the size
  field onto its own row to keep the row inside the 260 px panel. Added unit
  test `random_seed_mixes_entropy_and_changes_the_seed`, app test
  `generator_random_button_picks_a_new_seed_for_generate`, and fit/hint
  coverage for the button; docs updated. Added smoke check
  `check_generator_random`: opens a fixture in the browser, clicks Random and
  Generate twice, saves through the handle, and requires two valid non-cube
  shapes that differ; smoke now has 28 `ok:` checks.
- 2026-12-18: Made the Paint mode UV map panel a UV Editor that paints as well as
  hovers. It shows the active channel texture (new `Paint::preview_rgba`
  samples layers at panel width, cached in `PaintUi::uv_preview`), Brush and
  Erase drags plus Fill and Pick clicks work directly in UV space on UV
  islands through the same `paint.stroke`/`paint.fill` commands and one undo
  step per gesture, gap clicks report `paint: no UV island under pointer`, and
  live strokes started on the model or in the UV Editor update the panel
  preview through `PaintUi::uv_live` (cleared on release or cancel). Hover
  still marks the matching model point. Renamed the visible panel title and
  hints to UV Editor; added app tests
  `paint_works_in_the_uv_editor_for_brush_fill_pick_erase_and_gaps` and
  `paint_live_strokes_show_in_the_uv_editor_from_faces_and_the_map` plus core
  test `preview_rgba_samples_the_active_channel_at_a_smaller_side` (636
  workspace tests). Native Xvfb `--demo-paint --ui-shot` showed the painted
  red dabs in the UV Editor cell and measured 22.80 ms mean live frame (44
  fps), 234.2 MB RSS / 249.3 MB peak with the 256 px preview (53.17 ms with a
  full 1k preview). Follow-up: shared the `Paint::blended_pixel` loop between
  `composite` and `preview_rgba`; replaced the cached `Paint` clone in
  `UvPreview` with a lightweight UV hash and per-layer pixel/painted/opacity/
  blend fingerprint so the cache no longer forces copy-on-write copies of the
  live layer on every dab; renamed the internal panel hit label to `UV Editor`.
  Added app tests `uv_editor_preview_texture_refreshes_after_paint_undo_and_channel_switch`
  and `uv_editor_drag_cancels_on_escape_or_tool_change_without_history` (638
  workspace tests), plus browser smoke check `check_uv_editor_paint`: opens a
  cube, runs `paint.unwrap` through the command bar, drags Brush and clicks
  Fill in the UV Editor, asserts the saved layer PNG appears after brush, clears
  after Ctrl+Z, and appears differently after Fill (29 smoke checks).
  Re-ran Xvfb llvmpipe `--demo-paint --ui-shot` after the cache-key fix: the
  screenshot showed the painted dabs in the UV Editor and on the cube, and live
  frames averaged 18.47 ms (54 fps), 232.5 MB RSS / 244.1 MB peak.
- 2026-12-18: Added an `Auto random seed` checkbox to the Generator panel
  between size and Generate, off by default. When on, each Generate click for
  an available kind calls `randomize_seed` first and shows the new seed in the
  seed field; when off, Generate repeats the visible seed. The `Random` button
  stays beside the seed field, and the Generate hover hint explains the auto
  mode. Added app test
  `generator_auto_random_seed_changes_seed_each_generate_and_keeps_repeat_runs`
  and extended the 720×480 fit/hint test (639 workspace tests). Extended
  browser smoke `check_generator_random` to turn auto seed on, check two
  different shapes, turn it off and check a repeat save matches, then check
  Random still works (29 smoke checks). Regenerated `docs/ai/MANUAL.md` from
  `docs.rs`; updated AGENTS, MAP and PLAN; checked the checkbox layout in the
  browser smoke screenshot `04-settings-on.png`. Audit polish: the checkbox and
  Random hints explain turning Auto random seed off to repeat a seed, the app
  test asserts the seed field paints the new number, and the test reuses one
  expected-mesh helper.
- 2026-12-18: Exercised the browser-only demo notes end to end in Firefox via
  smoke and screenshots. Found and fixed a Generator bug: choosing a missing
  kind in the browser reset to Plant on the next frame, so Generate built a
  plant instead of keeping the cube and showing the Release-only status. The
  selected kind now stays, shows `(Release version only)` in the selected
  label and the coloured note, and Generate keeps the model. Added smoke
  `check_browser_demo_notes`: captures `00-browser-first-run.png` and
  `09-browser-about.png`, opens a cube, picks missing `shell`, runs Generate
  and verifies the saved document is still the cube, types `io.export` in the
  command bar and checks the preview note and status while files, pickers and
  the document stay untouched, hovers the Paint shelf Auto unwrap for its
  box-projection hint, clicks it and verifies the saved painted ZIP metadata
  (resolution 1024, 12 layers, cube doc), and scrolls the Paint panel for the
  right-panel note (`17-paint-panel-note.png`). Inspected screenshots 00,
  09–17: first-run subtitle/note/status, About note, missing-kind note/status,
  export preview/status, unwrap hint and panel note all show the browser-demo
  and Release-version wording. Added shared reminder constants and tests
  `browser_demo_reminders_cover_generators_exports_and_uv_unwrap` and
  `browser_unwrap_reminders_name_box_projection_and_release_limits` (641
  workspace tests, 32 smoke checks). Regenerated `docs/ai/MANUAL.md`; updated
  AGENTS, MAP, PLAN and `packaging/README-web.md`.
- 2026-12-18: Repeated the real-browser picker check after the direct-handle
  Save simplification. Used Chromium-based Google Chrome 157.0.8103.38
  (Flatpak) on private Xvfb `:93` with private D-Bus, runtime directory,
  profile, `xdg-desktop-portal-gtk`, `xdg-desktop-portal` and
  `xdg-document-portal` (started before the desktop portal; starting it after
  left the first Open picker waiting). Real GTK dialogs served `dist/web`: Open
  loaded `in/cube.simp` (515 bytes, status `opened cube.simp`); Save As wrote
  `out/saveas.simp` (1192 bytes, identical selection face `[0]`). Selecting a
  face and pressing `Ctrl+S` opened Chrome's `Save changes to cube.simp?`
  prompt; Cancel left the file unchanged with a `NotAllowedError` status and
  kept the handle, and a retry accepted the prompt and overwrote `cube.simp`
  (1192 bytes, face `[0]`, status `saved cube.simp`). After Save As, selecting
  face `[3]` and pressing `Ctrl+S` overwrote `saveas.simp` with no prompt while
  `cube.simp` stayed face `[0]`. Cancelling the Save As dialog with Escape
  showed `save cancelled` and left the old handle working; cancelling the Open
  dialog with Escape showed `cancelled` and kept the document and handle, and
  the next `Ctrl+S` still overwrote `saveas.simp`. Save opened no new picker,
  did not download, and every saved file passed `simp check` (8 verts, 12
  edges, 6 faces, 12 tris). No source code changed; all scratch files and
  private processes were removed and the user's Chrome was untouched. Copied
  the updated `packaging/README-web.md` to `dist/web/README.md`; updated
  AGENTS, MAP and PLAN.
- 2026-12-18: Reviewed the UV Editor painting change. Found that the preview
  cache key missed live dabs over already painted texels: after the first dab
  the live layer buffer stays at the same address and its painted-texel count
  does not change, so the UV Editor preview stopped updating. Added the active
  live dab count to `UvPreviewKey`, dropped the redundant painted-texel count
  from `UvLayerKey`, and added a failing-then-passing app test
  `uv_editor_live_preview_refreshes_when_a_dab_repaints_covered_texels`.
  Added core test `preview_rgba_matches_composite_blending_on_covered_texels`
  for the shared `blended_pixel` loop across Normal/Multiply/Add/Overlay/Erase
  and opacity on Base and Height, with non-Normal lower layers. Cut duplicate
  model/UV Editor stroke and click dispatch into shared functions with a
  `from_uv_panel` flag and one `paint_uv_at_pointer` helper, extracted UV
  Editor test map/UV helpers, asserted preview pixel restore after Escape and
  tool-change cancel, and made browser smoke type the exact `paint.unwrap`
  command with `ENTER` (32 smoke checks). Updated AGENTS, MAP, PLAN and
  `packaging/README-web.md`.
- 2026-12-18: Prepped the web build for deployment after finding that
  Freebuff Publish only detects root static sites, site manifests, Wrangler
  configs or Next/Vite projects; this Rust project had none. Added root
  `freebuff-site.json` (entrypoint `worker.js`, compatibilityDate
  `2026-10-01`, assetsDirectory `dist/web`, `spa: false`),
  `packaging/web-worker.js` (`env.ASSETS.fetch(request)`), `web/_headers`
  (installed as `dist/web/_headers`), and `packaging/check-web-deploy.py`.
  The checker mirrors Freebuff's strict manifest schema, module and asset
  limits, public-file names, WASM magic and relative page imports; it reports
  `ok: freebuff-site.json deploys 8 public files ...` after build.
  `build-web.sh` runs it for the default output, `.gitignore` ignores
  `/freebuff-sites-build/`, and docs describe pressing Publish after building.
  Checked the worker with a mocked Bun `env.ASSETS.fetch`, rebuilt `dist/web`,
  ran 32 smoke checks and workspace checks; no site was created or published.
  Audit follow-up: trimmed and hardened `check-web-deploy.py` (full optional
  manifest field checks, cache/runtime rules, comment-stripped worker fetch
  check, `_headers` syntax validation, single inline-size check, removed unused
  helper argument), added `packaging/test_check_web_deploy.py` with six fixture
  tests (`--root` support in the checker), and normalized `OUT_DIR` in
  `build-web.sh` so relative or trailing-slash default paths still run the
  checker. Rebuilt and reran the full check set.
- 2026-12-18: Published the web build to Freebuff Sites Preview. Created site
  "SIMP Browser Demo" (`3fe4d369-aab5-4475-bf77-ea2235961b56`, stored in
  `freebuff-site-id.txt`), registered the local loopback preview, deployed
  `freebuff-site.json` (8 public files, 12.02 MiB) to Preview and confirmed
  `published: true` via inspect; Production remains unpublished. Live
  https://simp-browser-demo-qc2cik-preview.freebuff.site checks: HTML matches
  `dist/web/index.html`; style, scripts, snippets and WASM return 200;
  WASM has `content-type: application/wasm`, 12,417,056 bytes and matching
  SHA-256; `cache-control: no-cache`, `x-content-type-options: nosniff` and
  `referrer-policy: no-referrer` are served; `/_headers` returns 404. Opened
  the live URL in the local browser: title `SIMP — Browser Demo`, loading and
  error overlay hidden, focused 576x938 canvas, rendered editor screenshot,
  every network request 200 and no console errors (one `No available adapters`
  warning while falling back from WebGPU to WebGL 2). The desktop computer
  driver had no display, so the Publish button UI was not visually inspected.
- 2026-12-18: Added `packaging/check-web-live.py` and local tests in
  `packaging/test_check_web_live.py`. The checker fetches the published Preview
  root HTML and `/pkg/simp_app_bg.wasm`, compares HTML with
  `dist/web/index.html`, checks WASM MIME `application/wasm`, byte size and
  SHA-256, and checks every `web/_headers` value on both responses. Live HTML
  includes Cloudflare's injected analytics script, so it strips only that
  script before comparing and fails on any other difference. Verified against
  live Preview: HTML matches, WASM is 12,417,056 bytes with matching hash, and
  all headers pass; documented `--url`/`--dist` and default Preview URL in
  `packaging/README-web.md` (copied to `dist/web/README.md`). Updated AGENTS,
  MAP and PLAN. Audit follow-up added negative tests for a wrong deployment
  header and a wrong WASM MIME type (six local tests).
- 2026-12-18: Redeployed Preview (`bb1113c7-ac7c-4681-887b-449656aba975`,
  deployed_at 23:33:54Z) so live `/README.md` includes the live-checker
  instructions. First fetch still hit an old edge cache copy (10,504 bytes);
  the next fetch returned the new 11,213-byte README matching
  `dist/web/README.md` (SHA-256 `389f9c67...`). Reran
  `packaging/check-web-live.py`: HTML, WASM MIME/size/hash and headers pass.
- 2026-12-18: Split the app shell UI out of `main.rs` into `shell_ui.rs` (top
  and status bars, selection buttons, Draw branch panel), `shelf_ui.rs` (shelf
  dispatcher plus named per-mode shelves), `rail_ui.rs` (rail dispatcher plus
  named per-mode rails) and `panel_ui.rs` (right panel, option controls and
  ordered `RIGHT_PANEL_SECTIONS` registry with `right_panel_section` arms).
  No visible behavior change. Extended the hint source guard to the four new
  files and added `right_panel_sections_keep_expected_order`. Audit follow-up
  restored the pre-panel snapshot so an in-frame click cannot change later
  sections, pinned the full section order in the test, merged the panel impl
  blocks, and shared the falloff and symmetry shelf helpers between Sculpt and
  Hair. Noted mobile browser layout as deferred in `BACKLOG.md` and added PLAN
  §43; updated AGENTS and MAP. Checks: fmt, clippy, workspace tests (644),
  rustdoc and wasm `cargo check` pass. `dist/web` and Preview were not changed.
- 2026-12-19: Rebuilt the AppImage with the current code (including the UI
  module split) for manual review. `./packaging/build-appimage.sh` wrote
  `dist/SIMP-0.1.0-x86_64.AppImage` (7.8 MB, 8,129,016 bytes, sha256
  `eb2127f1…ab6b44`), `.sha256` and `dist/README.md`. Verified checksum OK,
  `--version`, CLI `run`/`check`/`shot` under unset DISPLAY/Wayland, clean Xvfb
  `--open --frames 5 --ui-shot` (shot showed the usual top bar, rail, shelf and
  status bar), and ran `packaging/check-ubuntu2204.sh` (passed all CLI and
  Xvfb GUI checks; `target/ubuntu2204-check.png` written). Updated MAP size and
  notes; no source files changed.
- 2026-12-19: UI/feature review pass. The right panel focuses on Generator
  after Generate; Generator has category + type dropdowns and `mesh.generate`
  is additive with placement beside existing bounds. The start screen shows
  the six shelf shapes plus Generate…/Import. `Icons only for selection
  buttons` moved to the Settings menu. Default shortcuts updated (Select A,
  Move G, Size S, Rotate R, Draw D, Slice X, Push/Pull P, Extrude E, Inset I,
  Bevel B, Loop cut L, Delete Del, Cloth C, Hair H). Selection mode buttons
  convert the current selection (`Selection::convert_mode`). Cloth/Hair are
  Model rail tools after a separator with shelf options and click-on-object
  use; Hair adds model types and stiffness and `hair.set` keeps omitted
  fields. Animate adds bone create/edit/remove tools, keyframed bone paths
  (`rig/keyframe.rs`, `.simp` animation, undo, visible viewport paths) and rig
  commands. Regenerated `docs/ai/TOOLS.json` and `docs/ai/MANUAL.md`; updated
  AGENTS, MAP and PLAN §44. Checks: fmt, clippy, workspace tests (658),
  rustdoc and wasm `cargo check` pass. A clean Xvfb 1280×800 start-screen
  screenshot confirmed the eight start buttons, rail separator and Cloth/Hair
  entries, Delete (Del) and the matching shelf; other screens were verified
  by hit-rect tests, not a screenshot. AppImage and web build were not
  rebuilt.
- 2026-12-19 audit follow-up: Clicking Generate in the full right panel now
  focuses the Generator-only panel, and choosing another tool clears that
  focus. Additive `mesh.generate` keeps old vertices first and preserves hair,
  mask, paint, rig, pose and keyframe paths (new mask values 0, new vertices
  weighted to root, new faces reuse an old same-corner-count face's UVs
  (superseded later: new faces now get their own free atlas cells); the
  tessellation preview still resets). Settings gained `version: 2`: legacy
  files keep custom keys and deliberate clears for Move/Size/Rotate/Draw, get
  the new Model defaults, and ignore the old `model.delete` letter. Delete is
  now a fixed non-rebindable `Del` row in Settings (26 rebindable tools).
  Interrupted Edit Bone drags restore `bone_drag.before` on tool or mode
  change. Updated docs.rs manual text, regenerated docs/ai, and refreshed
  AGENTS/MAP/PLAN/DIARY. Checks: fmt, clippy, workspace tests (661), rustdoc
  and wasm `cargo check` pass; AppImage and web build were not rebuilt.
- 2026-12-19 additive generation UV atlas: `Paint::append_faces` now allocates
  each new face its own non-overlapping square atlas cell in free space
  instead of copying a template face's UVs. Old face UV entries, all layer
  pixels/metadata and old covered texels stay identical; coverage is the
  union of old coverage and newly rasterized new-chart coverage. The
  packer blocks texels within a margin of old coverage (tries 8, 4, 2, 1, 0
  px), packs square cells bottom-up with an up-height scan, and tries cell
  sizes from the free-area bound down in 10% steps; it prefers a cell of 2 px
  or more even at a tighter margin and keeps the highest-margin 1 px fallback.
  Tiny 64 px atlases can leave little or no margin around old charts (169 new
  quads use 2 px cells with zero margin; more than 239 new faces use 1x1 px
  cells). Each face projects onto its plane and fits its cell with aspect
  preserved, with a regular-ring fallback for degenerate faces. No free room
  returns an error before changing paint, so `mesh.generate` leaves the
  document unchanged. Added core tests for free cells, unique texel sets,
  untouched old UVs/corner vertices/layers/composite, 64 px tight packing
  (169 quads, and triangles/n-gons in 1x1 px cells), degenerate projection
  fallback and full-atlas refusal; strengthened the generator integration
  test and added save/load round-trip and failed-generation atomicity tests.
  Regenerated docs/ai. Checks: fmt, clippy, workspace tests, rustdoc and wasm
  `cargo check` pass; GUI and rendered texture output were not viewed.
- 2026-12-19 UI and feature review pass: all Generator focus clears go
  through `clear_generator_focus`; F tool swap, pressing the Draw shortcut
  while Draw is active and picking a Draw shape from the Draw panel now
  restore the full right panel like other tool picks. Simplified
  `select_animate_tool` to use the shared `cancel_pointer_edit` instead of a
  duplicate weight-stroke/bone-drag restore; `cancel_weight_stroke` is shared
  by pointer cancellation, bone removal, bone drag start and bone picker
  changes; `cancel_pointer_edit` rolls back a live pose preview and syncs the
  displayed pose angles before mode, tool, undo/redo, picker or dialog
  changes instead of dropping `pose_before`. Removed the duplicate Delete
  shortcut guard and simplified the Delete rail label condition. Added app
  tests for F/D/draw-panel focus clearing, switching Animate tools during a
  live Edit Bone drag or weight stroke, and cancelling a live pose preview.
  Updated AGENTS/MAP/PLAN. Checks: fmt, clippy, workspace tests (672),
  rustdoc, wasm `cargo check` and `packaging/build-web.sh` release wasm build
  (to /tmp) pass; GUI and rendered output were not viewed.
- 2026-12-19 AppImage rebuild for manual review: ran
  `./packaging/build-appimage.sh` and wrote
  `dist/SIMP-0.1.0-x86_64.AppImage` (8,239,608 bytes, sha256
  `478daeff...cc6072e`), its `.sha256` and `dist/README.md` with the current
  code. Checks: checksum OK, direct `--version` printed `simp 0.1.0`,
  `desktop-file-validate` passed, CLI `run`/`check`/`shot` passed under unset
  DISPLAY/WAYLAND with `APPIMAGE_EXTRACT_AND_RUN=1`, clean Xvfb
  `--open --frames 5 --ui-shot` passed and the screenshot shows the current UI
  (Cloth/Hair rail tools, Delete (Del) label and cube), and
  `./packaging/check-ubuntu2204.sh` passed again on Ubuntu 22.04.5 (libc6
  2.35-0ubuntu3.8, libstdc++6 12.3.0-1ubuntu1~22.04, Xvfb 21.1.4, Mesa 23.2.1
  lavapipe), updating `target/ubuntu2204-check.png`. Updated AGENTS/MAP/PLAN.
- 2026-12-19 Browser demo layout update: rebuilt `dist/web` with the current
  wasm (8 public files, 12.26 MiB; wasm 12,667,193 bytes, sha256
  `cff8d6c7...22ba59a`) so the browser demo has the new right-panel order and
  focused Generator panel, categorized Generator menus, Cloth/Hair rail, fixed
  Delete, Settings menu/version 2 and Animate tools. Updated
  `packaging/smoke-web.py`: the Settings cog opens the modal and toggles the
  `Icons only` checkbox (version 2 saved and reloaded); the missing-kind check
  picks category `Sea life` then type `Shell` and captures both menus plus the
  focused Generator panel; the seed check uses full-panel controls for the
  first Generate and focused-panel controls after it, and compares normalized
  appended vertices (old vertices unchanged; Random/Auto change the shape; Auto
  off repeats the visible seed). Renumbered screenshots 10-18 and updated
  `packaging/README-web.md` differences/layout notes. Checks:
  `packaging/build-web.sh` with deploy check, `test_check_web_deploy.py` (6),
  `test_check_web_live.py` (6), `py_compile` and `packaging/smoke-web.py` all
  pass (the smoke check also confirms Generator focus hides Import GLB and
  Paint mode restores the full panel). Nineteen screenshots were captured;
  inspected the key states (settings modal, category/type menus, missing Shell,
  focused Generator panel, Paint panel note). Updated AGENTS/MAP/PLAN. The
  published Preview was not redeployed.
- 2026-12-19 Paint atlas split: moved `allocate_new_face_cells`, `floor_sqrt`,
  `dilate_coverage`, `pack_face_cells` and `face_chart_uvs` from
  `crates/simp-core/src/paint/mod.rs` to `crates/simp-core/src/paint/atlas.rs`,
  moved the direct degenerate-cell test there, and kept `Paint::append_faces`
  behavior unchanged. Checks: `cargo fmt --all --check`, `cargo clippy
  --workspace --all-targets --offline -- -D warnings`, `cargo test --workspace
  --offline` (672 tests), `RUSTDOCFLAGS="-D warnings" cargo doc --workspace
  --no-deps --offline` and `cargo check -p simp-app --target
  wasm32-unknown-unknown --offline` pass. Updated AGENTS.md and MAP.md.
- 2026-12-19 Animate cancellation input tests: added app tests
  `mode_switch_cancels_a_live_weight_stroke` (real viewport drag, then key `1`
  switches to Model) and `rail_click_cancels_a_live_pose_preview` (real pose
  angle drag, then a click on the Weight Erase rail button). Both check the
  live preview, restored rig/pose and pose fields, and unchanged undo depth,
  without direct helper calls for cancellation. Checks: `cargo fmt --all
  --check`, `cargo clippy --workspace --all-targets --offline -- -D warnings`,
  `cargo test --workspace --offline` (674 tests, including both new tests),
  `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --offline` and
  `cargo check -p simp-app --target wasm32-unknown-unknown --offline` pass.
  Updated AGENTS.md and MAP.md.
- 2026-12-19 Browser smoke for fixed Delete and Cloth/Hair rail tools: extended
  `packaging/smoke-web.py` with `check_rail_tools_and_fixed_delete` (35 `ok:`
  checks total). It toggles Icons only twice to own its version-2 settings
  write, asserts `model.cloth` C and `model.hair` H stay with no
  `model.delete` entry, opens the Settings modal and captures the fixed `Del`
  row hint (`Delete uses the fixed Del key and cannot be rebound.`), clicks
  `Del` and captures that no picker opens, then selects one cube face, presses
  the physical Del key and saves the 5-face result. It clicks the new-layout
  Cloth rail button, captures the Cloth shelf, clicks a 5-face open shell and
  saves the 2560 selected cloth faces; undo restores the shell and the shelf
  `Make cloth` button converts it again. It clicks the Hair rail button,
  captures the Hair shelf, clicks the cube, saves 256 guides, clicks Clear
  hair and saves the 6-face cube with no guides. Checks:
  `python3 -m py_compile packaging/smoke-web.py`,
  `./packaging/smoke-web.py --screenshots /tmp/simp-web-smoke-shots4` (35
  `ok:` checks, 28 screenshots; inspected 19-27),
  `python3 packaging/check-web-deploy.py`,
  `python3 packaging/test_check_web_deploy.py` (6) and
  `python3 packaging/test_check_web_live.py` (6) pass. Updated
  `packaging/README-web.md`, `dist/web/README.md`, AGENTS.md and MAP.md. No
  Rust code changed.
- 2026-12-19 Browser demo Preview publish: deployed `freebuff-site.json` to the
  published Preview environment `3fe4d369-aab5-4475-bf77-ea2235961b56`
  (operation `1c6a5874-fc9d-4afb-8d39-38f27d744243`, requestId
  `5f62d0e7-71c1-4c4e-9f78-0e3cc8f1a7d2`, deployed_at
  `2026-12-19T20:06:39.807Z`); Preview `published: true`, Production stays
  unpublished. Checks: `python3 packaging/check-web-deploy.py`,
  `python3 packaging/check-web-live.py` (live HTML matches
  `dist/web/index.html`; live WASM 12,667,193 bytes, `application/wasm`, SHA-256
  `cff8d6c7...22ba59a`, deployment headers pass), all seven served files match
  `dist/web` byte for byte with no-cache (`/_headers` is not served, 403/404, as expected),
  and a private Firefox/Xvfb tab loaded the live Preview at 1270x735 with no
  startup error; inspected screenshots show the new rail `Delete (Del)`,
  `Cloth (C)`, `Hair (H)`, start screen shapes plus `Generate…`/`Import`, and
  right panel `Object`, `Generator`, `Cloth`, `Hair`. Live screenshots and the
  temporary script were removed. Updated AGENTS.md, MAP.md and PLAN.md.
- 2026-12-19 Live checker broadened and Preview redeployed: extended
  `packaging/check-web-live.py` to compare every served file in `dist/web`
  (except `_headers`) with deployment headers, keeping HTML beacon
  normalization and WASM MIME/size/SHA-256 checks. Added test
  `test_other_served_files_must_match` (including a nested snippet), so
  `packaging/test_check_web_live.py` has 7 tests. Updated `README-web.md`
  (copied to `dist/web/README.md`), added `__pycache__/` to `.gitignore`, and
  removed `packaging/__pycache__`. Redeployed `freebuff-site.json` to Preview
  (operation `31435006-cf4b-4e1c-8aca-31ee14c69e35`, requestId
  `9d4c1ea8-1d3f-4b6a-9c76-93f4a31e6b10`, deployed_at
  `2026-12-19T20:13:48.841Z`; Preview `published: true`, Production
  unpublished). Checks: `python3 packaging/check-web-live.py` passes HTML,
  WASM (12,667,193 bytes, SHA-256 `cff8d6c7...22ba59a`) and all 5 other served
  files (`README.md`, `index.js`, `pkg/simp_app.js`, nested `inline0.js`,
  `style.css`);   `test_check_web_live.py` (7),
  `test_check_web_deploy.py` (6) and `check-web-deploy.py` pass. Updated
  AGENTS.md, MAP.md and PLAN.md.
- 2026-12-19 Generator alignment and rest-pose zero fixes: `generator_ui`
  reserves a label column as wide as `category` (`control_label_width`,
  `control_label`) so category, type, seed and size start at the same x; the
  category dropdown aligns with the type dropdown. Added alignment assertions
  to `generator_panel_fits_at_720_px_and_has_hints`. `panel_ui` normalizes
  zero degrees (`clean_degrees`) in `sync_pose_euler` and pose edits and uses
  `format_pose_angle` on the pose angle `DragValue`s so rest fields show `0°`,
  never `-0°`; kept `.fixed_decimals(0)` so drags stay whole degrees. Added
  `pose_angles_never_show_negative_zero`,
  `rest_pose_angle_fields_render_without_negative_zero` (exact `0°` text),
  a whole-degree assertion on a 30.4 px drag in
  `rail_click_cancels_a_live_pose_preview`, and rest-pose positive-zero
  assertions in the animate test. Updated
  `packaging/smoke-web.py` offsets (`GENERATOR_TYPE_FROM_RIGHT` and
  `GENERATOR_SHELL_FROM_RIGHT` 132, `GENERATOR_RANDOM_FROM_RIGHT` 56). Checks:
  `cargo fmt --all -- --check`, `cargo clippy -p simp-app --all-targets
  --offline -- -D warnings`, focused cargo tests (5), `./packaging/build-web.sh`
  (8 public files; wasm 12,640,604 bytes, sha256 `483a3681...8027cf`) and
  `./packaging/smoke-web.py --screenshots /tmp/simp-web-smoke-shots5` (35
  `ok:` checks, 28 screenshots; inspected 10, 11 and 12 showing aligned
  Generator controls; rerun without screenshots against the final rebuild,
  35 checks) pass. `dist/web/README.md` matches
  `packaging/README-web.md`; Preview was not redeployed at that point.
  Updated AGENTS.md, MAP.md and PLAN.md.
- 2026-12-19 Live Preview checker cleanup and Preview publish: simplified
  `packaging/check-web-live.py` (`fetch` returns only headers and body,
  `content_type` helper, one local file map so each file is read once, removed
  unused status return, dropped non-WASM per-file content-length checks,
  derived the other-file list) while keeping all-file byte checks, WASM
  MIME/size/content-length/SHA-256 and deployment headers on every response.
  `packaging/test_check_web_live.py` (8 tests) now writes `_headers` only in
  the local fixture so its exclusion is exercised, asserts the
  `index.js header x-content-type-options` failure and has
  `test_missing_served_file_fails` for an HTTP 404. Checks:
  `python3 -m py_compile packaging/check-web-live.py
  packaging/test_check_web_live.py`, `python3 packaging/test_check_web_live.py`
  (8 tests), `python3 packaging/check-web-deploy.py` and `cmp` for the README
  copies pass. Deployed the rebuilt `dist/web` to Preview (operation
  `645c975e-5d99-4432-b4cb-242394315bcd`, requestId
  `4f8a2c1d-7b3e-4a95-8c16-2d5e9f0b7a34`, deployed_at
  `2026-12-19T22:03:11.464Z`; Preview `published: true`, Production stays
  unpublished). `python3 packaging/check-web-live.py` passes HTML, WASM
  (12,640,604 bytes, SHA-256 `483a3681...8027cf`) and all five other served
  files with deployment headers. Updated AGENTS.md, MAP.md and PLAN.md.
- 2026-12-19 Browser smoke Animate bone drag cancellation: extended
  `packaging/smoke-web.py` with `check_animate_bone_drag_cancellation` (36
  `ok:` checks total). It opens a rigged cube fixture in Animate, picks Edit
  Bone, drags the bone tail with the mouse held, saves the moved live preview,
  and cancels while the mouse stays down first with the `1` mode-switch key
  and then with a Weight Erase rail click; the saved rig matches the fixture
  both while the pointer is held and after release. The rail click dispatches
  synthetic canvas/document PointerEvents because WebDriver cannot press a
  second mouse button during the held drag, and key/save actions avoid
  `ReleaseActions`. A review pass folded both cases into one helper, moved the
  open/save/key helpers to module level shared with the rail-tool check,
  combined the rail-click pointer script and cut the live screenshots;
  screenshots 28-29 capture the cancelled states. `packaging/README-web.md` and
  `dist/web/README.md` stayed unchanged so the live Preview doc check stays
  green without a deploy. Checks: `python3 -m py_compile
  packaging/smoke-web.py`, `./packaging/smoke-web.py --screenshots
  /tmp/simp-web-smoke-simplify` (36 `ok:` checks, 30 screenshots; inspected
  28-29), `python3 packaging/test_check_web_deploy.py`,
  `python3 packaging/test_check_web_live.py`,
  `python3 packaging/check-web-deploy.py`, `python3 packaging/check-web-live.py`
  and the simp-tools docs inventory test pass; README copies identical.
  Preview not redeployed. Updated AGENTS.md, MAP.md and PLAN.md.
- 2026-12-19 Web README Animate smoke coverage and Preview redeploy: updated
  `packaging/README-web.md` (copied to `dist/web/README.md`) so the Smoke test
  section describes the Animate Edit Bone drag cancellation check and the two
  cancelled-state screenshots. Verified the running loopback server on
  `127.0.0.1:8765` serves the updated README, registered the preview and
  redeployed `freebuff-site.json` to Preview (operation
  `3c4e27dd-110f-4934-b6ac-b0a1850039b6`, requestId
  `0cacb675-cbd7-486d-ac67-6db8d1e54d21`, deployed_at
  `2026-12-19T22:58:17.192Z`; Preview `published: true`, Production stays
  unpublished). `python3 packaging/check-web-live.py` passes: HTML, WASM
  (12,640,604 bytes, SHA-256 `483a3681...8027cf`) and all five other served
  files including README match `dist/web` with deployment headers; the live
  README contains the new Animate cancellation text. `check-web-deploy.py`,
  `test_check_web_deploy.py` (6), `test_check_web_live.py` (8), README copy
  compare and the local server check pass. Updated AGENTS.md, MAP.md and
  PLAN.md.
- 2026-12-20 Animate timeline, connected bones, Move Bone and rotation keys:
  added core connected editing (`BoneEditPart::{Head,Tail,Whole}`,
  `JOINT_EPSILON`, `Skeleton::is_connected`, `Rig::edit_bone_connected`) and
  attached auto-bone extremity chains to their parent tail. Added
  `Pose::rotate_bone_world`/`translate_bone_world`. Keyframes store a local
  delta rotation beside the model-space head, slerp rotations, and save/load
  `BoneKeyFile.rotation` with identity default for old files; `rig.edit_bone`
  accepts `connected`/`part` and `rig.set_key` accepts Euler XYZ `rotation`
  degrees; clear/remove resets pose rotation. App Animate rail adds Move Bone
  (drag turns around posed head, Shift-drag translates, one `rig.pose` on
  release, rest rig unchanged, cancel restores pre-drag pose); Add Bone starts
  on its parent tail and connected Edit Bone drags move joined joints and
  children. Shelf timeline adds Play/Pause, Animation time, Timeline length,
  `Timeline` track ticks, all-bone key dots, draggable playhead, click/drag
  scrubbing, looping playback from rest and Space toggle. New tests cover
  connected edits, world pose rotation, auto-bone joints, keyed rotation
  save/load, timeline scrub/playback (45-degree midpoint pose and moved mesh),
  Move Bone posing/skin deformation/undo/Shift-drag and connected Add/Edit.
  Checks: `cargo fmt --all --check`, clippy, workspace tests (683), rustdoc,
  native build, `./target/debug/simp docs` regeneration and docs inventory tests pass.
  Extended `packaging/smoke-web.py` to 39 `ok:` checks and 33 screenshots:
  `check_animate_timeline_pose_and_connected_add` scrubs rotation keys to the
  45-degree pose, drags Move Bone on the child bone, and adds a bone starting
  at its parent tail; updated Animate rail/tail coordinates for the taller
  shelf. Smoke passed with screenshots 30-32 inspected (timeline key dots,
  scrubbed posed mesh, Move Bone pose). Updated `packaging/README-web.md` and
  `dist/web/README.md`, rebuilt `dist/web` (8 public files, wasm 12,679,480
  bytes, sha256 `8b22ec0a...49b4ab8`) and deployed Preview (operation
  `d82cf4c7-5dc4-43e9-a1d5-75c6e89ea2e6`, requestId
  `cea2cb97-4cf2-4572-8f4f-cea6c04dc7e5`, deployed_at
  `2026-12-20T00:19:23.882Z`; `published: true`, Production unpublished).
  `check-web-deploy.py`, `check-web-live.py` (all served files, WASM MIME/size/
  SHA-256 and headers) and `test_check_web_deploy.py` (6) /
  `test_check_web_live.py` (8) pass. Updated AGENTS.md, MAP.md and PLAN.md.
- 2026-12-20 Animate audit follow-up: fixed three review findings. Add/Edit/
  Remove Bone now draw and pick the rest skeleton, so Edit Bone drags track the
  rest handle and edit rest joints correctly while the rig is posed; Move Bone
  and weight tools keep the posed skeleton. `rig.set_key`, `rig.remove_key`,
  `rig.clear_path` (new optional `time`, default 0 s) and `rig.evaluate` share
  `apply_animation_from_rest`, rebuilding the full pose from rest before
  applying remaining paths so clearing a parent key re-solves child
  translations; app Clear Path passes `animation_time`. Escape cancels live
  Edit/Move/Add Bone and pose edits through `cancel_pointer_edit`. Timeline
  key dots are clickable: a click within 7 px selects that bone and exact key
  time (extending the timeline if needed), and drag still scrubs. Added app
  test `animate_rest_edit_while_posed_and_escape_cancels_drags`, tools tests
  `rig_clear_path_reevaluates_remaining_paths_at_time` and
  `keyframe_without_rotation_loads_as_identity`, and timeline key-dot click
  assertions. Checks: fmt, clippy, workspace tests (686), rustdoc, wasm check,
  native build, `./target/debug/simp docs` regeneration, docs inventory/tests
  (7) pass; browser smoke 39 `ok:` checks passes on final `dist/web`. Rebuilt
  `dist/web` (8 public files, wasm 12,680,186 bytes, sha256
  `91fbdd27...3a414b12`) and redeployed Preview (operation
  `5d28420e-1d4f-488c-b5f8-b0e5d3ed5316`, requestId
  `0d31a75d-0bcc-48e1-9ee1-38e6e842a575`, deployed_at
  `2026-12-20T00:48:40.941Z`; `published: true`, Production unpublished).
  `packaging/check-web-live.py`, `check-web-deploy.py` and checker tests (6
  and 8) pass. Updated AGENTS.md, MAP.md and PLAN.md.
- 2026-12-20 Animate presets: added `crates/simp-core/src/rig/presets.rs` with
  `AnimationPreset::{Idle,Walk,Run,Talk,Wave}`, `ALL`, `name`/`label`/
  `from_name`, `duration` (Idle 2.0 s, Walk 1.0 s, Run 0.6 s, Talk 2.0 s, Wave
  1.2 s), `build(&Skeleton)`, `replace(&Skeleton, &mut Animation)`,
  `PRESET_SAMPLE_COUNT = 8` (9 keys per bone, last key phase 0 for an exact
  loop) and `PresetError`, re-exported from `rig` and `simp-core`. Presets key
  ordinary main-bone paths only, skip missing main bones, key root/hips for
  the bob, convert world-space rotations to local delta rotations through rest
  frames, and leave extra bones unkeyed; Wave raises the right arm chain (left
  fallback) and Walk/Run target both leg chains and arms. Added registry
  command `anim.add_preset` (`preset` enum string or label, optional `time`
  default 0 s) that replaces all paths, rebuilds pose from rest, evaluates at
  `time` and records one undo step; docs metadata/prose and `docs/ai`
  regenerated. App Animate shelf first row adds `preset` label and Preset
  Idle/Walk/Run/Talk/Wave buttons before Set Key; applying cancels live pointer
  edits, runs `anim.add_preset`, sets timeline length to the preset duration or
  requested command time when longer, seeks the playhead and reports the keyed
  bone count. Added 7 core preset tests, tools test
  `anim_presets_replace_keyed_paths_evaluate_persist_and_undo`, and app test
  `animate_presets_fill_the_timeline_and_keep_tools_working`; extended the
  720×480 shelf fit test. Extended `packaging/smoke-web.py` with
  `animate_preset_fixture` and `check_animate_presets` (all five presets: exact
  path sets, 9-key loops, rest rig kept, replacement and scrubbing). Checks:
  fmt, clippy, workspace tests (696: app 252 + 2 integration, core 342 + 15
  integration, mcp 4, render 13, tools 68), rustdoc, wasm check, native build,
  docs regeneration/inventory (7) and browser smoke (44 `ok:` checks, 41
  screenshots 00-40) against the rebuilt `dist/web` (8 public files, wasm
  12,732,779 bytes, sha256 `89a1f76b...62b2fb1d`) pass. Updated
  `packaging/README-web.md` (identical to `dist/web/README.md`) and
  AGENTS.md/MAP.md/PLAN.md. Preview not redeployed (live Preview still serves
  the earlier `91fbdd27...3a414b12` build).
- 2026-12-20 Animate presets audit follow-up: fixed the confirmed undo bug by
  resynchronizing timeline state when undo/redo changes the keyed animation:
  a restored clip that runs past the current timeline length extends it,
  the playhead is clamped and the restored clip is re-evaluated from rest
  (`sync_timeline_after_history`). Added app regression test
  `animate_preset_undo_restores_timeline_and_pose` (Wave, scrub, Walk, undo)
  and rejected `anim.add_preset` times above 600 s (matching the schema and
  shelf range, tested with 600.1 s). Iterated shelf preset buttons from
  `AnimationPreset::ALL`, dropped the unused `replace` return value, merged
  motion-bone/wave-chain helpers, tightened core tests to 9 keys per path and
  deformation for every preset, and extended browser smoke to click all five
  presets (Walk expected set now includes both feet) with screenshots 33-40
  inspected. Corrected record wording: presets set the timeline length to the
  preset duration (or longer requested time), not "at least". Checks: fmt,
  clippy, workspace tests (696), rustdoc, wasm check, native build, docs
  regeneration/inventory (7), browser smoke 44 `ok:` checks on rebuilt
  `dist/web` (wasm 12,732,779 bytes, sha256 `89a1f76b...62b2fb1d`).

- 2026-12-20 Timeline key dragging: added core `Animation::move_key`
  (`MissingKey`) and `rig.move_key` (`bone`, `from`, nearest within 0.05 s,
  `to` 0..=600 s, optional `time` default `to`; keeps pose, replaces a key at
  the target, one undo step). App timeline drags dots with snapping to a fifth
  of a tick (endpoints exact), selects the bone, enlarges the moving dot with
  ring/guide and paints `moving <bone> key: <time> s` in the timeline and
  status; release commits `rig.move_key`, Escape/mode/tool cancel restores
  clip, pose and playhead. Empty-track scrub and looping playback unchanged.
  Added core, tools and app tests (snapped 0.63 -> 0.65 on a 2 s clip, label,
  status, one undo, undo restore, scrub, playback, Escape cancel). Extended
  browser smoke to drag the 2 s key to 1.5 s while held and verify saved
  rotation (screenshot 32 inspected). Checks: fmt, clippy, workspace tests
  (699: app 253 + 2 integration, core 343 + 15 integration, mcp 4, render 13,
  tools 69), rustdoc, wasm check, native build, docs regeneration/inventory
  (7), browser smoke (45 `ok:` checks, 42 screenshots 00-41) pass against
  rebuilt `dist/web` (8 public files, wasm 12,754,511 bytes, sha256
  `146d6dd7...e2ea5566`). README copies identical; Preview was published after
  this work.
  Audit follow-up: fixed stacked-key targeting so the selected bone's key wins
  on overlapping times (presets key many bones at once), kept the moving key
  dot topmost, limited key hits to the 12 px dot lane so edge presses scrub,
  and added the hover label `key <bone>: <time> s` plus shared timeline x and
  bone-name helpers. Extended the app drag test with a second keyed bone,
  selected-bone hovering/dragging for both bones, mode-switch cancel and
  edge-press scrub. Re-ran fmt, clippy, workspace tests (699), rustdoc, wasm
  check, native build, docs regeneration/inventory (7) and browser smoke (45
  `ok:` checks, 42 screenshots; 32 re-inspected).
- 2026-12-20 Web Preview publish: published the rebuilt `dist/web` browser
  demo (aligned Generator dropdowns, 0° rest pose fields, Animate timeline key
  dragging; 8 public files, wasm 12,754,511 bytes, sha256
  `146d6dd7...e2ea5566`) to Preview
  `https://simp-browser-demo-qc2cik-preview.freebuff.site` at
  `2026-12-20T09:17:41.709Z` (operation
  `653a8d4d-3761-4f7f-92b6-412d44159aee`, requestId
  `f7937147-e9f9-41f4-82c8-e31e61aaa1d0`; `published: true`, Production
  unpublished). `sites inspect` confirms the environment is published;
  `packaging/check-web-deploy.py` passes; `packaging/check-web-live.py` passes
  with HTML, WASM `application/wasm` size/SHA-256 and 5 other served files
  matching `dist/web` plus `_headers`. Opened the live URL: all assets returned
  HTTP 200 and the canvas mounted, though the Browser panel reported no GPU
  adapter so live rendering was not visually checked there (the same build
  passed Firefox smoke with 45 checks and 42 screenshots).
- 2026-12-20 Live Preview smoke check and mobile view: added `--url URL` to
  `packaging/smoke-web.py` (skips `--web-dir` validation and the local server;
  prints `checking live URL ...`) and a rest-pose step at the end of the
  Animate timeline check (open a fresh rigged fixture, press `6` and `N`, drag
  the right-panel scrollbar at 10 px from the right from y 150 to 300, capture
  `42-animate-rig-rest.png`, save and require the rest rig and identity pose,
  print `ok: Animate rest pose panel saved the rest rig with a 0 degree pose`,
  then reload; the displayed `2 bones, pose: rest` and `X/Y/Z 0°` fields were
  confirmed by inspecting screenshot 42, and the timeline shots 30-33 are
  unchanged). Ran it against Preview
  `https://simp-browser-demo-qc2cik-preview.freebuff.site/` with `--timeout
  30 --screenshots /tmp/simp-live-smoke-shots2`: 46 `ok:` checks and 43
  screenshots (00-42) passed. Inspected 10/11/12 (aligned Generator category
  and type dropdowns; `Sea life`/`Shell` missing-kind note), 30 (timeline), 32
  (held key drag showing `moving root key: 1.50 s` and snapping status), 33
  (saved pose) and 42 (`Rig`, `2 bones, pose: rest`, `Pose 1`, `root`, `X 0°`,
  `Y 0°`, `Z 0°`, `Reset Pose`). Forced a mobile view separately with Firefox
  BiDi at CSS 390x844 and 844x390, DPR 1, iPhone UA (DPR 3 made egui render 3x
  too large because the canvas backing size stayed 1x; touch prefs did not
  enable touch, `maxTouchPoints` stayed 0, so input was mouse clicks/drags).
  Portrait: Generator `Sea life`/`Shell` Generate worked and focused the
  panel; Rig `X/Y/Z 0°` visible after a panel scroll; timeline dots at x 15.5
  and 373.5 (y 731) dragged to x 284.0 snapped to 1.5 s with the held label,
  kept the rotation and left the rig unchanged. Landscape: type menu overlays
  the shelf, Generate needed 100 px panel scroll then click at y 205; Rig
  fields needed three scrolls; timeline dots at x 15.5 and 827.5 (y 301)
  dragged to x 624.5, snapped to 1.5 s with the held label and kept the rig.
  Shortcomings: no responsive layout; in portrait the top bar overlaps/clips
  (`Model (1` under Undo/Redo, Sculpt/Paint/Hair/Animate tabs hidden,
  Save/Settings off-screen), the first-run overlay text is clipped, rail 100
  px plus panel 260 px leaves 30 px viewport with the panel open, the Animate
  shelf wraps labels (~145 px) and status lines are cut; in landscape the
  right panel is only ~233-265 px tall, the viewport is ~233 px with the
  panel open, and the type menu overlays the shelf; both have small hit
  targets (timeline key reach 7 px, 12 px lane, 10 px scrollbar, 26 px rail
  rows) and hover-only hints. README copies left identical and unchanged
  (`dist/web/README.md` is served live, so `--url` is documented only here and
  in AGENTS.md until the next Preview publish); `dist/web` and Preview were
  not touched.
- 2026-12-20 Compact mobile browser layout: added `COMPACT_WIDTH` 600,
  `COMPACT_HEIGHT` 460, `COMPACT_RAIL_BUTTON_HEIGHT` 38 and
  `COMPACT_SCROLL_BAR_WIDTH` 18 in `main.rs` with `compact_shell`,
  `narrow_shell`, `rail_button_height` and `rail_button_size`. `frame_ui`
  applies the wider scrollbar style in a scoped `ui`. Portrait top bar now
  uses three rows (`mode_tabs`, `settings_button`, `top_bar_actions`, truncated
  document name) with all tabs, Save/Save As/Open/Undo/Redo and Settings on
  screen; desktop top bar stays one row. The right panel and UV Editor become
  bottom sheets (`panel_sheet`, `paint_uv_sheet`) in narrow portrait, while
  short landscape keeps 220 px right and 180 px UV side panels. Rail, branch and
  Paint rail buttons are 38 px in compact shells; branch panel width is 96 px
  in narrow portrait. Timeline is 48 px tall in compact shells with 16 px key
  reach, 20 px key lane and larger dots, while desktop stays 30 px/7 px/12 px
  and keeps smoke coordinates.   The first-run overlay wraps its text and flows
  the eight start buttons into a measured grid. In `narrow_shell` the status
  bar wraps both its summary and status rows instead of cutting text off at
  the right edge. Added five app tests (portrait reflow and first-run fit,
  portrait wrapped status text, landscape layout and viewport, timeline
  off-centre key grab, panel scrollbar drag 14 px from the right). Checks: fmt,
  clippy, rustdoc, wasm `cargo check`, workspace tests (704), packaging checkers
  and live check pass; existing browser smoke passed against a temporary build
  in `/tmp/simp-web-mobile` (46 `ok:` checks, 43 screenshots); local Firefox
  BiDi probes at 390×844 and 844×390 showed the portrait three-row top bar,
  fitted first-run overlay, bottom-sheet panel/UV sheet, usable viewport, and
  timeline key dragged to 1.5 s keeping rotation and rig. `dist/web` and
  Preview were not changed or republished. Updated `AGENTS.md`, `MAP.md`,
  `PLAN.md` and removed the deferred mobile row from `BACKLOG.md`.
- 2026-12-20 Compact mobile touch browser smoke: extended
  `packaging/smoke-web.py` so `start_firefox` sets touch testing prefs
  (`dom.maxtouchpoints.testing.value` 5, `dom.w3c_touch_events.enabled` 1,
  legacy touch APIs, coarse pointer capabilities) and writes a chrome
  `userChrome.css` min-width override, allowing `WebDriver:SetWindowRect` to
  produce exact 390x844 portrait and 844x390 landscape inner viewports. Added
  touch helpers, viewport and touch probes, and `check_mobile_touch_layout` at
  the end of `run_checks`. Each orientation asserts exact viewport,
  full-viewport canvas and coarse touch; touch-scrubs the timeline to the 45
  degree pose; touch-drags the panel scrollbar to expose Reset Pose and taps
  it (pose returns to rest); touch-drags the 2 s key dot to 1.5 s with held and
  dropped screenshots (keys, rotation and rig kept); and checks touchstart/
  touchmove/touchend plus `pointerType: "touch"` pointer counts. New
  screenshots 43-52 cover both start screens, Animate, scrolled panel, held
  moving-key label and dropped key. Checks: `python3 -m py_compile
  packaging/smoke-web.py`; full smoke against `/tmp/simp-web-mobile` passed 56
  `ok:` checks and 53 screenshots (00-52), with 43-52 inspected; one
  intermediate full run hit the existing painted ZIP immediate-reload
  recovery timeout and the rerun passed all 56; packaging checkers (6 + 8
  tests), deploy check and live check passed. `dist/web` and Preview were not
  changed, README copies stayed identical, and Rust sources were not changed.
- 2026-12-20: Investigated the painted ZIP immediate-reload recovery timeout
  from one full smoke run. Repeated stress and five instrumented full runs did
  not reproduce a failed IndexedDB flush; each showed paint pointer events,
  the urgent recovery transaction starting synchronously in `beforeunload`,
  and completion.   Hardened `check_painted_recovery` so it no longer assumes a
  single synthetic key and drag committed: it requires the Paint layout to
  replace Model (at least 20,000 changed body pixels; about 240,000 observed;
  retries one missed 3 key), then captures the central viewport before
  painting, requires at least 1,000 changed pixels after a brush stroke
  (about 3,600-4,300 observed; hover or missed drag about 200; retries one
  dropped drag), and raises explicit errors instead of treating a missed mode
  key, stroke or failed open as a recovery timeout. This does not loosen the
  recovery wait or its ZIP/name/untitled assertions. `python3 -m py_compile
  packaging/smoke-web.py` passed; full smoke against `/tmp/simp-web-mobile`
  passed 56 `ok:` checks; injected checks passed where a dropped first 3 key
  or first drag recovered through retry, and rejected a double 3-key miss in
  1.7 s, a double drag miss in 2.3 s and a corrupt Open in 2.6 s with explicit
  setup errors. `dist/web` and README copies were not touched.

- 2026-12-21: Finished M6 AI package and M7 card docs/checks. Added recipes
  01–09 (`docs/ai/RECIPES/*.md` + `.json`, markdown JSON blocks byte-equal to
  the JSON files; CI runs all nine, check-clean, and asserts each outcome:
  01 chair 60 faces, 02 bevel 114 faces, 03 four grain strokes with 256 px
  paint, 04 GLB starts glTF, 05 seam 8 boundary edges then 0 after
  `merge_by_distance`, 06 paint-only detail stays 12 triangles, 07 card folder
  files, 08 window 20 faces, 09 10-bone rig walk GLB). Added `select.faces`
  (`by: normal` axis/tolerance or `by: index` indices, `extend`) because
  scripts had no way to pick faces. Added procedural poly count:
  `PolyCount::{Low,High}` in `simp-core` generator (`generate_with_poly`) and
  primitives (`by_name_with_poly`), `"poly"` on `mesh.generate` and
  `mesh.add_primitive` (default low unchanged; high doubles tube/cone sides,
  adds one ellipsoid subdivision, doubles shell ribs, plane 4x4, cylinder/cone
  32 sides, icosphere subdiv 2, quadsphere subdiv 3; all check-clean, generators
  under 8k tris), plus Low/High `Low`/`High` control in the Generator panel
  with hover hints, hits and app test. Wrote `docs/ai/CHECKS.md` (numeric pass
  limits) and `skills/simp/SKILL.md` (Agent-Skills format, adapted from
  blender-lpm-skill for general models, current CLI/GUI/MCP flow, poly option,
  tool table, recipes). Added legacy MCP stdio transport in `simp-mcp`
  (`handle_line`/`serve`, JSON-RPC initialize/ping/tools/list/tools/call,
  `src/main.rs` binary) and `simp mcp` CLI subcommand; kept MCP deprecated but
  supported. Regenerated `docs/ai/TOOLS.json` + `MANUAL.md`; updated PLAN/MAP.

- 2026-12-21 (truthfulness pass after audit): Recipe 09 no longer claims a
  posed/skinned GLB (script drops `io.export`; tests assert pose differs at
  0 s vs 0.5 s and keep the walk key paths; prose says skinned GLB clips are
  not built yet). Recipe 05 states the open-seam case honestly (0
  non-manifold edges before/after, 8 -> 0 boundary edges), fixes the 0.2 m
  square size and the delete-vs-weld order text. Recipe 01 lists 6 undo steps
  (not 9 commands) and recipe 07 explains full coverage spans -90..+90 with
  the same row count. CHECKS.md marks 30k/100k as a design guideline, not
  check/UI enforced. SKILL.md trimmed from ~227 to ~150 lines, keeping flow,
  poly low/high rules and tool coverage while pointing to MANUAL/TOOLS/
  CHECKS/RECIPES. Added `generator_ui.rs` to the hover-hint guard list,
  supported `int[]` in the docs schema checker, added "cone sides" to the
  `mesh.generate` poly description, and refreshed stale MAP picker/§28 rows.
- 2026-12-21 (M6 acceptance doc fixes): Made the `mesh.draw` rect example valid
  on a default 1 m cube (plane y = 0.5, corners +-0.15) and added docs tests
  that run it and check a two-point line (`close: false`, selected cut faces,
  default `close: true` refused, zero normal refused). Documented `mesh.draw`
  point roles, plane usage, close behavior, new-face selection and separate
  seams; primitive placement, size extent and selection clearing; extrude
  direction/selection (non-zero distance; zero leaves zero-area side faces);
  bevel edge selection after extrusion. Updated command titles, regenerated
  TOOLS.json/MANUAL.md and refreshed SKILL.md. Checks: fmt, clippy, full
  workspace tests, rustdoc and wasm all pass; one auditor run, fixes applied.
- 2026-12-21 (bounds in check JSON): Added `bounds_min`, `bounds_max` and
  `dimensions` (`[x, y, z]` metres, `dimensions = bounds_max - bounds_min`,
  mesh vertices only, `null` on an empty mesh) to `CheckReport` and so to
  `simp check --json` and MCP `check_document`. Added core and CLI tests for
  cube bounds, hair exclusion, dimension math and empty nulls; updated the
  generated manual check section, the MCP tool description, `CHECKS.md` and
  `skills/simp/SKILL.md` to use these fields for grounding, centring and
  dimension reports.
- 2026-12-21 (additive primitive command): Added `mesh.append_primitive`
  (`primitive`, `size`, `poly`, optional `translate`) to `COMMANDS` (64
  commands). It keeps the current mesh, appends the primitive at `translate`
  from its normal origin placement, or without `translate` places it to the
  right (+X) of existing bounds with a gap of max(|size|*0.1, 0.05) m; an
  empty mesh uses normal placement. New faces become selected; the shared
  `append_mesh_selecting_new_faces` helper refactors `mesh.generate` onto the
  same append path, keeping paint/mask/rig/pose behavior via
  `append_generated`. Added tests for a six-cube multi-part chair (seat, four
  legs, backrest; 36 faces, check clean, bounds, selected-part transform) and
  auto-beside placement/refusal. Documented in generated TOOLS.json/MANUAL.md,
  the manual Mesh edit/rig/paint sections, `skills/simp/SKILL.md` (64
  commands) and `MAP.md`.
- 2026-12-21 (append_primitive audit fixes): Auto-beside placement now moves
  cube/sphere primitives so their lowest point sits on y = 0; `size` must be
  finite and greater than zero for `mesh.add_primitive` and
  `mesh.append_primitive` (shared `primitive_from_params`); shared docs schema
  helpers for primitive/size/poly; added tests for grounded auto-placement
  (cube + icosphere), paint/hair/rig preservation, high-poly icosphere and
  open plane append; wrapped manual paint line and updated TOOLS.json/MANUAL.md
  and SKILL.md auto-placement wording.
- 2026-12-21 (`simp shot --time` and keyed camera): Added
  `crates/simp-core/src/camera.rs` (`CameraKeyframe`, `CameraPose`,
  `CameraTrack`, `CameraError`; linear sampling with end holds, key replace
  within 0.0001 s, remove within 0.05 s, distance 0.2..=200 m, pitch
  ±1.55 rad). `.simp` stores an optional `camera` key list (`CameraFile`),
  validated on save/load; `RiggedParts` and `Document` carry `camera` and
  history restores it. Added commands `camera.set_key`,
  `camera.remove_key`, `camera.clear` (67 commands total) with docs metadata;
  regenerated `docs/ai/TOOLS.json` and `docs/ai/MANUAL.md`. `simp shot` gained
  `--time SECONDS` (finite 0..=600 s): it evaluates keyed bone paths from rest
  and samples camera keys at that time. Camera keys override `--view` framing
  so timed frames do not auto-zoom; without camera keys `--view` frames the
  posed mesh. Without `--time`, saved pose and view framing stay unchanged.
  App Animate playback/scrubbing and `frame_view` follow camera keys when
  present. Tests: core camera + io round-trip/invalid data, tools camera
  key/sample/persist/undo, app shot clap/errors/timed pixels (fixed camera
  keeps `iso` and `front` identical; camera-only zoom), and a CLI smoke shot
  of `shots/tree-grow.simp` at 0 s and 3.6 s. Checks: fmt, clippy, workspace
  tests and rustdoc (see final check run).
- 2026-12-21 (native animation export): Added `crates/simp-app/src/anim_export.rs`
  with `export_animation` and three native writers: staged PNG frame folders
  (`frame_000000.png` ...), lossless APNG (`.apng`/`.png`, plays once, frame
  delay from fps), and MJPEG AVI (`.avi`, RIFF hdrl/avih/strl/strh/strf, `00dc`
  JPEG chunks, `idx1` keyframe index; patched sizes and suggested buffers).
  Outputs are staged in a sibling temp file/folder and renamed on success;
  `.mp4`/`.webm`/`.mov`/`.mkv`/`.gif` are refused with a message naming `.apng`,
  `.avi` and folders. `simp shot` gained `--fps FPS` (1..=240) and
  `--duration SECONDS` (greater than 0, at most 600 s), used together and not
  with `--time`; frame count is `ceil(duration * fps)` (maximum 36000). Frames
  sample bones from rest at `i / fps` through `Document::evaluate_animation_at`;
  a file needs a keyed bone path or camera key. Camera keys set each frame's
  camera, and without camera keys the first frame's `--view` framing is held
  so the clip does not auto-zoom; frame 1 matches `--time 0.5` sampling in the
  app test. `simp-render::shot::HeadlessRenderer` reuses one wgpu device,
  pipelines, paint and hair across all frames and swaps only mesh buffers and
  camera. Updated generated `docs/ai/MANUAL.md`, `MAP.md`, and
  `skills/simp/SKILL.md`. Focused tests: 5 writer unit tests (folder, APNG
  frame/decode/delays, AVI header/JPEG frames/index, cleanup) and GPU test
  `cli_shot_animation_exports_frames_apng_and_avi_natively`. Manual CLI check:
  `shots/tree-grow.simp` at 2 fps for 1.5 s wrote 3 PNG frames, APNG and AVI;
  `ffprobe` reported MJPEG 1280x800 2/1 fps 3 frames 1.5 s and APNG 1280x800
  2/1 fps 3 frames; an extracted AVI frame matched the PNG frame at 41.8 dB
  PSNR (upright). Checks passed: fmt, clippy `-D warnings`, all workspace tests,
  rustdoc `-D warnings`.
- 2026-12-21 (animation export audit fixes): `--help` now names `.apng/.png`
  and `.avi` outputs; success messages use singular `1 ... frame`; frame
  folders refuse symlink targets up front and share one pixel-size check with
  the APNG/AVI writers; `HeadlessRenderer::new` starts with an empty viewport so
  the first mesh is uploaded once; `.png` APNG alias has a writer unit test.
  Added GPU test `cli_shot_animation_handles_no_camera_and_camera_only_clips`
  (fixed first-frame framing with no camera keys; camera-only zoom). The four
  headless GPU shot tests now take a shared `SHOT_TEST_LOCK` mutex: running all
  four in parallel caused reproducible Mesa llvmpipe SIGSEGV in the full
  workspace suite, and serializing them made the full suite pass (270 app bin
  tests). Re-ran fmt, clippy `-D warnings`, full workspace tests and rustdoc.
- 2026-12-21 (keyed part visibility and bone scale): Added
  `crates/simp-core/src/visibility.rs` (`PartVisibilityKey`, `PartVisibilityPath`,
  `PartVisibility`, `PartVisibilityError`; discrete key holds, visible before
  the first key, key replace within 0.0001 s, remove within 0.05 s, clear one
  part or all, part-count validation). Added `Mesh::face_parts()` (connected
  islands numbered from 0 by lowest face) and `Mesh::to_triangles_visible`
  skipping hidden faces. Added bone `scale` to `BonePose` and `BoneKeyframe`
  (default `[1,1,1]`, positive finite components, linear interpolation, matrix
  `T*R*S`, skinned deformation includes scale); `PoseFile`/`BoneKeyFile` save
  scale and default missing `scale` to one for older files. `.simp` stores
  optional `part_visibility` (`PartVisibilityFile`), validated on save/load;
  `RiggedParts` and `Document` carry visibility, history restores it, topology
  changes clear stale part keys, and appended parts keep existing keys. Added
  commands `part.set_key` (part optional: selected connected parts),
  `part.remove_key`, `part.clear`, plus optional `scale` on `rig.set_key` and
  `rig.pose` (uniform number or `[x, y, z]`), for 70 commands total; regenerated
  `docs/ai/TOOLS.json` and `docs/ai/MANUAL.md` with a Part visibility section
  and scale notes. App viewport and `simp shot` stills/animation frames sample
  visibility at the current/`--time`/frame time, skip hidden triangles and
  painted UVs, map visibility onto live tessellation previews, and frame by
  visible bounds; visibility-only clips work with `--time` and `--fps
  --duration`. Tests: core visibility/mesh-parts/scale/io legacy-default and
  visibility validation; tools part commands/save/load/undo/topology and rig
  scale keys/pose/deform; GPU app test
  `cli_shot_part_visibility_hides_parts_in_stills_and_frames` (hidden part
  pixels removed in still and animation frames; visibility-only `--time`).
  Updated `MAP.md` and `skills/simp/SKILL.md`. Checks: fmt, clippy, workspace
  tests and rustdoc passed.
- 2026-12-21 (visibility integration audit fixes): Viewport picking (face,
  edge, vertex, sculpt, draw, push/pull, cloth/hair click, weight brush), box
  selection, selection and weight overlays and the sculpt mask now skip
  hidden parts through shared face/edge/vert visibility helpers. The Animate
  shelf Play button and Space playback accept visibility-only clips through
  `Document::has_animation_keys`; opening, recovering or importing a document
  resets the playhead to 0 and grows the timeline to `animation_end_time`.
  `simp shot --help`, the camera/verification manual text and the Part
  visibility section now say `--time` and animation accept part visibility
  keys, framing uses visible geometry, hair stays visible when a part is
  hidden, and applying a bevel clears visibility keys. Added interaction test
  `hidden_parts_do_not_block_picking_and_opening_resets_the_timeline`.
  Checks rerun: fmt, clippy `-D warnings`, all workspace tests, rustdoc
  `-D warnings`.
- 2026-12-21 (Mihao Cat soup morph): Added `shots/mihao_build.py` and rebuilt
  `shots/mihao-soup.simp` (painted ZIP, 6074 verts, 7988 faces, 34 parts,
  6-bone rig `root`/`bowl`/`soup`/`body`/`face`/`limbs`, 128 px palette paint)
  with a clearer cat face (bold white arched eyebrows, dark closed-eye arcs,
  white muzzle pads, pink nose, mouth and pink inner ears), a turned
  crimson-lacquer pedestal with walnut foot and two gold collars, and a blue
  bowl with cream and gold rim, orange soup, cream swirl, five meatballs and
  five green leaves. Face parts ride the `face` bone from the head to the
  front of the bowl; paws, bib and tail tuck into the torso on `limbs`, the
  torso shrinks on `body` while the bowl grows from 0.12 to 1.0 scale and soup
  fills it, and the body parts hide at 1.52 s inside the bowl. Camera keys
  open close on the face, pull back for the morph and hold on the finished
  bowl. Rendered 96 frames at 24 fps / 4 s to `shots/mihao-soup.mp4`
  (1280x800 H.264) and a labeled 4-panel proof `shots/mihao-soup.png`.
  `simp check shots/mihao-soup.simp` reports 0 problems (no boundary,
  non-manifold, non-planar, flipped, inside-out, paint or rig problems).
- 2026-12-21 (hair animation keys, Bushy/Leafy Tree, tree growth proof): Added
  root-relative hair transform keyframing (`HairKeyframe`/`HairTrack`,
  `Hair::transformed_about_roots`) and commands `hair.set_key`,
  `hair.remove_key`, `hair.move_key`, `hair.clear_keys` (74 commands), with
  optional `.simp` `hair_animation` persistence, validation and load/save
  round trips. Keys rotate and scale each guide about its root, translate
  roots and scale ribbon width and curl by the geometric mean of the scale
  axes; `hair.clear` clears guides and keys in one undo step (metadata now
  says guides or transform keys are required). `Document::hair_at` samples
  hair in Animate preview and `simp shot --time`/animation frames
  (`HeadlessRenderer::set_hair` updates per frame; static hair ribbons are
  built once outside the frame loop); `has_animation_keys`,
  `animation_end_time`, timeline resync and statuses include hair keys. The
  Animate shelf now exposes hair keyframing: `Set Hair Key`, `Remove Hair
  Key`, `Clear Hair Keys` and a `hair: N keys` count; hair keys draw as green
  dots on the timeline and can be clicked or dragged to retime with snapping
  through `hair.move_key` (one undo step, Escape restores the clip, track and
  playhead). New app test
  `animate_shelf_keys_previews_retimes_and_clears_hair_without_bones` covers
  hair-only playback, scrubbed width sampling, green dots, key drag/undo and
  set/remove/clear; a new core test checks scaled ribbons scale curl and
  width.
  Renamed generator `tree` to `bushy_tree` (keeping `tree` as an alias) and
  added `leafy_tree`: a bare trunk with five branches, forks and a leader,
  with 96 Hair > Leaves guides grown on branch-end faces (18 kinds).
  `mesh.generate` installs the leaf hair with an empty hair layer, appends
  guides to a populated Leaves layer keeping its settings (1024 cap) and
  offsets hair with the mesh; a populated layer of another model is refused
  and changes nothing so the foliage always renders as Leaves.
  `append_generated_with_hair` keeps generation and foliage in one undo
  step. Updated generator UI categories/browser kinds (seven browser kinds,
  Trees: Bushy Tree, Leafy Tree, Pine), docs/ai regenerated, SKILL/AGENTS/MAP.
  Added `shots/tree_grow_build.py`, rebuilt `shots/tree-grow.simp` (185 verts,
  280 faces, 96 leaf guides, 12-bone component rig, 4 s growth/camera keys and
  hair scale keys, check clean), rendered `shots/tree-grow.mp4` (24 fps, 4 s,
  96 frames, 1280x800 H.264) and a labeled 6-panel `shots/tree-grow.png`.
  Frame 0 renders identically to an empty document; trunk grows from the
  ground, branches grow out of the trunk, forks branch out with leaves closed,
  then leaves sprout from branch ends and fill the tree.   Checks rerun: fmt,
  clippy `-D warnings`, rustdoc `-D warnings`, native build, all workspace
  tests (766).
- 2026-12-22 (Animate hair timeline visual pass): opened a keyed hair clip
  (icosphere with 140 Leaf guides and three hair keys at 0.5, 1.25 and 2.0 s)
  in Animate mode on isolated Xvfb `:96` with real pointer/key input via
  XTest. Checked Set/Remove/Clear Hair Keys, enabled/disabled states and
  hints, green dots and right-edge hover label, scrubbing, hair-only
  playback/Space, key drag commit and Escape cancel, and undo. Fixed layout
  and hint problems found: the 30 px desktop timeline let the top playhead
  handle/line cover the `0.00 s`/`2.0 s` readouts, the right-edge hover label
  overlapped the duration label, and the centered moving label covered a key
  dot at mid-timeline; the Play and Animate-tab hints omitted hair and the
  Timeline hint omitted hair priority. The desktop strip is now 40 px, with
  time, centered key hover/moving label and length in the top row, key dots
  in the middle lane, the playhead line starting at y+14, and its round
  handle at the bottom; the moving dot draws over the line. All four hints
  were updated and a focused app test,
  `animate_hair_timeline_keeps_labels_playhead_and_key_markers_clear`, checks
  hint wording and label/playhead/marker clearance. Rechecked live at
  1280×800, 720×480, 590×450 and 844×390. Checks: fmt, clippy `-D warnings`,
  rustdoc `-D warnings`, native build and workspace tests (767 passed).
- 2026-12-22 (tree-grow dense hair timeline pass): opened
  `shots/tree-grow.simp` (81 hair keys every 0.05 s over 0..4 s, 12 bone paths
  with 81 keys at the same times, leaf hair growing 2.2..3.35 s) in Animate
  mode on isolated Xvfb `:96` with real XTest input. Found and fixed two
  problems. First, `--open` left the default 2 s timeline: the shelf showed
  `length 2.00 s`/`2.0 s`, only 41 of 81 green dots had distinct columns and
  the rest stayed clamped on the right edge, and playback wrapped before the
  leaves; `App::start_with` now calls `reset_timeline_for_document()` so a
  loaded clip starts at its `animation_end_time()` (4.0 s). Second, hair and
  bone keys shared one lane and the selected trunk key won every hit, so
  every green dot hovered and dragged as `key trunk`; the timeline now draws
  an upper bone row and a lower green hair row (46 px desktop / 58 px compact
  strip). The nearer lane wins a hit and falls back to the other lane when it
  has no key in reach, while stacked bone keys still prefer the selected
  bone. Live checked: 4.00 s length, 81 pink and 81 green dots on separate
  rows across the full clip, lower-row hover `key hair: 3.50 s` versus
  upper-row `key trunk: 3.50 s`, scrubbing between dense keys to 3.47 s
  (full tree with leaves), playback from 1.9 s past the old 2 s cutoff through
  2.98 s with leaves and wrapping at 4.0 s, Space pause, hair drag
  1.0 -> 1.30 s on the lower row (`moving hair key: 1.30 s`, larger moving
  dot in the hair lane, hair 81 -> 80 keys because the occupied 1.30 s slot is
  replaced, bone path stays 81 keys, one undo step `hair.move_key`) and
  Escape cancel during a second drag restored 80 keys with
  `key move cancelled`. Added app test
  `animate_tree_clip_starts_at_full_duration_and_drags_dense_hair_keys`
  (opens a temp copy of the tree clip, checks the 4 s startup range, 81
  distinct columns in each row, row hover labels, scrub into leaf growth,
  playback past 2 s, hair drag/undo with bone keys untouched) and updated the
  timeline hint assertion. Checks: fmt, clippy `-D warnings`, rustdoc
  `-D warnings`, native build and workspace tests (768 passed).
- 2026-12-22: Made timeline scrubbing usable on dense clips and added zoom.
  Key hits now use tight bands (desktop 5 px reach / 6 px lane half-height,
  compact 8 px reach / 7 px lane) so empty track and top/bottom strip scrub
  instead of grabbing keys; the nearer row still wins and falls back to the
  other row only when it has no key in reach. Added `timeline_zoom` (1..16x)
  and `timeline_view_start` with `Zoom In`, `Zoom Out` and `Fit` buttons after
  the length field, `zoom Nx` readout, playhead-centred zoom, visible-range
  ticks/dots/hits and zoomed drag mapping. Added app tests
  `timeline_zoom_separates_dense_keys_and_keeps_scrub_and_hair_drag` and
  renamed the compact test to
  `mobile_timeline_scrubs_off_key_rows_and_zooms_for_key_drag` (off-row drag
  scrubs, 2x zoom then key drag); updated the tree clip test for off-row
  scrubbing. Live checked the tree clip copy on isolated Xvfb at 1280×800 and
  844×390: desktop click at 3.475 s on the hair row scrubbed to 3.47 s with
  the full tree, 4x zoom spread keys to ~62 px, hover `key hair: 3.50 s`,
  drag 3.5 -> 3.80 s committed `hair.move_key` with hair 81 -> 80 keys and
  bone path 81 keys; compact (844×390) click at y=311 scrubbed to 3.47 s,
  4x zoom spread keys to ~40 px, click between keys scrubbed to 3.47 s, drag
  3.5 -> 3.80 s committed `hair.move_key` with hair 80 keys and path 81 keys.
  Checks: fmt, clippy `-D warnings`, rustdoc `-D warnings`, native build and
  workspace tests serial (769 passed). Parallel workspace run hit a pre-existing
  GPU SIGSEGV in `simp-render` viewport tests; those 16 pass serially.
- 2026-12-22: Reviewed the timeline tight-hit-zone and zoom change. Replaced
  the duplicated view math with `TimelineView` (`x`/`time_at`/`shows`) shared
  by key hits, scrubbing, key drags and drawing; removed the two
  `too_many_arguments` allows; zoom buttons now use the live `timeline_zoom`
  for enabled state/readout and `Fit` calls `set_timeline_zoom`. Keys outside
  the visible view no longer draw or get picked within reach of a track edge.
  Tests now cover the desktop hair-lane boundary, compact 8 px reach and
  off-row scrub above the bone lane, zoom 1x/16x limits, clip-end view clamp,
  clip shortening and offscreen key exclusion; `MAP.md` hit-zone numbers were
  stale and are fixed. Checks: fmt, clippy `-D warnings`, rustdoc
  `-D warnings`, native build and workspace tests serial (769 passed). Live GUI
  was not re-run for this refactor pass.
- 2026-12-22: Second review pass after an independent audit. Fixed a panic in
  `timeline_top_label` when a long bone name is wider than the strip; moved
  lanes, compact flag and hit bands into `TimelineView`, shared the nearest-key
  scan (`nearest_timeline_key`), split painting into `paint_timeline` and
  simplified zoom clamping (`clamp_timeline_zoom`). Added tests for the
  overlap-row winner, desktop 5 px reach (4 px hit / 6 px miss), exact 4x
  visible dot count and positions, zoomed playback follow, zoom/view reset on
  open, and a long bone name on the compact timeline. Checks: fmt, clippy
  `-D warnings`, rustdoc `-D warnings`, native build and workspace tests serial
  (770 passed). Live GUI was not re-run.
- 2026-12-22: Rechecked the tree clip timeline live after the refactor and
  added generator categories/subtypes. Live on isolated Xvfb (1280×800 desktop
  and 844×390 compact, copy of `shots/tree-grow.simp`, real XTest input):
  off-row clicks below the hair lane and above the bone lane scrubbed without
  grabbing keys (desktop 3.46 s / 1.21 s, compact 3.47 s / 1.20 s; hair keys
  stayed 81); dragging the 1.00 s hair key to 1.30 s snapped and committed
  `hair.move_key` (hair 81 → 80 keys, path 81, one undo step); Zoom In stopped
  at 16x with the button disabled and Zoom Out stopped at 1x with Zoom Out/Fit
  disabled; at 16x mid-clip only keys 1.90–2.10 s drew, the 1.90 s key hovered
  as `key hair: 1.90 s`, the left edge had no 1.85 s key and clicking it
  scrubbed to 1.88 s; at clip end 16x keys at both edges (3.75 s and 4.00 s)
  drew and hovered their labels, and clicking the left edge selected the
  3.75 s hair key. Generator live at 1280×800: 12 categories in the menu,
  Quadruped subtype list (Generic, Dog, Cat, Bear, Fox, Koala, Capybara,
  Snake) generated a valid koala, and Biped → Alien generated two clearly
  different figures from random seeds (1388750389 tall/thin 640 tris;
  2978930725 squat cone head). Added 58 kinds (76 total in `KINDS`): Platforms
  (6), Rocks & minerals (6), Tools (7), Buildings (6), Office (7), Building
  interior (8), Everyday items (8), plus quadruped subtypes dog, cat, bear,
  fox, koala, capybara (snake moved under Quadruped subtypes) and biped
  subtypes man, woman, sasquatch, alien (seed-wild). `generator_ui.rs` keeps
  the type menu free of subtype kinds and shows a `Generator subtype` row only
  for grouped types; browser labels mark release-only types/subtypes.
  `mesh.generate` docs and `docs/ai` regenerated. Checks: fmt, clippy
  `-D warnings`, rustdoc `-D warnings`, native build and workspace tests
  serial (775 passed).
- 2026-12-22: Audit follow-up. Added app test
  `generator_subtype_row_fits_720_and_compact_sheet` (all Generator controls
  including the subtype row stay on screen, non-overlapping and aligned at
  720×480 and in the 390×844 compact bottom sheet, with the subtype hint);
  776 tests. Synced `packaging/README-web.md` and `skills/simp/SKILL.md` to
  the 76-kind/12-category/subtype UI. Rebuilt `dist/web` with
  `./packaging/build-web.sh` (8 public files, 12.72 MiB, deploy check ok) and
  ran `packaging/smoke-web.py` against it; updated stale smoke click
  coordinates (full/focused Generator Random and Generate row y, Animate
  preset row x/y, timeline key-drag bone-row y, compact portrait/landscape
  Reset Pose and timeline y) and the smoke passed all 56 `ok:` checks and 53
  screenshots (00-52). Preview was not republished. Checks: fmt, clippy
  `-D warnings`, rustdoc `-D warnings`, native build and workspace tests
  serial (776 passed).
- 2026-12-22: Added Hair model `Fur` (fifth model: `strands`, `patches`,
  `fur`, `leaves`, `feathers`; name `fur`, label `Fur`, ribbon 1.9x width
  full at the root and tapering to a soft point with a non-zero tip), shown in
  the Hair shelf/panel menus with its hint and `Hair model fur` hit. Furry
  generators now grow a Fur hair layer through `GeneratedAsset.hair`:
  `quadruped`, `dog`, `cat`, `bear`, `fox`, `koala`, `capybara`, `biped`,
  `biped_sasquatch` (coats on faces that do not look down at the ground, tiny
  faces skipped) and the new `carpet` generator (Building interior: low shag
  rug with fringe, 480 fur guides on upward faces). KINDS is now 77 kinds.
  `mesh.generate` append logic is model-generic (`generated hair needs the X
  hair model...`); `docs.rs`/`docs/ai` updated with the fur enum, generator
  text and `hair.set` fur name. APP test
  `cloth_and_hair_tools_show_shelf_options_and_click_objects` selects Fur and
  grows it. New tests `furry_generators_grow_clean_fur_coats_and_carpet_hair`
  (core: all 10 furry kinds deterministic, Low/High check clean, carpet roots
  on top, non-furry kinds bare) and
  `fur_generators_install_coat_and_carpet_hair` (tools: install, append,
  offset, undo, model conflict, `hair.set` fur), plus fur ribbon width/tip
  assertions in the hair tests. Updated README-web/SKILL/MAP/AGENTS to 77
  kinds and Fur. Rebuilt `dist/web` (8 public files, 12.79 MiB, wasm
  13,221,612 bytes) and browser smoke passed 56 `ok:` checks / 53 screenshots
  (00-52); Preview not republished. Rendered all furry generators + carpet
  with `simp shot` and viewed the sheet (brown dog coat, gray koala coat,
  rust shag carpet with fringe). Checks: fmt, clippy `-D warnings`, rustdoc
  `-D warnings`, native build and workspace tests serial (778 passed).
- 2026-12-22: Fur audit follow-up. `Builder::add_bare_spot` marks eye and
  nose spheres in biped, sasquatch, dog, cat, bear, fox, koala and capybara;
  `fur_hair` skips faces whose centre is inside a spot and drops roots inside
  it, so eyes and noses stay visible (front renders checked; core test covers
  a masked `fur_hair`). Fixed contradictory hints (Strands like grass or
  bristles, Patches like moss or grass) and moved the shared Hair model
  dropdown hint to `HairModel::menu_hint()`. App test
  `hair_mode_has_rail_shelf_and_panel_controls` now opens the right-panel Hair
  model menu, picks Fur and returns to Strands. Browser smoke now selects Fur
  from the Hair shelf model menu and requires the saved hair model to be
  `fur` (56 `ok:` checks, 55 screenshots). Docs note that Man/Woman/Alien stay
  bare and only `carpet` among furnishings grows fur. Rebuilt `dist/web`
  (8 public files, 12.73 MiB, wasm 13,161,062 bytes, sha256 `dc0ace54...`)
  and reran smoke clean; Preview not republished. Cleaned core test loop and
  high-poly report double calls. Checks: fmt, clippy `-D warnings`, rustdoc
  `-D warnings`, native build and workspace tests serial (778 passed).
- 2026-12-22: Procedural seed-variation fix. `leafy_tree` used the seed only
  for tiny angle/length jitter; it now varies trunk height/lean/girth,
  branch count (4–6, changing vertex count), golden-angle azimuths and start
  angle, branch heights/lengths/lifts/forks/leader lean, and leaf hair
  length, curl, roughness, stiffness and tint (still 96 guides, 4 segments).
  An audit of all 77 kinds at seeds 0, 1, 2, 7, 42 found many nearly fixed
  shapes; strengthened `bushy_tree`, `pine`, `plant`, `shell`, `fish`,
  `octopus`, `squid`, `spider`, `bird`, `insect`, `koala`, `fox`, `biped`,
  `biped_man`, `biped_woman`, `biped_sasquatch`, `quadruped`, `dog`,
  `capybara`, tools (`hammer`–`pickaxe`, `screwdriver`, `saw`), `computer`,
  `lamp`, `clock`, `bed`, `fireplace`, platforms, buildings and household
  kinds with seed-driven proportions, part counts (shell ribs, tiers,
  leaves, branches, slats, panels, posts, legs, buttons), lean, curl and
  detail placement. Bare eye/nose spots scale with the new head sizes.
  Added core tests `every_kind_changes_shape_clearly_with_the_seed` (average
  pairwise change >3% for every kind over five seeds) and
  `leafy_tree_seeds_make_different_trees`; updated recipe 09 to expect 12
  auto bones for its new high-poly biped seed 3. Rendered seed sheets for
  the changed kinds with `simp shot` and viewed them; rebuilt `dist/web`
  (8 public files, 12.76 MiB, wasm 13,185,505 bytes, sha256 `8e8d3d33...`)
  and smoke passed 56 `ok:` checks and 55 screenshots; Preview not
  republished. `shots/tree-grow.simp` untouched. Regenerated `docs/ai`,
  updated docs/AGENTS/SKILL/README-web/MAP. Checks: fmt, clippy
  `-D warnings`, rustdoc `-D warnings`, native build and workspace tests
  serial (780 passed).
- 2026-12-22: Seed-variation audit follow-up. Fixed the docs to say seeds
  vary shape, proportions, details and, where applicable, part counts (not
  part counts for every kind); removed a duplicate `add_shell` doc line.
  Strengthened `sofa`, `kitchen_counter`, `plate`, `koala`, `snake`, `window`
  and `filing_cabinet` so no same-topology seed pair stays near-identical;
  the generator test now also requires at least 1.2% RMS for every
  same-topology pair (lowest is now `filing_cabinet` and `gem` above that).
  Made `shots/tree_grow_build.py` read the variable branch/fork count from
  the generated mesh; tested it against a temporary output (seed 7: 158
  verts, 240 faces, 10 bones, 96 guides, check ok) without touching
  `shots/tree-grow.simp`. Updated MAP and regenerated `docs/ai`. Rebuilt
  `dist/web` (8 public files, 12.76 MiB, wasm 13,187,724 bytes, sha256
  `9982045e...`). The smoke's `generated_shape` check failed when a new
  plant seed had more vertices than the cube plus the first plant; it now
  accepts a new part larger than the existing model (still requires >=4
  new vertices, unchanged old vertices and a different shape). Reran smoke:
  56 `ok:` checks, 55 screenshots; Preview not republished.
- 2026-12-22: Split the procedural generators into category modules under
  `crates/simp-core/src/mesh/generate/`: `mod.rs` keeps `KINDS`, `PolyCount`,
  `GeneratedAsset`, dispatch, `Rng`, the shared `trunk_point_at_height` helper
  and public API; `builder.rs` holds `Builder`, `signed_volume` and `triple`;
  `tests.rs` holds the core tests; category files are `plants.rs`, `trees.rs`,
  `fungi.rs`, `sea_life.rs`, `creatures/{mod,bipeds,quadrupeds,critters}.rs`,
  `platforms.rs`, `rocks.rs`, `tools.rs`, `buildings.rs`, `office.rs`,
  `interior.rs`, `everyday.rs` and `fur.rs`. Generator bodies were moved
  without logic changes; `FurStyle` keeps its fields private and exposes a
  test-only guide-count accessor. Before/after `mesh.generate` files for all
  77 kinds, seeds 0, 1, 2, 7, 42 and low/high poly (770 cases) have identical
  sha256 hashes. Updated MAP and AGENTS. Checks: fmt, clippy `-D warnings`,
  rustdoc `-D warnings`, native build and workspace tests serial (780
  passed). Rebuilt `dist/web` (8 public files, 12.76 MiB, deploy check ok;
  wasm 13,193,684 bytes, sha256 `f538bb48...`) and smoke passed 56 `ok:`
  checks and 55 screenshots; Preview not republished.
- 2026-12-22: Strengthened `bear` and `cat` seed variation. `cat` now varies
  body length, width, height and leg clearance, all three head axes, snout,
  ears, each leg's thickness/paw/stance, and tail height/reach/curl. `bear`
  varies body length, width, height and leg clearance, the shoulder hump,
  all three head axes, snout/ears, each leg's thickness/paw/stance, and tail
  size/position. Each leg uses `add_planted_animal_leg` and
  `Builder::settle_y_since` so its real lowest vertex sits on the ground
  line. An audit found hovering paw bottoms in the first analytic layout and
  a detached bear tail; replaced the paw formula with vertex settling,
  anchored the tail with `Builder::ellipsoid_extent` (faceted low-poly
  icospheres reach only 0.85065 of their nominal radius) and added a shared
  `shape_change` test helper. Added core test
  `bear_and_cat_vary_body_head_and_limb_proportions`: 26 seeds at Low and
  High, each axis extent and height/width and depth/width ratios change by
  more than 1.3x, average pairwise RMS change above 5% and closest pair above
  2.5%, at least 4 closed parts touch the ground, and every closed part's
  bounds overlap another (no detached tails or paws). On seeds 0, 1, 2, 7,
  42 the average change rose from 3.98% to 7.56% for cat (closest pair 2.55%
  to 4.75%) and from 3.85% to 8.50% for bear (closest pair 2.88% to 6.20%).
  Rendered bare and furred seed sheets (seeds 0-15 and 42) plus furred
  closeups with `simp shot` and viewed them after the final fixes: cats and
  bears stay recognizable, ears/eyes/noses stay visible, feet meet the
  ground and the shapes vary clearly. Updated MAP and AGENTS. Checks: fmt,
  clippy `-D warnings`, rustdoc `-D warnings`, native build and workspace
  tests serial (781 passed). Rebuilt `dist/web` (8 public files, 12.77 MiB,
  deploy check ok; wasm 13,197,564 bytes, sha256 `0af04481...`) and smoke
  passed 56 `ok:` checks and 55 screenshots; Preview was not republished.
- 2026-12-22: Extended the grounded-feet and attached-part checks to the
  other quadrupeds: `dog`, `fox`, `koala`, `capybara` and `quadruped`.
  `dog`, `fox`, `quadruped` and `capybara` legs now use
  `add_planted_animal_leg` so each paw's real lowest vertex sits on the
  ground line (fixing hovering paws), and the now-unused `add_animal_leg`
  helper was removed. Dog, fox and quadruped tube tails and the capybara
  tail anchor to the faceted body with `Builder::ellipsoid_extent`. Koala
  stands on its two hind feet, so its check requires 2 planted parts while
  the four-legged kinds require 4. Added core test
  `other_quadrupeds_plant_feet_and_keep_parts_attached` (26 seeds at Low and
  High, grounded parts and every closed part's bounds overlap another).
  Rendered bare and furred sheets for seeds 0, 1, 2, 7, 42 with `simp shot`
  and viewed them: feet meet the ground, tails stay attached and shapes stay
  readable. Checks: fmt, clippy `-D warnings`, rustdoc `-D warnings`, native
  build and workspace tests serial (782 passed). Rebuilt `dist/web` (8 public
  files, 12.77 MiB, deploy check ok; wasm 13,201,216 bytes, sha256
  `b0fd40e6...`) and smoke passed 56 `ok:` checks and 55 screenshots;
  Preview was not republished.
- 2026-12-22: Reviewed the quadruped ground/attachment changes. Anchored
  the cat tail base with `Builder::ellipsoid_extent` (`-body_len * reach *
  0.92` instead of `-body_len * 0.90`), because the old base sat outside the
  Low body's 0.85065 extent; it now starts inside the faceted body at both
  polygon budgets like the other tails. Simplified `Builder::settle_y_since`
  by removing redundant range and finite guards. Cleaned the core tests:
  shared `QUADRUPED_SEEDS`, `min_max` for extent and ratio ranges,
  `boxes_overlap`, and `part_bounds` without the dead retain. Viewed cat seed
  99 Low and High side renders with `simp shot` and ran `simp check`: tail
  attached, feet planted, checks ok. Full checks passed (fmt, clippy
  `-D warnings`, rustdoc `-D warnings`, native build, workspace tests serial
  782 passed). Rebuilt `dist/web` (8 public files, 12.77 MiB, deploy check
  ok; wasm 13,201,591 bytes, sha256 `e1c1e8d1...`) and smoke passed 56
  `ok:` checks and 55 screenshots; Preview was not republished.
- 2026-12-22: Applied the grounded-feet and attached-part checks to the
  biped and critter generators: `biped`, `biped_man`, `biped_woman`,
  `biped_sasquatch`, `biped_alien`, `snake`, `spider`, `insect` and `bird`.
  Renamed the shared 26-seed list to `CHECK_SEEDS` and added core test
  `bipeds_and_critters_plant_feet_and_keep_parts_attached` (Low and High;
  planted counts 2 for bipeds and bird, 1 for snake and alien, 8 for spider,
  6 for insect, and overlapping closed-part bounds). Fixes: sasquatch fur
  tufts now start inside the upper torso ellipsoid; alien halo orbs connect
  with a thin stalk and eye placement scales by `Builder::ellipsoid_extent`
  (fixing a detached low-poly eye); bird feet sit on the leg ends and the
  tail base anchors with `ellipsoid_extent`; spider, insect and bird legs
  settle real vertices with `Builder::settle_y_since` so every foot touches
  the ground line. Viewed low seed sheets (0, 1, 2, 7, 42) for sasquatch,
  alien, bird, spider and insect plus high seed 42 and focused seed renders
  with `simp shot`: tufts, orb stalk, feet and tails are attached. Full
  checks passed (fmt, clippy `-D warnings`, rustdoc `-D warnings`, native
  build, workspace tests serial 783 passed). Rebuilt `dist/web` (8 public
  files, 12.77 MiB, deploy check ok; wasm 13,204,150 bytes, sha256
  `a88989bd...`) and smoke passed 56 `ok:` checks and 55 screenshots;
  Preview was not republished.
- 2026-12-22: Applied the grounded-feet and attached-part checks to the sea
  life generators: `coral`, `shell`, `spiral_shell`, `fish`, `octopus` and
  `squid`. Added core test `sea_life_plant_bases_and_keep_parts_attached`
  (26 seeds at Low and High; planted counts 1 for coral, shells and fish, 8
  for octopus arms, 2 for squid tentacles, and overlapping closed-part
  bounds). Updated `check_planted_parts` so a single closed part counts as
  attached. Fixes: fish tail base anchors with `Builder::ellipsoid_extent`
  (fixing a detached low-poly tail); octopus arms now end on a fixed ground
  line and settle real vertices with `Builder::settle_y_since` so all 8 arms
  touch the ground (previously 1-4 did), and arm roots sit slightly deeper in
  the head. Viewed seed sheets (0, 1, 2, 7, 42) for coral, shell,
  spiral_shell, fish, octopus and squid plus fish/octopus high seed 42 with
  `simp shot`: tails and arms are attached and all octopus arms reach the
  ground. Full checks passed (fmt, clippy `-D warnings`, rustdoc `-D warnings`,
  native build, workspace tests serial 784 passed). Rebuilt `dist/web` (8
  public files, 12.78 MiB, deploy check ok; wasm 13,207,507 bytes, sha256
  `13c4f8e3...`) and smoke passed 56 `ok:` checks and 55 screenshots;
  Preview was not republished.
- 2026-12-22: Applied the grounded-feet and attached-part checks to the
  plant, tree and fungi generators: `plant`, `fern`, `bushy_tree`,
  `leafy_tree`, `pine` and `mushroom`. Added core test
  `plants_trees_and_fungi_plant_bases_and_keep_parts_attached` (26 seeds at
  Low and High; planted counts 1 for plant, trees and pine, 5 for the five
  fern fronds, 3 for the three mushrooms, and overlapping closed-part
  bounds). Fixes: fern fronds and mushroom stems (tilted tube base rings)
  settle each frond or mushroom to the ground line with
  `Builder::settle_y_since`, so all 5 fronds and all 3 mushrooms touch the
  ground (previously 1-4 fronds and 1-2 mushrooms did). No detached parts
  found in the trees. Viewed low seed sheets (0, 1, 2, 7, 42) for all six
  kinds with `simp shot`: all bases sit on the ground and parts are attached.
  Full checks passed (fmt, clippy `-D warnings`, rustdoc `-D warnings`,
  native build, workspace tests serial 785 passed). Rebuilt `dist/web` (8
  public files, 12.78 MiB, deploy check ok; wasm 13,208,272 bytes, sha256
  `eccaf801...`) and smoke passed 56 `ok:` checks and 55 screenshots;
  Preview was not republished.
- 2026-12-22 AppImage rebuild for manual review: ran
  `./packaging/build-appimage.sh` and wrote
  `dist/SIMP-0.1.0-x86_64.AppImage` (8,636,920 bytes, sha256
  `d441694d...2ce55929`), its `.sha256` and `dist/README.md` with the current
  code (including the generator seed-variation, creature, sea life and
  plant/tree/fungi ground/attachment passes). Checks: checksum OK, direct
  `--version` printed `simp 0.1.0`, `desktop-file-validate` passed, CLI
  `run`/`check`/`shot` passed under unset DISPLAY/WAYLAND with
  `APPIMAGE_EXTRACT_AND_RUN=1` (generating fern, mushroom and `leafy_tree`;
  `check ok`, 1280x800 PNG), clean Xvfb `--open --frames 5 --ui-shot` passed
  and the screenshot shows the current UI (Cloth/Hair rail tools, Delete
  (Del) label) with the generated shapes, and
  `./packaging/check-ubuntu2204.sh` passed again on Ubuntu 22.04.5 (libc6
  2.35-0ubuntu3.8, libstdc++6 12.3.0-1ubuntu1~22.04, Xvfb 21.1.4, Mesa 23.2.1
  lavapipe), updating `target/ubuntu2204-check.png`. Updated AGENTS/MAP.
- 2026-12-22 (Scrub boss asset): Added `shots/scrub_boss_build.py` and built
  the rigged Scrub boss `shots/scrub-boss.simp` plus five clips (`-walk`,
  `-run`, `-charge`, `-slam`, `-rear`): 3.000 m undead reindeer, 3,538 verts,
  6,532 tris, 136 closed parts, 24-bone rig, 3-layer glowing red eyes, bare
  skull, faceted crystal antlers, exposed ribs/spine and layered blackened
  hide cloak. Walk 1.25 s, run 0.75 s and charge 1.0 s are exact loops (24 fps);
  slam 2.5 s kicks both front hooves then slams all four hooves to ground
  (skinned min y 0.0000 m at 1.84 s); rear 2.417 s rises on hind legs with
  front hooves 1.52/1.31 m up and antler tips 3.64 m. Walk, run and charge
  use two-bone leg IK with world-flat hooves and smooth body arcs (planted
  sole error <= 0.00002 m); slam/rear grounded hooves are flattened too. An
  audit caught hoof corners clipping the ground in the earlier FK walk
  (-0.055 m) and slam/rear holds (-0.023/-0.016 m); the IK walk, flat-hoof
  helper and per-frame skinned-mesh min-y check now report 0.0000 m on all
  five clips (fail below -0.012 m). All six docs pass `simp check --json`
  (ok, 0 topology/paint/rig problems). `--render` produced
  `shots/scrub-boss.png`, five labeled contact sheets and five 1280×800
  24 fps H.264 MP4s (30/18/24/60/58 frames). Updated MAP. No Rust code changed.
- 2026-12-22 (Scrub boss cleanup + merged timeline): Cleaned
  `shots/scrub_boss_build.py`: dropped unused imports/helpers (`copy`, `lerp`,
  `q_from_mat`, `m_rot`, `xf`, `BONE_ID`, `leg_cycle`, old FK walk,
  `load_font`, `cell_image`, `PANEL_TIMES`, sole stats), dead branches/
  parameters, duplicate early rest-pose setup and untouched scaffolding;
  unified walk/run/charge through `motion_table` + `pose_gait`, replaced
  camera branches with `LOOP_CAMERAS`/`SLAM_CAMERA`/`REAR_CAMERA` +
  `camera_key`, made `CLIPS` own clip frame counts, moved sheet times/
  columns/cell sizes into `CLIP_SHEETS` with one `compose_sheet`, and added
  `verify_merged` so the builder checks every merged key slice and clip-table
  frame/time entry against the standalone clips. Rebuilt standalone docs
  (`doc.json`, preview, texture), all six PNGs and all five MP4s (decoded
  frames and bytes) match the pre-refactor outputs exactly; core entries are
  byte-identical (only ZIP meta timestamps changed). Added
  `shots/scrub-boss-animations.simp`: five clips chained at 24 fps with a
  1-frame gap, 194 frames / 8.083333 s, 195 keys/bone, 18 shifted camera keys;
  top-level `doc.json` field `animation_clips` holds `fps`, `gap_frames`,
  `note` and per-clip `name`, `start_frame`, `end_frame`, `start`, `end`,
  `duration`, `loop` (walk 0..30, run 31..49, charge 50..74, slam 75..135,
  rear 136..194). `simp check --json` passes on all seven docs; merged key
  slices equal standalone clips exactly. Walk/run/charge start and end at
  their loop pose (not rest), slam/rear at rest; adjacent clips blend
  linearly over the 1-frame gap. Updated MAP. No Rust code changed.
- 2026-12-23 (Timeline markers): Added named animation timeline markers:
  core `crates/simp-core/src/marker.rs` (`TimelineMarker`, sorted `MarkerTrack`,
  trimmed unique names 1..=64 chars, move-by-name, nearest 0.05 s removal,
  validation, errors), optional `.simp` top-level `markers` with save/load
  validation and older-loader wrappers, `Document.markers` in undo/history/
  autosave/save/load with `edit_markers`, and `marker.set`/`marker.remove`/
  `marker.clear` commands (77 total) with schemas and manual
  `## Timeline markers`. Animate shelf adds a marker row (`Marker name`,
  Set Marker, Remove Marker, Clear Markers, `markers: N`); the timeline draws
  cyan flags/lines in the top band with hover and click-to-jump, and marker
  hits take priority over keys. `animation_end_time()` includes markers while
  `has_animation_keys()` does not. `shots/scrub_boss_build.py` now writes ten
  `<clip>_start`/`<clip>_stop` markers into `shots/scrub-boss-animations.simp`
  and `verify_merged` checks them against the clip table. Checks: fmt, clippy
  `-D warnings`, rustdoc `-D warnings`, native build, serial workspace tests
  (791 passed), docs regenerated and stable, builder check ok on all seven
  Scrub boss docs, 10 merged markers verified; isolated Xvfb 1280×800 Animate
  `--ui-shot` of the merged file viewed (marker row and cyan flags visible).
  Removed the generated shots autosave; `shots/tree-grow.simp` untouched.
- 2026-12-23 (Timeline markers audit follow-up): Fixed native autosave to
  call `Document::file_record()` so recovery copies keep hair transform keys
  as well as markers; extended the marker app test to check autosave markers
  and hair keys. Tightened marker validation so file records refuse untrimmed,
  unsorted, duplicate or > 600 s markers instead of normalizing them
  (`MarkerTrack::from_markers`, `MAX_MARKER_TIME`, `UntrimmedName`/
  `TooLongTime`), and `load_for_check` validates markers. Remove Marker now
  prefers the marker named in the shelf field when it is at the playhead, and
  the timeline shows the playhead marker's label when nothing is hovered.
  Removed duplicated nearest-marker search logic in core. Full checks pass
  after docs regeneration: fmt, clippy `-D warnings`, serial workspace tests
  (791 passed), rustdoc `-D warnings`, native build, docs stable; builder
  checks all seven Scrub boss docs clean.
- 2026-12-23 (Timeline markers frame and touch pass): Reviewed marker code
  with fresh eyes and fixed `MarkerTrack::validate` to reject duplicate names
  anywhere in the track, including non-adjacent duplicates (added a core
  test). Marker GUI now works down to the frame at 24 fps: Set Marker snaps
  the playhead and marker to the nearest frame; flags can be dragged with
  `MarkerDrag` (pointer or touch pointer events), snapping previews to frames
  and committing one `marker.set` undo step on release, selecting on a
  same-frame release and cancelling with Escape; `Marker -1f`/`Marker +1f`
  buttons step the selected marker by one frame. Compact layout gives the
  marker row 36 px tall controls (84 px name field) and a 12 px marker grab
  reach (desktop 7 px), and the manual documents frame snapping, drag,
  nudge and touch controls. Simplified tools time checking to the remove
  query; core validates `marker.set`. Added compact 390×844 app test with
  tap-to-scrub, name typing via text events, Set Marker, +1f nudge, touch
  drag at 10 px from the flag, compact-reach tap and control-fit/height
  assertions; extended the desktop marker test for nudge, drag undo and
  Escape cancel. Checks: fmt, clippy `-D warnings`, rustdoc `-D warnings`,
  native build, serial workspace tests (792 passed), docs regenerated and
  stable, builder checks all seven Scrub boss docs clean with 10 merged
  markers. Viewed isolated Xvfb `--ui-shot` of `shots/scrub-boss-animations.simp`
  in Animate mode at 1280×800 and 390×844: marker row, -1f/+1f buttons, cyan
  flags and `markers: 10` visible; 390×844 wraps controls onto two rows with
  all controls on screen. Removed temporary shots and `/tmp` files;
  `shots/tree-grow.simp` unchanged.
- 2026-12-23 (Timeline markers audit fixes): Fixed Escape-cancelled marker
  and key drags so the rest of the held pointer gesture is ignored until
  release instead of scrubbing the playhead (`timeline_pointer_cancelled`);
  extended the marker and key drag tests to move while still held after
  Escape. Fixed `timeline_frame_snap` so a clip ending between frames uses
  the last whole frame (frame and stored time match; e.g. 1.29 s clip -> frame
  30 / 1.25 s), with a focused frame-snap test. Cut the redundant
  `MarkerTrack::marker_count` (use `markers().len()`), shared the app's
  post-command playhead update (`marker_placed_at`), removed per-frame marker
  track cloning during drag preview, and folded duplicate drag-finish status
  text. Checks: fmt, clippy `-D warnings`, rustdoc `-D warnings`, native build,
  wasm32 check (passes; existing `visible_faces_for` dead-code warning),
  serial workspace tests (793 passed), docs stable, builder clean on all seven
  Scrub boss docs; removed temporary files and autosaves.
- 2026-12-23 (Co-located marker cycling): Timeline flags that share one time
  now cycle on repeated clicks or taps. Added `timeline_marker_group_at`
  (all visible markers at the clicked time within the 7/12 px reach) and
  `timeline_marker_click_at` (cycles in sorted name order; a marker selected
  at the playhead starts the cycle, otherwise the first sorted name is
  picked). `timeline_marker_at` now picks the selected co-located marker, so
  hover labels and flag drags use the cycled marker. Updated the timeline
  hover hint and manual to describe cycling. Extended the 390×844 compact
  touch test to add End at Start's frame, tap the shared flag End -> Start ->
  End, drag Start only, and select/remove End from the old flag; added
  `animate_colocated_markers_cycle_on_click_and_hover` for desktop clicks,
  hover label, wrap-around and dragging the cycled marker. Checks: fmt,
  clippy `-D warnings`, rustdoc `-D warnings`, native build, serial workspace
  tests (794 passed), docs regenerated and stable, builder clean on all seven
  Scrub boss docs; `shots/tree-grow.simp` unchanged, no autosaves or temp
  files. Cycling was verified through the app harness; no live mouse/touch
  UI shot was taken for this behavior (layout is unchanged).
- 2026-12-23 (Co-located marker cycling audit fixes): Folded click cycling
  and hover/drag lookup into one no-allocation `timeline_marker_at(..., cycle)`
  helper, restored the `timeline_key_at` doc comment, and grouped markers
  within 0.1 ms so hand-edited near-equal times share one flag. A click on a
  shared flag now reports `<position> of <count> at this time` in the status
  line, and the manual states the playhead-selected start rule. Expanded the
  desktop test to three co-located markers, wrap-around, status positions,
  dragging the cycled marker and a near-time marker; compact test asserts the
  status count. Checks: fmt, clippy `-D warnings`, rustdoc `-D warnings`,
  native build, wasm32 check (passes; existing `visible_faces_for` warning),
  serial workspace tests (794 passed), docs stable, builder clean on all seven
  Scrub boss docs; `shots/tree-grow.simp` unchanged, no autosaves/temp files.
- 2026-12-23 (Prev/Next marker navigation): Added `Prev Marker` and
  `Next Marker` buttons to the Animate marker row (hit labels `Previous
  marker`/`Next marker`, 36 px compact controls). They call `jump_marker`,
  moving the playhead to the previous or next distinct marker time without
  moving markers, stopping playback and adding no undo step. Markers sharing
  a time count as one stop and the first sorted name there is selected via
  the shared `select_marker` helper (also used by timeline flag clicks; it
  reports co-located position in the status). Each button is disabled when no
  marker lies before/after the playhead. Manual updated. Added desktop test
  `animate_marker_navigation_jumps_between_marker_times` and compact touch
  taps in the 390×844 test; compact controls fit in three wrapped rows.
  Checks: fmt, clippy `-D warnings`, rustdoc `-D warnings`, native build,
  wasm32 check (existing `visible_faces_for` warning), serial workspace tests
  (795 passed), docs stable, builder clean on all seven Scrub boss docs.
  Viewed isolated Xvfb 1280×800 and 390×844 Animate `--ui-shot` of
  `scrub-boss-animations.simp`: Prev/Next Marker visible with Prev disabled at
  0 s, all compact controls on screen. Removed temporary files; no autosaves;
  `shots/tree-grow.simp` unchanged.
- 2026-12-23 (Marker navigation review fixes): Extracted
  `shelf_ui::marker_time_group` (anchored on each group's earliest marker) and
  used it for timeline flag click cycling, `select_marker` status counts and
  the new `App::marker_jump_target`, which is now the single source for
  Prev/Next Marker enablement and `jump_marker`. This removes duplicated scans
  and dead no-target status branches, and keeps chained near-time markers
  (for example 1.0, 1.00008, 1.00016) reachable: navigation stops at group
  anchors and selects the first sorted name. Manual now notes disabled
  buttons and playback stop. Added test
  `animate_marker_navigation_keeps_chained_near_markers_reachable`. Re-ran
  full checks after fixes (fmt, clippy, serial tests 796 passed, rustdoc,
  build, docs stable, wasm32 check, builder, no autosaves, tree-grow
  unchanged).
- 2026-12-23 (Web rebuild + touch timeline marker check): Rebuilt `dist/web`
  with `./packaging/build-web.sh` (8 public files, 12.82 MiB, deploy check
  ok; wasm 13,255,862 bytes, sha256 `380b1819...56974`). Extended
  `packaging/smoke-web.py` compact touch checks to add Start/Stop markers
  with touch taps and field typing, drag the Start flag to snap to 24 fps
  frame 20, step Marker +1f/-1f to frames 21/20, and cancel a held flag drag
  with Escape while the touch stays down; the cancel check saves while held
  (Start moved to 1.25 s), saves while still held after Escape (Start restored
  to frame 20), then releases and saves (still frame 20). Updated stale desktop and compact
  coordinates after the Prev/Next Marker buttons changed the shelf height
  (desktop ANIMATE_TIMELINE_Y 620, ANIMATE_KEY_DRAG_Y 613, ANIMATE_PRESET_Y
  552; portrait/landscape scrub, key, panel Reset Pose and marker rows).
  All marker touch steps passed in portrait 390×844 and landscape 844×390 on
  Firefox with coarse touch input and pointerType touch. Escape cancels a
  held touch drag; there is no on-screen touch-only cancel control. Full
  `smoke-web.py` passed all 64 ok checks and 55 screenshots; deployment
  checker tests passed (6 and 8). No app source changed after the build.
- 2026-12-23 (Marker Cancel control + browser pointer interruptions):
  Added `marker_cancel_rect` and a painted red `Cancel` control (compact
  88×36 px, desktop 68×24 px) at the bottom right of the timeline, below the
  marker flag band, while a
  marker drag is active. Releasing the dragged pointer on Cancel or touching
  it with a second finger calls `cancel_marker_drag` and reports `marker move
  cancelled`. `timeline_pointer_cancelled` now clears only after every pointer
  and touch is up. `web/index.js` tracks the primary pointer and on
  `pointercancel`/`touchcancel` calls exported `simp_pointer_cancel` (new
  `LIVE_APP` bridge and `App::cancel_browser_pointer_interruption`, the
  Escape restore path without needing keyboard focus) plus a synthetic
  pointerup (and synthetic touchcancel for pointercancel) so egui does not
  stay stuck. `docs.rs` manual text and `docs/ai/MANUAL.md` updated.
  Checks passed: fmt, clippy -D warnings, rustdoc -D warnings, native build,
  serial workspace tests 796 passed; `./packaging/build-web.sh` passed
  (8 public files, 12.83 MiB, wasm 13,259,187 bytes, sha256 `78a4f150...`);
  full `smoke-web.py` passed all 74 ok checks and 57 screenshots. Compact
  touch checks passed in both 390×844 portrait and 844×390 landscape: held
  flag drag saved at 1.25 s then released on Cancel restores frame 20;
  second-finger tap on Cancel restores frame 20 while the first finger is
  held; DOM pointercancel and touchcancel each restore frame 20 while held,
  stay restored after release, and later marker +1f/-1f taps work.
  Screenshots 53/54 viewed: Cancel control is visible and legible in both
  orientations. Preview was not republished.
- 2026-12-23 (Marker Cancel audit follow-up): Moved the Cancel control to the
  bottom right of the timeline below the marker flag band after an audit found
  a right-end flag drag could release on the old top-right control and cancel.
  Added a compact right-end Stop drag check (1.5 s to 1.8 s commits to frame
  43) in both orientations. Shared Escape/browser cancellation through
  `cancel_pointer_edit_with_status`, added a hover hint on the painted Cancel
  control, cleared `lastTouch` at pointerup/cancel and when all touches end,
  and folded the manual paragraph. Rechecked fmt, clippy -D warnings, rustdoc
  -D warnings, native build, 796 serial tests, web build (`78a4f150...`,
  13,259,187 bytes) and full smoke 74 ok checks/57 screenshots; compact
  portrait/landscape checks passed. Screenshots 53/54 re-viewed: Cancel is
  clear at the bottom right in both orientations.
- 2026-12-24 (Vector UVs backlog): Added Vector UVs to `BACKLOG.md` under
  Export as a later feature, using Scrub's separate interpretation as the
  reference point. The entry records the requirement to warn the user before
  export about every normal export option the vector output leaves out (mesh,
  raster PBR maps, hair, rig, clips). Docs-only change; no code or checks.
- 2026-12-24 (Vector UVs implementation plan): Replaced the one-row Vector UVs
  backlog note with SIMP's concrete definition and a short deferred plan in
  `BACKLOG.md`. Vector UVs is a document paint mode saved as vector layers in
  UV space (brush shapes, gradients, mesh warp) with glTF-core PBR channels
  (base, roughness, metalness, height to normal, occlusion, emissive),
  rasterized to dirty tiles for the 1k/2k viewport and baked to standard PNG
  maps for GLB/OBJ/card; a native Vector UVs export writes SVG layer art plus
  a manifest. The plan covers the first-Paint-open and painted-generator
  Pixel/Vector chooser, vector tools, the RX 550 realtime and level-scale
  budget, and acceptance criteria for the pre-export loss warning and
  `confirm_loss` headless flow. Design only; no code changed or checked.
- 2026-12-24 (Vector UVs plan audit fixes): Tightened the deferred plan after
  one audit: Pixel and Vector documents are now explicitly exclusive (no mixed
  layers); mode is in Paint state/undo/autosave and can change while no paint
  exists or after clearing; named `io.export_vector_uvs` and the shared
  `confirm_loss: true` hook; shared `BakedPaint` path gains optional occlusion
  and emissive while Pixel exports keep current PNGs; Vector UVs SVG layers
  stay unwarped with warp grids in `vector.json` (warp grids were removed in
  the shapes-only scope entry below); and added measurable RX 550 viewport and
  24-instance 1280×720 level-scale criteria. Docs-only change; no code or
  checks.
- 2026-12-24 (Vector UVs shapes-only scope): Narrowed the deferred Vector UVs
  plan after the user clarified the goal: crisp cartoony paint at any
  resolution. Removed mesh warp and all stroke/line-width/text/filter scope;
  Vector mode is now closed filled shapes (solid or gradient fill) and a shape
  brush that places separate filled stamps, never lines. The face geometry and
  UVs carry the shape. The vector source stays resolution-free. To close the
  contract, vector bakes got their own 64..=8192 px range
  (`VECTOR_MAX_BAKE_RESOLUTION`) with tiled CPU bakes above 2k, separate from
  the pixel layers' 2048 px cap and the RX 550 live 1k/2k budget; 4k/8k are
  offline hero bakes from the same source. Updated the cost to 6 d and added
  crisp 1k/2k/4k re-bake acceptance. Docs-only change; no code or checks.
- 2026-12-24 (Vector UVs data/command spec): Wrote `VECTOR_UVS_SPEC.md` as
  the not-built contract: `.simp` container (`paint_mode` in doc.json,
  vector.json with 18 channel/layer lists, meta.json vector fields), shape,
  fill/gradient records and validation limits, `paint.mode`/`paint.unwrap`/
  `paint.set`/`paint.clear` plus `paint.shape.add|update|remove|pick`
  signatures and reports, export commands with 64..=8192 px vector bake range,
  exact loss matrix and `run_with_report`/CLI `--json` contract. Replaced the
  long BACKLOG plan with a summary linked to the spec and added the spec to
  MAP.md. Docs-only change; no code or checks.
- 2026-12-24 (Pixel paint PBR channels): Added Occlusion and Emissive to pixel
  paint: six channels × 3 layers, default stacks, legacy 4-channel/12-layer
  `.simp` load, 18-layer saves, `BakedPaint` optional maps with ORM packing,
  GLB `occlusionTexture`/`emissiveTexture`/`emissiveFactor`, OBJ `map_Ke` +
  `<stem>_emissive.png`, viewport composite/lighting previews, shelf
  buttons with separate Base and Emissive brush colours plus scalar values,
  and generated docs. Audit follow-ups added isolated occlusion-only and
  emissive-only GLB tests, extended the preview parity test to all six
  channels, and looped the composite shader over the three layers per channel.
  The composite pass stores 18 premultiplied layer slices in one texture array
  with two texture bindings, below the 16-sampled-texture stage limit. Updated
  CHECKS, SKILL, VECTOR_UVS_SPEC Pixel rules, PLAN, AGENTS and browser smoke
  (expects 18 layers).   Checks: fmt, clippy -D warnings, rustdoc -D warnings,
  native build and 806 serial workspace tests passed; browser smoke and the
  Bevy GLB check were not run, and the UI was not viewed.
- 2026-12-24 (Shared export loss warning and confirm_loss): Added
  `simp_core::export_loss` (`ExportTarget`, `ExportContent`, `LossItem`,
  `LossReport`, `preflight`, `vector_uvs_available`) and wired GLB, OBJ and
  card exports through it. A probe export test found two extra real losses:
  saved non-rest pose (existing exports use the rest mesh) and active paint on
  the card (the card bakes flat mesh colour and hair only). Added the `pose`
  row for GLB/OBJ/card, narrowed OBJ `occlusion` to a painted occlusion
  channel, and changed card `baked_pbr_maps` text to name painted surface
  detail. Item order is vector, mesh, baked maps, occlusion, hair, rig, pose,
  animation. `Document` has private report state; added `CommandError.report`,
  `ScriptReport`, `run_with_report`, `run_json_with_report` and
  `run_script_with_reports` while keeping old wrappers. Exports preflight after
  parameter/mesh/paint validation, refuse with plain text plus JSON report and
  write nothing without `confirm_loss: true`, then write once and return a
  receipt (`target`, `path`, `files`, `confirmed_loss`, `lost`,
  `bake_resolution` for painted GLB/OBJ). GUI warning opens after the
  destination pick: Cancel is default (Escape/backdrop/Enter cancel), Export
  anyway confirms, status names the path and lost items; card GUI routes
  through `io.export_impostor` then verify. `simp cmd --json` prints
  `{ok,command,report}` and `simp run --json` adds `reports`. Updated
  `VECTOR_UVS_SPEC.md` §6, CHECKS, SKILL, PLAN, AGENTS, MAP, recipe 07 and
  regenerated TOOLS.json/MANUAL.md. Audit follow-ups strengthened the probe
  (OBJ hair face count) and GUI tests (existing destination preserved on
  cancel, keyboard Tab+Space Export anyway). Checks: fmt, clippy -D warnings,
  rustdoc -D warnings, native build and 817 serial workspace tests passed,
  plus the targeted export-loss tests after those test-only changes; GUI was
  covered by headless egui tests but not viewed, and browser/Bevy checks were
  not run.
- 2026-12-24 (Export-loss cleanup): Made `io::obj::write`/`write_with_paint`
  return the written file names (OBJ, MTL, then paint PNGs) and removed
  `obj_output_files`, so `io.export` receipts come from the writer and cannot
  drift. Folded the duplicated confirm/refusal/receipt code of `io.export`
  and `io.export_impostor` into `finish_export`. Added `docs::param_is_bool`;
  `extract_json_param` and `parse_cli_params` now keep a literal `--json`
  value after a non-boolean `--name` (and `--name=--json` still works) while
  a bare boolean flag before `--json` keeps the JSON output flag. Updated
  `MAP.md` and `AGENTS.md`. Checks: fmt, clippy -D warnings, rustdoc
  -D warnings, native build and 818 serial workspace tests passed; GUI was
  not viewed and browser/Bevy checks were not run.
- 2026-12-24 (Shapes-only Vector UVs core and exports): Built the contract in
  `VECTOR_UVS_SPEC.md`: `simp_core::paint::vector` types, strict JSON and
  validation; `PaintMode`/`VectorPaint` in `Paint` with mode lock/unlock,
  Vector rasterization (4×4 coverage, blend math, 4 px bleed) and `check`
  mode/shape fields; Vector `.simp` ZIP with `doc.json` `paint_mode`,
  `meta.json` `paint_mode`/`vector_version`/`channels`, source `vector.json`,
  `preview.png`, no `tex/` or texture fields, mode-only plain files and legacy
  Pixel loads; `bake_with_paint_at` plus GLB/OBJ `_at` exports for 64..=8192
  Vector bakes (Pixel refuses override); commands `paint.mode`,
  `paint.shape.add`/`update`/`remove`/`pick`, `io.export` `bake_resolution`
  and `io.export_vector_uvs`; new `simp_core::vector_export` writes `uv.svg`,
  layer SVGs, manifest `vector.json` and `preview.png` atomically; shared
  export-loss preflight Vector rows active; GUI Export dialog has a
  disabled-with-hint `Export Vector UVs…` button and folder picker purpose;
  docs/ai regenerated (83 commands, nested `params` script form for commands
  with an `id` param). Audit fixes: Vector UVs preflight no longer lists the
  three Vector loss rows (editable SVG output keeps them); rotated ellipse
  bounds use the true ellipse extent; chosen paint mode survives mesh
  replacement and stale-paint topology clears; folder export renames over an
  empty destination in one atomic step instead of deleting it first. Tests
  include `simp-tools/tests/vector_uvs.rs` (6), rotated ellipse and shape
  limit/id-overflow tests, and core save/load refusal tests. Deferred: live
  GUI Vector tools/UV preview, first-open Pixel/Vector chooser, generator
  `paint_mode`, GUI visual checks, tiled 4k/8k bakes, RX 550/Bevy checks.
  Checks: fmt, clippy -D warnings, rustdoc -D warnings, native build and 830
  serial workspace tests passed; existing headless egui tests passed, but the
  new Vector UVs button was not viewed and browser/Bevy checks were not run.
- 2026-12-25 (Vector validation, pixel and export-button GUI tests): Added
  focused tests for the Vector shapes-only path. `crates/simp-core/src/paint/
  vector.rs` now covers circle/ellipse/rect bounds and sizes, rotation range,
  polygon point count/bounds/repeat/zero-area/self-intersection, fill keys and
  values, gradient stop counts/order/endpoints, gradient value interpolation
  and clamping, and source record/layer/id validation. `crates/simp-core/src/
  paint/mod.rs` adds exact pixel tests for linear/radial gradients at the pixel
  centre, 4×4 coverage and shape opacity on edges, per-layer blend modes and
  scalar channel values, and UV coverage clipping with the 4 px bleed.
  `crates/simp-app/src/main.rs` adds
  `export_vector_uvs_button_hint_picker_and_warning_flow`: the Export Vector
  UVs button is disabled with its hint in Unset, mode-only Vector and mode-only
  Pixel, a disabled click opens no picker, an unwrapped Vector document opens
  the folder picker, Export opens the shared loss warning with mesh and baked
  PBR maps, Cancel returns to Export with no target folder and reports that
  nothing was written, and reopening through the picker plus Export anyway
  writes `uv.svg`, `layers/base/0.svg`, `vector.json` and `preview.png`, names
  the path and lost items in the status line, and keeps the shape colour in
  the layer SVG. The edge pixel test also checks opacity times partial coverage,
  and the bounds tests assert rotated non-square ellipse/rect extents after
  catching swapped sin/cos in ellipse and rect bounds (`sin_cos()` returns sin
  first); both now use the true extents. Docs updated
  (`VECTOR_UVS_SPEC.md`, `MAP.md`, `AGENTS.md`, `BACKLOG.md`). Checks: fmt
  check, clippy -D warnings, rustdoc -D warnings, native build and 840 serial
  workspace tests passed. The GUI test is headless; the button/dialog was not
  viewed and browser/Bevy checks were not run.
- 2026-12-25 (Live GUI Vector tools, chooser and UV preview): Built the
  deferred GUI Vector path in `crates/simp-app/src/paint_ui.rs`, `rail_ui.rs`,
  `shell_ui.rs` and `main.rs`. `request_mode` opens the first-open
  Pixel/Vector chooser modal when the Paint tab or Paint mode hotkey is used
  with mode Unset and empty paint; Cancel, Escape and backdrop leave mode Unset
  and stay out of Paint, while Pixel/Vector unset and enter Paint. Vector mode
  now has its own rail and shelf: Shape (click adds one shape), Brush (drag
  batches separate stamps within remaining limits as one undo step), Gradient
  (click adds the default gradient, drag sets linear endpoints or radial
  radius), Select (pick then translate), Erase (pick then remove) and Pick
  (samples the channel composite then runs `paint.shape.pick`); Shape and
  Select have no shortcut, while PaintBrush/PaintFill/PaintErase/PaintPick
  shortcut actions map to Vector Brush/Gradient/Erase/Pick with rail labels
  and hints. The Vector shelf adds shape kind (Circle/Ellipse/Rect/Polygon),
  size, aspect/rotation, sides, opacity, gradient kind and end colour/value,
  channel/value, layer, height view, Auto unwrap and Vector-only Clear
  layer/all; Pixel shelf labels and controls are unchanged. Live drags keep
  the document unchanged; the model viewport previews at ≤256 px through
  `Paint::vector_preview_at`, the UV Editor previews through
  `Paint::preview_rgba` at panel resolution, and release sends one command;
  Escape cancels with no history. Geometry clamps
  to 0..1, Vector UV Editor edits must start on an island, Brush and Select
  drag samples must stay on a UV island, and the UV preview cache key now
  includes mode, layer channel and a Vector source hash so shape edits refresh
  the preview. Added the core preview-copy test and eight headless egui tests
  (chooser/Cancel, Shape/Brush/Gradient with live previews, Select/Erase/Pick/
  Clear/layers, fit+hints at 720×480 and 390×844 with UV channel and shape-edit refresh,
  model viewport tools, shelf shape kinds/sizes/opacity, rail shortcuts/labels).
  Clippy fixes: renamed `from_uv_panel` to `is_uv_panel` and used `clamp` for
  preview resolution. Audit fixes: Brush and Select drags now require UV-island
  samples so gaps and seams cannot make hidden shapes, Brush also drops
  off-island stamp centres, `vector_source_hash` includes the layer channel,
  and the docs now separate the model viewport preview (`vector_preview_at`,
  ≤256 px) from the UV Editor preview (`preview_rgba`, panel resolution) and
  no longer claim layer-refresh tests. Added regression tests for island-only
  Brush/Select drags and the channel hash. Docs updated (`VECTOR_UVS_SPEC.md`,
  `MAP.md`, `AGENTS.md`, `BACKLOG.md`). Deferred: generator `paint_mode`, GUI
  visual checks, tiled 4k/8k bakes and RX 550/Bevy checks. Checks: fmt check,
  clippy -D warnings, rustdoc -D warnings, native build and 850 serial
  workspace tests passed. GUI is covered headlessly but was not viewed;
  browser/Bevy checks were not run.
- 2026-12-25 (Vector UVs simplification review): Fresh cleanup pass on the
  shapes-only Vector work without behavior change. `ShapeInput` now owns
  `to_json` (built from a shared `shape_fields` helper with `Shape::to_json`),
  `Shape::input` replaces manual field copies, and `Shape::validate` shares
  `validate_shape_parts` with `ShapeInput`. The GUI builds typed `ShapeInput`
  and `Fill` values (reusing core `ShapeKind::bounds` for centre clamping and
  moved-shape extents) instead of hand-built JSON plus parse round trips;
  `vector_add_shapes` converts once at the command boundary, live previews
  append typed shapes with one fresh-preview helper, and one pick-command
  helper replaces four duplicated `paint.shape.pick` payloads. The Pixel and
  Vector shelves share channel, colour/value and layer controls; both Paint
  rails share one button helper; shape-kind and gradient-kind labels, hits and
  hints live on their enums; the GUI reuses core `color_text` instead of a
  local `hex_color`. `io.rs` and `vector_export.rs` now share
  `paint::preview_png_256` instead of two copies, and vector export shares
  `fmt_fixed` and `layer_file_name`. Audit follow-ups: fixed odd-sided polygon
  edge clamping (full radius margin, with an edge-placement regression test),
  moved the shape-source fingerprint into core `VectorPaint::fingerprint` so
  the schema is owned in one place, removed an orphan doc comment and folded
  the live-start error path into one helper. Focused Vector GUI/core/export
  tests and fmt/clippy/rustdoc/build plus the full serial workspace suite
  (851 tests) passed; GUI remained headless, with no visual/browser/Bevy
  checks.
- 2026-12-25 (generator `paint_mode`): `mesh.generate` now takes optional
  `paint_mode` (`pixel` or `vector`) and validates it before generating, using
  a `generator_paint_mode` helper: bad names fail, paint content locks a mode
  change with the `paint.mode` message, empty unwrapped paint keeps its UV
  layout, an Unset document adopts the requested mode in the same undo step,
  and omitted mode still works on an Unset document because no generator adds
  paint today. The helper also enforces the missing-mode failure for future
  paint-adding generators. Added a `simp-tools` unit test and a `vector_uvs`
  command test, added `paint_mode` to the `mesh.generate` schema and prose,
  regenerated `docs/ai`, and updated `VECTOR_UVS_SPEC.md`, `MAP.md`,
  `AGENTS.md` and `BACKLOG.md`. Checks: fmt check, clippy -D warnings, rustdoc
  -D warnings, native build and 853 serial workspace tests passed. GUI was not
  changed or viewed; browser/Bevy checks were not run.
- 2026-12-25 (live Vector GUI check): Ran the desktop app under isolated Xvfb
  (1280x800, `WGPU_BACKEND=gl`, display `:98`, not the user desktop) and drove
  real pointer clicks, drags and keys. Verified first-open chooser pixels and
  Cancel (Escape and backdrop keep mode Unset and stay in Model), Vector choice,
  Auto unwrap, Shape click, Brush model and UV Editor live drags, Gradient
  linear live drag, Select live move, Pick, Erase, undo, Escape cancel restore
  of the live shape and GPU textures, and Base/Roughness channel and layer
  switches. Found and fixed two visual issues: the yellow UV selection outline
  stayed at the old position during live Select moves, and it stayed visible
  after switching to another layer. `vector_selected_bounds` now reads the
  live preview paint and checks active channel and layer; layer changes clear
  `vector_selected` (shelf combo and right-panel chips). Extended the existing
  headless Select/Erase/Pick/layer test with live outline, Escape restore,
  layer-switch clear and moved-shape bounds assertions. Re-ran the live Select
  drag and layer switch on the rebuilt binary and confirmed the outline follows
  the shape and disappears on layer 2. No GPU upload errors appeared in the app
  log. Full check chain passed (853 serial tests); scratch files removed.
  Compact/browser visual checks and RX 550/Bevy checks were not run.
- 2026-12-25 (generator paint options): Added a paint recipe for every one of
  the 77 generator kinds in `simp-core/src/mesh/generate/paint.rs`: three
  labelled colours with recommended defaults, per-kind patterns (solid,
  stripes, spots where they fit), and deterministic per-face colours from
  height, normals and 3D spots/stripes. `mesh.generate` accepts optional
  `paint_mode` and `paint` (`true`, `false` or an object with `mode`, `colors`
  and `pattern`); enabled paint requires a mode unless the document has one,
  bad names/keys/hex/patterns/conflicts/mode locks fail before generating,
  omitted colours and pattern use the recipe defaults, and paint applies only
  to the new faces. Pixel rasterizes face charts into Base layer 0; Vector
  adds one polygon per UV triangle through `Paint::paint_generator_faces`.
  Empty documents unwrap at 1024 px and paint in the same undo step; appends
  keep old paint and pack new face cells. The Generator panel now has a Paint
  colors checkbox, Pixel/Vector choice, three labelled colour pickers that
  reset to the new kind's defaults, and a pattern dropdown. Regenerated
  `docs/ai` and updated `VECTOR_UVS_SPEC.md`, `MAP.md`, `AGENTS.md` and
  `BACKLOG.md`. Added two core recipe tests, `vector_uvs` command tests for
  painting, appends, undo and bad options, and a headless egui test for the
  panel controls. Checks: fmt check, clippy -D warnings, rustdoc -D warnings,
  native build and 859 serial workspace tests passed. Isolated Xvfb live check
  confirmed the Panel rows and Pixel and Vector painted plants on the model
  with no app log errors. Compact/browser checks and RX 550/Bevy checks were
  not run.

- 2026-12-25 (Portable SIMP plugin port and trim): Brought the portable SIMP
  agent plugin into this newer SIMP tree without overwriting the generator
  paint, vector UV or export loss work: added `plugins/simp/` (root Agent
  Plugins 1.0 `plugin.json` + `mcp.json`, skill and bundled `references/`
  synced from this tree's `docs/ai/`, Claude Code `.claude-plugin/plugin.json`
  + `.mcp.json`, README), root marketplace manifests for Claude Code and Codex,
  `packaging/sync-plugin.sh` and
  `crates/simp-tools/tests/plugin_package.rs`. Cut the per-plugin
  `.cursor-plugin/plugin.json` and `.codex-plugin/plugin.json` copies because
  current Cursor, Grok Build and Codex read the portable root manifest
  directly, and cut `.cursor-plugin/marketplace.json` (the multi-plugin catalog
  resolves `.cursor-plugin/plugin.json`, not the portable root). Made all ten
  recipe Run-it blocks use `simp` on PATH beside each
  JSON script and removed the repeated MCP/plugin note; simplified
  `push_manual_bullet`, derived the manual plugin bullet from `PLUGIN_NOTE`,
  and marked the plugin `supported` in docs, skill, PLAN, BACKLOG, AGENTS and
  MAP. Checks: fmt, `cargo test -p simp-tools --offline` (92 unit + 4
  export_loss + 3 plugin + 10 vector_uvs), `cargo test -p simp-mcp --offline`
  (6), clippy on both crates, and `sync-plugin.sh --check`; no live
  Claude/Codex/Cursor client was available.

- 2026-12-25 (Generator paint controls fit): With Paint colors on, the extra
  rows pushed the pattern row and Generate below the visible panel at
  720x480 and below the 390x844 compact sheet. Put Auto random seed and Paint
  colors on one wrapped row, put the three labelled colour wells in one row of
  equal columns with each small label above a full-column swatch (so long
  labels stay in their column and the click/hover box matches the painted
  well), and used 2 px row spacing inside the Generator section.
  `compact_right_sheet_height` starts the single `panel_sheet` taller while
  Paint colors is on in every mode (43% height, clamped 220..380 px); toggling
  Paint colors clears the remembered `panel_sheet` and `paint_uv_sheet`
  `PanelState` sizes so the new defaults apply. In Paint mode the UV Editor
  sheet starts shorter (17% height) so the viewport and UV Editor header stay
  visible. At 720x480 Generate sits 10 px above the panel bottom; at 390x844
  the tall sheet leaves a margin below Generate with a 203 px Model-mode
  viewport; in compact Paint mode the viewport is about 85 px and the UV
  Editor header is visible. Extended
  `generator_paint_controls_fit_at_720_and_compact_sheet` to check every paint
  control and the note stay inside the visible panel or sheet with no overlaps
  at both sizes, toggling Paint colors off and on in Model and Paint modes,
  the 390x844 viewport and UV Editor header, and all 77 kinds' colour labels
  and full-width wells at both sizes; added a test-only
  `choose_kind_for_test` helper. Isolated Xvfb screenshots at 720x480,
  390x844 and 390x844 Paint mode with Paint colors on confirmed all controls
  and Generate are visible with no clipping or scrollbar, and the UV Editor
  and viewport remain visible in Paint mode; background app and Xvfb were
  stopped and scratch files removed. Checks: fmt, clippy -D warnings, rustdoc
  -D warnings, native build and 863 serial workspace tests passed. Full
  compact/browser Vector visual checks and RX 550/Bevy checks were not run.

  Second review pass: simplified README install steps (Codex copies
  `.agents/plugins/marketplace.json` and checks the plugin list), temporarily
  changed recipe 07's quick check to `simp check /tmp/mushroom.simp --json`
  because the default `--card` gate then failed on that mushroom (fixed in the
  card gate fix entry below), made the manual MCP and CLI bullets derive from
  `MCP_NOTE` and
  `CLI_NOTE`, kept inline code spans unbroken while wrapping, cleared stale
  card "pending" text in PLAN, and added assertions for recipe 07 and manual
  wrapping. Re-ran fmt, simp-tools and simp-mcp tests, clippy and sync checks
  in both trees.
- 2026-12-25 (Card gate fix): Fixed `simp check --card` on the recipe 07
  mushroom. The card shaders now project relative to the card center, use the
  nearest baked depth in the seen check, and fall back to a fixed-point search
  across view cells near the true direction when the first 3-cell search
  misses a silhouette pixel. The default 8×4 card gate passes with 16 angles
  (worst mean 2.26/255, worst high-diff fraction 1.24%). Restored
  `simp check /tmp/mushroom.simp --card --json` in recipe 07 in both trees,
  updated docs assertions and added translated-cube and mushroom regression
  tests. Audit follow-up: `worst_high_fraction` now reports the true maximum
  over angles, a test checks WGSL/WESL search-block parity, and the off-origin
  render test shares the existing cube test loop and device.
- 2026-12-26 (Card shader helper): Moved the duplicated fixed-point search in
  both `impostor.wgsl` and `impostor.wesl` into `cell_fixed_point`. The 3-cell
  search passes `min_dot = 0.0`; the fallback grid passes `FALLBACK_MIN_DOT`
  (0.70). Card checks still pass with the same metrics: mushroom worst mean
  2.263, worst high 1.237%; cube 1.470, 0.726%. Parity test now compares the
  helper block too.
- 2026-12-26 (Bevy WESL validation): Added a headless `--check <out.png>
  [azimuth_deg] [elevation_deg]` view mode to the exported `bevy_impostor`
  example. It renders one 256×256 orthographic view through `impostor.wesl` on
  a black clear and exits non-zero if the shader asset fails to load or the
  capture is blank. Added
  `tools/bevy_impostor_check/` (standalone `[workspace]` crate with
  `Cargo.toml`, `src/main.rs`, `src/args.rs`, `src/check.rs`, `run.sh`,
  `README.md`, `Cargo.lock`): it exports the recipe 07 4×2 mushroom card with
  `io.export_impostor`, verifies the folder and both `impostor.wesl` copies,
  builds the exported example, runs its `--check` mode at all 16 card check
  directions, and compares each 256×256 Bevy/WESL render with the shipped
  WGSL card at the card gate; `--card` and `--png` options keep or reuse
  data; `--card` builds a temporary example copy so the export stays untouched
  and failed directions print the Bevy output. Updated `docs/ai/CHECKS.md`,
  plugin refs, the card README and
  `.gitignore`. Verified target on RX 550 Vulkan (Bevy 0.20.1): 16/16 views
  pass, 15 match WGSL exactly, 315°/22.5° worst at mean 1.647/255 and 0.824%
  high; exported example rustfmt/build checks pass; tool fmt/clippy pass. Both
  trees: fmt, core card tests 6, simp-tools, simp-render 17/16, simp-mcp 6,
  clippy -D warnings, plugin sync check, and CLI card checks pass (mushroom
  2.263/1.237%, cube 1.470/0.726%). Headless Bevy compiled and rendered the
  WESL shader; no windowed run or external Bevy CI was used.
- 2026-12-25 (Smooth generator stripes and spots): Solid generator paint keeps
  flat face-region colours. Stripe and spot patterns keep the same colour
  keys, labels, defaults and pattern choices, but now evaluate one 3D
  `PatternFrame` in the generated shape's own coordinates, so shapes continue
  across face edges and do not shift when a shape is appended beside an
  existing model. Stripes are clipped diagonal bands; spots are a
  non-overlapping 3×3×3 grid of round balls (radius 0.34 of a cell, centres
  0.36..0.64 inside each cell). Pixel mode samples the frame per texel with
  2×2 subpixel antialiasing. Vector mode keeps the opaque base polygons and
  adds clipped stripe-band polygons and 32-sided spot polygons over primary
  faces, skipping primary-coloured overlays; spot discs use the plane-cut
  radius so Vector and Pixel spots match. `Paint::paint_generator_faces` takes
  the generated mesh, face start, kind, colours and pattern; `mesh.generate`
  passes the unplaced generated mesh in both replace and append paths.
  Added `paint::generator` tests for smooth multi-colour faces, blended
  antialiased edges, Vector shape counts/outlines, Pixel/Vector pure-colour
  parity, shared-edge pattern continuity in both modes, solid flat faces, and
  all 77 kinds at high poly for every offered pattern within the Vector shape
  limits; fixed a self-intersection rejection in generated spot polygons by
  welding and removing near-collinear points. Added a `vector_uvs` append test
  that checks old Vector shapes and old Pixel texels stay unchanged and that
  appended Pixel spot samples match a standalone generation. Updated generated
  docs and `MAP.md`/`AGENTS.md`/`VECTOR_UVS_SPEC.md`. Isolated headless
  `simp shot` renders of mushroom stripes and spots in Pixel and Vector matched
  and showed smooth bands and round spots across faces. Checks: fmt, clippy
  -D warnings, rustdoc -D warnings, native build and 870 serial workspace tests
  passed. Full compact/browser Vector visual checks and RX 550/Bevy checks were
  not run.
- 2026-12-26 (Generator paint review): Moved the private pattern frame and
  stripe/spot geometry constants into `paint/generator.rs`, leaving
  `mesh/generate/paint.rs` as recipes plus the private `face_base` rule.
  Removed unused public `face_colors` and `has_paint_recipe` helpers. Unified
  face triangulation into `face_triangles` (Vector base polygons, overlays and
  Pixel rasterization), folded stripe and round-spot clipping into
  `clip_tracked`, split Vector and Pixel painting into small helpers, and
  shared one Pixel write path with a single coverage check. `PatternFrame` owns
  the pattern for both sampling and Vector overlay selection; their Solid arm
  is gone. Spot UV mapping now uses projected-triangle barycentrics directly.
  Moved invalid-colour/pattern and face-range checks into a `paint::generator`
  test and made the recipe test reject fallback recipes. Same colours, keys,
  labels, defaults and pattern choices; smooth pattern, parity, shared-edge,
  append and all-kind Vector tests still pass. Checks: fmt, clippy -D warnings,
  rustdoc -D warnings, native build and 870 serial workspace tests passed.
- 2026-12-26 (Live generator check and Vector seam fix): Ran a live desktop
  Xvfb (1280x800, GL) check of generator stripes and spots in Pixel and Vector
  modes, shape append, UV Editor previews and Vector tools. Vector stripes
  showed dotted seams along shared face/triangle edges and UV chart edges.
  Fixed in core Vector compositing: layers whose shapes are all opacity 0 or
  opaque solid fill now resolve the topmost shape per 4×4 subsample (adjacent
  shapes share coverage, so no alpha hole), and shape coverage is normalised
  to 4×4 UV-chart sample masks so samples outside the chart are ignored and
  fully covered chart-edge texels keep alpha 1 instead of blending with the
  channel default. Translucent/gradient layers keep the sequential `over_pixel`
  path. UV coverage and chart sample masks share one `rasterize_uv_coverage`
  traversal so faces are triangulated once per composite/preview/bake. Added
  `paint::tests::adjacent_opaque_vector_shapes_share_coverage_without_seams`,
  `paint::tests::vector_chart_edge_texels_keep_full_colour_and_alpha`
  (off-center chart rectangle, opaque and translucent layers, composite and
  preview) and `paint::generator::tests::vector_patterns_keep_solid_colour_across_face_edges`
  (every covered solid Vector texel across face and chart edges must equal its
  topmost shape colour; blended texels such as spot polygon edges are still
  allowed, and a chart sample with no Vector shape fails). Live recheck:
  Vector stripes and appended spots render without seams; Pixel spots,
  appended Pixel stripes, UV Editor previews and a Vector brush commit stayed
  correct; Vector live previews were verified in the earlier 2026-12-25 check.
  Checks: fmt, clippy -D warnings, rustdoc -D warnings, native build and 873
  serial workspace tests passed. Compact, browser and RX 550/Bevy checks were
  not repeated.

- 2026-12-26 (Plugin handoff verification and AppImage rebuild): Checked the
  returned Agent Plugins 1.0 package against the 1.0.0 schemas, Agent Skills
  rules, and current Claude Code, Codex, Cursor and Grok Build plugin docs;
  `plugin_package` (3), `simp-mcp` (6) and `sync-plugin.sh --check` passed. No
  live Claude, Codex, Cursor or Grok client was installed. The checked-in
  2026-12-22 AppImage was stale: its MCP session worked but reported 74 commands
  and plugin `pending completion`, while the source and plugin have 83 commands
  and plugin `supported`. Rebuilt with `./packaging/build-appimage.sh`: now
  8,854,008 bytes, sha256 `d0d32c2243c5f6a9c32289d6d48d2ff3b5e502c8c5eff775dc0da13adf94eb1f`.
  Verified checksum, `--version` `simp 0.1.0`, direct FUSE and
  `APPIMAGE_EXTRACT_AND_RUN=1` MCP sessions through a `simp` symlink to the
  AppImage with the plugin's `mcp.json`/`.mcp.json` command: initialize, ping,
  5 tools, list_commands (83, plugin `supported`, identical to the debug
  build), get_command_schema, run_commands (cube + new `marker.set`),
  check_document (12 tris), undo and error paths, with only JSON-RPC replies on
  stdout and empty stderr. Clean-env CLI `run`/`check` and isolated Xvfb
  `--open --frames 5 --ui-shot` (1280×800 PNG) passed. Fixed
  `plugins/simp/README.md`: it advised an absolute `command` when `simp` is
  not on `PATH`, which Agent Plugins 1.0 §7.2.1 rejects; it now says to put
  `simp` on `PATH` and keep the bare `simp` command. Added an MCP section to
  `packaging/README.md` (copied to `dist/README.md`) and MCP session checks to
  `packaging/check-ubuntu2204.sh`; that script passed on the Ubuntu 22.04.5
  rootfs (glibc 2.35, libstdc++ 6.0.30, Xvfb 21.1.4, Mesa 23.2.1 lavapipe),
  updating `target/ubuntu2204-check.png`. Full workspace check chain passed.

- 2026-12-26 (Live Claude Code plugin check): Installed Claude Code 2.1.358 in
  `/tmp` with bun and an isolated HOME/CLAUDE_CONFIG_DIR, used a local mock
  Anthropic endpoint and an AppImage symlink named `simp` on PATH, and loaded
  `plugins/simp`. Three install paths passed: `--plugin-dir`, a copied
  `project/.claude/skills/simp` folder, and `claude plugin marketplace add
  <SIMP>` + `claude plugin install simp@simp`. `/simp:simp` loaded the skill
  text; the five deferred MCP tools appeared (`mcp__plugin_simp_simp__*`);
  ToolSearch loaded their schemas; live calls to `list_commands` (83 commands,
  plugin supported), `run_commands` (cube + `marker.set`), `check_document`
  (cube, 12 tris) and `get_command_schema` (`marker.set`) passed. The README
  symlink install (`.claude/skills/simp -> plugins/simp`) loaded the skill but
  Claude Code 2.1.358 rejected `.mcp.json` with a path-traversal error because
  the link resolves outside the project, so MCP tools did not appear. Fixed
  `plugins/simp/README.md` to recommend copying the folder, warn against the
  symlink, and list `--plugin-dir` and marketplace installs; copied the updated
  README to the Scrub project at
  `Scrub Test/simp/plugins/simp/README.md`. Temporary client files were removed.
  Codex, Cursor or Grok Build live client was tested. Renamed the layout test
  to `copied_project_layout_resolves_manifests_skill_and_references`; it now
  copies the plugin folder as the README recommends instead of symlinking it.
  `plugin_package` (3), `simp-mcp` (6) and `sync-plugin.sh --check` passed.

- 2026-12-26 (Scrub plugin reference port): Compared the Scrub project's
  74-command SIMP plugin copy with this 83-command plugin and ported only the
  changes that fit Scrub: the skill now says Base uses `color` and the other
  paint channels use scalar `value`, and the `paint.stroke`/`paint.fill`
  schemas describe which channels use `color` and `value` (adapted to base,
  roughness, metalness and height). Updated Scrub's `skills/simp/SKILL.md` and
  `crates/simp-tools/src/docs.rs`, regenerated its `docs/ai/TOOLS.json` and
  `MANUAL.md` with Scrub's debug `simp docs`, and synced its `plugins/simp/`;
  its plugin README already matched this tree. Left out feature-specific
  material (vector paint, occlusion/emissive channels, export loss preflight,
  six extra commands and recipe 07 loss text) and did not touch Scrub's tests
  or sync checks. Scrub checks passed: fmt, clippy on simp-tools
  `-D warnings`, `cargo test -p simp-tools --offline` (92 unit + 3 plugin
  tests) and `sync-plugin.sh --check`; this tree's plugin sync check still
  passes. Also adapted Scrub's hand-owned `docs/ai/CHECKS.md`, which had
  pre-existing 83-command-only text (6 channels/occlusion/emissive, export loss
  preflight, `confirm_loss`/`bake_resolution`, `simp cmd --json` reports), to
  Scrub's 4-channel, no-preflight behavior and resynced the plugin; Scrub's
  `cargo test -p simp-tools` (92 unit + 3 plugin) and sync check still pass.
- 2026-12-26 (Skill command count guard): Fixed the Scrub copy's skill header
  from 74 to 77 commands (this tree has 83) and added a `plugin_package` check
  in both trees that the skill's registry command count matches
  `docs/ai/TOOLS.json`. Both trees' `plugin_package` tests and plugin sync
  checks pass.
- 2026-12-26 (Snail ferry asset + plugin gap fixes): Modelled Scrub's next
  asset, the rocket sea-snail ferry, through the installed 77-command plugin's
  MCP server in `Scrub Test` and delivered `shots/snail_ferry.{simp,json,png,_check.json}`
  here (1038 faces, 1642 tris, 1.84 × 1.90 × 2.76 m, check clean). Fixed the
  gaps hit: MCP save/no-open note in `PLUGIN_NOTE` and the skill;
  push_pull/coplanar and transform pivot/uniform scale under mesh edit
  semantics; chart/fill/stroke semantics and `doc.json` UV data under paint
  semantics; generator placement rule and `spiral_shell` facts under
  procedural generators. Regenerated `docs/ai`, synced `plugins/simp/`, and
  ported the same edits to `Scrub Test/simp` (docs, skill, plugin, installed
  `.claude/skills/simp` copy). Docs (10) and `plugin_package` (3) tests plus
  `sync-plugin.sh --check` pass in both trees; the 77-command plugin re-runs the
  recipe to identical doc, textures and render (this tree's 83-command CLI
  gives identical textures and preview; its doc gains occlusion/emissive
  channels). Audit fix: `io.load` `{path}` through `run_commands` loads an
  existing file (the first note wrongly said CLI only), the `push_pull` note
  says the new walls lie coplanar with the neighbouring sides, and
  `spiral_shell` size reads 0.5–0.6 m across, 0.29 m thick. Scrub's
  77-command build lacks the 83-command-only features (occlusion/emissive
  channels, vector paint, export loss preflight).
- 2026-12-26 (Rocket snail rebuild): The first ferry attempt was rejected
  (concentric rings instead of a planispiral shell, flat platform). Rebuilt
  from the description only: no platform, upright flat spiral shell with a
  centre boss, slug body of overlapping icospheres, eye stalks, two side
  rockets with nose cones, bells and emissive flames. Delivered
  `shots/rocket_snail.{simp,json,png,sheet.png,_check.json}` (1220 faces,
  1654 tris, 1.96 × 1.64 × 2.62 m, 1024 px paint, check clean) and removed
  `shots/snail_ferry.*`. A 1920×800 labeled sheet (front, back, side, top,
  bottom, 3/4) went into the Freebuff doc artifact. Note: `simp run --doc`
  loads an existing output file before running.
- 2026-12-26 (Rocket snail shell enlarged): After feedback that the shell was
  too small for the wide body, scaled `spiral_shell` seed 2 from 2.2 to 3.15
  (diameter 1.27 to 1.82 m, thickness 0.63 to 0.90 m) and raised it (coil
  centre y 1.42 to 1.72, z -0.28 to -0.35), boss sphere 0.24 to 0.32. Repainted
  from the new unwrap (52,786 dabs), check clean (1220 faces, 1654 tris,
  1.96 × 2.17 × 2.62 m); updated `shots/rocket_snail.*` and the doc artifact.
- 2026-12-26 (Rocket snail shell symmetry): User saw the shell sticking out on
  one side (the `spiral_shell` generator adds a 0.18 rise along the coil axis,
  so the upright shell leans). Fixed by mirroring the placed shell across X=0
  with `mesh.mirror` `weld: false`, which duplicates the selection (284 shell
  faces; bounds x ±0.452, equal on both sides with the centre inset). Repainted
  (61,606 dabs; 1362 faces, 1800 tris, 1.96 × 2.17 × 2.62 m, check clean).
  Changed the doc artifact to six separate 900×900 cropped view images (front,
  back, side, top, bottom, 3/4) because the app cannot zoom; updated
  `shots/rocket_snail.*`, removed the sheet PNG, updated MAP.md.
- 2026-12-26 (Clean shell, no hole): Replaced the doubled `spiral_shell` with
  a single swept planispiral tube built from commands (cylinder caps extruded
  30 steps around a spiral, true-tangent rings, quadsphere knob closing the
  centre), so the shell has no overlapping ribbon and no through-hole; the
  primitive sub-face selects now use face indices instead of normal axes.
  Rebuilt, repainted (64,807 dabs; 1576 faces, 2528 tris, 1.96 × 2.17 × 2.62 m,
  check clean), refreshed `shots/rocket_snail.*` and the six separate view
  images in the doc artifact, updated MAP.md.

- 2026-12-26 (Rocket snail v2: sculpt + face group + vector layer): User asked for a
  second model that is not round at the foot and that shows the vector layer at work,
  side by side with v1. New recipe: 9 body icospheres, `select.faces by index` selects
  the 234 belly faces (centre y < 0.70), 8 `sculpt.stroke` passes on that group
  (flatten ×4 r 0.42 s 0.85, smooth ×3 s 0.6, flatten ×1 s 0.5; 128 dabs) give a flat
  sole, then shell tube, boss and rest parts as in v1. `paint.unwrap mode:"vector"` at
  1024; 4388 shapes in 6 layers: base (Body 919: face polygons cut at the belly plane
  y 0.70 + 17 coral UV ellipses; Shell 1291: cream faces + 12-wedge sunburst stripes
  cut about the coil centre; Rocket parts 432: silver bodies + teal band z 0.34–0.44,
  coral noses, dark bells, 4 flat flame colour bands, eye shine ellipses), roughness
  1576, metalness 136, emissive 34. Clip polygons in UV space (a wrong 3D affine map
  for clip points caused 1–2 texel background cracks; fixed with UV-space
  Sutherland-Hodgman carrying linear field values) and keep polygon area above
  1e-7 UV² (the engine rejects <= 1e-9 and f32 rounding is noisy near that). Result:
  `shots/rocket_snail_v2.*` (vector, 1024 px, 1576 faces, 2528 tris, 1.96 × 2.05 ×
  2.62 m, check clean), six 900×900 views, 512 px atlas bake, and old|new
  side-by-side composites `shots/rocket_snail_compare_*.png` (+ `.jpg` copies of iso and zoom
  for the doc: those PNGs exceed the 768 KB attach limit); v1 files untouched.
  New doc artifact "Rocket snail side-by-side" holds the comparisons.
- 2026-12-27: Rocket snail v3 mesh wrap (feedback: spots cut at sphere seams). Added
  `shots/rocket_snail_v3_build.py`, which builds `shots/rocket_snail_v3.simp` from
  `shots/rocket_snail_v2.simp`: the nine body spheres are smooth-unioned (K 0.12),
  soft-cut at the sole plane y = 0.43 (K 0.06) and sampled as one closed body mesh
  (24 segments × 32 rings + 2 poles, 770 verts, 1536 tris) mapped to one chart
  [0.012,0.012]..[0.612,0.523] in the 1024 px atlas (U around the body from the
  belly-centre seam, V tail pole to head pole); v2's 112 non-body charts are repacked
  around it at scale 1.00 with the old vector shapes transformed per owning face.
  Base body paint = one teal chart rectangle + 2 analytic pale belly bands (y = 0.70
  cut, 400-sample root find) + tail cap pieces + 18 whole 32-gon coral spots mapped
  on the body surface; 2781 shapes in total (base 31/1291/432, roughness 857,
  metalness 136, emissive 34). `simp check` clean (2392 faces, 3344 tris, 1706 verts,
  0 boundary/non-manifold/non-planar, 0 paint UV problems, 1.96 × 2.05 × 2.62 m); six
  900×900 views, old|v3 and v2|v3 comparisons and the 512 px atlas were viewed; v1 and
  v2 files stay untouched. Doc "Rocket snail side-by-side" updated to revision 5
  (new images added; `doc_render` could not draw, so its layout was not viewed).
- 2026-12-27: Rocket snail v4 foot frill. Added `shots/rocket_snail_v4_build.py`
  (reads `shots/rocket_snail_v3.simp`, reuses v3 builder helpers) which appends one
  closed thin frill shell around the foot: root ring on the body slice at y = 0.60 m
  inset 0.028 m, 168 segments × 7 rows, outer skin + inner skin + hem rim + hidden
  root rim, 2,688 verts / 5,376 tris, 24 scallops, reach 0.08–0.17 m, hem y =
  0.45–0.53 m (lowest vertex 0.451 m, above the y = 0.43 sole), 1.8 cm thick;
  0.09 m clear of the rockets. The builder asserts 0 self-intersections with a
  triangle-triangle test (the first 2.2 cm hem had 28 crossing pairs at the widest
  lobes; set FR_THICK = 0.018 after the audit and re-rendered). Own UV chart 0.59 × 0.021 at
  [0.311,0.872]..[0.901,0.893]; base rect `#c3e9df` (Body layer 31 → 32 shapes) and
  a roughness 0.55 rect (857 → 858). `simp check` clean: 7,768 faces, 8,720 tris,
  4,394 verts, 0 boundary/non-manifold/non-planar/zero-area, 0 paint UV problems,
  2,783 shapes, bounds unchanged 1.96 × 2.05 × 2.62 m. Rendered all six views and
  viewed them with zooms; frill tuned twice (first version read spiky; now soft round
  lobes, 24 scallops, pale mint). Generated v1|v4 comparisons, v3|v4 frill
  before/after sheet (iso, side, bottom rows) and front close-up; doc "Rocket snail
  side-by-side" updated to revision 7 (thumbnails refreshed after the hem fix) and
  rendered; v1–v3 untouched.
- 2026-12-27 (Skill updated with snail lessons): Added an "Advanced patterns"
  section to `skills/simp/SKILL.md` with the general knowledge from the rocket-snail
  v1–v4 builds: script-built Vector `.simp` packages (ZIP layout, doc/vector fields,
  batch shape commands, rebuild caveat), wrap charts for one continuous texture
  (SDF smooth union, cylindrical chart, surface-metric spots, bisection belly cut,
  pole caps per face, chart repacking), Vector shape limits and clipping
  (4×4 subsamples, 3–64 points, 1e-7 UV² area floor, 4096/16384 caps, Sutherland–Hodgman
  in UV space), closed thin shells (rims, SDF root ring, thickness vs curvature,
  triangle–triangle self-intersection test, ruffle wave, clearance), extra
  verification (self-intersection and clearance tests; boundary edges and n-gons
  are counts while non-manifold and flipped edges fail the check) and version
  comparison (prefix check, view pairs, crops, sheets). Also added procedure/style
  notes: Pixel vs Vector paint entry (`paint.unwrap` `mode: "vector"`/`paint.mode`,
  Pixel-only fill/stroke/mirror, `paint.shape.*`; v1 used 64,807 pixel dabs, v2
  4,388 shapes), Vector package loader contract, belly flatten with `sculpt.stroke`,
  `spiral_shell` lean and whole-mesh `mesh.mirror`, generator rebuild rule,
  `select.faces` by index vs normal, `simp run --doc` loads an existing output,
  `ok: true` is not proof of a closed shell; two new "Do not" bullets. One
  freebuff-auditor review; fixed its findings: non-manifold edges do fail the
  check, `mesh.mirror` mirrors the whole mesh, body length is 2.36 m, 1e-7 UV² is
  about 0.1 texel², added the Vector entry path, package loader contract,
  pixel-vs-Vector and generator-rebuild notes, and removed repeated caveats.
  Synced `plugins/simp/` with `./packaging/sync-plugin.sh`; `--check` and
  `cargo test -p simp-tools --test plugin_package --offline` (3 tests) pass; MAP.md
  skill row updated.
- 2026-12-27 (CHECKS.md verification gaps): Added the closed-shell and
  self-intersection gaps to `docs/ai/CHECKS.md`: the section 1 paragraph now
  says boundary edges and n-gons are counts while non-manifold/flipped edges
  fail and `ok: true` does not prove a closed shell; a new bullet at the end of
  the threshold list says `simp check` does not test self-intersection,
  interpenetration or clearance, and thin closed shells need a script
  triangle–triangle and clearance test; the sign-off checklist now asks for
  `boundary_edges` 0 and `non_manifold_edges` 0 on closed static meshes plus
  passing script checks. One freebuff-auditor review found no factual errors;
  trimmed duplicated table notes, joined the bullet to the tight threshold list
  and changed "zero failing fields" to "no failing field". Synced `plugins/simp/`
  with `./packaging/sync-plugin.sh`; `--check` and `cargo test -p simp-tools --test
  plugin_package --offline` (3 tests) pass; MAP.md CHECKS.md row updated.
- 2026-12-27 (Leafwing pincer serpent: new asset using the advanced patterns):
  Built "leafwing pincer serpent" from the user's one-sentence description and
  reference sketch (two claws, two leaf-wings on the body, two on the head, one
  giant eyeball, a beak, a snake-like body, a tail pincer). Seed
  `shots/leafwing_serpent_seed.json` (cube + `paint.unwrap mode vector 1024`)
  → `shots/leafwing_serpent_seed.simp`; builder `shots/leafwing_serpent_build.py`
  reads the seed and writes `shots/leafwing_serpent.simp` (ZIP doc/meta/vector +
  256 px atlas preview) plus a 512 px atlas map. 24 closed triangle parts, 3,878
  verts, 7,668 tris, 1.73 × 3.04 × 4.55 m, grounded (min y 0): 44×14 snake body
  on one wrap chart with a per-station ventral guide frame (teal, cream belly
  strip, 16 plate lines, flank/dorsal spots, 4 chest rings), head, swept-back
  crest, giant eye on a radial chart (gaze 19° to −X so the left view shows the
  iris) with eyelid torus, 4 lens leaf wings with vein/scallop paint and scale
  rings on the body pair, hooked upper beak + scooped lower beak with teeth, lips
  and mouth paint, tongue, 2 bent arms with 2-finger pincers, tail pincer, and a
  10-lobe closed spiky ruff (two skins + rims, 1.3 cm thick) hugging the neck.
  Vector paint 1024 px, 18 layers, 6 channels, 348 shapes (base 324, roughness
  24). Builder asserts topology, 0 self-intersections per part, clearances
  (ruff–wings ≥ 0.047, beak–eye 0.049, tongue–beak 0.078, finger tip gaps 0.21 /
  0.293), grounding, packing 61.5% used, shape limits. `simp check --json`: ok
  true, 0 boundary/non-manifold/flipped/non-planar/inside-out/zero-area/loose,
  0 paint UV problems. Four render iterations (eye socket + iris size, hawk-hook
  beak + teeth, ruff lobes/spike phase for wing clearance, pincer curl, gaze
  tilt, crest); all six views viewed, 3×2 labeled contact sheet
  `shots/leafwing_serpent_sheet.png`. 7,668 tris is above the 4,000 character
  guideline and below the 8,000 high cap; reported as a deviation. Rule gaps
  found while using the updated skill: (1) the 4,000-tri character budget
  conflicts with the advanced-patterns reference build (8,720 tris) and the
  8,000 `high` ceiling, and the 4–12 part guideline with a 24-island creature;
  (2) the seed-package recipe does not say `paint.uv.corner_verts` is a per-corner
  vertex list that must change when the seed's quad faces become triangles;
  (3) the wrap-chart rules assume a straight cylinder and do not say how to keep
  the seam ventral on a curved, twisting path (explicit guide vectors per
  station); (4) `left`/`right` shot views are not defined (camera side vs
  creature side; `--view left` looks from −X); (5) the thin-shell root-ring rule
  (SDF slice, 0.03 m inset) is stricter than needed for a collar whose root rim
  is hidden inside the neck; (6) clearance guidance gives no rule for parts that
  must be embedded or nearly touch (wing roots, eyelid on eye, finger roots in
  palm) — finger pairs were checked by tip gap; (7) the triangle–triangle and
  vertex–triangle test helpers are described but not shipped; (8) the Deliver
  list says "script JSON", but a script-built package delivers a builder `.py`
  and seed files, and the package `preview.png` content (atlas map vs model
  thumbnail) is not specified; (9) the Vector shape JSON fields (`center`,
  `radii`, `half_size`, `rotation` in radians, `fill`, `opacity`) are not listed
  in the skill or the `paint.shape.add` schema (shape items are a generic
  object), so a script-writer must read a saved `vector.json` or the engine
  source; whether script-written faces should be quads or triangles is not
  stated (the seed has quad faces; `simp check` accepts quads and counts only
  faces with more than 4 corners as n-gons; the builder triangulates for planar
  faces and its own edge-pair topology check). One freebuff-auditor review found
  the package write happened before the clearance assert (now all asserts run
  before any file write), the `beak_upper`/`eye` minimum is 0.02 (was 0.0), and
  the quads/n-gons clause above was wrong (fixed); dead scaffolding
  (`ellipsoid_aspect`, unused `attr_check` parameter, unused claw frame return)
  was removed. Rebuilt after the fixes: identical mesh and paint, `simp check`
  clean, renders unchanged.
- 2026-12-27 (Leafwing pincer serpent revision 2: side view matched to the sketch):
  User feedback: claws too small, beak too thin, belly plating looped to the wrong
  side at the tail, the eyelid must be a real eyelid (not a torus) so the sides
  show more eyeball, body leaf-wings too small, eye missing veins, the head should
  be mostly giant eye + socket, and the side view must match the sketch. Reworked
  `shots/leafwing_serpent_build.py` (seed unchanged; 27 parts, 3,842 verts, 7,580
  tris, 1.25 × 2.95 × 5.08 m, 648 shapes (base 621, roughness 27), atlas 61.8%). Body: 38×12 stations,
  two-segment guide vectors make the belly seam run around the OUTER side of the
  loop (top-back of the tail bend, back down the left side, down at the bottom,
  front at chest/throat), 19 plates.
  Head: slim socket ellipsoid (0, 1.86, 1.00) radii (0.24, 0.48, 0.31); closed
  thick hooded eyelid shell (cap 58° around up-back U, rim 0.53 m, pole 0.72 m,
  rolled lip, 9 cm rim thickness, inner skin 0.022 m clear of the eye); eye
  R 0.415 at (0, 1.85, 1.45), gaze 9° to −X, iris half-angle 34° (chart radius
  IRIS_R = 0.497 (0.60/π)^0.85), 15 branching tapered red veins on the sclera
  (deterministic LCG); crest removed. Beak: asymmetric swept upper mandible (10
  stations, rx 0.25, ry_top to 0.275, ry_bot 0.10–0.14, hooked tip y 0.79 at
  z 2.76; tube_from_stations now accepts (rx, ry_top, ry_bot)); closed thin
  bowl lower mandible (23 × 8, outer + inner skins, toothed rim, end caps, 0.755 m
  deep, 11 teeth per rim); mouth corner blob (teal cheeks, dark red gape front);
  tongue curling up to (1.10, 2.44).
  Wings: body pair 1.55 × 0.92 m, face-on to the side view, 59-ring scale net
  on the top face, jagged dark band on the upper margin (_W sign picks u 0/0.5);
  head pair 1.22 × 0.48 m. Claws: arms r 0.13, palm 0.30 × 0.26 × 0.36 m, two
  fingers of 0.39 m arc (0.46 m from palm centre; r0 0.072, fuller taper t^1.6)
  + thumb spur. Tail pincer: palm
  0.33 m, fingers r0 0.088, palm spike horn. Ruff at (0, 1.035, 0.335), 48 × 4,
  1.6 cm thick, 18° phase for arm clearance. `simp check --json`: ok true, all
  topology and paint UV counts 0, `dimensions` 1.25 × 2.95 × 5.08 m, `ngons` 0.
  Four render rounds against a sketch/render side-by-side sheet; all six views
  viewed, `shots/leafwing_serpent_sheet.png` rebuilt. Deviations: 7,580 tris
  above the 4,000-tri character guideline (below the 8,000 high cap); 27 parts
  above the 4–12 block-out guideline. New rule gap seen this pass: the skill
    gives no guidance for deliberately embedded interior blobs (mouth corner) or
    thin-shell bowls whose inner skin is visible, and the eye radial-chart notes
    give no iris-size example (side-view iris width must be derived by hand from
    the gaze angle and chart radius). One freebuff-auditor review confirmed the
    eight fixes and found: bowl paint lanes were mapped to the flanks instead of
    the bottom/both inner rims (fixed), the mouth blob showed as a maroon egg
    (shrunk, teal cheeks with a dark red gape front), dead palette/return/unpack
    leftovers (removed), and four doc numbers were wrong (teeth, scale rings,
    finger length, tail-guide wording; corrected). Rebuilt after the fixes:
    `simp check` clean, six views re-rendered and viewed, sheet rebuilt.

## 2026-12-27 — Leafwing pincer serpent, side-view gap closing (third pass)
User feedback: make the two head leaves read as two separate tips from the side,
make the ruff read as a solid spiky tuft instead of thin lines, and nudge the
claw mitts higher beside the beak bowl.

Changes in `shots/leafwing_serpent_build.py` (seed unchanged):
- Head leaves: the pair can no longer be a mirror pair, because a mirror pair
  projects to the same silhouette from the side. The right leaf is now a little
  more upright (dir [0.36, 0.88, -0.30]) and the left a little more swept back
  (dir [-0.32, 0.82, -0.48]); both tips now read apart in the left view and the
  pair is still leaf-like from top and front.
- Ruff: 10 thin lobes (1.6 cm, 18°) -> 9 thick lobes (3.0 cm, phase 10° so a
  lobe points forward between the claws and valleys sit at the arm azimuths),
  reach 0.05 + 0.21·spike, drop 0.04 + 0.23·spike, spike power 1.3, root moved
  to y 1.085 (neck), teal outer + dark inner skin + pale hem band (v 0.40-0.50).
  Collision rounds: y0 1.05 with phase 30° put lobes on the arm shoulders
  (0.0015 m); phase 10° with y0 1.045 hit the shoulders at 0.003 m; final root
  y 1.085, body-wing base raised to [±0.12, 1.21, 0.41], arm root lowered to
  y 0.85 -> ruff/arm 0.0266 m, ruff/body wings 0.0326 m.
- Claw arms and palms raised 0.06 m and moved 0.03-0.04 m forward: palm centre
  [±0.40, 0.57, 0.80]; the mitts now sit beside the bowl's back rim, top at
  ruff-hem level, fingers running down beside the bowl (palm-bowl 0.160 m,
  finger-bowl 0.195-0.277 m).

Audit fixes applied (one audit, not repeated): the right head leaf was swung
more upright/forward (dir [0.36, 0.90, -0.24], base [0.11, 2.01, 0.80]) so a
strip of its blade shows beside the near leaf (tip separation ~0.2 m; earlier
attempt dir [0.36, 0.90, -0.22] hit the eyelid at 0.0081 m, so the base moved
back/up; final right head wing-eyelid 0.0535 m). Ruff shell lightened to
#27877a and the pale band cut to the hem edge v 0.46-0.50 so the lobes read as
solid teal spikes.

Result: 27 parts, 3,902 verts, 7,700 tris, 649 shapes (base 622, roughness 27),
atlas 62.0%, 1,438,773 bytes; bounds 1.29 × 3.05 × 5.08 m. `simp check --json`
ok true with all error counts 0. Six views re-rendered and viewed; side-by-side
with the sketch re-checked. Rule gap seen this pass: the skill does not warn
that a symmetric pair of appendages can never show two separate tips in an
orthographic side view; a slight left/right tilt difference is the only way to
match a sketch that draws two tips.

## 2026-12-27 — GUI lag on the leafwing serpent: causes and fix
Report: obscene lag doing anything with `shots/leafwing_serpent.simp` in the GUI;
simply moving objects creates delay.

Measured with a scratch example loading the .simp into `simp_tools::Document`
(deleted after use), the real `simp` binary under `xvfb-run` (`--open copy.simp
--frames N`), and a temporary app `Window` test on a /tmp copy (deleted).

Causes found (release build, 4 cores):
- `Paint::vector_composite_at` tested every shape of a layer against every
  covered texel (622 base shapes, 650k texels): `base_rgba` 4.87 s,
  `surface_rgba` 0.55 s, `preview_rgba(Base, 1024)` 4.7 s, `preview_rgba(Base,
  256)` 0.32 s. `composite(Emissive)` 17 ms.
- `preview_png_256` (every save and autosave) called `base_rgba()` (1024 px
  composite) and downsampled: `to_bytes` 4.87 s. Real binary open of the
  serpent took 5.73 s wall vs 0.39 s for a small model.
- `autosave()` runs every `AUTOSAVE` = 5 s while dirty, on the UI thread, also
  mid-drag: a ~4.9 s freeze every 5 s of editing. (The user's session left
  `shots/leafwing_serpent.simp.autosave`, 3.25 MB; left untouched.)
- `viewport.set_paint` composites Base + 4 surface channels + Emissive = 5.4 s
  on open (`App::new` / `refresh` -> `upload_mesh`) and after any committed
  paint change; vector live previews (`upload_vector_live_preview`, 256 px) and
  the UV Editor (`sync_uv_preview`) paid 0.3-0.4 s per change.
- Drag frames: `upload_mesh` -> `to_triangles_visible` 9.4 ms, mostly
  `corner_normals_with_angle` (9.4 ms; `edge_is_sharp_with_angle` twice per
  edge = 46k `face_normal` calls plus a HashMap per vertex).

Fix:
- `crates/simp-core/src/paint/mod.rs`: per-tile (64 texels) shape index lists
  per layer (`vector_tile_shapes`) with the same per-pixel tests in paint
  order; early background return for channels without shapes; row-band scoped
  threads for the pixel fill (`fill_rgba_rows`); coverage scan split by face
  chunks on scoped threads with a per-thread OR merge (`rasterize_uv_faces`;
  wasm falls back to the sequential path); `preview_png_256` now samples
  `preview_rgba(Base, min(resolution, 256))` for Vector paint (Pixel paint
  keeps its full-resolution composite and downsample); `#[inline]` on the hot
  shape helpers; fixed a stale doc comment.
- `crates/simp-core/src/paint/vector.rs`: `#[inline]` on `contains`,
  `to_local`, `point_in_polygon`, `touches_pixel`, `fill_rgb`,
  `sample_mask_at`, `Value::rgb`, `value_at`.
- `crates/simp-app/src/paint_ui.rs`: the Pixel and Vector Pick tools read one
  texel through `Paint::texel_rgb(channel, uv)` (`vector_texel_coverage` for
  Vector paint) instead of `composite(channel)` (0.2-0.34 s per click before).
- `crates/simp-core/src/smooth/normals.rs`: one sharp flag per edge; linear
  fan-corner lookup instead of a HashMap.
- `crates/simp-app/src/main.rs`: `frame_ui` skips `autosave()` while any
  pointer button is down.

After (same measurements): `base_rgba` 0.19-0.21 s, `surface_rgba` 0.13 s,
`composite(Emissive)` 2-6 ms, `preview_rgba(Base, 256)` 26-31 ms, `to_bytes`
55-100 ms, `to_triangles_visible` 5.6 ms, `corner_normals` 4.8 ms; real binary
`--open` copy + 20 frames 1.12 s wall (was 5.73 s); app harness: open + frame
56 ms, drag frame mean 6.3 ms (was ~10 ms), autosave frame 98 ms (was ~4.9 s).
Checks: `cargo test --release -p simp-core --lib` 417 pass; paint 46 (includes
the new `texel_rgb_matches_composite_for_pixel_and_vector_paint`), io 54,
smooth 19; app autosave tests 11 pass, Pick tests 3 pass; `cargo build
--release -p simp-app` ok.

Audit follow-up: dropped the Ellipse/Rect `sin_cos` hoist in `sample_mask_at`
(it measured no gain and duplicated `contains`); added `Paint::texel_rgb` for
the Pick tools; kept Pixel-mode thumbnails byte-identical; saturating clamp in
`vector_tile_shapes`. Not done (named by the audit, larger work): caching the
coverage + sample-mask pair per (UV, resolution) across channels, and making
the live Vector shape drag (`set_paint` at 256 px + `sync_uv_preview` each
frame, ~80-110 ms) cheaper.

## 2026-12-27 — Vector shape drag and 40k-poly scene speed

Problem: after the GUI lag fix, live Vector shape drags in Paint mode still
cost ~80-110 ms/frame on `shots/leafwing_serpent.simp` (each frame cloned the
paint, composited a 256 px preview, uploaded it as a full 256 px paint and
recomposited the UV Editor preview), and a 40k-face rigged animated scene spent
40-46 ms per frame in `to_triangles_visible` (`corner_normals`).

Fix:
- `crates/simp-core/src/paint/mod.rs`: `VectorChange::{Unchanged, Region(channel,
  bounds), Complex}` and `Paint::vector_change(old)`; `Paint::
  composite_region_rgba(channel, x, y, w, h)` composites one texel rect and
  matches `composite` (expands by `PADDING_PX`, bleeds within the rect).
  `CoverageCache` caches coverage + 4x4 sample masks per resolution (shared by
  `clone()` and `vector_preview_at`, ignored by `PartialEq`); 16-texel tiles,
  precomputed shape bounds (`VectorTiles`), topmost-first opaque-solid layers
  with early exit; `bleed_padding`/`bleed_padding_region` visit only the
  uncovered frontier beside known texels; Pixel `composite`/`preview_rgba` hoist
  active layers (and `preview_rgba` skips sampling math at full side). New tests
  `vector_region_composite_matches_full_composite_and_padding` and
  `vector_change_reports_shape_region_and_complex_edits`.
- `crates/simp-core/src/paint/vector.rs`: specialised `sample_mask_at` per shape
  kind (same math as `contains`); test `sample_mask_matches_contains_on_the_4x4_grid`.
- `crates/simp-render/src/viewport.rs`: `set_paint` diffs `uploaded_paint` vs the
  new paint and either writes only the changed Vector rect into the base,
  surface or emissive texture (`Paint::vector_region_rect` + `write_rgba_region`),
  recomposites only changed channel groups, rebuilds all three when the UV
  layout or coverage mask changed, or does nothing; `paint_live` marks textures
  changed by `paint_dabs` / `update_paint_composite` (all three textures are
  touched and padding is approximated) so the next `set_paint` restores base,
  surface and emissive from the CPU composites. New tests
  `vector_shape_edits_update_paint_textures_in_place` and
  `base_only_live_dab_restores_every_texture_exactly`.
- `crates/simp-app/src/paint_ui.rs`: `upload_vector_live_preview` sends the
  full-resolution `uv_live` paint to `set_paint` unless its region rect is over
  `VECTOR_LIVE_MAX_REGION_TEXELS` (64k texels; 11 of 649 serpent shapes, worst
  160k texels) so big-shape drags skip the live viewport update until release;
  `sync_uv_preview` returns while `vector_drag` is set (UV Editor preview
  catches up on release); `update_paint_composite_live` returns for Vector
  (viewport syncs on release).
- `crates/simp-core/src/paint/mod.rs`: `point_at_uv` skips faces whose UV bounds
  do not contain the point before walking or triangulating them (~0.07 ms on
  the serpent); half-edge walks in normals and `to_triangles_visible` are
  bounded by the half-edge count.
- `crates/simp-core/src/smooth/normals.rs` + `crates/simp-core/src/mesh/mod.rs`:
  `corner_normals_by_half_edge` computes face Newell vectors once, unions face
  corners across soft edges in one half-edge union-find pass and sums areas per
  fan; `to_triangles_visible` uses the flat normals, pre-reserves buffers and
  walks face half-edges directly.

After (load average 2-5): serpent live drag frame pieces: clone 0.5-0.6 ms,
`vector_change` 0.1 ms, region composite 4-7 ms for a 128x461 rect of a large
shape (~0.5 ms for a 64x64 rect); no UV preview composite while dragging.
Pixel 1024 cube: `base_rgba` 27 -> 16 ms, `surface_rgba` 99 -> 53 ms,
`preview_rgba(Base, 1024)` 17 -> 6 ms, empty-channel composite 22 -> 8 ms.
40k-face plane (2 bones, distance weights, Vector paint 512): `refresh`
40-44 -> 12-15 ms, `to_triangles_visible` 40-46 -> 7-10 ms, animate frame
58-67 -> 38-43 ms in the headless harness (its egui UI takes ~20 ms),
`paint.shape.add` 52 -> 24 ms.

Serpent worst shape (Base id 568, bounds 504x318 = 160k texels): region
composite 11-13 ms (cold 34 ms), above the 64k live cap, so a drag frame stays
<= ~7 ms and release costs one 11-13 ms sync; `point_at_uv` 0.07 ms.

Checks: `cargo test --release -p simp-core --lib` 420 pass; normals 8, mesh 151,
bake 10; `cargo test --release -p simp-render --lib` 19 pass (includes the
region-update and base-only live-dab restore tests); `cargo test --release -p
simp-app --bin simp vector_` 11 pass and `paint` 20 pass; `cargo build
--release -p simp-app` ok; wasm32 `cargo check --release -p simp-app --target
wasm32-unknown-unknown` ok (2 pre-existing warnings); Xvfb smoke on a copy of
the serpent: 20 frames, mean 21.75 ms (46 fps), 7700 tris, wgpu Vulkan, exit 0.
`shots/leafwing_serpent.simp` (1,438,773 B) and its `.autosave` unchanged.

## 2026-12-27 — Chibi pirate Cthulhu: Model, Sculpt, Paint, Animate test

Built the asset the user asked for to test the four modes end to end:
`shots/cthulhu_build.py` (geometry, sculpt pass, Vector paint, packaging,
calls `cthulhu_anim.build_all`) and `shots/cthulhu_anim.py` (rig, FK, numpy
LBS deform, grounding, poses, visibility, markers, clips, merged timeline,
checks, renders). Outputs: `shots/cthulhu.simp` (rest), five standalone clip
docs, `shots/cthulhu-animations.simp` (359 frames, 5 clips, 26 markers),
`shots/cthulhu.png` (rest sheet), `shots/cthulhu-<clip>.{png,mp4}`, plus the
recipe files `shots/cthulhu_sculpt.json`, `shots/cthulhu_seed.{json,simp}`.

Model: 104 closed parts, 15,310 verts, 30,216 tris, 4.000 m tall, 47 bones.
Iterating on the sheets found and fixed: duplicate brow crash, tentacle
freckle bounds, prong profile nesting, wing rib u<0, rotated-ellipse chart
overflow (anisotropic charts now drop rotation), eye-vein rotation clamp,
fin collapsed base row, and an unused vertex in `make_leaf`. Paint: 2,643
Vector shapes, 6 channels x 3 layers, atlas 62% used. Sculpt: the belly push
dab at (0, 0.95, 0.63) pushed the thin buckle plate and folded 16 face pairs
once the full self-intersection check ran; moved the dab lower and softer
(585 verts moved, max 0.024 m) for 0 self-intersections.

Animation: FK keys use model-space head targets and rest-local rotation
deltas, so world-axis `wrot` for the trident and a `drop` pose entry (blend a
bone from its held transform to a fixed floor transform; children follow)
were added in `solve()` for the faint (hat and trident land on the floor
beside the body). Grounding masks the ring and dropped bones; the ring bone
key stays at its rest head. Jump trident tip is tuned to 0.013 m above the
ground from impact f40 to f60; the ring is cyan and visible f40..f59. First
sheets showed: trident cropped in idle, face hidden at laugh peaks, trident
crossing the face at the jump apex, the back showing in the swing whip, the
faint flat pose hovering on wrongly folded wings with the trident through the
body and the face not readable. Fixed with a wider `CAM0` (7.8), gentler
laugh lean with trident swung out, overhead trident hold until the apex,
smaller whip yaw (-44 deg max), and a reworked faint: wings folded up along
the body, knees up, head yawed 72 deg so the X eyes face the camera, hat
released at 0.72 s and landing upright beside the head, trident released at
0.80 s and lying on the floor in front, far camera at yaw 1.26 / pitch 0.37
/ distance 8.6.

Checks: full build without `--fast` passes (0 self-intersections), `simp
check` ok on all 7 docs (30,216 tris, 47 bones, 0 rig or paint UV problems),
MP4s verified with ffprobe (1280x800, h264, 24 fps, 48/72/84/78/72 frames),
rest sheet and all five clip sheets viewed. Xvfb smoke on a copy of the
merged doc: 44 frames in 0.89 s, mean 22.10 ms (45 fps), valid, exit 0. In
the live window at rest the hidden ring still showed in Model mode; `simp
shot` stills and frames hide it correctly, so this is an app preview detail,
not the document.

## 2026-12-27 — GUI freeze on Cthulhu teeth move, startup view, rig kept

Diagnosed from the user's leftover `shots/cthulhu-animations.simp.autosave`
(19:28:12): 234 vertices in 9 tooth parts (11-16, 17, 19, 21) moved back by
0.0747 m, selection = part 24, and no `rig`/`pose`/`animation` (the Rust
autosave writer always drops `animation_clips`, so those 14 keys are normal).
Cause of the lost animation: `Document::record_drag_with_hair` (and
`record_drag`, `edit_all`) reset the rig, pose and animation on any geometry
change.

Fixes:
- `finish_box_select` Object mode rebuilt `Selection::linked_faces` for every
  face whose centre was in the box: a 240x280 px box over the Cthulhu face
  took 4.2 s and a whole-viewport box 5.0 s on this machine (the GUI stopped
  repainting with the pointer up, right after the last autosave). It now calls
  `face_parts()` once, marks the touched parts and adds their faces: teeth box
  431 -> 39 ms, face box 4164 -> 46 ms, viewport 4990 -> 47 ms. Semantics
  stay: any touched face takes its whole piece once.
- Rig, pose and animation stay on vertex-count-preserving edits: `edit_all`
  clears them only when `rig.weights().vertex_count() != mesh.vert_count()`;
  `record_drag`/`record_drag_with_hair` no longer clear them. After a GUI
  tooth drag the merged doc keeps 47 bones and 47 paths (was 0/0) and still
  poses in Animate mode. Removed the now unused `geometry_differs`.
- `App::start_with` now calls `upload_mesh()` once after
  `reset_timeline_for_document` (when a GPU exists): the first frame used to
  show the raw preview mesh (hidden ring, X eyes, no paint) until the first
  command; the Xvfb `--frames 5 --ui-shot` start shot now matches `simp shot`
  (painted, ring and X eyes hidden).
- Animate overlay on the merged 359-key doc: `draw_bone_paths` draws only the
  selected bone's path (was every bone: 47 paths x 359 dots burying the
  model); the timeline draws one dot per distinct key time instead of one per
  bone key (16,873 -> 359 dots). Headless Animate frame 28 -> 22 ms, painted
  circles 33,890 -> 1,175; the Xvfb Animate view shows the character, the
  skeleton and the pink selected-bone path.

Docs: `rig.set_key` manual text and the rig-reset sentences in docs.rs,
MAP.md and AGENTS.md updated; `simp docs --out docs/ai` run; the plugin
MANUAL.md copy refreshed.

Checks: `cargo test --release -p simp-tools --offline` focused tests
(`whole_transform_moves_the_rig_and_a_partial_transform_keeps_it`,
`checked_in_docs_match_generated_output`) pass; `cargo test --release -p
simp-app --offline` focused tests (timeline 9, visible_path, presets_fill,
box_select, rigged_mesh) pass; `cargo fmt --check` clean; `cargo build
--release -p simp-app --offline` ok; Xvfb GUI runs on copies (start shot,
Animate shot, tooth drag then Animate) exit 0. Probe tests removed.
`shots/cthulhu-animations.simp.autosave` untouched.

Left as is: the merged 5-clip doc draws 26 timeline markers, and Animate
mode's weight overlay (root bone, weight 0) tints the model blue.

Follow-up pass after the audit of the same fix:
- `Selection::pieces_of(mesh, faces)` in simp-core expands any set of faces to
  whole pieces in one pass over `face_parts()`. Object `Grow`, `Linked`
  (`select_link`), `convert_mode` to Object and Object box select all use it.
  Before: Object Grow 16.7 s and Linked 5.3 s on the Cthulhu doc; after:
  load + command + save 0.54 s against a 0.53 s baseline (`simp run --doc`).
- Whole-object GUI gizmo drags move the rest rig: `Drag` keeps the press-time
  rig, `drag_frame` calls `Rig::transform_rest` (Move, Rotate) and the new
  `Rig::transform_rest_scaled` (per-axis scale for Size), `cancel_pointer_edit`
  restores it, and `record_drag` / `record_drag_with_hair` take the press-time
  rig (new shared helper `record_drag_state`) so undo puts the rest bones
  back. Test `whole_object_drag_moves_the_rest_rig_and_undo_restores_it`;
  core test `transform_rest_scaled_scales_each_axis_about_the_pivot`.
- `start_with` builds the Viewport from an empty `TriMesh` and `upload_mesh()`
  at the end builds the preview once (was preview twice with a GPU). Xvfb
  `--frames 5 --ui-shot` start shot is still painted with hidden parts hidden.
- Checked and not changed: whole-mesh `mesh.mirror` always changes the vertex
  count (it adds a mirrored copy), so the rig is still cleared there.

## 2026-12-27 — Teeth move applied to cthulhu-animations.simp, AppImage rebuilt

- Compared `shots/cthulhu-animations.simp` with the leftover
  `shots/cthulhu-animations.simp.autosave`: same topology (15310 verts, 30216
  faces, identical faces). 234 vertices in 9 tooth pieces (48 faces each,
  face ranges 6868..7395, 432 faces) moved by dz = -0.074667394 m (f32, one
  shared delta; 8 verts also carry 1 ULP of x float noise). Everything else
  in the autosave differs only by representation (f32-rounded paint UVs,
  pretty-printed JSON, no rig/pose/animation/clips, selection = one part).
- First checked the CLI route on a copy (`select.faces` by index +
  `mesh.transform translate [0,0,-0.07466739416122437]` + `select.none`):
  positions matched the autosave except those 8 x ULPs, but `io.save` drops
  `animation_clips`, pretty-prints doc.json (20.9 MB) and re-serializes
  paint/vector/animation/rig floats. Rejected that for the asset.
- Applied the move the way `shots/cthulhu_anim.py` writes its packages
  (`write_package` layout, ZIP_STORED, compact JSON): copied the 234
  autosave `positions` entries into the built `doc.json` and set
  `meta.json` `modified`. Result 8,052,772 bytes (+585). Every other doc
  key (rig, pose, animation, animation_clips, camera, markers, hair, paint,
  part_visibility, faces, selection) is equal to the built file; vector.json
  and preview.png are byte-identical. `simp check`: 47 bones, 15310 weighted
  verts, 0 rig problems, check ok. `simp shot` at t=0 and t=1.0 differs from
  the old render only in the mouth box (x 558..619, y 371..416); the pose
  and jump-clip renders still pose the whole character. The rendered crop shows
  the teeth now sit behind the tentacles inside the mouth.
- `shots/cthulhu-animations.simp.autosave` is left untouched; the saved doc
  is newer, so the app will not offer recovery.
- Full workspace tests: `cargo test --release --workspace --offline` exit 0
  (simp-app 309+2, simp-core 422+3+1+8+3, simp-mcp 6, simp-render 19,
  simp-tools 93+4+3+11; 0 failed, 0 ignored).
- `./packaging/build-appimage.sh` exit 0: rebuilt
  `dist/SIMP-0.1.0-x86_64.AppImage` (8,882,680 bytes) and `.sha256`; tools
  downloaded to `target/appimage-tools`, AppDir in `target/appimage`.
  `sha256sum -c` OK; `APPIMAGE_EXTRACT_AND_RUN=1 dist/SIMP-*.AppImage check
  shots/cthulhu-animations.simp` -> check ok (47 bones, 0 rig problems).

## 2026-12-27 — Teeth behind the lips in all Cthulhu docs, renders refreshed

- Tuned the teeth move by rendering mouth close-ups (yaw 0 and 0.30, camera
  target (0, 2.08, 0.86), distance 1.35) for dz = 0, -0.02 .. -0.06, -0.0747
  on `cthulhu.simp` and a 3x3 grid dy in (-0.015, 0, +0.015) x dz in
  (-0.045, -0.05, -0.055), plus the review close_head camera and a laugh
  frame. 0 is the old in-front look; the autosave's -0.0747 hides the teeth;
  -0.045 with dy 0 shows a pointed row inside the mouth behind the lip
  tentacles and mustache.
- `cthulhu_anim.py`: `TEETH_NAMES`, `TEETH_OFFSET = (0.0, 0.0, -0.045)` and
  `seat_teeth(doc, parts)` (moves all 11 tooth parts, 286 verts, x/y kept,
  z rounded to 5 decimals). `cthulhu_build.py` calls it before `setup_rig`
  and prints the moved vertex count.
- Ran `python3 shots/cthulhu_build.py --render` (exit 0, 0
  self-intersections, 286 verts moved). Rebuilt docs, stills, contact sheets,
  mp4s, atlas and sculpt json. Diff vs previous docs: only `positions`
  differs (the 286 teeth verts, dz -0.045, all seven docs equal); vector and
  preview bytes identical; atlas png and cthulhu_sculpt.json identical bytes;
  all seven docs `simp check` ok. Looked at the new stills sheet and laugh
  contact sheet: teeth visible inside the mouth, behind the tentacles.

## 2026-12-28 — Vector paint skips the 18-slice layer array; Base shader prototype

- `PaintGpu` now keeps the 18-slice RGBA8 layer texture, per-layer views,
  composite bind group and dab bindings in `Option<PixelLayersGpu>`, built only
  when `paint.mode() != PaintMode::Vector`; `set_paint` recreates the paint GPU
  state when resolution or layer presence changes. Vector textures keep the
  R8 coverage mask (with its view) and base/surface/emissive. At 1024 px the
  layer array is 18 x 1024 x 1024 x 4 = 75,497,472 B (72 MiB) saved for Vector
  docs; `update_paint_composite` and `paint_dabs` return false when no layer
  array exists. New `Paint::chart_samples()` exposes the cached 4x4 chart
  sample mask.
- Base channel shader prototype behind default-off
  `Viewport::set_vector_base_shader(device, bool)` (pipelines and WGSL are
  compiled on the first enable; clears `uploaded_paint` so the next
  `set_paint` rebuilds): `crates/simp-render/src/vector_base.rs` packs solid
  fills into RGBA32Float shape/point data textures, R32Uint tile counts/lists
  (16 px tiles, `MAX_TILE_SHAPES = 64` on the merged list of all Base layers)
  and a R32Uint chart-mask texture;
  `vector_base.wgsl` mirrors the CPU composite (4x4 subsample masks for all four
  shape kinds, opaque-solid top-shape path with integer averages, general
  over-pixel path, layer blend modes/opacity, chart masks); `vector_bleed.wgsl`
  runs 4 ping-pong 8-neighbour bleed passes (integer byte sums so GPU reciprocal
  division cannot drop an exact average) and the result copies into `gpu.base`.
  Fallback to the CPU composite: non-Vector paint, any tile over 64 shapes,
  data textures over `max_texture_dimension_2d`, `chart_samples` error
  (gradients were added in the follow-up entry below). Data textures (~1.2 MiB:
  shapes/points/counts/tile lists) and the uniform are rebuilt and freed on
  each shader Base sync (only the 8 MiB bleed scratch and 4 MiB sample mask
  persist); this is prototype simplification. Region edits in Base with the
  toggle on re-render Base through the shader; other channels keep the
  CPU/region paths. GPU float division in
  non-opaque layer blending uses a small tie bias (`TIE_BIAS = 0.0005`) and
  covered texels still differed by 1 LSB on some blend ties in synthetic tests;
  test tolerance is max 1.
- Tests (`crates/simp-render/src/viewport.rs`):
  `vector_paint_skips_pixel_layer_array` (Vector has no layer array, Pixel
  does, mode switch and resolution change recreate, CPU base matches),
  `vector_base_shader_matches_cpu_composite` (128 px cube with all 4 shape
  kinds, opaque layer 0 + translucent layers 1/2, Multiply/Overlay/Add/Erase/
  Normal, Base edit and Height edit paths: exact 0 texel diff), and
  `vector_base_shader_falls_back_for_unsupported_paint` (70 shapes in one
  tile, empty Base at a new resolution through the shader, Pixel paint).
  The parity test also checks lazy shader creation, toggle-off restoring the
  exact CPU composite, and all covered texels matching within 1 LSB. Ignored comparison
  `vector_base_shader_cthulhu_comparison` on `shots/cthulhu-animations.simp`
  (untouched): 1,569 shapes used (of 1,583), 1,825 polygon points, 4,096 tiles,
  max 36 shapes in a Base tile, shader data 5,394,528 B + bleed scratch
  8,388,608 B = 13.1 MiB vs 72 MiB layer array; 266 texels differ by 1 LSB and
  one isolated texel at (974, 924) by 7 in red (likely a subsample edge flip),
  mean abs diff 0.000066 over all 4 channels; the test asserts <= 500 differing
  texels, <= 700 differing channels and max diff <= 8, and that the default
  path is exact before enabling. Timings median of 5: CPU `base_rgba()` full
  composite 84.4 ms; default `set_paint` on the smallest Base shape edit (GPU
  region update) 5.8 ms; default `set_paint` on a Base layer opacity change
  (Complex: CPU full Base rebuild + upload) 78.1 ms; shader `set_paint` 13.6 ms
  for both edits; shader `try_render` 13.8 ms first (new scratch + sample
  upload) and 12.3 ms steady. Diff PNG was inspected: only the single red dot.
- Checks: `cargo fmt --all`; `cargo test --release -p simp-render --offline`
  (22 passed, 1 ignored) plus the ignored comparison run; `cargo test
  --release -p simp-core --offline --lib paint::` (49 passed); clippy on
  simp-render has no warnings in changed files (workspace `-D warnings` already
  had pre-existing `needless_range_loop`/complex-type lints in
  `smooth/normals.rs` and `paint/mod.rs`). Scratch RGBA/PNG dumps were written
  to `/tmp` by the ignored test and removed.
- Audit follow-ups applied: `VectorBaseShader` is created lazily on the first
  `set_vector_base_shader` enable (`Option<VectorBaseShader>`, so default
  startup/shot/browser compile no prototype WGSL); the Cthulhu comparison
  asserts diff bounds and lazy creation; the parity test adds toggle-off
  exactness and an empty Base at a new resolution; `blend_code` is shared with
  `viewport.rs`; debug prints were removed from the diff helper. Not done:
  persistent caching of the per-sync data textures (left as prototype
  simplification, documented above).

## 2026-12-28 — Vector Base shader: gradient fills

- Extended the prototype (`crates/simp-render/src/vector_base.rs`,
  `vector_base.wgsl`): each Base shape now gets a two-texel RGBA32Float fill
  record (`[kind, from.x, from.y, to.x]`, `[to.y, stop offset, stop count, 0]`
  for linear; `[kind, centre.x, centre.y, radius]`, `[0, stop offset, stop
  count, 0]` for radial; kind 0 solid keeps its colour in the shape record)
  and gradient stops live in one RGBA32Float stop table (`[at, r, g, b]`).
  `push_stops` refuses malformed stops (not 2..=8, non-finite or
  non-increasing `at`) so `build_base_data` returns `None` and the CPU
  composite is the fallback. Gradient layers are not opaque, so only the
  general over-pixel path evaluates fills; `fill_color` mirrors `Fill::value_at`
  and `gradient_value` (clamped t, pair search, byte interpolation rounded to
  sRGB bytes, same tie bias as blend rounding). Bindings 7 and 8 add fills and
  stops textures; `stats` reports `gradients` and `stops` counts. No other
  fallback cases changed (over-cap tile, non-Vector paint, texture limits).
- Tests: new `vector_base_shader_handles_gradient_fills` (128 px cube with a
  solid shape, a 4-stop linear ellipse, an 8-stop radial circle and a 2-stop
  radial rect, Multiply layer blend): 1 of 16,384 texels differs, max 1 LSB;
  toggle-off restores the exact CPU composite. `vector_base_shader_falls_back_for_unsupported_paint`
  dropped its gradient case. Ignored comparisons print full stats and
  accuracy/timing numbers.
- Cthulhu (`shots/cthulhu-animations.simp`, untouched): no gradients (`gradients=0,
  stops=0`), so accuracy is unchanged: 267 of 1,048,576 texels differ (one
  isolated texel max 7, rest 1 LSB), 269 differing channels, mean abs diff
  0.000066. Shader data grew by 57,344 B (fills texture 53,248 B + stops
  texture 4,096 B minimum row) to 5,451,872 B; bleed scratch unchanged
  8,388,608 B; total 13.2 MiB vs 72 MiB layer array. Median of 5: CPU
  `base_rgba()` 75.1 ms, default small-shape edit (GPU region update) 6.6 ms,
  default layer-opacity rebuild 83.1 ms, shader `set_paint` small edit 13.9 ms
  and layer-opacity rebuild 12.8 ms, shader `try_render` 12.2 ms steady
  (14.4 ms first). Across runs shader `set_paint` is 12.5-14.3 ms and steady
  `try_render` 11.5-12.8 ms, within run-to-run noise of the pre-gradient
  numbers (12.3-13.8 ms), as expected: Cthulhu takes only the opaque-solid
  path.
- Gradient-heavy artificial test (`vector_base_shader_gradient_comparison`):
  512 px cube, 16x16 cells with a linear gradient ellipse (3..=8 stops), a
  solid rect and a radial gradient circle (2..=8 stops) per cell plus one
  full-canvas 8-stop linear rect: 769 shapes, 513 gradients, 2,691 stops, max
  13 shapes per tile, 1,024 tiles. Accuracy after a layer opacity change: 106
  of 262,144 texels differ, 107 differing channels, max diff 1, mean abs diff
  0.000102. Median of 5: CPU `base_rgba()` 26.2 ms, default layer-opacity
  rebuild (CPU full Base + upload) 28 ms, shader `set_paint` 3.1-4.3 ms, shader
  `try_render` steady 2.9-3.3 ms (about 7-9x faster than the CPU rebuild; the
  pre-gradient prototype would have fallen back to the CPU here). A small
  gradient-shape edit takes 0.77 ms on the default path (GPU region update)
  vs 3.9 ms for the shader's full Base render. Shader state 3.5 MB (1.4 MB
  data + 2 MiB scratch) vs 18 MiB layer array. Test asserts <= 0.2% differing
  texels and max diff <= 1.
- Checks: `cargo fmt --all --check`; `cargo test --release -p simp-render
  --offline` (23 passed, 2 ignored); both ignored comparisons pass; clippy
  has no warnings in simp-render changed files. `shots/cthulhu-animations.simp`
  and the other protected shots were not modified; AppImage not rebuilt;
  full workspace suite not rerun.
- Audit follow-ups for gradients: `vector_base_shader_handles_gradient_fills`
  adds a full-opacity radial-gradient polygon alone on Base layer 2, so the
  "gradient fill is not opaque" clause is tested (parity stays 1 texel / 1 LSB,
  count bound tightened to 0.2%); the gradient benchmark adds a small
  gradient-shape edit timing on both paths, verifies the default path region
  update is exact, and tightens its asserts to <= 0.2% texels and max diff
  <= 1; stale `data_bytes` doc comment fixed; `push_stops` no longer truncates
  on failure (the caller discards the data on `None`). Not changed: synthetic
  test fixture only (no real gradient-heavy shot exists in `shots/`), no
  refactor of `build_base_data` or the duplicated benchmark timing closure,
  and fills/stops textures are still built per sync even with zero gradients.

## 2026-12-28 — Vector Base shader: app toggle and edit/undo checks

- App toggle: `Settings` gains `vector_base_shader: bool` (default false),
  saved in `settings.json` as `vector_base_shader`, parsed with a bool check
  (wrong types keep false). The Settings modal has a new `Vector paint` section
  with the checkbox `Use the GPU Base shader (prototype)` (hit
  `Vector Base shader`) and a hint that edits and undo work as usual and
  unrepresentable shapes use the CPU. Its scroll height changed to
  `(height - 450).clamp(60, 360)` so the modal still fits 720×480. A dev flag
  `--vector-base-shader` (native clap flag, wasm field false) forces the
  setting on for that launch without saving it. `App::start_with` enables the
  viewport shader before the first `set_paint`; `App::apply_settings` calls the
  new `App::sync_vector_base_shader` (`paint_ui.rs`) when the value changes:
  cancel a live paint/Vector edit, call `Viewport::set_vector_base_shader`,
  clear `paint_sync.live` and re-upload `doc.paint` when paint is shown.
  Edits, undo, redo and cancels keep the existing `upload_paint` /
  `sync_paint_after_mesh_upload` paths; with the shader on, a Base
  `VectorChange::Region` sets `upload_base = true` and re-renders Base.
- Tests: settings unit tests cover parsing, wrong type and round trip of
  `vector_base_shader`. App interaction tests (no GPU):
  `the_vector_base_shader_setting_toggles_and_is_remembered` (checkbox click
  writes true, next launch loads it, clicking again writes false),
  `the_vector_base_shader_flag_turns_the_setting_on_for_launch` (clap parses
  the flag; `start_with` sets it), and
  `vector_edits_and_undo_stay_correct_with_the_shader_setting_on` (add shape,
  drag-move via Vector Select, undo/redo restore the exact paint and history
  depth, toggling the setting off cancels a live brush drag without history,
  undo still works after the toggle). Renderer test
  `vector_base_shader_edit_undo_redo_restores_base` (128 px cube with solid,
  linear and radial shapes and a gradient-only layer): every step uses the
  shader (`last_used`), stays within 1 LSB of CPU, undo restores the exact
  initial Base bytes and redo the exact edited bytes. New GPU integration test
  `crates/simp-app/tests/vector_base_shader.rs`
  (`vector_base_shader_edits_and_undo_render_like_the_default_path`): builds a
  cube with unwrapped Vector paint (128 px) through `simp_tools::run`
  (`paint.shape.add` solid, linear gradient and full-opacity radial gradient),
  renders with two viewports (default CPU and shader on) at 256 px; the
  shader and CPU renders differ within 64 pixels / 4 channel levels; moving the
  gradient with `paint.shape.update` changes both renders; `edit.undo` restores
  the exact earlier images on both paths; `edit.redo` restores the edited
  images; removing a shape with `paint.shape.remove` and undoing it again also
  matches and restores the exact earlier images.
- Live GUI check: ran `target/release/simp --open /tmp/cthulhu-vector-check.simp
  --vector-base-shader --frames 3 --shot ... --ui-shot ...` under `xvfb-run`
  (Vulkan, software): rendered 7 frames at 24 fps mean 41.4 ms, 30,216 tris;
  viewed the 1280×800 UI PNG and the 1180×682 viewport PNG: the painted
  Cthulhu renders correctly with the shader on. The Settings modal itself was
  checked only by the headless layout tests, not in a live window. Temp copy
  and PNGs were removed.
- Checks: `cargo fmt --all --check`; `cargo test --release -p simp-app
  --offline` (313 unit tests, 2 hair_render, 1 vector_base_shader integration
  passed); `cargo test --release -p simp-render --offline` (24 passed,
  2 ignored); clippy has no warnings in changed files (pre-existing simp-core
  lints only); `--help` lists `--vector-base-shader`. Full workspace suite not
  rerun; AppImage not rebuilt. `shots/cthulhu-animations.simp` and other
  protected files were only read, never written.
- Audit follow-ups for the app toggle: added `Viewport::vector_base_shader_used()`
  (true only when the last Vector Base upload came from the shader); the GPU
  integration test now asserts the CPU viewport uses the CPU path and the
  shader viewport reports shader use after every render, so a silent fallback
  fails. New headless-wgpu app test
  `vector_base_shader_toggle_switches_the_gpu_viewport_live` builds a real
  `egui_wgpu::RenderState` (Vulkan, no window), unwraps a 64 px Vector cube
  through the command registry, adds a shape, then checks: shader starts off;
  `apply_settings(true)` saves and renders Base with the shader; a shape update
  and `edit.undo`/`edit.redo` keep using the shader and restore the paint;
  `apply_settings(false)` switches Base back to the CPU at once; a failed
  settings save rolls `vector_base_shader` back and leaves the shader off. The
  720×480 settings fit test now includes the `Vector Base shader` hit. Not
  done: the Settings menu was not clicked in a live window (headless layout
  test plus the GPU apply_settings path cover it); test helpers remain
  duplicated between the GPU test files.

## 2026-12-28 — Compact, streamed saves and change-gated autosave

- `.simp` saves write compact JSON: `DocFile::to_json`, `doc.json`, `meta.json`
  and `vector.json` have no pretty-print whitespace. Updated the assertions in
  `io.rs` and `simp-tools/tests/vector_uvs.rs` that looked for pretty spacing.
- `DocFile::save` serializes JSON straight into the buffered atomic temp file.
  `save_with_paint` no longer calls `to_bytes` and then writes the buffer:
  `zip::Writer<W>` writes stored ZIP entries to any writer as they are added,
  `DocFile::write_simp` generates one entry at a time and releases it before
  the next, and pixel layer PNGs are encoded one layer at a time through new
  `Paint::layer_png` (used by `layer_pngs` too). The atomic helper
  `write_atomic_with` keeps the same sync, rename and temp cleanup behavior.
  `to_bytes` uses the same writers into one `Vec` for browser bytes. New tests:
  `saves_write_compact_json_and_stream_the_same_entries` (plain JSON bytes
  equal `to_json`; saved pixel ZIP entries equal `to_bytes` entries apart from
  meta timestamps; all JSON entries compact; vector ZIP compact and loadable)
  and the ZIP round-trip test checks streamed bytes equal `store_bytes`.
- Desktop autosave records `last_autosave_rev = Some(doc_rev)` on success and
  skips when it already matches `doc_rev`; save, Open and recovery set the same
  baseline. Wasm autosave skips when `web_recovery_saved_rev == web_recovery_rev`
  and Restore records the restored revision as saved. Revision bumps go through
  new `App::mark_document_changed` (in `refresh`, live tessellation preview
  changes and paint layer-opacity drag end), so direct UI edits still schedule
  an autosave. New app tests: `autosave_writes_only_when_the_document_changed`
  (no rewrite without a change, 5 s throttle, retry after a failed write, save
  baseline) and `autosave_tracks_a_live_tessellation_change`.
- Checks: `cargo test --release` for simp-core (423 unit plus 3/1/8/3
  integration), simp-tools (93 unit plus 4/3/11 integration), simp-app (315
  unit, 2 hair_render, 1 vector_base_shader); `cargo check --target
  wasm32-unknown-unknown -p simp-app`; `cargo fmt --all --check`; `cargo clippy
  -p simp-core -p simp-app -p simp-tools --all-targets` shows only the 5
  existing simp-core warnings. Browser recovery was compile-checked on wasm
  only, not run in a browser. No timing benchmark was run.

## 2026-12-28 — Audit follow-up: Document revision and save cleanup

- Moved autosave change tracking into `simp_tools::Document::revision: u64`
  (`Document::revision()`). Edit helpers use `record_change`, selection changes
  go through `set_selection`/`edit_selection`/`clear_selection` (including
  viewport click, box select, Push/Pull grab, Cloth/Hair tool clicks and Sculpt
  Escape), tessellation preview changes go through `set_tessellation_preview`,
  and restore/load/GLB import bump it. No-op and read-only commands leave it
  unchanged; live drag previews and cancel paths do not bump it. Removed
  `App::doc_rev`, `App::mark_document_changed` and wasm `web_recovery_rev`;
  desktop `last_autosave_rev` and wasm `web_recovery_saved_rev` compare against
  `self.doc.revision()`. New `document_revision_tracks_only_real_document_changes`
  test; the autosave app test now checks no-op commands, and a new
  `autosave_ignores_a_read_only_pick_and_tracks_a_paint_opacity_drag` test covers
  `paint.shape.pick` and a paint layer-opacity drag.
- `DocFile` saves now serialize a borrowed `DocWithPaint` view instead of
  cloning the document; the vector and pixel ZIP paths share one `doc.json`,
  `meta.json`, preview and entry writer. `save`/`save_with_paint` validate the
  document and paint before opening the temp file, `write_simp` assumes the
  caller validated, `Paint::layer_png` is crate-private, and the unused ZIP
  total-size check is removed. Tests: `saves_write_compact_json_and_stream_the_same_entries`
  compares streamed `doc.json` with `DocFile::to_json`;
  `save_validates_before_creating_a_temp_file` covers validation ordering.
- Checks after the follow-up: `cargo fmt --all --check`; full
  `cargo test --release` for simp-core, simp-tools and simp-app (all passed);
  `cargo check --target wasm32-unknown-unknown -p simp-app`; `cargo clippy
  -p simp-core -p simp-app -p simp-tools --all-targets` (only the 5 existing
  simp-core warnings). Browser recovery was not run in a browser; no timing
  benchmark was run.

## 2026-12-28 — Pixel brush release syncs only the dab rectangle

- `PixelLayersGpu.live_rects` now tracks the inclusive dab rectangle plus the
  4 px `PADDING_PX` ring for each layer slot that `Viewport::paint_dabs` drew.
  On the next `set_paint`, `sync_live_pixel_region` checks that only those
  layers changed and that mode, resolution, UV layout, coverage, vector source
  and layer names/blend/opacity match the uploaded paint. It then uploads only
  the tracked rectangle from the CPU layer (premultiplied bytes, row stride padded to 256 bytes), recomposites that rectangle with the GPU composite
  shader, updates `uploaded_layers`/`uploaded_paint`, and clears `live_rects`.
  A full layer upload and CPU base/surface/emissive rebuild are skipped.
- The CPU `doc.paint` copy is still built by `paint.stroke` on release and
  stays the source for the UV preview, undo and saves; the viewport keeps the
  GPU-composited textures and their padding approximation. Any other layer,
  metadata, layout/coverage change, or a live composite from
  `update_paint_composite` (sets `live_composite_full`), falls back to the full
  `set_paint` path.
- Cancel reverts to the pre-stroke CPU paint, which uploads the old layer
  bytes for the dab rectangle and recomposites it on the GPU. Covered texels
  match the old CPU composite within GPU tolerance; padding-ring texels keep
  the GPU radius-4 average instead of the CPU iterative bleed, so cancel is
  not bit-exact with the pre-stroke CPU padding.
- Renderer tests: `live_pixel_dab_commit_and_cancel_sync_only_the_dab_region`
  (commit exact layer bytes, covered colour within GPU tolerance, texels
  outside the rectangle untouched; then a second live dab reverts to the old
  paint and checks old layer bytes, old CPU tolerance and untouched outside
  texels), `live_dab_commit_uploads_only_the_dab_rectangle` (the far CPU
  change is absent from both the composited texture and the GPU layer slice
  until a full sync), `live_dab_falls_back_to_a_full_sync_when_another_layer_changed`,
  and `live_dab_falls_back_to_full_sync_on_metadata_or_full_composite`.
  Checks: `cargo test --release -p simp-render` (27 passed, 2 ignored).
  No timing benchmark was run.

## 2026-12-28 — Full workspace tests, AppImage rebuild, optimization review

- Ran `cargo test --workspace --release --offline --quiet`: 903 passed,
  2 ignored, 0 failed (includes Autosave, Pixel brush release partial sync,
  Vector Base shader toggle/gradients and the paint shaders).
- Rebuilt `dist/SIMP-0.1.0-x86_64.AppImage` with
  `./packaging/build-appimage.sh` (8,903,160 bytes, sha256
  `b204d92458a50c273f6540e6856b43547a2ca272caa3704567e76ca28e846532`).
  Checked the `.sha256`, `--version` (`simp 0.1.0`) and `check` on
  `shots/cthulhu-animations.simp` with `APPIMAGE_EXTRACT_AND_RUN=1`; GUI and
  MCP sessions were not rerun.
- Optimization review only (no code change): the largest remaining cost on a
  Pixel brush release is `App::run` -> `refresh` -> `upload_mesh`, which still
  validates the mesh, calls `preview_mesh` (clones the whole mesh at level 0
  and ignores it in Paint mode), rebuilds `paint_uvs_visible` and re-creates
  the viewport vertex/index buffers even though only paint changed. Next are
  the repeated deep `Paint` clones/equality checks of `UvLayout` (~30k face
  vectors on cthulhu), the full coverage-slice compare in
  `paint_metadata_matches`, and saving all painted layer PNGs on every save
  without a per-layer encoded-PNG cache.

## 2026-12-28 — Paint-only commands skip the mesh refresh

- `App::run` now sends paint-only commands (`paint.stroke`, `paint.fill`,
  `paint.clear`, `paint.mirror`, `paint.set`, `paint.mode`,
  `paint.shape.add/update/remove/pick`) through `refresh_paint_only` and
  `sync_paint_only`. They keep the mesh report, GPU vertex/index buffers and
  paint UV list, and only sync the paint textures. `paint.unwrap` still runs
  the full `refresh`/`upload_mesh` path because it replaces the UV layout.
- `Viewport::mesh_buffer_uploads()` exposes the `set_mesh` rebuild count.
  App test `paint_only_commands_reuse_the_mesh_buffers_and_uv_list` uses a
  headless wgpu app: `paint.unwrap` increments the mesh upload, paint UV build
  and buffer upload counts; `paint.stroke` and `paint.set` leave all three
  unchanged; `mesh.add_primitive` increments the mesh and buffer counts again.
  Checks: `cargo test --release -p simp-app --offline` (317 passed, plus 2
  hair_render and 1 vector_base_shader), render tests 27 passed / 2 ignored,
  wasm32 check passed, clippy only existing warnings.

## 2026-12-28 — Shared UV layout and coverage version in Paint sync

- `Paint` now stores `uv: Arc<UvLayout>` and a `coverage_version: u64`.
  Clones (app and viewport sync snapshots, Vector previews) share the UV
  allocation; `append_faces`, `to_meta` and `bind_mesh` copy it only when a
  layout must change. A global atomic counter gives each rasterized coverage
  mask a new version (`unwrap`, `from_meta`, `from_vector_meta`,
  `append_faces`, smaller `vector_preview_at`); paint-only edits and same-size
  Vector previews keep it. `Paint::eq` still compares layout and mask contents
  when allocations/versions differ, so loaded or separately built equal paints
  stay equal.
- UV layout and coverage mask each live in one shared struct with their
  version (`SharedUv`, `CoverageMask`), so the mask and its version always
  change together. `bind_mesh` and `uv_mut_for_test` copy a shared layout
  before changing it.
- Sync paths no longer deep-copy or deep-compare UVs or compare the whole
  coverage slice: `PaintGpu` stores `uploaded_coverage_version` (no stored
  coverage copy); `set_paint`, `paint_metadata_matches`, `vector_change`,
  `CoverageCache` and the layout/coverage change check use `shares_uv`/
  `shares_layout` and `coverage_version()`; app `upload_paint` and
  `sync_paint_after_mesh_upload` use `Paint::snapshot_matches`, and
  `uv_preview_key` uses `uv_version()` instead of walking UV faces. The
  viewport coverage texture has `COPY_SRC` for readback.
- Tests: core `paint::tests::clones_share_the_uv_layout_and_coverage_version_tracks_changes`
  covers clone sharing, snapshot equality, copy-on-write `bind_mesh` and
  `CoverageCache` invalidation after `append_faces`; renderer
  `paint_metadata_matches_uses_shared_uv_and_coverage_version` and
  `set_paint_tracks_the_coverage_version` (which reads the coverage texture
  back after `append_faces`). Checks: `cargo test --release -p simp-core
  --offline` (425 passed), `-p simp-render` (29 passed, 2 ignored), `-p
  simp-app` (317 passed, plus 2 hair_render and 1 vector_base_shader),
  wasm32 app check passed, clippy only existing warnings. No timing benchmark
  was run and the AppImage was not rebuilt.

## 2026-12-28 — Paint-only refresh review

- Replaced the hard-coded `paint_only_command` list with an invariant in
  `App::run`: a successful command whose id starts with `paint.` and leaves
  `Paint::uv_version()` unchanged uses `refresh_paint_only`/`sync_paint_only`;
  every other command, including `paint.unwrap` or a future paint command that
  replaces the UV layout, takes the full `refresh()`. `refresh_paint_only`
  still falls back to `refresh()` while a bevel preview is active so the
  preview clears as for any other command. All ten paint commands were checked:
  they only edit paint through `edit_paint`; `paint.shape.pick` is read-only.
  `refresh_paint_only` now sets the dirty flag only when
  `Document::revision()` changed, so read-only pick and no-op paint edits do
  not mark the document dirty.
- Extended `paint_only_commands_reuse_the_mesh_buffers_and_uv_list` to run
  every registered paint-only command (`paint.mode` both ways, `paint.stroke`,
  `paint.fill`, `paint.mirror`, `paint.set`, `paint.clear` layer and all,
  `paint.shape.add/update/pick/remove`) and check the mesh upload, paint UV
  build and GPU buffer upload counts stay fixed after each, and
  `PaintGpuSync::synced_with` checks the viewport paint sync matches
  `doc.paint`. It checks stale Vector selection cleanup on remove and Vector
  clear, a failed command leaves counters, paint, revision and dirty alone,
  and `paint.shape.pick` keeps revision and dirty clean. It also starts a
  bevel preview and checks a paint command clears it through the full refresh,
  then checks `mesh.add_primitive` rebuilds the mesh and buffers. Checks:
  focused test, `cargo test --release -p simp-app --offline` (317 passed, plus
  2 hair_render and 1 vector_base_shader), wasm32 app check and fmt passed.
  No benchmark was run.

## 2026-12-28 — Skill update and plugin sync to Scrub

- Updated `skills/simp/SKILL.md` with the leafwing/Cthulhu lessons: budgets
  and part counts are guidelines whose deviations are reported; script-built
  package field shapes (`paint.uv.corner_verts` is one vertex-id list per
  face) and the 256 px Base-channel `preview.png` vs the separate inspection
  atlas map; curved wrap guide frames and eye radial chart sizing; Vector
  shape input JSON fields and limits; world-axis `left`/`right`/`front`/`back`
  views; buried thin-shell roots, bowls and embedded-part clearance scope;
  symmetric appendage tilt for two side-view tips; builder script/seed
  delivery; and no shipped intersection helpers. Added rig-preservation rules
  without push/pull (push/pull adds a ring and clears the rig).
- Fixed the same push/pull wording in `crates/simp-tools/src/docs.rs`,
  updated `docs/ai/MANUAL.md`, and aligned the sign-off budget line in
  `docs/ai/CHECKS.md`. Synced `plugins/simp/` with `./packaging/sync-plugin.sh`;
  `--check` and `cargo test -p simp-tools --test plugin_package --offline`
  (3 passed) pass.
- Ported the fitting 77-command Pixel-only lessons to `Scrub Test/simp`
  (`skills/simp/SKILL.md` with an advanced-patterns subset, `docs/ai/CHECKS.md`
  with open-shell, hidden-geometry and budget wording), synced its plugin and
  copied it to `Scrub Test/.claude/skills/simp`; its sync check and
  `plugin_package` (3 passed) pass. No Vector paint, rig-preservation or
  6-channel claims went to Scrub.

## 2026-12-28 — AppImage rebuild with paint-only refresh skip

- Ran `./packaging/build-appimage.sh` from the current tree; its release build
  recompiled `simp-tools`, `simp-mcp` and `simp-app` with `--locked --offline`.
  It wrote `dist/SIMP-0.1.0-x86_64.AppImage` (8,899,064 bytes, 10:26), its
  `.sha256`
  (`edd236b400c87c203c36816352162d09ab417832b176eee6c41db3f0954c0de1`) and
  `dist/README.md`.
- Checks with `APPIMAGE_EXTRACT_AND_RUN=1`: `sha256sum -c
  SIMP-0.1.0-x86_64.AppImage.sha256` OK; `--version` printed `simp 0.1.0`;
  `check shots/cthulhu-animations.simp` printed `check ok` (15,310 verts,
  30,216 tris, 47 bones, 0 rig problems, 0 paint problems). The check was
  read-only; the protected shot kept its mtime. GUI and MCP were not rerun.

## 2026-12-28 — Headless GUI smoke test on the rebuilt AppImage

- Ran the rebuilt AppImage under Xvfb 1280x800 with `APPIMAGE_EXTRACT_AND_RUN=1`
  and `--demo-paint --frames 39`/`43 --ui-shot --shot`: exit 0, `status: paint
  stroke done`, 35 live frames, one `paint.stroke` committed. With
  `WGPU_BACKEND=vulkan` the UI and viewport shots show the orange stroke on the
  cube and Undo shows `paint.stroke`.
- Proof of the refresh path: gdb ran the extracted AppImage payload (`AppRun`
  -> `usr/bin/simp`, same build ID as unstripped `target/release/simp`); the
  separate AppImage runtime runs above covered the launcher. Breakpoints on
  `App::run`, `App::refresh`, `App::upload_mesh` and
  `App::sync_paint_after_mesh_upload` showed 2 refreshes and 4 mesh uploads from
  startup (`mesh.add_primitive`, `paint.unwrap`, mode switch and initial
  upload). The single `HIT run paint.stroke` was followed only by
  `sync_paint_after_mesh_upload`, with no further `refresh` or `upload_mesh`
  hits.
- With `WGPU_BACKEND=gl` (Xvfb llvmpipe) the stroke commits and appears in the
  UV Editor, but the 3D viewport shows a default-base gray rectangle over the
  GPU-composited dab region (also during the drag, before the refresh skip
  runs); full-layer Base-fill documents opened from disk render correctly
  through the CPU composite. The live GPU composite failure points at
  `paint_composite.wgsl` / the single texture-array composite binding in
  `viewport.rs`; it was not bisected against an older binary. No source files
  changed.

## 2026-12-28 — Browser demo rebuild with Fish and Octopus, Preview publish

- Added `fish` and `octopus` to `BROWSER_KINDS` (nine browser kinds) and made
  the Generator panel browser note use the count; updated `README-web.md`,
  `AGENTS.md`, `MAP.md` and `PLAN.md`. Native `generator_ui::tests` passed
  (6 tests).
- Rebuilt `dist/web` with `./packaging/build-web.sh` from the current tree
  (which now includes Vector paint and the first-open Pixel/Vector paint
  chooser since the Dec 23 web build): deploy check ok, 8 public files,
  13.27 MiB; wasm 13,719,661 bytes, sha256
  `d8a9680de4f1178f45ddbdb0140c17f717ef91cf4cef0c0ad98de8de0a781431`; two
  existing wasm dead-code warnings (`script_command_count`,
  `visible_faces_for`).
- Updated `packaging/smoke-web.py` for the current UI and added a browser Fish
  and Octopus generation check (asserts seed-0 low-poly Fish adds 60 positions
  and 92 faces, Octopus adds 194 and 328). The type menu rows are about 24 px
  apart and short labels take clicks only over the label; the earlier guessed
  rows at y 267/287 and right-side click missed Fish and left Coral selected,
  so the check waits for the menu, clicks x = width - 200 at y 278 (Fish) and
  y 302 (Octopus). Also click `Pixel paint` in the first-open chooser, scroll
  the Settings shortcut list to the fixed `Del` row, select a different face
  after restoring a painted ZIP so autosave refreshes the kept copy, meet the
  5 s autosave after a selection edit when restoring the untitled cube, and
  use current focused Generator row and compact Reset Pose coordinates. The
  smoke passed all 75 `ok:` checks locally and again against the live Preview;
  inspected the generator type menu (Fish and Octopus enabled, Shell still
  Release-only), paint mode, settings Del row and compact screenshots.
- Deployed `freebuff-site.json` to Preview
  `https://simp-browser-demo-qc2cik-preview.freebuff.site` (operation
  `c6ec04db-beec-4f78-9a79-02dedb1014a9`, requestId
  `simp-web-20261228-preview-fish-octopus`, deployed_at
  `2026-12-28T17:39:51.218Z`); Preview `published: true`, Production stays
  unpublished. `check-web-live.py` passes after a first check hit an old cached
  README; `test_check_web_deploy.py` (6 tests) and `test_check_web_live.py`
  (8 tests) pass.

## 2026-12-28 — Browser Vector paint smoke check

- Added `check_vector_paint_render` to `packaging/smoke-web.py` (77 `ok:`
  checks total). On the cube fixture it presses N, turns on Generator `Paint
  colors`, selects `Vector` mode, clicks Generate for the seed-0 Low Plant, and
  clears the selection with command-bar `select.none`. It requires at least
  1,500 green-dominant viewport pixels (3,212 observed; 0 on the unpainted
  cube), then checks the saved ZIP: `meta.json` has `paint_mode: vector`,
  `vector_version: 1`, resolution 1024, 6 channels and 18 layers; `vector.json`
  has 100 Base shapes in the three plant colours (`#5c9c46`, `#4f6b32`,
  `#f0c04f`); there are no `tex/` layer files; `doc.json` has `paint_mode:
  vector` and 76 positions/102 faces. After reload it reopens the saved bytes
  and again requires the green render (3,211 pixels).
- Full smoke passed all 77 checks locally and against the live Preview
  (`https://simp-browser-demo-qc2cik-preview.freebuff.site`); inspected
  screenshots 55 (Vector Plant painted and deselected) and 56 (reopened saved
  ZIP), both showing the green plant. No app or `dist/web` files changed and
  Preview was not redeployed.

## 2026-12-28 — Browser Paint-mode Vector tools smoke check

- Added `check_vector_tools_render` to `packaging/smoke-web.py` (80 `ok:`
  checks total). On a fresh cube fixture it presses 3, chooses Vector, clicks
  the Vector-shelf Auto unwrap button, and picks red in the shelf colour
  swatch. With the default Shape tool it clicks the cube face, selects
  Gradient on the Vector rail and drags a short line on the right face, then
  selects Brush and drags across the face. It requires at least 5,000
  red-dominant viewport pixels (26,581 observed locally, 26,586 on live; 0
  before tools), saves and checks the ZIP (`meta.json` paint_mode vector,
  vector_version 1, resolution 1024, 6 channels/18 layers; `vector.json` has
  19 Base circles: 18 solid `#f75b49` from Shape and Brush plus one linear
  Gradient from `#f75b49` to `#ffffff`; no `tex/` layer files; `doc.json` has
  8 positions/6 faces), then reloads, reopens the saved bytes and again
  requires at least 5,000 red pixels (26,560 local, 26,561 live). Inspected
  screenshots 57 (Paint mode with red Shape circle, Gradient and Brush stroke)
  and 58 (reopened Model-mode cube showing the red paint). Full smoke passed
  all 80 checks locally and against the live Preview; no app or `dist/web`
  files changed and Preview was not redeployed.

## 2026-12-28 — Browser Paint-mode Vector Select and Erase smoke check

- Extended `check_vector_tools_render` in `packaging/smoke-web.py` (81 `ok:`
  checks total). Two Shape clicks at the cube centre place identical circles
  #1 and #2; on the 1270x735 cube fixture the circle projects as a tall
  ellipse on the side face, so Select (rail row 53, 129) drags the top circle
  right from (cx, cy) to (cx + 24, cy) and the 9x9 move probe sits at
  (cx + 40, cy) (clear before the move, at least 20 red pixels after). The
  Gradient drags from (cx + 65, cy - 20) to (cx + 95, cy - 20) for shape #3,
  and Erase (rail row 53, 157) clicks its centre: measured right after Erase
  before Brush, the centre probe clears (under 5 pixels) and red viewport
  pixels drop by 2,101. Brush then adds 16-17 stamps depending on drag timing,
  so the erase probe is not checked after Brush, where a stamp can touch it.
  The saved ZIP has 18-19 solid `#f75b49` circles and no Gradient, ids
  1..max without erased #3, and Shape #2 is 0.051 UV from #1 with the same
  radius and fill. After reload the check reopens the bytes and checks at
  least 5,000 red pixels in the default Model view (Model mode shifts the
  cube 110 px right and hides the UV panel), presses 3 to restore the
  Paint/UV Editor layout and checks red pixels again plus the moved probe
  (>=20). Final runs: local 25,407 red (18 circles, ids 1..19), reopened
  25,397/25,398; live Preview 26,347 red (19 circles, ids 1..20), reopened
  26,334/26,336. Screenshots 57/58 inspected; no app or `dist/web` files
  changed and Preview was not redeployed.

## 2026-12-28 — OpenGL paint layer fix and AppImage rebuild

- Root cause of the GL-only live paint failure: the GPU layer array was 18
  square slices, and wgpu-hal GLES treats square D2 textures with a layer count
  that is a multiple of 6 as cube-map arrays
  (`TextureDescriptor::is_cube_compatible`). It created
  `TEXTURE_CUBE_MAP_ARRAY`; `copy_texture_to_buffer` logs "Not implemented
  yet: cubemap texture copy to buffer" and leaves zeros, and the D2Array
  composite/dab views failed (default base gray over dabs, layer readback
  zero). Standalone 17/19/32-slice square arrays and 18-slice non-square arrays
  worked.
- `crates/simp-render/src/viewport.rs`: allocate `PAINT_GPU_SLOTS =
  PAINT_SLOTS + 1` (19) slices for the layer texture (the composite view and
  per-slot views still cover the 18 slots); added regression test
  `pixel_layer_array_uploads_and_composites_on_gl` (checks the allocated
  slice count, layer readback and GPU composite round-trip). Test helper
  `headless_device()` now uses
  `InstanceDescriptor::new_without_display_handle_from_env()` so
  `WGPU_BACKEND` selects the backend.
- Checks: `cargo test --release -p simp-render` passed under
  `WGPU_BACKEND=gl` (30 passed, 2 ignored) and `WGPU_BACKEND=vulkan`;
  `cargo fmt --all --check` OK; `cargo clippy -p simp-render --all-targets
  --offline --no-deps -- -D warnings` OK (workspace clippy still fails on
  pre-existing `simp-core` lints).
- Rebuilt `dist/SIMP-0.1.0-x86_64.AppImage` (8,899,064 bytes, 16:51, sha256
  `3160471fe8d7365bad4b3bcb7a4dc7b322632aa47472b11c57fdfb7e4f5693ba`).
  `sha256sum -c` OK, `--version` `simp 0.1.0`, `check
  shots/cthulhu-animations.simp` `check ok`. Xvfb GL `--demo-paint --frames 43
  --ui-shot --shot` exit 0 with `wgpu Gl` and `status: paint stroke done`;
  inspected UI and viewport shots show the orange Base stroke on the cube
  (the GL UI shot matches the Vulkan run); the Vulkan demo also passed.
- Plugin: `plugins/simp` is docs-only; `./packaging/sync-plugin.sh --check`
  passed and `cargo test -p simp-tools --test plugin_package --offline` passed
  (3 tests). `plugins/simp/README.md` now says the plugin needs a current
  `simp` build (the AppImage above) for the OpenGL paint fix. MAP/AGENTS/PLAN
  memory numbers updated for the 19-slice array (89 MB at 1k).

## 2026-12-28 — Browser Vector Base shader fix (WebGL 2 / GLSL ES 3.00)

- Root cause: `vector_base.wgsl` used WGSL `countOneBits` and
  `countTrailingZeros`; naga's GLSL backend emits `bitCount` and `findLSB`,
  which GLSL ES 3.00 (WebGL 2 in Chrome and Firefox) does not have. The first
  enable panicked in `Device::create_render_pipeline` (`'bitCount' : no
  matching overloaded function found`, `'findLSB' : ...`), and
  `App::apply_settings` had already saved `vector_base_shader: true` to
  localStorage, so every reload panicked in `App::new` ->
  `Viewport::set_vector_base_shader` and the page never started. Reproduced in
  local Firefox Marionette at 1270x735: enabling produced the full pipeline
  error stack, then reload timed out while the recovery dialog was blocked.
- Fix: `crates/simp-render/src/vector_base.wgsl` adds portable `bit_count`
  (shift/and/add SWAR, no overflowing multiply) and `trailing_zeros`
  (binary-search shift/mask) helpers and uses them for chart masks, opaque
  coverage/sample fills and mixed-layer coverage. `crates/simp-render/Cargo.toml`
  adds `naga = { version = "30.0.2", features = ["wgsl-in", "glsl-out"] }` as a
  dev-dependency; `Cargo.lock` updated. New test
  `vector_base::tests::shader_translates_to_glsl_es_300_without_bit_builtins`
  translates the shader to GLSL ES 3.00 and rejects the GLSL ES 3.10
  bitfield builtins (`bitCount(`, `findLSB(`, `findMSB(`, `bitfieldExtract(`,
  `bitfieldInsert(`, `bitfieldReverse(`).
- Rebuilt `dist/web` via `./packaging/build-web.sh` (8 public files, 13.27 MiB,
  deploy check ok; wasm 13,720,557 bytes, sha256
  `889fabacb4a7b3e7751606211f0ef7561513933cd2749731e9455ea260a201a6`; existing
  warnings for unused `height` in `simp-core` and wasm dead code
  `script_command_count`/`visible_faces_for`). Preview was not redeployed, so
  the live Preview still serves the earlier fish/octopus build.
- `packaging/smoke-web.py`: extended `check_vector_paint_render` (82 `ok:`
  checks total) to open Settings, click the `Use the GPU Base shader
  (prototype)` row at `x = width / 2 - 125`, `y = 173`
  (`SETTINGS_VECTOR_BASE_Y`), require `vector_base_shader: true` saved, check
  the green plant still renders, save, reload (require the setting survives and
  the app boots), reopen the saved Vector ZIP and check green pixels, then
  toggle the shader off and require `vector_base_shader: false` before the
  final reload. Local full smoke passed all 82 checks on the fixed build
  (`Vector Base GPU shader toggled on, reloaded and reopened with Vector paint
  (3212 green pixels) and toggled off`). The focused Firefox repro also showed
  3,212 green pixels with the CPU and GPU shader and 3,211 after reload +
  Restore, with no console errors.
- Checks: `cargo test --release -p simp-render --offline
  shader_translates_to_glsl_es_300_without_bit_builtins` passed; GL
  `WGPU_BACKEND=gl cargo test --release -p simp-render --offline vector_base`
  5 passed, 2 ignored; `cargo fmt --all --check` OK; `cargo clippy -p
  simp-render --all-targets --offline --no-deps -- -D warnings` OK;
  `python3 packaging/check-web-deploy.py` OK; `python3 -m py_compile
  packaging/smoke-web.py` OK. AppImage was not rebuilt (WebGL 2-only shader
  change; desktop GL/Vulkan output unchanged).

## 2026-12-29 — Browser Preview redeploy (Vector Base shader fix)

- Published the rebuilt `dist/web` (built 2026-12-28 with the WebGL 2 Vector
  Base shader fix) to the SIMP Browser Demo Preview on 2026-12-29: operation
  `e903959c-4627-4b4d-88d9-66c84aa6e2c1`, requestId
  `simp-web-20261229-preview-vector-base-fix`, deployed_at
  `2026-12-29T00:09:20.766Z`; `sites inspect` shows Preview `published: true`,
  Production stays unpublished. `packaging/check-web-deploy.py` passes: 8
  public files, 13.27 MiB, wasm 13,720,557 bytes, sha256
  `889fabacb4a7b3e7751606211f0ef7561513933cd2749731e9455ea260a201a6`.
- `python3 packaging/check-web-live.py --url
  https://simp-browser-demo-qc2cik-preview.freebuff.site` passes: HTML matches
  `dist/web/index.html` (ignoring Cloudflare's injected analytics script) with
  deployment headers; WASM is `application/wasm`, 13,720,557 bytes, SHA-256
  `889fabacb4a7b3e7751606211f0ef7561513933cd2749731e9455ea260a201a6`, with
  deployment headers; the 5 other served files match `dist/web` with headers.
- `./packaging/smoke-web.py --url
  https://simp-browser-demo-qc2cik-preview.freebuff.site` passes all 82 `ok:`
  checks (including `Vector Base GPU shader toggled on, reloaded and reopened
  with Vector paint (3212 green pixels) and toggled off`).
- Updated `AGENTS.md` and `MAP.md` for the live Preview build and deployment
  receipt; `PLAN.md` unchanged (design numbers/roles unchanged).

## 2026-12-29 — Live Preview Chrome check (Vector Base GPU shader)

- Tested the live Preview `https://simp-browser-demo-qc2cik-preview.freebuff.site`
  in Google Chrome 159.0.8154.112 (Flatpak) on private Xvfb `:96` with a
  private D-Bus session, runtime directory and profile (the user's Chrome was
  untouched). Chrome needed `--enable-unsafe-swiftshader` to expose WebGL 2
  under Xvfb; `navigator.gpu` had no adapter, so the app used its WebGL 2
  backend (GLSL ES 3.00) through ANGLE on the AMD Radeon RX 550 (RADV). The
  page was driven through Chrome DevTools Protocol (Python `websockets`) at
  1270x735, using the browser's file-input fallback with real file bytes.
- Flow and results: opened the cube fixture and generated the Vector paint
  plant (Generator paint colours + Vector + Generate + `select.none`); green
  viewport pixels went from 0 to 3,201. Turned on Settings -> Vector paint ->
  `Use the GPU Base shader (prototype)`: `vector_base_shader: true` saved in
  `localStorage`, 3,201 green pixels, and the viewport was pixel-identical to
  the CPU composite (0 pixels different above 8/255). Reloaded: the page
  booted cleanly, the setting stayed true, the recovery prompt offered
  Restore/Discard, and Discard removed the recovery copy. Reopened the saved
  Vector model (39,150 bytes, 100 Base shapes, 76 positions): 3,200 green
  pixels rendered, the setting stayed true, and the Settings checkbox showed
  checked after reload and reopen. No page console errors; only a favicon 404 and GL
  driver performance warnings. Screenshots of the settings, GPU render, reload
  prompt and reopened model were inspected. All test processes and `/tmp`
  files were removed afterwards.
- Updated `AGENTS.md` and `MAP.md` with the Chrome result; `PLAN.md`
  unchanged (design numbers/roles unchanged).

## 2026-12-29 — Live Preview Chrome check (saved Vector model)

- Tested `shots/rocket_snail_v3.simp` (1,229,418 bytes; 1,706 positions,
  2,392 faces; 1,754 Base shapes, max 29 per 16 px tile under the 64 cap)
  in Google Chrome 159.0.8154.112 (Flatpak) on the live Preview
  `https://simp-browser-demo-qc2cik-preview.freebuff.site` at 1270x735. Used
  private Xvfb `:96`, private D-Bus/runtime/profile and a private CDP port;
  the Flatpak run exposed only `/tmp/simp-chrome-test` to reach the private
  bus. WebGL 2 ran through ANGLE on the AMD Radeon RX 550 (RADV). The real
  file bytes went through the file-input fallback (`showOpenFilePicker` and
  `showSaveFilePicker` removed in the test).
- Flow and results: opened the model with `vector_base_shader` absent (off):
  36,004 colored viewport pixels (22,650 warm, 9,303 cream, 12,883 teal).
  Opened Settings, turned on `Use the GPU Base shader (prototype)`;
  `vector_base_shader: true` saved, the checkbox showed checked, and the
  viewport still had 36,004 colored pixels. Turned the shader off again:
  36,004 colored pixels. All three viewport screenshots were pixel-identical
  (0 pixels different above 8/255; 529,000-pixel probe box). No page console
  errors or uncaught exceptions; the only browser log error was the existing
  `favicon.ico` 404, and Chrome's stderr had GL ReadPixels performance
  messages. Screenshots of the off, settings-off, settings-on, on and
  off-again states were inspected. All test processes and `/tmp` files were
  removed afterwards. `dist/web` was unchanged and Preview was not deployed.
- Updated `AGENTS.md` and `MAP.md` with the check; `PLAN.md` unchanged
  (design numbers/roles unchanged).

## 2026-12-29 — Browser demo favicon and Preview redeploy

- Added `web/favicon.ico` (6,558 bytes; 16/32/48 px ICO from
  `packaging/simp-128.png`; sha256
  `308bc44dd24d787e133a6538ddaf11c59c5f67116f77e4dc8adbf8b6da58e979`),
  linked `<link rel="icon" href="favicon.ico">` in `web/index.html`, and added
  it to the `packaging/build-web.sh` install list. `packaging/README-web.md`
  was left unchanged.
- Rebuilt `dist/web`: `check-web-deploy.py` reports 9 public files, 13.28 MiB,
  deploy check ok; wasm is unchanged (13,720,557 bytes, sha256
  `889fabacb4a7b3e7751606211f0ef7561513933cd2749731e9455ea260a201a6`);
  `favicon.ico` is 6,558 bytes.
- Deployed Preview with operation `a76a608b-3c0f-4839-b904-61b877094b17`,
  requestId `simp-web-20261229-preview-favicon`, deployed_at
  `2026-12-29T04:56:01.491Z`; Preview `published: true`, Production
  unpublished. `check-web-live.py` passes: HTML, WASM and all 6 other served
  files including `favicon.ico` match `dist/web` with deployment headers. A
  direct GET of `/favicon.ico` returned HTTP 200
  `image/vnd.microsoft.icon`, 6,558 bytes, matching local bytes.
- Live Chrome 159 (Flatpak) check in a private Xvfb/D-Bus/runtime/profile at
  1270x735: the page booted, `<link rel="icon">` pointed to the site's
  `favicon.ico`, Chrome requested `favicon.ico` with HTTP 200
  `image/vnd.microsoft.icon`, and there were no page console errors, uncaught
  exceptions, log errors or failed responses. The earlier `favicon.ico` 404
  is gone. All test processes and `/tmp/simp-chrome-test` were removed.
- Updated `AGENTS.md` and `MAP.md`; `PLAN.md` unchanged (design numbers/roles
  unchanged).

## 2026-12-29 — GitHub publication preparation

- Added root `README.md` (overview, work modes, build and run for desktop,
  AppImage and browser demo, CLI and agent tools, docs table, MIT license
  note) and `LICENSE` (MIT, Copyright (c) 2026 AcMcCrank). Copied
  `shots/rocket_snail_v4.png` to `docs/images/rocket_snail.jpg` (100,698 bytes)
  and `shots/cthulhu.png` to `docs/images/cthulhu.jpg` (188,019 bytes) for the
  README; protected shots were not changed.
- `.gitignore` now also ignores `*.simp.autosave`, `*.simp.bak`, `/shots/`,
  `/.cloud-attachments/` and `/.freebuff/`; build output, `*.simp`,
  `/dist`, `/freebuff-sites-build/` and `__pycache__/` stay ignored. It
  un-ignores the new tracked fixture `crates/simp-app/tests/fixtures/tree-grow.simp`
  (340,027 bytes, sha256 identical to `shots/tree-grow.simp`); the two
  tree-clip timeline tests in `crates/simp-app/src/main.rs` now load it
  instead of the ignored shot, and the ignored
  `vector_base_shader_cthulhu_comparison` test skips when its local
  `shots/cthulhu-animations.simp` is absent.
- Removed `--offline` from the Cargo build lines in
  `packaging/build-web.sh` and `packaging/build-appimage.sh`, so a fresh
  clone can fetch missing crates. README wording fixes after the audit:
  generator patterns say "the solid, stripe or spot patterns that fit it",
  the export note was de-duplicated, and the docs section says `shots/` is
  local and not tracked.
- Initialized git on branch `main` and made the initial commit. No GitHub
  remote, login, push or release was made: this machine has no `gh`, SSH keys
  or Git credentials. Updated `MAP.md` and `PLAN.md` (§47).

## 2026-12-29 — GitHub CLI sign-in, pyrestriker/simp repository, simp-core clippy fixes

- Installed GitHub CLI 2.108.0 to `~/.local/bin/gh` (official
  `gh_2.108.0_linux_amd64.tar.gz`, sha256 checked against
  `gh_2.108.0_checksums.txt`). Started `gh auth login --hostname github.com
  --git-protocol https --web` with `GH_BROWSER=echo` so no desktop browser was
  opened; the user approved the device code and the flow logged in as
  `pyrestriker` (scopes `gist`, `read:org`, `repo`, `workflow`; refreshable
  expiring token; credentials in `~/.config/gh/hosts.yml`; global git helper
  `gh auth git-credential` for github.com and gist.github.com).
- Set repo-local `user.name = AceMcCrank` and `user.email =
  3858960+pyrestriker@users.noreply.github.com`, amended the initial commit
  (`762df86`, pushed) and created the public repository
  `https://github.com/pyrestriker/simp` (description "SIMP (Simple Integrated
  Modeling Program): ...", MIT license detected, default branch `main`).
  `gh repo create ... --push` and a retry got `RPC failed; HTTP 401` on the
  first push to the empty repository; the same token worked with curl and the
  push succeeded with a temporary plain helper. After that, normal `git push`
  with the gh helper worked (verified by temporary `cred-test` and
  `cred-test2` branches, then deleted). `git ls-remote origin` shows only
  `main`.
- Fixed the five existing `simp-core` clippy lints under Rust 1.100.1:
  `to_triangles_visible` loops `for corner in 0..corners` instead of a
  separate counter; new `CoverageAndSamples` alias for
  `coverage_with_samples`; new `VectorPixelContext` struct holds the shared
  Vector channel/resolution/default colour/opaque-layer/tile/grid state for
  `vector_pixel` and `vector_texel_rgb`, removing the old
  `#[allow(clippy::too_many_arguments)]`; `corner_normals_by_half_edge`
  iterates `face_areas` and `face_normals` with `enumerate` instead of
  indexing by a range variable. No behaviour change.
- Checks: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets
  --offline -- -D warnings`, `cargo test --workspace --offline --
  --test-threads=1` (909 passed, 0 failed), and `RUSTDOCFLAGS="-D warnings"
  cargo doc --workspace --no-deps --offline` pass. `MAP.md` updated with the
  2026-12-29 verified checks (909 tests, 2 ignored) and the gh CLI/remote
  state; `PLAN.md` §47 updated and §48 added. Audit follow-up fixed the stale
  MAP "Last verified" line and the §48 allow wording; docs-only follow-up.

## 2026-12-29 — GitHub Actions workspace checks

- Added `.github/workflows/checks.yml` ("Workspace checks"): on `push` and
  `pull_request` to `main`, one `ubuntu-24.04` job with read-only `contents`
  permission and a 45-minute timeout installs `libvulkan1` and
  `mesa-vulkan-drivers` (lavapipe), installs Rust 1.100.1 with rustfmt and
  clippy, caches Cargo and build output with `Swatinem/rust-cache@v2`, and
  runs `cargo fmt --all --check`, `cargo clippy --workspace --all-targets
  --locked -- -D warnings`, `cargo test --workspace --locked --
  --test-threads=1` and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace
  --no-deps --locked`. Updated `AGENTS.md`, `MAP.md` and `PLAN.md` (§49).
- Local check before the push: the workspace tests pass with `DISPLAY` and
  `WAYLAND_DISPLAY` unset on Mesa lavapipe (`VK_ICD_FILENAMES` and
  `VK_DRIVER_FILES` set to `/usr/share/vulkan/icd.d/lvp_icd.json`,
  `WGPU_BACKEND=vulkan`): 909 passed, 0 failed, 2 ignored, no skipped GPU
  tests.
- Pushed commit `9bd570a` (workflow and docs). The first GitHub Actions run
  `52571032558` (push event) completed with `success` on 2026-12-29: drivers
  14 s, Rust 1.100.1 setup 9 s, fmt 2 s, clippy 149 s, tests 479 s (909
  passed, 0 failed, 2 ignored), rustdoc 7 s, job 681 s with a cold cache; the
  cache was saved. The render suites took 8.98 s and 10.22 s, matching the
  local lavapipe run. Run URL:
  https://github.com/pyrestriker/simp/actions/runs/52571032558

## 2026-12-29 — Windows x86_64 EXE build and Wine test

- Local build tools: added the `x86_64-pc-windows-msvc` rustup target,
  installed `cargo-xwin` 0.25.0 (`cargo install cargo-xwin --locked`, Rust
  1.100.1), used LLVM 19.1.7 `clang`/`lld-link`/`llvm-lib`/`llvm-rc` with a
  `clang-cl` wrapper (`clang --driver-mode=cl`), and cached the xwin CRT/SDK
  in `~/.cache/cargo-xwin` (2.1 GB).
- Windows support changes: `settings.rs` uses `%APPDATA%\simp\settings.json`
  (else `%USERPROFILE%\AppData\Roaming\simp\settings.json`) via
  `config_root_from_windows`; `picker.rs` Home prefers `USERPROFILE` on
  Windows; `vector_export.rs` removes an existing empty target folder before
  the staging rename on Windows. File overwrites already work because Rust's
  Windows `fs::rename` uses `MoveFileExW(MOVEFILE_REPLACE_EXISTING)`.
- Added `packaging/build-windows.sh` and `packaging/README-windows.md`.
  `cargo xwin build --release -p simp-app --locked --target
  x86_64-pc-windows-msvc` built a 21 MB `simp.exe` in 3 min 21 s; the script
  wrote `dist/SIMP-0.1.0-windows-x86_64.exe` (sha256
  `6961b4814d6eb208cc0496a5c56552cf4219fd798805e3e38d87b8c5b10ae5ff`), its
  `.sha256`, and copied `README-windows.md`. `cargo xwin check --workspace
  --all-targets --locked --target x86_64-pc-windows-msvc` passes.
- Wine test: Lutris Wine-GE 8-26 runner (`wine-8.0-3001-g39021e609a2
  (Staging)`), private `WINEPREFIX=/tmp/simp-wine-probe`,
  `WINEDLLOVERRIDES=mscoree,mshtml=`, `WINEDEBUG=-all`, private Xvfb `:97`
  (1280x800), Mesa lavapipe (`lvp_icd.json`) and `WGPU_BACKEND=vulkan`.
  Passed: `--version` (`simp 0.1.0`), `--help`, `cmd ... --json`, `run
  script.json --doc model.simp --json` create and overwrite, `check
  model.simp --json`, `check tree.simp` (tracked fixture), `shot model.simp`
  iso/front with overwrite, `shot tree.simp` (1280x800 PNGs viewed: red cube
  and green tree on the grid), APNG export and overwrite (2 frames), PNG
  frame folders new and pre-existing empty, Vector UV export into a
  pre-existing empty folder, `mcp` initialize and `tools/list`, and the GUI
  (`--open model.simp` and `--open tree.simp`, `--frames 8 --shot --ui-shot`:
  12 frames at 30/32 fps, `wgpu Vulkan`; both 1280x800 window screenshots
  viewed, showing the full shell and viewport). Under Wine the default wgpu
  backend fails with `RequestDeviceError ... Device(Lost)` (DX12 path), so
  the window needs `WGPU_BACKEND=vulkan`; winevulkan also needs an X display
  for headless `shot`. Not tested on physical Windows hardware. No release
  was published and `dist/` stays ignored. Updated `README.md`, `AGENTS.md`,
  `MAP.md`, `PLAN.md` (§50) and `BACKLOG.md`.
- Audit pass fixes: the first EXE imported `MSVCP140.dll` and
  `VCRUNTIME140.dll`; `build-windows.sh` now adds
  `RUSTFLAGS="... -C target-feature=+crt-static"`, checks the Clang tools
  before installing target/`cargo-xwin`, and builds the LLVM PATH list with a
  nullglob array. Rebuilt in 2 min 49 s: 21 MB, sha256
  `924c1c5f2f453c2e363f52580448e66ac3103a5ecada996c94ca12eb52db4b2f`;
  `llvm-readobj --coff-imports` lists only Windows system DLLs (no MSVCP140,
  VCRUNTIME140 or api-ms-win-crt-*). The only cargo warning is LNK4099 for
  missing PDBs inside `libcmt.lib`/`libvcruntime.lib`. `main.rs::
  running_under_wine` finds `wine_get_version` in `ntdll.dll` and sets
  `WGPU_BACKEND=vulkan` before GUI creation when unset. Re-ran on the rebuilt
  EXE under Wine: `--version`, `check model.simp --json`, `run script.json
  --doc model.simp --json` overwrite, Vector UV export into a pre-existing
  empty folder, a `.bat` via `wine cmd /c` (`cmd mesh.add_primitive
  "{\"primitive\":\"cube\"}" --json` and `echo {...}| simp.exe mcp`), and
  the GUI with `WGPU_BACKEND` unset (12 frames, 29 fps, `wgpu Vulkan`, UI
  screenshot viewed). `config_root_from_windows` and its test are gated
  `any(windows, test)` with absolute temp-dir paths so the test runs on Linux;
  `vector_export::write_folder` recreates the removed empty target folder if
  the Windows rename fails; `packaging/README-windows.md` now labels PowerShell
  examples, gives Command Prompt quoting, lists `clang lld llvm` and shows the
  Xvfb start command. Final Linux checks: fmt, clippy, tests (910 passed, 0
  failed, 2 ignored) and rustdoc pass; `cargo xwin check --workspace
  --all-targets --locked --offline --target x86_64-pc-windows-msvc` passes.
- 2026-12-29: Added Settings About links to GitHub and Freebuff for all
  versions. The About row is `Ko-fi · GitHub · Made with Freebuff`; `GitHub`
  opens `https://github.com/pyrestriker/simp` and `Made with Freebuff` opens
  the Freebuff referral URL, both in a new tab. Enabled the eframe `links`
  feature in `Cargo.toml` (adds `webbrowser` 1.2.9, `url`/`icu_*` crates to
  `Cargo.lock`); without it native clicks only logged that links were not
  enabled. `the_about_links_open_their_pages` replaces the Ko-fi-only test.
  Rebuilt all three versions: AppImage sha256
  `d54c58f9bf25e49d9121db4f30530d36c99faf01b5535692e11c3d7fc3477e8c` (clicked
  GitHub and Made with Freebuff on Xvfb `:96` with a `BROWSER` stub; exact
  URLs logged; screenshot viewed), web `dist/web/` (browser check clicked both
  links; `window.open` got exact URLs with `_blank`; screenshot viewed), and
  Windows EXE sha256
  `6616e531edce9761da249439af7f192f9467ad62ab8cca8ec2ededd4d53865d5`
  (22 MB, static CRT, only Windows system DLLs incl. `shlwapi.dll`; under
  Wine the Settings screenshot was viewed and clicking both links passed the
  exact URLs to a registry URL-handler stub). Updated `docs.rs` and
  regenerated `docs/ai/MANUAL.md` and `plugins/simp`; updated `AGENTS.md`,
  `MAP.md` and `PLAN.md` (§51). Live web Preview not redeployed; no push.
- 2026-12-29: Published the first GitHub release `v0.1.0` at
  https://github.com/pyrestriker/simp/releases/tag/v0.1.0 after pushing
  `main` (`2a81756..16a0bea`, including the Windows EXE and Settings links
  commits). The public, latest release has four uploaded assets; downloaded
  copies matched every SHA-256 digest: `SIMP-0.1.0-x86_64.AppImage`,
  `SIMP-0.1.0-windows-x86_64.exe`, `SIMP-0.1.0-plugin.zip` (29 files,
  top-level `simp/`, matches `plugins/simp`) and `SIMP-0.1.0-source.tar.gz`
  (`git archive` of tag `v0.1.0`, 311 tracked files, top-level
  `SIMP-0.1.0/`). The release notes list the four files and checksums.
  Updated `PLAN.md` (§52) and `MAP.md`; the tag and `main` stay at `16a0bea`.
- 2026-12-29: Expanded the root `README.md` Windows EXE section into full
  Windows documentation (release download, PowerShell and Command Prompt
  examples, `%APPDATA%\simp\settings.json`, checksum check, CLI and MCP,
  `simp.exe` on `PATH`, Linux cross-build steps, Wine test note). Intro and
  status mention the portable Windows EXE; updated `MAP.md` and `PLAN.md`
  (§53). Docs-only change.
- 2026-12-29: Installed the updated plugin over in the Scrub project. Replaced
  `Scrub Test/.claude/skills/simp` with a real copy of `plugins/simp` (matches
  the release plugin zip; README has the current `simp` build requirement and
  MANUAL the Settings About links). Diff, manifest JSON, skill command count
  (83) and reference set checks passed; a `simp mcp` session run from
  `Scrub Test` with the `~/.local/bin/simp` AppImage listed 83 commands, ran
  cube + `marker.set` and checked a 12-triangle cube. Scrub's own 77-command
  `simp/` tree and its `plugins/simp` were not changed; `Scrub Test/README.md`
  now notes the installed 83-command plugin needs the current `simp` build on
  PATH.
- 2026-12-29: Added the pose and clip clearance rule to the SIMP skill:
  keep limbs, hair and held objects (weapons, tools, props) out of the space
  of other geometry in every posed or animated frame unless the brief
  specifies that contact or penetration. `skills/simp/SKILL.md` now states
  the rule in step 8, notes the check gap in step 5, adds a posed-frame test
  bullet under "Check hidden geometry, then compare versions" (Cthulhu laugh
  clip named: the trident passes through the character's own head) and adds
  a Do-not bullet; `docs/ai/CHECKS.md` adds the posed-frame check gap and
  sign-off item 6. Synced `plugins/simp`, copied the updated plugin files to
  `Scrub Test/.claude/skills/simp` and updated the plugin note in
  `Scrub Test/README.md`; `sync-plugin.sh --check` and `plugin_package`
  passed. The local `dist/SIMP-0.1.0-plugin.zip` and the GitHub v0.1.0
  release asset were not rebuilt or re-uploaded.
- 2026-12-29: Fixed held-trident collisions in the Cthulhu clips and made
  the builder enforce clearance. `pose_laugh` now holds the trident upright
  on the right with smaller right-arm bounce and a recovery shaft-slide lift
  (butt min 0.012 m), so the tines no longer pass through the hat/head;
  `pose_faint`, `pose_jump` and `pose_swing` had reduced right-arm rotations
  and outward trident tracks to clear the head, tentacles and body on every
  frame. Added `held_trident_hits()` to `shots/cthulhu_anim.py`: every frame
  of every clip tests the trident triangles against all visible non-holding
  parts by spatial-grid triangle intersection plus a 0.01 m minimum gap
  (holding right hand/forearm sleeve, hidden eyes and the lightning ring
  effect excluded), collects candidates to 0.08 m so the printed minimum
  true gap is exact below 0.08 m, fails `build_clip` with frame/part
  details, and prints the clip minimum. `build_all` runs
  `self_test_held_clearance()` first (synthetic crossing and sub-margin
  pairs must fail). Rebuilt with `python3 shots/cthulhu_build.py --render`:
  0 self-intersections, all 7 docs `check ok`, contact sheets viewed (laugh
  trident clear of hat/head); true minimum gaps idle 0.0128, laugh 0.0509,
  jump 0.0622, swing 0.0337, faint 0.0218 m.
- 2026-12-31: Added `checker`, `scales`, `waves` and `chevrons` generator
  paint patterns to SIMP (`mesh.generate` and the Generator panel), offered
  on fitting recipes only: checker on platforms, carpets, umbrellas,
  everyday items and humanoids; scales on fish, snake, shell and building
  kinds; waves on fish, shell, carpets and umbrellas; chevrons on humanoids
  and carpets. All use the shared 3D `PatternFrame`: Pixel samples the
  pattern with 2x2 antialiasing and Vector clips editable polygons (cell
  boxes for checker, 32-sided overlapping scale discs, linear band pieces
  after wave-slab and chevron-seam splits). Added aliases (`checks`,
  `shingles`, `wave`, `chevron`), dynamic unknown-pattern error text and
  `GeneratorPattern::ALL`. `paint::generator` tests now cover all six
  patterned cases for smooth colour, antialiasing, Pixel/Vector parity on
  full-chart interior texels, cross-face continuity, Vector edge seams and
  all-kind Vector shape limits; `vector_uvs` adds new-pattern Pixel/Vector
  command coverage and uses `plaid` for the unknown-pattern case.
  Regenerated `docs/ai` and synced the plugin references; fmt, clippy,
  `cargo test --workspace --offline` (911 passed, 0 failed, 2 ignored),
  rustdoc, `sync-plugin.sh --check` and `plugin_package` (3) passed.
- 2026-12-31 (texture audit pass): Raised the scale lattice to 8 cells per
  axis with radius 0.62 so fish scales read as many overlapping round discs
  instead of a few large blobs; replaced the checker's six clipping blocks
  with one per-axis helper; updated pattern docs, Generator pattern hints,
  `GeneratorPattern::ALL` and `paint_generator_faces` rustdoc; the pattern
  test now asserts the full three-colour palette (checker secondary).
  Final checks rerun: fmt, clippy `-D warnings`, rustdoc `-D warnings`,
  workspace tests with `--test-threads=1` (911 passed, 0 failed, 2 ignored;
  the default parallel run stack-overflows in the `simp-tools` test binary),
  `sync-plugin.sh --check` and `plugin_package` (3).
- 2026-12-31 (border parity and Scrub check): Pixel generator paint now
  resolves the same 4x4 in-chart subpixel grid that Vector paint samples,
  instead of a 2x2 grid that could sample outside the UV chart. Partial-chart
  border texels are averaged from the in-chart subsamples, each against the
  face triangle that owns it, so Pixel and Vector agree there; solid paint
  still keeps flat face colours. The `paint::generator` parity test no longer
  skips partial-chart texels: pure palette texels must match exactly on every
  covered texel, and blended border texels must stay within per-pattern channel
  bounds (16 for band patterns, 64 for 32-sided round spots and scales) with a
  mean difference of at most 1.0. Updated the sampling notes in `MAP.md`,
  `AGENTS.md` and `VECTOR_UVS_SPEC.md`. In Scrub, captured the seven procedural
  town NPCs from `--smoke-town-npcs --smoke-part swaps` (68 checks, 0 failed)
  and viewed them: the scale mask read on the sole but looked flat on the dark
  eel and coelacanth, and the clay wash was faint on the seal, squid, krill and
  shrimp. Raised the contrast (`clay_wash` shade 0.74..1.0 with stronger warm
  and cool tint; `scales_wash` wider 180 rim ring, near-white fill with radial
  falloff; tile test floor 165) and re-captured the same 68-check smoke (0
  failed); viewed crops show scale arcs and clay mottling on every procedural
  NPC. Checks: SIMP fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace
  tests serial (911 passed, 0 failed, 2 ignored), regenerated/synced docs and
  `sync-plugin.sh --check`, `plugin_package` (3 passed); Scrub focused
  `procedural_texture` tests (4 passed), release build and the swaps smoke.
  A cleanup pass moved the partial-chart sample test into `inside_face_point`
  and the rounding into `add_rgb`/`average_rgb`, stored each generated face's
  base with its triangles, and named the scale rim radii. After the cleanup,
  the full Scrub library tests passed (809) and the SIMP workspace tests passed
  again (911, 2 ignored).
- 2027-01-01 (generator docs, solid mask skip, GUI pattern test): Fixed stale
  generator paint notes in `MAP.md`, `AGENTS.md` and `VECTOR_UVS_SPEC.md` to
  list all patterned recipes (stripes, spots, checker, scales, waves,
  chevrons) and the current partial-chart border parity. Pixel solid generator
  paint now skips the 4x4 chart sample mask work
  (`coverage_with_samples` runs only for patterned recipes). Added headless
  GUI test `generator_panel_generates_with_new_pattern`: it opens the
  Generator panel, chooses Platforms, turns Paint colors on, selects Checker,
  clicks Generate, and checks the status, one-step undo, Pixel paint mode and
  both primary and secondary recipe colours in the composite. Checks: fmt,
  clippy `-D warnings`, rustdoc `-D warnings`, focused `paint::generator`
  tests (6), new GUI test, workspace tests serial (912 passed, 0 failed, 2
  ignored), `sync-plugin.sh --check` and `plugin_package` (3).
- 2027-01-01 (generator paint tool schema): Tightened the `mesh.generate`
  `paint` schema in `crates/simp-tools/src/docs.rs`: `type` is `bool or
  object`, `properties` gives `mode` (`pixel`/`vector`), `colors` (object
  mapping the kind's recipe colour keys such as leaves, trunk and fruit to
  `#rrggbb`, described with an example and colour pattern) and `pattern` (enum
  from `GeneratorPattern::ALL`, with aliases in the description). Added the
  docs test `generator_paint_schema_accepts_bool_or_object_with_pattern_and_colour_details`.
  Rebuilt `simp`, regenerated `docs/ai`, synced plugin references. Checks:
  fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial
  (913 passed, 0 failed, 2 ignored), `sync-plugin.sh --check` and
  `plugin_package` (3).
- 2027-01-01 (skill: painted face expressions): Added the skill section
  "Painted faces that change expression" and a do-not rule: keep the eyes and
  brows painted on one host mesh, add non-geometry face-control bones parented
  to the body with compact smooth host weights, and key eye squash/curve and
  brow lift/tilt in the clips instead of adding separate eye parts or paint
  swaps. Blurbie (Scrub) verified the recipe: 64 × 32 body, 4 face bones,
  happy/angry expression checkpoints and renders. Synced `plugins/simp/`;
  `sync-plugin.sh --check` and `plugin_package` (3 passed) pass. No code or
  docs/ai command reference change.
- 2027-01-01 (plugin sync to Scrub): Copied the current `plugins/simp` tree
  (83 commands, painted-face face-control skill rule, updated generator-paint
  docs) over `Scrub Test/.claude/skills/simp`; it matches root `plugins/simp`
  byte for byte (real folder, manifests valid). Ported the painted-face
  section and do-not rule, with Pixel-only wording, to Scrub's bundled
  77-command `Scrub Test/simp/skills/simp/SKILL.md`, synced its
  `plugins/simp` with its sync script and copied the current plugin README;
  updated the plugin note in `Scrub Test/README.md`. Root and Scrub
  `sync-plugin.sh --check` and `plugin_package` (3 passed each) pass. No code
  or command reference changed.
- 2027-01-01 (Bezier draw shape): Added a cubic Bezier curve shape to the Draw tool and `mesh.draw`. Core `Shape::Bezier` takes start, two handles and end, samples the curve into 3-64 straight mesh edges (default 8) and uses the existing split path; `close: true` adds one straight closing edge to enclose a region. The app Draw branch panel has a Bezier option with a curve icon, four-click placement and a live curve preview. Updated the command schema, generated manual, AI docs, Skill and plugin references. Tests cover the cubic sampling, open and closed cuts, invalid input, registry call and the four-click UI route.
  Review simplified the change: the app uses the default 8 steps and has no extra segments control or branch-panel hook; the icon uses fixed curve points; the registry test keeps one closed call and one refusal instead of repeating core geometry cases; status wording changes only for Bezier; point-count validation runs once; the first click paints a start-to-pointer preview line; and a self-crossing shape split returns a clear refusal instead of an internal mesh error.
  Full checks passed after the Bezier shape: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (919 passed, 0 failed, 2 ignored), regenerated docs, `sync-plugin.sh --check` and `plugin_package` (3).
- 2027-01-01 (Surface Bezier prototype): Added a `simp-core` surface-curve layer separate from mesh topology. `SurfaceCurve` stores an id, one face, four cubic control points in face-local 2D and a `closed` flag; `FaceFrame` uses the face centroid, first edge `u` and `v = normal x u`, so translation, rotation and uniform scale keep local points valid. Validation requires finite points, non-zero length and sampled points inside the face polygon. `.simp` saves an optional `surface_curves` list (version stays 1, old files load with none) and load/save validate it. Added `surface.curve.add` and `surface.curve.remove` commands, undo/history support, docs metadata and manual prose. Push/pull and bevel refuse with a bake-first message in commands, live bevel preview and the GUI push/pull start; edits that change face or vertex counts or invalidate a curve also refuse. GUI Draw > Bezier now stores a surface curve on the clicked face without splitting it, Select picks a curve, Delete removes it, and the viewport draws curves using the face frame. Tests cover frames, sampling, transforms, validation, save/load, commands, push/pull/bevel refusals and the four-click draw/pick/delete UI. The Blurbie model was not present in the workspace, so tests used the cube and headless UI.
  Audit fixes: saved curve ids are kept on load (removed ids stay removed), validation samples 64 steps and checks a closed curve's closing edge, back-facing curves are hidden and not picked through the solid, GUI one-axis Size drags and drags that invalidate a curve refuse while curves exist, unused curve helpers were removed, and docs note that append commands keep existing curves. Full checks passed after the surface-curve prototype: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (931 passed, 0 failed, 2 ignored), regenerated docs, `sync-plugin.sh --check` and `plugin_package` (3).
- 2027-01-01 (Surface curve bake): Added `surface.curve.bake` using `ops::bake_curves` in `simp-core`'s `mesh::ops::draw`. The op validates all curves, samples them before any split, gives open curves whose ends sit inside a face one straight edge from each end to the nearest border point, splits each face along its curve through the existing split path, updates the mesh atomically and leaves the last split selection; the command clears all curves in the same undo step, and failure leaves the mesh, curves, selection, history, last command and revision unchanged. Document curves can now be baked, after which `mesh.push_pull` and `mesh.bevel` run again; undo restores the old mesh and curves, so the bake-first refusal returns, and redo bakes again. Simplified the shared edit helper so the curve guard runs unchanged after a bake clears the curves. Added a Model shelf Bake curves button while curves exist and a status line. Updated command schema, regenerated manual and AI docs (segment count read from the constant), Skill (86 commands), plugin references, MAP and this diary. Tests cover open edge-to-edge and interior-endpoint baked results, closed and two-curve baked results, empty and failed bake refusal atomicity, push/pull and bevel refusal before bake and success after bake, undo restoring the refusal path, redo baking, and the headless GUI shelf bake plus push/pull and bevel preview. Full checks passed: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (939 passed, 0 failed, 2 ignored), `sync-plugin.sh --check` and `plugin_package` (3).
- 2027-01-01 (Named `RiggedParts`): Replaced the 13-field `RiggedParts` tuple alias in `simp-core/src/io.rs` with a named `#[derive(Debug)]` struct with the same public fields in the same order. Updated loaders and callers in `simp-tools`, `simp-render` and `simp-app` to use named fields or destructuring, and removed the `.map(|_| ())` `expect_err` workarounds on `RiggedParts`-returning load calls.   Behavior, saved format and tests are unchanged. Full checks passed: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (936 passed, 0 failed, 2 ignored), `sync-plugin.sh --check` and `plugin_package` (3).
- 2027-01-01 (Blurbie surface-curve test): Copied Scrub's `Blurbie` shot to `shots/blurbie.simp` (kept untouched; `simp check` passed with 4144 vertices, 8264 faces and no rig or paint problems) and tested surface curves on a copy at `shots/blurbie-vein.simp`. Drew four Bezier curves around forehead vertex 1751 on faces 3503, 3375, 3500 and 3372 and saved a close camera key. GUI tests showed draw, select/pick (white highlight and status), keyboard Delete with X11 input focus, Undo restore, save/reload and Animate-mode curves following the posed forehead work. Tuning items: small dense faces and the 10 px snap pull handles to edges or coplanar neighbor faces, which fails with `the curve must stay on one face`; curves have no color, width, visibility keys or animation, so the mark is static; each curve stays on one face; the rail Delete button runs mesh delete, not curve delete. Added a software red 4 px shot curve overlay (`CurveOverlay`, `draw_curve_overlay` in `simp-render/src/shot.rs` with occlusion, surface margin and 3 unit tests) and Animate-mode curve drawing on the posed mesh in `simp-app/src/main.rs`; shared `draw_shot_surface_curves` uses one 4 px style for stills and animation frames on the posed rendered mesh and skips curves when a tessellation preview (`tessellation_level > 0`) changes the face count, with that caveat in the docs. The app viewport remains cyan. Updated `docs.rs` text, regenerated `docs/ai`, synced plugins, and rendered `shots/blurbie-vein-blast.mp4` (1280x800 H.264, 24 fps, 48 frames, 2.000 s) from blast frames 91..138. Full checks passed: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (939 passed, 0 failed, 2 ignored), regenerated docs, `sync-plugin.sh --check` and `plugin_package` (3).
- 2027-01-01 (Blurbie vein tuning): Replaced the four small forehead curves in `shots/blurbie-vein.simp` with a reference-like 3-stroke anger mark built from 43 face-local Bezier curves across 43 forehead faces (two upper hook strokes and one lower arch). Set the camera key to target `[0.05, 1.02, 0.16]`, distance 0.92 m, yaw 0.58 rad and pitch 0.52 rad for a closer, more frontal forehead view that keeps the mark visible and clear of the horn during the blast. Raised `CURVE_SHOT_WIDTH` from 4 px to 10 px and updated the manual surface-curve and shot prose to say 10 px. Rerendered the blast clip `shots/blurbie-vein-blast.mp4` (1280x800 H.264, 24 fps, 48 frames, 2.000 s) from frames 91..138.
- 2027-01-01 (Surface curve style keys): Added `SurfaceCurveStyle`, `SurfaceCurveKey` and document-wide `SurfaceCurveTrack` in `simp-core/src/curve.rs`. Keys store time, discrete `visible`, and interpolated `opacity` 0..=1, sRGB `color` and `width` 0..=1024 px; the first and last key hold outside the track and no keys use the visible opaque `#ff3746` 10 px default. Save/load stores optional `surface_curve_animation` with validation on both paths and adds `surface_curve_animation` to `RiggedParts`. `simp-tools` keeps the track in `Document`/`DocState`/undo, exposes `surface_curve_style_at`, clears keys when baking or removing the last curve, counts curve keys in `has_animation_keys`/`animation_end_time`, and adds `surface.curve.set_key` (optional merged visibility, opacity, colour and width), `surface.curve.remove_key` and `surface.curve.clear_keys`. The app previews the sampled style in Animate mode, and `CurveOverlay` now applies opacity; `simp shot` stills and animation frames sample style at the frame time. Added core tests for interpolation, step visibility, key replacement/removal and validation, io tests for style round-trip and bad key refusal, tool tests for command merging, errors, save/load, undo/redo and bake clearing, and a render test for transparent overlay. Animated `shots/blurbie-vein.simp` with keys at 0 s hidden, 4.0 s visible bright `#ff5a5a` 14 px pop, 4.125 s settled `#ff3746` 10 px, 4.75 s hold, 5.75 s opacity 0 fade end and 5.791667 s hidden. Rendered 140 frames at 24 fps and trimmed blast frames 91..138 to `shots/blurbie-vein-blast.mp4` (1280x800 H.264, 48 frames, 2.000 s); inspected frames 95, 96, 97, 98, 110, 114, 120, 126, 132, 137 and 138 to confirm hidden before impact, pop at impact, hold and fade to invisible. Review hardening: `DocFile::load_for_check` now validates `surface_curve_animation` for `simp check`, saved key times less than 0.0001 s apart are refused on load instead of silently replaced, duplicated handler time/opacity/width validation was removed so `SurfaceCurveTrack::set_key` is the single owner, and an app test checks Animate-mode curve strokes are hidden before a visible key and drawn with the sampled colour, opacity and width afterward. Docs regenerated, plugins synced; full checks passed: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (943 passed, 0 failed, 2 ignored), `sync-plugin.sh --check` and `plugin_package` (3).
- 2027-01-01 (Surface curve shot animation test): Added focused headless test `cli_shot_animation_frames_place_surface_curves_on_the_posed_mesh_and_skip_preview` in `crates/simp-app/src/main.rs`. It renders two animation frames of a cube with a top-face Bezier curve moved left then right by keyed root-bone translation under a fixed camera, projects the posed curve center with the same orbit camera, asserts each frame's red curve-pixel centroid lands within 30 px of that posed placement and more than 100 px away from the rest placement and that the two frames move the curve more than 250 px apart, then enables a level-1 tessellation preview (more faces than the cage), rerenders the two frames, asserts the preview frames still show bright rendered mesh pixels, and asserts no red curve pixels appear because shot curves skip when face counts differ.
- 2027-01-01 (Surface curve key shelf controls): Added an Animate shelf row, shown while surface curves exist, with `Curve visible` checkbox, `Curve opacity` (0..=1), `Curve width` (0..=1024 px), `Curve colour` picker and hex readout, `Set Curve Key`, `Remove Curve Key`, `Clear Curve Keys` and a `curve: N keys` count. The app keeps a `CurveKeyDraft` loaded from `surface_curve_style_at(animation_time)` whenever the playhead or keyed track changes; manual edits stay until keyed, preview live in the Animate viewport, and pause playback so the advancing playhead does not replace the draft. Set sends all four fields through `surface.curve.set_key` at the playhead with a detailed status using `1 key` or `N keys`. Remove is enabled within 0.05 s of a key, Clear is enabled when keys exist, and curve key commands now resync the timeline and preview. Updated the tool manual prose, skill docs, generated `docs/ai`, plugin sync, MAP and this diary. Added headless GUI test `animate_shelf_sets_removes_and_clears_surface_curve_style_keys` covering the shelf hits, visibility/opacity/width/colour draft edits, playback pause on visibility and opacity edits, live draft preview before keying, two keys at 0 s and 1 s, draft resync when scrubbing, Remove and Clear, plus draft reset to default. Full checks passed: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (945 passed, 0 failed, 2 ignored), docs regeneration, `sync-plugin.sh --check` and `plugin_package` (3).
- Per-curve surface curve colour and width (2027-01-01): `SurfaceCurve` now carries its own `color` (default `#ff3746`) and `width` (default 4 px, validated 0..=1024 px). `surface.curve.add` accepts optional `color`/`width`, and `surface.curve.set_style` edits one curve by id with undo. `.simp` saves both fields with old-file defaults; `simp check` validates width. When `surface_curve_animation` has no keys, shots and the Animate preview draw each curve in its own colour and width; non-empty style keys keep overriding every curve (Blurbie's pop-in/fade still works). With no keys, the Animate shelf draft starts from the selected or first curve's own style so shelf, viewport and Set Curve Key agree. Updated `shots/blurbie-vein.simp` so all 43 vein curves carry `#ff3746` and 10 px, preserving its keys. Updated docs, skill (90 commands), generated `docs/ai`, plugin sync, MAP and this diary. Tests cover core validation, old/new save-load defaults, add/set_style/undo and style override, per-curve shot pixel widths/colours, Animate per-curve preview and shelf fallback. Full checks passed: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (949 passed, 0 failed, 2 ignored), `simp check shots/blurbie-vein.simp`, `simp docs --out docs/ai`, `sync-plugin.sh --check` and `plugin_package` (3).
- Auto-mesh (2027-01-01): Added `mesh.auto_mesh` with `ops::auto_mesh` in `simp-core` and `Document::preview_auto_mesh` in `simp-tools`. It merges selected pieces with inset openings on the closest facing faces and a quad/triangle tube, Taubin-smooths new joint vertices (default 2 of 1..=8 passes), supports `quads`/`tris` preference, bridge distance 0.001..=10 m (default 0.25), preserves unselected pieces and refuses surface curves. In the app, adding an object from the Model shelf, first-run start screen or Generator panel switches Selection Mode to Object; right-clicking a viewport with two or more selected pieces shows Auto-mesh, opening a modal with live preview, bridge distance, Smooth joins, smoothing iterations, Tris/Quads, Apply Auto-mesh and Cancel (Escape/backdrop). Preview replaces the document and paint mesh, adds no undo step, and blocks save/export/autosave; Apply is one undo step. Updated command docs/manual, skill (91 commands), regenerated `docs/ai`, synced plugins, MAP and this diary. Audit follow-up fixed loop rotation alignment for shifted/rotated cubes, touching/overlapping recessed opening support, non-facing fallback (cube+plane), n-gon triangulation for Quads output, Generator Object mode and Paint-mode preview precedence, and added tests for shifted/rotated/touching cubes, cylinder ngons, paint preview, Escape cancel and Generator selection mode. Full checks passed: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (953 passed, 0 failed, 2 ignored), `simp check shots/blurbie-vein.simp`, `simp docs --out docs/ai`, `sync-plugin.sh --check` and `plugin_package` (3).
- Surface curve timeline key dots (2027-01-01): Added a violet surface curve style key lane below bone and hair keys on the Animate timeline. Curve style keys draw as dots, hover shows `key curve: T s`, clicking jumps to the key time and dragging retimes with snapping. Added `SurfaceCurveTrack::move_key` and the `surface.curve.move_key` command (`from`/`to`, nearest key within 0.05 s, replaces target within 0.0001 s, one undo step); undo/redo history comparison and timeline sync now include the surface curve track, and Escape cancels a live curve drag and restores it. Timeline height is 64 px desktop and 80 px compact. Updated docs, generated `docs/ai`, skill (92 commands), synced plugins, MAP and this diary. Hidden or zero-opacity curve keys draw as hollow violet rings so they remain distinguishable from visible solid dots. Tests cover core move/replace/error, tools command move/undo/error, timeline dots at both key times, hollow ring for a hidden key, hover label, click jump, snapped drag with style preservation, compact three-row lane layout and drag-onto-existing-key replacement, undo and Escape cancel. Full checks passed: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (956 passed, 0 failed, 2 ignored), `simp check shots/blurbie-vein.simp`, `simp docs --out docs/ai`, `sync-plugin.sh --check` and `plugin_package` (3).
- Model shelf curve style controls (2027-01-01): Picking a surface curve in Model mode shows `Curve width` and `Curve colour` controls plus a `curve N` label and hex readout in the Model shelf. A live `CurveStyleEdit` snapshot previews width drags and colour picker changes on `doc.surface_curves` without history; finishing a drag or closing the picker commits one `surface.curve.set_style` undo step (typed edits also commit once). Escape, tool/mode changes and undo cancel a live preview, Bake and Delete commit it before running, and selecting another curve commits the old edit. The picked curve draws its own colour and width faithfully with white endpoint handles instead of a wider halo, while other curves keep the cyan editable preview; picking a curve and adding a Bezier now mention the shelf controls in status. Tests cover click-pick discovery, hidden controls before pick, width typing and multi-frame drag with undo/redo, two colour-picker channel edits as one popup-session undo step, other curves unchanged, Escape closing the picker, and 720x480/390x844 shelf fit. Updated manual prose, skill, generated `docs/ai`, plugin sync, MAP and this diary. Full checks passed: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (958 passed, 0 failed, 2 ignored), `simp check shots/blurbie-vein.simp`, `simp docs --out docs/ai`, `sync-plugin.sh --check` and `plugin_package` (3).
- Export paint choice (2027-01-01): Added a Vector paint choice to the Export dialog (`Baked UVs` / `Keep Poly Shapes`) for vector-painted documents. `Baked UVs` (default, remembered when the dialog reopens) keeps Export GLB/OBJ/card enabled with fixed-resolution baked PNG maps and disables Export Vector UVs with a hint. `Keep Poly Shapes` requires unwrapped Vector paint, disables Export GLB/OBJ/card with hints (the card keeps only flat mesh colour and hair, so it cannot keep shapes) and enables Export Vector UVs (`io.export_vector_uvs`) for editable SVG layer shapes, `vector.json` and preview. Hints and descriptions cover every state; no backend command change was needed because the two existing export paths implement the two choices. Updated manual prose, skill, README, VECTOR_UVS_SPEC, BACKLOG, AGENTS, generated `docs/ai`, plugin sync, MAP and this diary. Audit follow-up made the mode exclusive in both directions, corrected the card/bake-size wording, and had headless app tests cover both paths: `export_vector_paint_option_switches_between_baked_uvs_and_poly_shapes` (labels, disabled hints, exclusive buttons, mode persistence, Baked GLB with embedded 64 px PNGs) and `export_vector_uvs_button_hint_picker_and_warning_flow` (selects Keep Poly Shapes and writes SVG layers). Full checks passed: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (959 passed, 0 failed, 2 ignored), `simp check shots/blurbie-vein.simp`, `simp docs --out docs/ai`, `sync-plugin.sh --check` and `plugin_package` (3).
- Export dialog compact layout (2027-01-01): A live Xvfb check of the Export dialog at desktop (1280×800), 720×480 and 390×844 found clipping from the fixed 580 px modal width and tall content. The dialog now sizes to the window width and height, wraps in a vertical `ScrollArea` fallback, shrinks card previews at short heights and narrow widths, stacks the worst-angle check below the previews below 555 px, and keeps preview titles at least 132 px wide while the preview boxes shrink. Visually rechecked both `Baked UVs` and `Keep Poly Shapes` at all three sizes with no clipped controls or text. Added `export_dialog_fits_at_compact_sizes_with_vector_paint_choice` covering both choices at 720×480 and 390×844, button non-overlap, and the short-window scroll fallback; updated VECTOR_UVS_SPEC, MAP, AGENTS and BACKLOG.
- Model shelf curve style cleanup (2027-01-01): Simplified the Model shelf curve style live edit state: `CurveStyleEdit` now keeps only the curve id, the `SurfaceCurves` snapshot and the colour-picker flag; the final colour and width are read from the document at commit instead of duplicated in state. Merged the separate begin/preview helpers into `edit_picked_curve_style`, simplified the shelf commit condition, shortened the curve style test with local `in_shelf` and `style` helpers, and reduced the compact shelf fit test to one loop using a shared `add_test_curve` helper and full hit bounds. Added direct checks for moving a live edit to another curve and cancelling it.
- Animate shelf curve key readout (2027-01-01): Added a compact fixed-height `Curve key readout` label under the curve style controls when surface curves exist. It shows the hovered surface curve key's time and style (`visible`/`hidden`, opacity, width and `#rrggbb` colour), or the selected curve key's values after the pointer leaves; with neither it says `curve key: hover or select a key`. Clicking a timeline curve key selects it, blank timeline clicks, markers and other key tracks clear the selection, dragging updates the selected time, Set Curve Key selects the key, history sync prunes stale selections and document reset clears both selected and hovered state. The timeline hint now mentions the shelf readout. Added headless tests `animate_shelf_reads_selected_and_hovered_surface_curve_key_styles` (empty, hover, leave, click-select, hover precedence, restyle via Set, blank-click clear) and `curve_key_readout_fits_compact_shelves` (hover and selected text and hit rects inside the shelf and screen at 720×480 and 390×844). A live Xvfb/GL check at 1280×800 confirmed the hover readout `hovered key 1.00 s: visible, opacity 0.75, width 12.0 px, #c86432` sits in the Animate shelf without clipping. Full checks passed: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (975 passed, 0 failed, 2 ignored), `simp check shots/blurbie-vein.simp`, `simp docs --out docs/ai`, `sync-plugin.sh --check` and `plugin_package` (3).
- Animate shelf curve key readout audit follow-up (2027-01-01): Centralized stale selection cleanup in `prune_curve_key_selection`, called after every successful command so curve removal, baking and cleared style tracks drop a stale selected key time; moved the 0.0001 s key-match tolerance to `SURFACE_CURVE_KEY_TIME_EPSILON` in `simp-core` and reused it in the app and readout. The readout now follows the live shelf draft style while the selected or hovered key is at the playhead being edited, and its hover hint includes the full readout text for narrow truncation. Added assertions for drag/cancel/undo/Remove/Clear selection transitions, `curve_key_selection_clears_when_curves_are_removed_or_baked`, and longest-value fit (`600.00 s`, `1024.0 px`, `#ffffff`) at 720×480 and 390×844. Full checks passed: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (976 passed, 0 failed, 2 ignored), `simp check shots/blurbie-vein.simp`, `simp docs --out docs/ai`, `sync-plugin.sh --check` and `plugin_package` (3).
- Floor grid fade (2027-01-01): Investigated the apparent floor grid distortion with Xvfb/GL captures across orbit, pitch, zoom and below-floor views. The grid lines and projection were straight; the cause was `fs_line` fading by circular `length(world_pos.xz)` over 6..12 m while the grid is a 10 m square. Corners (radius 14.1 m) vanished early and axis edges ended abruptly while still partly visible, so zooming out turned the grid into an oval/bowl patch. Changed the shader to fade by square edge distance `max(abs(x), abs(z))` from `GRID_FADE_START = 8.0` to `GRID_HALF = 10.0`, passed in `globals.params.z/w` by the grid uniform. Added headless viewport test `grid_fade_follows_square_edge_not_circle`, which checks that a corner intersection and edge midpoint at the same 9 m square distance stay visible. Rechecked default, zoomed-out and below-floor Xvfb/GL views: the grid now fades to zero at a square boundary with straight edges. Updated MAP and this diary. Full checks passed: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (977 passed, 0 failed, 2 ignored), `simp check shots/blurbie-vein.simp`, `simp docs --out docs/ai`, `sync-plugin.sh --check` and `plugin_package` (3).
- Floor grid fade audit follow-up (2027-01-01): Updated the Rust `Globals.params` comment to match the shader's grid fade range, and tightened `grid_fade_follows_square_edge_not_circle` to require corner and edge brightness to stay within a factor of two and the 10 m edge line to blend back to the background. Full checks passed: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (977 passed, 0 failed, 2 ignored), `simp check shots/blurbie-vein.simp`, `simp docs --out docs/ai`, `sync-plugin.sh --check` and `plugin_package` (3).
- AppImage rebuild for manual review (2027-01-01): Ran `./packaging/build-appimage.sh` from the current working tree. The first review showed a banded/missing floor grid under Vulkan (reproduced with the AppImage and debug build under host lavapipe; GL was fine), caused by Lavapipe mis-rasterizing `LineList` segments that cross the view frustum. Fixed `crates/simp-render/src/viewport.rs`: grid segments are now clipped on the CPU to all six clip-space frustum planes each frame (`clip_grid_line`) and uploaded to the grid vertex buffer before drawing; the square-edge fade shader is unchanged. Added unit test `clipped_grid_lines_stay_inside_frustum` and GPU test `grid_is_visible_across_the_floor_with_default_camera`. Viewed host Xvfb GL and Vulkan GUI screenshots plus the Ubuntu 22.04 screenshot: all show the full floor grid. Repacked the final AppImage: `dist/SIMP-0.1.0-x86_64.AppImage` is 9,210,360 bytes, sha256 `ac203f1261de5285844d5c174f8b8d95a60f9bacdd6a91b151f738ccb9f06692`, with `.sha256` and recopied `dist/README.md`. Verified checksum OK, `desktop-file-validate` OK, direct FUSE and `APPIMAGE_EXTRACT_AND_RUN=1` `--version` (`simp 0.1.0`), clean-env CLI `run`/`check`/`shot` (1280×800 PNG), MCP `list_commands` (92 commands, byte-identical to the debug build), and isolated Xvfb GL and Vulkan GUI runs. `./packaging/check-ubuntu2204.sh` had a stale hardcoded 166 command-id check; changed it to compute the expected count from `docs/ai/TOOLS.json` (184 for 92 commands) and pass it into the rootfs run. It passes on Ubuntu 22.04.5 (libc6 2.35, Xvfb, Mesa lavapipe Vulkan; CLI, MCP and GUI calls passed; `target/ubuntu2204-check.png` updated and viewed). Ubuntu 22.04 prints harmless weak `GLIBC_2.39` loader warnings from Rust std `pidfd_*` weak symbols; commands run and exit 0. Full checks passed: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (979 passed, 0 failed, 2 ignored), `simp check shots/blurbie-vein.simp`, `simp docs --out docs/ai`, `sync-plugin.sh --check` and `plugin_package` (3). Updated `MAP.md`.
- AppImage follow-up review (2027-01-01): Reviewed the CPU grid clipping, its tests and the Ubuntu check script. Removed the redundant `grid_vertex_count` field (the render pass now reads the clipped grid length directly), extracted shared `pixel_sum`/`project_pixel`/`grid_brightness` test helpers for the two grid tests, renamed the clip depth epsilon for clarity, and dropped an unneeded `tr` from `check-ubuntu2204.sh`. Reran full checks: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (979 passed, 0 failed, 2 ignored), `simp check shots/blurbie-vein.simp`, `simp docs --out docs/ai`, `sync-plugin.sh --check` and `plugin_package` (3). Rebuilt the AppImage (`dist/SIMP-0.1.0-x86_64.AppImage`, 9,210,360 bytes, sha256 `e56068e8c9a1d8e8e760ae9a371293cd040eb5c553cb26596aa7d56d27fc86de`), checked its checksum/version/CLI and Vulkan Xvfb screenshot, and reran `./packaging/check-ubuntu2204.sh`: passed and the updated `target/ubuntu2204-check.png` shows the complete floor grid. Updated `MAP.md`.
- 2027-01-02 (Release 0.1.1 build and checks): Bumped `Cargo.toml`, all five workspace packages in `Cargo.lock`, both plugin manifests and current-version docs to `0.1.1`; refreshed the plugin README AppImage note and copied packaging READMEs to `dist/`. Checks passed: fmt, clippy `-D warnings`, rustdoc `-D warnings`, workspace tests serial (979 passed, 0 failed, 2 ignored), `sync-plugin.sh --check`, `plugin_package` (3), `simp --version` (`simp 0.1.1`), `simp check shots/blurbie-vein.simp`, and `packaging/check-ubuntu2204.sh` (Ubuntu 22.04.5 CLI/MCP/GUI). Built `dist/SIMP-0.1.1-windows-x86_64.exe` (22,655,488 bytes, sha256 `13230b868d5da0cbc89e9417bef73d16a3087c39b0b8cd9196b59d31a0af1cf5`) with only Windows system DLL imports; tested under Lutris Wine-GE 8-26 with Xvfb and lavapipe (`--version`, `--help`, `cmd`, `run`, `check`, `mcp`, headless `shot`, and GUI `--open --frames 8 --shot --ui-shot`, 12 frames 29 fps `wgpu Vulkan`). A fresh `wineboot -u` prefix stalled at the update dialog, so the prefix was reused after a 20 s boot. Built `dist/SIMP-0.1.1-x86_64.AppImage` (9,218,552 bytes, sha256 `919ecb2c1be2032e8561db8f488605143f1d370c0fcdc28cfe2e12b191a48f26`): checksum OK, `--version` `simp 0.1.1`, `check shots/blurbie-vein.simp` OK. Built `dist/web/` (9 public files, 13.49 MiB, wasm 13,946,389 bytes); `build-web.sh` checks OK. Audit found `packaging/smoke-web.py` stale after the timeline height change; updated desktop timeline/preset and compact landscape/portrait panel, Reset Pose and marker coordinates. Full `smoke-web.py` passed locally (173 s).
- 2027-01-02 (GitHub release v0.1.1): Committed release changes as `6e25f16` (`Release SIMP 0.1.1`) and pushed `main` and tag `v0.1.1` to `https://github.com/pyrestriker/simp`. Published public latest release `v0.1.1` at https://github.com/pyrestriker/simp/releases/tag/v0.1.1 (not draft or prerelease) with `SIMP-0.1.1-x86_64.AppImage` (9,218,552 bytes, sha256 `919ecb2c1be2032e8561db8f488605143f1d370c0fcdc28cfe2e12b191a48f26`), `SIMP-0.1.1-windows-x86_64.exe` (22,655,488 bytes, sha256 `13230b868d5da0cbc89e9417bef73d16a3087c39b0b8cd9196b59d31a0af1cf5`), `SIMP-0.1.1-plugin.zip` (92,136 bytes, sha256 `8a9bb4a7b0a328f0d71d3835bc28abf9568d9e18b13462ff62d0bd6d4ba56ba8`, 29 files top-level `simp/`, extracted copy matches `plugins/simp`) and `SIMP-0.1.1-source.tar.gz` (2,215,180 bytes, sha256 `00fc3cb7ec075b28c19825740600f2962e9c2c798bba7e4f2c076152f38e49b8`, 313 tracked files top-level `SIMP-0.1.1/`, no `dist/` or `target/`). Downloaded all four release assets and matched the local digests.
- 2027-01-02 (Preview web update v0.1.1): Deployed `dist/web` to the existing Preview with manifest `freebuff-site.json`, requestId `simp-web-20270102-preview-v0-1-1`, operation `8707c512-3569-4559-b050-b6ddaa338b83` (completed `2027-01-02T03:05:14.683Z`); inspect shows `published: true`, deployed_at `2027-01-02T03:05:14.670Z`, URL https://simp-browser-demo-qc2cik-preview.freebuff.site. Production remains unpublished. `check-web-live.py` passed (HTML, WASM 13,946,389 bytes SHA-256 `935275a05d8e057d0d15e16f7bb947aa04876a61bc149680bb17ecb6ee7c2046`, and 6 other files match `dist/web` with deployment headers). Full `smoke-web.py --url https://simp-browser-demo-qc2cik-preview.freebuff.site --timeout 20` passed in 215 s.
