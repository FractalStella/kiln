#!/usr/bin/env bash
# Puts Kiln's game-side code (godot/patches/module: KilnQuality, KilnInk...) into a Godot checkout as modules/kiln, with
# the library it needs. A module, so the engine and the export templates of every platform have it.
#   tools/engine_module.sh <godot checkout>       (tools/build_engine.sh and tools/build_templates.sh run it)
set -euo pipefail
KILN="$(cd "$(dirname "$0")/.." && pwd)"
SRC="${1:?usage: tools/engine_module.sh <godot checkout>}"
rm -rf "$SRC/modules/kiln"
cp -r "$KILN/godot/patches/module" "$SRC/modules/kiln"
"$KILN/tools/fetch_inkcpp.sh" "$SRC/modules/kiln/ink"
# Godot builds this list into the engine: a game shows it with Engine.get_copyright_info().
grep -q "Files: modules/kiln/" "$SRC/COPYRIGHT.txt" || cat "$SRC/modules/kiln/ink/COPYRIGHT.txt" >> "$SRC/COPYRIGHT.txt"
