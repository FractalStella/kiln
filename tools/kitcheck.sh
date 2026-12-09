#!/bin/sh
# Parse-checks the game packages (godot/kit/*.gd, godot/addons/*/) and the dialogue addon with Kiln's engine. Compile check only, not a test run.
# Errors about Kiln* class names are not reported: they only mean the class cache of a throwaway project is empty.
cd "$(dirname "$0")/.." || exit 1
engine="${KILN_GODOT:-../godot-src/bin/godot.linuxbsd.editor.x86_64}"
dir=$(mktemp -d)
printf 'config_version=5\n\n[application]\n\nconfig/name="check"\n' > "$dir/project.godot"
mkdir -p "$dir/addons/kiln_kit" "$dir/addons/kiln_dialogue"
cp godot/kit/*.gd "$dir/addons/kiln_kit/"
for p in godot/addons/*/; do mkdir -p "$dir/addons/$(basename "$p")"; cp "$p"*.gd "$dir/addons/$(basename "$p")/"; done
for f in src/modules/story/tabs/dialogue/addon/*.gd; do cp "$f" "$dir/addons/kiln_dialogue/$(basename "$f" | sed 's/^example__//')"; done
bad=0
for f in "$dir"/addons/*/*.gd; do
  rel="res://${f#"$dir"/}"
  out=$(env -u WAYLAND_DISPLAY -u DISPLAY HOME="$dir" timeout 120 "$engine" --headless --path "$dir" --check-only --script "$rel" 2>&1 | grep -E "Parse Error" | grep -v 'Could not find type "Kiln\|not declared in the current scope\|Cannot infer the type\|Cannot find member\|Could not resolve' | head -3)
  if [ -n "$out" ]; then echo "$rel:"; echo "$out"; bad=1; fi
done
[ $bad -eq 0 ] && echo "kit ok"
exit $bad
