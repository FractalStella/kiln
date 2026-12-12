#!/usr/bin/env bash
# Packs a C# pack from C# engine builds; tools/build_csharp.sh makes those builds and calls it.
#   tools/package_csharp.sh linux|windows
#   KILN_CSHARP_SRC, KILN_CSHARP_WINDOWS_SRC  the Linux and Windows C# engine checkouts, built
#   KILN_CSHARP_NUPKGS                        the NuGet packages build_assemblies.py made
#   LLVM_MINGW                                llvm-mingw (its llvm-strip shrinks the Windows templates)
set -euo pipefail
cd "$(dirname "$0")/.."
TARGET="${1:-linux}"
SRC="${KILN_CSHARP_SRC:?set KILN_CSHARP_SRC to the Linux C# engine checkout (tools/build_csharp.sh sets it)}"
WSRC="${KILN_CSHARP_WINDOWS_SRC:?set KILN_CSHARP_WINDOWS_SRC to the Windows C# engine checkout}"
NUPKGS="${KILN_CSHARP_NUPKGS:?set KILN_CSHARP_NUPKGS to the folder of NuGet packages}"
TC="${LLVM_MINGW:?set LLVM_MINGW to the llvm-mingw folder}"
case "$TARGET" in
  linux) ENGINE="$SRC/bin/godot.linuxbsd.editor.x86_64.mono"; NAME=kiln-godot-mono ;;
  windows) ENGINE="$WSRC/bin/godot.windows.editor.x86_64.llvm.mono.exe"; NAME=kiln-godot-mono.exe ;;
  *) echo "usage: $0 [linux|windows]"; exit 1 ;;
esac
[ -f "$ENGINE" ] || { echo "C# engine build not found: $ENGINE"; exit 1; }
LT="$SRC/bin/godot.linuxbsd.template_release.x86_64.mono"; WT="$WSRC/bin/godot.windows.template_release.x86_64.llvm.mono.exe"
[ -f "$LT" ] && [ -f "$WT" ] || { echo "export templates not found: $LT and $WT"; exit 1; }
OUT=dist/csharp-pack; rm -rf "$OUT"; mkdir -p "$OUT/engine" "$OUT/nupkgs" "$OUT/templates"
install -m755 "$ENGINE" "$OUT/engine/$NAME"
# Kiln refuses a C# engine without the patches id it was built from (as for the main engine).
stamp="$(dirname "$ENGINE")/kiln-patches.txt"; [ -f "$stamp" ] || stamp="$SRC/bin/kiln-patches.txt"
install -m644 "$stamp" "$OUT/engine/kiln-patches.txt"
cp -r "$SRC/bin/GodotSharp" "$OUT/engine/"
for f in LICENSE.txt COPYRIGHT.txt AUTHORS.md DONORS.md; do install -m644 "$SRC/$f" "$OUT/engine/godot-$f"; done
cp "$NUPKGS"/*.nupkg "$OUT/nupkgs/"
install -m755 "$LT" "$OUT/templates/linux_release.x86_64"; strip "$OUT/templates/linux_release.x86_64"
install -m755 "$WT" "$OUT/templates/windows_release_x86_64.exe"; "$TC/bin/llvm-strip" "$OUT/templates/windows_release_x86_64.exe"
LD="$SRC/bin/godot.linuxbsd.template_debug.x86_64.mono"; WD="$WSRC/bin/godot.windows.template_debug.x86_64.llvm.mono.exe"
if [ -f "$LD" ]; then install -m755 "$LD" "$OUT/templates/linux_debug.x86_64"; strip "$OUT/templates/linux_debug.x86_64"; else echo "note: no Linux debug template, C# debug export to Linux will be refused"; fi
if [ -f "$WD" ]; then install -m755 "$WD" "$OUT/templates/windows_debug_x86_64.exe"; "$TC/bin/llvm-strip" "$OUT/templates/windows_debug_x86_64.exe"; else echo "note: no Windows debug template, C# debug export to Windows will be refused"; fi
tar -C "$OUT" -czf "dist/kiln-csharp-$TARGET-x86_64.tar.gz" $(ls "$OUT")
rm -rf "$OUT"; ls -la "dist/kiln-csharp-$TARGET-x86_64.tar.gz"; sha256sum "dist/kiln-csharp-$TARGET-x86_64.tar.gz"
