#!/usr/bin/env bash
# Runs the Kiln Kit runtime tests inside the real engine (no window). Needs the engine binary: KILN_GODOT=/path/to/godot.linuxbsd.editor.x86_64
set -euo pipefail
cd "$(dirname "$0")/.."
W="$(mktemp -d)"; mkdir -p "$W/project/addons/kiln_kit"
cp -r tests/kit_fixture/. "$W/project/"; cp assets/kit/*.gd "$W/project/addons/kiln_kit/"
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
KILN_HARNESS_DIR="$W" python3 tools/engine_harness.py "$W/t.py"

# The online client talks to a real Kiln server (this binary with --serve)
SRV="${KILN_SERVER_BIN:-target/release/kiln-rs}"
if [ -x "$SRV" ]; then
  PORT=$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')
  "$SRV" --serve --host 127.0.0.1 --port "$PORT" --data "$W/server-data" >/dev/null 2>&1 &
  SPID=$!; sleep 1
  cat > "$W/t2.py" <<'PY'
print("play", call("play", ["res://tests/online.tscn"])["ok"])
for _ in range(60):
    pump(1)
    if any("DONE" in l for l in log): break
pump(1)
fails = 0
for l in log:
    if "KITTEST" in l or "SCRIPT ERROR" in l: print(l[:200])
    if "FAIL" in l or "SCRIPT ERROR" in l: fails += 1
print("ONLINE RESULT", "OK" if fails == 0 and any("DONE" in l for l in log) else "FAILED")
PY
  KILN_TEST_SERVER="http://127.0.0.1:$PORT" KILN_HARNESS_DIR="$W" python3 tools/engine_harness.py "$W/t2.py"; kill $SPID 2>/dev/null || true
else echo "(skipping the online test: build with cargo build --release first)"; fi
