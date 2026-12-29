#!/usr/bin/env python3
"""Compatibility shim: LPM scripts run through the project runner.

The upstream bl.py launched Blender directly and did not inject the project's
vendored numpy or refuse Cycles. This shim delegates to tools/lpm_run.py so
there is one runner with one set of rules.

    python scripts/bl.py --script my_recipe.py -- --out ...
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
RUNNER = os.path.join(ROOT, "tools", "lpm_run.py")

if not os.path.exists(RUNNER):
    sys.exit(f"Project runner not found at {RUNNER}; run from the SCRUB repo.")
os.execv(sys.executable, [sys.executable, RUNNER, *sys.argv[1:]])
