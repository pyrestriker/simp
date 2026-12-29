# SIMP — Simple Integrated Modeling Program

SIMP is a low-poly 3D modelling, sculpting, painting, rigging and animation
tool for Linux. It is written in Rust with wgpu and egui, and it runs offline.
The same editor also builds as a WebAssembly browser demo.

![Rocket snail, modelled and painted in SIMP](docs/images/rocket_snail.jpg)

SIMP edits one low-poly mesh at a time. It keeps faces planar and objects
closed, and it uses metres with Y up. Every action is also a command, so the
GUI, the command line, JSON scripts and AI agents use the same code path.

## Work modes

| Mode | What it does |
| --- | --- |
| **Model** | Cube, plane, cylinder, cone, icosphere and quadsphere primitives. SketchUp-style push/pull. Draw lines, rectangles, circles, arcs and polygons on a face or across face edges. Inset, bevel, loop cut, slice, extrude, mirror, delete and merge. Move, rotate and scale with inference snap, grid snap and object, vertex, edge or face selection (loop, ring, grow, shrink, linked). |
| **Sculpt** | Six fixed-topology brushes: Draw, Grab, Smooth, Flatten, Pinch and Crease. Each has falloff curves, pressure, symmetry, mask and soft selection. |
| **Paint** | Automatic UV unwrap, three layers and six channels: base colour, roughness, metalness, height, occlusion and emissive. Pixel paint uses brush, fill, erase and pick. Vector paint keeps editable shapes, gradients and a UV editor. Height can bake to a normal map. |
| **Animate** | Bone tree, auto-bone, distance weights, weight paint, posing, five preset clips (Idle, Walk, Run, Talk, Wave), keyframes, markers, timeline zoom and playback. |
| **Hair** | Grown guide strands shown as double-sided ribbons, with comb, clump and trim brushes. |

- **Procedural generators:** 77 kinds in 12 categories. Each kind has a
  three-colour recipe and the solid, stripe or spot patterns that fit it, in
  Pixel and Vector modes.
- **Cloth:** convert an open shell to cloth and let it settle.
- **Exports:** GLB, OBJ + MTL with baked paint maps and hair ribbons, a
  shader-driven imposter card (WGSL and WESL, with a Bevy 0.20 example), and
  Vector UVs as SVG. All exports share a loss preflight that asks for
  confirmation before data is lost.
- **Automation:** the `simp` CLI (`cmd`, `run`, `check`, `shot`, `docs`,
  `mcp`), generated AI docs in `docs/ai/`, an MCP server, and a portable Agent
  Plugins package in `plugins/simp/`.
- **Browser demo:** the editor compiled to WebAssembly, with browser file
  dialogs and IndexedDB recovery. It has fewer generators (9 kinds), no mesh
  or card export, and a box-projection unwrap. See `packaging/README-web.md`.

![Chibi pirate Cthulhu model sheet: rest views and close-ups](docs/images/cthulhu.jpg)

## Status

SIMP is version 0.1.0 and a work in progress. Linux is the main desktop
platform. A Windows x86_64 EXE also builds from Linux and was tested under
Wine; it has not been tested on physical Windows hardware yet. Rigging,
weights, pose and timeline editing work, but GLB skin and animation clip
export is not built yet. `PLAN.md` holds the design and the status log.
`BACKLOG.md` lists deferred scope.

## Build and run

### Desktop app

You need Rust 1.95 or newer (edition 2024), Linux with X11 or Wayland, and
Vulkan or OpenGL drivers. The build also needs the usual development packages
for those desktop libraries.

```sh
cargo build --release -p simp-app --locked
./target/release/simp
```

Run the workspace tests with:

```sh
cargo test --workspace -- --test-threads=1
```

Some viewport tests use the GPU. They pass reliably one at a time.

### Windows EXE

Build the portable x86_64 Windows EXE from x86_64 Linux:

```sh
./packaging/build-windows.sh
```

The script writes `dist/SIMP-0.1.0-windows-x86_64.exe` (self-contained with
the static MSVC CRT, so it needs no Visual C++ Redistributable), its `.sha256`
checksum and `dist/README-windows.md`. It needs the Rust MSVC target,
`cargo-xwin` and the LLVM Clang tools (`clang`, `lld-link`, `llvm-lib` and
`llvm-rc`); the script installs the target and `cargo-xwin` when they are
missing.

Run it from Windows Command Prompt or PowerShell:

```powershell
.\SIMP-0.1.0-windows-x86_64.exe --open model.simp
.\SIMP-0.1.0-windows-x86_64.exe shot model.simp --out shot.png
```

The EXE was tested under Wine 8 (Lutris Wine-GE) with Xvfb and Mesa lavapipe,
not on physical Windows hardware. Under Wine, the EXE selects the Vulkan
backend automatically; `shot` and the window need an X display (Xvfb is
enough). On Windows it uses DX12. See `packaging/README-windows.md` for
details, CLI examples and MCP notes.

### AppImage

```sh
./packaging/build-appimage.sh
```

The script writes `dist/SIMP-0.1.0-x86_64.AppImage` and its `.sha256` file. It
downloads the AppImage tools on the first run. See `packaging/README.md` for
run notes, checks and MCP examples.

### Browser demo

You need the `wasm32-unknown-unknown` Rust target, `wasm-bindgen-cli` 0.2.130
(the script installs it into `target/web-tools` when missing) and `python3`.

```sh
rustup target add wasm32-unknown-unknown
./packaging/build-web.sh
python3 -m http.server 8080 --bind 127.0.0.1 --directory dist/web
```

Open `http://127.0.0.1:8080/`. The build writes `dist/web/` with relative
paths, so any static host can serve it. The host must send `.wasm` files as
`application/wasm`. See `packaging/README-web.md` for deploy steps, the live
check and the browser smoke test.

## Command line and agent tools

```sh
simp cmd mesh.add_primitive '{"primitive":"cube"}'
simp check model.simp
simp shot model.simp --view iso --out shot.png
simp mcp
```

- `docs/ai/MANUAL.md`: the AI manual, generated from the command registry.
- `docs/ai/TOOLS.json`: JSON schemas for all commands.
- `docs/ai/CHECKS.md` and `docs/ai/RECIPES/`: checks and worked recipes.
- `plugins/simp/`: portable Agent Plugins 1.0 package with the SIMP skill,
  bundled docs and the `simp mcp` config. See `plugins/simp/README.md`.

## Documentation

| File | Contents |
| --- | --- |
| `PLAN.md` | Product design, stack, milestones and status log. |
| `BACKLOG.md` | Ideas that are not in v1, with reasons and costs. |
| `docs/ai/` | Generated manual, tool schemas, checks and recipes. |
| `packaging/README.md` | AppImage build, run and MCP notes. |
| `packaging/README-windows.md` | Windows EXE build, run and Wine test notes. |
| `packaging/README-web.md` | Browser demo build, differences, deploy and smoke test. |
| `plugins/simp/README.md` | Agent plugin install for Claude Code, Codex, Cursor and Grok Build. |
| `AGENTS.md` | Working guide for agents: rules, checks and the live GUI recipe. |
| `MAP.md` | Key files, commands and verified datapoints for agents. |
| `DIARY.md` | Work log of steps and checks. |

`AGENTS.md`, `MAP.md` and `DIARY.md` are working notes for agents. They often
name files in `shots/`, the local showcase folder of models, renders and
recordings. `shots/` is not tracked in git; the two images in `docs/images/`
are the tracked README copies.

## License

SIMP is MIT licensed. See `LICENSE`.

`skills/blender-lpm-skill/` is a project-adapted copy of
[ozanzeng/blender-LPM-skill](https://github.com/ozanzeng/blender-LPM-skill),
MIT licensed by Ozan Zengin. Its `LICENSE` is in the same folder.
