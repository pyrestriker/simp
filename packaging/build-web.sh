#!/usr/bin/env bash
# Build the SIMP browser demo into dist/web.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

export PATH="$HOME/.cargo/bin:$PATH"

OUT_DIR="${OUT_DIR:-$ROOT/dist/web}"
case "$OUT_DIR" in
    /*) ;;
    *) OUT_DIR="$ROOT/$OUT_DIR" ;;
esac
OUT_DIR="${OUT_DIR%/}"
TOOLS_DIR="${WEB_TOOLS_DIR:-$ROOT/target/web-tools}"
BINDGEN_VERSION="$(awk '/^name = "wasm-bindgen"$/ { found = 1 } found && /^version = / { gsub(/"/, "", $3); print $3; exit }' Cargo.lock)"
if [ -z "$BINDGEN_VERSION" ]; then
    echo "error: could not read the wasm-bindgen version from Cargo.lock" >&2
    exit 1
fi

if ! rustup target list --installed | grep -q '^wasm32-unknown-unknown$'; then
    rustup target add wasm32-unknown-unknown
fi

WASM_BINDGEN="${WASM_BINDGEN:-}"
if [ -z "$WASM_BINDGEN" ]; then
    LOCAL="$TOOLS_DIR/bin/wasm-bindgen"
    if [ -x "$LOCAL" ] && [ "$("$LOCAL" --version | awk '{ print $2 }')" = "$BINDGEN_VERSION" ]; then
        WASM_BINDGEN="$LOCAL"
    elif command -v wasm-bindgen >/dev/null 2>&1 &&
        [ "$(wasm-bindgen --version | awk '{ print $2 }')" = "$BINDGEN_VERSION" ]; then
        WASM_BINDGEN="$(command -v wasm-bindgen)"
    else
        echo "Installing wasm-bindgen-cli $BINDGEN_VERSION into $TOOLS_DIR..." >&2
        cargo install wasm-bindgen-cli --version "$BINDGEN_VERSION" --locked --root "$TOOLS_DIR"
        WASM_BINDGEN="$LOCAL"
    fi
fi

cargo build --release -p simp-app --target wasm32-unknown-unknown --locked

rm -rf "$OUT_DIR"
mkdir -p "$OUT_DIR/pkg"
"$WASM_BINDGEN" --target web --no-typescript \
    --out-dir "$OUT_DIR/pkg" --out-name simp_app \
    "$ROOT/target/wasm32-unknown-unknown/release/simp.wasm"
install -m 0644 web/index.html web/style.css web/index.js web/_headers web/favicon.ico "$OUT_DIR/"
install -m 0644 packaging/README-web.md "$OUT_DIR/README.md"
if [ "$OUT_DIR" = "$ROOT/dist/web" ]; then
    python3 "$ROOT/packaging/check-web-deploy.py"
fi
echo "Built browser demo in $OUT_DIR"
ls -lh "$OUT_DIR" "$OUT_DIR/pkg"
