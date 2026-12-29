#!/usr/bin/env bash
# Build a SIMP AppImage for x86_64 Linux.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

if [ "$(uname -m)" != "x86_64" ]; then
    echo "error: this script builds an x86_64 AppImage; host is $(uname -m)" >&2
    exit 1
fi

VERSION="$(awk -F'"' '/^version = / { print $2; exit }' Cargo.toml)"
if [ -z "$VERSION" ]; then
    echo "error: could not read the workspace version from Cargo.toml" >&2
    exit 1
fi

OUT_DIR="${OUT_DIR:-$ROOT/dist}"
OUTPUT="${OUTPUT:-$OUT_DIR/SIMP-${VERSION}-x86_64.AppImage}"
OUTPUT_DIR="$(dirname "$OUTPUT")"
APP_DIR="${SIMP_APPDIR:-$ROOT/target/appimage/SIMP.AppDir}"
TOOLS_DIR="${APPIMAGE_TOOLS_DIR:-$ROOT/target/appimage-tools}"

export PATH="$HOME/.cargo/bin:$PATH"
export APPIMAGE_EXTRACT_AND_RUN=1
# A parent AppImage (for example the Freebuff desktop app) sets OWD, APPIMAGE
# and APPDIR. appimagetool changes to OWD, so clear them before running tools.
unset OWD APPIMAGE APPDIR

fetch_tool() {
    local name="$1" url="$2" path="$3"
    if [ ! -x "$path" ]; then
        echo "Downloading $name..." >&2
        curl -L --fail --retry 3 -o "$path" "$url"
        chmod +x "$path"
    fi
}

fetch_file() {
    local name="$1" url="$2" path="$3"
    if [ ! -f "$path" ]; then
        echo "Downloading $name..." >&2
        curl -L --fail --retry 3 -o "$path" "$url"
    fi
}

cargo build --release -p simp-app --locked

mkdir -p "$TOOLS_DIR"
if [ -z "${APPIMAGETOOL:-}" ]; then
    if command -v appimagetool >/dev/null 2>&1; then
        APPIMAGETOOL="$(command -v appimagetool)"
    else
        APPIMAGETOOL="$TOOLS_DIR/appimagetool-x86_64.AppImage"
        fetch_tool "appimagetool" \
            "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage" \
            "$APPIMAGETOOL"
    fi
fi
if [ -z "${LINUXDEPLOY:-}" ]; then
    if command -v linuxdeploy >/dev/null 2>&1; then
        LINUXDEPLOY="$(command -v linuxdeploy)"
    else
        LINUXDEPLOY="$TOOLS_DIR/linuxdeploy-x86_64.AppImage"
        fetch_tool "linuxdeploy" \
            "https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage" \
            "$LINUXDEPLOY"
    fi
fi
RUNTIME="${APPIMAGE_RUNTIME:-$TOOLS_DIR/runtime-x86_64}"
fetch_file "AppImage runtime" \
    "https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64" \
    "$RUNTIME"

rm -rf "$APP_DIR"
mkdir -p \
    "$APP_DIR/usr/bin" \
    "$APP_DIR/usr/share/applications" \
    "$APP_DIR/usr/share/icons/hicolor/128x128/apps" \
    "$APP_DIR/usr/share/icons/hicolor/256x256/apps" \
    "$APP_DIR/usr/share/icons/hicolor/512x512/apps"

install -m 0755 "$ROOT/target/release/simp" "$APP_DIR/usr/bin/simp"
if command -v strip >/dev/null 2>&1; then
    strip --strip-unneeded "$APP_DIR/usr/bin/simp"
fi
install -m 0644 "$ROOT/packaging/simp.desktop" "$APP_DIR/usr/share/applications/simp.desktop"
install -m 0644 "$ROOT/packaging/simp.desktop" "$APP_DIR/simp.desktop"
# Install only the 256 px icon before linuxdeploy so it picks that icon for the
# AppDir root; add the other sizes after linuxdeploy.
install -m 0644 "$ROOT/packaging/simp-256.png" "$APP_DIR/usr/share/icons/hicolor/256x256/apps/simp.png"
install -m 0644 "$ROOT/packaging/simp-256.png" "$APP_DIR/simp.png"
ln -sf simp.png "$APP_DIR/.DirIcon"

# The app loads X11, Wayland and xkbcommon with dlopen at runtime. Keep those
# and the GPU drivers on the host: the build host's copies need a newer glibc
# than the binary itself, so bundling them would reduce compatibility.
"$LINUXDEPLOY" \
    --appdir "$APP_DIR" \
    --executable "$APP_DIR/usr/bin/simp" \
    --desktop-file "$APP_DIR/usr/share/applications/simp.desktop" \
    --icon-file "$APP_DIR/usr/share/icons/hicolor/256x256/apps/simp.png"

if [ ! -x "$APP_DIR/AppRun" ]; then
    echo "error: linuxdeploy did not create an executable AppRun" >&2
    exit 1
fi

install -m 0644 "$ROOT/packaging/simp-128.png" "$APP_DIR/usr/share/icons/hicolor/128x128/apps/simp.png"
install -m 0644 "$ROOT/packaging/simp-512.png" "$APP_DIR/usr/share/icons/hicolor/512x512/apps/simp.png"
ln -sf usr/share/icons/hicolor/256x256/apps/simp.png "$APP_DIR/simp.png"
ln -sf simp.png "$APP_DIR/.DirIcon"

mkdir -p "$OUTPUT_DIR"
rm -f "$OUTPUT"
ARCH=x86_64 "$APPIMAGETOOL" --no-appstream --runtime-file "$RUNTIME" "$APP_DIR" "$OUTPUT"
chmod +x "$OUTPUT"
(cd "$OUTPUT_DIR" && sha256sum "$(basename "$OUTPUT")" > "$(basename "$OUTPUT").sha256")
install -m 0644 "$ROOT/packaging/README.md" "$OUTPUT_DIR/README.md"
echo "Built $OUTPUT"
ls -lh "$OUTPUT" "$OUTPUT.sha256"
