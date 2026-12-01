#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
SRC="${KILN_ENGINE_SRC:-$PWD/../godot-src}"
SCONS="${KILN_SCONS:-$PWD/../godot-venv/bin/scons}"
KIND="${1:-2d}"
case "$KIND" in
  2d) EXTRA="disable_3d=yes module_openxr_enabled=no module_mobile_vr_enabled=no module_webxr_enabled=no module_gridmap_enabled=no module_csg_enabled=no" ;;
  small) EXTRA="module_openxr_enabled=no module_mobile_vr_enabled=no module_webxr_enabled=no module_camera_enabled=no module_webrtc_enabled=no" ;;
  *) echo "usage: $0 [2d|small]"; exit 2 ;;
esac
OUT="${KILN_SLIM_OUT:-$PWD/dist/templates/slim}"
mkdir -p "$OUT"
cd "$SRC"
"$SCONS" platform=linuxbsd target=template_release debug_symbols=no module_mono_enabled=no optimize=size extra_suffix="kiln_$KIND" $EXTRA -j"${KILN_BUILD_JOBS:-$(nproc)}"
MADE="$(ls -t bin/godot.linuxbsd.template_release.x86_64.kiln_"$KIND" | head -1)"
cp "$MADE" "$OUT/linux_release_$KIND.x86_64"
strip "$OUT/linux_release_$KIND.x86_64"
ls -l "$OUT/linux_release_$KIND.x86_64" | awk '{printf "%s  %.1f MB\n", $9, $5 / 1048576}'
