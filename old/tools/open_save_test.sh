#!/usr/bin/env bash
# Windowless check that a scene Kiln did not make opens and saves without losing anything: scripts that use the game's autoloads, nodes that start by themselves, @tool scripts that ask which scene is edited. Needs KILN_GODOT.
set -euo pipefail
cd "$(dirname "$0")/.."
W="$(mktemp -d)"; mkdir -p "$W/project"; cd "$W/project"
printf 'config_version=5\n[application]\nconfig/name="X"\n[autoload]\nState="*res://state.tscn"\nHelper="*res://helper.gd"\n' > game.kgame
printf 'extends Node\n\nfunc has_key() -> bool:\n\treturn true\n' > state.gd
printf 'extends Node\n\nvar seen := 0\n' > helper.gd
cat > state.tscn <<'TSCN'
[gd_scene format=3]

[ext_resource type="Script" path="res://state.gd" id="1"]

[node name="State" type="Node"]
script = ExtResource("1")
TSCN
# The type of `open` is only known from the autoload: a scene, so from the script on its root.
cat > gate.gd <<'GD'
@tool
extends Node2D

signal opened

@export var wide := 1:
	set(value):
		wide = value
		if not Engine.is_editor_hint():
			Helper.seen += value

func _ready() -> void:
	if Engine.is_editor_hint():
		if get_tree().edited_scene_root != owner and get_tree().edited_scene_root != self:
			wide = -1
		return
	var open := State.has_key()
	if open:
		opened.emit()
GD
cat > gate.tscn <<'TSCN'
[gd_scene format=3]

[ext_resource type="Script" path="res://gate.gd" id="1"]

[node name="Gate" type="Node2D"]
script = ExtResource("1")
wide = 7
TSCN
cat > room.gd <<'GD'
extends Node2D

func _on_gate_opened() -> void:
	pass
GD
cat > room.tscn <<'TSCN'
[gd_scene format=3]

[ext_resource type="Script" path="res://room.gd" id="1"]
[ext_resource type="Script" path="res://gate.gd" id="2"]

[node name="Room" type="Node2D"]
script = ExtResource("1")

[node name="Gate" type="Node2D" parent="."]
script = ExtResource("2")
wide = 3

[node name="Timer" type="Timer" parent="."]
autostart = true

[node name="Music" type="AudioStreamPlayer" parent="."]
autoplay = true

[connection signal="opened" from="Gate" to="." method="_on_gate_opened"]
TSCN
"${KILN_GODOT:?set KILN_GODOT}" --headless --path . --import >/dev/null 2>&1 || true
cd - >/dev/null
cat > "$W/t.py" <<'PY'
text = lambda name: open(S + "/project/" + name + ".tscn").read()
for name, kept in [("gate", ["wide = 7"]), ("room", ["wide = 3", "autostart = true", "autoplay = true", 'signal="opened"'])]:
    reply = call("open", ["res://" + name + ".tscn"]); check(name + " opens", isinstance(reply, dict) and reply.get("ok"))
    pump(0.3); check("opening " + name + " is no change", not call("snap", [{}])["dirty"])
    call("save")
    for part in kept: check(name + " keeps " + part, part in text(name))
# The other tab, and back: a scene that is taken out and put in again is still the one being edited.
call("set", ["Timer", [], "wait_time", "2.0"]); call("save"); call("open", ["res://gate.tscn"]); call("open", ["res://room.tscn"]); pump(0.3); call("save")
check("back from another scene it keeps autostart", "autostart = true" in text("room") and "wait_time = 2.0" in text("room"))
check("its scripts compile", not any("Parse Error" in line for line in log))
PY
KILN_HARNESS_DIR="$W" python3 tools/engine_harness.py "$W/t.py" 2>&1 | grep -E "CHECK|RESULT|LOG:"
