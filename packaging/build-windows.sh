#!/usr/bin/env bash
# Cross-build the SIMP Windows x86_64 EXE from x86_64 Linux with cargo-xwin.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

if [ "$(uname -s)" != "Linux" ] || [ "$(uname -m)" != "x86_64" ]; then
    echo "error: this script cross-builds the Windows x86_64 EXE on x86_64 Linux; host is $(uname -s) $(uname -m)" >&2
    exit 1
fi

export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
shopt -s nullglob
llvm_bins=(/usr/lib/llvm-*/bin)
if ((${#llvm_bins[@]})); then
    while IFS= read -r dir; do
        export PATH="$PATH:$dir"
    done < <(printf '%s\n' "${llvm_bins[@]}" | sort -V -r)
fi

VERSION="$(awk -F'"' '/^version = / { print $2; exit }' Cargo.toml)"
if [ -z "$VERSION" ]; then
    echo "error: could not read the workspace version from Cargo.toml" >&2
    exit 1
fi
TARGET="x86_64-pc-windows-msvc"
OUT_DIR="${OUT_DIR:-$ROOT/dist}"
OUTPUT="${OUTPUT:-$OUT_DIR/SIMP-${VERSION}-windows-x86_64.exe}"
OUTPUT_DIR="$(dirname "$OUTPUT")"

# cargo-xwin needs clang-cl, lld-link, llvm-lib and llvm-rc. Check the tools
# before installing the Rust target and cargo-xwin.
if ! command -v clang-cl >/dev/null 2>&1; then
    if command -v clang >/dev/null 2>&1; then
        WRAP_DIR="$ROOT/target/windows-tools/bin"
        mkdir -p "$WRAP_DIR"
        printf '#!/bin/sh\nexec clang --driver-mode=cl "$@"\n' > "$WRAP_DIR/clang-cl"
        chmod +x "$WRAP_DIR/clang-cl"
        export PATH="$WRAP_DIR:$PATH"
    else
        echo "error: cargo-xwin needs clang-cl or clang on PATH (install LLVM/Clang)" >&2
        exit 1
    fi
fi
for tool in lld-link llvm-lib llvm-rc; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "error: cargo-xwin needs $tool on PATH (install LLVM/Clang tools)" >&2
        exit 1
    fi
done

if ! rustup target list --installed | grep -qx "$TARGET"; then
    rustup target add "$TARGET"
fi
if ! command -v cargo-xwin >/dev/null 2>&1; then
    echo "Installing cargo-xwin..." >&2
    cargo install cargo-xwin --locked
fi

# Link the static MSVC CRT so the EXE needs no VC++ Redistributable DLLs.
export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C target-feature=+crt-static"
cargo xwin build --release -p simp-app --locked --target "$TARGET"

mkdir -p "$OUTPUT_DIR"
install -m 0755 "target/$TARGET/release/simp.exe" "$OUTPUT"
(cd "$OUTPUT_DIR" && sha256sum "$(basename "$OUTPUT")" > "$(basename "$OUTPUT").sha256")
install -m 0644 "$ROOT/packaging/README-windows.md" "$OUTPUT_DIR/README-windows.md"
echo "Built $OUTPUT"
ls -lh "$OUTPUT" "$OUTPUT.sha256"
