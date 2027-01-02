#!/usr/bin/env bash
# Run the SIMP AppImage GUI and MCP checks in an Ubuntu 22.04 rootfs with Xvfb
# and Mesa.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

if [ "$(uname -m)" != "x86_64" ]; then
    echo "error: this check needs an x86_64 host; host is $(uname -m)" >&2
    exit 1
fi
for tool in bwrap curl tar; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "error: $tool is required" >&2
        exit 1
    fi
done

VERSION="$(awk -F'"' '/^version = / { print $2; exit }' Cargo.toml)"
EXPECTED_COMMAND_IDS="$(grep -oF '"id": "' "$ROOT/docs/ai/TOOLS.json" | wc -l)"
if [ "$EXPECTED_COMMAND_IDS" -eq 0 ]; then
    echo "error: could not read command ids from docs/ai/TOOLS.json" >&2
    exit 1
fi
SIMP_APPIMAGE="${1:-${SIMP_APPIMAGE:-$ROOT/dist/SIMP-${VERSION}-x86_64.AppImage}}"
if [ ! -x "$SIMP_APPIMAGE" ]; then
    echo "error: AppImage not found or not executable: $SIMP_APPIMAGE" >&2
    exit 1
fi
SIMP_APPIMAGE="$(cd "$(dirname "$SIMP_APPIMAGE")" && pwd)/$(basename "$SIMP_APPIMAGE")"

WORK="${SIMP_UBUNTU2204_WORK:-/tmp/simp-ubuntu2204-check}"
ROOTFS="$WORK/rootfs"
RUN="$WORK/run"
BASE_TAR="$WORK/ubuntu-base-22.04.5-base-amd64.tar.gz"
BASE_URL="https://cdimage.ubuntu.com/ubuntu-base/releases/22.04/release/ubuntu-base-22.04.5-base-amd64.tar.gz"

unset OWD APPIMAGE APPDIR

cleanup() {
    local rc=$?
    if [ "$rc" -eq 0 ] && [ "${KEEP:-0}" != "1" ]; then
        rm -rf "$WORK"
    else
        echo "Kept $WORK" >&2
    fi
}
trap cleanup EXIT

rm -rf "$WORK"
mkdir -p "$ROOTFS" "$RUN/home" "$RUN/config" "$RUN/cache" "$RUN/runtime"
chmod 700 "$RUN/runtime"

echo "Downloading Ubuntu 22.04 base rootfs..."
curl -L --fail --retry 3 -o "$BASE_TAR" "$BASE_URL"
tar -xzf "$BASE_TAR" -C "$ROOTFS"
# fontconfig-config runs chown root:staff; staff is not mapped in the user
# namespace. Pre-create the directory so the postinst skips that chown.
mkdir -p "$ROOTFS/usr/local/share/fonts"
chmod 2775 "$ROOTFS/usr/local/share/fonts"

apt_bwrap() {
    bwrap --bind "$ROOTFS" / \
        --dev /dev --proc /proc \
        --ro-bind /etc/resolv.conf /etc/resolv.conf \
        --ro-bind /etc/hosts /etc/hosts \
        --uid 0 --gid 0 --clearenv \
        --setenv HOME /root \
        --setenv PATH /usr/sbin:/usr/bin:/sbin:/bin \
        --setenv DEBIAN_FRONTEND noninteractive \
        "$@"
}

echo "Installing Xvfb, Mesa, Vulkan and desktop libraries..."
apt_bwrap apt-get -o APT::Sandbox::User=root update > "$WORK/apt-update.log" 2>&1
apt_bwrap apt-get -o APT::Sandbox::User=root install -y --no-install-recommends \
    xvfb x11-utils \
    libgl1-mesa-dri libglx-mesa0 libegl-mesa0 libgl1 libegl1 libgles2 \
    libvulkan1 mesa-vulkan-drivers \
    libx11-6 libxcursor1 libxrandr2 libxi6 libxinerama1 libx11-xcb1 \
    libxkbcommon0 libxkbcommon-x11-0 \
    libwayland-client0 libwayland-cursor0 libwayland-egl1 \
    libxcb-xkb1 libxrender1 libxfixes3 libxext6 libfontconfig1 libfreetype6 \
    fuse3 > "$WORK/apt-install.log" 2>&1

echo "Rootfs versions:"
apt_bwrap dpkg-query -W -f='  ${Package} ${Version}\n' \
    libc6 libstdc++6 xvfb libgl1-mesa-dri mesa-vulkan-drivers libvulkan1 fuse3

cat > "$RUN/run.sh" <<'SH'
#!/bin/sh
set -e
cd /work
/SIMP.AppImage --version
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
  '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_commands","arguments":{}}}' \
  | /SIMP.AppImage mcp > /work/mcp.jsonl
[ "$(wc -l < /work/mcp.jsonl)" -eq 3 ]
grep -q '"name":"simp-mcp"' /work/mcp.jsonl
grep -q 'run_commands' /work/mcp.jsonl
grep -q 'marker.set' /work/mcp.jsonl
[ "$(grep -oF '\"id\": \"' /work/mcp.jsonl | wc -l)" -eq "$EXPECTED_COMMAND_IDS" ]
grep -q 'plugin.*supported' /work/mcp.jsonl
printf '%s\n' '[{"id":"mesh.add_primitive","params":{"primitive":"cube"}}]' > cube.json
/SIMP.AppImage run cube.json --doc cube.simp
/SIMP.AppImage check cube.simp
Xvfb :98 -screen 0 1280x800x24 -nolisten tcp > /tmp/xvfb.log 2>&1 &
pid=$!
trap 'kill $pid 2>/dev/null || true' EXIT
sleep 1
/SIMP.AppImage --open /work/cube.simp --frames 5 --ui-shot /work/shot.png
SH
chmod +x "$RUN/run.sh"

echo "Running the AppImage GUI and MCP checks in the Ubuntu 22.04 rootfs..."
bwrap --bind "$ROOTFS" / \
    --dev /dev --proc /proc --tmpfs /dev/shm --ro-bind /sys /sys \
    --ro-bind "$SIMP_APPIMAGE" /SIMP.AppImage \
    --bind "$RUN" /work \
    --unshare-all --uid 0 --gid 0 --die-with-parent --clearenv \
    --setenv HOME /work/home \
    --setenv PATH /usr/bin:/bin \
    --setenv XDG_RUNTIME_DIR /work/runtime \
    --setenv XDG_CONFIG_HOME /work/config \
    --setenv XDG_CACHE_HOME /work/cache \
    --setenv DISPLAY :98 \
    --setenv WINIT_UNIX_BACKEND x11 \
    --setenv LIBGL_ALWAYS_SOFTWARE 1 \
    --setenv GALLIUM_DRIVER llvmpipe \
    --setenv VK_ICD_FILENAMES /usr/share/vulkan/icd.d/lvp_icd.x86_64.json \
    --setenv APPIMAGE_EXTRACT_AND_RUN 1 \
    --setenv EXPECTED_COMMAND_IDS "$EXPECTED_COMMAND_IDS" \
    /work/run.sh

if [ ! -s "$RUN/shot.png" ]; then
    echo "error: no screenshot was written" >&2
    exit 1
fi
mkdir -p "$ROOT/target"
cp "$RUN/shot.png" "$ROOT/target/ubuntu2204-check.png"
echo "Ubuntu 22.04 GUI and MCP check passed; screenshot: target/ubuntu2204-check.png"
