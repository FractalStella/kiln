#!/usr/bin/env bash
# Fetches only Godot 4.7's class reference XML (a few MB) into target/godot-docs, where build.rs looks for it.
# Not needed when ../godot-src is a Godot 4.7 checkout or KILN_GODOT_SRC points to one.
set -euo pipefail
cd "$(dirname "$0")/.."
DEST="${1:-target/godot-docs}"
[ -f "$DEST/doc/classes/Object.xml" ] && { echo "already there: $DEST"; exit 0; }
rm -rf "$DEST"; mkdir -p "$DEST"; cd "$DEST"
git init -q
git remote add origin https://github.com/godotengine/godot
git sparse-checkout set --no-cone '/doc/classes/' '/modules/*/doc_classes/' '/platform/*/doc_classes/' '/version.py'
git fetch -q --depth 1 --filter=blob:none origin tag 4.7-stable
git checkout -q FETCH_HEAD
echo "Godot docs in $DEST: $(ls doc/classes | wc -l) classes"
