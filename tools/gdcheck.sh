#!/bin/sh
# Parse-checks the engine-side GDScript (godot/host/*.gd and godot/tools/*.gd) with Kiln's engine. Compile check only, not a test run.
cd "$(dirname "$0")/.." || exit 1
engine="${KILN_GODOT:-../godot-src/bin/godot.linuxbsd.editor.x86_64}"
[ -x "$engine" ] || { echo "gdcheck: no engine at $engine (set KILN_GODOT); nothing checked" >&2; exit 2; }
dir=$(mktemp -d)
printf 'config_version=5\n\n[application]\n\nconfig/name="check"\n' > "$dir/project.godot"
cp godot/host/*.gd godot/tools/*.gd "$dir/"
bad=0
for f in "$dir"/*.gd; do
  out=$(env -u WAYLAND_DISPLAY -u DISPLAY HOME="$dir" timeout 120 "$engine" --headless --path "$dir" --check-only --script "res://$(basename "$f")" 2>&1 | grep -E "SCRIPT ERROR|Parse Error|at: GDScript" )
  if [ -n "$out" ]; then echo "$(basename "$f"):"; echo "$out" | head -20; bad=1; fi
done
rm -rf "$dir"
[ $bad -eq 0 ] && echo "gdscript ok"
exit $bad
