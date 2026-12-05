#!/usr/bin/env bash
# Builds the Linux engine from a Godot 4.7 checkout and packs dist/kiln-engine-linux-x86_64.tar.gz.
#   GODOT_SRC     Godot 4.7-stable checkout (default ../kiln-godot-linux-src, cloned when missing)
#   SCONS_ARGS    extra scons arguments
set -euo pipefail
cd "$(dirname "$0")/.."
KILN="$(pwd)"
GODOT_SRC="${GODOT_SRC:-$KILN/../kiln-godot-linux-src}"
[ -e "$GODOT_SRC/.git" ] || git clone --depth 1 --branch 4.7-stable https://github.com/godotengine/godot "$GODOT_SRC"
cd "$GODOT_SRC"
git checkout -- core scene servers platform
rm -rf platform/linuxbsd/kiln
for patch in linuxbsd scene_tree rd object editor_guard lightmap perf; do git apply "$KILN/engine/patches/$patch.patch"; done
mkdir -p platform/linuxbsd/kiln
cp "$KILN"/engine/patches/kiln/* platform/linuxbsd/kiln/
scons platform=linuxbsd target=editor x11=no wayland=no module_mono_enabled=no debug_symbols=no ${SCONS_ARGS:-} -j${KILN_BUILD_JOBS:-12}
OUT="$KILN/dist/engine-pack-linux"
rm -rf "$OUT"; mkdir -p "$OUT"
install -m755 bin/godot.linuxbsd.editor.x86_64 "$OUT/kiln-godot"
for f in LICENSE.txt COPYRIGHT.txt AUTHORS.md DONORS.md; do [ -f "$f" ] && install -m644 "$f" "$OUT/godot-$f"; done
mkdir -p "$KILN/dist"
tar -C "$OUT" -czf "$KILN/dist/kiln-engine-linux-x86_64.tar.gz" $(ls "$OUT")
rm -rf "$OUT"
ls -la "$KILN/dist/kiln-engine-linux-x86_64.tar.gz"
