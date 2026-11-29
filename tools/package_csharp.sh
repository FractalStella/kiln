#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
SRC="${KILN_CSHARP_SRC:-$HOME/Projects/base/godot-mono-src}"
NUPKGS="${KILN_CSHARP_NUPKGS:-$HOME/.local/share/kiln-native/csharp/nupkgs}"
[ -f "$SRC/bin/godot.linuxbsd.editor.x86_64.mono" ] || { echo "C# engine build not found in $SRC/bin"; exit 1; }
OUT=dist/csharp-pack; rm -rf "$OUT"; mkdir -p "$OUT/engine" "$OUT/nupkgs"
install -m755 "$SRC/bin/godot.linuxbsd.editor.x86_64.mono" "$OUT/engine/kiln-godot-mono"
cp -r "$SRC/bin/GodotSharp" "$OUT/engine/"
for f in LICENSE.txt COPYRIGHT.txt AUTHORS.md DONORS.md; do install -m644 "$SRC/$f" "$OUT/engine/godot-$f"; done
cp "$NUPKGS"/*.nupkg "$OUT/nupkgs/"
T="$SRC/bin/godot.linuxbsd.template_release.x86_64.mono"
if [ -f "$T" ]; then mkdir -p "$OUT/templates"; install -m755 "$T" "$OUT/templates/linux_release.x86_64"; strip "$OUT/templates/linux_release.x86_64"; fi
tar -C "$OUT" -czf dist/kiln-csharp-linux-x86_64.tar.gz $(ls "$OUT")
rm -rf "$OUT"; ls -la dist/kiln-csharp-linux-x86_64.tar.gz; sha256sum dist/kiln-csharp-linux-x86_64.tar.gz
