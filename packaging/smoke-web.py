#!/usr/bin/env python3
"""Repeatable browser smoke test for dist/web through Firefox Marionette.

The script serves dist/web on a private localhost port, starts its own Xvfb
display and Firefox profile, and drives the page with the Marionette protocol.
Pass --url URL to check an already running site instead of serving dist/web.
The compact touch checks need a build with the compact layout; a Preview
published before that layout existed does not pass them.
It checks Open through a file handle, Save overwriting that handle, Save As
switching the handle, cancelled Save As/Open and failed Open/read keeping the
old handle, failed Save and Save As writes aborting and keeping it for retry,
edit and Open during a slow save, rejecting Open/Save pickers falling back to
the file input or a download, the hidden file input Open and Save/Save As
download fallback with the picker APIs removed, the page's browser-demo and
Release-version note, the Settings-menu "Icons only for selection buttons"
checkbox surviving a reload, the Generator category and type menus choosing a
Release-only kind and focusing the Generator panel, browser Random and Auto
random seed additions (including repeating a visible seed on an additive
model), browser Fish and Octopus generation, the browser Paint unwrap, UV Editor,
Generator Vector paint and Paint-mode Vector Shape/Gradient/Brush render checks
(with Select move and Erase removal), the fixed Delete key
(the Settings Del row hint and deleting a selected face with the Del key), the
Cloth and Hair rail tools in the new layout (Cloth shelf and open-shell
conversion; Hair shelf, growth and Clear hair), Animate tools (timeline scrub
applying rotation keys, dragging a timeline key dot with snapping and a held
moving-key label, Move Bone posing the skinned mesh, connected Add Bone,
and Edit Bone drag cancellation with a mode-switch key or rail click restoring
the rest bone; the Animate right panel opened with N and scrolled to the Rig
section shows the 2-bone rest pose with X/Y/Z 0 degree fields and saves the
unchanged rest rig and identity pose), the compact portrait (390x844) and
landscape (844x390) touch layouts (exact viewport and full-viewport canvas,
coarse touch input, touch timeline scrubbing, touch scrollbar drags exposing
Reset Pose, touch timeline key dragging to 1.5 s, and Animate timeline marker
touch checks: add Start/Stop markers, drag a flag to snap to a 24 fps frame,
use Marker -1f/+1f, and cancel a held flag drag with Escape), and browser work recovery:
unsaved changes saved to IndexedDB, reload and Restore, Discard removing the
copy with a further reload keeping it removed, immediate recovery flushes when
the page is hidden, reloaded or its tab is closed right after an edit, a
painted ZIP model flushed by reload and restored with its texture, an old
localStorage recovery copy moving to IndexedDB, and a 6 MiB raw copy plus
legacy precedence and urgent ordering through the real IndexedDB bridge.

Firefox does not implement showOpenFilePicker/showSaveFilePicker, so the script
installs small in-page stand-ins that keep file bytes in memory. No real file
is written or read by the browser, and the user's desktop is not touched.
The Firefox profile enables touch events and coarse-pointer capability, and a
chrome stylesheet lowers the minimum window width so the compact touch checks
can set exact 390x844 and 844x390 inner viewports.
"""

import argparse
import base64
from datetime import datetime
import functools
import http.server
import io
import json
import math
import os
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SETTINGS_KEY = "simp.settings.v1"
RECOVERY_DB_NAME = "simp"
RECOVERY_STORE = "recovery"
RECOVERY_RECORD_KEY = "current"
LEGACY_RECOVERY_KEY = "simp.recovery.v1"

# A small valid .simp document (one cube) used for the Open fixture. The app
# rewrites it in its own JSON formatting when Save runs.
CUBE_DOC = {
    "format": "simp",
    "version": 1,
    "positions": [
        [-0.5, -0.5, 0.5],
        [0.5, -0.5, 0.5],
        [0.5, 0.5, 0.5],
        [-0.5, 0.5, 0.5],
        [-0.5, -0.5, -0.5],
        [0.5, -0.5, -0.5],
        [0.5, 0.5, -0.5],
        [-0.5, 0.5, -0.5],
    ],
    "faces": [
        [0, 1, 2, 3],
        [5, 4, 7, 6],
        [4, 0, 3, 7],
        [1, 5, 6, 2],
        [3, 2, 6, 7],
        [4, 5, 1, 0],
    ],
    "selection": {"mode": "vert", "verts": [], "edges": [], "faces": []},
    "hair": {
        "settings": {
            "count": 256,
            "segments": 5,
            "length": 0.2,
            "width": 0.008,
            "curl": 0.0,
            "seed": 0,
            "color": [59, 42, 30],
            "roughness": 0.6,
        },
        "guides": [],
    },
    "shade_angle_deg": 30.0,
    "tessellation_level": 0,
    "tessellation_target": "whole",
}

# A painted 64px cube saved as a stored ZIP (doc.json, meta.json, preview.png,
# tex/base/0.png), built with the native app and minified JSON. Used to check
# that painted ZIP recovery keeps its texture through IndexedDB.
PAINTED_CUBE_ZIP_B64 = """
UEsDBBQAAAAAAAAAIQAOoKmkZwcAAGcHAAAIAAAAZG9jLmpzb257ImZvcm1hdCI6InNpbXAiLCJ2
ZXJzaW9uIjoxLCJwb3NpdGlvbnMiOltbLTAuNSwtMC41LDAuNV0sWzAuNSwtMC41LDAuNV0sWzAu
NSwwLjUsMC41XSxbLTAuNSwwLjUsMC41XSxbLTAuNSwtMC41LC0wLjVdLFswLjUsLTAuNSwtMC41
XSxbMC41LDAuNSwtMC41XSxbLTAuNSwwLjUsLTAuNV1dLCJmYWNlcyI6W1swLDEsMiwzXSxbNSw0
LDcsNl0sWzQsMCwzLDddLFsxLDUsNiwyXSxbMywyLDYsN10sWzQsNSwxLDBdXSwic2VsZWN0aW9u
Ijp7Im1vZGUiOiJ2ZXJ0IiwidmVydHMiOltdLCJlZGdlcyI6W10sImZhY2VzIjpbXX0sImhhaXIi
Onsic2V0dGluZ3MiOnsiY291bnQiOjI1Niwic2VnbWVudHMiOjUsImxlbmd0aCI6MC4yLCJ3aWR0
aCI6MC4wMDgsImN1cmwiOjAuMCwic2VlZCI6MCwiY29sb3IiOls1OSw0MiwzMF0sInJvdWdobmVz
cyI6MC42fSwiZ3VpZGVzIjpbXX0sInNoYWRlX2FuZ2xlX2RlZyI6MzAuMCwidGVzc2VsbGF0aW9u
X2xldmVsIjowLCJ0ZXNzZWxsYXRpb25fdGFyZ2V0Ijoid2hvbGUiLCJwYWludCI6eyJyZXNvbHV0
aW9uIjo2NCwidXYiOnsiZmFjZXMiOltbWzAuOTk0MTg2MDQsMC45OTEzNzkzXSxbMC45OTQxODYw
NCwwLjU2MDM0NDhdLFswLjcwMzQ4ODM1LDAuNTYwMzQ0OF0sWzAuNzAzNDg4MzUsMC45OTEzNzkz
XV0sW1swLjAwNTgxMzk1MzUsMC40Mzk2NTUxOF0sWzAuMjk2NTExNjIsMC40Mzk2NTUxOF0sWzAu
Mjk2NTExNjIsMC4wMDg2MjA2OV0sWzAuMDA1ODEzOTUzNSwwLjAwODYyMDY5XV0sW1swLjk5NDE4
NjA0LDAuMDA4NjIwNjldLFswLjcwMzQ4ODM1LDAuMDA4NjIwNjldLFswLjcwMzQ4ODM1LDAuNDM5
NjU1MThdLFswLjk5NDE4NjA0LDAuNDM5NjU1MThdXSxbWzAuMDA1ODEzOTUzNSwwLjk1Njg5NjU0
XSxbMC4yOTY1MTE2MiwwLjk1Njg5NjU0XSxbMC4yOTY1MTE2MiwwLjUyNTg2MjFdLFswLjAwNTgx
Mzk1MzUsMC41MjU4NjIxXV0sW1swLjY0NTM0ODg1LDAuMDA4NjIwNjldLFswLjM1NDY1MTE1LDAu
MDA4NjIwNjldLFswLjM1NDY1MTE1LDAuNDM5NjU1MThdLFswLjY0NTM0ODg1LDAuNDM5NjU1MThd
XSxbWzAuMzU0NjUxMTUsMC45NTY4OTY1NF0sWzAuNjQ1MzQ4ODUsMC45NTY4OTY1NF0sWzAuNjQ1
MzQ4ODUsMC41MjU4NjIxXSxbMC4zNTQ2NTExNSwwLjUyNTg2MjFdXV0sImNvcm5lcl92ZXJ0cyI6
W1swLDEsMiwzXSxbNSw0LDcsNl0sWzQsMCwzLDddLFsxLDUsNiwyXSxbMywyLDYsN10sWzQsNSwx
LDBdXX0sImNoYW5uZWxzIjpbeyJsYXllcnMiOlt7Im5hbWUiOiJCYXNlIiwiYmxlbmQiOiJub3Jt
YWwiLCJvcGFjaXR5IjoxLjAsInRleHR1cmUiOiJ0ZXgvYmFzZS8wLnBuZyJ9LHsibmFtZSI6IkRl
dGFpbCIsImJsZW5kIjoibm9ybWFsIiwib3BhY2l0eSI6MS4wfSx7Im5hbWUiOiJBY2NlbnQiLCJi
bGVuZCI6Im5vcm1hbCIsIm9wYWNpdHkiOjEuMH1dfSx7ImxheWVycyI6W3sibmFtZSI6IkJhc2Ui
LCJibGVuZCI6Im5vcm1hbCIsIm9wYWNpdHkiOjEuMH0seyJuYW1lIjoiRGV0YWlsIiwiYmxlbmQi
OiJub3JtYWwiLCJvcGFjaXR5IjoxLjB9LHsibmFtZSI6IkFjY2VudCIsImJsZW5kIjoibm9ybWFs
Iiwib3BhY2l0eSI6MS4wfV19LHsibGF5ZXJzIjpbeyJuYW1lIjoiQmFzZSIsImJsZW5kIjoibm9y
bWFsIiwib3BhY2l0eSI6MS4wfSx7Im5hbWUiOiJEZXRhaWwiLCJibGVuZCI6Im5vcm1hbCIsIm9w
YWNpdHkiOjEuMH0seyJuYW1lIjoiQWNjZW50IiwiYmxlbmQiOiJub3JtYWwiLCJvcGFjaXR5Ijox
LjB9XX0seyJsYXllcnMiOlt7Im5hbWUiOiJCYXNlIiwiYmxlbmQiOiJub3JtYWwiLCJvcGFjaXR5
IjoxLjB9LHsibmFtZSI6IkRldGFpbCIsImJsZW5kIjoibm9ybWFsIiwib3BhY2l0eSI6MS4wfSx7
Im5hbWUiOiJBY2NlbnQiLCJibGVuZCI6Im5vcm1hbCIsIm9wYWNpdHkiOjEuMH1dfV19fVBLAwQU
AAAAAAAAACEAGUvo6J0AAACdAAAACQAAAG1ldGEuanNvbnsiZm9ybWF0Ijoic2ltcCIsInZlcnNp
b24iOjEsImNvbnRhaW5lciI6InppcCIsInJlc29sdXRpb24iOjY0LCJsYXllcnMiOjEyLCJ1bml0
cyI6Im1ldHJlcyIsImFwcF92ZXJzaW9uIjoiMC4xLjAiLCJjcmVhdGVkIjoxNzk3NjE2OTE3LCJt
b2RpZmllZCI6MTc5NzYxNjkxN31QSwMEFAAAAAAAAAAhAFVl6QFUAwAAVAMAAAsAAABwcmV2aWV3
LnBuZ4lQTkcNChoKAAAADUlIRFIAAAEAAAABAAgGAAAAXHKoZgAAAxtJREFUeJzt1AENACAMwLCH
4N8y3MfaTMPum9mAojNAlgFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFA
mAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFA
mAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFA
mAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFA
mAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFA
mAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFA
mAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFA
mAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFA
mAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFA
mAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFA
mAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFA
mAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFA
mAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFA
mAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFAmAFA2AexqgQBv6bfcgAAAABJRU5ErkJg
glBLAwQUAAAAAAAAACEAPO0nLcgAAADIAAAADgAAAHRleC9iYXNlLzAucG5niVBORw0KGgoAAAAN
SUhEUgAAAEAAAABACAYAAACqaXHeAAAAj0lEQVR4nO3asQ2AMBDAQIPYf+UgaFjgKSL7lPoLK6ny
J3LXgsWQ4z2fqdl/zX2cyBUAuQIgVwDkCoBcAZArAHIFQK4AyBUAuQIgVwDkCoCcPsCBXE8AuQIg
pw+w5YLEpG4AG2pFZlABkCsAcgVArgDIFQC5AiBXAOQKgFwBkCsAcgVArgUJNtTHyCD9iswNJxgO
fjv/DNMAAAAASUVORK5CYIJQSwECFAMUAAAAAAAAACEADqCppGcHAABnBwAACAAAAAAAAAAAAAAA
gAEAAAAAZG9jLmpzb25QSwECFAMUAAAAAAAAACEAGUvo6J0AAACdAAAACQAAAAAAAAAAAAAAgAGN
BwAAbWV0YS5qc29uUEsBAhQDFAAAAAAAAAAhAFVl6QFUAwAAVAMAAAsAAAAAAAAAAAAAAIABUQgA
AHByZXZpZXcucG5nUEsBAhQDFAAAAAAAAAAhADztJy3IAAAAyAAAAA4AAAAAAAAAAAAAAIABzgsA
AHRleC9iYXNlLzAucG5nUEsFBgAAAAAEAAQA4gAAAMIMAAAAAA==
"""

# Switching Model (1) to Paint (3) changes about 240,000 body pixels on the
# default desktop viewport; a missed key changes only status/frame noise.
# The first open of Paint mode asks Pixel or Vector; Pixel paint is the middle
# button in the centred modal.
PAINT_CHOOSER_PIXEL_FROM_CENTER_X = -134
PAINT_CHOOSER_PIXEL_FROM_CENTER_Y = 42
PAINT_MODE_MIN_CHANGED_PIXELS = 20000
# A brush stroke across the painted cube changes about 3,600-4,300 pixels in
# the central viewport. Hover movement or a dropped drag changes about 200.
PAINTED_STROKE_MIN_CHANGED_PIXELS = 1000
PAINTED_STROKE_REGION_RADIUS = 120

# Generator Vector paint check: Paint colors shares the Auto random seed row;
# turning it on adds the mode (Pixel/Vector), colour and pattern rows, which
# moves Generate down from its no-paint position.
GENERATOR_PAINT_ON_FROM_RIGHT = 85
GENERATOR_PAINT_ON_Y = 263
GENERATOR_MODE_Y = 285
GENERATOR_VECTOR_MODE_FROM_RIGHT = 105
GENERATOR_PAINT_GENERATE_Y = 378
# The Plant seed-0 low Vector paint renders about 3,200 green-dominant viewport
# pixels (leaves and stem); the unpainted cube and background have none.
VECTOR_PAINT_MIN_GREEN_PIXELS = 1500

# Paint-mode Vector tools check: the Vector chooser button is left of Pixel.
# The Vector shelf has fewer controls than the Pixel shelf, so its Auto unwrap
# button sits 262 px from the right edge beside the 220 px UV Editor panel. The
# Vector rail rows are Shape, Brush, Gradient, Select, Erase and Pick.
PAINT_CHOOSER_VECTOR_FROM_CENTER_X = -41
PAINT_VECTOR_UNWRAP_FROM_RIGHT = 262
VECTOR_BRUSH_X = 53
VECTOR_BRUSH_Y = 73
VECTOR_GRADIENT_X = 53
VECTOR_GRADIENT_Y = 101
# The shelf colour swatch opens a picker above it. Click the red end of the
# hue bar and the top-right of the saturation/value triangle to pick red.
PAINT_COLOUR_SWATCH_X = 389
PAINT_COLOUR_SWATCH_Y = 658
PAINT_COLOUR_HUE_X = 383
PAINT_COLOUR_HUE_Y = 628
PAINT_COLOUR_RED_X = 636
PAINT_COLOUR_RED_Y = 352
# With red picked, the Shape circle and Brush stamps cover about 26,000
# red-dominant viewport pixels; the unpainted cube and background have none.
# The Brush drag stamps many overlapped circles in one gesture, and the
# Gradient starts red and ends white.
VECTOR_TOOLS_MIN_RED_PIXELS = 5000
VECTOR_TOOLS_MIN_SHAPES = 5
VECTOR_TOOLS_MIN_SOLID_SHAPES = 4
# The Vector rail selects Select and Erase below Gradient (28 px row pitch).
VECTOR_SELECT_X = 53
VECTOR_SELECT_Y = 129
VECTOR_ERASE_X = 53
VECTOR_ERASE_Y = 157
# A second Shape click lands on the first circle. Select drags the top circle
# to the right inside the same cube face; the lower circle stays at the click
# point as the move reference in the saved shapes.
VECTOR_MOVE_DX = 24
VECTOR_MOVE_DY = 0
# The Gradient starts on the right side of the same face, clear of both
# circles, and drags 30 px right.
VECTOR_GRADIENT_OFFSET_X = 65
VECTOR_GRADIENT_OFFSET_Y = -20
VECTOR_GRADIENT_DRAG_DX = 30
# Viewport probe boxes: the moved circle reaches the move probe after Select,
# and the erased Gradient's centre is empty after Erase.
VECTOR_MOVE_PROBE_X = 40
VECTOR_MOVE_PROBE_Y = 0
VECTOR_MOVE_PROBE_RADIUS = 4
VECTOR_ERASE_PROBE_RADIUS = 5
# The moved circle centre must land a clear distance from the circle left at
# the click point, without jumping to another face.
VECTOR_TOOLS_MIN_MOVE_DISTANCE = 0.015
VECTOR_TOOLS_MAX_MOVE_DISTANCE = 0.2
# Probe boxes: the moved circle covers the move probe, and empty probes stay
# below a small antialias tolerance.
VECTOR_TOOLS_MIN_MOVE_PROBE = 20
VECTOR_TOOLS_MAX_CLEAR_PROBE = 4
# Erasing the Gradient removes its red half from the viewport.
VECTOR_TOOLS_MIN_ERASE_RED_DROP = 100

# Count pixels that differ between two WebDriver screenshots inside a box.
# The browser decodes the PNGs so the smoke test needs no image library.
SCREENSHOT_CHANGE_JS = r"""
const done = arguments[arguments.length - 1];
const [beforeB64, afterB64, x, y, width, height] = arguments;
async function pixels(b64) {
  const image = new Image();
  image.src = "data:image/png;base64," + b64;
  await image.decode();
  const canvas = document.createElement("canvas");
  canvas.width = image.width;
  canvas.height = image.height;
  const context = canvas.getContext("2d");
  context.drawImage(image, 0, 0);
  return context.getImageData(x, y, width, height).data;
}
(async () => {
  try {
    const before = await pixels(beforeB64);
    const after = await pixels(afterB64);
    let changed = 0;
    for (let i = 0; i < before.length; i += 4) {
      const delta =
        Math.abs(before[i] - after[i]) +
        Math.abs(before[i + 1] - after[i + 1]) +
        Math.abs(before[i + 2] - after[i + 2]);
      if (delta > 24) changed += 1;
    }
    done({ changed: changed });
  } catch (error) {
    done({ error: String(error) });
  }
})();
"""

# Count strongly green pixels in one WebDriver screenshot inside a box. The
# Vector paint check uses it to require the Plant's green leaves and stem to
# render; the blue-gray cube, background and selection overlay have none.
SCREENSHOT_GREEN_JS = r"""
const done = arguments[arguments.length - 1];
const [b64, x, y, width, height] = arguments;
async function pixels() {
  const image = new Image();
  image.src = "data:image/png;base64," + b64;
  await image.decode();
  const canvas = document.createElement("canvas");
  canvas.width = image.width;
  canvas.height = image.height;
  const context = canvas.getContext("2d");
  context.drawImage(image, 0, 0);
  return context.getImageData(x, y, width, height).data;
}
(async () => {
  try {
    const data = await pixels();
    let green = 0;
    for (let i = 0; i < data.length; i += 4) {
      const r = data[i];
      const g = data[i + 1];
      const b = data[i + 2];
      if (g > r + 10 && g > b + 10 && g > 40) green += 1;
    }
    done({ green: green });
  } catch (error) {
    done({ error: String(error) });
  }
})();
"""

# Count strongly red pixels in one WebDriver screenshot inside a box. The
# Paint-mode Vector tools check uses it to detect the red Shape and Brush
# circles and the red start of the Gradient; the blue-gray cube and background
# have none.
SCREENSHOT_RED_JS = r"""
const done = arguments[arguments.length - 1];
const [b64, x, y, width, height] = arguments;
async function pixels() {
  const image = new Image();
  image.src = "data:image/png;base64," + b64;
  await image.decode();
  const canvas = document.createElement("canvas");
  canvas.width = image.width;
  canvas.height = image.height;
  const context = canvas.getContext("2d");
  context.drawImage(image, 0, 0);
  return context.getImageData(x, y, width, height).data;
}
(async () => {
  try {
    const data = await pixels();
    let red = 0;
    for (let i = 0; i < data.length; i += 4) {
      const r = data[i];
      const g = data[i + 1];
      const b = data[i + 2];
      if (r > g + 40 && r > b + 40 && r > 80) red += 1;
    }
    done({ red: red });
  } catch (error) {
    done({ error: String(error) });
  }
})();
"""

# WebDriver key codes.
CTRL = "\ue009"
SHIFT = "\ue008"
ENTER = "\ue006"
ESCAPE = "\ue00c"
DELETE = "\ue017"

# The Settings cog is at the top right; its modal holds the Icons only row.
SETTINGS_ICON_FROM_RIGHT = 16
SETTINGS_ICON_Y = 13
SETTINGS_ICONS_ONLY_FROM_CENTER_X = 125
SETTINGS_ICONS_ONLY_Y = 61
# The Vector Base shader checkbox is below the Icons only row.
SETTINGS_VECTOR_BASE_Y = 173
# The full right panel is 260 px wide and starts with the Object section.
# Generator category and type combos share one left edge (the wider label
# column), as do the Sea life and Shell menu rows.
GENERATOR_CATEGORY_FROM_RIGHT = 132
GENERATOR_CATEGORY_Y = 160
GENERATOR_SEA_LIFE_FROM_RIGHT = 132
GENERATOR_SEA_LIFE_Y = 253
GENERATOR_TYPE_FROM_RIGHT = 132
GENERATOR_TYPE_Y = 183
# Type menu rows only take clicks over their label, so click near the left
# edge for short labels such as Fish and Octopus.
GENERATOR_TYPE_LABEL_FROM_RIGHT = 200
GENERATOR_SHELL_FROM_RIGHT = 132
GENERATOR_SHELL_Y = 235
# The remaining Sea life type menu rows are about 24 px apart.
GENERATOR_FISH_Y = 278
GENERATOR_OCTOPUS_Y = 302
# Generator Random and Generate buttons in the full right-panel stack. The
# missing-kind note adds a row above the seed, so Generate moves down a little.
GENERATOR_RANDOM_FROM_RIGHT = 56
GENERATOR_RANDOM_Y = 230
GENERATOR_AUTO_FROM_RIGHT = 200
GENERATOR_GENERATE_FROM_RIGHT = 228
GENERATOR_GENERATE_Y = 317
GENERATOR_GENERATE_MISSING_Y = 324
# After Generate the right panel shows only the Generator section, so its rows
# move up under the top bar.
GENERATOR_FOCUSED_RANDOM_Y = 145
GENERATOR_FOCUSED_AUTO_Y = 189
GENERATOR_FOCUSED_GENERATE_Y = 223
# The Paint shelf Auto unwrap button (after the Height view checkbox) and the
# right-panel scrollbar.
PAINT_UNWRAP_FROM_RIGHT = 184
PAINT_UNWRAP_Y = 658
PANEL_SCROLLBAR_FROM_RIGHT = 10
# Drag the right-panel scrollbar from near its top to show the Rig section and,
# farther down, the Paint panel note.
PANEL_SCROLLBAR_TOP_Y = 150
PANEL_SCROLL_RIG_Y = 300
PANEL_SCROLL_PAINT_BOTTOM_Y = 620

# Paint mode shows a 220 px UV Editor panel on the right with a 202 px map.
# The bottom of the scrolled full panel has the Import GLB button.
PANEL_IMPORT_GLB_FROM_RIGHT = 226
PANEL_IMPORT_GLB_Y = 552
UV_MAP_FROM_RIGHT = 211
UV_MAP_TOP = 55
UV_MAP_SIDE = 202
# The Fill tool is the second button in the left Paint rail.
PAINT_FILL_X = 53
PAINT_FILL_Y = 73

# The bottom-shelf Cube icon is fixed at the left edge of the shelf.
SHELF_CUBE_X = 27
SHELF_CUBE_FROM_BOTTOM = 76
# The recovery modal is centred in the viewport; Restore is the left button and
# Discard is beside it.
RECOVERY_RESTORE_FROM_CENTER_X = -200
RECOVERY_DISCARD_FROM_CENTER_X = -132
RECOVERY_BUTTON_FROM_CENTER_Y = 52
# The app saves a recovery copy every 5 seconds; leave room for one save.
RECOVERY_AUTOSAVE_FLOOR = 8.0
# New-layout Model rail buttons (Cloth and Hair follow a separator under
# Delete), the Cloth shelf Make cloth button, the Hair shelf Clear hair button
# and the fixed Del value in the Settings modal. Measured at the 1270x735
# browser viewport.
RAIL_X = 50
RAIL_CLOTH_Y = 418
RAIL_HAIR_Y = 448
CLOTH_MAKE_X = 510
CLOTH_MAKE_FROM_BOTTOM = 78
HAIR_CLEAR_X = 347
HAIR_CLEAR_FROM_BOTTOM = 48
HAIR_MODEL_X = 573
HAIR_MODEL_FROM_BOTTOM = 80
HAIR_FUR_FROM_BOTTOM = 163
SETTINGS_DELETE_X = 478
# The settings shortcut list scrollbar: dragging its thumb down 35 px scrolls
# the list about 89 px and brings the fixed Del row to SETTINGS_DELETE_Y.
SETTINGS_SCROLLBAR_X = 864
SETTINGS_SCROLLBAR_THUMB_Y = 320
SETTINGS_SCROLLBAR_DRAG_Y = 355
SETTINGS_DELETE_Y = 518
# Animate mode rail buttons, shelf timeline track and the tail handle of the
# fixture bone (head 0,-0.5,0 tail 0,0.5,0 on the framed 1 m cube), measured
# at 1270x735.
ANIMATE_ERASE_Y = 78
ANIMATE_BONE_ADD_Y = 118
ANIMATE_BONE_MOVE_Y = 148
ANIMATE_BONE_EDIT_Y = 178
ANIMATE_TIMELINE_LEFT = 16
ANIMATE_TIMELINE_SPAN = 1238
# Scrub clicks use the hair lane (empty in this fixture), below the bone row.
ANIMATE_TIMELINE_Y = 612
# Key-dot drags start on the bone row itself.
ANIMATE_KEY_DRAG_Y = 604
ANIMATE_PRESET_Y = 536
ANIMATE_PRESET_IDLE_X = 493
ANIMATE_PRESET_WALK_X = 529
ANIMATE_PRESET_RUN_X = 567
ANIMATE_PRESET_TALK_X = 602
ANIMATE_PRESET_WAVE_X = 641
BONE_FIXTURE_TAIL_X = 685
BONE_FIXTURE_TAIL_Y = 204
BONE_DRAG_DX = 48
BONE_DRAG_DY = -30
# Compact touch layout checks: exact inner viewports, the compact timeline y,
# the panel scrollbar drag that exposes Reset Pose, and the marker row button
# centres measured in Firefox with the touch profile prefs. Portrait width <
# 600 wraps the status bar, so saving after the scrub shortens the status line
# and moves the shelf and timeline down 15 px: scrub_y is measured before that
# save; timeline_y and later marker coordinates after it. In portrait the
# wrapped status bar height also changes with the undo command text: after
# the Reset Pose save and key drag the timeline sits 15 px higher, so the
# key-drag timeline_y and the first marker add (start_* fields) use that
# state. Saving the first marker switches back to the lower shelf, where the
# remaining marker steps run. Portrait marker buttons wrap onto three rows
# (row1_y, row2_y); landscape keeps one marker row. Landscape width 844 keeps
# one status line, so all timeline ys match. The screenshot_base values
# follow the existing 00-42 screenshots.
MOBILE_CASES = (
    {
        "name": "portrait",
        "width": 390,
        "height": 844,
        "screenshot_base": 43,
        "scrub_y": 577,
        "timeline_y": 555,
        "marker_start_scrub_y": 577,
        "marker_start_row1_y": 616,
        "marker_scrub_y": 592,
        "marker_flag_y": 543,
        "cancel_y": 591,
        "marker_row1_y": 631,
        "marker_row2_y": 671,
        "marker_field_x": 94,
        "marker_set_x": 176,
        "marker_plus_x": 280,
        "marker_minus_x": 207,
        "scrollbar_x": 376,
        "scroll_from_y": 175,
        "scroll_to_y": 290,
        "reset_pose_x": 148,
        "reset_pose_y": 396,
    },
    {
        "name": "landscape",
        "width": 844,
        "height": 390,
        "screenshot_base": 48,
        "scrub_y": 246,
        "timeline_y": 235,
        "marker_start_scrub_y": 246,
        "marker_start_row1_y": 297,
        "marker_scrub_y": 246,
        "marker_flag_y": 207,
        "cancel_y": 257,
        "marker_row1_y": 297,
        "marker_row2_y": 297,
        "marker_field_x": 92,
        "marker_set_x": 176,
        "marker_plus_x": 592,
        "marker_minus_x": 518,
        "scrollbar_x": 830,
        "scroll_from_y": 68,
        "scroll_to_y": 90,
        "reset_pose_x": 627,
        "reset_pose_y": 88,
    },
)


class SmokeError(RuntimeError):
    pass


class Marionette:
    """Small standard-library Marionette client (protocol version 3)."""

    def __init__(self, port, timeout=30, proc=None, log_path=None):
        deadline = time.monotonic() + timeout
        sock = None
        while True:
            try:
                sock = socket.create_connection(("127.0.0.1", port), timeout=1.0)
                break
            except OSError as error:
                if proc is not None and proc.poll() is not None:
                    tail = read_log_tail(log_path)
                    raise SmokeError(
                        f"Firefox exited before Marionette connected "
                        f"(code {proc.returncode}): {tail}"
                    )
                if time.monotonic() >= deadline:
                    raise SmokeError(
                        f"could not connect to Marionette on port {port}: {error}"
                    )
                time.sleep(0.1)
        sock.settimeout(30.0)
        self._sock = sock
        self._buffer = b""
        self._next_id = 0
        hello = self._read_packet()
        if not isinstance(hello, dict) or "marionetteProtocol" not in hello:
            raise SmokeError(f"unexpected Marionette greeting: {hello!r}")

    def close(self):
        try:
            self._sock.close()
        except OSError:
            pass

    def _read_packet(self):
        while True:
            if b":" in self._buffer:
                header, rest = self._buffer.split(b":", 1)
                if header.isdigit():
                    length = int(header)
                    if len(rest) >= length:
                        payload = rest[:length]
                        self._buffer = rest[length:]
                        return json.loads(payload.decode("utf-8"))
            try:
                chunk = self._sock.recv(65536)
            except OSError as error:
                raise SmokeError(f"Marionette read failed: {error}") from error
            if not chunk:
                raise SmokeError("Marionette connection closed")
            self._buffer += chunk

    def command(self, method, params=None):
        self._next_id += 1
        message_id = self._next_id
        payload = json.dumps(
            [0, message_id, method, params or {}], separators=(",", ":")
        ).encode("utf-8")
        packet = str(len(payload)).encode("ascii") + b":" + payload
        try:
            self._sock.sendall(packet)
        except OSError as error:
            raise SmokeError(f"Marionette write failed: {error}") from error
        while True:
            response = self._read_packet()
            if (
                isinstance(response, list)
                and len(response) == 4
                and response[0] == 1
                and response[1] == message_id
            ):
                if response[2] is not None:
                    raise SmokeError(f"Marionette {method} failed: {response[2]}")
                return response[3]

    def new_session(self):
        return self.command(
            "WebDriver:NewSession", {"capabilities": {"alwaysMatch": {}}}
        )

    def navigate(self, url):
        return self.command("WebDriver:Navigate", {"url": url})

    def refresh(self):
        return self.command("WebDriver:Refresh", {})

    def js(self, script, args=None):
        result = self.command(
            "WebDriver:ExecuteScript", {"script": script, "args": args or []}
        )
        if isinstance(result, dict) and "value" in result:
            return result["value"]
        return result

    def async_js(self, script, args=None):
        result = self.command(
            "WebDriver:ExecuteAsyncScript", {"script": script, "args": args or []}
        )
        if isinstance(result, dict) and "value" in result:
            return result["value"]
        return result

    def perform(self, actions):
        self.command("WebDriver:PerformActions", {"actions": actions})

    def release(self):
        self.command("WebDriver:ReleaseActions", {})

    def screenshot_base64(self):
        result = self.command("WebDriver:TakeScreenshot", {})
        data = result.get("value") if isinstance(result, dict) else result
        if not isinstance(data, str) or not data:
            raise SmokeError("screenshot did not return image data")
        return data

    def screenshot(self, path):
        data = self.screenshot_base64()
        Path(path).parent.mkdir(parents=True, exist_ok=True)
        Path(path).write_bytes(base64.b64decode(data))
        return Path(path)


class QuietHandler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {
        **http.server.SimpleHTTPRequestHandler.extensions_map,
        ".wasm": "application/wasm",
        ".js": "text/javascript",
    }

    def log_message(self, format, *args):
        pass


def start_server(web_dir):
    handler = functools.partial(QuietHandler, directory=str(web_dir))
    httpd = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    port = httpd.server_address[1]
    thread = threading.Thread(
        target=httpd.serve_forever, kwargs={"poll_interval": 0.05}, daemon=True
    )
    thread.start()
    return httpd, f"http://127.0.0.1:{port}/"


def free_tcp_port():
    sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    try:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]
    finally:
        sock.close()


def terminate_process(proc):
    if proc is None:
        return
    try:
        os.killpg(proc.pid, signal.SIGTERM)
    except ProcessLookupError:
        return
    if proc.poll() is not None:
        return
    try:
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            pass


def read_log_tail(path, limit=4000):
    if not path or not Path(path).exists():
        return ""
    text = Path(path).read_text(errors="replace")
    return text[-limit:].strip()


def start_xvfb(xvfb, work, log_files):
    log = (work / "xvfb.log").open("ab")
    log_files.append(log)
    for display in range(90, 130):
        if Path(f"/tmp/.X{display}-lock").exists() or Path(
            f"/tmp/.X11-unix/X{display}"
        ).exists():
            continue
        proc = subprocess.Popen(
            [xvfb, f":{display}", "-screen", "0", "1400x900x24", "-nolisten", "tcp"],
            stdin=subprocess.DEVNULL,
            stdout=log,
            stderr=subprocess.STDOUT,
            start_new_session=True,
        )
        deadline = time.monotonic() + 5.0
        while time.monotonic() < deadline:
            if proc.poll() is not None:
                break
            if Path(f"/tmp/.X11-unix/X{display}").exists():
                return display, proc
            time.sleep(0.05)
        terminate_process(proc)
    raise SmokeError("could not start Xvfb on a free display")


def find_tool(env_name, names):
    candidates = ([os.environ[env_name]] if os.environ.get(env_name) else []) + names
    for candidate in candidates:
        if os.path.sep in candidate:
            if Path(candidate).is_file() and os.access(candidate, os.X_OK):
                return candidate
        else:
            found = shutil.which(candidate)
            if found:
                return found
    return None


def start_firefox(firefox, display, work, log_files):
    port = free_tcp_port()
    profile = work / "profile"
    profile.mkdir(parents=True, exist_ok=True)
    prefs = {
        "marionette.port": port,
        "browser.startup.page": 0,
        "browser.startup.homepage_override.mstone": "ignore",
        "browser.shell.checkDefaultBrowser": False,
        "browser.aboutwelcome.enabled": False,
        "datareporting.policy.dataSubmissionEnabled": False,
        "toolkit.telemetry.prompted": 2,
        "webgl.force-enabled": True,
        # Enable real touch input and coarse-pointer media queries for the
        # compact mobile layout checks.
        "dom.maxtouchpoints.testing.value": 5,
        "dom.w3c_touch_events.enabled": 1,
        "dom.w3c_touch_events.legacy_apis.enabled": True,
        "ui.primaryPointerCapabilities": 1,
        "ui.allPointerCapabilities": 1,
        # Allow inner viewports narrower than Firefox's 500 px window minimum.
        "toolkit.legacyUserProfileCustomizations.stylesheets": True,
    }
    with (profile / "user.js").open("w", encoding="utf-8") as handle:
        for key, value in prefs.items():
            handle.write(f"user_pref({json.dumps(key)}, {json.dumps(value)});\n")
    chrome_dir = profile / "chrome"
    chrome_dir.mkdir(parents=True, exist_ok=True)
    (chrome_dir / "userChrome.css").write_text(
        '@namespace html url("http://www.w3.org/1999/xhtml");\n'
        ":root, #main-window { min-width: 1px !important; }\n",
        encoding="utf-8",
    )

    env = os.environ.copy()
    for key in ("WAYLAND_DISPLAY", "WAYLAND_SOCKET", "MOZ_HEADLESS"):
        env.pop(key, None)
    env.update(
        {
            "DISPLAY": f":{display}",
            "XDG_SESSION_TYPE": "x11",
            "GDK_BACKEND": "x11",
            "MOZ_ENABLE_WAYLAND": "0",
        }
    )
    log_path = work / "firefox.log"
    log = log_path.open("ab")
    log_files.append(log)
    proc = subprocess.Popen(
        [
            firefox,
            "--marionette",
            "--no-remote",
            "--profile",
            str(profile),
            "about:blank",
        ],
        env=env,
        stdin=subprocess.DEVNULL,
        stdout=log,
        stderr=subprocess.STDOUT,
        start_new_session=True,
    )
    return proc, port, log_path


def wait_boot(client, timeout):
    deadline = time.monotonic() + timeout
    last = None
    while time.monotonic() < deadline:
        try:
            state = client.js(
                """
                const loading = document.querySelector("#loading");
                const error = document.querySelector("#loading-error");
                return {
                  hidden: !!(loading && loading.hidden),
                  error: error ? (error.textContent || "") : "",
                };
                """
            )
        except SmokeError as error:
            last = error
            time.sleep(0.15)
            continue
        if state.get("error", "").strip():
            raise SmokeError(f"page failed to start: {state['error'].strip()}")
        if state.get("hidden"):
            settle(client)
            return
        time.sleep(0.15)
    detail = f" ({last})" if last else ""
    raise SmokeError(f"timed out waiting for the editor to start{detail}")


def wait_for(description, check, timeout=12):
    deadline = time.monotonic() + timeout
    last = None
    while time.monotonic() < deadline:
        try:
            value = check()
            if value:
                return value
        except Exception as error:  # noqa: BLE001 - keep polling page state
            last = error
        time.sleep(0.1)
    detail = f": {last}" if last else ""
    raise SmokeError(f"timed out waiting for {description}{detail}")


def press_key(client, key):
    actions = [
        {
            "type": "key",
            "id": "keyboard",
            "actions": [
                {"type": "keyDown", "value": key},
                {"type": "pause", "duration": 40},
                {"type": "keyUp", "value": key},
            ],
        }
    ]
    client.perform(actions)
    client.release()


def key_actions(key, modifiers=()):
    actions = [{"type": "pause", "duration": 20}]
    for modifier in modifiers:
        actions.append({"type": "keyDown", "value": modifier})
        actions.append({"type": "pause", "duration": 20})
    actions.append({"type": "keyDown", "value": key})
    actions.append({"type": "pause", "duration": 50})
    actions.append({"type": "keyUp", "value": key})
    for modifier in reversed(modifiers):
        actions.append({"type": "pause", "duration": 20})
        actions.append({"type": "keyUp", "value": modifier})
    return actions


def hotkey(client, modifiers, key):
    client.perform(
        [{"type": "key", "id": "keyboard", "actions": key_actions(key, modifiers)}]
    )
    client.release()


def press_key_held(client, key, modifiers=()):
    # Caller keeps a mouse button down: ReleaseActions would finish the drag.
    client.perform(
        [{"type": "key", "id": "keyboard", "actions": key_actions(key, modifiers)}]
    )


def click(client, x, y):
    actions = [
        {
            "type": "pointer",
            "id": "mouse",
            "parameters": {"pointerType": "mouse"},
            "actions": [
                {
                    "type": "pointerMove",
                    "duration": 50,
                    "x": int(round(x)),
                    "y": int(round(y)),
                    "origin": "viewport",
                },
                {"type": "pause", "duration": 50},
                {"type": "pointerDown", "button": 0},
                {"type": "pause", "duration": 50},
                {"type": "pointerUp", "button": 0},
            ],
        }
    ]
    client.perform(actions)
    client.release()


WAIT_FRAMES_JS = r"""
const frames = arguments[0] || 2;
const done = arguments[arguments.length - 1];
let left = frames;
function tick() {
  left -= 1;
  if (left <= 0) {
    done(true);
  } else {
    requestAnimationFrame(tick);
  }
}
requestAnimationFrame(tick);
"""


def settle(client, frames=3):
    """Wait for browser animation frames so the app handles pending results."""
    client.async_js(WAIT_FRAMES_JS, [frames])


INJECT_JS = r"""
const state = {
  openCalls: 0,
  saveCalls: 0,
  downloads: [],
  downloadData: [],
  downloadError: null,
  inputClicks: 0,
  fileInput: null,
  fallbackReads: 0,
  handles: {},
  nextOpen: null,
  nextSave: null,
};
function b64ToBytes(text) {
  const raw = atob(text);
  const out = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i += 1) out[i] = raw.charCodeAt(i);
  return out;
}
function bytesToB64(data) {
  let text = "";
  for (let i = 0; i < data.length; i += 1) text += String.fromCharCode(data[i]);
  return btoa(text);
}
function makeHandle(name, bytes) {
  const handle = {
    kind: "file",
    name,
    data: new Uint8Array(bytes),
    reads: 0,
    writes: 0,
    attempts: 0,
    completes: 0,
    aborts: 0,
    failWrites: 0,
    failGetFile: false,
    closeDelayMs: 0,
    getFile: async () => {
      handle.reads += 1;
      if (handle.failGetFile) throw new Error("read denied");
      return new File([handle.data], handle.name, {
        type: "application/octet-stream",
      });
    },
    createWritable: async () => {
      handle.attempts += 1;
      let pending = new Uint8Array(0);
      return {
        write: async (data) => {
          if (handle.failWrites > 0) {
            handle.failWrites -= 1;
            throw new Error("write denied");
          }
          handle.writes += 1;
          pending = new Uint8Array(data);
        },
        close: async () => {
          if (handle.closeDelayMs > 0) {
            await new Promise((resolve) => setTimeout(resolve, handle.closeDelayMs));
          }
          handle.data = pending;
          handle.completes += 1;
        },
        abort: async () => {
          handle.aborts += 1;
          pending = new Uint8Array(0);
        },
      };
    },
  };
  state.handles[name] = handle;
  return handle;
}
window.__simpSmoke = state;
window.showOpenFilePicker = async () => {
  state.openCalls += 1;
  const spec = state.nextOpen;
  state.nextOpen = null;
  if (spec && spec.error) {
    const error = new Error(spec.error);
    error.name = spec.errorName || "NotAllowedError";
    throw error;
  }
  if (!spec) {
    const error = new Error("open cancelled");
    error.name = "AbortError";
    throw error;
  }
  if (spec.delayMs) {
    await new Promise((resolve) => setTimeout(resolve, spec.delayMs));
  }
  const handle = makeHandle(spec.name, b64ToBytes(spec.bytesB64));
  if (spec.getFileError) handle.failGetFile = true;
  return [handle];
};
window.showSaveFilePicker = async () => {
  state.saveCalls += 1;
  const spec = state.nextSave;
  state.nextSave = null;
  if (spec && spec.error) {
    const error = new Error(spec.error);
    error.name = spec.errorName || "NotAllowedError";
    throw error;
  }
  if (!spec || spec.cancel) {
    const error = new Error("save cancelled");
    error.name = "AbortError";
    throw error;
  }
  const handle = makeHandle(spec.name, new Uint8Array(0));
  if (spec.failWrites) handle.failWrites = spec.failWrites;
  if (spec.closeDelayMs) handle.closeDelayMs = spec.closeDelayMs;
  return handle;
};
const blobStore = new Map();
const originalCreateObjectURL = URL.createObjectURL.bind(URL);
URL.createObjectURL = (blob) => {
  const url = originalCreateObjectURL(blob);
  blobStore.set(url, blob);
  return url;
};
const originalClick = HTMLAnchorElement.prototype.click;
HTMLAnchorElement.prototype.click = function (...args) {
  if (this.download) {
    const name = this.download;
    state.downloads.push(name);
    const blob = blobStore.get(this.href);
    if (blob) {
      blob
        .arrayBuffer()
        .then((buffer) => {
          state.downloadData.push({
            name,
            dataB64: bytesToB64(new Uint8Array(buffer)),
          });
        })
        .catch((error) => {
          state.downloadError = String(error);
        });
    }
    return;
  }
  return originalClick.apply(this, args);
};
const originalInputClick = HTMLInputElement.prototype.click;
HTMLInputElement.prototype.click = function (...args) {
  if (this.type === "file") {
    state.inputClicks += 1;
    state.fileInput = this;
    return;
  }
  return originalInputClick.apply(this, args);
};
return true;
"""

COUNTERS_JS = r"""
const s = window.__simpSmoke;
const handles = {};
for (const [name, handle] of Object.entries(s.handles)) {
  handles[name] = {
    reads: handle.reads,
    writes: handle.writes,
    attempts: handle.attempts,
    completes: handle.completes,
    aborts: handle.aborts,
  };
}
return {
  openCalls: s.openCalls,
  saveCalls: s.saveCalls,
  downloads: s.downloads.slice(),
  downloadDataCount: s.downloadData.length,
  downloadError: s.downloadError,
  inputClicks: s.inputClicks,
  fallbackReads: s.fallbackReads,
  handles,
};
"""

HANDLE_DATA_JS = r"""
const handle = window.__simpSmoke.handles[arguments[0]];
if (!handle) return null;
let text = "";
for (let i = 0; i < handle.data.length; i += 1) {
  text += String.fromCharCode(handle.data[i]);
}
return btoa(text);
"""

LAST_DOWNLOAD_JS = r"""
const list = window.__simpSmoke.downloadData;
return list.length ? list[list.length - 1] : null;
"""

READ_RECOVERY_JS = r"""
const done = arguments[arguments.length - 1];
const dbName = arguments[0];
const storeName = arguments[1];
const key = arguments[2];
let finished = false;
function finish(value) {
  if (finished) return;
  finished = true;
  done(value);
}
if (!window.indexedDB) {
  finish({ error: "IndexedDB is not available" });
} else {
  let request;
  try {
    request = window.indexedDB.open(dbName, 1);
  } catch (error) {
    finish({ error: String(error) });
  }
  if (request) {
    request.onupgradeneeded = () => {
      const db = request.result;
      if (!db.objectStoreNames.contains(storeName)) {
        db.createObjectStore(storeName);
      }
    };
    request.onerror = () =>
      finish({ error: String(request.error || "open failed") });
    request.onblocked = () => finish({ error: "open blocked" });
    request.onsuccess = () => {
      const db = request.result;
      try {
        if (!db.objectStoreNames.contains(storeName)) {
          db.close();
          finish(null);
          return;
        }
        const tx = db.transaction(storeName, "readonly");
        const get = tx.objectStore(storeName).get(key);
        get.onerror = () => {
          db.close();
          finish({ error: String(get.error || "read failed") });
        };
        tx.oncomplete = () => {
          const record = get.result;
          db.close();
          if (!record) {
            finish(null);
            return;
          }
          let bytes = record.bytes;
          if (!(bytes instanceof Uint8Array)) {
            if (bytes instanceof ArrayBuffer) {
              bytes = new Uint8Array(bytes);
            } else if (ArrayBuffer.isView(bytes)) {
              bytes = new Uint8Array(
                bytes.buffer,
                bytes.byteOffset,
                bytes.byteLength
              );
            } else {
              finish({ error: "recovery bytes are not binary" });
              return;
            }
          }
          let binary = "";
          for (let i = 0; i < bytes.length; i += 0x8000) {
            binary += String.fromCharCode.apply(
              null,
              bytes.subarray(i, i + 0x8000)
            );
          }
          finish({
            name: record.name,
            timestamp: record.timestamp,
            untitled: record.untitled === true,
            bytes: btoa(binary),
          });
        };
        tx.onerror = () => {
          db.close();
          finish({ error: String(tx.error || "transaction failed") });
        };
        tx.onabort = () => {
          db.close();
          finish({ error: String(tx.error || "transaction aborted") });
        };
      } catch (error) {
        db.close();
        finish({ error: String(error) });
      }
    };
  }
}
"""

FEED_INPUT_JS = r"""
const input = window.__simpSmoke.fileInput;
if (!input) return false;
const raw = atob(arguments[1]);
const bytes = new Uint8Array(raw.length);
for (let i = 0; i < raw.length; i += 1) bytes[i] = raw.charCodeAt(i);
const file = new File([bytes], arguments[0], { type: "application/octet-stream" });
const originalArrayBuffer = file.arrayBuffer.bind(file);
file.arrayBuffer = async () => {
  const buffer = await originalArrayBuffer();
  window.__simpSmoke.fallbackReads += 1;
  return buffer;
};
const transfer = new DataTransfer();
transfer.items.add(file);
input.files = transfer.files;
input.dispatchEvent(new Event("change"));
return true;
"""


def require(condition, message):
    if not condition:
        raise SmokeError(message)


def snapshot(client):
    state = client.js(COUNTERS_JS)
    state.setdefault("handles", {})
    return state


def handle_counts(state, name):
    return state["handles"].get(
        name, {"reads": 0, "writes": 0, "attempts": 0, "completes": 0, "aborts": 0}
    )


def wait_snapshot(client, description, predicate, timeout):
    def check():
        state = snapshot(client)
        return state if predicate(state) else None

    return wait_for(description, check, timeout)


def wait_reads(client, name, count, description, timeout):
    return wait_snapshot(
        client,
        description,
        lambda state: handle_counts(state, name)["reads"] >= count,
        timeout,
    )


def wait_writes(client, name, count, description, timeout):
    state = wait_snapshot(
        client,
        description,
        lambda state: handle_counts(state, name)["writes"] >= count,
        timeout,
    )
    settle(client)
    return snapshot(client)


def read_settings(client):
    text = client.js(
        "return localStorage.getItem(arguments[0]);", [SETTINGS_KEY]
    )
    if not text:
        return None
    return json.loads(text)


RECOVERY_BRIDGE_JS = r"""
const done = arguments[arguments.length - 1];
(async () => {
  try {
    const source = await (await fetch("/pkg/simp_app.js")).text();
    const match = source.match(/from '\.\/(snippets\/[^']+\/inline0\.js)'/);
    if (!match) throw new Error("inline recovery bridge import not found");
    const inline = await import("/pkg/" + match[1]);
    const size = 6 * 1024 * 1024;
    const large = new Uint8Array(size);
    let sum = 0;
    for (let i = 0; i < size; i++) {
      const value = (i * 31 + 7) & 255;
      large[i] = value;
      sum = (sum + value) >>> 0;
    }
    const stored = await inline.simp_store_recovery("large.simp", large, false);
    if (!stored || stored.ok !== true) {
      throw new Error("large store failed: " + JSON.stringify(stored));
    }
    if (localStorage.getItem("simp.recovery.v1") !== null) {
      throw new Error("large store wrote legacy localStorage");
    }
    const loaded = await inline.simp_load_recovery();
    if (
      !loaded ||
      loaded.error ||
      loaded.name !== "large.simp" ||
      loaded.untitled !== false ||
      !(loaded.bytes instanceof Uint8Array) ||
      loaded.bytes.length !== size
    ) {
      throw new Error("large load failed: " + JSON.stringify(loaded));
    }
    let loadedSum = 0;
    for (let i = 0; i < size; i++) {
      if (loaded.bytes[i] !== large[i]) {
        throw new Error("large recovery byte changed at " + i);
      }
      loadedSum = (loadedSum + loaded.bytes[i]) >>> 0;
    }
    if (loadedSum !== sum) throw new Error("large recovery checksum changed");
    const cleared = await inline.simp_clear_recovery();
    if (!cleared || cleared.ok !== true) {
      throw new Error("large clear failed: " + JSON.stringify(cleared));
    }
    if ((await inline.simp_load_recovery()) !== null) {
      throw new Error("large recovery remained after clear");
    }
    const legacyKey = "simp.recovery.v1";
    const olderLegacy = {
      name: "legacy-old.simp",
      timestamp: "2000-01-01 00:00:00 UTC",
      untitled: true,
      bytes: btoa(String.fromCharCode(4, 5, 6)),
    };
    await inline.simp_store_recovery(
      "idb-new.simp",
      new Uint8Array([1, 2, 3]),
      false
    );
    localStorage.setItem(legacyKey, JSON.stringify(olderLegacy));
    const kept = await inline.simp_load_recovery();
    if (
      !kept ||
      kept.error ||
      kept.name !== "idb-new.simp" ||
      localStorage.getItem(legacyKey) !== null
    ) {
      throw new Error("older legacy copy replaced the IndexedDB copy");
    }
    const keptBytes = kept.bytes instanceof Uint8Array ? Array.from(kept.bytes) : [];
    if (keptBytes.join(",") !== "1,2,3") {
      throw new Error("kept IndexedDB bytes changed");
    }
    const newerLegacy = {
      name: "legacy-new.simp",
      timestamp: "2999-01-01 00:00:00 UTC",
      untitled: true,
      bytes: btoa(String.fromCharCode(7, 8, 9)),
    };
    localStorage.setItem(legacyKey, JSON.stringify(newerLegacy));
    const migrated = await inline.simp_load_recovery();
    if (
      !migrated ||
      migrated.error ||
      migrated.name !== "legacy-new.simp" ||
      migrated.timestamp !== newerLegacy.timestamp ||
      migrated.untitled !== true ||
      localStorage.getItem(legacyKey) !== null
    ) {
      throw new Error(
        "newer legacy copy did not migrate over IndexedDB: " + JSON.stringify(migrated)
      );
    }
    const migratedBytes =
      migrated.bytes instanceof Uint8Array ? Array.from(migrated.bytes) : [];
    if (migratedBytes.join(",") !== "7,8,9") {
      throw new Error("migrated legacy bytes changed");
    }
    const persisted = await inline.simp_load_recovery();
    if (
      !persisted ||
      persisted.name !== "legacy-new.simp" ||
      persisted.timestamp !== newerLegacy.timestamp ||
      localStorage.getItem(legacyKey) !== null
    ) {
      throw new Error("migrated legacy copy was not saved to IndexedDB");
    }
    const finalClear = await inline.simp_clear_recovery();
    if (!finalClear || finalClear.ok !== true) {
      throw new Error("legacy precedence clear failed: " + JSON.stringify(finalClear));
    }
    if ((await inline.simp_load_recovery()) !== null) {
      throw new Error("legacy precedence test cleanup left a record");
    }
    const slowBytes = new Uint8Array(256 * 1024);
    const slow = inline.simp_store_recovery("slow.simp", slowBytes, false);
    const staleClear = inline.simp_clear_recovery();
    const urgent = inline.simp_store_recovery(
      "urgent.simp",
      new Uint8Array([9, 8, 7]),
      true,
      true
    );
    await Promise.all([slow, staleClear, urgent]);
    const afterUrgent = await inline.simp_load_recovery();
    if (
      !afterUrgent ||
      afterUrgent.error ||
      afterUrgent.name !== "urgent.simp" ||
      afterUrgent.untitled !== true
    ) {
      throw new Error(
        "urgent store was overwritten or lost: " + JSON.stringify(afterUrgent)
      );
    }
    const urgentBytes =
      afterUrgent.bytes instanceof Uint8Array ? Array.from(afterUrgent.bytes) : [];
    if (urgentBytes.join(",") !== "9,8,7") {
      throw new Error("urgent recovery bytes changed");
    }
    const urgentClear = await inline.simp_clear_recovery();
    if (!urgentClear || urgentClear.ok !== true) {
      throw new Error("urgent clear failed: " + JSON.stringify(urgentClear));
    }
    if ((await inline.simp_load_recovery()) !== null) {
      throw new Error("urgent test cleanup left a record");
    }
    done({ ok: true, size });
  } catch (error) {
    done({ error: String(error && error.stack ? error.stack : error) });
  }
})();
"""


def read_recovery(client):
    result = client.async_js(
        READ_RECOVERY_JS,
        [RECOVERY_DB_NAME, RECOVERY_STORE, RECOVERY_RECORD_KEY],
    )
    if result is None:
        return None
    if not isinstance(result, dict):
        raise SmokeError(f"unexpected recovery record: {result!r}")
    if "error" in result:
        raise SmokeError(
            f"could not read recovery copy from IndexedDB: {result['error']}"
        )
    return result


def read_legacy_recovery(client):
    return client.js(
        "return localStorage.getItem(arguments[0]);", [LEGACY_RECOVERY_KEY]
    )


def wait_recovery(client, description, predicate, timeout):
    def check():
        record = read_recovery(client)
        return record if record is not None and predicate(record) else None

    return wait_for(description, check, timeout)


def viewport_size(client, context):
    dims = client.js("return {w: window.innerWidth, h: window.innerHeight};")
    require(dims["w"] >= 900, f"viewport too narrow for the {context}: {dims}")
    return dims


def reload_editor(client, timeout, frames=5):
    client.refresh()
    wait_boot(client, timeout)
    settle(client, frames)


def recovery_time(record):
    timestamp = record.get("timestamp")
    require(
        isinstance(timestamp, str) and timestamp.strip(),
        f"recovery copy has no timestamp: {timestamp!r}",
    )
    try:
        return datetime.strptime(timestamp, "%Y-%m-%d %H:%M:%S UTC")
    except ValueError as error:
        raise SmokeError(f"recovery copy has a bad timestamp: {timestamp!r} ({error})")


def drag(client, x, y, to_x, to_y):
    actions = [
        {
            "type": "pointer",
            "id": "mouse",
            "parameters": {"pointerType": "mouse"},
            "actions": [
                {
                    "type": "pointerMove",
                    "duration": 50,
                    "x": int(round(x)),
                    "y": int(round(y)),
                    "origin": "viewport",
                },
                {"type": "pause", "duration": 50},
                {"type": "pointerDown", "button": 0},
                {"type": "pause", "duration": 50},
                {
                    "type": "pointerMove",
                    "duration": 100,
                    "x": int(round(to_x)),
                    "y": int(round(to_y)),
                    "origin": "viewport",
                },
                {"type": "pause", "duration": 50},
                {"type": "pointerUp", "button": 0},
            ],
        }
    ]
    client.perform(actions)
    client.release()


TOUCH_PROBE_JS = r"""
const log = {
  touchstart: 0,
  touchmove: 0,
  touchend: 0,
  touchcancel: 0,
  pointerdown: 0,
  pointermove: 0,
  pointerup: 0,
  pointercancel: 0,
  pointerTypes: [],
  lastPointer: null,
  lastTouch: null,
};
window.__simpTouchLog = log;
function recordPointer(kind) {
  return (event) => {
    log[kind] += 1;
    const value = event.pointerType || "";
    if (value && !log.pointerTypes.includes(value)) log.pointerTypes.push(value);
    log.lastPointer = {
      id: event.pointerId,
      type: value,
      x: event.clientX,
      y: event.clientY,
    };
  };
}
window.addEventListener("touchstart", (event) => {
  log.touchstart += 1;
  const touch = event.changedTouches && event.changedTouches[0];
  if (touch) log.lastTouch = { id: touch.identifier };
}, true);
window.addEventListener("touchmove", () => { log.touchmove += 1; }, true);
window.addEventListener("touchend", () => { log.touchend += 1; }, true);
window.addEventListener("touchcancel", () => { log.touchcancel += 1; }, true);
window.addEventListener("pointerdown", recordPointer("pointerdown"), true);
window.addEventListener("pointermove", recordPointer("pointermove"), true);
window.addEventListener("pointerup", recordPointer("pointerup"), true);
window.addEventListener("pointercancel", () => { log.pointercancel += 1; }, true);
return true;
"""

TOUCH_STATUS_JS = r"""
const log = window.__simpTouchLog || {};
const canvas = document.querySelector("canvas");
const rect = canvas ? canvas.getBoundingClientRect() : null;
return {
  w: window.innerWidth,
  h: window.innerHeight,
  maxTouchPoints: navigator.maxTouchPoints || 0,
  ontouchstart: "ontouchstart" in window,
  coarse: window.matchMedia ? window.matchMedia("(pointer: coarse)").matches : false,
  canvas: rect ? { x: rect.x, y: rect.y, w: rect.width, h: rect.height } : null,
  touchstart: log.touchstart || 0,
  touchmove: log.touchmove || 0,
  touchend: log.touchend || 0,
  touchcancel: log.touchcancel || 0,
  pointerdown: log.pointerdown || 0,
  pointermove: log.pointermove || 0,
  pointerup: log.pointerup || 0,
  pointercancel: log.pointercancel || 0,
  pointerTypes: (log.pointerTypes || []).slice(),
  lastPointer: log.lastPointer || null,
  lastTouch: log.lastTouch || null,
};
"""


def set_browser_viewport(client, width, height, context):
    dims = client.js(
        "return {w: innerWidth, h: innerHeight, ow: outerWidth, oh: outerHeight};"
    )
    chrome_h = max(dims["oh"] - dims["h"], 1)
    for _ in range(6):
        client.command(
            "WebDriver:SetWindowRect",
            {"width": int(width), "height": int(height + chrome_h)},
        )
        time.sleep(0.15)
        dims = client.js(
            "return {w: innerWidth, h: innerHeight, ow: outerWidth, oh: outerHeight};"
        )
        if dims.get("w") == width and dims.get("h") == height:
            settle(client, frames=4)
            return dims
        chrome_h = max(dims["oh"] - dims["h"], 1)
    raise SmokeError(
        f"could not set the {context} viewport to {width}x{height}: {dims}"
    )


def touch_tap(client, x, y):
    actions = [
        {
            "type": "pointer",
            "id": "touch",
            "parameters": {"pointerType": "touch"},
            "actions": [
                {
                    "type": "pointerMove",
                    "duration": 30,
                    "x": int(round(x)),
                    "y": int(round(y)),
                    "origin": "viewport",
                },
                {"type": "pause", "duration": 60},
                {"type": "pointerDown", "button": 0},
                {"type": "pause", "duration": 60},
                {"type": "pointerUp", "button": 0},
                {"type": "pause", "duration": 60},
            ],
        }
    ]
    client.perform(actions)
    client.release()


def touch_drag(client, x, y, to_x, to_y, steps=10, hold=False):
    actions = [
        {
            "type": "pointerMove",
            "duration": 30,
            "x": int(round(x)),
            "y": int(round(y)),
            "origin": "viewport",
        },
        {"type": "pause", "duration": 60},
        {"type": "pointerDown", "button": 0},
        {"type": "pause", "duration": 100},
    ]
    for index in range(1, steps + 1):
        actions.append(
            {
                "type": "pointerMove",
                "duration": 30,
                "x": int(round(x + (to_x - x) * index / steps)),
                "y": int(round(y + (to_y - y) * index / steps)),
                "origin": "viewport",
            }
        )
        actions.append({"type": "pause", "duration": 15})
    actions.append({"type": "pause", "duration": 200})
    if not hold:
        actions.append({"type": "pointerUp", "button": 0})
        actions.append({"type": "pause", "duration": 60})
    client.perform(
        [
            {
                "type": "pointer",
                "id": "touch",
                "parameters": {"pointerType": "touch"},
                "actions": actions,
            }
        ]
    )
    if not hold:
        client.release()


def touch_move(client, to_x, to_y, steps=4):
    actions = []
    for index in range(1, steps + 1):
        actions.append(
            {
                "type": "pointerMove",
                "duration": 30,
                "x": int(round(to_x)),
                "y": int(round(to_y)),
                "origin": "viewport",
            }
        )
        actions.append({"type": "pause", "duration": 15})
    actions.append({"type": "pause", "duration": 150})
    client.perform(
        [
            {
                "type": "pointer",
                "id": "touch",
                "parameters": {"pointerType": "touch"},
                "actions": actions,
            }
        ]
    )


def touch_second_tap(client, x, y):
    client.perform(
        [
            {
                "type": "pointer",
                "id": "finger2",
                "parameters": {"pointerType": "touch"},
                "actions": [
                    {
                        "type": "pointerMove",
                        "duration": 30,
                        "x": int(round(x)),
                        "y": int(round(y)),
                        "origin": "viewport",
                    },
                    {"type": "pause", "duration": 60},
                    {"type": "pointerDown", "button": 0},
                    {"type": "pause", "duration": 60},
                    {"type": "pointerUp", "button": 0},
                    {"type": "pause", "duration": 60},
                ],
            }
        ]
    )


def dispatch_pointer_cancel(client):
    status = client.js(TOUCH_STATUS_JS)
    pointer = status.get("lastPointer") or {}
    require(
        isinstance(pointer.get("id"), (int, float)),
        f"touch pointer cancel needs an active pointer: {pointer!r}",
    )
    client.js(
        """
const canvas = document.querySelector("canvas");
const [id, type, x, y] = arguments;
canvas.dispatchEvent(new PointerEvent("pointercancel", {
  bubbles: true,
  cancelable: true,
  pointerId: id,
  pointerType: type,
  isPrimary: true,
  button: 0,
  buttons: 0,
  clientX: x,
  clientY: y,
}));
return true;
""",
        [pointer["id"], pointer.get("type") or "touch", pointer["x"], pointer["y"]],
    )


def dispatch_touch_cancel(client):
    status = client.js(TOUCH_STATUS_JS)
    touch = status.get("lastTouch") or {}
    pointer = status.get("lastPointer") or {}
    require(
        isinstance(touch.get("id"), (int, float)),
        f"touch cancel needs a touch identifier: {touch!r}",
    )
    client.js(
        """
const canvas = document.querySelector("canvas");
const [id, x, y] = arguments;
const touch = new Touch({
  identifier: id,
  target: canvas,
  clientX: x,
  clientY: y,
});
canvas.dispatchEvent(new TouchEvent("touchcancel", {
  bubbles: true,
  cancelable: true,
  touches: [],
  targetTouches: [],
  changedTouches: [touch],
}));
return true;
""",
        [touch["id"], pointer.get("x", 0), pointer.get("y", 0)],
    )


def touch_release(client):
    client.perform(
        [
            {
                "type": "pointer",
                "id": "touch",
                "parameters": {"pointerType": "touch"},
                "actions": [
                    {"type": "pointerUp", "button": 0},
                    {"type": "pause", "duration": 100},
                ],
            }
        ]
    )
    settle(client, frames=4)
    client.release()
    settle(client, frames=4)


def require_touch_layout(client, width, height, context):
    status = client.js(TOUCH_STATUS_JS)
    require(
        status.get("w") == width and status.get("h") == height,
        f"{context}: viewport is {status.get('w')}x{status.get('h')}, expected {width}x{height}",
    )
    canvas = status.get("canvas") or {}
    require(
        abs(canvas.get("x", 99)) <= 1
        and abs(canvas.get("y", 99)) <= 1
        and abs(canvas.get("w", 0) - width) <= 1
        and abs(canvas.get("h", 0) - height) <= 1,
        f"{context}: canvas does not fill the {width}x{height} viewport: {canvas}",
    )
    require(
        status.get("maxTouchPoints", 0) >= 1
        and status.get("ontouchstart") is True
        and status.get("coarse") is True,
        f"{context}: touch input is not enabled: {status}",
    )
    return status


def open_document_fixture(client, name, doc, timeout, context):
    client.js(INJECT_JS)
    data = json.dumps(doc, separators=(",", ":")).encode("utf-8")
    arm_open(client, name, data)
    hotkey(client, [CTRL], "o")
    wait_reads(client, name, 1, f"Open {name} for {context}", timeout)
    settle(client)


def save_document_fixture(
    client, timeout, name, writes, description, keep_pointer=False
):
    if keep_pointer:
        press_key_held(client, "s", [CTRL])
    else:
        hotkey(client, [CTRL], "s")
    state = wait_snapshot(
        client,
        description,
        lambda current: handle_counts(current, name)["writes"] >= writes
        and handle_counts(current, name)["completes"] >= writes,
        timeout,
    )
    require(
        state["saveCalls"] == 0 and not state["downloads"],
        f"{description}: Save used a picker or download",
    )
    settle(client, frames=2)
    raw = base64.b64decode(client.js(HANDLE_DATA_JS, [name]))
    try:
        return json.loads(raw.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as error:
        raise SmokeError(f"{description}: not SIMP JSON: {error}")


def click_recovery_button(client, restore):
    dims = viewport_size(client, "recovery dialog")
    offset = (
        RECOVERY_RESTORE_FROM_CENTER_X
        if restore
        else RECOVERY_DISCARD_FROM_CENTER_X
    )
    click(
        client,
        dims["w"] / 2.0 + offset,
        dims["h"] / 2.0 + RECOVERY_BUTTON_FROM_CENTER_Y,
    )


def arm_open(client, name, data, get_file_error=False, delay_ms=0):
    spec = {"name": name, "bytesB64": base64.b64encode(data).decode("ascii")}
    if get_file_error:
        spec["getFileError"] = True
    if delay_ms:
        spec["delayMs"] = delay_ms
    client.js("window.__simpSmoke.nextOpen = arguments[0]; return true;", [spec])


def arm_open_error(client, message="open denied"):
    client.js(
        "window.__simpSmoke.nextOpen = arguments[0]; return true;",
        [{"error": message, "errorName": "NotAllowedError"}],
    )


def arm_save(client, name, fail_writes=0, close_delay_ms=0):
    spec = {"name": name, "cancel": False}
    if fail_writes:
        spec["failWrites"] = fail_writes
    if close_delay_ms:
        spec["closeDelayMs"] = close_delay_ms
    client.js(
        "window.__simpSmoke.nextSave = arguments[0]; return true;",
        [spec],
    )


def arm_save_error(client, message="save denied"):
    client.js(
        "window.__simpSmoke.nextSave = arguments[0]; return true;",
        [{"error": message, "errorName": "NotAllowedError"}],
    )


def arm_save_cancel(client):
    client.js(
        "window.__simpSmoke.nextSave = { name: 'ignored.simp', cancel: true };"
        " return true;"
    )


def expect_cube_data(data_b64, context):
    require(data_b64, f"{context}: bytes are empty")
    data = base64.b64decode(data_b64)
    try:
        doc = json.loads(data.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as error:
        raise SmokeError(f"{context}: bytes are not SIMP JSON: {error}")
    require(doc.get("format") == "simp", f"{context}: JSON is not a SIMP document")
    require(
        len(doc.get("positions", [])) == 8 and len(doc.get("faces", [])) == 6,
        f"{context}: document is not the 8-vertex, 6-face cube",
    )
    return len(data)


def expect_cube_handle(client, state, name, writes, context):
    handle = handle_counts(state, name)
    require(
        handle["writes"] == writes,
        f"{context}: {name} has {handle['writes']} writes, expected {writes}",
    )
    data_b64 = client.js(HANDLE_DATA_JS, [name])
    return expect_cube_data(data_b64, context)


def feed_file_input(client, name, data):
    return client.js(
        FEED_INPUT_JS,
        [name, base64.b64encode(data).decode("ascii")],
    )


def cancel_file_input(client):
    return client.js(
        "const input = window.__simpSmoke.fileInput;"
        " if (!input) return false;"
        " input.dispatchEvent(new Event('change')); return true;"
    )


def clear_recovery_bridge(client):
    result = client.async_js(
        r"""
const done = arguments[arguments.length - 1];
(async () => {
  try {
    const source = await (await fetch("/pkg/simp_app.js")).text();
    const match = source.match(/from '\.\/(snippets\/[^']+\/inline0\.js)'/);
    if (!match) throw new Error("inline recovery bridge import not found");
    const inline = await import("/pkg/" + match[1]);
    done(await inline.simp_clear_recovery());
  } catch (error) {
    done({ error: String(error) });
  }
})();
"""
    )
    require(
        isinstance(result, dict) and result.get("ok") is True,
        f"could not clear the recovery copy: {result!r}",
    )


def save_and_wait(client, name, writes, description, timeout):
    hotkey(client, [CTRL], "s")
    return wait_writes(client, name, writes, description, timeout)


def run_checks(client, args):
    timeout = args.timeout
    fixture = json.dumps(CUBE_DOC, separators=(",", ":")).encode("utf-8")
    client.js(INJECT_JS)

    note = client.js(
        "const note = document.getElementById('demo-note');"
        " return note ? note.textContent : '';"
    )
    lower_note = note.lower() if isinstance(note, str) else ""
    require(
        isinstance(note, str)
        and "browser demo" in lower_note
        and "generator" in lower_note
        and "export" in lower_note
        and "uv unwrap" in lower_note
        and "release version" in lower_note,
        f"page demo note is missing the browser-only reminder: {note!r}",
    )
    print("ok: page note says this is a browser demo and some features are Release-only")

    check_browser_demo_notes(client, timeout, args.screenshots, fixture)
    client.js(INJECT_JS)

    # Open through the mocked browser open picker.
    arm_open(client, "cube.simp", fixture)
    hotkey(client, [CTRL], "o")
    wait_reads(client, "cube.simp", 1, "Open to read cube.simp", timeout)
    settle(client)
    state = snapshot(client)
    require(state["openCalls"] == 1, f"Open did not call the open picker once: {state['openCalls']}")
    require(
        not state["saveCalls"] and not state["downloads"],
        "Open must not call the save picker or download",
    )

    # Save must overwrite the open handle and not open a picker or download.
    state = save_and_wait(client, "cube.simp", 1, "Save to write cube.simp", timeout)
    require(
        state["saveCalls"] == 0 and not state["downloads"],
        "Save used a picker or download instead of the open handle",
    )
    size = expect_cube_handle(client, state, "cube.simp", 1, "Save after Open")
    print(f"ok: Save overwrote cube.simp ({size} bytes)")
    if args.screenshots:
        client.screenshot(args.screenshots / "01-open-save.png")

    # Save As switches to a new handle, and Save overwrites that new handle.
    arm_save(client, "saved-copy.simp")
    hotkey(client, [CTRL, SHIFT], "s")
    state = wait_writes(
        client, "saved-copy.simp", 1, "Save As to write saved-copy.simp", timeout
    )
    require(
        state["saveCalls"] == 1 and not state["downloads"],
        "Save As did not use the save picker exactly once",
    )
    expect_cube_handle(client, state, "saved-copy.simp", 1, "Save As")

    state = save_and_wait(
        client, "saved-copy.simp", 2, "Save to overwrite saved-copy.simp", timeout
    )
    require(
        state["saveCalls"] == 1 and not state["downloads"],
        "Save after Save As used a picker or download",
    )
    require(
        handle_counts(state, "cube.simp")["writes"] == 1,
        "Save after Save As wrote the old handle",
    )
    expect_cube_handle(client, state, "saved-copy.simp", 2, "Save after Save As")
    print("ok: Save As switched the handle and Save overwrote the new handle")

    # A cancelled Save As keeps the existing handle for the next Save.
    arm_save_cancel(client)
    hotkey(client, [CTRL, SHIFT], "s")
    state = wait_snapshot(
        client,
        "cancelled Save As to call the save picker",
        lambda current: current["saveCalls"] >= 2,
        timeout,
    )
    settle(client)
    state = snapshot(client)
    require(
        handle_counts(state, "saved-copy.simp")["writes"] == 2,
        "cancelled Save As wrote the current handle",
    )
    require(
        not state["downloads"],
        "cancelled Save As downloaded instead of cancelling",
    )

    state = save_and_wait(
        client,
        "saved-copy.simp",
        3,
        "Save after cancelled Save As to overwrite saved-copy.simp",
        timeout,
    )
    require(
        state["saveCalls"] == 2 and not state["downloads"],
        "Save after cancelled Save As used a picker or download",
    )
    require(
        handle_counts(state, "saved-copy.simp")["writes"] == 3,
        "Save after cancelled Save As did not overwrite the handle",
    )

    # A failed Open keeps the handle too, so the next Save still overwrites it.
    arm_open(client, "broken.simp", b"not a simp file")
    hotkey(client, [CTRL], "o")
    wait_reads(client, "broken.simp", 1, "failed Open to read broken.simp", timeout)
    settle(client)
    state = snapshot(client)
    require(state["openCalls"] == 2, "failed Open did not call the open picker")
    require(
        handle_counts(state, "saved-copy.simp")["writes"] == 3,
        "failed Open wrote a file",
    )
    require(not state["downloads"], "failed Open downloaded a file")

    state = save_and_wait(
        client,
        "saved-copy.simp",
        4,
        "Save after failed Open to overwrite saved-copy.simp",
        timeout,
    )
    require(
        state["openCalls"] == 2
        and state["saveCalls"] == 2
        and not state["downloads"],
        "Save after failed Open used a picker or download",
    )
    expect_cube_handle(
        client, state, "saved-copy.simp", 4, "Save after failed Open"
    )
    print("ok: cancelled Save As and failed Open kept the handle")
    if args.screenshots:
        client.screenshot(args.screenshots / "02-save-handle.png")

    # A cancelled Open also keeps the handle for the next Save.
    hotkey(client, [CTRL], "o")
    state = wait_snapshot(
        client,
        "cancelled Open to call the open picker",
        lambda current: current["openCalls"] >= 3,
        timeout,
    )
    settle(client, frames=5)
    state = snapshot(client)
    require(
        handle_counts(state, "saved-copy.simp")["writes"] == 4,
        "cancelled Open wrote the current handle",
    )
    require(
        not state["downloads"],
        "cancelled Open downloaded a file",
    )
    state = save_and_wait(
        client,
        "saved-copy.simp",
        5,
        "Save after cancelled Open to overwrite saved-copy.simp",
        timeout,
    )
    require(
        state["openCalls"] == 3
        and state["saveCalls"] == 2
        and not state["downloads"],
        "Save after cancelled Open used a picker or download",
    )
    expect_cube_handle(
        client, state, "saved-copy.simp", 5, "Save after cancelled Open"
    )
    print("ok: cancelled Open kept the handle")

    # A failed write through the handle keeps it for the next Save.
    client.js(
        "window.__simpSmoke.handles['saved-copy.simp'].failWrites = 1;"
        " return true;"
    )
    hotkey(client, [CTRL], "s")
    wait_snapshot(
        client,
        "failed Save to try saved-copy.simp",
        lambda current: handle_counts(current, "saved-copy.simp")["attempts"] >= 6,
        timeout,
    )
    settle(client, frames=5)
    state = snapshot(client)
    require(
        handle_counts(state, "saved-copy.simp")["writes"] == 5,
        "failed Save changed the current handle",
    )
    require(
        handle_counts(state, "saved-copy.simp")["aborts"] == 1,
        "failed Save did not abort its writable",
    )
    require(
        state["saveCalls"] == 2 and not state["downloads"],
        "failed Save used a picker or download",
    )
    state = save_and_wait(
        client,
        "saved-copy.simp",
        6,
        "Save retry after failed Save to overwrite saved-copy.simp",
        timeout,
    )
    require(
        state["saveCalls"] == 2 and not state["downloads"],
        "Save retry after failed Save used a picker or download",
    )
    expect_cube_handle(
        client, state, "saved-copy.simp", 6, "Save retry after failed Save"
    )
    print("ok: failed Save kept the handle for retry")

    # A failed Save As write keeps the old handle too.
    arm_save(client, "denied.simp", fail_writes=1)
    hotkey(client, [CTRL, SHIFT], "s")
    wait_snapshot(
        client,
        "failed Save As to try denied.simp",
        lambda current: handle_counts(current, "denied.simp")["attempts"] >= 1,
        timeout,
    )
    settle(client, frames=5)
    state = snapshot(client)
    require(
        state["saveCalls"] == 3 and not state["downloads"],
        "failed Save As used a picker or download",
    )
    require(
        handle_counts(state, "denied.simp")["writes"] == 0,
        "failed Save As wrote denied.simp",
    )
    require(
        handle_counts(state, "denied.simp")["aborts"] == 1,
        "failed Save As did not abort its writable",
    )
    require(
        handle_counts(state, "saved-copy.simp")["writes"] == 6,
        "failed Save As wrote the old handle",
    )
    state = save_and_wait(
        client,
        "saved-copy.simp",
        7,
        "Save after failed Save As to overwrite saved-copy.simp",
        timeout,
    )
    require(
        state["saveCalls"] == 3
        and not state["downloads"]
        and handle_counts(state, "denied.simp")["writes"] == 0,
        "Save after failed Save As used a picker, download or new handle",
    )
    expect_cube_handle(
        client, state, "saved-copy.simp", 7, "Save after failed Save As"
    )
    print("ok: failed Save As kept the old handle")

    # A getFile() failure keeps the handle too.
    arm_open(client, "unreadable.simp", fixture, get_file_error=True)
    hotkey(client, [CTRL], "o")
    wait_reads(client, "unreadable.simp", 1, "failed Open read of unreadable.simp", timeout)
    settle(client, frames=5)
    state = snapshot(client)
    require(state["openCalls"] == 4, "failed Open read did not call the open picker")
    require(
        handle_counts(state, "unreadable.simp")["writes"] == 0,
        "failed Open read wrote unreadable.simp",
    )
    require(
        handle_counts(state, "saved-copy.simp")["writes"] == 7,
        "failed Open read wrote the old handle",
    )
    require(not state["downloads"], "failed Open read downloaded a file")
    state = save_and_wait(
        client,
        "saved-copy.simp",
        8,
        "Save after failed Open read to overwrite saved-copy.simp",
        timeout,
    )
    require(
        state["openCalls"] == 4
        and state["saveCalls"] == 3
        and not state["downloads"],
        "Save after failed Open read used a picker or download",
    )
    expect_cube_handle(
        client, state, "saved-copy.simp", 8, "Save after failed Open read"
    )
    print("ok: failed Open read kept the handle")

    # A rejecting open picker falls back to the file input; a cancelled input
    # keeps the current handle.
    arm_open_error(client, "open denied")
    hotkey(client, [CTRL], "o")
    state = wait_snapshot(
        client,
        "rejecting open picker to fall back to the file input",
        lambda current: current["openCalls"] >= 5 and current["inputClicks"] >= 1,
        timeout,
    )
    require(
        state["inputClicks"] == 1,
        f"unexpected file input clicks: {state['inputClicks']}",
    )
    require(
        cancel_file_input(client),
        "rejecting open picker did not create a file input",
    )
    settle(client, frames=5)
    state = snapshot(client)
    require(
        state["openCalls"] == 5
        and handle_counts(state, "saved-copy.simp")["writes"] == 8
        and not state["downloads"],
        "cancelled file input changed the handle or downloaded",
    )
    state = save_and_wait(
        client,
        "saved-copy.simp",
        9,
        "Save after rejected open picker to overwrite saved-copy.simp",
        timeout,
    )
    require(
        state["openCalls"] == 5
        and state["saveCalls"] == 3
        and not state["downloads"],
        "Save after rejected open picker used a picker or download",
    )
    expect_cube_handle(
        client, state, "saved-copy.simp", 9, "Save after rejected open picker"
    )
    print("ok: rejecting Open picker fell back to file input and kept the handle")

    # Edit during a slow save: the handle keeps the saved snapshot, the
    # document stays dirty with a recovery copy, and Ctrl+O waits.
    dims = viewport_size(client, "edit during save")
    require(
        read_recovery(client) is None,
        "recovery copy existed before the edit-during-save check",
    )
    client.js(
        "window.__simpSmoke.handles['saved-copy.simp'].closeDelayMs = 1200;"
        " return true;"
    )
    hotkey(client, [CTRL], "s")
    wait_snapshot(
        client,
        "delayed Save to start writing saved-copy.simp",
        lambda current: handle_counts(current, "saved-copy.simp")["writes"] >= 10
        and handle_counts(current, "saved-copy.simp")["completes"] == 9,
        timeout,
    )
    hotkey(client, [CTRL], "o")
    settle(client, frames=2)
    state = snapshot(client)
    require(
        state["openCalls"] == 5 and state["inputClicks"] == 1,
        "Open picker opened while a save was pending",
    )
    click(client, SHELF_CUBE_X, dims["h"] - SHELF_CUBE_FROM_BOTTOM)
    settle(client, frames=2)
    wait_snapshot(
        client,
        "delayed Save to finish saved-copy.simp",
        lambda current: handle_counts(current, "saved-copy.simp")["completes"] >= 10,
        timeout,
    )
    settle(client, frames=5)
    state = snapshot(client)
    require(
        handle_counts(state, "saved-copy.simp")["attempts"] == 11
        and handle_counts(state, "saved-copy.simp")["completes"] == 10
        and state["saveCalls"] == 3
        and not state["downloads"],
        "edit-during-save Save ended in the wrong handle state",
    )
    expect_cube_data(
        client.js(HANDLE_DATA_JS, ["saved-copy.simp"]),
        "saved handle during edit during save",
    )
    hidden = client.js(
        """
        try {
          Object.defineProperty(document, "hidden", {
            configurable: true,
            get: () => true,
          });
          document.dispatchEvent(new Event("visibilitychange"));
          return document.hidden === true;
        } catch (error) {
          return false;
        }
        """
    )
    require(hidden is True, "could not simulate a hidden page during save check")
    record = wait_recovery(
        client,
        "hidden flush after an edit during save",
        lambda current: current.get("name") == "saved-copy.simp"
        and current.get("untitled") is False
        and isinstance(current.get("bytes"), str)
        and bool(current.get("bytes")),
        timeout,
    )
    expect_cube_data(record["bytes"], "recovery copy after an edit during save")
    client.js(
        """
        delete document.hidden;
        document.dispatchEvent(new Event("visibilitychange"));
        return document.hidden;
        """
    )
    settle(client, frames=3)
    clear_recovery_bridge(client)
    wait_for(
        "cleared recovery copy after edit during save",
        lambda: read_recovery(client) is None,
        timeout,
    )
    client.js(
        "window.__simpSmoke.handles['saved-copy.simp'].closeDelayMs = 0;"
        " return true;"
    )
    hotkey(client, [CTRL], "z")
    settle(client, frames=3)
    print("ok: edit during save kept the document dirty and its recovery copy")

    # Open resolving while a Save is in flight keeps the new document and
    # handle, and ignores the old Save result.
    arm_open(client, "opened-during-save.simp", fixture, delay_ms=1000)
    client.js(
        "window.__simpSmoke.handles['saved-copy.simp'].closeDelayMs = 1500;"
        " return true;"
    )
    hotkey(client, [CTRL], "o")
    wait_snapshot(
        client,
        "delayed Open picker to start for opened-during-save.simp",
        lambda current: current["openCalls"] >= 6,
        timeout,
    )
    hotkey(client, [CTRL], "s")
    wait_snapshot(
        client,
        "Save to start before the delayed Open completes",
        lambda current: handle_counts(current, "saved-copy.simp")["writes"] >= 11
        and handle_counts(current, "saved-copy.simp")["completes"] == 10,
        timeout,
    )
    wait_reads(
        client,
        "opened-during-save.simp",
        1,
        "delayed Open to read opened-during-save.simp",
        timeout,
    )
    wait_snapshot(
        client,
        "Save during delayed Open to finish saved-copy.simp",
        lambda current: handle_counts(current, "saved-copy.simp")["completes"] >= 11,
        timeout,
    )
    settle(client, frames=5)
    state = snapshot(client)
    require(
        state["openCalls"] == 6
        and state["saveCalls"] == 3
        and handle_counts(state, "saved-copy.simp")["writes"] == 11
        and handle_counts(state, "opened-during-save.simp")["reads"] == 1
        and handle_counts(state, "opened-during-save.simp")["writes"] == 0
        and not state["downloads"],
        "Open during save did not keep the new document and handle",
    )
    state = save_and_wait(
        client,
        "opened-during-save.simp",
        1,
        "Save after Open during save to overwrite opened-during-save.simp",
        timeout,
    )
    require(
        state["openCalls"] == 6
        and state["saveCalls"] == 3
        and handle_counts(state, "saved-copy.simp")["writes"] == 11
        and not state["downloads"],
        "Save after Open during save overwrote the old handle or used a picker",
    )
    expect_cube_handle(
        client,
        state,
        "opened-during-save.simp",
        1,
        "Save after Open during save",
    )
    print("ok: Open during save kept the new document and handle")

    # A rejecting save picker falls back to a download and clears the old
    # handle, so the next Save downloads too.
    arm_save_error(client, "save denied")
    hotkey(client, [CTRL, SHIFT], "s")
    state = wait_snapshot(
        client,
        "rejecting save picker to download opened-during-save.simp",
        lambda current: current["downloads"] == ["opened-during-save.simp"]
        and current["downloadDataCount"] >= 1,
        timeout,
    )
    settle(client, frames=5)
    state = snapshot(client)
    require(
        state["openCalls"] == 6
        and state["saveCalls"] == 4
        and handle_counts(state, "saved-copy.simp")["writes"] == 11
        and handle_counts(state, "opened-during-save.simp")["writes"] == 1,
        "rejecting Save picker wrote a handle or used the wrong picker",
    )
    require(
        not state["downloadError"],
        f"rejecting Save picker download could not be read: {state['downloadError']}",
    )
    download = client.js(LAST_DOWNLOAD_JS)
    expect_cube_data(download["dataB64"], "rejecting Save picker download")
    hotkey(client, [CTRL], "s")
    state = wait_snapshot(
        client,
        "Save after rejecting save picker to download opened-during-save.simp",
        lambda current: current["downloads"]
        == ["opened-during-save.simp", "opened-during-save.simp"]
        and current["downloadDataCount"] >= 2,
        timeout,
    )
    settle(client, frames=5)
    state = snapshot(client)
    require(
        state["openCalls"] == 6
        and state["saveCalls"] == 4
        and handle_counts(state, "saved-copy.simp")["writes"] == 11
        and handle_counts(state, "opened-during-save.simp")["writes"] == 1,
        "Save after rejecting Save picker used the old handle",
    )
    require(
        not state["downloadError"],
        f"Save after rejecting Save picker could not be read: {state['downloadError']}",
    )
    download = client.js(LAST_DOWNLOAD_JS)
    expect_cube_data(download["dataB64"], "Save after rejecting Save picker download")
    print("ok: rejecting Save picker downloaded and cleared the old handle")

    # Actual Firefox fallback: remove the File System Access pickers, open
    # through the hidden file input, and let Save download the cube bytes.
    client.js(
        "delete window.showOpenFilePicker; delete window.showSaveFilePicker;"
        " return true;"
    )
    hotkey(client, [CTRL], "o")
    state = wait_snapshot(
        client,
        "fallback Open to request a file input",
        lambda current: current["inputClicks"] >= 2,
        timeout,
    )
    require(
        state["inputClicks"] == 2,
        f"unexpected fallback file input clicks: {state['inputClicks']}",
    )
    require(
        feed_file_input(client, "fallback.simp", fixture),
        "fallback file input was not captured",
    )
    wait_snapshot(
        client,
        "fallback file input to read fallback.simp",
        lambda current: current["fallbackReads"] >= 1,
        timeout,
    )
    settle(client)
    hotkey(client, [CTRL], "s")
    state = wait_snapshot(
        client,
        "Save without a handle to download fallback.simp",
        lambda current: current["downloads"]
        == ["opened-during-save.simp", "opened-during-save.simp", "fallback.simp"]
        and current["downloadDataCount"] >= 3,
        timeout,
    )
    settle(client)
    state = snapshot(client)
    require(
        state["openCalls"] == 6 and state["saveCalls"] == 4,
        "fallback Open or Save called a file picker",
    )
    require(
        handle_counts(state, "saved-copy.simp")["writes"] == 11
        and handle_counts(state, "opened-during-save.simp")["writes"] == 1,
        "fallback Save wrote an old handle",
    )
    require(
        state["downloads"]
        == ["opened-during-save.simp", "opened-during-save.simp", "fallback.simp"],
        f"downloaded {state['downloads']} instead of fallback.simp",
    )
    require(
        not state["downloadError"],
        f"fallback download could not be read: {state['downloadError']}",
    )
    download = client.js(LAST_DOWNLOAD_JS)
    size = expect_cube_data(download["dataB64"], "fallback Save download")
    print(f"ok: fallback file input Open and Save download worked ({size} bytes)")

    # Save As without a save picker also downloads the current file.
    hotkey(client, [CTRL, SHIFT], "s")
    state = wait_snapshot(
        client,
        "Save As without a save picker to download fallback.simp",
        lambda current: current["downloads"]
        == [
            "opened-during-save.simp",
            "opened-during-save.simp",
            "fallback.simp",
            "fallback.simp",
        ]
        and current["downloadDataCount"] >= 4,
        timeout,
    )
    settle(client)
    state = snapshot(client)
    require(
        state["openCalls"] == 6 and state["saveCalls"] == 4,
        "Save As fallback called a file picker",
    )
    require(
        handle_counts(state, "saved-copy.simp")["writes"] == 11
        and handle_counts(state, "opened-during-save.simp")["writes"] == 1,
        "Save As fallback wrote an old handle",
    )
    require(
        not state["downloadError"],
        f"Save As fallback download could not be read: {state['downloadError']}",
    )
    download = client.js(LAST_DOWNLOAD_JS)
    size = expect_cube_data(download["dataB64"], "fallback Save As download")
    print(
        f"ok: Save As without a save picker downloaded fallback.simp ({size} bytes)"
    )
    if args.screenshots:
        client.screenshot(args.screenshots / "03-fallback.png")

    # Settings: toggle the Settings-menu "Icons only" checkbox, reload, and
    # toggle it back. The second click only turns the setting off if the
    # reloaded app loaded the saved true value.
    dims = viewport_size(client, "settings menu check")
    click(client, dims["w"] - SETTINGS_ICON_FROM_RIGHT, SETTINGS_ICON_Y)
    settle(client)
    click(
        client,
        dims["w"] / 2.0 - SETTINGS_ICONS_ONLY_FROM_CENTER_X,
        SETTINGS_ICONS_ONLY_Y,
    )
    wait_for(
        "settings to save selection_icons_only=true",
        lambda: (read_settings(client) or {}).get("selection_icons_only") is True,
        timeout,
    )
    saved_settings = read_settings(client) or {}
    require(
        saved_settings.get("version") == 2,
        f"saved settings did not use version 2: {saved_settings!r}",
    )
    print("ok: settings menu checkbox saved selection_icons_only=true (version 2)")
    if args.screenshots:
        client.screenshot(args.screenshots / "04-settings-on.png")
    press_key(client, ESCAPE)
    settle(client)

    reload_editor(client, timeout)
    settings = read_settings(client)
    require(
        (settings or {}).get("selection_icons_only") is True
        and (settings or {}).get("version") == 2,
        "settings localStorage value did not survive reload",
    )
    click(client, dims["w"] - SETTINGS_ICON_FROM_RIGHT, SETTINGS_ICON_Y)
    settle(client)
    click(
        client,
        dims["w"] / 2.0 - SETTINGS_ICONS_ONLY_FROM_CENTER_X,
        SETTINGS_ICONS_ONLY_Y,
    )
    wait_for(
        "settings to toggle selection_icons_only=false after reload",
        lambda: (read_settings(client) or {}).get("selection_icons_only") is False,
        timeout,
    )
    print("ok: settings reloaded as on and toggled off")
    if args.screenshots:
        client.screenshot(args.screenshots / "05-settings-reloaded.png")
    press_key(client, ESCAPE)
    settle(client)

    check_generator_random(client, timeout)
    check_browser_generator_kinds(client, timeout)
    check_uv_editor_paint(client, timeout)
    check_vector_paint_render(client, timeout, args.screenshots)
    check_vector_tools_render(client, timeout, args.screenshots)
    check_recovery(client, timeout, args.screenshots, fixture)
    check_recovery_bridge(client)
    check_recovery_flush(client, timeout)
    check_recovery_close_tab(client, timeout)
    check_painted_recovery(client, timeout)
    check_rail_tools_and_fixed_delete(client, timeout, args.screenshots)
    check_animate_bone_drag_cancellation(client, timeout, args.screenshots)
    check_animate_timeline_pose_and_connected_add(client, timeout, args.screenshots)
    check_animate_presets(client, timeout, args.screenshots)
    check_mobile_touch_layout(client, timeout, args.screenshots)


def check_generator_random(client, timeout):
    """Click Random and Generate and compare additive generated parts."""
    fixture = json.dumps(CUBE_DOC, separators=(",", ":")).encode("utf-8")
    client.js(INJECT_JS)
    arm_open(client, "random.simp", fixture)
    hotkey(client, [CTRL], "o")
    wait_reads(client, "random.simp", 1, "Open random.simp for generator check", timeout)
    settle(client)
    dims = viewport_size(client, "generator random check")
    press_key(client, "n")
    settle(client, frames=3)

    def save_shape(writes, description):
        hotkey(client, [CTRL], "s")
        state = wait_snapshot(
            client,
            description,
            lambda current: handle_counts(current, "random.simp")["writes"] >= writes
            and handle_counts(current, "random.simp")["completes"] >= writes,
            timeout,
        )
        require(
            state["saveCalls"] == 0 and not state["downloads"],
            f"{description}: Save used a picker or download",
        )
        settle(client, frames=2)
        raw = base64.b64decode(client.js(HANDLE_DATA_JS, ["random.simp"]))
        try:
            return json.loads(raw.decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError) as error:
            raise SmokeError(f"{description}: not SIMP JSON: {error}")

    def click_generate(focused):
        y = GENERATOR_FOCUSED_GENERATE_Y if focused else GENERATOR_GENERATE_Y
        click(client, dims["w"] - GENERATOR_GENERATE_FROM_RIGHT, y)
        settle(client, frames=5)

    def random_generate(writes, description, focused):
        y = GENERATOR_FOCUSED_RANDOM_Y if focused else GENERATOR_RANDOM_Y
        click(client, dims["w"] - GENERATOR_RANDOM_FROM_RIGHT, y)
        settle(client, frames=3)
        click_generate(focused)
        return save_shape(writes, description)

    def generated_shape(previous, current, label, same):
        old = previous.get("positions", [])
        new = current.get("positions", [])
        delta = len(new) - len(old)
        require(delta >= 4, f"{label}: Generate did not append a new shape")
        require(
            new[: len(old)] == old,
            f"{label}: additive Generate moved the old vertices",
        )

        def relative(points):
            ox, oy, oz = points[0]
            return [(x - ox, y - oy, z - oz) for x, y, z in points]

        # The new part can be larger than the model it was added beside
        # (for example a bigger plant seed), so only compare equal-size tails.
        if len(old) >= delta:
            before = relative(old[-delta:])
            after = relative(new[-delta:])
            matches = all(
                max(abs(a - b) for a, b in zip(p, q)) < 1e-4
                for p, q in zip(before, after)
            )
        else:
            matches = False
        if same:
            require(matches, f"{label}: new shape does not repeat the visible seed")
        else:
            require(not matches, f"{label}: new shape did not change")

    first = random_generate(1, "Save after first Random Generate", focused=False)
    require(
        first.get("format") == "simp" and len(first.get("positions", [])) > 8,
        "first Random Generate did not add a shape to the cube",
    )
    second = random_generate(2, "Save after second Random Generate", focused=True)
    generated_shape(first, second, "Random", same=False)

    click(client, dims["w"] - GENERATOR_AUTO_FROM_RIGHT, GENERATOR_FOCUSED_AUTO_Y)
    settle(client, frames=2)
    click_generate(focused=True)
    third = save_shape(3, "Save after first Auto random seed Generate")
    generated_shape(second, third, "Auto random seed", same=False)
    click_generate(focused=True)
    fourth = save_shape(4, "Save after second Auto random seed Generate")
    generated_shape(third, fourth, "Auto random seed again", same=False)
    click(client, dims["w"] - GENERATOR_AUTO_FROM_RIGHT, GENERATOR_FOCUSED_AUTO_Y)
    settle(client, frames=2)
    click_generate(focused=True)
    repeated = save_shape(5, "Save after repeating the visible seed")
    generated_shape(fourth, repeated, "Repeat visible seed", same=True)
    fifth = random_generate(6, "Save after Random with auto seed off", focused=True)
    generated_shape(repeated, fifth, "Random with auto seed off", same=False)
    reload_editor(client, timeout)
    print(
        "ok: browser Random and Auto random seed added new shapes and repeated the visible seed"
    )


def check_browser_generator_kinds(client, timeout):
    """Generate a Fish and an Octopus, two kinds the browser demo now offers."""
    fixture = json.dumps(CUBE_DOC, separators=(",", ":")).encode("utf-8")
    client.js(INJECT_JS)
    arm_open(client, "browser-kinds.simp", fixture)
    hotkey(client, [CTRL], "o")
    wait_reads(
        client,
        "browser-kinds.simp",
        1,
        "Open browser-kinds.simp for browser generator kinds",
        timeout,
    )
    settle(client)
    dims = viewport_size(client, "browser generator kinds check")
    press_key(client, "n")
    settle(client, frames=3)

    def save_shape(writes, description):
        hotkey(client, [CTRL], "s")
        state = wait_snapshot(
            client,
            description,
            lambda current: handle_counts(current, "browser-kinds.simp")["writes"]
            >= writes
            and handle_counts(current, "browser-kinds.simp")["completes"] >= writes,
            timeout,
        )
        require(
            state["saveCalls"] == 0 and not state["downloads"],
            f"{description}: Save used a picker or download",
        )
        settle(client, frames=2)
        raw = base64.b64decode(client.js(HANDLE_DATA_JS, ["browser-kinds.simp"]))
        return json.loads(raw.decode("utf-8"))

    def same_prefix(positions, prefix):
        return len(positions) >= len(prefix) and all(
            max(abs(a - b) for a, b in zip(point, old)) < 1e-4
            for point, old in zip(positions[: len(prefix)], prefix)
        )

    click(client, dims["w"] - GENERATOR_CATEGORY_FROM_RIGHT, GENERATOR_CATEGORY_Y)
    settle(client, frames=3)
    click(client, dims["w"] - GENERATOR_SEA_LIFE_FROM_RIGHT, GENERATOR_SEA_LIFE_Y)
    settle(client, frames=3)

    def pick_type(row_y):
        click(client, dims["w"] - GENERATOR_TYPE_FROM_RIGHT, GENERATOR_TYPE_Y)
        # Let the type menu finish opening before clicking a row; an early
        # click misses the lower rows and leaves Coral selected.
        settle(client, frames=10)
        click(client, dims["w"] - GENERATOR_TYPE_LABEL_FROM_RIGHT, row_y)
        settle(client, frames=5)
        click(client, dims["w"] - GENERATOR_GENERATE_FROM_RIGHT, GENERATOR_GENERATE_Y)
        settle(client, frames=5)

    cube = CUBE_DOC.get("positions", [])
    cube_faces = CUBE_DOC.get("faces", [])
    # Native seed-0 size-1 Low `mesh.generate`: fish adds 60 positions and 92
    # faces; octopus adds 194 positions and 328 faces (checked with `simp run`).
    pick_type(GENERATOR_FISH_Y)
    fish = save_shape(1, "Save after browser Fish Generate")
    fish_positions = fish.get("positions", [])
    fish_faces = fish.get("faces", [])
    require(
        fish.get("format") == "simp"
        and len(fish_positions) == len(cube) + 60
        and len(fish_faces) == len(cube_faces) + 92
        and same_prefix(fish_positions, cube),
        "browser Fish Generate did not add the seed-0 low-poly fish "
        f"(expected {len(cube) + 60} positions and {len(cube_faces) + 92} faces, "
        f"got {len(fish_positions)} and {len(fish_faces)})",
    )
    # N hides the panel, so press it twice to clear Generator focus and bring
    # back the full panel with the Generator section in the same place.
    press_key(client, "n")
    settle(client, frames=3)
    press_key(client, "n")
    settle(client, frames=4)
    pick_type(GENERATOR_OCTOPUS_Y)
    octopus = save_shape(2, "Save after browser Octopus Generate")
    octopus_positions = octopus.get("positions", [])
    octopus_faces = octopus.get("faces", [])
    require(
        octopus.get("format") == "simp"
        and len(octopus_positions) == len(fish_positions) + 194
        and len(octopus_faces) == len(fish_faces) + 328
        and same_prefix(octopus_positions, fish_positions),
        "browser Octopus Generate did not add the seed-0 low-poly octopus "
        f"(expected {len(fish_positions) + 194} positions and "
        f"{len(fish_faces) + 328} faces, got {len(octopus_positions)} and "
        f"{len(octopus_faces)})",
    )

    reload_editor(client, timeout)
    print(
        "ok: browser Fish (+60 verts/92 faces) and Octopus (+194/328) "
        "generators added the expected low-poly shapes beside the cube"
    )


def type_text(client, text):
    for char in text:
        press_key(client, char)


def hover(client, x, y, wait=1.0):
    actions = [
        {
            "type": "pointer",
            "id": "mouse",
            "parameters": {"pointerType": "mouse"},
            "actions": [
                {
                    "type": "pointerMove",
                    "duration": 50,
                    "x": int(round(x)),
                    "y": int(round(y)),
                    "origin": "viewport",
                },
                {"type": "pause", "duration": int(wait * 1000)},
            ],
        }
    ]
    client.perform(actions)
    client.release()
    settle(client, frames=4)


def check_browser_demo_notes(client, timeout, screenshots, fixture):
    """Exercise missing Generator kind, export bar and Paint unwrap reminders."""
    reload_editor(client, timeout)

    def shot(name):
        if screenshots:
            client.screenshot(screenshots / name)

    def save_notes(min_writes, label):
        hotkey(client, [CTRL], "s")
        state = wait_snapshot(
            client,
            label,
            lambda current: handle_counts(current, "notes.simp")["writes"] >= min_writes
            and handle_counts(current, "notes.simp")["completes"] >= min_writes,
            timeout,
        )
        require(
            state["saveCalls"] == 0 and not state["downloads"],
            f"{label} used a picker or download",
        )
        settle(client, frames=2)

    dims = viewport_size(client, "browser demo notes")
    shot("00-browser-first-run.png")

    click(client, dims["w"] - SETTINGS_ICON_FROM_RIGHT, SETTINGS_ICON_Y)
    settle(client, frames=4)
    shot("09-browser-about.png")
    press_key(client, ESCAPE)
    settle(client, frames=4)

    client.js(INJECT_JS)
    arm_open(client, "notes.simp", fixture)
    hotkey(client, [CTRL], "o")
    wait_reads(client, "notes.simp", 1, "Open notes.simp for browser demo notes", timeout)
    settle(client)
    press_key(client, "n")
    settle(client, frames=3)

    # Choose a Generator kind that only exists in the Release version:
    # category Sea life, then type Shell.
    click(client, dims["w"] - GENERATOR_CATEGORY_FROM_RIGHT, GENERATOR_CATEGORY_Y)
    settle(client, frames=3)
    shot("10-generator-category-menu.png")
    click(client, dims["w"] - GENERATOR_SEA_LIFE_FROM_RIGHT, GENERATOR_SEA_LIFE_Y)
    settle(client, frames=3)
    click(client, dims["w"] - GENERATOR_TYPE_FROM_RIGHT, GENERATOR_TYPE_Y)
    settle(client, frames=3)
    shot("11-generator-type-menu.png")
    click(client, dims["w"] - GENERATOR_SHELL_FROM_RIGHT, GENERATOR_SHELL_Y)
    settle(client, frames=3)
    shot("12-generator-missing-kind.png")
    click(
        client,
        dims["w"] - GENERATOR_GENERATE_FROM_RIGHT,
        GENERATOR_GENERATE_MISSING_Y,
    )
    settle(client, frames=5)
    shot("13-generator-release-note.png")
    # The focused Generator panel hides the rest of the full panel, including
    # the Import GLB button at the bottom of the scrolled Paint panel.
    before = snapshot(client)["inputClicks"]
    click(client, dims["w"] - PANEL_IMPORT_GLB_FROM_RIGHT, PANEL_IMPORT_GLB_Y)
    settle(client, frames=2)
    require(
        snapshot(client)["inputClicks"] == before,
        "focused Generator panel did not hide the rest of the right panel",
    )
    save_notes(1, "Save after missing Generator kind Generate")
    saved = client.js(HANDLE_DATA_JS, ["notes.simp"])
    expect_cube_data(saved, "Generate with a missing Generator kind")
    print("ok: missing Generator kind kept the cube and showed the Release-only note")

    # Run an export command from the command bar.
    hotkey(client, [CTRL], "k")
    settle(client, frames=3)
    type_text(client, "io.export")
    settle(client, frames=3)
    shot("14-export-command-note.png")
    press_key(client, ENTER)
    settle(client, frames=5)
    shot("15-export-status-note.png")
    state = snapshot(client)
    require(
        state["saveCalls"] == 0
        and not state["downloads"]
        and handle_counts(state, "notes.simp")["writes"] == 1,
        "command bar export touched a file or opened a picker",
    )
    save_notes(2, "Save after command bar export")
    saved = client.js(HANDLE_DATA_JS, ["notes.simp"])
    expect_cube_data(saved, "command bar export kept the cube")
    print("ok: command bar export kept the document and showed the Release-only note")

    # Paint mode reminders and the browser box-projection Auto unwrap.
    hotkey(client, [], "3")
    settle(client, frames=4)
    click(
        client,
        dims["w"] / 2.0 + PAINT_CHOOSER_PIXEL_FROM_CENTER_X,
        dims["h"] / 2.0 + PAINT_CHOOSER_PIXEL_FROM_CENTER_Y,
    )
    settle(client, frames=4)
    shot("16-paint-mode.png")
    unwrap_x = dims["w"] - PAINT_UNWRAP_FROM_RIGHT
    hover(client, unwrap_x, PAINT_UNWRAP_Y)
    shot("17-paint-unwrap-hint.png")
    click(client, unwrap_x, PAINT_UNWRAP_Y)
    settle(client, frames=5)
    save_notes(3, "Save after browser Auto unwrap")
    data = base64.b64decode(client.js(HANDLE_DATA_JS, ["notes.simp"]))
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        require(
            archive.testzip() is None
            and "doc.json" in archive.namelist()
            and "meta.json" in archive.namelist(),
            "browser Auto unwrap did not save a painted ZIP",
        )
        meta = json.loads(archive.read("meta.json"))
        doc = json.loads(archive.read("doc.json"))
        require(
            meta.get("format") == "simp"
            and meta.get("container") == "zip"
            and meta.get("resolution") == 1024
            and meta.get("layers") == 18,
            f"browser Auto unwrap saved unexpected paint metadata: {meta!r}",
        )
        require(
            len(doc.get("positions", [])) == 8 and len(doc.get("faces", [])) == 6,
            "browser Auto unwrap changed the cube document",
        )
    drag(
        client,
        dims["w"] - PANEL_SCROLLBAR_FROM_RIGHT,
        PANEL_SCROLLBAR_TOP_Y,
        dims["w"] - PANEL_SCROLLBAR_FROM_RIGHT,
        PANEL_SCROLL_PAINT_BOTTOM_Y,
    )
    settle(client, frames=3)
    shot("18-paint-panel-note.png")
    # Paint mode cleared Generator focus, so the full panel is back and the
    # Import GLB button opens the hidden file input.
    before = snapshot(client)["inputClicks"]
    click(client, dims["w"] - PANEL_IMPORT_GLB_FROM_RIGHT, PANEL_IMPORT_GLB_Y)
    settle(client, frames=3)
    require(
        snapshot(client)["inputClicks"] == before + 1,
        "Paint mode did not restore the full right panel after Generator focus",
    )
    reload_editor(client, timeout)
    print(
        "ok: Paint Auto unwrap hint, right-panel note and box-projection unwrap worked"
    )

def check_uv_editor_paint(client, timeout):
    """Unwrap a cube and paint in the UV Editor with Brush and Fill."""
    fixture = json.dumps(CUBE_DOC, separators=(",", ":")).encode("utf-8")
    client.js(INJECT_JS)
    arm_open(client, "uv-editor.simp", fixture)
    hotkey(client, [CTRL], "o")
    wait_reads(
        client, "uv-editor.simp", 1, "Open uv-editor.simp for UV Editor check", timeout
    )
    settle(client)
    dims = viewport_size(client, "UV Editor paint check")
    hotkey(client, [], "3")
    settle(client, frames=4)
    click(
        client,
        dims["w"] / 2.0 + PAINT_CHOOSER_PIXEL_FROM_CENTER_X,
        dims["h"] / 2.0 + PAINT_CHOOSER_PIXEL_FROM_CENTER_Y,
    )
    settle(client, frames=4)

    hotkey(client, [CTRL], "k")
    settle(client, frames=2)
    type_text(client, "paint.unwrap")
    press_key(client, ENTER)
    settle(client, frames=6)

    map_left = dims["w"] - UV_MAP_FROM_RIGHT

    def map_point(u, v):
        return map_left + u * UV_MAP_SIDE, UV_MAP_TOP + v * UV_MAP_SIDE

    def save_layer_png(writes, description):
        hotkey(client, [CTRL], "s")
        state = wait_snapshot(
            client,
            description,
            lambda current: handle_counts(current, "uv-editor.simp")["writes"]
            >= writes
            and handle_counts(current, "uv-editor.simp")["completes"] >= writes,
            timeout,
        )
        require(
            state["saveCalls"] == 0 and not state["downloads"],
            f"{description}: Save used a picker or download",
        )
        settle(client, frames=2)
        data = base64.b64decode(client.js(HANDLE_DATA_JS, ["uv-editor.simp"]))
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            require(
                archive.testzip() is None and "meta.json" in archive.namelist(),
                f"{description}: saved document is not a painted ZIP",
            )
            if "tex/base/0.png" in archive.namelist():
                return archive.read("tex/base/0.png")
            return None

    brush_x, brush_y = map_point(0.5, 0.25)
    drag(client, brush_x, brush_y, brush_x + 10, brush_y)
    settle(client, frames=3)
    brush_png = save_layer_png(1, "Save after UV Editor brush drag")
    require(
        brush_png,
        "UV Editor brush drag did not paint a saved base layer",
    )
    hotkey(client, [CTRL], "z")
    settle(client, frames=3)
    undone_png = save_layer_png(2, "Save after undoing UV Editor brush drag")
    require(
        undone_png is None,
        "undo did not clear the UV Editor brush stroke from the saved layer",
    )

    click(client, PAINT_FILL_X, PAINT_FILL_Y)
    settle(client, frames=2)
    fill_x, fill_y = map_point(0.5, 0.75)
    click(client, fill_x, fill_y)
    settle(client, frames=3)
    fill_png = save_layer_png(3, "Save after UV Editor Fill click")
    require(fill_png, "UV Editor Fill click did not paint a saved base layer")
    require(
        fill_png != brush_png,
        "UV Editor Fill painted the same layer as the brush stroke",
    )
    reload_editor(client, timeout)
    print("ok: UV Editor Brush and Fill painted and saved in the browser")


def set_vector_base_shader(client, dims, enabled, timeout, wait_frames=8):
    """Open Settings, toggle the Vector Base shader, and close the modal."""
    click(client, dims["w"] - SETTINGS_ICON_FROM_RIGHT, SETTINGS_ICON_Y)
    settle(client)
    click(
        client,
        dims["w"] / 2.0 - SETTINGS_ICONS_ONLY_FROM_CENTER_X,
        SETTINGS_VECTOR_BASE_Y,
    )
    target = "true" if enabled else "false"
    wait_for(
        f"settings to save vector_base_shader={target}",
        lambda: (read_settings(client) or {}).get("vector_base_shader") is enabled,
        timeout,
    )
    settle(client, frames=wait_frames)
    press_key(client, ESCAPE)
    settle(client, frames=3)


def check_vector_paint_render(client, timeout, screenshots):
    """Generate a Vector-painted plant and check its colours render in the viewport."""
    fixture = json.dumps(CUBE_DOC, separators=(",", ":")).encode("utf-8")
    client.js(INJECT_JS)
    arm_open(client, "vector-paint.simp", fixture)
    hotkey(client, [CTRL], "o")
    wait_reads(
        client,
        "vector-paint.simp",
        1,
        "Open vector-paint.simp for Vector paint check",
        timeout,
    )
    settle(client)
    dims = viewport_size(client, "Vector paint check")
    press_key(client, "n")
    settle(client, frames=3)
    x0, y0 = 110, 45
    x1, y1 = dims["w"] - 300, dims["h"] - 60
    before = client.screenshot_base64()
    before_green = screenshot_green_pixels(
        client, before, x0, y0, x1, y1
    )
    require(
        before_green < 100,
        f"Vector paint check cube already shows green pixels ({before_green})",
    )

    # Turn on Generator paint colours, choose Vector mode, and Generate Plant.
    click(
        client,
        dims["w"] - GENERATOR_PAINT_ON_FROM_RIGHT,
        GENERATOR_PAINT_ON_Y,
    )
    settle(client, frames=4)
    click(
        client,
        dims["w"] - GENERATOR_VECTOR_MODE_FROM_RIGHT,
        GENERATOR_MODE_Y,
    )
    settle(client, frames=4)
    click(
        client,
        dims["w"] - GENERATOR_GENERATE_FROM_RIGHT,
        GENERATOR_PAINT_GENERATE_Y,
    )
    settle(client, frames=5)
    hotkey(client, [CTRL], "k")
    settle(client, frames=2)
    type_text(client, "select.none")
    press_key(client, ENTER)
    settle(client, frames=5)
    after = client.screenshot_base64()
    green = screenshot_green_pixels(client, after, x0, y0, x1, y1)
    require(
        green >= VECTOR_PAINT_MIN_GREEN_PIXELS,
        "Generator Vector paint did not render green plant pixels in the "
        f"viewport ({green} green pixels; expected at least "
        f"{VECTOR_PAINT_MIN_GREEN_PIXELS})",
    )
    if screenshots:
        client.screenshot(screenshots / "55-vector-paint.png")

    # Turn on the prototype GPU Base shader. WebGL 2 compiles GLSL ES 3.00,
    # which lacks WGSL bit builtins, so creating the pipelines must not halt
    # the page; the saved setting then reloads and draws the reopened paint.
    set_vector_base_shader(client, dims, True, timeout, wait_frames=12)
    gpu = client.screenshot_base64()
    gpu_green = screenshot_green_pixels(client, gpu, x0, y0, x1, y1)
    require(
        gpu_green >= VECTOR_PAINT_MIN_GREEN_PIXELS,
        "Vector Base GPU shader did not keep green plant pixels in the "
        f"viewport ({gpu_green} green pixels; expected at least "
        f"{VECTOR_PAINT_MIN_GREEN_PIXELS})",
    )
    if screenshots:
        client.screenshot(screenshots / "55b-vector-base-gpu.png")

    hotkey(client, [CTRL], "s")
    state = wait_snapshot(
        client,
        "Save after Vector paint Generate",
        lambda current: handle_counts(current, "vector-paint.simp")["writes"]
        >= 1
        and handle_counts(current, "vector-paint.simp")["completes"] >= 1,
        timeout,
    )
    require(
        state["saveCalls"] == 0 and not state["downloads"],
        "Vector paint Save used a picker or download",
    )
    settle(client, frames=2)
    data = base64.b64decode(client.js(HANDLE_DATA_JS, ["vector-paint.simp"]))
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        require(
            archive.testzip() is None,
            "Vector paint save is not a valid painted ZIP",
        )
        names = archive.namelist()
        require(
            "doc.json" in names
            and "meta.json" in names
            and "vector.json" in names
            and "preview.png" in names,
            f"Vector paint save is missing Vector entries: {names!r}",
        )
        require(
            not any(name.startswith("tex/") for name in names),
            f"Vector paint save contains Pixel layer files: {names!r}",
        )
        meta = json.loads(archive.read("meta.json"))
        doc = json.loads(archive.read("doc.json"))
        vector = json.loads(archive.read("vector.json"))
    require(
        meta.get("format") == "simp"
        and meta.get("container") == "zip"
        and meta.get("paint_mode") == "vector"
        and meta.get("vector_version") == 1
        and meta.get("resolution") == 1024
        and meta.get("channels") == 6
        and meta.get("layers") == 18,
        f"Vector paint save has unexpected metadata: {meta!r}",
    )
    layers = vector.get("layers", [])
    base_shapes = [
        shape
        for layer in layers
        if isinstance(layer, dict)
        and layer.get("channel") == "base"
        and layer.get("layer") == 0
        for shape in layer.get("shapes", [])
    ]
    fills = {
        shape.get("fill", {}).get("color")
        for shape in base_shapes
        if isinstance(shape.get("fill"), dict)
    }
    require(
        vector.get("version") == 1
        and len(layers) == 18
        and len(base_shapes) >= 90
        and {"#5c9c46", "#4f6b32", "#f0c04f"}.issubset(fills),
        "Vector paint save has unexpected plant shapes: "
        f"{len(base_shapes)} base shapes, fills {sorted(str(f) for f in fills)!r}",
    )
    positions = doc.get("positions", [])
    faces = doc.get("faces", [])
    require(
        doc.get("paint_mode") == "vector"
        and doc.get("paint", {}).get("resolution") == 1024
        and len(positions) == len(CUBE_DOC["positions"]) + 68
        and len(faces) == len(CUBE_DOC["faces"]) + 96,
        "browser Vector paint document has unexpected paint or geometry: "
        f"paint_mode {doc.get('paint_mode')!r}, {len(positions)} positions, "
        f"{len(faces)} faces",
    )

    reload_editor(client, timeout)
    require(
        (read_settings(client) or {}).get("vector_base_shader") is True,
        "vector_base_shader setting did not survive reload",
    )
    client.js(INJECT_JS)
    arm_open(client, "vector-reopen.simp", data)
    hotkey(client, [CTRL], "o")
    wait_reads(
        client,
        "vector-reopen.simp",
        1,
        "Reopen saved Vector paint document",
        timeout,
    )
    settle(client, frames=6)
    reopened = client.screenshot_base64()
    reopened_green = screenshot_green_pixels(
        client, reopened, x0, y0, x1, y1
    )
    require(
        reopened_green >= VECTOR_PAINT_MIN_GREEN_PIXELS,
        "reopened Vector paint document did not render green plant pixels "
        f"({reopened_green} green pixels; expected at least "
        f"{VECTOR_PAINT_MIN_GREEN_PIXELS})",
    )
    if screenshots:
        client.screenshot(screenshots / "56-vector-paint-reopened.png")

    # Turn the prototype shader back off so later checks run on the CPU path.
    set_vector_base_shader(client, dims, False, timeout)
    print(
        "ok: browser Generator Vector paint rendered green plant pixels "
        f"({green}) and saved vector.json shapes without Pixel layers"
    )
    print(
        "ok: reload reopened the saved Vector paint document and rendered "
        f"its green shapes ({reopened_green} pixels)"
    )
    print(
        "ok: Vector Base GPU shader toggled on, reloaded and reopened with "
        f"Vector paint ({gpu_green} green pixels) and toggled off"
    )
    reload_editor(client, timeout)


def check_vector_tools_render(client, timeout, screenshots):
    """Create Vector paint with Paint-mode Shape, Gradient and Brush, move a
    shape with Select and erase one with Erase, then check the render and
    saved shapes before save and after reload and reopen."""
    open_document_fixture(
        client,
        "vector-tools.simp",
        CUBE_DOC,
        timeout,
        "Paint-mode Vector tools check",
    )
    dims = viewport_size(client, "Vector tools check")
    cx, cy = dims["w"] / 2.0, dims["h"] / 2.0
    press_key(client, "3")
    settle(client, frames=4)
    click(
        client,
        cx + PAINT_CHOOSER_VECTOR_FROM_CENTER_X,
        cy + PAINT_CHOOSER_PIXEL_FROM_CENTER_Y,
    )
    settle(client, frames=4)
    click(client, dims["w"] - PAINT_VECTOR_UNWRAP_FROM_RIGHT, PAINT_UNWRAP_Y)
    settle(client, frames=6)
    # Pick a red paint colour in the shelf swatch so the Shape and Brush
    # circles render clearly against the blue-gray cube.
    click(client, PAINT_COLOUR_SWATCH_X, PAINT_COLOUR_SWATCH_Y)
    settle(client, frames=4)
    click(client, PAINT_COLOUR_HUE_X, PAINT_COLOUR_HUE_Y)
    settle(client, frames=2)
    click(client, PAINT_COLOUR_RED_X, PAINT_COLOUR_RED_Y)
    settle(client, frames=2)
    click(client, 10, 300)
    settle(client, frames=4)
    x0, y0 = 105, 40
    x1, y1 = dims["w"] - 230, 630
    before = client.screenshot_base64()
    before_red = screenshot_red_pixels(client, before, x0, y0, x1, y1)
    require(
        before_red < 100,
        f"Vector tools check cube already shows red pixels ({before_red})",
    )

    # The default Shape tool adds a solid circle where the cube face is clicked.
    # A second click puts an identical circle on top at the same point.
    click(client, cx, cy)
    settle(client, frames=3)
    click(client, cx, cy)
    settle(client, frames=3)
    # Select drags the top circle to the right on the same face; the lower
    # circle stays at the click point as the move reference.
    click(client, VECTOR_SELECT_X, VECTOR_SELECT_Y)
    settle(client, frames=3)
    move_x0 = int(round(cx + VECTOR_MOVE_PROBE_X - VECTOR_MOVE_PROBE_RADIUS))
    move_y0 = int(round(cy + VECTOR_MOVE_PROBE_Y - VECTOR_MOVE_PROBE_RADIUS))
    move_x1 = move_x0 + 2 * VECTOR_MOVE_PROBE_RADIUS + 1
    move_y1 = move_y0 + 2 * VECTOR_MOVE_PROBE_RADIUS + 1
    before_move = client.screenshot_base64()
    move_probe_before = screenshot_red_pixels(
        client, before_move, move_x0, move_y0, move_x1, move_y1
    )
    require(
        move_probe_before < VECTOR_TOOLS_MAX_CLEAR_PROBE,
        "Vector Select move probe has red pixels before the move "
        f"({move_probe_before})",
    )
    drag(client, cx, cy, cx + VECTOR_MOVE_DX, cy + VECTOR_MOVE_DY)
    settle(client, frames=4)
    after_move = client.screenshot_base64()
    move_probe_moved = screenshot_red_pixels(
        client, after_move, move_x0, move_y0, move_x1, move_y1
    )
    require(
        move_probe_moved >= VECTOR_TOOLS_MIN_MOVE_PROBE,
        "Vector Select drag did not render the moved circle at the drag end "
        f"({move_probe_moved} red probe pixels; expected at least "
        f"{VECTOR_TOOLS_MIN_MOVE_PROBE})",
    )
    # The Gradient tool drags a short line on the right side of the face, so
    # the red to white fade covers much of the circle.
    click(client, VECTOR_GRADIENT_X, VECTOR_GRADIENT_Y)
    settle(client, frames=3)
    gradient_x = cx + VECTOR_GRADIENT_OFFSET_X
    gradient_y = cy + VECTOR_GRADIENT_OFFSET_Y
    drag(
        client,
        gradient_x,
        gradient_y,
        gradient_x + VECTOR_GRADIENT_DRAG_DX,
        gradient_y,
    )
    settle(client, frames=4)
    # Leave the canvas so the cyan tool ring is not part of the comparison.
    hover(client, 10, 300)
    settle(client, frames=3)
    erase_x0 = int(round(gradient_x - VECTOR_ERASE_PROBE_RADIUS))
    erase_y0 = int(round(gradient_y - VECTOR_ERASE_PROBE_RADIUS))
    erase_x1 = erase_x0 + 2 * VECTOR_ERASE_PROBE_RADIUS + 1
    erase_y1 = erase_y0 + 2 * VECTOR_ERASE_PROBE_RADIUS + 1
    before_erase = client.screenshot_base64()
    red_before_erase = screenshot_red_pixels(client, before_erase, x0, y0, x1, y1)
    erase_probe_before = screenshot_red_pixels(
        client, before_erase, erase_x0, erase_y0, erase_x1, erase_y1
    )
    require(
        erase_probe_before > 0,
        "Vector Gradient did not render red pixels at its centre before Erase "
        f"({erase_probe_before} red probe pixels)",
    )
    # Erase removes the top shape at the Gradient's centre (shape #3).
    click(client, VECTOR_ERASE_X, VECTOR_ERASE_Y)
    settle(client, frames=3)
    click(client, gradient_x, gradient_y)
    settle(client, frames=4)
    hover(client, 10, 300)
    settle(client, frames=3)
    after_erase = client.screenshot_base64()
    red_after_erase = screenshot_red_pixels(client, after_erase, x0, y0, x1, y1)
    erase_probe_after = screenshot_red_pixels(
        client, after_erase, erase_x0, erase_y0, erase_x1, erase_y1
    )
    red_drop = red_before_erase - red_after_erase
    require(
        red_drop >= VECTOR_TOOLS_MIN_ERASE_RED_DROP
        and erase_probe_after < VECTOR_TOOLS_MAX_CLEAR_PROBE,
        "Vector Erase did not remove the Gradient render: red pixels "
        f"{red_before_erase} -> {red_after_erase} (drop {red_drop}), centre "
        f"probe {erase_probe_before} -> {erase_probe_after}",
    )
    # The Brush tool drags across the face and stamps many solid circles.
    click(client, VECTOR_BRUSH_X, VECTOR_BRUSH_Y)
    settle(client, frames=3)
    drag(client, cx - 40, cy + 60, cx + 20, cy + 80)
    settle(client, frames=5)
    # Leave the canvas so the cyan tool ring is not part of the comparison.
    hover(client, 10, 300)
    settle(client, frames=3)
    after = client.screenshot_base64()
    red = screenshot_red_pixels(client, after, x0, y0, x1, y1)
    require(
        red >= VECTOR_TOOLS_MIN_RED_PIXELS,
        "Paint-mode Vector Shape, Gradient and Brush did not render red "
        f"paint on the cube after Select and Erase ({red} red pixels; "
        f"expected at least {VECTOR_TOOLS_MIN_RED_PIXELS})",
    )
    if screenshots:
        client.screenshot(screenshots / "57-vector-tools.png")

    hotkey(client, [CTRL], "s")
    state = wait_snapshot(
        client,
        "Save after Paint-mode Vector tools",
        lambda current: handle_counts(current, "vector-tools.simp")["writes"]
        >= 1
        and handle_counts(current, "vector-tools.simp")["completes"] >= 1,
        timeout,
    )
    require(
        state["saveCalls"] == 0 and not state["downloads"],
        "Paint-mode Vector tools Save used a picker or download",
    )
    settle(client, frames=2)
    data = base64.b64decode(client.js(HANDLE_DATA_JS, ["vector-tools.simp"]))
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        require(
            archive.testzip() is None,
            "Vector tools save is not a valid painted ZIP",
        )
        names = archive.namelist()
        require(
            "doc.json" in names
            and "meta.json" in names
            and "vector.json" in names
            and "preview.png" in names,
            f"Vector tools save is missing Vector entries: {names!r}",
        )
        require(
            not any(name.startswith("tex/") for name in names),
            f"Vector tools save contains Pixel layer files: {names!r}",
        )
        meta = json.loads(archive.read("meta.json"))
        doc = json.loads(archive.read("doc.json"))
        vector = json.loads(archive.read("vector.json"))
    require(
        meta.get("format") == "simp"
        and meta.get("container") == "zip"
        and meta.get("paint_mode") == "vector"
        and meta.get("vector_version") == 1
        and meta.get("resolution") == 1024
        and meta.get("channels") == 6
        and meta.get("layers") == 18,
        f"Vector tools save has unexpected metadata: {meta!r}",
    )
    layers = vector.get("layers", [])
    shapes = [
        shape
        for layer in layers
        if isinstance(layer, dict)
        and layer.get("channel") == "base"
        and layer.get("layer") == 0
        for shape in layer.get("shapes", [])
    ]
    solid = [
        shape
        for shape in shapes
        if isinstance(shape.get("fill"), dict)
        and shape["fill"].get("type") == "solid"
    ]
    gradients = [
        shape
        for shape in shapes
        if isinstance(shape.get("fill"), dict)
        and shape["fill"].get("type") == "linear"
    ]
    solid_colors = {shape["fill"].get("color") for shape in solid}
    solid_color = next(iter(solid_colors)) if len(solid_colors) == 1 else None

    def red_dominant(color):
        if not isinstance(color, str) or len(color) != 7 or not color.startswith("#"):
            return False
        try:
            red, green, blue = (int(color[i : i + 2], 16) for i in (1, 3, 5))
        except ValueError:
            return False
        return red > green + 40 and red > blue + 40 and red > 80

    require(
        vector.get("version") == 1
        and len(layers) == 18
        and len(shapes) >= VECTOR_TOOLS_MIN_SHAPES
        and len(solid) >= VECTOR_TOOLS_MIN_SOLID_SHAPES
        and len(shapes) == len(solid)
        and all(shape.get("kind") == "circle" for shape in shapes)
        and red_dominant(solid_color)
        and len(gradients) == 0,
        "Vector tools save has unexpected tool shapes: "
        f"{len(shapes)} shapes, {len(solid)} solid with fills "
        f"{sorted(str(color) for color in solid_colors)!r}, "
        f"{len(gradients)} gradient shapes",
    )
    shape_ids = [shape.get("id") for shape in shapes]
    require(
        bool(shape_ids)
        and all(isinstance(shape_id, int) for shape_id in shape_ids),
        f"Vector tools save has bad shape ids: {shape_ids!r}",
    )
    max_id = max(shape_ids)
    require(
        sorted(shape_ids)
        == [shape_id for shape_id in range(1, max_id + 1) if shape_id != 3],
        "Vector tools save did not remove Gradient shape #3 in order: "
        f"ids {sorted(shape_ids)!r} of 1..{max_id}",
    )
    by_id = {shape["id"]: shape for shape in shapes}
    reference = by_id.get(1)
    moved_shape = by_id.get(2)
    require(
        reference is not None and moved_shape is not None,
        "Vector tools save is missing Shape circles #1/#2: "
        f"ids {sorted(shape_ids)!r}",
    )
    reference_center = reference.get("center")
    moved_center = moved_shape.get("center")
    require(
        isinstance(reference_center, list)
        and len(reference_center) == 2
        and isinstance(moved_center, list)
        and len(moved_center) == 2
        and all(
            isinstance(value, (int, float)) and math.isfinite(value)
            for value in reference_center + moved_center
        ),
        "Vector tools save has bad Shape centres: "
        f"{reference_center!r}, {moved_center!r}",
    )
    moved_distance = math.dist(reference_center, moved_center)
    require(
        moved_shape.get("kind") == "circle"
        and reference.get("radius") == moved_shape.get("radius")
        and reference.get("fill") == moved_shape.get("fill")
        and VECTOR_TOOLS_MIN_MOVE_DISTANCE
        <= moved_distance
        <= VECTOR_TOOLS_MAX_MOVE_DISTANCE,
        "Vector Select move is not reflected in the saved shapes: "
        f"shape #1 centre {reference_center!r}, shape #2 centre "
        f"{moved_center!r}, distance {moved_distance:.4f} UV; expected "
        f"{VECTOR_TOOLS_MIN_MOVE_DISTANCE}..{VECTOR_TOOLS_MAX_MOVE_DISTANCE}",
    )
    positions = doc.get("positions", [])
    faces = doc.get("faces", [])
    require(
        doc.get("paint_mode") == "vector"
        and doc.get("paint", {}).get("resolution") == 1024
        and len(positions) == len(CUBE_DOC["positions"])
        and len(faces) == len(CUBE_DOC["faces"]),
        "browser Vector tools document has unexpected paint or geometry: "
        f"paint_mode {doc.get('paint_mode')!r}, {len(positions)} positions, "
        f"{len(faces)} faces",
    )

    reload_editor(client, timeout)
    client.js(INJECT_JS)
    arm_open(client, "vector-tools-reopen.simp", data)
    hotkey(client, [CTRL], "o")
    wait_reads(
        client,
        "vector-tools-reopen.simp",
        1,
        "Reopen saved Vector tools paint document",
        timeout,
    )
    settle(client, frames=6)
    # The default Model view first: opening frames the cube again, so check
    # the wider viewport before showing the Paint/UV Editor layout.
    reopened_model = client.screenshot_base64()
    reopened_model_red = screenshot_red_pixels(
        client, reopened_model, 105, 40, dims["w"] - 10, 630
    )
    require(
        reopened_model_red >= VECTOR_TOOLS_MIN_RED_PIXELS,
        "reopened Vector tools paint did not render red paint in Model view "
        f"({reopened_model_red} red pixels; expected at least "
        f"{VECTOR_TOOLS_MIN_RED_PIXELS})",
    )
    # The saved document is Vector paint, so Paint mode opens without the
    # chooser and restores the UV Editor layout used by the probe boxes.
    press_key(client, "3")
    settle(client, frames=6)
    reopened = client.screenshot_base64()
    reopened_red = screenshot_red_pixels(client, reopened, x0, y0, x1, y1)
    reopened_move_probe = screenshot_red_pixels(
        client, reopened, move_x0, move_y0, move_x1, move_y1
    )
    require(
        reopened_red >= VECTOR_TOOLS_MIN_RED_PIXELS,
        "reopened Vector tools paint did not render red paint "
        f"({reopened_red} red pixels; expected at least "
        f"{VECTOR_TOOLS_MIN_RED_PIXELS})",
    )
    require(
        reopened_move_probe >= VECTOR_TOOLS_MIN_MOVE_PROBE,
        "reopened Vector tools paint does not show the moved circle: probe "
        f"{reopened_move_probe} (expected at least "
        f"{VECTOR_TOOLS_MIN_MOVE_PROBE})",
    )
    if screenshots:
        client.screenshot(screenshots / "58-vector-tools-reopened.png")
    print(
        "ok: Paint-mode Vector Shape, Gradient and Brush created "
        f"{max_id} shapes and rendered {red} red viewport pixels after "
        f"Select move and Erase (Gradient red drop {red_drop})"
    )
    print(
        "ok: saved Vector tools paint holds "
        f"{len(solid)} {solid_color} solid circles and no Gradient, "
        "with no Pixel layers"
    )
    print(
        "ok: saved Vector tools paint moved Shape #2 "
        f"{moved_distance:.3f} UV from Shape #1 with Select and removed "
        f"Gradient shape #3 with Erase (ids 1..{max_id} without 3)"
    )
    print(
        "ok: reload reopened the saved Vector tools paint in Model view and "
        "Paint view with the moved circles rendered "
        f"({reopened_model_red} and {reopened_red} red viewport pixels)"
    )
    reload_editor(client, timeout)


def check_recovery(client, timeout, screenshots, fixture):
    """Add an unsaved cube, reload and Restore, reload and Discard."""
    timer_timeout = max(timeout, RECOVERY_AUTOSAVE_FLOOR)
    dims = viewport_size(client, "recovery check")
    click(client, SHELF_CUBE_X, dims["h"] - SHELF_CUBE_FROM_BOTTOM)
    record = wait_recovery(
        client,
        "recovery copy for the unsaved cube in IndexedDB",
        lambda current: current.get("name") == "untitled.simp"
        and current.get("untitled") is True
        and isinstance(current.get("bytes"), str)
        and bool(current.get("bytes")),
        timer_timeout,
    )
    created_at = recovery_time(record)
    size = expect_cube_data(record["bytes"], "recovery copy")
    require(
        read_legacy_recovery(client) is None,
        "recovery copy was written to localStorage",
    )
    settle(client)
    print(f"ok: recovery copy saved for untitled.simp ({size} bytes)")
    if screenshots:
        client.screenshot(screenshots / "06-recovery-copy.png")

    reload_editor(client, timeout)
    before_restore = read_recovery(client)
    require(before_restore is not None, "recovery copy disappeared after reload")
    require(
        recovery_time(before_restore) == created_at
        and before_restore.get("name") == "untitled.simp"
        and before_restore.get("untitled") is True,
        "recovery copy changed while the prompt was open",
    )
    click_recovery_button(client, restore=True)
    settle(client, frames=4)
    kept = read_recovery(client)
    require(
        kept is not None
        and kept.get("timestamp") == before_restore.get("timestamp")
        and kept.get("bytes") == before_restore.get("bytes"),
        "Restore changed or removed the stored recovery copy before the document changed",
    )
    # Restore keeps the stored copy without writing it again until the document
    # changes. Select a face on the restored cube, then wait for autosave to
    # refresh the kept copy.
    dims = viewport_size(client, "recovery restore edit")
    click(client, dims["w"] / 2.0, dims["h"] / 2.0)
    settle(client, frames=4)
    restored = wait_recovery(
        client,
        "Restore to restore the cube and autosave the copy after an edit",
        lambda current: current.get("timestamp") != before_restore.get("timestamp"),
        timer_timeout,
    )
    require(
        restored.get("name") == "untitled.simp"
        and restored.get("untitled") is True,
        "restored recovery copy changed its name or untitled flag",
    )
    require(
        recovery_time(restored) > created_at,
        "restored recovery timestamp did not move forward",
    )
    expect_cube_data(restored["bytes"], "restored recovery copy")
    require(
        read_legacy_recovery(client) is None,
        "restored recovery copy was written to localStorage",
    )
    settle(client)
    print("ok: reload restored the unsaved cube and kept the recovery copy")
    if screenshots:
        client.screenshot(screenshots / "07-recovery-restored.png")

    reload_editor(client, timeout)
    require(read_recovery(client) is not None, "recovery copy missing before Discard")
    click_recovery_button(client, restore=False)
    wait_for(
        "Discard to remove the recovery copy",
        lambda: read_recovery(client) is None,
        timeout,
    )
    settle(client)
    require(
        read_recovery(client) is None,
        "Discard left the recovery copy in IndexedDB",
    )
    require(
        read_legacy_recovery(client) is None,
        "Discard left the legacy localStorage recovery copy",
    )
    if screenshots:
        client.screenshot(screenshots / "08-recovery-discarded.png")
    reload_editor(client, timeout)
    require(
        read_recovery(client) is None,
        "recovery copy returned after Discard and another reload",
    )
    print("ok: reload showed the copy again and Discard removed it")

    legacy_record = {
        "name": "legacy.simp",
        "timestamp": "2026-12-18 00:00:00 UTC",
        "untitled": False,
        "bytes": base64.b64encode(fixture).decode("ascii"),
    }
    client.js(
        "localStorage.setItem(arguments[0], arguments[1]); return true;",
        [LEGACY_RECOVERY_KEY, json.dumps(legacy_record)],
    )
    reload_editor(client, timeout)
    migrated = wait_recovery(
        client,
        "legacy localStorage recovery copy to move to IndexedDB",
        lambda current: current.get("name") == "legacy.simp"
        and current.get("timestamp") == "2026-12-18 00:00:00 UTC"
        and current.get("untitled") is False
        and isinstance(current.get("bytes"), str)
        and bool(current.get("bytes")),
        timeout,
    )
    expect_cube_data(migrated["bytes"], "migrated recovery copy")
    require(
        read_legacy_recovery(client) is None,
        "legacy localStorage recovery copy was not removed after migration",
    )
    click_recovery_button(client, restore=False)
    wait_for(
        "Discard to remove the migrated recovery copy",
        lambda: read_recovery(client) is None,
        timeout,
    )
    settle(client)
    require(
        read_recovery(client) is None,
        "migrated recovery copy remained after Discard",
    )
    require(
        read_legacy_recovery(client) is None,
        "legacy recovery copy returned after Discard",
    )
    print("ok: legacy localStorage recovery copy moved to IndexedDB")


def check_recovery_bridge(client):
    """Store a 6 MiB raw copy and check legacy precedence through the bridge."""
    result = client.async_js(RECOVERY_BRIDGE_JS)
    if not isinstance(result, dict) or result.get("ok") is not True:
        raise SmokeError(f"IndexedDB recovery bridge check failed: {result!r}")
    print(
        "ok: IndexedDB recovery bridge stored and loaded "
        f"{result['size']} bytes and kept the newer copy"
    )


def check_recovery_flush(client, timeout):
    """Hide the page, then reload right after an edit, to check immediate flush."""
    reload_editor(client, timeout)
    dims = viewport_size(client, "recovery flush")
    click(client, SHELF_CUBE_X, dims["h"] - SHELF_CUBE_FROM_BOTTOM)
    settle(client, frames=2)
    require(
        read_recovery(client) is None,
        "recovery copy appeared before the page was hidden or closed",
    )
    hidden = client.js(
        """
        try {
          Object.defineProperty(document, "hidden", {
            configurable: true,
            get: () => true,
          });
          document.dispatchEvent(new Event("visibilitychange"));
          return document.hidden === true;
        } catch (error) {
          return false;
        }
        """
    )
    require(hidden is True, "could not simulate a hidden page")
    record = wait_recovery(
        client,
        "page hidden to flush the unsaved cube",
        lambda current: current.get("name") == "untitled.simp"
        and current.get("untitled") is True
        and isinstance(current.get("bytes"), str)
        and bool(current.get("bytes")),
        timeout,
    )
    size = expect_cube_data(record["bytes"], "hidden-page recovery copy")
    client.js(
        """
        delete document.hidden;
        document.dispatchEvent(new Event("visibilitychange"));
        return document.hidden;
        """
    )
    settle(client)
    reload_editor(client, timeout)
    click_recovery_button(client, restore=False)
    wait_for(
        "Discard to remove the hidden-page recovery copy",
        lambda: read_recovery(client) is None,
        timeout,
    )
    settle(client)
    print(
        "ok: page hidden flush saved the last edit for untitled.simp "
        f"({size} bytes)"
    )

    reload_editor(client, timeout)
    dims = viewport_size(client, "reload recovery flush")
    click(client, SHELF_CUBE_X, dims["h"] - SHELF_CUBE_FROM_BOTTOM)
    settle(client, frames=2)
    require(
        read_recovery(client) is None,
        "recovery copy appeared before the reload",
    )
    reload_editor(client, timeout)
    record = read_recovery(client)
    require(record is not None, "reload did not keep the flushed recovery copy")
    require(
        record.get("name") == "untitled.simp" and record.get("untitled") is True,
        "flushed recovery copy has the wrong name or untitled flag",
    )
    size = expect_cube_data(record["bytes"], "flushed recovery copy")
    click_recovery_button(client, restore=False)
    wait_for(
        "Discard to remove the flushed recovery copy",
        lambda: read_recovery(client) is None,
        timeout,
    )
    settle(client)
    require(
        read_recovery(client) is None,
        "flushed recovery copy remained after Discard",
    )
    require(
        read_legacy_recovery(client) is None,
        "flushed recovery copy was written to localStorage",
    )
    print(
        "ok: reload/close flush saved the last edit for untitled.simp "
        f"({size} bytes)"
    )


def check_recovery_close_tab(client, timeout):
    """Close a dirty tab for real and check that its edit was flushed."""
    reload_editor(client, timeout)
    url = client.js("return location.href;")
    original = client.command("WebDriver:GetWindowHandle")["value"]
    new_window = client.command("WebDriver:NewWindow", {"type": "tab"})
    observer = new_window["handle"]
    client.command("WebDriver:SwitchToWindow", {"handle": observer})
    client.command("WebDriver:Navigate", {"url": url})
    wait_boot(client, timeout)
    client.command("WebDriver:SwitchToWindow", {"handle": original})
    settle(client)
    dims = viewport_size(client, "close-tab recovery flush")
    click(client, SHELF_CUBE_X, dims["h"] - SHELF_CUBE_FROM_BOTTOM)
    settle(client, frames=2)
    require(
        read_recovery(client) is None,
        "recovery copy appeared before the tab was closed",
    )
    client.command("WebDriver:CloseWindow")
    client.command("WebDriver:SwitchToWindow", {"handle": observer})
    reload_editor(client, timeout)
    record = read_recovery(client)
    require(record is not None, "closing the tab did not flush the recovery copy")
    require(
        record.get("name") == "untitled.simp" and record.get("untitled") is True,
        "closed-tab recovery copy has the wrong name or untitled flag",
    )
    size = expect_cube_data(record["bytes"], "closed-tab recovery copy")
    click_recovery_button(client, restore=False)
    wait_for(
        "Discard to remove the closed-tab recovery copy",
        lambda: read_recovery(client) is None,
        timeout,
    )
    settle(client)
    require(
        read_recovery(client) is None,
        "closed-tab recovery copy remained after Discard",
    )
    require(
        read_legacy_recovery(client) is None,
        "closed-tab recovery copy was written to localStorage",
    )
    print(
        "ok: closing the tab flushed the last edit for untitled.simp "
        f"({size} bytes)"
    )


def screenshot_changed_pixels(client, before_b64, after_b64, x0, y0, x1, y1):
    result = client.async_js(
        SCREENSHOT_CHANGE_JS,
        [before_b64, after_b64, x0, y0, x1 - x0, y1 - y0],
    )
    require(
        isinstance(result, dict) and "error" not in result,
        f"could not compare screenshot pixels: {result!r}",
    )
    changed = result.get("changed")
    require(
        isinstance(changed, int) and changed >= 0,
        f"screenshot comparison returned bad data: {result!r}",
    )
    return changed


def screenshot_green_pixels(client, b64, x0, y0, x1, y1):
    result = client.async_js(
        SCREENSHOT_GREEN_JS, [b64, x0, y0, x1 - x0, y1 - y0]
    )
    require(
        isinstance(result, dict) and "error" not in result,
        f"could not count green screenshot pixels: {result!r}",
    )
    green = result.get("green")
    require(
        isinstance(green, int) and green >= 0,
        f"green pixel count returned bad data: {result!r}",
    )
    return green


def screenshot_red_pixels(client, b64, x0, y0, x1, y1):
    result = client.async_js(
        SCREENSHOT_RED_JS, [b64, x0, y0, x1 - x0, y1 - y0]
    )
    require(
        isinstance(result, dict) and "error" not in result,
        f"could not count red screenshot pixels: {result!r}",
    )
    red = result.get("red")
    require(
        isinstance(red, int) and red >= 0,
        f"red pixel count returned bad data: {result!r}",
    )
    return red


def check_painted_recovery(client, timeout):
    """Open a painted ZIP, paint it, reload/Restore and discard the copy."""
    timer_timeout = max(timeout, RECOVERY_AUTOSAVE_FLOOR)
    painted = base64.b64decode(PAINTED_CUBE_ZIP_B64)
    client.js(INJECT_JS)
    arm_open(client, "painted-cube.simp", painted)
    hotkey(client, [CTRL], "o")
    wait_reads(client, "painted-cube.simp", 1, "Open painted cube", timeout)
    settle(client)
    dims = viewport_size(client, "painted recovery")
    cx, cy = dims["w"] / 2.0, dims["h"] / 2.0
    click(client, cx, cy)
    mode_changed = 0
    paint_shot = None
    # A missed 3 key can leave Model mode, where a drag rotates the view and
    # looks like a large pixel change. Start from Model and require the Paint
    # layout to appear before any stroke is attempted.
    for _ in range(2):
        hotkey(client, [], "1")
        settle(client, frames=4)
        model_shot = client.screenshot_base64()
        hotkey(client, [], "3")
        settle(client, frames=4)
        paint_shot = client.screenshot_base64()
        mode_changed = screenshot_changed_pixels(
            client, model_shot, paint_shot, 0, 50, dims["w"], dims["h"] - 55
        )
        if mode_changed >= PAINT_MODE_MIN_CHANGED_PIXELS:
            break
    require(
        mode_changed >= PAINT_MODE_MIN_CHANGED_PIXELS,
        "Paint mode did not appear before reload "
        f"({mode_changed} body pixels changed)",
    )
    x0 = max(0, int(cx) - PAINTED_STROKE_REGION_RADIUS)
    y0 = max(0, int(cy) - PAINTED_STROKE_REGION_RADIUS)
    x1 = min(dims["w"], int(cx) + PAINTED_STROKE_REGION_RADIUS)
    y1 = min(dims["h"], int(cy) + PAINTED_STROKE_REGION_RADIUS)
    before_stroke = paint_shot
    changed = 0
    # A dropped first stroke cannot dirty the painted document. Retry the
    # test input once, but require visible paint before testing reload flush.
    for _ in range(2):
        drag(client, cx, cy, cx + 30, cy)
        settle(client, frames=4)
        after_stroke = client.screenshot_base64()
        changed = screenshot_changed_pixels(
            client, before_stroke, after_stroke, x0, y0, x1, y1
        )
        if changed >= PAINTED_STROKE_MIN_CHANGED_PIXELS:
            break
    require(
        changed >= PAINTED_STROKE_MIN_CHANGED_PIXELS,
        "painted stroke did not change the viewport before reload "
        f"({changed} central pixels changed); refusing to treat a clean "
        "painted document as a recovery flush timeout",
    )
    require(
        read_recovery(client) is None,
        "painted recovery copy appeared before the page was reloaded",
    )
    reload_editor(client, timeout)
    record = wait_recovery(
        client,
        "painted ZIP recovery copy after immediate reload",
        lambda current: current.get("name") == "painted-cube.simp"
        and current.get("untitled") is False
        and isinstance(current.get("bytes"), str)
        and bool(current.get("bytes")),
        timeout,
    )
    created_at = recovery_time(record)
    data = base64.b64decode(record["bytes"])
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        require(
            archive.testzip() is None and "tex/base/0.png" in archive.namelist(),
            "painted recovery copy is not a valid painted ZIP",
        )
        texture = archive.read("tex/base/0.png")
    require(
        read_legacy_recovery(client) is None,
        "painted recovery copy was written to localStorage",
    )
    settle(client)
    print(
        "ok: painted ZIP flush saved for painted-cube.simp on immediate reload "
        f"({len(data)} bytes)"
    )
    click_recovery_button(client, restore=True)
    settle(client, frames=4)
    kept = read_recovery(client)
    require(
        kept is not None
        and kept.get("timestamp") == record.get("timestamp")
        and kept.get("bytes") == record.get("bytes"),
        "Restore changed or removed the painted recovery copy before the document changed",
    )
    # Restore keeps the stored copy without writing it again until the document
    # changes. The center face was selected before the stroke, so click a
    # different visible face on the restored cube, then wait for autosave to
    # refresh the kept painted copy.
    dims = viewport_size(client, "painted recovery restore edit")
    click(client, dims["w"] / 2.0 + 110, dims["h"] / 2.0)
    settle(client, frames=4)
    restored = wait_recovery(
        client,
        "Restore to autosave the painted copy after an edit",
        lambda current: current.get("timestamp") != record.get("timestamp"),
        timer_timeout,
    )
    require(
        restored.get("name") == "painted-cube.simp"
        and restored.get("untitled") is False,
        "restored painted copy changed its name or untitled flag",
    )
    require(
        recovery_time(restored) > created_at,
        "restored painted recovery timestamp did not move forward",
    )
    with zipfile.ZipFile(io.BytesIO(base64.b64decode(restored["bytes"]))) as archive:
        require(
            archive.testzip() is None
            and archive.read("tex/base/0.png") == texture,
            "restored painted copy lost or changed the base texture",
        )
    settle(client)
    print("ok: reload restored the painted ZIP and autosaved its texture")
    reload_editor(client, timeout)
    click_recovery_button(client, restore=False)
    wait_for(
        "Discard to remove the painted recovery copy",
        lambda: read_recovery(client) is None,
        timeout,
    )
    settle(client)
    require(
        read_recovery(client) is None,
        "Discard left the painted recovery copy",
    )
    require(
        read_legacy_recovery(client) is None,
        "painted recovery was written to localStorage",
    )
    print("ok: painted recovery copy discarded")


def check_rail_tools_and_fixed_delete(client, timeout, screenshots):
    """Check fixed Delete and the Cloth/Hair rail tools in the new layout."""

    def shot(name):
        if screenshots:
            client.screenshot(screenshots / name)

    def fixtured_cube(open_shell=False):
        doc = json.loads(json.dumps(CUBE_DOC))
        if open_shell:
            doc["faces"] = doc["faces"][:5]
        doc["selection"] = {"mode": "face", "verts": [], "edges": [], "faces": []}
        return doc

    dims = viewport_size(client, "rail tool check")
    cx, cy = dims["w"] / 2.0, dims["h"] / 2.0
    reload_editor(client, timeout)
    open_document_fixture(
        client, "delete-key.simp", fixtured_cube(), timeout, "rail tool check"
    )

    # Make this check own its version-2 settings write: toggle the checkbox,
    # wait for the saved JSON, toggle it back, then assert fixed Delete and the
    # Cloth/Hair shortcut entries. This does not depend on check order.
    click(client, dims["w"] - SETTINGS_ICON_FROM_RIGHT, SETTINGS_ICON_Y)
    settle(client, frames=4)
    icons_x = dims["w"] / 2.0 - SETTINGS_ICONS_ONLY_FROM_CENTER_X
    before_icons = bool(
        (read_settings(client) or {}).get("selection_icons_only", False)
    )
    click(client, icons_x, SETTINGS_ICONS_ONLY_Y)
    wait_for(
        "settings to save selection_icons_only for the rail tool check",
        lambda: (read_settings(client) or {}).get("selection_icons_only")
        is (not before_icons),
        timeout,
    )
    click(client, icons_x, SETTINGS_ICONS_ONLY_Y)
    wait_for(
        "settings to restore selection_icons_only after the rail tool check",
        lambda: (read_settings(client) or {}).get("selection_icons_only")
        is before_icons,
        timeout,
    )
    settle(client, frames=2)
    settings = read_settings(client)
    shortcuts = (settings or {}).get("shortcuts")
    require(
        isinstance(settings, dict)
        and settings.get("version") == 2
        and isinstance(shortcuts, dict)
        and "model.delete" not in shortcuts
        and shortcuts.get("model.cloth") == "C"
        and shortcuts.get("model.hair") == "H",
        f"saved settings lost the fixed Delete or Cloth/Hair shortcuts: {settings!r}",
    )

    # Fixed Delete: the Settings modal shows a plain Del row with the hint,
    # clicking Del opens no picker (Escape must close the modal so the next
    # click selects a face), and the physical Del key removes that face. The
    # shortcut list scrolls, so bring the fixed Del row into view first.
    drag(
        client,
        SETTINGS_SCROLLBAR_X,
        SETTINGS_SCROLLBAR_THUMB_Y,
        SETTINGS_SCROLLBAR_X,
        SETTINGS_SCROLLBAR_DRAG_Y,
    )
    settle(client, frames=4)
    hover(client, SETTINGS_DELETE_X, SETTINGS_DELETE_Y, wait=1.2)
    shot("19-settings-fixed-del.png")
    click(client, SETTINGS_DELETE_X, SETTINGS_DELETE_Y)
    settle(client, frames=3)
    shot("20-settings-del-click.png")
    press_key(client, ESCAPE)
    settle(client, frames=3)
    click(client, cx, cy)
    settle(client, frames=4)
    selected = save_document_fixture(
        client,
        timeout,
        "delete-key.simp",
        1,
        "Save after selecting a face for fixed Delete",
    )
    require(
        selected.get("format") == "simp"
        and len(selected.get("faces", [])) == 6
        and selected.get("selection", {}).get("mode") == "face"
        and len(selected.get("selection", {}).get("faces", [])) == 1,
        "clicking the cube did not select one face before fixed Delete",
    )
    press_key(client, DELETE)
    settle(client, frames=5)
    shot("21-delete-key.png")
    deleted = save_document_fixture(
        client,
        timeout,
        "delete-key.simp",
        2,
        "Save after pressing the fixed Delete key",
    )
    require(
        len(deleted.get("faces", [])) == 5,
        f"fixed Delete left {len(deleted.get('faces', []))} faces instead of 5",
    )
    require(
        deleted.get("selection", {}).get("faces") == [],
        "fixed Delete did not clear the removed face from the selection",
    )
    print("ok: fixed Delete row showed Del, opened no picker and Del deleted the selected face")

    # Cloth rail tool: click the rail button, see the Cloth shelf, then click
    # the open shell to convert and select its new cloth triangles. Undo and
    # press the shelf Make cloth button to check that action too.
    reload_editor(client, timeout)
    open_document_fixture(
        client,
        "cloth-tool.simp",
        fixtured_cube(open_shell=True),
        timeout,
        "rail tool check",
    )
    click(client, RAIL_X, RAIL_CLOTH_Y)
    settle(client, frames=4)
    shot("22-cloth-rail.png")
    click(client, cx, cy)
    settle(client, frames=8)
    shot("23-cloth-converted.png")
    cloth = save_document_fixture(
        client, timeout, "cloth-tool.simp", 1, "Save after Cloth tool click"
    )
    cloth_faces = cloth.get("faces", [])
    cloth_positions = cloth.get("positions", [])
    cloth_selection = cloth.get("selection", {})
    require(
        len(cloth_positions) > 8 and len(cloth_faces) > 5 + 1000,
        "Cloth tool click did not convert the open shell: "
        f"{len(cloth_positions)} vertices, {len(cloth_faces)} faces",
    )
    require(
        cloth_selection.get("mode") == "face"
        and len(cloth_selection.get("faces", [])) == len(cloth_faces),
        "Cloth tool click did not select the new cloth faces",
    )
    hotkey(client, [CTRL], "z")
    settle(client, frames=5)
    restored = save_document_fixture(
        client,
        timeout,
        "cloth-tool.simp",
        2,
        "Save after undoing the Cloth tool click",
    )
    require(
        len(restored.get("faces", [])) == 5,
        "undo did not restore the 5-face open shell before the Cloth shelf check: "
        f"{len(restored.get('faces', []))} faces",
    )
    click(client, CLOTH_MAKE_X, dims["h"] - CLOTH_MAKE_FROM_BOTTOM)
    settle(client, frames=8)
    shot("24-cloth-shelf.png")
    cloth_button = save_document_fixture(
        client,
        timeout,
        "cloth-tool.simp",
        3,
        "Save after the Cloth shelf Make cloth button",
    )
    button_faces = cloth_button.get("faces", [])
    button_positions = cloth_button.get("positions", [])
    button_selection = cloth_button.get("selection", {})
    require(
        len(button_positions) > 8
        and len(button_faces) > 5 + 1000
        and button_selection.get("mode") == "face"
        and len(button_selection.get("faces", [])) == len(button_faces),
        "Cloth shelf Make cloth did not convert the open shell and select its faces: "
        f"{len(button_positions)} vertices, {len(button_faces)} faces",
    )
    print(
        "ok: Cloth rail opened the Cloth shelf; viewport click and Make cloth "
        f"converted the open shell ({len(cloth_faces)} faces)"
    )

    # Hair rail tool: click the rail button, see the Hair shelf, click the cube
    # to grow guides, then use the shelf Clear hair button.
    reload_editor(client, timeout)
    open_document_fixture(
        client, "hair-tool.simp", fixtured_cube(), timeout, "rail tool check"
    )
    click(client, RAIL_X, RAIL_HAIR_Y)
    settle(client, frames=4)
    shot("25-hair-rail.png")
    click(client, HAIR_MODEL_X, dims["h"] - HAIR_MODEL_FROM_BOTTOM)
    settle(client, frames=4)
    shot("25b-hair-model-menu.png")
    click(client, HAIR_MODEL_X, dims["h"] - HAIR_FUR_FROM_BOTTOM)
    settle(client, frames=4)
    shot("25c-hair-fur-model.png")
    click(client, cx, cy)
    settle(client, frames=8)
    shot("26-hair-grown.png")
    grown = save_document_fixture(
        client, timeout, "hair-tool.simp", 1, "Save after Hair tool click"
    )
    guides = grown.get("hair", {}).get("guides", [])
    require(
        len(grown.get("faces", [])) == 6 and len(guides) == 256,
        "Hair tool click grew "
        f"{len(guides)} guides on {len(grown.get('faces', []))} faces",
    )
    require(
        all(isinstance(guide, dict) and len(guide.get("points", [])) >= 2 for guide in guides),
        "Hair tool click did not save guide points",
    )
    require(
        grown.get("hair", {}).get("settings", {}).get("model") == "fur",
        "Hair model menu did not switch the grow to Fur"
        f" ({grown.get('hair', {}).get('settings', {}).get('model')!r})",
    )
    click(client, HAIR_CLEAR_X, dims["h"] - HAIR_CLEAR_FROM_BOTTOM)
    settle(client, frames=5)
    shot("27-hair-cleared.png")
    cleared = save_document_fixture(
        client, timeout, "hair-tool.simp", 2, "Save after Clear hair"
    )
    require(
        cleared.get("hair", {}).get("guides", []) == []
        and len(cleared.get("faces", [])) == 6,
        "Hair shelf Clear hair did not remove every guide and keep the cube",
    )
    reload_editor(client, timeout)
    print(
        "ok: Hair rail opened the Hair shelf; Fur model grew 256 guides "
        "and Clear hair removed them"
    )


def check_animate_bone_drag_cancellation(client, timeout, screenshots):
    """Cancel live Edit Bone drags with a mode switch and a rail click."""

    def shot(name):
        if screenshots:
            client.screenshot(screenshots / name)

    def rigged_cube():
        doc = json.loads(json.dumps(CUBE_DOC))
        doc["rig"] = {
            "bones": [
                {
                    "name": "root",
                    "parent": None,
                    "head": [0.0, -0.5, 0.0],
                    "tail": [0.0, 0.5, 0.0],
                }
            ],
            "influences": [[{"bone": 0, "weight": 1.0}] for _ in range(8)],
        }
        doc["pose"] = {
            "bones": [
                {"rotation": [0.0, 0.0, 0.0, 1.0], "translation": [0.0, 0.0, 0.0]}
            ]
        }
        return doc

    def start_bone_drag():
        client.perform(
            [
                {
                    "type": "pointer",
                    "id": "mouse",
                    "parameters": {"pointerType": "mouse"},
                    "actions": [
                        {
                            "type": "pointerMove",
                            "duration": 50,
                            "x": BONE_FIXTURE_TAIL_X,
                            "y": BONE_FIXTURE_TAIL_Y,
                            "origin": "viewport",
                        },
                        {"type": "pause", "duration": 80},
                        {"type": "pointerDown", "button": 0},
                        {"type": "pause", "duration": 120},
                        {
                            "type": "pointerMove",
                            "duration": 120,
                            "x": BONE_FIXTURE_TAIL_X + BONE_DRAG_DX,
                            "y": BONE_FIXTURE_TAIL_Y + BONE_DRAG_DY,
                            "origin": "viewport",
                        },
                        {"type": "pause", "duration": 250},
                    ],
                }
            ]
        )
        settle(client, frames=4)

    def release_bone_drag():
        client.perform(
            [
                {
                    "type": "pointer",
                    "id": "mouse",
                    "parameters": {"pointerType": "mouse"},
                    "actions": [
                        {"type": "pointerUp", "button": 0},
                        {"type": "pause", "duration": 100},
                    ],
                }
            ]
        )
        settle(client, frames=4)
        client.release()
        settle(client, frames=4)

    def rail_click_held():
        # WebDriver cannot press a second mouse button while the drag holds the
        # first, so dispatch the rail click's pointer events like a second
        # pointer pressing the rail.
        client.js(
            """
const canvas = document.querySelector('canvas');
const [x, y] = arguments;
canvas.dispatchEvent(new MouseEvent('mousemove', {
  bubbles: true, clientX: x, clientY: y,
}));
canvas.dispatchEvent(new PointerEvent('pointerdown', {
  bubbles: true, cancelable: true, button: 0, buttons: 1,
  clientX: x, clientY: y, pointerId: 7, pointerType: 'mouse', isPrimary: true,
}));
document.dispatchEvent(new PointerEvent('pointerup', {
  bubbles: true, cancelable: true, button: 0, buttons: 0,
  clientX: x, clientY: y, pointerId: 7, pointerType: 'mouse', isPrimary: true,
}));
return true;
""",
            [RAIL_X, ANIMATE_ERASE_Y],
        )
        settle(client, frames=5)

    def require_rest(saved, label, when):
        require(
            saved.get("rig") == fixture["rig"],
            f"{label}: {when} rig did not return to the rest bone: "
            f"{saved.get('rig', {}).get('bones')!r}",
        )

    def cancel_case(name, cancel, screenshot_name, label):
        reload_editor(client, timeout)
        open_document_fixture(
            client, name, fixture, timeout, "Animate bone drag check"
        )
        press_key(client, "6")
        settle(client, frames=4)
        click(client, RAIL_X, ANIMATE_BONE_EDIT_Y)
        settle(client, frames=4)
        start_bone_drag()
        live = save_document_fixture(
            client,
            timeout,
            name,
            1,
            f"Save during the live Edit Bone drag before {label}",
            keep_pointer=True,
        )
        bones = live.get("rig", {}).get("bones", [])
        tail = bones[0].get("tail") if bones else None
        require(
            isinstance(tail, list)
            and len(tail) == 3
            and any(abs(a - b) > 0.02 for a, b in zip(tail, baseline_tail)),
            f"{label}: live drag did not move the fixture bone tail: {tail!r}",
        )
        cancel()
        settle(client, frames=5)
        shot(screenshot_name)
        held = save_document_fixture(
            client,
            timeout,
            name,
            2,
            f"Save after {label} cancelled the Edit Bone drag",
            keep_pointer=True,
        )
        require_rest(held, label, "held")
        release_bone_drag()
        released = save_document_fixture(
            client,
            timeout,
            name,
            3,
            f"Save after releasing the {label} drag",
        )
        require_rest(released, label, "released")

    fixture = rigged_cube()
    baseline_tail = fixture["rig"]["bones"][0]["tail"]
    cancel_case(
        "bone-mode-cancel.simp",
        lambda: press_key_held(client, "1"),
        "28-bone-mode-cancelled.png",
        "the mode switch",
    )
    cancel_case(
        "bone-rail-cancel.simp",
        rail_click_held,
        "29-bone-rail-cancelled.png",
        "the rail click",
    )
    reload_editor(client, timeout)
    print(
        "ok: mode switch and Animate rail click cancelled live Edit Bone drags "
        "and restored the rest bone"
    )


def animated_rig_fixture():
    """Two-bone rig with a 2 s rotation clip for the Animate checks."""
    fixture = json.loads(json.dumps(CUBE_DOC))
    fixture["rig"] = {
        "bones": [
            {
                "name": "root",
                "parent": None,
                "head": [0.0, -0.5, 0.0],
                "tail": [0.0, 0.0, 0.0],
            },
            {
                "name": "child",
                "parent": 0,
                "head": [0.0, 0.0, 0.0],
                "tail": [0.0, 0.5, 0.0],
            },
        ],
        "influences": [[{"bone": 0, "weight": 1.0}] for _ in range(8)],
    }
    fixture["pose"] = {
        "bones": [
            {"rotation": [0.0, 0.0, 0.0, 1.0], "translation": [0.0, 0.0, 0.0]},
            {"rotation": [0.0, 0.0, 0.0, 1.0], "translation": [0.0, 0.0, 0.0]},
        ]
    }
    fixture["animation"] = {
        "paths": [
            {
                "bone": 0,
                "keys": [
                    {
                        "time": 0.0,
                        "position": [0.0, -0.5, 0.0],
                        "rotation": [0.0, 0.0, 0.0, 1.0],
                    },
                    {
                        "time": 2.0,
                        "position": [0.0, -0.5, 0.0],
                        "rotation": [0.0, 0.0, 0.70710677, 0.70710677],
                    },
                ],
            }
        ]
    }
    return fixture


def check_animate_timeline_pose_and_connected_add(client, timeout, screenshots):
    """Scrub, drag-retime keys, pose with Move Bone and add a connected bone."""

    def shot(name):
        if screenshots:
            client.screenshot(screenshots / name)

    fixture = animated_rig_fixture()

    # The timeline shows key dots; scrubbing halfway applies the 45 degree
    # interpolated pose and saves it with the rest rig unchanged.
    reload_editor(client, timeout)
    open_document_fixture(
        client, "animate-timeline.simp", fixture, timeout, "Animate timeline check"
    )
    press_key(client, "6")
    settle(client, frames=4)
    shot("30-animate-timeline.png")
    click(
        client,
        ANIMATE_TIMELINE_LEFT + ANIMATE_TIMELINE_SPAN * 0.5,
        ANIMATE_TIMELINE_Y,
    )
    settle(client, frames=4)
    shot("31-animate-scrubbed.png")
    scrubbed = save_document_fixture(
        client, timeout, "animate-timeline.simp", 1, "Save after timeline scrub"
    )
    require(
        scrubbed.get("rig") == fixture["rig"],
        "timeline scrub changed the rest rig",
    )
    rotation = scrubbed.get("pose", {}).get("bones", [{}])[0].get("rotation", [])
    require(
        isinstance(rotation, list)
        and len(rotation) == 4
        and abs(rotation[0]) < 0.02
        and abs(rotation[1]) < 0.02
        and 0.30 < rotation[2] < 0.46
        and 0.88 < rotation[3] < 0.97,
        "timeline scrub halfway did not apply the 45 degree key: "
        f"{rotation!r}",
    )
    print("ok: timeline scrubbed a rotation key into the 45 degree pose")

    # Drag the 2 s key dot to 1.5 s (75 percent of the track). The dot snaps,
    # the held drag shows the moving bone label, and release saves one retimed
    # key with its rotation kept.
    key_from_x = ANIMATE_TIMELINE_LEFT + ANIMATE_TIMELINE_SPAN
    key_to_x = ANIMATE_TIMELINE_LEFT + ANIMATE_TIMELINE_SPAN * 0.75
    client.perform(
        [
            {
                "type": "pointer",
                "id": "mouse",
                "parameters": {"pointerType": "mouse"},
                "actions": [
                    {
                        "type": "pointerMove",
                        "duration": 50,
                        "x": key_from_x,
                        "y": ANIMATE_KEY_DRAG_Y,
                        "origin": "viewport",
                    },
                    {"type": "pause", "duration": 80},
                    {"type": "pointerDown", "button": 0},
                    {"type": "pause", "duration": 120},
                    {
                        "type": "pointerMove",
                        "duration": 150,
                        "x": key_to_x,
                        "y": ANIMATE_KEY_DRAG_Y,
                        "origin": "viewport",
                    },
                    {"type": "pause", "duration": 300},
                ],
            }
        ]
    )
    settle(client, frames=5)
    shot("32-animate-key-drag.png")
    client.perform(
        [
            {
                "type": "pointer",
                "id": "mouse",
                "parameters": {"pointerType": "mouse"},
                "actions": [
                    {"type": "pointerUp", "button": 0},
                    {"type": "pause", "duration": 100},
                ],
            }
        ]
    )
    settle(client, frames=5)
    client.release()
    settle(client, frames=4)
    retimed = save_document_fixture(
        client, timeout, "animate-timeline.simp", 2, "Save after timeline key drag"
    )
    require(
        retimed.get("rig") == fixture["rig"],
        "timeline key drag changed the rest rig",
    )
    retimed_keys = retimed.get("animation", {}).get("paths", [{}])[0].get("keys", [])
    require(
        len(retimed_keys) == 2
        and abs(retimed_keys[0].get("time", -1)) < 1e-4
        and abs(retimed_keys[1].get("time", -1) - 1.5) < 0.03,
        f"key drag did not snap the 2 s key to 1.5 s: {retimed_keys!r}",
    )
    moved_rotation = retimed_keys[1].get("rotation", [])
    require(
        isinstance(moved_rotation, list)
        and len(moved_rotation) == 4
        and abs(moved_rotation[0]) < 0.02
        and abs(moved_rotation[1]) < 0.02
        and 0.68 < moved_rotation[2] < 0.74
        and 0.68 < moved_rotation[3] < 0.74,
        f"dragged key did not keep the 90 degree rotation: {moved_rotation!r}",
    )
    print("ok: dragged a timeline key dot so it snapped to 1.5 s with its rotation kept")

    # Move Bone drags the child tail to turn that bone around its head; the
    # rest skeleton stays unchanged while the pose stores the turn.
    reload_editor(client, timeout)
    open_document_fixture(
        client, "animate-move.simp", fixture, timeout, "Animate Move Bone check"
    )
    press_key(client, "6")
    settle(client, frames=4)
    click(client, RAIL_X, ANIMATE_BONE_MOVE_Y)
    settle(client, frames=3)
    drag(
        client,
        BONE_FIXTURE_TAIL_X,
        BONE_FIXTURE_TAIL_Y,
        BONE_FIXTURE_TAIL_X + BONE_DRAG_DX,
        BONE_FIXTURE_TAIL_Y + BONE_DRAG_DY,
    )
    settle(client, frames=5)
    shot("33-animate-moved.png")
    moved = save_document_fixture(
        client, timeout, "animate-move.simp", 1, "Save after Move Bone drag"
    )
    require(
        moved.get("rig") == fixture["rig"],
        "Move Bone changed the rest rig instead of posing it",
    )
    turn = moved.get("pose", {}).get("bones", [{}, {}])[1].get("rotation", [])
    require(
        isinstance(turn, list) and len(turn) == 4 and abs(turn[3]) < 0.998,
        f"Move Bone drag did not pose the child bone: {turn!r}",
    )
    print("ok: Move Bone drag posed the child bone and kept the rest rig")

    # Add Bone starts the new bone at its parent's tail, keeping joints joined.
    click(client, RAIL_X, ANIMATE_BONE_ADD_Y)
    settle(client, frames=3)
    click(client, 760, 350)
    settle(client, frames=5)
    added = save_document_fixture(
        client, timeout, "animate-move.simp", 2, "Save after connected Add Bone"
    )
    bones = added.get("rig", {}).get("bones", [])
    require(len(bones) == 3, f"Add Bone did not append a bone: {bones!r}")
    parent = bones[2].get("parent")
    require(
        isinstance(parent, int) and 0 <= parent < 2,
        f"added bone has an invalid parent: {bones[2]!r}",
    )
    head = bones[2].get("head")
    tail = bones[parent].get("tail")
    require(
        isinstance(head, list)
        and isinstance(tail, list)
        and len(head) == 3
        and len(tail) == 3
        and all(abs(a - b) < 1e-4 for a, b in zip(head, tail)),
        f"added bone does not start at its parent tail: head={head!r} parent={parent} tail={tail!r}",
    )
    reload_editor(client, timeout)
    print("ok: Add Bone joined the new bone to its parent's tail")

    # Open a fresh copy of the rigged cube in Animate: the right panel opened
    # with N and scrolled to the Rig section shows the rest pose (`2 bones,
    # pose: rest`) and the X, Y and Z 0 degree fields. Saving in that state
    # keeps the rest rig and the identity (0 degree) pose.
    open_document_fixture(
        client,
        "animate-rest.simp",
        fixture,
        timeout,
        "Animate rest pose panel check",
    )
    press_key(client, "6")
    settle(client, frames=4)
    press_key(client, "n")
    settle(client, frames=4)
    dims = viewport_size(client, "Animate rest pose panel check")
    drag(
        client,
        dims["w"] - PANEL_SCROLLBAR_FROM_RIGHT,
        PANEL_SCROLLBAR_TOP_Y,
        dims["w"] - PANEL_SCROLLBAR_FROM_RIGHT,
        PANEL_SCROLL_RIG_Y,
    )
    settle(client, frames=3)
    shot("42-animate-rig-rest.png")
    rest = save_document_fixture(
        client,
        timeout,
        "animate-rest.simp",
        1,
        "Save after Animate rest pose panel",
    )
    require(
        rest.get("rig") == fixture["rig"],
        "Animate rest pose panel changed the rest rig",
    )
    rest_bones = rest.get("pose", {}).get("bones", [])
    require(
        len(rest_bones) == 2
        and all(
            bone.get("rotation") == [0.0, 0.0, 0.0, 1.0]
            and bone.get("translation") == [0.0, 0.0, 0.0]
            for bone in rest_bones
        ),
        f"Animate rest pose panel did not keep the 0 degree pose: {rest_bones!r}",
    )
    print("ok: Animate rest pose panel saved the rest rig with a 0 degree pose")
    reload_editor(client, timeout)


def animate_preset_fixture():
    """Cube rig with the named main bones so walk and wave move the mesh."""
    doc = json.loads(json.dumps(CUBE_DOC))
    bone_rows = [
        ("hips", None, [0.0, -0.1, 0.0], [0.0, 0.05, 0.0]),
        ("spine", 0, [0.0, 0.05, 0.0], [0.0, 0.2, 0.0]),
        ("chest", 1, [0.0, 0.2, 0.0], [0.0, 0.35, 0.0]),
        ("head", 2, [0.0, 0.35, 0.0], [0.0, 0.5, 0.0]),
        ("upper_arm_l", 2, [0.0, 0.35, 0.0], [0.2, 0.35, 0.0]),
        ("forearm_l", 4, [0.2, 0.35, 0.0], [0.4, 0.35, 0.0]),
        ("hand_l", 5, [0.4, 0.35, 0.0], [0.5, 0.35, 0.0]),
        ("upper_arm_r", 2, [0.0, 0.35, 0.0], [-0.2, 0.35, 0.0]),
        ("forearm_r", 7, [-0.2, 0.35, 0.0], [-0.4, 0.35, 0.0]),
        ("hand_r", 8, [-0.4, 0.35, 0.0], [-0.5, 0.35, 0.0]),
        ("thigh_l", 0, [0.2, -0.1, 0.0], [0.2, -0.3, 0.0]),
        ("shin_l", 10, [0.2, -0.3, 0.0], [0.2, -0.5, 0.0]),
        ("foot_l", 11, [0.2, -0.5, 0.0], [0.2, -0.5, 0.2]),
        ("thigh_r", 0, [-0.2, -0.1, 0.0], [-0.2, -0.3, 0.0]),
        ("shin_r", 13, [-0.2, -0.3, 0.0], [-0.2, -0.5, 0.0]),
        ("foot_r", 14, [-0.2, -0.5, 0.0], [-0.2, -0.5, 0.2]),
    ]
    doc["rig"] = {
        "bones": [
            {"name": name, "parent": parent, "head": head, "tail": tail}
            for name, parent, head, tail in bone_rows
        ],
        "influences": [
            [{"bone": bone, "weight": 1.0}]
            for bone in [15, 12, 6, 9, 14, 11, 5, 8]
        ],
    }
    doc["pose"] = {
        "bones": [
            {"rotation": [0.0, 0.0, 0.0, 1.0], "translation": [0.0, 0.0, 0.0]}
            for _ in bone_rows
        ]
    }
    return doc


def check_animate_presets(client, timeout, screenshots):
    """Apply every preset, check its paths and loop, and scrub the timeline."""

    def shot(name):
        if screenshots:
            client.screenshot(screenshots / name)

    fixture = animate_preset_fixture()
    bone_names = [bone["name"] for bone in fixture["rig"]["bones"]]

    def paths_by_name(saved):
        return {
            bone_names[path["bone"]]: path
            for path in saved.get("animation", {}).get("paths", [])
        }

    def require_loop(paths, expected, duration, label):
        require(
            set(paths) == expected,
            f"{label} preset keyed {sorted(paths)}, expected {sorted(expected)}",
        )
        for name, path in paths.items():
            keys = path.get("keys", [])
            require(
                len(keys) == 9,
                f"{label} path {name} should have 9 keys: {len(keys)}",
            )
            times = [key.get("time") for key in keys]
            require(
                all(isinstance(time, (int, float)) for time in times)
                and times == sorted(times)
                and abs(times[0]) < 1e-4
                and abs(times[-1] - duration) < 1e-3,
                f"{label} path {name} has bad key times: {times!r}",
            )
            first, last = keys[0], keys[-1]
            require(
                all(
                    abs(a - b) < 1e-4
                    for a, b in zip(first["position"], last["position"])
                )
                and all(
                    abs(a - b) < 1e-4
                    for a, b in zip(first["rotation"], last["rotation"])
                ),
                f"{label} path {name} does not loop: {first!r} vs {last!r}",
            )

    def require_pose_not_rest(after, bone, label):
        q = after["pose"]["bones"][bone]["rotation"]
        require(
            abs(q[3]) < 0.98,
            f"{label} did not pose {bone_names[bone]} at 0 s: {q!r}",
        )

    reload_editor(client, timeout)
    open_document_fixture(
        client, "animate-presets.simp", fixture, timeout, "Animate preset check"
    )
    press_key(client, "6")
    settle(client, frames=4)
    shot("34-animate-preset-before.png")

    # Wave keys the right arm and loops after 1.2 s.
    click(client, ANIMATE_PRESET_WAVE_X, ANIMATE_PRESET_Y)
    settle(client, frames=6)
    shot("35-animate-preset-wave.png")
    wave = save_document_fixture(
        client, timeout, "animate-presets.simp", 1, "Save after Wave preset"
    )
    require(
        wave.get("rig") == fixture["rig"],
        "Wave preset changed the rest rig",
    )
    wave_paths = paths_by_name(wave)
    require_loop(
        wave_paths,
        {"hips", "spine", "chest", "head", "upper_arm_r", "forearm_r", "hand_r"},
        1.2,
        "Wave",
    )
    require(
        "thigh_l" not in wave_paths and "upper_arm_l" not in wave_paths,
        f"Wave preset keyed bones it does not use: {sorted(wave_paths)}",
    )
    require_pose_not_rest(wave, bone_names.index("upper_arm_r"), "Wave")

    # Scrubbing the timeline applies the keyed wave pose without touching rest.
    click(
        client,
        ANIMATE_TIMELINE_LEFT + ANIMATE_TIMELINE_SPAN * 0.25,
        ANIMATE_TIMELINE_Y,
    )
    settle(client, frames=5)
    shot("36-animate-preset-wave-scrubbed.png")
    wave_scrub = save_document_fixture(
        client, timeout, "animate-presets.simp", 2, "Save after preset scrub"
    )
    require(
        wave_scrub.get("rig") == fixture["rig"],
        "preset timeline scrub changed the rest rig",
    )
    require(
        wave_scrub.get("pose") != wave.get("pose"),
        "scrubbing the Wave preset timeline did not change the pose",
    )
    print("ok: Wave preset keyed the right arm and timeline scrub moved the pose")

    # Walk replaces the Wave paths with a 1.0 s opposite-limb cycle.
    click(client, ANIMATE_PRESET_WALK_X, ANIMATE_PRESET_Y)
    settle(client, frames=6)
    shot("37-animate-preset-walk.png")
    walk = save_document_fixture(
        client, timeout, "animate-presets.simp", 3, "Save after Walk preset"
    )
    require(
        walk.get("rig") == fixture["rig"],
        "Walk preset changed the rest rig",
    )
    walk_paths = paths_by_name(walk)
    require_loop(
        walk_paths,
        {
            "hips",
            "spine",
            "chest",
            "head",
            "thigh_l",
            "thigh_r",
            "shin_l",
            "shin_r",
            "foot_l",
            "foot_r",
            "upper_arm_l",
            "upper_arm_r",
            "forearm_l",
            "forearm_r",
        },
        1.0,
        "Walk",
    )
    require(
        "hand_r" not in walk_paths,
        "Walk preset did not replace the Wave paths",
    )
    require(
        walk_paths["thigh_l"]["keys"][2]["rotation"]
        != walk_paths["thigh_r"]["keys"][2]["rotation"],
        "Walk preset thighs do not alternate",
    )
    click(
        client,
        ANIMATE_TIMELINE_LEFT + ANIMATE_TIMELINE_SPAN * 0.25,
        ANIMATE_TIMELINE_Y,
    )
    settle(client, frames=5)
    shot("38-animate-preset-walk-scrubbed.png")
    walk_scrub = save_document_fixture(
        client, timeout, "animate-presets.simp", 4, "Save after Walk scrub"
    )
    require(
        walk_scrub.get("rig") == fixture["rig"],
        "Walk timeline scrub changed the rest rig",
    )
    require(
        walk_scrub.get("pose") != walk.get("pose"),
        "scrubbing the Walk preset timeline did not change the pose",
    )
    print("ok: Walk preset replaced Wave paths and scrubbed its alternating stride")

    # Idle replaces Walk with a gentle 2.0 s core and arm loop.
    click(client, ANIMATE_PRESET_IDLE_X, ANIMATE_PRESET_Y)
    settle(client, frames=6)
    idle = save_document_fixture(
        client, timeout, "animate-presets.simp", 5, "Save after Idle preset"
    )
    require(
        idle.get("rig") == fixture["rig"],
        "Idle preset changed the rest rig",
    )
    idle_paths = paths_by_name(idle)
    require_loop(
        idle_paths,
        {
            "hips",
            "spine",
            "chest",
            "head",
            "upper_arm_l",
            "upper_arm_r",
            "forearm_l",
            "forearm_r",
        },
        2.0,
        "Idle",
    )
    click(
        client,
        ANIMATE_TIMELINE_LEFT + ANIMATE_TIMELINE_SPAN * 0.25,
        ANIMATE_TIMELINE_Y,
    )
    settle(client, frames=5)
    shot("39-animate-preset-idle-scrubbed.png")
    idle_scrub = save_document_fixture(
        client, timeout, "animate-presets.simp", 6, "Save after Idle scrub"
    )
    require(
        idle_scrub.get("rig") == fixture["rig"],
        "Idle timeline scrub changed the rest rig",
    )
    require(
        idle_scrub.get("pose") != idle.get("pose"),
        "scrubbing the Idle preset timeline did not change the pose",
    )
    print("ok: Idle preset keyed core and arms and scrubbed its sway")

    # Talk replaces Idle with a 2.0 s head, body and hand gesture loop.
    click(client, ANIMATE_PRESET_TALK_X, ANIMATE_PRESET_Y)
    settle(client, frames=6)
    shot("40-animate-preset-talk.png")
    talk = save_document_fixture(
        client, timeout, "animate-presets.simp", 7, "Save after Talk preset"
    )
    require(
        talk.get("rig") == fixture["rig"],
        "Talk preset changed the rest rig",
    )
    talk_paths = paths_by_name(talk)
    require_loop(
        talk_paths,
        {
            "hips",
            "spine",
            "chest",
            "head",
            "upper_arm_l",
            "forearm_l",
            "hand_l",
            "upper_arm_r",
            "forearm_r",
            "hand_r",
        },
        2.0,
        "Talk",
    )
    require_pose_not_rest(talk, bone_names.index("forearm_l"), "Talk")
    print("ok: Talk preset keyed head, body and hand gestures")

    # Run replaces Talk with a fast 0.6 s stride and larger arm swing.
    click(client, ANIMATE_PRESET_RUN_X, ANIMATE_PRESET_Y)
    settle(client, frames=6)
    run = save_document_fixture(
        client, timeout, "animate-presets.simp", 8, "Save after Run preset"
    )
    require(
        run.get("rig") == fixture["rig"],
        "Run preset changed the rest rig",
    )
    run_paths = paths_by_name(run)
    require_loop(
        run_paths,
        {
            "hips",
            "spine",
            "chest",
            "head",
            "thigh_l",
            "thigh_r",
            "shin_l",
            "shin_r",
            "foot_l",
            "foot_r",
            "upper_arm_l",
            "upper_arm_r",
            "forearm_l",
            "forearm_r",
        },
        0.6,
        "Run",
    )
    require(
        run_paths["thigh_l"]["keys"][2]["rotation"]
        != run_paths["thigh_r"]["keys"][2]["rotation"],
        "Run preset thighs do not alternate",
    )
    click(
        client,
        ANIMATE_TIMELINE_LEFT + ANIMATE_TIMELINE_SPAN * 0.25,
        ANIMATE_TIMELINE_Y,
    )
    settle(client, frames=5)
    shot("41-animate-preset-run-scrubbed.png")
    run_scrub = save_document_fixture(
        client, timeout, "animate-presets.simp", 9, "Save after Run scrub"
    )
    require(
        run_scrub.get("rig") == fixture["rig"],
        "Run timeline scrub changed the rest rig",
    )
    require(
        run_scrub.get("pose") != run.get("pose"),
        "scrubbing the Run preset timeline did not change the pose",
    )
    print("ok: Run preset keyed a fast alternating stride and scrubbed its pose")
    reload_editor(client, timeout)


def run_mobile_touch_cases(client, timeout, screenshots):
    """Check compact portrait and landscape layouts with real touch input."""

    def shot(name):
        if screenshots:
            client.screenshot(screenshots / name)

    fixture = animated_rig_fixture()
    for case in MOBILE_CASES:
        name = case["name"]
        width = case["width"]
        height = case["height"]
        base = case["screenshot_base"]
        context = f"compact {name} touch check"
        set_browser_viewport(client, width, height, context)
        reload_editor(client, timeout)
        client.js(TOUCH_PROBE_JS)
        require_touch_layout(client, width, height, context)
        shot(f"{base}-mobile-{name}-start.png")
        print(
            f"ok: compact {name} layout fits {width}x{height} with coarse touch input"
        )

        file_name = f"mobile-{name}.simp"
        open_document_fixture(client, file_name, fixture, timeout, context)
        press_key(client, "6")
        settle(client, frames=4)
        shot(f"{base + 1}-mobile-{name}-animate.png")

        timeline_y = case["timeline_y"]
        track_span = width - 2 * ANIMATE_TIMELINE_LEFT

        # Touch-scrub halfway; the saved pose must be the 45 degree key.
        touch_tap(
            client,
            ANIMATE_TIMELINE_LEFT + track_span * 0.5,
            case["scrub_y"],
        )
        settle(client, frames=4)
        scrubbed = save_document_fixture(
            client,
            timeout,
            file_name,
            1,
            f"Save after compact {name} touch timeline scrub",
        )
        require(
            scrubbed.get("rig") == fixture["rig"],
            f"compact {name}: touch timeline scrub changed the rest rig",
        )
        rotation = scrubbed.get("pose", {}).get("bones", [{}])[0].get("rotation", [])
        require(
            isinstance(rotation, list)
            and len(rotation) == 4
            and abs(rotation[0]) < 0.02
            and abs(rotation[1]) < 0.02
            and 0.30 < rotation[2] < 0.46
            and 0.88 < rotation[3] < 0.97,
            f"compact {name}: touch timeline scrub did not apply the 45 degree key: "
            f"{rotation!r}",
        )
        print(f"ok: compact {name} touch timeline scrub applied the 45 degree pose")

        # Open the panel, touch-drag its scrollbar to Reset Pose, and tap it.
        press_key(client, "n")
        settle(client, frames=4)
        touch_drag(
            client,
            case["scrollbar_x"],
            case["scroll_from_y"],
            case["scrollbar_x"],
            case["scroll_to_y"],
            steps=10,
        )
        settle(client, frames=4)
        shot(f"{base + 2}-mobile-{name}-panel-scrolled.png")
        touch_tap(client, case["reset_pose_x"], case["reset_pose_y"])
        settle(client, frames=4)
        reset = save_document_fixture(
            client,
            timeout,
            file_name,
            2,
            f"Save after compact {name} panel touch scroll and Reset Pose",
        )
        require(
            reset.get("rig") == fixture["rig"],
            f"compact {name}: panel scroll and Reset Pose changed the rest rig",
        )
        reset_bones = reset.get("pose", {}).get("bones", [])
        require(
            len(reset_bones) == 2
            and all(
                bone.get("rotation") == [0.0, 0.0, 0.0, 1.0]
                and bone.get("translation") == [0.0, 0.0, 0.0]
                for bone in reset_bones
            ),
            f"compact {name}: Reset Pose after the panel touch scroll did not "
            f"restore the 0 degree pose: {reset_bones!r}",
        )
        print(
            f"ok: compact {name} panel touch scrollbar drag reached Reset Pose "
            "and cleared the pose"
        )

        # Close the panel and touch-drag the 2 s key dot to 1.5 s (75 percent).
        press_key(client, "n")
        settle(client, frames=4)
        key_from_x = ANIMATE_TIMELINE_LEFT + track_span
        key_to_x = ANIMATE_TIMELINE_LEFT + track_span * 0.75
        touch_drag(
            client,
            key_from_x,
            timeline_y,
            key_to_x,
            timeline_y,
            steps=12,
            hold=True,
        )
        settle(client, frames=5)
        shot(f"{base + 3}-mobile-{name}-key-held.png")
        touch_release(client)
        shot(f"{base + 4}-mobile-{name}-key-dropped.png")
        retimed = save_document_fixture(
            client,
            timeout,
            file_name,
            3,
            f"Save after compact {name} touch timeline key drag",
        )
        require(
            retimed.get("rig") == fixture["rig"],
            f"compact {name}: touch timeline key drag changed the rest rig",
        )
        keys = retimed.get("animation", {}).get("paths", [{}])[0].get("keys", [])
        require(
            len(keys) == 2
            and abs(keys[0].get("time", -1)) < 1e-4
            and abs(keys[1].get("time", -1) - 1.5) < 0.03,
            f"compact {name}: touch key drag did not snap the 2 s key to 1.5 s: "
            f"{keys!r}",
        )
        moved_rotation = keys[1].get("rotation", [])
        require(
            isinstance(moved_rotation, list)
            and len(moved_rotation) == 4
            and abs(moved_rotation[0]) < 0.02
            and abs(moved_rotation[1]) < 0.02
            and 0.68 < moved_rotation[2] < 0.74
            and 0.68 < moved_rotation[3] < 0.74,
            f"compact {name}: touch-dragged key did not keep the 90 degree "
            f"rotation: {moved_rotation!r}",
        )
        print(
            f"ok: compact {name} touch-dragged a timeline key to 1.5 s with its "
            "rotation kept"
        )

        # Timeline markers on touch: add Start and Stop, drag a flag onto a
        # snapped 24 fps frame, step it with +/-1f, and cancel a held drag.
        def marker_times(doc, label):
            entries = doc.get("markers", {}).get("markers", [])
            require(
                isinstance(entries, list),
                f"compact {name} {label}: saved markers are not a list: {entries!r}",
            )
            return {entry.get("name"): entry.get("time") for entry in entries}

        def require_markers(doc, expected, label):
            times = marker_times(doc, label)
            require(
                times.keys() == expected.keys()
                and all(
                    abs(times[key] - value) < 1e-4
                    for key, value in expected.items()
                ),
                f"compact {name} {label}: markers are {times!r}, "
                f"expected {expected!r}",
            )

        def x_at(time):
            return ANIMATE_TIMELINE_LEFT + track_span * (time / 2.0)

        def save_markers(writes, label, keep_pointer=False):
            return save_document_fixture(
                client,
                timeout,
                file_name,
                writes,
                f"Save after compact {name} {label}",
                keep_pointer=keep_pointer,
            )

        touch_tap(client, x_at(0.5), case["marker_start_scrub_y"])
        settle(client, frames=4)
        touch_tap(client, case["marker_set_x"], case["marker_start_row1_y"])
        settle(client, frames=4)
        require_markers(
            save_markers(4, "Set Marker at 0.5 s"),
            {"Start": 0.5},
            "Set Marker at 0.5 s",
        )
        touch_tap(client, case["marker_field_x"], case["marker_row1_y"])
        settle(client, frames=3)
        hotkey(client, [CTRL], "a")
        type_text(client, "Stop")
        settle(client, frames=3)
        touch_tap(client, x_at(1.5), case["marker_scrub_y"])
        settle(client, frames=4)
        touch_tap(client, case["marker_set_x"], case["marker_row1_y"])
        settle(client, frames=4)
        require_markers(
            save_markers(5, "add Start and Stop markers"),
            {"Start": 0.5, "Stop": 1.5},
            "add Start and Stop markers",
        )
        print(f"ok: compact {name} touch added Start and Stop timeline markers")

        # Drag the Start flag from 0.5 s to 0.83 s; the nearest 24 fps frame is
        # frame 20 (0.8333 s), and Stop must stay at 1.5 s.
        touch_drag(
            client,
            x_at(0.5),
            case["marker_flag_y"],
            x_at(0.83),
            case["marker_flag_y"],
            steps=10,
        )
        settle(client, frames=5)
        require_markers(
            save_markers(6, "drag Start flag to snap frame"),
            {"Start": 20.0 / 24.0, "Stop": 1.5},
            "drag Start flag to snap frame 20",
        )
        print(
            f"ok: compact {name} touch-dragged the Start flag to snapped frame 20"
        )

        touch_tap(client, case["marker_plus_x"], case["marker_row2_y"])
        settle(client, frames=4)
        require_markers(
            save_markers(7, "Marker +1f"),
            {"Start": 21.0 / 24.0, "Stop": 1.5},
            "Marker +1f",
        )
        touch_tap(client, case["marker_minus_x"], case["marker_row2_y"])
        settle(client, frames=4)
        require_markers(
            save_markers(8, "Marker -1f"),
            {"Start": 20.0 / 24.0, "Stop": 1.5},
            "Marker -1f",
        )
        print(f"ok: compact {name} touch Marker +1f and -1f stepped by one frame")

        # Hold a touch drag from frame 20 to 1.25 s. Save while held to prove
        # the drag preview moved Start to 1.25 s, press Escape while still held
        # and save again to prove Start returned to frame 20, then release and
        # save once more to prove the release keeps the cancelled position.
        touch_drag(
            client,
            x_at(20.0 / 24.0),
            case["marker_flag_y"],
            x_at(1.25),
            case["marker_flag_y"],
            steps=10,
            hold=True,
        )
        settle(client, frames=5)
        require_markers(
            save_markers(9, "held Start flag drag", keep_pointer=True),
            {"Start": 1.25, "Stop": 1.5},
            "held Start flag drag",
        )
        press_key_held(client, ESCAPE)
        settle(client, frames=4)
        require_markers(
            save_markers(10, "Escape-cancelled held drag", keep_pointer=True),
            {"Start": 20.0 / 24.0, "Stop": 1.5},
            "Escape-cancelled held drag",
        )
        touch_release(client)
        require_markers(
            save_markers(11, "released cancelled Start flag drag"),
            {"Start": 20.0 / 24.0, "Stop": 1.5},
            "released cancelled Start flag drag",
        )
        print(f"ok: compact {name} Escape cancelled a held touch flag drag")

        # On-screen Cancel control: drag the flag to 1.25 s, move the held
        # pointer onto the red Cancel control at the bottom right of the
        # timeline (below the marker flag band), and release. This cancels
        # without Escape.
        cancel_x = width - 56
        cancel_y = case["cancel_y"]
        touch_drag(
            client,
            x_at(20.0 / 24.0),
            case["marker_flag_y"],
            x_at(1.25),
            case["marker_flag_y"],
            steps=10,
            hold=True,
        )
        settle(client, frames=5)
        require_markers(
            save_markers(12, "held drag before on-screen Cancel", keep_pointer=True),
            {"Start": 1.25, "Stop": 1.5},
            "held drag before on-screen Cancel",
        )
        shot(f"{53 if name == 'portrait' else 54}-mobile-{name}-marker-cancel.png")
        touch_move(client, cancel_x, cancel_y, steps=4)
        settle(client, frames=4)
        touch_release(client)
        settle(client, frames=4)
        require_markers(
            save_markers(13, "on-screen Cancel release"),
            {"Start": 20.0 / 24.0, "Stop": 1.5},
            "on-screen Cancel release",
        )
        print(f"ok: compact {name} on-screen Cancel stopped a touch flag drag")

        # A second finger taps Cancel while the first finger keeps dragging.
        touch_drag(
            client,
            x_at(20.0 / 24.0),
            case["marker_flag_y"],
            x_at(1.25),
            case["marker_flag_y"],
            steps=10,
            hold=True,
        )
        settle(client, frames=5)
        require_markers(
            save_markers(14, "held drag before second-finger Cancel", keep_pointer=True),
            {"Start": 1.25, "Stop": 1.5},
            "held drag before second-finger Cancel",
        )
        touch_second_tap(client, cancel_x, cancel_y)
        settle(client, frames=5)
        require_markers(
            save_markers(15, "second-finger Cancel while held", keep_pointer=True),
            {"Start": 20.0 / 24.0, "Stop": 1.5},
            "second-finger Cancel while held",
        )
        touch_release(client)
        require_markers(
            save_markers(16, "second-finger Cancel after release"),
            {"Start": 20.0 / 24.0, "Stop": 1.5},
            "second-finger Cancel after release",
        )
        print(f"ok: compact {name} second-finger tap on Cancel stopped the drag")

        # Browser pointercancel interruption: save while held to prove the
        # drag moved Start, dispatch pointercancel, then save while the
        # WebDriver touch is still down and again after release.
        touch_drag(
            client,
            x_at(20.0 / 24.0),
            case["marker_flag_y"],
            x_at(1.25),
            case["marker_flag_y"],
            steps=10,
            hold=True,
        )
        settle(client, frames=5)
        require_markers(
            save_markers(17, "held drag before pointercancel", keep_pointer=True),
            {"Start": 1.25, "Stop": 1.5},
            "held drag before pointercancel",
        )
        before_cancel = require_touch_layout(client, width, height, context)
        dispatch_pointer_cancel(client)
        settle(client, frames=5)
        require_markers(
            save_markers(18, "pointercancel while held", keep_pointer=True),
            {"Start": 20.0 / 24.0, "Stop": 1.5},
            "pointercancel while held",
        )
        touch_release(client)
        require_markers(
            save_markers(19, "pointercancel after release"),
            {"Start": 20.0 / 24.0, "Stop": 1.5},
            "pointercancel after release",
        )
        after_pointer = require_touch_layout(client, width, height, context)
        require(
            after_pointer.get("pointercancel", 0) > before_cancel.get("pointercancel", 0),
            f"compact {name}: pointercancel event was not seen: {after_pointer}",
        )
        print(f"ok: compact {name} pointercancel cancelled the drag without Escape")

        # Browser touchcancel interruption. Starting this drag also proves touch
        # input still works after the pointercancel above.
        touch_drag(
            client,
            x_at(20.0 / 24.0),
            case["marker_flag_y"],
            x_at(1.25),
            case["marker_flag_y"],
            steps=10,
            hold=True,
        )
        settle(client, frames=5)
        require_markers(
            save_markers(20, "held drag before touchcancel", keep_pointer=True),
            {"Start": 1.25, "Stop": 1.5},
            "held drag before touchcancel",
        )
        before_cancel = require_touch_layout(client, width, height, context)
        dispatch_touch_cancel(client)
        settle(client, frames=5)
        require_markers(
            save_markers(21, "touchcancel while held", keep_pointer=True),
            {"Start": 20.0 / 24.0, "Stop": 1.5},
            "touchcancel while held",
        )
        touch_release(client)
        require_markers(
            save_markers(22, "touchcancel after release"),
            {"Start": 20.0 / 24.0, "Stop": 1.5},
            "touchcancel after release",
        )
        after_touch = require_touch_layout(client, width, height, context)
        require(
            after_touch.get("touchcancel", 0) > before_cancel.get("touchcancel", 0),
            f"compact {name}: touchcancel event was not seen: {after_touch}",
        )
        touch_tap(client, case["marker_plus_x"], case["marker_row2_y"])
        settle(client, frames=4)
        require_markers(
            save_markers(23, "Marker +1f after touchcancel"),
            {"Start": 21.0 / 24.0, "Stop": 1.5},
            "Marker +1f after touchcancel",
        )
        touch_tap(client, case["marker_minus_x"], case["marker_row2_y"])
        settle(client, frames=4)
        require_markers(
            save_markers(24, "Marker -1f after touchcancel"),
            {"Start": 20.0 / 24.0, "Stop": 1.5},
            "Marker -1f after touchcancel",
        )
        print(f"ok: compact {name} touchcancel cancelled the drag and kept touch working")

        # Dragging a flag near the right end at flag-band height must commit,
        # not hit the Cancel control below the flag band. After the two frame
        # steps the portrait shelf has wrapped to the 15 px higher layout.
        late_flag_y = case["marker_flag_y"] - (15 if name == "portrait" else 0)
        touch_drag(
            client,
            x_at(1.5),
            late_flag_y,
            x_at(1.8),
            late_flag_y,
            steps=10,
        )
        settle(client, frames=5)
        require_markers(
            save_markers(25, "drag Stop near timeline end"),
            {"Start": 20.0 / 24.0, "Stop": 43.0 / 24.0},
            "drag Stop near timeline end",
        )
        print(f"ok: compact {name} right-end marker drag commits without hitting Cancel")

        status = require_touch_layout(client, width, height, context)
        require(
            status.get("pointerdown", 0) >= 1
            and status.get("pointermove", 0) >= 1
            and status.get("pointerup", 0) >= 1
            and "touch" in (status.get("pointerTypes") or [])
            and status.get("touchstart", 0) >= 1
            and status.get("touchmove", 0) >= 1
            and status.get("touchend", 0) >= 1,
            f"{context}: gestures did not fire touch input events: {status}",
        )
        print(
            f"ok: compact {name} touch gestures fired touch and touch pointer "
            f"events (touchstart {status['touchstart']}, pointerdown "
            f"{status['pointerdown']})"
        )


def check_mobile_touch_layout(client, timeout, screenshots):
    """Run compact touch checks and restore the original window rect."""

    try:
        original_rect = client.command("WebDriver:GetWindowRect", {})
    except SmokeError:
        original_rect = None
    try:
        run_mobile_touch_cases(client, timeout, screenshots)
    finally:
        if isinstance(original_rect, dict):
            restore = {
                key: original_rect[key]
                for key in ("x", "y", "width", "height")
                if isinstance(original_rect.get(key), (int, float))
            }
            if restore:
                try:
                    client.command("WebDriver:SetWindowRect", restore)
                    settle(client, frames=3)
                except SmokeError:
                    pass


def main(argv=None):
    parser = argparse.ArgumentParser(
        description=(
            "Serve dist/web (or an already running --url) and smoke-test it "
            "through Firefox Marionette, including the compact touch layouts; "
            "--url needs a build with the compact layout."
        )
    )
    parser.add_argument(
        "--web-dir",
        type=Path,
        default=ROOT / "dist" / "web",
        help="static site folder (default: dist/web)",
    )
    parser.add_argument(
        "--url",
        help=(
            "test an already running site URL, such as the live Preview, "
            "instead of serving --web-dir (ignores --web-dir)"
        ),
    )
    parser.add_argument(
        "--timeout",
        type=float,
        default=20.0,
        help=(
            "seconds to wait for each browser step (default: 20; "
            "recovery autosave waits use at least 8)"
        ),
    )
    parser.add_argument(
        "--screenshots",
        type=Path,
        help="optional folder for step screenshots",
    )
    parser.add_argument(
        "--keep",
        action="store_true",
        help="keep the temporary profile, logs and failure screenshot",
    )
    args = parser.parse_args(argv)

    web_dir = args.web_dir.resolve()
    if args.url:
        if not args.url.startswith(("http://", "https://")):
            raise SmokeError(f"--url must start with http:// or https://: {args.url}")
    else:
        for rel in ("index.html", "pkg/simp_app.js", "pkg/simp_app_bg.wasm"):
            if not (web_dir / rel).is_file():
                raise SmokeError(
                    f"{web_dir} is missing {rel}; run ./packaging/build-web.sh first"
                )
    xvfb = find_tool("XVFB", ["Xvfb"])
    if not xvfb:
        raise SmokeError("Xvfb not found; install Xvfb or set XVFB=/path/to/Xvfb")
    firefox = find_tool("FIREFOX", ["firefox", "firefox-esr"])
    if not firefox:
        raise SmokeError(
            "Firefox not found; install firefox or set FIREFOX=/path/to/firefox"
        )
    if args.screenshots:
        args.screenshots.mkdir(parents=True, exist_ok=True)

    work = Path(tempfile.mkdtemp(prefix="simp-web-smoke-"))
    httpd = None
    xvfb_proc = None
    firefox_proc = None
    log_files = []
    client = None
    passed = False
    failure_note = ""
    try:
        if args.url:
            url = args.url.rstrip("/") + "/"
            print(f"checking live URL {url}")
        else:
            httpd, url = start_server(web_dir)
        display, xvfb_proc = start_xvfb(xvfb, work, log_files)
        firefox_proc, port, firefox_log = start_firefox(
            firefox, display, work, log_files
        )
        client = Marionette(
            port, timeout=30, proc=firefox_proc, log_path=firefox_log
        )
        client.new_session()
        client.navigate(url)
        wait_boot(client, args.timeout)
        run_checks(client, args)
        passed = True
    except Exception:
        if client is not None:
            try:
                shot = client.screenshot(work / "failure.png")
                failure_note = f"; screenshot: {shot}"
            except Exception:
                pass
        raise
    finally:
        if client is not None:
            client.close()
        terminate_process(firefox_proc)
        terminate_process(xvfb_proc)
        if httpd is not None:
            httpd.shutdown()
            httpd.server_close()
        for log in log_files:
            try:
                log.close()
            except OSError:
                pass
        if passed and not args.keep:
            shutil.rmtree(work, ignore_errors=True)
        else:
            print(f"kept smoke files in {work}{failure_note}", file=sys.stderr)
    print("web smoke passed")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except SmokeError as error:
        print(f"error: {error}", file=sys.stderr)
        sys.exit(1)
