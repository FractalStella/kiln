#!/usr/bin/env bash
# Usage: run.sh <folder holding the dump from dump_godot_exports>. Imports it in a real Godot, then loads and checks everything.
D="$1"; here="$(cd "$(dirname "$0")" && pwd)"; cd "$D" || exit 2
printf 'config_version=5\n[application]\nconfig/name="check"\n[editor_plugins]\nenabled=PackedStringArray("res://addons/kiln_dialogue/plugin.cfg")\n' > project.godot
cp "$here/check.gd" check.gd
noise='RID allocations|ObjectDB instances|resources still in use|Leaked instance|Pages in use'
timeout 300 godot --headless --editor --import --path . > import.log 2>&1
# run the post-import script for real: make it the root script of the .glb and import again
sleep 2   # Godot notices a changed .import by its timestamp
sed -i 's#^import_script/path=.*#import_script/path="res://levels/lobby/kiln_post_import.gd"#' levels/lobby/lobby.glb.import
timeout 300 godot --headless --editor --import --path . >> import.log 2>&1
grep -E "ERROR|Parse Error|SHADER ERROR|Failed" import.log | grep -Ev "$noise" | cut -c1-200 | sort -u | head -30
for f in $(find . -name '*.gd' -not -name check.gd -not -path './.godot/*'); do
  timeout 60 godot --headless --editor --check-only --script "${f#./}" --path . 2>&1 | grep -E "SCRIPT ERROR|Parse Error|Failed to load" | sed "s#^#$f: #" | cut -c1-200
done
timeout 300 godot --headless -s check.gd --path . > check.log 2>&1
echo "exit $?"; grep -E "^FAIL|^SETTINGS|^LINKS|^CHECKED|^FAILS|^DIALOGUE|SCRIPT ERROR|SHADER ERROR|Parse Error|Failed|ERROR:" check.log | grep -Ev "$noise" | cut -c1-220 | sort -u | head -50
