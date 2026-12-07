#!/usr/bin/env bash
# Builds export templates from the patched engine source so games export without the 1 GB download.
#   tools/build_templates.sh            Linux release + debug (and Windows when KILN_TEMPLATES_WINDOWS=1, needs mingw)
# Output: dist/templates/<version>/ with version.txt, then tools/install.sh and tools/package.sh ship it as engine/templates.
set -euo pipefail
cd "$(dirname "$0")/.."
KILN="$PWD"
SRC="${KILN_ENGINE_SRC:-$KILN/../godot-src}"
SCONS="${KILN_SCONS:-$KILN/../godot-venv/bin/scons}"
JOBS="${KILN_BUILD_JOBS:-$(nproc)}"
cd "$SRC"
VERSION="$(python3 -c "import version as v; print(f'{v.major}.{v.minor}' + (f'.{v.patch}' if v.patch else '') + f'.{v.status}')")"
OUT="$KILN/dist/templates/$VERSION"
rm -rf "$OUT"; mkdir -p "$OUT"
for target in template_release template_debug; do
  nice -n 19 "$SCONS" platform=linuxbsd target=$target debug_symbols=no module_mono_enabled=no -j"$JOBS"
  kind="${target#template_}"
  cp "$(ls -t bin/godot.linuxbsd.$target.x86_64 | head -1)" "$OUT/linux_$kind.x86_64"
  strip "$OUT/linux_$kind.x86_64"
  if [ "${KILN_TEMPLATES_WINDOWS:-0}" = 1 ]; then
    nice -n 19 "$SCONS" platform=windows use_mingw=yes target=$target debug_symbols=no module_mono_enabled=no d3d12=no -j"$JOBS"
    cp "$(ls -t bin/godot.windows.$target.x86_64*.exe | grep -v console | head -1)" "$OUT/windows_${kind}_x86_64.exe"
  fi
done
echo "$VERSION" > "$OUT/version.txt"
du -sh "$OUT"
if [ "${KILN_TEMPLATES_SLIM:-1}" = 1 ]; then
  KILN_SLIM_OUT="$KILN/dist/templates/slim" "$KILN/tools/slim_templates.sh" 2d
fi
