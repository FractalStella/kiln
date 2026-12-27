#!/usr/bin/env bash
# Runs the Kiln Kit runtime tests inside the real engine (no window). Needs the engine binary: KILN_GODOT=/path/to/godot.linuxbsd.editor.x86_64
set -euo pipefail
cd "$(dirname "$0")/.."
W="$(mktemp -d)"; mkdir -p "$W/project/addons"
cp -r tests/kit_fixture/. "$W/project/"; cp -r godot/addons/*/ "$W/project/addons/"
"${KILN_GODOT:?set KILN_GODOT}" --headless --path "$W/project" --import >/dev/null 2>&1 || true
cat > "$W/t.py" <<'PY'
print("play", call("play", ["res://tests/start.tscn"])["ok"])
for _ in range(60):
    pump(1)
    if any("DONE" in l for l in log): break
pump(1)
fails = 0
for l in log:
    if "KITTEST" in l or "SCRIPT ERROR" in l: print(l[:200])
    if "FAIL" in l or "SCRIPT ERROR" in l: fails += 1
print("RESULT", "OK" if fails == 0 and any("DONE" in l for l in log) else "FAILED")
PY
# As the engine that plays a game in Forge, not the one that edits its scenes.
KILN_GAME=1 KILN_HARNESS_DIR="$W" python3 tools/engine_harness.py "$W/t.py" | tee "$W/out"
grep -q "^RESULT OK" "$W/out"

