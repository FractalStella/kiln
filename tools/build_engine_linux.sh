#!/usr/bin/env bash
# Builds the Linux engine from a Godot checkout of the version in godot/patches/VERSION and packs dist/kiln-engine-linux-x86_64.tar.gz.
#   GODOT_SRC     Godot checkout of godot/patches/VERSION (default ../kiln-godot-linux-src, cloned when missing)
#   SCONS_ARGS    extra scons arguments
set -euo pipefail
cd "$(dirname "$0")/.."
KILN="$(pwd)"
GODOT_SRC="${GODOT_SRC:-$KILN/../kiln-godot-linux-src}"
[ -e "$GODOT_SRC/.git" ] || git clone --depth 1 --branch "$(tr -d '\r\n' < godot/patches/VERSION)-stable" https://github.com/godotengine/godot "$GODOT_SRC"
GODOT_SRC="$GODOT_SRC" tools/build_engine.sh linuxbsd
cd "$GODOT_SRC"
OUT="$KILN/dist/engine-pack-linux"
rm -rf "$OUT"; mkdir -p "$OUT"
# A clang build (SCONS_ARGS use_llvm=yes, as CI does) gets a .llvm suffix.
ENGINE_BIN=bin/godot.linuxbsd.editor.x86_64
[[ " ${SCONS_ARGS:-} " == *" use_llvm=yes "* ]] && ENGINE_BIN+=.llvm
install -m755 "$ENGINE_BIN" "$OUT/kiln-godot"
cp bin/kiln-patches.txt "$OUT/"
for f in LICENSE.txt COPYRIGHT.txt AUTHORS.md DONORS.md; do [ -f "$f" ] && install -m644 "$f" "$OUT/godot-$f"; done
mkdir -p "$KILN/dist"
tar -C "$OUT" -czf "$KILN/dist/kiln-engine-linux-x86_64.tar.gz" $(ls "$OUT")
rm -rf "$OUT"
ls -la "$KILN/dist/kiln-engine-linux-x86_64.tar.gz"
