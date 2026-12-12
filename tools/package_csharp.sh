#!/usr/bin/env bash
# Packs a C# pack from C# engine builds; tools/build_csharp.sh makes those builds and calls it.
#   tools/package_csharp.sh linux|windows
#   KILN_CSHARP_SRC, KILN_CSHARP_WINDOWS_SRC  the Linux and Windows C# engine checkouts, built
#   KILN_CSHARP_NUPKGS                        the NuGet packages build_assemblies.py made
#   LLVM_MINGW                                llvm-mingw (its llvm-strip shrinks the Windows templates)
#   KILN_CSHARP_LINUX_ONLY=yes                no Windows templates, and Linux templates only if built (for tests);
#                                             then KILN_CSHARP_WINDOWS_SRC and LLVM_MINGW are not needed
set -euo pipefail
cd "$(dirname "$0")/.."
TARGET="${1:-linux}"
SRC="${KILN_CSHARP_SRC:?set KILN_CSHARP_SRC to the Linux C# engine checkout (tools/build_csharp.sh sets it)}"
NUPKGS="${KILN_CSHARP_NUPKGS:?set KILN_CSHARP_NUPKGS to the folder of NuGet packages}"
ONLY="${KILN_CSHARP_LINUX_ONLY:-no}"
if [ "$ONLY" = yes ]; then
  [ "$TARGET" = linux ] || { echo "KILN_CSHARP_LINUX_ONLY works for linux only"; exit 1; }
  WSRC=""; TC=""
else
  WSRC="${KILN_CSHARP_WINDOWS_SRC:?set KILN_CSHARP_WINDOWS_SRC to the Windows C# engine checkout}"
  TC="${LLVM_MINGW:?set LLVM_MINGW to the llvm-mingw folder}"
fi
case "$TARGET" in
  # A clang build (use_llvm=yes, as CI does) has .llvm before .mono.
  linux) ENGINE="$(ls "$SRC"/bin/godot.linuxbsd.editor.x86_64*.mono 2>/dev/null | head -1 || true)"; NAME=kiln-godot-mono ;;
  windows) ENGINE="$WSRC/bin/godot.windows.editor.x86_64.llvm.mono.exe"; NAME=kiln-godot-mono.exe ;;
  *) echo "usage: $0 [linux|windows]"; exit 1 ;;
esac
[ -f "$ENGINE" ] || { echo "C# engine build not found: $ENGINE"; exit 1; }
OUT=dist/csharp-pack; rm -rf "$OUT"; mkdir -p "$OUT/engine" "$OUT/nupkgs"
install -m755 "$ENGINE" "$OUT/engine/$NAME"
# Kiln refuses a C# engine without the patches id it was built from (as for the main engine).
stamp="$(dirname "$ENGINE")/kiln-patches.txt"; [ -f "$stamp" ] || stamp="$SRC/bin/kiln-patches.txt"
install -m644 "$stamp" "$OUT/engine/kiln-patches.txt"
cp -r "$SRC/bin/GodotSharp" "$OUT/engine/"
for f in LICENSE.txt COPYRIGHT.txt AUTHORS.md DONORS.md; do install -m644 "$SRC/$f" "$OUT/engine/godot-$f"; done
cp "$NUPKGS"/*.nupkg "$OUT/nupkgs/"
# A clang build has .llvm before .mono, as the engine.
linux_template() { ls "$SRC"/bin/godot.linuxbsd."$1".x86_64*.mono 2>/dev/null | head -1 || true; }
if [ "$ONLY" = yes ]; then
  mkdir -p "$OUT/templates"
  for kind in release debug; do
    t="$(linux_template "template_$kind")"
    [ -z "$t" ] || { install -m755 "$t" "$OUT/templates/linux_$kind.x86_64"; strip "$OUT/templates/linux_$kind.x86_64"; }
  done
  mkdir -p dist; tar -C "$OUT" -czf "dist/kiln-csharp-$TARGET-x86_64.tar.gz" engine nupkgs templates
  rm -rf "$OUT"; ls -la "dist/kiln-csharp-$TARGET-x86_64.tar.gz"; exit 0
fi
LT="$SRC/bin/godot.linuxbsd.template_release.x86_64.mono"; WT="$WSRC/bin/godot.windows.template_release.x86_64.llvm.mono.exe"
[ -f "$LT" ] && [ -f "$WT" ] || { echo "export templates not found: $LT and $WT"; exit 1; }
mkdir -p "$OUT/templates"
install -m755 "$LT" "$OUT/templates/linux_release.x86_64"; strip "$OUT/templates/linux_release.x86_64"
install -m755 "$WT" "$OUT/templates/windows_release_x86_64.exe"; "$TC/bin/llvm-strip" "$OUT/templates/windows_release_x86_64.exe"
LD="$SRC/bin/godot.linuxbsd.template_debug.x86_64.mono"; WD="$WSRC/bin/godot.windows.template_debug.x86_64.llvm.mono.exe"
if [ -f "$LD" ]; then install -m755 "$LD" "$OUT/templates/linux_debug.x86_64"; strip "$OUT/templates/linux_debug.x86_64"; else echo "note: no Linux debug template, C# debug export to Linux will be refused"; fi
if [ -f "$WD" ]; then install -m755 "$WD" "$OUT/templates/windows_debug_x86_64.exe"; "$TC/bin/llvm-strip" "$OUT/templates/windows_debug_x86_64.exe"; else echo "note: no Windows debug template, C# debug export to Windows will be refused"; fi
tar -C "$OUT" -czf "dist/kiln-csharp-$TARGET-x86_64.tar.gz" $(ls "$OUT")
rm -rf "$OUT"; ls -la "dist/kiln-csharp-$TARGET-x86_64.tar.gz"; sha256sum "dist/kiln-csharp-$TARGET-x86_64.tar.gz"
