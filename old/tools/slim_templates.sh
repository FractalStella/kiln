#!/usr/bin/env bash
# Builds a slim release template: tools/slim_templates.sh [2d|small] [linux|windows]. tools/build_templates.sh runs it for 2d.
set -euo pipefail
cd "$(dirname "$0")/.."
SRC="${KILN_ENGINE_SRC:-$PWD/../godot-src}"
SCONS="${KILN_SCONS:-$PWD/../godot-venv/bin/scons}"
KIND="${1:-2d}"
PLATFORM="${2:-linux}"
case "$KIND" in
  2d) EXTRA="disable_3d=yes module_openxr_enabled=no module_mobile_vr_enabled=no module_webxr_enabled=no module_gridmap_enabled=no module_csg_enabled=no" ;;
  small) EXTRA="module_openxr_enabled=no module_mobile_vr_enabled=no module_webxr_enabled=no module_camera_enabled=no module_webrtc_enabled=no" ;;
  *) echo "usage: $0 [2d|small] [linux|windows]"; exit 2 ;;
esac
OUT="${KILN_SLIM_OUT:-$PWD/dist/templates/slim}"
mkdir -p "$OUT"
cd "$SRC"
COMMON="target=template_release debug_symbols=no module_mono_enabled=no optimize=size extra_suffix=kiln_$KIND"
case "$PLATFORM" in
  linux)
    # shellcheck disable=SC2086
    "$SCONS" platform=linuxbsd $COMMON $EXTRA ${KILN_TEMPLATES_ARGS:-} -j"${KILN_BUILD_JOBS:-$(nproc)}"
    MADE="$(ls -t bin/godot.linuxbsd.template_release.x86_64*kiln_"$KIND" | head -1)"
    TO="$OUT/linux_release_$KIND.x86_64"
    cp "$MADE" "$TO"
    strip "$TO" ;;
  windows)
    # shellcheck disable=SC2086
    "$SCONS" platform=windows use_mingw=yes d3d12=no ${KILN_WINDOWS_ARGS:-} $COMMON $EXTRA -j"${KILN_BUILD_JOBS:-$(nproc)}"
    MADE="$(ls -t bin/godot.windows.template_release.x86_64*kiln_"$KIND"*.exe | grep -v console | head -1)"
    TO="$OUT/windows_release_${KIND}_x86_64.exe"
    cp "$MADE" "$TO" ;;
  *) echo "usage: $0 [2d|small] [linux|windows]"; exit 2 ;;
esac
ls -l "$TO" | awk '{printf "%s  %.1f MB\n", $9, $5 / 1048576}'
