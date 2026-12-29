#!/bin/sh
# Run the headless Bevy 0.20 imposter card WESL check.
# The crate is outside the root workspace; its build cache lives in
# target/bevy-impostor-check (ignored by the root /target rule). Set
# CARGO_TARGET_DIR to reuse another Bevy 0.20 target cache.
set -eu
dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repo=$(CDPATH= cd -- "$dir/../.." && pwd)
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$repo/target/bevy-impostor-check}"
exec cargo run --manifest-path "$dir/Cargo.toml" -- "$@"
