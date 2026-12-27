#!/usr/bin/env bash
# Prints the id of godot/patches: every file there but README.md, as build/app.rs works it out. The engines and the
# export templates carry it, and Kiln only uses those with its own id.
set -euo pipefail
cd "$(dirname "$0")/.."
git ls-tree -r HEAD godot/patches | grep -v '/README.md$' | git hash-object --stdin
