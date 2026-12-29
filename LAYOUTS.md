# SIMP — Interface Layout Brainstorm

Goal: three jobs on one screen, and the screen must not feel like a cockpit.
Constraint from you: simple brushes, tessellation for detail, bump/normal paint
for fine detail without more polygons.

**Decided: layout A**, with the `Space` radial brush picker and the `Ctrl+K`
command bar. It is now plan section 5.6, decision D12. This file stays as the
record of the alternatives. The sketches show screen regions, not pixel mockups.

---

## 1. The detail stack

Your three requests fit one pipeline. Each step adds detail at a lower cost than
the step above it.

```
  1. LOW-POLY CAGE          6 faces, sharp, cheap.  Model here.
         |
         v
  2. TESSELLATE             1-3 levels, deliberate press of a button.
         |                  The cage stays; the surface gets more faces.
         v
  3. SCULPT                 6 simple brushes move vertices.
         |                  Real shape, still countable polygons.
         v
  4. PAINT COLOR            base, roughness, metalness.
         |
         v
  5. PAINT HEIGHT  ------>  bump shading in the viewport. Free, no polygons.
         |                  On export: bake to a normal map (RGB).
         v
  EXPORT  .simp  +  GLB with one normal map
```

Rule the UI must teach: **do not subdivide to get detail that a bump map can
give.** Tessellation changes the silhouette. Bump changes only the light. The app
says this once, in the tessellation panel, then stops nagging.

### Tessellation, in SIMP terms

- One button: `Tessellate`, levels 0-3, on the whole object or the selection.
- Level 1 makes 4 faces from 1. A 6-face cube becomes 24, 96, 384 faces.
- The cage stays editable. `Tab` swaps cage and surface.
- A readout shows the cost before you press: `6 -> 96 faces`.
- Never automatic. It never adds faces while you sculpt. This keeps decision D5:
  fixed topology, predictable meshes.

### Bump and normal, in one line each

- **Bump map**: a grayscale height picture. Light treats bright as high. One
  channel, easy to paint, no math from the artist.
- **Normal map**: an RGB picture of surface direction. Stronger and accurate, but
  hard to paint by hand.

SIMP stores **height**, because height is what a brush can paint. The viewport
turns height into a normal for shading. Export bakes height into a normal map,
because game engines expect that. Painting a normal map directly is out of v1.

---

## 2. Five layouts

### A. Three modes, two panels

One mode at a time. Only the tools of that mode exist on screen.

```
  TOP     SIMP   chair.simp        [Model] [Sculpt] [Paint]      iso
  ------------------------------------------------------------------------
  LEFT    push/pull  draw  move  cut  mirror  uv   6 icons, current mode only
  CENTER  3D view . . . . fills all remaining space . . . .
  BOTTOM  radius ==---   power ===--   [Draw][Pinch][Flat][Smooth]
  RIGHT   nothing. Press N for the Object panel.
```

- Wins: the smallest mental load. A beginner sees 7 tools, not 40.
- Loses: switching modes to check a material, and no place for steady info.
- Effort: lowest.
- AI mapping: best. Each mode has a short, fixed element list for the manual.

### B. Canvas first, floating palette

Almost no chrome. Everything is a popover or a radial menu.

```
  TOP     < chair.simp                                        60 fps  (o)
  CENTER  3D view, edge to edge
          hold Space -> small radial brush picker at the cursor
  BOTTOM  [Model][Sculpt][Paint]        every other panel: a popover
```

- Wins: the most canvas. Calm and modern after two days of practice.
- Loses: everything is hidden. Bad first run. A newcomer cannot see what the
  program can do.
- Effort: medium. The radial menu and popovers are custom work.
- AI mapping: poor. A manual cannot point at a control that appears only while a
  key is held.

### C. Classic split studio

Viewport left, one tall scrolling panel right, brush shelf under the viewport.

```
  TOP     SIMP   chair.simp                     iso    undo  redo
  ------------------------------------------------------------------------
  LEFT    3D view, about 70% of the width
  RIGHT   one scrolling panel, 30%, collapsible sections:
            Object      name, faces 96
            Transform   pos / rot / scale
            Detail      tessellate [1][2][3]
            Material    base  rough  metal  height
            Layers      bg, grain, scratch
  BOTTOM  brush shelf under the viewport only
```

- Wins: familiar to anyone who used Blender, Photoshop or Maya. Every control has
  a home. Easy to build from one panel with sections.
- Loses: this is the "overwhelming" look. About 40 controls visible at once.
- Effort: low.
- AI mapping: good, but long element lists.

### D. Guided steps

A step strip at the top. One panel per step.

```
  TOP     SIMP   chair.simp
  STEPS   [1 Shape] -> [2 Tessellate] -> [3 Sculpt] -> [4 Paint] -> [5 Export]
  ------------------------------------------------------------------------
  LEFT    3D view
  RIGHT   one panel for the current step:
            Step 3, Sculpt
            Brushes  [Draw][Pinch][Smooth][Flat][Grab][Crease]
            Size  ==---     Power ===-
            [x] Mirror X
  BOTTOM  one tip line, changes with the step
```

- Wins: a first-time user cannot get lost, and the order teaches the detail stack
  from section 1 for free. The build order matches the milestone list.
- Loses: painful on the tenth model. Steps block free movement.
- Effort: low.
- AI mapping: good. Each step is a small, stable screen.

### E. Command bar, agent first

The A layout plus a bar you type into. The same bar is what an AI uses.

```
  TOP     SIMP   chair.simp       [Model][Sculpt][Paint]        iso
  ------------------------------------------------------------------------
  LEFT    tool rail            3D view
  BOTTOM  > tessellate 2          hints: tessellate, brush, fill, export
```

- Wins: one code path from human to agent. A power user works without the mouse.
  The bar shows the exact command id that the AI manual uses, so each recipe
  matches the clicks one to one.
- Loses: typing is slower for brush strokes.
- Effort: small, because the command registry already exists (plan section 7).
- AI mapping: best, along with A.

---

## 3. Comparison

| | A Modes | B Canvas | C Split | D Steps | E Bar |
| --- | --- | --- | --- | --- | --- |
| Not overwhelming at first run | **best** | poor | poor | good | good |
| Speed on the tenth model | good | **best** | good | poor | good |
| Discoverability | good | poor | **best** | good | medium |
| Screen for the model | good | **best** | fair | good | good |
| Build effort | low | medium | low | low | low |
| Fits the AI manual | **best** | poor | good | good | **best** |

## 4. Recommendation

**A, with two small parts of B and E.**

- Mode tabs at the top: Model, Sculpt, Paint. Three, not five.
- Left rail: 6 tool icons for the current mode. Nothing else.
- Bottom shelf: brushes in Sculpt, colors and channels in Paint, primitives and
  edit ops in Model. One row, 56 px tall, no scrolling.
- Right panel: hidden by default, opens with `N`. Holds transform, tessellation
  levels, materials and layers. The busy content lives behind one key.
- `Space` opens a radial brush picker at the cursor (from B). Six brushes only.
- `Ctrl+K` opens the command bar (from E). It shows the command id it will run.

Why this one: smallest first screen, every control in a fixed place for the
manual to point at, and the least work to build.

### The whole brush set

| Brush | Key | What it does |
| --- | --- | --- |
| Draw | `1` | Push out; hold `Ctrl` to pull in |
| Smooth | `2` | Relax the surface |
| Pinch | `3` | Pull vertices together, sharpen a ridge |
| Flatten | `4` | Make the area flat, good for planes and cuts |
| Grab | `5` | Drag a region without a falloff change elsewhere |
| Crease | `6` | Sharp valley, for folds and panel lines |

Six is the limit. `Shift` while drawing smooths. That is the full sculpting
interface: six keys, two sliders, one mirror toggle. The brushes come from
Blender; the fixed polygon count and "a brush only moves the selection" come from
Wings3D.

### The Paint screen

```
  TOP     SIMP   chair.simp        [Model][Sculpt][Paint]        iso
  ------------------------------------------------------------------------
  LEFT    fill  erase  pick                             3 tools
  CENTER  3D view
  BOTTOM  color (o)  size ==---  soft ===-   Channel: [Base][Rough][Metal][H]
          Layers:  bg . grain . scratch                    +  -  eye
```

One channel selector row. `H` is height: paint up, `Ctrl` paints down. The layer
stack is one row of small chips, not a full panel.

### What lives behind `N`

Object name and face count; transform; **tessellation level 0-3** with a
`6 -> 96 faces` readout; material values; the layer list with blend modes.
Rarely touched, so it stays out of sight.

### First run

Empty document, Model mode, four buttons in the middle of the viewport: Cube,
Sphere, Cylinder, Import. One tip line under them. Nothing else. The tip goes
away as soon as a primitive exists.

---

## 5. Bump paint, on screen

- Painting height needs no new mode. It is the fourth channel in Paint.
- The brush behaves as it does for color: same size, softness, pressure. Only the
  target changes. One extra toggle: paint up or paint down.
- Visual aid: a `Height` view next to the view dropdown shows the height as
  grayscale, so you can check the picture you are making.
- Shading: the shader reads height at three nearby texels (plus and minus one)
  and builds a normal from the slope. No tangent data on the mesh, so no extra
  vertex work and no extra attribute in the file.
- Export: height becomes an RGB tangent-space normal map, and each UV island is
  padded outward a few texels so that engine mipmaps do not show seams.

**One honest limit:** height is stored per UV island. A brush stroke across a UV
seam shows a thin line unless the island is padded. The plan bleeds each island
outward after every unwrap and at export. It is a small known job, not a hidden
one.

---

## 6. What changes in PLAN.md after you pick

1. New section `UI layout` with the chosen sketch and the element ids.
1a. Model rail gains draw and push/pull, the SketchUp pair (PLAN D20, §6.3).
2. Paint section: add the **height channel** and the normal-map bake at export.
3. Smoothing section: tessellation is a user step with levels 0-3; `Tab` swaps
   cage and surface.
4. Milestones: the height channel and normal bake join M5; the radial menu and
   command bar join M2.
5. `TOOLS.json` gains `paint.height` and `mesh.tessellate`. The manual gains a
   recipe: "add fine detail without more polygons".

---

## 7. Export screen

One dialog, one screen. Preset first, details behind `Options`.

```
  EXPORT   chair.simp
  ----------------------------------------------------------------------
  FORMAT   [GLB]  [OBJ]  [STL]  [Imposter card]

  CARD     preset   [Quick card]  [Full card]
           coverage [Hemisphere]  views 8 x 4   cell 256 px
           atlas 2048 x 1024 (8.6 MB)   [x] normal + depth
  SHADER   [Bevy 0.20]  [plain WGSL]        the card ships with these

  PREVIEW  turntable: the card drawn by its own shader, next to the mesh
           worst angle 3.1/255    [x] card   [x] mesh

  [Cancel]                                                [Export]
```

- A card is a shader, not a screenshot. The preview draws the card with the same
  shader the engine will run. If it looks wrong here, it looks wrong in the game.
- Bevy is the target engine. The export writes a `bevy_impostor` example crate
  that spawns the card, so a match takes about 10 lines of code.
- `Quick card` is one view, one cell, blend and parallax off. For a tiny prop seen
  from one side.
- `Full card` is the grid above. The turntable shows the stepping before export,
  so you never ship a card that pops.
- `worst angle` is the largest pixel difference found by `simp check --card`. It is
  one number, not a report to read.
- The dialog never grows past these two states. Everything else is a checkbox.
- The same dialog is reachable as `simp cmd io.export_impostor ...`, so the manual
  and the screen name the same settings.
