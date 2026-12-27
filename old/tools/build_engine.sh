#!/usr/bin/env bash
# Applies Kiln's engine patches to a Godot checkout (the version in godot/patches/VERSION) and builds the engine there (incremental: only what changed).
#   GODOT_SRC=../godot-src tools/build_engine.sh linuxbsd   (or windows)
#   GODOT_SRC     the Godot checkout to build in, at the version in godot/patches/VERSION (required). Its core, scene, servers, platform and modules/gdscript folders are reset first.
#   SCONS_ARGS    extra scons arguments (a Windows cross build on Linux: use_mingw=yes)
#   tools/build_engine.sh patches   only applies the patches, for a checkout that builds nothing but export templates
#   KILN_MONO     yes builds the C# (.NET) engine instead (tools/build_csharp.sh)
# Writes bin/kiln-patches.txt next to the engine: the id of godot/patches it was built from. Kiln compares it with its own
# and says when the engine is out of date.
# The engine binary is stripped: for a readable crash trace, relink with SConstruct's "-s" line removed and run it under gdb.
set -euo pipefail
cd "$(dirname "$0")/.."
KILN="$(pwd)"
PLATFORM="${1:-}"
case "$PLATFORM" in
    linuxbsd) PATCH=linuxbsd; ARGS="x11=no wayland=no" ;;
    windows) PATCH=windows; ARGS="d3d12=no" ;;
    patches) PATCH="" ;; # the platform patches only change the editor build
    *) echo "usage: GODOT_SRC=<godot checkout> tools/build_engine.sh linuxbsd|windows|patches"; exit 2 ;;
esac
: "${GODOT_SRC:?set GODOT_SRC to a Godot checkout of the version in godot/patches/VERSION}"
# An old clone left from the previous Godot version would build, then fail in Kiln: stop here instead.
WANT="$(tr -d '\r\n' < godot/patches/VERSION)"
HAVE="$(tr -d '\r' < "$GODOT_SRC/version.py" | sed -nE 's/^(major|minor|patch) = ([0-9]+)$/\2/p' | paste -sd.)"
[ "$HAVE" = "$WANT" ] || [ "$HAVE" = "$WANT.0" ] || { echo "GODOT_SRC is Godot $HAVE, Kiln needs $WANT (godot/patches/VERSION): delete it or check out $WANT-stable"; exit 1; }
STAMP="$(tools/patches_id.sh)"
# Kiln's logo in place of Godot's default pictures (splash, window icon, Windows .ico, Android icons), at their own sizes.
(cd "$KILN" && cargo run --release --quiet -- --brand-godot "$GODOT_SRC")
cd "$GODOT_SRC"
git checkout -- core scene servers platform main/main.cpp editor/file_system modules/gdscript
for patch in $PATCH scene_tree rd object editor_guard lightmap perf project ember reload evaluate; do git apply "$KILN/godot/patches/$patch.patch"; done
if [ "$PLATFORM" != linuxbsd ]; then
    grep -q "^#include <stdlib.h>" thirdparty/xatlas/xatlas.cpp || sed -i "0,/^#include/s//#include <stdlib.h>\n#include/" thirdparty/xatlas/xatlas.cpp
fi
if [ "$PLATFORM" = patches ]; then
    "$KILN/tools/engine_module.sh" .
    exit 0
fi
rm -rf "platform/$PLATFORM/kiln"
mkdir -p "platform/$PLATFORM/kiln"
cp "$KILN"/godot/patches/kiln/* "platform/$PLATFORM/kiln/"
# Game-side code (KilnQuality...) is a module, so export templates for every platform have it too.
"$KILN/tools/engine_module.sh" .
scons platform="$PLATFORM" target=editor module_mono_enabled="${KILN_MONO:-no}" debug_symbols=no $ARGS ${SCONS_ARGS:-} -j${KILN_BUILD_JOBS:-12}
printf '%s\n' "$STAMP" > bin/kiln-patches.txt
echo "engine built from godot/patches $STAMP"
