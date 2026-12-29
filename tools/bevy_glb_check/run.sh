#!/bin/sh
# Run the headless Bevy 0.20 painted GLB check.
# The crate is outside the root workspace; its build cache lives in
# target/bevy-glb-check (ignored by the root /target rule).
set -eu
dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repo=$(CDPATH= cd -- "$dir/../.." && pwd)
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$repo/target/bevy-glb-check}"
exec cargo run --manifest-path "$dir/Cargo.toml" -- "$@"
