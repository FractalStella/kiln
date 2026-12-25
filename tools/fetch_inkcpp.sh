#!/usr/bin/env bash
# Puts inkcpp, the Ink player of Kiln's engine, in <folder>/inkcpp: the release and checksum named in
# godot/patches/module/ink/INKCPP, with Kiln's fixes (inkcpp.patch there). The engine and template builds and
# tools/ink_check.sh run it.
#   tools/fetch_inkcpp.sh <folder>
set -euo pipefail
PINS="$(cd "$(dirname "$0")/.." && pwd)/godot/patches/module/ink"
TO="${1:?usage: tools/fetch_inkcpp.sh <folder>}/inkcpp"
pin() { sed -n "s/^$1=//p" "$PINS/INKCPP"; }
FILE="$(mktemp)"
trap 'rm -f "$FILE"' EXIT
curl -fsSL -o "$FILE" "$(pin url)"
echo "$(pin sha256)  $FILE" | sha256sum -c --quiet || { echo "The inkcpp download is damaged (checksum differs)."; exit 1; }
rm -rf "$TO"
mkdir -p "$TO"
tar -xzf "$FILE" -C "$TO" --strip-components=1 --wildcards '*/inkcpp' '*/inkcpp_compiler' '*/shared' '*/LICENSE.txt' --exclude='*/pybind11'
git -C "$TO" apply "$PINS/inkcpp.patch"
grep -q "Kiln:" "$TO/inkcpp_compiler/binary_emitter.cpp" || { echo "inkcpp.patch was not applied."; exit 1; }
