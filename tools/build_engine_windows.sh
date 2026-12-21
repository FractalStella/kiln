#!/usr/bin/env bash
# Builds the Windows engine from a Godot checkout of the version in godot/patches/VERSION and packs dist/kiln-engine-windows-x86_64.tar.gz.
#   GODOT_SRC     Godot checkout of godot/patches/VERSION (default ../kiln-godot-windows-src, cloned when missing)
#   SCONS_ARGS    extra scons arguments, for a cross build on Linux use: use_mingw=yes (needs mingw-w64 or llvm-mingw on PATH)
# On a Windows machine run it from Git Bash with Visual Studio build tools installed.
set -euo pipefail
cd "$(dirname "$0")/.."
KILN="$(pwd)"
GODOT_SRC="${GODOT_SRC:-$KILN/../kiln-godot-windows-src}"
[ -e "$GODOT_SRC/.git" ] || git clone --depth 1 --branch "$(tr -d '\r\n' < godot/patches/VERSION)-stable" https://github.com/godotengine/godot "$GODOT_SRC"
GODOT_SRC="$GODOT_SRC" tools/build_engine.sh windows
cd "$GODOT_SRC"
OUT="$KILN/dist/engine-pack-windows"
rm -rf "$OUT"; mkdir -p "$OUT"
ENGINE_EXE="$(ls bin/godot.windows.editor.x86_64*.exe | grep -v console | head -1)"
cp "$ENGINE_EXE" "$OUT/kiln-godot.exe"
cp bin/kiln-patches.txt "$OUT/"
for f in LICENSE.txt COPYRIGHT.txt AUTHORS.md DONORS.md; do [ -f "$f" ] && cp "$f" "$OUT/godot-$f"; done
mkdir -p "$KILN/dist"
tar -C "$OUT" -czf "$KILN/dist/kiln-engine-windows-x86_64.tar.gz" $(ls "$OUT")
rm -rf "$OUT"
ls -la "$KILN/dist/kiln-engine-windows-x86_64.tar.gz"
