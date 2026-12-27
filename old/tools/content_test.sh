#!/usr/bin/env bash
# Windowless check of the tile, sprite-frames and audio-bus host APIs in the real engine. Needs KILN_GODOT.
set -euo pipefail
cd "$(dirname "$0")/.."
W="$(mktemp -d)"; mkdir -p "$W/project"; cd "$W/project"
printf 'config_version=5\n[application]\nconfig/name="X"\n' > game.kgame
python3 - <<'PY'
from PIL import Image
im = Image.new("RGBA", (64, 32), (200, 100, 50, 255)); im.save("sheet.png")
PY
printf '[gd_scene format=3]\n\n[node name="Root" type="Node2D"]\n\n[node name="T" type="TileMapLayer" parent="."]\n\n[node name="A" type="AnimatedSprite2D" parent="."]\n' > c.tscn
printf 'extends Node\nvar t := 0.0\nfunc _ready():\n\twhile value() == 1:\n\t\tawait get_tree().create_timer(0.1).timeout\n\tprint("WAITED")\nfunc value() -> int:\n\treturn 1\nfunc _process(d):\n\tt += d\n\tif t > 0.4:\n\t\tt = 0.0\n\t\tprint("VAL ", value())\n' > hr.gd
printf '[gd_scene format=3]\n\n[ext_resource type="Script" path="res://hr.gd" id="1"]\n\n[node name="HR" type="Node"]\nscript = ExtResource("1")\n' > hr.tscn
printf 'extends Node\nvar t := 0.0\nfunc _ready():\n\tInputMap.add_action("jp")\n\tvar e := InputEventJoypadButton.new()\n\te.button_index = 0\n\tInputMap.action_add_event("jp", e)\n\tInputMap.add_action("jr")\n\tvar m := InputEventJoypadMotion.new()\n\tm.axis = JOY_AXIS_TRIGGER_RIGHT\n\tm.axis_value = 1.0\n\tInputMap.action_add_event("jr", m)\nfunc _process(d):\n\tt += d\n\tif t > 0.3:\n\t\tt = 0.0\n\t\tprint("PAD ", Input.is_action_pressed("jp"), " ", Input.get_action_strength("jr"))\n' > pad.gd
printf '[gd_scene format=3]\n\n[ext_resource type="Script" path="res://pad.gd" id="1"]\n\n[node name="P" type="Node"]\nscript = ExtResource("1")\n' > pad.tscn
"${KILN_GODOT:?set KILN_GODOT}" --headless --path . --import >/dev/null 2>&1 || true
cd - >/dev/null
cat > "$W/t.py" <<'PY'
call("open", ["res://c.tscn"])
check("no tile set yet", call("tile_info", ["T"])["has_set"] is False)
check("tile set made", call("tileset_make", ["T", "res://sheet.png", 16, 16])["grid"] == [4, 2])
call("tile_begin", ["T"]); call("tile_paint", ["T", 100, 100, 1, 0, False]); call("tile_paint", ["T", 120, 100, 2, 1, False]); call("tile_end", ["T"])
check("two cells painted", call("tile_info", ["T"])["cells"] == 2)
call("tile_begin", ["T"]); call("tile_paint", ["T", 100, 100, 0, 0, True]); call("tile_end", ["T"]); check("erase", call("tile_info", ["T"])["cells"] == 1)
call("undo"); check("undo erase", call("tile_info", ["T"])["cells"] == 2)
# Two scene tiles of one source side by side: only their alternative number tells them apart.
def shape(tool, x0, x1, scene_tile): return call("tile_shape", ["T", tool, x0, 200, x1, 200, 0, 0, False, 0, scene_tile, 0])
def tile_at(x): return call("tile_shape", ["T", "pick", x, 200, x, 200, 0, 0, False, 0, -1, 0]).get("scene_tile")
shape("line", 40, 60, 1); shape("line", 72, 92, 2); shape("fill", 40, 40, 3)
check("fill stops at another scene tile", [tile_at(40), tile_at(56), tile_at(72), tile_at(88)] == [3, 3, 2, 2])
theme = S + "/project/look.tres"; open(theme, "w").write('[gd_resource type="Theme" format=3]\n\n[resource]\nLabel/font_sizes/font_size = 20\n')
call("theme_load", ["res://look.tres"]); open(theme, "a").write("Button/font_sizes/font_size = 33\n"); call("theme_set", ["res://look.tres", "Label", "font_size", "font_size", 21])
check("a theme changed outside Kiln keeps that change", "font_size = 33" in open(theme).read() and "font_size = 21" in open(theme).read())
check("frames made", call("frames_make", ["A", "res://sheet.png", 4, 2, "walk", 8])["frames"] == 8)
check("frames set fps", call("frames_set", ["A", "walk", "fps", 12])["ok"] and call("frames_info", ["A"])["anims"][0]["fps"] == 12)
call("frames_set", ["A", "walk", "delete", 0]); check("frames delete", call("frames_info", ["A"])["anims"] == [])
check("bus add", call("bus_add", ["Music"])["ok"]); b = call("bus_list")["buses"]; check("bus listed", b[-1]["n"] == "Music" and b[-1]["send"] == "Master")
call("bus_set", [len(b) - 1, "db", -6]); call("bus_set", [len(b) - 1, "fx_add", "AudioEffectReverb"]); b = call("bus_list")["buses"]; check("bus db and effect", b[-1]["db"] == -6 and [f["c"] for f in b[-1]["fx"]] == ["AudioEffectReverb"])
check("master cannot be removed", call("bus_set", [0, "remove", 0])["ok"] is False)
check("bus saved", call("bus_save")["ok"])
call("bus_set", [len(b) - 1, "name", "Songs"]); call("bus_save"); check("bus renamed", call("bus_list")["buses"][-1]["n"] == "Songs")
call("undo"); b = call("bus_list")["buses"]; check("a bus change undoes with its effects", b[-1]["n"] == "Music" and b[-1]["db"] == -6 and [f["c"] for f in b[-1]["fx"]] == ["AudioEffectReverb"])
call("open", ["res://hr.tscn"]); call("open", ["res://c.tscn"]); call("undo"); check("the buses do not undo from a scene opened again", call("bus_list")["buses"][-1]["n"] == "Music")
import time
call("open", ["res://hr.tscn"]); call("play", ["res://hr.tscn"]); time.sleep(2); pump(1)
open(__import__("os").environ["HR_FILE"], "w").write("extends Node\nvar t := 0.0\nfunc _ready():\n\twhile value() == 1:\n\t\tawait get_tree().create_timer(0.1).timeout\n\tprint(\"WAITED\")\nfunc value() -> int:\n\treturn 2\nfunc _process(d):\n\tt += d\n\tif t > 0.4:\n\t\tt = 0.0\n\t\tprint(\"VAL \", value())\n")
call("hot_reload", [["res://hr.gd"]]); time.sleep(2); pump(1)
vals = [l for l in log if l.startswith("VAL")]; check("hot reload changes the running game", bool(vals) and vals[0].endswith("1") and vals[-1].endswith("2"))
check("a waiting function goes on after a reload", "WAITED" in [l.strip() for l in log])
call("play", ["res://pad.tscn"]); time.sleep(1.5); pump(1)
call("joy", ["btn", 0, 0, True]); call("joy", ["axis", 0, 5, 1.0]); time.sleep(1.5); pump(1)
pads = [l for l in log if l.startswith("PAD")]; check("gamepad button and trigger reach the game", bool(pads) and pads[0].startswith("PAD false") and pads[-1].startswith("PAD true"))
PY
HR_FILE="$W/project/hr.gd" KILN_HARNESS_DIR="$W" python3 tools/engine_harness.py "$W/t.py" 2>&1 | grep -E "CHECK|RESULT|LOG:"
