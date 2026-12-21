#!/usr/bin/env bash
# Builds the C# pack from Kiln's patched engine: the C# (.NET) engine for Linux and Windows, its GodotSharp assemblies
# and NuGet packages, and the C# export templates, then packs dist/kiln-csharp-{linux,windows}-x86_64.tar.gz with
# tools/package_csharp.sh. tools/release.sh runs it whenever it rebuilds the engines, so the pack always matches them.
#   LLVM_MINGW               llvm-mingw for the Windows build (required)
#   KILN_CSHARP_SRC          Godot checkout of godot/patches/VERSION for Linux (default ../kiln-godot-mono-src, cloned when missing)
#   KILN_CSHARP_WINDOWS_SRC  the same for Windows (default ../kiln-godot-mono-windows-src, cloned when missing)
#   KILN_CSHARP_TESTS=yes    only Linux: the C# engine, its NuGet packages and the release export template, no
#                            Windows (the beta workflow's C# engine tests); LLVM_MINGW is then not needed
# Needs scons (as tools/build_engine_linux.sh) and the .NET SDK (dotnet on PATH) for the assemblies.
set -euo pipefail
cd "$(dirname "$0")/.."
KILN="$(pwd)"
TESTS="${KILN_CSHARP_TESTS:-no}"
[ "$TESTS" = yes ] || : "${LLVM_MINGW:?set LLVM_MINGW to the llvm-mingw folder (the Windows build needs it)}"
command -v dotnet >/dev/null || { echo "The C# pack needs the .NET SDK: dotnet is not on PATH."; exit 1; }
SRC="${KILN_CSHARP_SRC:-$KILN/../kiln-godot-mono-src}"
WSRC="${KILN_CSHARP_WINDOWS_SRC:-$KILN/../kiln-godot-mono-windows-src}"
NUPKGS="$KILN/dist/csharp-nupkgs"
JOBS="${KILN_BUILD_JOBS:-12}"
SCONS="${KILN_SCONS:-$KILN/../godot-venv/bin/scons}"
for s in "$SRC" $([ "$TESTS" = yes ] || echo "$WSRC"); do
    [ -e "$s/.git" ] || git clone --depth 1 --branch "$(tr -d '\r\n' < "$KILN/godot/patches/VERSION")-stable" https://github.com/godotengine/godot "$s"
done
rm -rf "$NUPKGS"; mkdir -p "$NUPKGS"
# Export templates for C# games, built in a checkout build_engine.sh already patched. Not build_templates.sh: that
# one builds every platform into dist/templates for the plain templates, which this must not overwrite.
templates() {
    local dir="$1"; shift
    for t in ${TEMPLATE_TARGETS:-template_release template_debug}; do
        (cd "$dir" && nice -n 19 "$SCONS" "$@" target="$t" module_mono_enabled=yes debug_symbols=no -j"$JOBS")
    done
}

echo "== C# engine, Linux"
GODOT_SRC="$SRC" KILN_MONO=yes tools/build_engine.sh linuxbsd
# A clang build (use_llvm=yes, as CI does) has .llvm before .mono.
# DIAGNOSTIC (Godot 4.8, not to merge): the first 4.8 beta's glue step printed success, then never exited (4 h). Run it in
# the background and, if it is still alive after the glue is written, print what its threads wait on.
"$(ls "$SRC"/bin/godot.linuxbsd.editor.x86_64*.mono | head -1)" --headless --rendering-driver dummy --generate-mono-glue "$SRC/modules/mono/glue" &
glue_pid=$!
for _ in $(seq 1 120); do kill -0 "$glue_pid" 2>/dev/null || break; sleep 5; done
if kill -0 "$glue_pid" 2>/dev/null; then
    echo "::warning::glue generator still running after 10 min; its threads:"
    for t in /proc/"$glue_pid"/task/*; do
        echo "-- $(cat "$t/comm") wchan=$(cat "$t/wchan" 2>/dev/null) $(grep State "$t/status")"
        sudo cat "$t/stack" 2>/dev/null | head -8
    done
    sudo gdb -batch -p "$glue_pid" -ex "thread apply all bt 12" 2>/dev/null | grep -E '^Thread|^#' | head -150 || true
    kill -9 "$glue_pid"
else
    wait "$glue_pid"
fi
python3 "$SRC/modules/mono/build_scripts/build_assemblies.py" --godot-output-dir="$SRC/bin" \
    --push-nupkgs-local "$NUPKGS" --godot-platform=linuxbsd
if [ "$TESTS" = yes ]; then
    # shellcheck disable=SC2086
    TEMPLATE_TARGETS=template_release templates "$SRC" platform=linuxbsd ${SCONS_ARGS:-}
    KILN_CSHARP_SRC="$SRC" KILN_CSHARP_NUPKGS="$NUPKGS" KILN_CSHARP_LINUX_ONLY=yes tools/package_csharp.sh linux
    rm -rf "$NUPKGS"
    exit 0
fi
templates "$SRC" platform=linuxbsd

echo "== C# engine, Windows"
export PATH="$LLVM_MINGW/bin:$PATH"
GODOT_SRC="$WSRC" KILN_MONO=yes SCONS_ARGS="use_mingw=yes use_llvm=yes" tools/build_engine.sh windows
# The C# glue is made by running the engine, which cannot run here for Windows: take the Linux one (same patches).
cp -r "$SRC/modules/mono/glue/." "$WSRC/modules/mono/glue/"
python3 "$WSRC/modules/mono/build_scripts/build_assemblies.py" --godot-output-dir="$WSRC/bin" \
    --push-nupkgs-local "$NUPKGS" --godot-platform=windows
templates "$WSRC" platform=windows use_mingw=yes use_llvm=yes d3d12=no

echo "== C# packs"
for target in linux windows; do
    KILN_CSHARP_SRC="$SRC" KILN_CSHARP_WINDOWS_SRC="$WSRC" KILN_CSHARP_NUPKGS="$NUPKGS" tools/package_csharp.sh "$target"
done
rm -rf "$NUPKGS"
