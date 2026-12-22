#!/bin/sh
# Counts what the shared UI pieces replace (tests/unit/ui/pieces.rs) without building Kiln: a few seconds.
# `tools/pieces.sh lower` writes the new, lower counts to pieces_baseline.txt.
set -e
cd "$(dirname "$0")/.."
[ "$1" = lower ] && export KILN_LOWER_BASELINE=1
mkdir -p target
CARGO_MANIFEST_DIR=$PWD rustc --edition 2024 -O --test tests/unit/ui/pieces.rs -o target/pieces
target/pieces --quiet
