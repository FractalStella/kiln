#!/usr/bin/env bash
# Makes the engine download that Kiln fetches by itself when the engine is missing: dist/kiln-engine-linux-x86_64.tar.gz
# (kiln-godot plus Godot's licence files). Upload it to the release next to kiln-linux-x86_64.
set -euo pipefail
cd "$(dirname "$0")/.."
GODOT="${KILN_GODOT_BUILD:-$HOME/Projects/base/godot-src/bin/godot.linuxbsd.editor.x86_64}"; [ -f "$GODOT" ] || { echo "engine build not found: $GODOT"; exit 1; }
OUT=dist/engine-pack; rm -rf "$OUT"; mkdir -p "$OUT"
install -m755 "$GODOT" "$OUT/kiln-godot"; G="$(dirname "$(dirname "$GODOT")")"
for f in LICENSE.txt COPYRIGHT.txt AUTHORS.md DONORS.md; do [ -f "$G/$f" ] && install -m644 "$G/$f" "$OUT/godot-$f"; done
tar -C "$OUT" -czf dist/kiln-engine-linux-x86_64.tar.gz $(ls "$OUT")
rm -rf "$OUT"; ls -la dist/kiln-engine-linux-x86_64.tar.gz; sha256sum dist/kiln-engine-linux-x86_64.tar.gz
