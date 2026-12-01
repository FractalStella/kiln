#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
TC="${LLVM_MINGW:-$(ls -d "$HOME"/Projects/base/toolchains/llvm-mingw-*/ | tail -1)}"
source "$HOME/.cargo/env" 2>/dev/null || true
PATH="$TC/bin:$PATH" CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang CC_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-clang CXX_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-clang++ AR_x86_64_pc_windows_gnullvm=llvm-ar RC=x86_64-w64-mingw32-windres CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_RUSTFLAGS="-C target-feature=+crt-static" nice -n 19 cargo build --profile dist --target x86_64-pc-windows-gnullvm -j "${KILN_BUILD_JOBS:-12}"
mkdir -p dist
cp target/x86_64-pc-windows-gnullvm/dist/kiln-rs.exe dist/kiln-windows-x86_64.exe
cp dist/kiln-windows-x86_64.exe dist/kiln-setup-windows-x86_64.exe
rm -f dist/kiln-blender-scripts.zip; (cd tools && python3 -m zipfile -c ../dist/kiln-blender-scripts.zip blender/)
ls -la dist/kiln-windows-x86_64.exe dist/kiln-setup-windows-x86_64.exe
