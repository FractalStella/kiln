#!/usr/bin/env bash
# End-to-end tests of the Engine tab: drives the real UI (egui_kittest) against a real engine process, windowless.
# Needs the engine binary: KILN_GODOT=<path> (default: the one Kiln installed). Extra args filter tests, e.g. tools/e2e.sh e2e_keyboard
set -eo pipefail
cd "$(dirname "$0")/.."
source "$HOME/.cargo/env" 2>/dev/null || true
export KILN_GODOT="${KILN_GODOT:-$HOME/.local/share/kiln-native/engine/kiln-godot}"
exec cargo test --release --lib "${1:-e2e_}" -- --ignored --test-threads=1 "${@:2}"
