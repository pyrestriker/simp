# SIMP AppImage

Build from the repository root:

```sh
./packaging/build-appimage.sh
```

The script writes `dist/SIMP-0.1.1-x86_64.AppImage`, its `.sha256` checksum and
a copy of this note. It downloads appimagetool, linuxdeploy and the AppImage
runtime into `target/appimage-tools` on the first run.

## Run

```sh
chmod +x dist/SIMP-0.1.1-x86_64.AppImage
./dist/SIMP-0.1.1-x86_64.AppImage
```

If FUSE is not available, run:

```sh
APPIMAGE_EXTRACT_AND_RUN=1 ./dist/SIMP-0.1.1-x86_64.AppImage
```

Verify the download:

```sh
cd dist && sha256sum -c SIMP-0.1.1-x86_64.AppImage.sha256
```

The AppImage is for x86_64 Linux desktops. It needs GLIBC 2.35 or newer
(Debian 12+, Ubuntu 22.04+), a C++ runtime with GLIBCXX_3.4.30, X11 or Wayland
desktop libraries, and Vulkan or OpenGL drivers. GPU drivers and the desktop
X11/Wayland/xkbcommon libraries stay on the host.

Tested on Ubuntu 22.04 (glibc 2.35) with Xvfb and Mesa lavapipe; run
`./packaging/check-ubuntu2204.sh` to repeat that check. Direct FUSE launch
needs a FUSE-capable host (Ubuntu 22.04 desktop includes FUSE 3
`fusermount3`). The Ubuntu 22.04 check uses `APPIMAGE_EXTRACT_AND_RUN=1`
because the `bwrap` sandbox blocks FUSE mounts; direct FUSE launch on Ubuntu
22.04 outside a sandbox was not tested.

## CLI examples

```sh
./dist/SIMP-0.1.1-x86_64.AppImage --version
./dist/SIMP-0.1.1-x86_64.AppImage cmd mesh.add_primitive '{"primitive":"cube"}'
./dist/SIMP-0.1.1-x86_64.AppImage check model.simp
./dist/SIMP-0.1.1-x86_64.AppImage --open model.simp
```

## MCP

The AppImage contains the stdio MCP server. Run `mcp` (the same server as
`simp mcp`) with JSON-RPC lines on standard input; standard output carries only
JSON-RPC replies:

```sh
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
  | ./dist/SIMP-0.1.1-x86_64.AppImage mcp
```

Link the AppImage as `simp` on `PATH` to use it with the plugin in
`plugins/simp/`. On a host without FUSE, set `APPIMAGE_EXTRACT_AND_RUN=1` in
the environment or in the plugin's `mcp.json`/`.mcp.json` server `env`.
