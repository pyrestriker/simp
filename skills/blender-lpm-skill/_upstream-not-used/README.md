# Upstream scripts not used in this project

These files come from the upstream LPM skill for provenance and reference only.
They are **not** on the project path and must not be run here.

- `make_turnaround.py`, `multiview_to_mesh.py`, `hy3d_local_mv.py`,
  `gen_to_lowpoly.py` — fal.ai / local Hunyuan / generated-mesh pipelines. This
  project builds from primitives and only uses cloud AI for code and text, not
  3D generation.
- `bake_registered.py`, `project_views_bake.py`, `pbr_from_basecolor.py`,
  `atlas_from_views.py`, `render_ref_views.py`, `render_n_views.py`,
  `render_unlit_views.py`, `find_view.py`, `calibrate_elevation.py` — bake,
  reference-view and Cycles render helpers. New work is EEVEE only.
- `hull_prep.py`, `hull_n_views.py`, `hull_to_lowpoly.py`, `exact_hull.py`,
  `shape_from_views.py`, `register_views.py`, `score_views.py`,
  `gltf_pbr_to_unity.py`, `wire_pbr_export.py` — image-to-mesh/Unity conversion
  paths, not the primitive recipe path.
- `references/reference-to-lowpoly.md`, `references/export-unity.md` — the
  upstream reference-to-mesh and Unity delivery instructions.

If a task seems to need one of these, stop and use the supported path in
`PROJECT.md` (build from primitives with `lpm.py`, render with EEVEE, export
GLB with `project_web.py`). Do not copy them back into `scripts/`.

- `examples/` — upstream recipes that end in the Unity exporter; construction
  reference only. The runnable project example is `../../examples/project_gladius.py`.
