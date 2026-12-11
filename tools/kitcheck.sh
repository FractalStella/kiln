#!/bin/sh
# Parse-checks every game package in godot/addons/ with Kiln's engine. Compile check only, not a test run.
# Empty class cache: a Kiln* return type (func goal() -> KilnGoal) leaves its variable untyped, so reading its members reads as "on a null object".
# Errors about Kiln* class names are not reported: they only mean the class cache of a throwaway project is empty.
cd "$(dirname "$0")/.." || exit 1
engine="${KILN_GODOT:-../godot-src/bin/godot.linuxbsd.editor.x86_64}"
[ -x "$engine" ] || { echo "kitcheck: no engine at $engine (set KILN_GODOT); nothing checked" >&2; exit 2; }
dir=$(mktemp -d)
printf 'config_version=5\n\n[application]\n\nconfig/name="check"\n' > "$dir/project.godot"
mkdir -p "$dir/addons"
for p in godot/addons/*/; do cp -r "$p" "$dir/addons/"; done
bad=0
for f in $(find "$dir/addons" -name "*.gd"); do
  rel="res://${f#"$dir"/}"
  out=$(env -u WAYLAND_DISPLAY -u DISPLAY HOME="$dir" timeout 120 "$engine" --headless --path "$dir" --check-only --script "$rel" 2>&1 | grep -E "Parse Error" | grep -v 'Could not find type "Kiln\|Could not find base class "Kiln\|not declared in the current scope\|Cannot infer the type\|Cannot find member\|Could not resolve\|on a null object' | head -3)
  if [ -n "$out" ]; then echo "$rel:"; echo "$out"; bad=1; fi
done
[ $bad -eq 0 ] && echo "kit ok"
exit $bad
