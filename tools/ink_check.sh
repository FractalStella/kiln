#!/usr/bin/env bash
# Checks the Ink player of Kiln's engine (godot/patches/module/ink) without building the engine: compiles the stories
# in tests/ink and plays, saves and loads them, also in a changed story. Under a minute; the first run downloads inkcpp.
set -euo pipefail
cd "$(dirname "$0")/.."
OUT="target/ink_check"
INK="godot/patches/module/ink"
mkdir -p "$OUT/obj"
if ! cat "$INK/INKCPP" "$INK/inkcpp.patch" | cmp -s - "$OUT/fetched"; then
    tools/fetch_inkcpp.sh "$OUT"
    rm -f "$OUT"/obj/*
    cat "$INK/INKCPP" "$INK/inkcpp.patch" > "$OUT/fetched"
fi
cargo run -q --manifest-path tests/ink/compile/Cargo.toml --target-dir "$OUT/cargo" -- "$OUT" tests/ink/*.ink
# The kit test's story: kept in the repository, since that test has no compiler.
cargo run -q --manifest-path tests/ink/compile/Cargo.toml --target-dir "$OUT/cargo" -- "$OUT" tests/kit_fixture/talk.ink
cmp -s "$OUT/talk.json" tests/kit_fixture/talk.inkjson || cp "$OUT/talk.json" tests/kit_fixture/talk.inkjson
SRC="$OUT/inkcpp"
FLAGS=(-std=c++17 -g -fsanitize=address,undefined -fno-sanitize=alignment -w)
for dir in inkcpp/include shared/public shared/private inkcpp_compiler/include inkcpp_compiler inkcpp; do FLAGS+=("-I$SRC/$dir"); done
CXX="${CXX:-g++}"
export CXX
for file in "$SRC"/inkcpp/*.cpp "$SRC"/inkcpp/collections/*.cpp "$SRC"/inkcpp_compiler/*.cpp; do
    object="$OUT/obj/$(echo "${file#"$SRC"/}" | tr / _).o"
    [ -f "$object" ] || printf '%s\0%s\0' "$file" "$object"
done | xargs -0 -r -n 2 -P "$(nproc)" sh -c 'out="$1"; in="$0"; shift; exec "$CXX" '"$(printf '%q ' "${FLAGS[@]}")"' -c "$in" -o "$out"'
"$CXX" "${FLAGS[@]}" "-I$INK" "$INK"/*.cpp tests/ink/check.cpp "$OUT"/obj/*.o -o "$OUT/check"
"$OUT/check" "$OUT/gate.json" "$OUT/gate_changed.json" "$OUT/gate_renamed.json" "$OUT/gate_fewer.json" "$OUT/gate_inline.json" "$OUT/circles.json" "$OUT/empty_text.json" "$OUT/parts.json" "$OUT/parts_changed.json"
