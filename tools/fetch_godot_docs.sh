#!/usr/bin/env bash
# Fetches only what the build script (build/) needs from Godot (the version in godot/patches/VERSION; class reference XML, editor icon SVGs and AUTHORS.md, a few MB) into target/godot-docs.
# Not needed when ../godot-src is a checkout of that version or KILN_GODOT_SRC points to one.
set -euo pipefail
# Git Bash on Windows rewrites arguments starting with / into Windows paths, which empties the sparse checkout.
export MSYS_NO_PATHCONV=1
cd "$(dirname "$0")/.."
DEST="${1:-target/godot-docs}"
TAG="$(tr -d '\r\n' < godot/patches/VERSION)-stable"
[ -f "$DEST/doc/classes/Object.xml" ] && [ -d "$DEST/editor/icons" ] && [ -f "$DEST/AUTHORS.md" ] && [ "$(cat "$DEST/.kiln-tag" 2>/dev/null)" = "$TAG" ] && { echo "already there: $DEST"; exit 0; }
rm -rf "$DEST"; mkdir -p "$DEST"; cd "$DEST"
git init -q
git remote add origin https://github.com/godotengine/godot
git sparse-checkout set --no-cone '/doc/classes/' '/modules/*/doc_classes/' '/platform/*/doc_classes/' '/version.py' '/AUTHORS.md' '/editor/icons/' '/modules/*/icons/'
git fetch -q --depth 1 --filter=blob:none origin tag "$TAG"
git checkout -q FETCH_HEAD
echo "$TAG" > .kiln-tag
[ -f doc/classes/Object.xml ] || { echo "Godot docs: nothing checked out in $DEST" >&2; exit 1; }
echo "Godot docs in $DEST: $(ls doc/classes | wc -l) classes"
