#!/bin/sh
# One-time setup of a new machine or cloud session before tools/check.sh: the system
# libraries CI installs, Godot's docs (godot/patches/VERSION) for the build script, and a note about the engine.
cd "$(dirname "$0")/.." || exit 1
libs="libasound2-dev libudev-dev libxkbcommon-dev libwayland-dev libx11-dev mesa-vulkan-drivers pkg-config"
if command -v apt-get >/dev/null 2>&1; then
  sudo_cmd=""
  [ "$(id -u)" -ne 0 ] && sudo_cmd="sudo"
  missing=""
  for lib in $libs; do dpkg -s "$lib" >/dev/null 2>&1 || missing="$missing $lib"; done
  if [ -n "$missing" ]; then
    echo "installing:$missing"
    $sudo_cmd apt-get update -qq && $sudo_cmd apt-get install -y -qq $missing >/dev/null || { echo "could not install:$missing" >&2; exit 1; }
  fi
else
  echo "no apt-get: install these yourself (names from Debian/Ubuntu): $libs"
fi
if [ -n "$KILN_GODOT_SRC" ] || [ -f ../godot-src/doc/classes/Object.xml ]; then
  echo "Godot docs: using ${KILN_GODOT_SRC:-../godot-src}"
else
  tools/fetch_godot_docs.sh || exit 1
fi
engine="${KILN_GODOT:-../godot-src/bin/godot.linuxbsd.editor.x86_64}"
[ -x "$engine" ] || echo "no engine at $engine: tools/kitcheck.sh and tools/gdcheck.sh cannot run (build it, or set KILN_GODOT)"
echo "set up. The first tools/check.sh builds every dependency (tens of minutes); later ones are incremental."
echo "Low memory (under ~8 GB): run it as KILN_JOBS=1 tools/check.sh."
