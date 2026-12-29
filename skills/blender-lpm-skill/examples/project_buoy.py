"""Project buoy: a 1.07 m harbour marker, 800-triangle prop budget.

This is the minimal end-to-end example for shipping an LPM prop in SCRUB:
build this recipe, pass it through the web/material bridge, register the GLB
in `tools/build_assets.py` (`LPM_SHIPS`), and rebuild `game.glb`.

Run from the project root:
    python3 tools/lpm_run.py --script skills/blender-lpm-skill/examples/project_buoy.py
Then:
    python3 tools/lpm_run.py --script skills/blender-lpm-skill/project_web.py -- \\
      --input _work/lpm/buoy/SM_LPM_Buoy.blend --object SM_LPM_Buoy \\
      --out assets/lpm/prop_lpm_buoy.glb \\
      --save _work/lpm/buoy/SM_LPM_Buoy.web.blend
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
sys.path.insert(0, os.path.join(HERE, "..", "scripts"))
import lpm  # noqa: E402

lpm.reset()
P = lpm.Palette([
    ("buoy_red", "#c44332", 0.0, 0.60),
    ("buoy_cream", "#e8ddc1", 0.0, 0.72),
    ("buoy_iron", "#3b3f45", 0.85, 0.42),
    ("buoy_amber", "#ffd166", 0.0, 0.30),
])

# The buoy is one tapered lathe body, a raised cream belt, an iron foot and a
# small amber beacon. Everything is a primitive, so the whole prop stays well
# under the 800-triangle class target.
foot = lpm.prism("foot", 12, 0.34, 0.10, at=(0, 0, 0), color=P["buoy_iron"],
                 radius_top=0.29)
body = lpm.lathe(
    "body",
    [(0.29, 0.10), (0.30, 0.16), (0.26, 0.56), (0.18, 0.78), (0.18, 0.86)],
    segments=12, color=P["buoy_red"],
)
belt = lpm.lathe(
    "belt",
    [(0.312, 0.28), (0.312, 0.40)],
    segments=12, color=P["buoy_cream"],
)
cap = lpm.lathe(
    "cap",
    [(0.18, 0.86), (0.12, 0.96), (0.00, 1.00)],
    segments=12, color=P["buoy_red"],
)
beacon = lpm.prism("beacon", 8, 0.065, 0.07, at=(0, 0, 1.00),
                   color=P["buoy_amber"], radius_top=0.045)

buoy = lpm.finish("SM_LPM_Buoy", [foot, body, belt, cap, beacon], P, budget=800)
out = os.path.join(ROOT, "_work", "lpm", "buoy", "SM_LPM_Buoy.blend")
lpm.save(out)
print("##JSON##" + json.dumps(lpm.report(buoy)))
print("SAVED " + out)
