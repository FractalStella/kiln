#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/.."
TC="${LLVM_MINGW:-$(ls -d "$HOME"/Projects/base/toolchains/llvm-mingw-*/ | tail -1)}"
source "$HOME/.cargo/env" 2>/dev/null || true
command -v wine >/dev/null || { echo "wine is not installed"; exit 2; }
mkdir -p target/test-logs
echo "building the tests for Windows"
PATH="$TC/bin:$PATH" CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang CC_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-clang CXX_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-clang++ AR_x86_64_pc_windows_gnullvm=llvm-ar RC=x86_64-w64-mingw32-windres CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_RUSTFLAGS="-C target-feature=+crt-static" \
  cargo test --profile quick --lib --no-run --target x86_64-pc-windows-gnullvm > target/test-logs/windows-build.log 2>&1 || { grep -A14 '^error' target/test-logs/windows-build.log; exit 1; }
exe="$(grep -oE 'target/x86_64-pc-windows-gnullvm/quick/deps/kiln_rs-[a-f0-9]+\.exe' target/test-logs/windows-build.log | tail -1)"
prefix="$PWD/target/wineprefix"
echo "running $exe under Wine"
env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS WINEPREFIX="$prefix" WINEDEBUG=-all WINEDLLOVERRIDES="mscoree,mshtml=" KILN_AUDIO=off timeout 600 wine "$exe" --test-threads=1 "$@" > target/test-logs/windows.log 2>&1
code=$?
grep -E '^test result' target/test-logs/windows.log || tail -5 target/test-logs/windows.log
grep -E '\.\.\. FAILED$' target/test-logs/windows.log | head -40
exit $code
