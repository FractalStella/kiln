#!/usr/bin/env bash
# Builds the Windows engine from a Godot 4.7 checkout and packs dist/kiln-engine-windows-x86_64.tar.gz.
#   GODOT_SRC     Godot 4.7-stable checkout (default ../kiln-godot-windows-src, cloned when missing)
#   SCONS_ARGS    extra scons arguments, for a cross build on Linux use: use_mingw=yes (needs mingw-w64 or llvm-mingw on PATH)
# On a Windows machine run it from Git Bash with Visual Studio build tools installed.
set -euo pipefail
cd "$(dirname "$0")/.."
KILN="$(pwd)"
GODOT_SRC="${GODOT_SRC:-$KILN/../kiln-godot-windows-src}"
[ -e "$GODOT_SRC/.git" ] || git clone --depth 1 --branch 4.7-stable https://github.com/godotengine/godot "$GODOT_SRC"
cd "$GODOT_SRC"
git checkout -- core scene servers platform
rm -rf platform/windows/kiln
for patch in windows scene_tree rd object editor_guard lightmap perf; do git apply "$KILN/engine/patches/$patch.patch"; done
grep -q "^#include <stdlib.h>" thirdparty/xatlas/xatlas.cpp || sed -i "0,/^#include/s//#include <stdlib.h>\n#include/" thirdparty/xatlas/xatlas.cpp
mkdir -p platform/windows/kiln
cp "$KILN"/engine/patches/kiln/* platform/windows/kiln/
scons platform=windows target=editor module_mono_enabled=no debug_symbols=no d3d12=no ${SCONS_ARGS:-} -j${KILN_BUILD_JOBS:-12}
OUT="$KILN/dist/engine-pack-windows"
rm -rf "$OUT"; mkdir -p "$OUT"
ENGINE_EXE="$(ls bin/godot.windows.editor.x86_64*.exe | grep -v console | head -1)"
cp "$ENGINE_EXE" "$OUT/kiln-godot.exe"
for f in LICENSE.txt COPYRIGHT.txt AUTHORS.md DONORS.md; do [ -f "$f" ] && cp "$f" "$OUT/godot-$f"; done
mkdir -p "$KILN/dist"
tar -C "$OUT" -czf "$KILN/dist/kiln-engine-windows-x86_64.tar.gz" $(ls "$OUT")
rm -rf "$OUT"
ls -la "$KILN/dist/kiln-engine-windows-x86_64.tar.gz"
