#!/usr/bin/env bash
# Builds Kiln's export templates (the per-platform game player Forge packs with an exported game) from the patched engine,
# so exported games run on the same engine as in Forge. tools/release.sh runs it and uploads the result to kiln-releases.
#   tools/build_templates.sh                     every platform: Linux, Windows, web, Android, plus the slim 2D Linux and Windows players
#   KILN_TEMPLATES_PLATFORMS="linux web" ...     only those
#   KILN_TEMPLATES_TARGETS=template_debug        only debug (or release) templates; KILN_TEMPLATES_ARGS: extra scons arguments
# Needs: scons (KILN_SCONS) and the engine source (KILN_ENGINE_SRC), as tools/build_engine_linux.sh;
#   Windows: a MinGW compiler on PATH (release.sh puts llvm-mingw there; KILN_WINDOWS_ARGS="use_llvm=yes" for it);
#   web: Emscripten, Android: the Android SDK. Both are fetched into ../toolchains (KILN_TOOLCHAINS) the first time
#   unless emcc is on PATH / ANDROID_HOME is set. Android also needs Java 17 installed.
# Output: dist/templates/<version>/ (with version.txt) and dist/templates/slim/; tools/install.sh ships it as engine/templates.
set -euo pipefail
cd "$(dirname "$0")/.."
KILN="$PWD"
SRC="${KILN_ENGINE_SRC:-$KILN/../godot-src}"
SCONS="${KILN_SCONS:-$KILN/../godot-venv/bin/scons}"
JOBS="${KILN_BUILD_JOBS:-$(nproc)}"
PLATFORMS="${KILN_TEMPLATES_PLATFORMS:-linux windows web android}"
want() { [[ " $PLATFORMS " == *" $1 "* ]]; }
# Build toolkits are fetched here the first time they are needed (never system-wide, never in Kiln itself).
TOOLCHAINS="${KILN_TOOLCHAINS:-$KILN/../toolchains}"
mkdir -p "$TOOLCHAINS"
if want web && ! command -v emcc >/dev/null; then
  # The Emscripten version Godot's own web builds use, read from the engine source.
  EM="${KILN_EM_VERSION:-$(grep -oP 'EM_VERSION:\s*\K[0-9.]+' "$SRC/.github/workflows/web_builds.yml" 2>/dev/null | head -1)}"
  [ -n "$EM" ] || { echo "Could not read the Emscripten version from the engine source; set KILN_EM_VERSION."; exit 1; }
  if [ ! -x "$TOOLCHAINS/emsdk/emsdk" ]; then
    git clone -q --depth 1 --branch "$EM" https://github.com/emscripten-core/emsdk "$TOOLCHAINS/emsdk"
  fi
  "$TOOLCHAINS/emsdk/emsdk" install "$EM" && "$TOOLCHAINS/emsdk/emsdk" activate "$EM" >/dev/null
  # shellcheck disable=SC1091
  source "$TOOLCHAINS/emsdk/emsdk_env.sh" >/dev/null
fi
if want android && ! command -v java >/dev/null; then echo "Android templates need Java 17 (java is not on PATH)."; exit 1; fi
if want android && [ -z "${ANDROID_HOME:-}" ]; then
  export ANDROID_HOME="$TOOLCHAINS/android-sdk"
  SDKMANAGER="$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager"
  if [ ! -x "$SDKMANAGER" ]; then
    # Same tools and versions as Kiln's own Android setup (src/modules/engine/project/android_setup.rs).
    ZIP="$TOOLCHAINS/commandlinetools.zip"
    curl -fL -o "$ZIP" https://dl.google.com/android/repository/commandlinetools-linux-11076708_latest.zip
    echo "2d2d50857e4eb553af5a6dc3ad507a17adf43d115264b1afc116f95c92e5e258  $ZIP" | sha256sum -c --quiet \
      || { rm -f "$ZIP"; echo "The Android tools download is damaged (checksum differs)."; exit 1; }
    rm -rf "$ANDROID_HOME/cmdline-tools"; mkdir -p "$ANDROID_HOME/cmdline-tools"
    unzip -q "$ZIP" -d "$ANDROID_HOME/cmdline-tools" && mv "$ANDROID_HOME/cmdline-tools/cmdline-tools" "$ANDROID_HOME/cmdline-tools/latest"
    rm -f "$ZIP"
    # Google's licences are shown for you to read and accept; they are never accepted for you.
    "$SDKMANAGER" --licenses
  fi
  "$SDKMANAGER" --install "platform-tools" "build-tools;35.0.0" "platforms;android-35" "cmake;3.10.2.4988404" "ndk;28.1.13356709"
fi
# Kiln's logo in place of Godot's default pictures (splash, window icon, Windows .ico, Android icons), at their own sizes.
(cd "$KILN" && cargo run --release --quiet -- --brand-godot "$SRC")
cd "$SRC"
# Kiln's game-side module (godot/patches/module) goes into every template, whatever build_engine.sh last built.
rm -rf modules/kiln
cp -r "$KILN/godot/patches/module" modules/kiln
VERSION="$(python3 -c "import version as v; print(f'{v.major}.{v.minor}' + (f'.{v.patch}' if v.patch else '') + f'.{v.status}')")"
OUT="$KILN/dist/templates/$VERSION"
rm -rf "$KILN/dist/templates"; mkdir -p "$OUT"
# shellcheck disable=SC2086
build() { nice -n 19 "$SCONS" "$@" debug_symbols=no module_mono_enabled=no ${KILN_TEMPLATES_ARGS:-} -j"$JOBS"; }
newest() { ls -t $1 | grep -v console | head -1; }
for target in ${KILN_TEMPLATES_TARGETS:-template_release template_debug}; do
  kind="${target#template_}"
  if want linux; then
    build platform=linuxbsd target=$target
    cp "$(newest "bin/godot.linuxbsd.$target.x86_64*")" "$OUT/linux_$kind.x86_64"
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
