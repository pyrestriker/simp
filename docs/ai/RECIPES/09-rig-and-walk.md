# 09 — Rig and walk

Generate a high-poly biped (seed 3, 1 m), auto-build a skeleton, compute
distance weights, apply the built-in walk preset and evaluate it at 0.5 s.
Save the rigged, posed document with `--doc`; skinned GLB clips are not part
of the export surface yet.

## Script

The same script is in `09-rig-and-walk.json`.

```json
{
  "version": 1,
  "commands": [
    {
      "id": "mesh.generate",
      "kind": "biped",
      "seed": 3,
      "size": 1.0,
      "poly": "high"
    },
    {
      "id": "rig.auto_bone"
    },
    {
      "id": "rig.distance_weights",
      "power": 4.0
    },
    {
      "id": "anim.add_preset",
      "preset": "walk",
      "time": 0.0
    },
    {
      "id": "rig.evaluate",
      "time": 0.5
    }
  ]
}
```

## Run it

With `simp` on PATH, from this folder:

```sh
simp run 09-rig-and-walk.json --doc /tmp/walking-biped.simp --json
simp check /tmp/walking-biped.simp --json
```

## Expected result

- Mesh: biped with `"poly": "high"`: 416 verts, 704 faces, 784 mesh
  triangles, closed and manifold. Low poly with the same seed and size uses
  fewer sides and one fewer ellipsoid subdivision; the overall silhouette
  stays the same.
- Rig: `rig.auto_bone` builds 12 bones along the body and limbs;
  `rig.distance_weights` with power 4.0 weights every vertex, 0 unweighted
  verts and 0 bad weight sums.
- Animation: `anim.add_preset` with `"preset": "walk"` keys the bones;
  `rig.evaluate` at 0.5 s poses the skinned mesh mid-stride.
- Pose: evaluating at 0 s and 0.5 s gives different bone poses; the rig,
  weights, keyed paths and pose save inside `/tmp/walking-biped.simp`.

## Check it

- `simp check` exits 0 with `rig 12 bones, 416 weighted verts, 0 unweighted
  verts, 0 bad weight sums, 0 rig problems`.
- Presets are `idle`, `walk`, `run`, `talk` and `wave`. `rig.evaluate` is
  deterministic for a given time; `rig.set_key` and `rig.pose` override any
  bone.
- Use `"poly": "low"` for a cheaper game mesh (same script, one parameter
  change); use high poly for close-ups and baking.
- Skinned GLB export and animation clips are not built yet: `io.export`
  writes the rest-pose mesh without `JOINTS_0`, `WEIGHTS_0` or clips. Keep
  the `.simp` file for rigged work.
