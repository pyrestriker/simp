#!/usr/bin/env bash
# Sync the portable plugin's skill and AI docs with their SIMP sources.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PLUGIN="$ROOT/plugins/simp"
SKILL_SRC="$ROOT/skills/simp/SKILL.md"
SKILL_DST="$PLUGIN/skills/simp/SKILL.md"
DOCS_SRC="$ROOT/docs/ai"
REFS_DST="$PLUGIN/skills/simp/references"

case "${1:-}" in
    --check)
        status=0
        if ! cmp -s "$SKILL_SRC" "$SKILL_DST"; then
            echo "plugin skill differs from skills/simp/SKILL.md" >&2
            status=1
        fi
        if ! diff -ru "$DOCS_SRC" "$REFS_DST" >&2; then
            echo "plugin references differ from docs/ai" >&2
            status=1
        fi
        if [ "$status" -eq 0 ]; then
            echo "plugin skill and references are in sync"
        fi
        exit "$status"
        ;;
    "")
        install -Dm0644 "$SKILL_SRC" "$SKILL_DST"
        rm -rf "$REFS_DST"
        mkdir -p "$(dirname "$REFS_DST")"
        cp -R "$DOCS_SRC" "$REFS_DST"
        echo "synced plugin skill and references"
        ;;
    *)
        echo "usage: $0 [--check]" >&2
        exit 2
        ;;
esac
