# Example recipes

`project_gladius.py` is the runnable project example. It builds the 0.65 m
gladius from primitives, checks the 1,200-triangle budget, saves
`_work/lpm/gladius/SM_Gladius.blend`, and stops. The web material and GLB are
made by `project_web.py` (see `../PROJECT.md`); it does not call the Unity
exporter.

`project_buoy.py` is the game-shipping example: a 278-triangle, 1.07 m harbour
buoy. It follows the same `.blend` → `project_web.py` → GLB path, then the GLB is
registered in `tools/build_assets.py` and folded into `game.glb`. The complete
workflow is [`docs/lpm-shipping.md`](../../../docs/lpm-shipping.md).

The other upstream recipes are in `../_upstream-not-used/examples/`. They end in
the upstream `lpm.export_unity(...)` line; the Unity exporter is renamed and
disabled in this copy, so they are construction references only. Keep their part lists, proportions, palette
calls and deformers; replace the final export with `lpm.save(...)` and run the
project bridge. Do not copy the Unity export line into a project recipe.
