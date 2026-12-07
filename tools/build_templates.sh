#!/usr/bin/env bash
# Builds Kiln's export templates (the per-platform game player Forge packs with an exported game) from the patched engine,
# so exported games run on the same engine as in Forge. tools/release.sh runs it and uploads the result to kiln-releases.
#   tools/build_templates.sh                     every platform: Linux, Windows, web, Android, plus the slim 2D Linux and Windows players
#   KILN_TEMPLATES_PLATFORMS="linux web" ...     only those
# Needs: scons (KILN_SCONS) and the engine source (KILN_ENGINE_SRC), as tools/build_engine_linux.sh;
#   Windows: a MinGW compiler on PATH (release.sh puts llvm-mingw there; KILN_WINDOWS_ARGS="use_llvm=yes" for it);
#   web: Emscripten (emcc on PATH, e.g. source emsdk_env.sh); Android: ANDROID_HOME (Android SDK) and Java 17.
# Output: dist/templates/<version>/ (with version.txt) and dist/templates/slim/; tools/install.sh ships it as engine/templates.
set -euo pipefail
cd "$(dirname "$0")/.."
KILN="$PWD"
SRC="${KILN_ENGINE_SRC:-$KILN/../godot-src}"
SCONS="${KILN_SCONS:-$KILN/../godot-venv/bin/scons}"
JOBS="${KILN_BUILD_JOBS:-$(nproc)}"
PLATFORMS="${KILN_TEMPLATES_PLATFORMS:-linux windows web android}"
want() { [[ " $PLATFORMS " == *" $1 "* ]]; }
if want web && ! command -v emcc >/dev/null; then echo "Web templates need Emscripten: emcc is not on PATH (source emsdk_env.sh)."; exit 1; fi
if want android && [ -z "${ANDROID_HOME:-}" ]; then echo "Android templates need the Android SDK: set ANDROID_HOME."; exit 1; fi
if want android && ! command -v java >/dev/null; then echo "Android templates need Java 17 (java is not on PATH)."; exit 1; fi
cd "$SRC"
VERSION="$(python3 -c "import version as v; print(f'{v.major}.{v.minor}' + (f'.{v.patch}' if v.patch else '') + f'.{v.status}')")"
OUT="$KILN/dist/templates/$VERSION"
rm -rf "$KILN/dist/templates"; mkdir -p "$OUT"
build() { nice -n 19 "$SCONS" "$@" debug_symbols=no module_mono_enabled=no -j"$JOBS"; }
newest() { ls -t $1 | grep -v console | head -1; }
for target in template_release template_debug; do
  kind="${target#template_}"
  if want linux; then
    build platform=linuxbsd target=$target
    cp "$(newest "bin/godot.linuxbsd.$target.x86_64")" "$OUT/linux_$kind.x86_64"
    strip "$OUT/linux_$kind.x86_64"
  fi
  if want windows; then
    # shellcheck disable=SC2086
    build platform=windows use_mingw=yes target=$target d3d12=no ${KILN_WINDOWS_ARGS:-}
    cp "$(newest "bin/godot.windows.$target.x86_64*.exe")" "$OUT/windows_${kind}_x86_64.exe"
  fi
  if want web; then
    build platform=web target=$target
    cp "$(newest "bin/godot.web.$target.wasm32.zip")" "$OUT/web_$kind.zip"
    build platform=web target=$target threads=no
    cp "$(newest "bin/godot.web.$target.wasm32.nothreads.zip")" "$OUT/web_nothreads_$kind.zip"
  fi
  if want android; then
    build platform=android target=$target arch=arm32
    build platform=android target=$target arch=arm64 generate_android_binaries=yes
    cp bin/android_"$kind".apk "$OUT/android_$kind.apk"
  fi
done
if want android; then cp bin/android_source.zip "$OUT/android_source.zip"; fi
echo "$VERSION" > "$OUT/version.txt"
du -sh "$OUT"
if [ "${KILN_TEMPLATES_SLIM:-1}" = 1 ]; then
  for platform in linux windows; do
    if want $platform; then KILN_SLIM_OUT="$KILN/dist/templates/slim" "$KILN/tools/slim_templates.sh" 2d $platform; fi
  done
fi
