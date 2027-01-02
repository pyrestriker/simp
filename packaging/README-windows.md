# SIMP Windows EXE

SIMP 0.1.1 builds as one self-contained portable x86_64 Windows EXE. It links
the static MSVC CRT, so it needs no Visual C++ Redistributable DLLs. The build
cross-compiles from x86_64 Linux with `cargo-xwin` and the Rust MSVC target;
the result was tested under Wine, not yet on physical Windows hardware.

## Build

From the repository root on x86_64 Linux:

```sh
./packaging/build-windows.sh
```

The script writes `dist/SIMP-0.1.1-windows-x86_64.exe`, its `.sha256` checksum
and a copy of this note (`dist/README-windows.md`). It needs:

- Rust with rustup; the script adds the `x86_64-pc-windows-msvc` target when it
  is missing.
- `cargo-xwin`; the script installs it with `cargo install cargo-xwin --locked`
  when it is missing.
- LLVM Clang tools `clang-cl` (or `clang`, which the script wraps as
  `clang-cl`), `lld-link`, `llvm-lib` and `llvm-rc` on `PATH`. On Debian or
  Ubuntu install them with `sudo apt install clang lld llvm`; the script also
  adds `/usr/lib/llvm-*/bin` when present.

`cargo-xwin` downloads the Microsoft CRT and Windows SDK files into
`~/.cache/cargo-xwin` on the first build. The build runs
`cargo xwin build --release -p simp-app --locked --target x86_64-pc-windows-msvc`
with `-C target-feature=+crt-static`. `llvm-readobj --coff-imports` on the
built EXE shows only Windows system DLLs (no `MSVCP140.dll` or
`VCRUNTIME140.dll`).

## Run

The EXE is a console program: it prints CLI output and opens the editor window
when started without a subcommand. Put it in any folder. The examples below
are for PowerShell; in Command Prompt, surround JSON with double quotes and
escape the inner quotes with backslashes:

```powershell
.\SIMP-0.1.1-windows-x86_64.exe --version
.\SIMP-0.1.1-windows-x86_64.exe --open model.simp
.\SIMP-0.1.1-windows-x86_64.exe cmd mesh.add_primitive '{"primitive":"cube"}'
.\SIMP-0.1.1-windows-x86_64.exe shot model.simp --out shot.png
```

```bat
SIMP-0.1.1-windows-x86_64.exe cmd mesh.add_primitive "{\"primitive\":\"cube\"}"
```

Settings are saved in `%APPDATA%\simp\settings.json` (fallback
`%USERPROFILE%\AppData\Roaming\simp\settings.json`). The file picker starts in
the working folder; its Home button opens `%USERPROFILE%`. Saving over an
existing file works. The EXE has no installer, icon or file association yet.

Verify the checksum with
`certutil -hashfile SIMP-0.1.1-windows-x86_64.exe SHA256` or, on Linux,
`cd dist && sha256sum -c SIMP-0.1.1-windows-x86_64.exe.sha256`.

## Wine

Tested on 2027-01-02 under the Lutris Wine-GE 8-26 runner
(`wine-8.0-3001-g39021e609a2 (Staging)`) with a private `WINEPREFIX` and
`WINEDLLOVERRIDES=mscoree,mshtml=`, on Linux with Xvfb `:97` at 1280x800 and
Mesa lavapipe. Wine's Vulkan driver needs an X display (Xvfb is enough),
including for headless `shot`. The final build was verified without setting
`WGPU_BACKEND`: the EXE detects Wine (`wine_get_version` in `ntdll.dll`) and
selects Vulkan for the window. Setting `WGPU_BACKEND=vulkan` also works:

```sh
Xvfb :97 -screen 0 1280x800x24 +extension GLX +render -noreset -nolisten tcp &
export WINEPREFIX=/tmp/simp-wine-probe WINEDEBUG=-all
export DISPLAY=:97
export VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json
export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
WINE="$HOME/.local/share/lutris/runners/wine/wine-ge-8-26-x86_64/bin/wine64"
"$WINE" SIMP-0.1.1-windows-x86_64.exe --version
"$WINE" SIMP-0.1.1-windows-x86_64.exe shot model.simp --view iso --out shot.png
"$WINE" SIMP-0.1.1-windows-x86_64.exe --open model.simp --frames 8 --ui-shot ui.png
```

Passed under Wine for 0.1.1: `--version` (`simp 0.1.1`), `--help`, `cmd
--json`, `run --doc` create, `check` on a cube and the painted Vector
`blurbie-vein.simp`, headless `shot` for iso and front views (1280x800 PNGs),
`echo ... | simp.exe mcp` initialize and `tools/list`, and the GUI (`--open
model.simp --frames 8 --shot --ui-shot` rendered 12 frames at 29 fps with
`wgpu Vulkan`; it wrote a 1180x682 viewport shot and a 1280x800 UI shot). The
earlier 0.1.0 build also passed `--help`, PowerShell and Command Prompt
quoting, `run --doc` overwrite, APNG overwrite, PNG frame folders (new and
pre-existing empty), Vector UVs export into a pre-existing empty folder, and
the GUI for `tree.simp`.

## CLI and MCP

The subcommands match the Linux build: `cmd`, `run`, `docs`, `check`, `mcp`
and `shot`. The stdio MCP server works the same way.

In PowerShell:

```powershell
'{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' | .\SIMP-0.1.1-windows-x86_64.exe mcp
```

In Command Prompt:

```bat
echo {"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}| SIMP-0.1.1-windows-x86_64.exe mcp
```

The agent plugin in `plugins/simp/` expects a bare `simp` command on `PATH`;
rename or copy the EXE to `simp.exe` in a folder on `PATH` to use it.
