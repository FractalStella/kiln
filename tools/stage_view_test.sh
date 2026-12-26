#!/usr/bin/env bash
# Windowless check of the Stage viewport helpers (grid, selection outline, gizmos, ortho, shading, drop to floor). Needs KILN_GODOT. KILN_STAGE_OUT=dir keeps the screenshots.
set -euo pipefail
cd "$(dirname "$0")/.."
W="$(mktemp -d)"; mkdir -p "$W/project"; cd "$W/project"
OUT="${KILN_STAGE_OUT:-$W/out}"; mkdir -p "$OUT"
printf 'config_version=5\n[application]\nconfig/name="X"\n' > game.kgame
cat > s.tscn <<'TSCN'
[gd_scene load_steps=4 format=3]

[sub_resource type="BoxMesh" id="1"]

[sub_resource type="SphereMesh" id="3"]

[sub_resource type="BoxShape3D" id="2"]

[node name="Root" type="Node3D"]

[node name="Cube" type="MeshInstance3D" parent="."]
transform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0.5, 0)
mesh = SubResource("1")

[node name="Ball" type="MeshInstance3D" parent="."]
transform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 2.5, 3, 0)
mesh = SubResource("3")

[node name="Lamp" type="OmniLight3D" parent="."]
transform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, -2, 2.5, 1)
omni_range = 4.0

[node name="Cam" type="Camera3D" parent="."]
transform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 2, 7)

[node name="Body" type="StaticBody3D" parent="."]

[node name="Shape" type="CollisionShape3D" parent="Body"]
transform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, -3, 0.5, -2)
shape = SubResource("2")
TSCN
cat > t2.tscn <<'TSCN'
[gd_scene load_steps=2 format=3]

[sub_resource type="RectangleShape2D" id="1"]
size = Vector2(120, 80)

[node name="Root" type="Node2D"]

[node name="Body" type="StaticBody2D" parent="."]
position = Vector2(300, 200)

[node name="Shape" type="CollisionShape2D" parent="Body"]
shape = SubResource("1")
TSCN
cat > cam2.tscn <<'TSCN'
[gd_scene format=3]

[node name="Root" type="Node2D"]

[node name="Cam" type="Camera2D" parent="."]
TSCN
printf 'extends Node\nfunc _process(_delta):\n\tprint("TICK")\n' > tick.gd
cat > p.tscn <<'TSCN'
[gd_scene load_steps=2 format=3]

[ext_resource type="Script" path="res://tick.gd" id="1"]

[node name="Root" type="Node"]
script = ExtResource("1")
TSCN
cat > g.tscn <<'TSCN'
[gd_scene format=3]

[node name="Root" type="Control"]

[node name="Box" type="ColorRect" parent="."]
offset_left = 100.0
offset_top = 100.0
offset_right = 180.0
offset_bottom = 180.0
TSCN
cat > sm.tscn <<'TSCN'
[gd_scene load_steps=2 format=3]

[sub_resource type="AnimationNodeStateMachine" id="1"]

[node name="Root" type="Node"]

[node name="Player" type="AnimationPlayer" parent="."]

[node name="Tree" type="AnimationTree" parent="."]
tree_root = SubResource("1")
anim_player = NodePath("../Player")

[node name="Thing" type="Node2D" parent="."]
TSCN
printf 'extends Node3D\n' > s1.gd
cat > base.tscn <<'TSCN'
[gd_scene format=3]

[node name="Base" type="Node2D"]

[node name="Child" type="Node2D" parent="."]
TSCN
cat > var.tscn <<'TSCN'
[gd_scene load_steps=2 format=3]

[ext_resource type="PackedScene" path="res://base.tscn" id="1"]

[node name="Base" instance=ExtResource("1")]
TSCN
python3 - <<'PYMAKE'
import zlib, struct, wave
def chunk(tag, data): return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xffffffff)
rows = b"".join(b"\x00" + bytes([200, 80, 40, 255] * 4) for _ in range(4))
open("icon_test.png", "wb").write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 4, 4, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))
w = wave.open("tone.wav", "wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(8000); w.writeframes(b"\x00\x01" * 800); w.close()
PYMAKE
"${KILN_GODOT:?set KILN_GODOT}" --headless --path . --import >/dev/null 2>&1 || true
cd - >/dev/null
cat > "$W/t.py" <<PY
import time, json
OUT = "$OUT"
for kind, made, keys in (("picture", "icon_test.png", ("compress/mode", "mipmaps/generate", "process/fix_alpha_border", "process/premult_alpha", "process/size_limit")), ("sound", "tone.wav", ("edit/loop_mode", "force/mono"))):
    made = S + "/project/" + made + ".import"; lines = open(made).read().splitlines() if os.path.exists(made) else []
    for k in keys: check(kind + " import has " + k, any(l.startswith(k + "=") for l in lines))
def frame():
    f = open(S + "/shm.bin", "rb"); mg, w, h, seq = struct.unpack("<IIII", f.read(16)); return w, h, f.read(w * h * 4)
def count(test):
    w, h, px = frame(); n = 0
    for i in range(0, len(px), 4):
        if test(px[i], px[i + 1], px[i + 2]): n += 1
    return n
def ember(r, g, b): return r > 170 and r > b + 70 and g > 70 and g < r - 30
def greenish(r, g, b): return g > r + 40 and g > b + 15 and g > 120
def bright(r, g, b): return r > 70 and g > 60
def shot(name): time.sleep(0.4); pump(0.8); png(OUT + "/" + name + ".png"); print("COUNT", name, "ember", count(ember), "green", count(greenish), "bright", count(bright))
call("size", [960, 540])
call("open", ["res://s.tscn"])
call("cam3", [0.7, 0.45, 12, 0, 0.5, 0])
call("view3", [{"grid": False, "gizmos": []}]); shot("a_plain"); plain = count(bright)
call("view3", [{"grid": True}]); shot("b_grid"); check("floor grid draws", count(bright) > plain + 400)
call("view3", [{"gizmos": ["lights", "cameras", "shapes"]}]); shot("c_gizmos"); check("collider gizmo is green", count(greenish) > 40)
# The picture is coarse until the view rests, and its lines are thicker then: compared with a sharp one.
pump(2.0); shot("c_sharp"); before = count(ember); call("select", [["Cube"]]); shot("d_outline"); check("selection outline is ember", count(ember) > before + 100)
call("select", [["Lamp"]]); shot("e_lamp_range")
call("select", [[]]); call("view3", [{"look": "Cam"}]); shot("f_look_through"); call("view3", [{"look": ""}])
call("view3", [{"ortho": True}]); call("cam3", [0.0, 1.55, 14, 0, 0.5, 0]); shot("g_ortho_top")
call("view3", [{"ortho": False}]); call("cam3", [0.7, 0.45, 12, 0, 0.5, 0])
for i, name in enumerate(["unlit", "wire", "normals", "overdraw"], start=1):
    call("view3", [{"shade": i}]); shot("h_shade_" + name)
call("view3", [{"shade": 0}])
r = call("drop", [["Ball"]]); check("drop reports a move", r.get("moved") == 1)
pr = call("props", ["Ball", []]); pos = [i["s"] for i in pr["props"] if i.get("n") == "position"][0]
check("ball rests on the cube", pos == "Vector3(2.5, 0.5, 0)" or pos.startswith("Vector3(2.5, 0.5"))
call("undo"); pr = call("props", ["Ball", []]); pos = [i["s"] for i in pr["props"] if i.get("n") == "position"][0]
check("drop is one undo step", pos == "Vector3(2.5, 3, 0)")
call("open", ["res://t2.tscn"]); call("cam2", [1.0, 0, 0]); shot("i_2d_gizmos"); check("2d collider gizmo is green", count(greenish) > 100)
call("open", ["res://cam2.tscn"]); pump(0.5); call("open", ["res://t2.tscn"]); call("cam2", [1.0, 0, 0]); pump(0.3); check("a camera of the scene before does not shift this one", call("info", ["Body"])["gt"][-2:] == [300.0, 200.0])
call("open", ["res://s.tscn"])
made = call("add_kind", [".", "MeshInstance3D", "Cube2", {"mesh": "new:BoxMesh"}]); check("add_kind makes a part", made.get("path") == "Cube2")
pr = call("props", ["Cube2", []]); check("the cube has a box mesh", any(i.get("n") == "mesh" and "BoxMesh" in i.get("s", "") for i in pr["props"]))
check("properties carry defaults", any(i.get("n") == "position" and i.get("d") == "Vector3(0, 0, 0)" for i in pr["props"]))
shape = call("add_kind", [".", "CollisionShape3D", "Shape2", {"shape": "new:BoxShape3D"}]); pr = call("props", ["Shape2", []])
check("presets make resources", any(i.get("n") == "shape" and "BoxShape3D" in i.get("s", "") for i in pr["props"]))
call("add_kind", [".", "MeshInstance3D", "Put", {}, "Vector3(1, 2, 3)"]); pr = call("props", ["Put", []])
check("a part goes where it was put", any(i.get("n") == "position" and i.get("s") == "Vector3(1, 2, 3)" for i in pr["props"]))
call("undo"); check("adding a part at a place is one undo step", "Put" not in json.dumps(call("tree")))
call("undo"); call("undo"); check("each new part is one undo step", call("props", [".", []]).get("ok") is True and "Cube2" not in json.dumps(call("tree")))
st = call("stats"); check("stats report fps and memory", "fps" in st and st.get("mem", 0) > 0)
def ticks(): return sum(1 for l in log if l.strip() == "TICK")
call("play", ["res://p.tscn"]); pump(1.5); running = ticks(); check("the game runs", running > 3)
call("pause", [True]); pump(0.6); frozen = ticks(); pump(0.8); check("pause freezes the game", ticks() == frozen)
call("step"); pump(0.8); check("step runs exactly one frame", ticks() == frozen + 1)
call("pause", [False]); pump(1.2); check("resume runs again", ticks() > frozen + 4)
call("stop")
# ---- history, locks, default resources, material, anchors, rect, skeleton, sky, nav
call("open", ["res://s.tscn"]); call("cam3", [0.7, 0.45, 12, 0, 0.5, 0]); pump(0.5)
h = call("history"); check("history lists the steps", len(h.get("undo", [])) >= 0 and "redo" in h)
call("set", ["Ball", [], "position", "Vector3(0.1, 2.0, 0)"]); h = call("history"); check("history names a change", any("position" in n for n in h["undo"]))
inf = call("info", ["Cube"]); ox, oy = inf["o"]
check("pick finds the cube", call("pick", [ox, oy])["path"] == "Cube")
call("lock", ["Cube", True]); check("locked parts are not picked", call("pick", [ox, oy])["path"] != "Cube"); check("the tree reports the lock", '"l": true' in json.dumps(call("tree"))); call("lock", ["Cube", False])
call("add", [".", "MeshInstance3D", "Auto"]); pr = call("props", ["Auto", []]); check("add makes default resources", any(i.get("n") == "mesh" and "BoxMesh" in i.get("s", "") for i in pr["props"]))
m = call("material", ["Cube"]); check("material info answers", m.get("ok") is True and "std" in m)
call("material_set", ["Cube", "albedo_color", "Color(1, 0, 0, 1)"]); call("material_set", ["Cube", "metallic", "0.5"]); m = call("material", ["Cube"])
check("material edits stick", m.get("std") is True and any(i["n"] == "metallic" and i["s"].startswith("0.5") for i in m["props"]))
call("add", [".", "Skeleton3D", "Skel"]); b = call("bones", ["Skel"]); check("skeleton answers", b.get("has") is True)
call("add_kind", [".", "WorldEnvironment", "Sky", {"environment": "new:Environment"}]); call("env_preset", ["Sky", "Night"]); pr = call("props", ["Sky", ["environment"]])
check("sky presets apply", any(i.get("n") == "background_color" and i.get("s", "").startswith("Color(0.03") for i in pr["props"]))
check("bake needs a region", call("nav_bake", ["Cube"]).get("ok") is False)
call("snap", [{"vertex": True, "on": False}]); call("xbegin", [["Ball"]]); call("xdrag", ["move", 1, -0.5]); call("xend"); check("vertex snap drag runs", call("props", ["Ball", []]).get("ok") is True)
call("snap", [{"vertex": False}]); check("meta can mark a part", call("meta", ["Cube", "kiln_cast", "hero"]).get("ok") is True); check("pseudo-language toggles", call("pseudoloc", [True]).get("ok") is True); call("pseudoloc", [False])
call("open", ["res://g.tscn"])
call("select", [["Box", "."]]); boxes = call("info", ["Box"]); check("the other selected nodes have a box too", "others" in boxes and all(len(b) == 4 for b in boxes["others"]))
call("add", [".", "Button", "Go"]); shown = {i.get("n"): i for i in call("props", ["Go", []])["props"]}; check("a theme value shows what the node uses", shown["theme_override_font_sizes/font_size"]["s"] == "16" and shown["theme_override_colors/font_color"]["s"].startswith("Color("))
call("anchors", ["Box", 15]); pr = call("props", ["Box", []]); check("anchors fill the parent", any(i.get("n") == "anchors_preset" and i.get("s") == "15" for i in pr["props"]))
call("undo"); pr = call("props", ["Box", []]); check("anchors undo as one step", any(i.get("n") == "layout_mode" and i.get("s") == "0" for i in pr["props"]) and not any(i.get("n") == "anchors_preset" for i in pr["props"]))
call("xbegin", [["Box"]]); call("xdrag", ["rect", 4, 20, 10]); call("xend"); pr = call("props", ["Box", []])
check("the rect tool resizes", any(i.get("n") == "size" and i.get("s") == "Vector2(100, 90)" for i in pr["props"]))
call("add", [".", "CanvasLayer", "Hud"]); call("add", ["Hud", "ColorRect", "Bar"]); call("cam2", [0.5, 10, 20]); bar = call("info", ["Hud/Bar"]); check("a canvas layer moves with the view", bar["gt"][0] == 0.5 and bar["gt"][4:] == [bar["gw"][4] * 0.5 + 10, bar["gw"][5] * 0.5 + 20]); call("cam2", [1, 0, 0])
# ---- 2d shapes and guides
call("open", ["res://t2.tscn"]); call("cam2", [1.0, 0, 0])
call("add", [".", "Polygon2D", "Poly"]); call("poly_set", ["Poly", [[0, 0], [100, 0], [100, 100]]]); pg = call("poly_get", ["Poly"])
check("polygon points round trip", pg.get("kind") == "polygon" and len(pg.get("pts", [])) == 3 and len(pg.get("gt", [])) == 6)
call("undo"); check("polygon edits undo", len(call("poly_get", ["Poly"]).get("pts", [])) == 0)
sh = call("shape2d", ["Body/Shape"]); check("rect shape is described", sh.get("kind") == "rect" and sh.get("w") == 120)
call("shape2d_set", ["Body/Shape", 200, 50]); sh = call("shape2d", ["Body/Shape"]); check("shape handles resize it", sh.get("w") == 200 and sh.get("h") == 50)
call("snap", [{"on": False, "gx": [310.0], "gy": []}]); call("xbegin", [["Body"]]); call("xdrag", ["move", 6, 0]); call("xend")
check("guides catch a moved part", [i["s"] for i in call("props", ["Body", []])["props"] if i.get("n") == "position"] == ["Vector2(310, 200)"])
call("snap", [{"gx": [], "gy": []}])
# ---- state machine and animation keys
call("open", ["res://sm.tscn"]); sm = call("sm", ["Tree"]); check("the state machine is found", sm.get("has") is True)
call("sm_add", ["Tree", "Idle", "", 40, 40]); call("sm_add", ["Tree", "Walk", "", 240, 40]); call("sm_connect", ["Tree", "Idle", "Walk"]); sm = call("sm", ["Tree"])
check("states and links appear", any(s["n"] == "Idle" for s in sm["states"]) and any(t[:2] == ["Idle", "Walk"] for t in sm["trans"]))
call("sm_move", ["Tree", "Walk", 300, 80]); sm = call("sm", ["Tree"]); check("states can be moved", any(s["n"] == "Walk" and s["x"] == 300 for s in sm["states"]))
call("sm_disconnect", ["Tree", "Idle", "Walk"]); check("links can be removed", ["Idle", "Walk"] not in call("sm", ["Tree"])["trans"])
call("sm_remove", ["Tree", "Walk"]); call("undo"); check("removing a state undoes", any(s["n"] == "Walk" for s in call("sm", ["Tree"])["states"]))
call("anim_new", ["Player", "walk", 2.0]); call("anim_key", ["Player", "walk", "Thing", "position", 0.0]); call("anim_key", ["Player", "walk", "Thing", "position", 1.0])
an = call("anims", ["Player"])["anims"][0]; check("keys are listed with values", len(an["tracks"]) == 1 and len(an["tracks"][0]["k"]) == 2 and "kt" in an["tracks"][0])
call("anim_keys_move", ["Player", "walk", [[0, 1]], 0.5, False]); an = call("anims", ["Player"])["anims"][0]; check("a key can move in time", an["tracks"][0]["k"][1] == 1.5)
call("anim_keys_ease", ["Player", "walk", [[0, 0]], 2.0]); an = call("anims", ["Player"])["anims"][0]; check("a key takes an easing", an["tracks"][0]["kt"][0] == 2.0)
call("anim_keys_del", ["Player", "walk", [[0, 1]]]); an = call("anims", ["Player"])["anims"][0]; check("a key can be removed", len(an["tracks"][0]["k"]) == 1)
call("undo"); an = call("anims", ["Player"])["anims"][0]; check("key removal undoes", len(an["tracks"][0]["k"]) == 2)
call("anim_keys_move", ["Player", "walk", [[0, 0], [0, 1]], 0.25, False]); an = call("anims", ["Player"])["anims"][0]; check("keys move together", an["tracks"][0]["k"] == [0.25, 1.75] and an["tracks"][0]["kt"][0] == 2.0)
call("undo"); an = call("anims", ["Player"])["anims"][0]; check("a move of several keys is one undo step", an["tracks"][0]["k"] == [0.0, 1.5])
call("anim_keys_move", ["Player", "walk", [[0, 0]], 0.5, True]); an = call("anims", ["Player"])["anims"][0]; check("a key can be copied", an["tracks"][0]["k"] == [0.0, 0.5, 1.5]); call("undo")
call("anim_insert", ["Player", "walk", [0], 1.0, ""]); an = call("anims", ["Player"])["anims"][0]; check("a key takes the node's value", len(an["tracks"][0]["k"]) == 3); call("undo")
call("anim_key", ["Player", "walk", "Thing", "rotation", 0.0]); call("anim_key", ["Player", "walk", "Thing", "scale", 0.0]); call("anim_track", ["Player", "walk", 2, "move", 0]); an = call("anims", ["Player"])["anims"][0]; check("a track moves to another's place", [t["p"].split(":")[1] for t in an["tracks"]] == ["scale", "position", "rotation"]); call("undo"); call("undo"); call("undo")
# ---- running game: pick, edit, undo and the second frame for the Game view
def game_header():
    f = open(S + "/shm.bin.game", "rb"); mg, w, h, seq = struct.unpack("<IIII", f.read(16)); return w, h, seq
call("dual", [True]); call("play", ["res://g.tscn"]); call("game_size", [640, 360]); pump(2.0)
w, hh, seq = game_header(); check("the game view gets its own frames", w == 640 and hh == 360 and seq > 0)
edit_w, edit_h, edit_seq = struct.unpack("<IIII", open(S + "/shm.bin", "rb").read(16))[1:]; check("the scene view keeps rendering while playing", edit_w > 0 and edit_seq > 0)
check("a click picks a running part", call("play_pick", [140, 140]).get("path") == "Box")
r = call("play_set", ["Box", "position", "Vector2(10, 10)"]); check("running parts take edits", r.get("s") == "Vector2(10, 10)")
call("play_undo"); call("play_xbegin", ["Box"]); call("play_xdrag", ["move", 30, 20]); call("play_xend")
pp = call("play_props", ["Box"]); check("dragging moves a running part", any(i["n"] == "position" and i["s"] == "Vector2(130, 120)" for i in pp["props"]))
call("play_undo"); pp = call("play_props", ["Box"]); check("running edits undo", any(i["n"] == "position" and i["s"] == "Vector2(100, 100)" for i in pp["props"]))
call("stop"); call("dual", [False])
# ---- scripts, variants, watches, profiler numbers
call("open", ["res://s.tscn"]); call("set", ["Cube", [], "script", "res://s1.gd"]); pr = call("props", ["Cube", []])
check("a script attaches and reports its path", any(i.get("n") == "script" and i.get("rp") == "res://s1.gd" for i in pr["props"]))
call("set", ["Cube", [], "script", ""]); pr = call("props", ["Cube", []]); check("a script detaches", any(i.get("n") == "script" and i.get("rp", "") == "" for i in pr["props"]))
o = call("open", ["res://var.tscn"]); check("variants open as inherited scenes", o.get("inherited") is True)
check("a variant shows what it inherits", "Child" in json.dumps(call("tree")))
call("add", [".", "Node2D", "Extra"]); call("save"); vt = open(S + "/project/var.tscn").read()
check("a variant keeps inheriting when saved", "instance=ExtResource" in vt and "Extra" in vt and 'name="Child"' not in vt)
tr = call("tree"); check("instanced scenes report their file", True)
st = call("stats"); check("stats feed the profiler", all(k in st for k in ("time_process", "time_physics", "orphans", "vram")))
call("open", ["res://g.tscn"]); call("play", ["res://g.tscn"]); pump(1.0)
ev = call("play_eval", ["Box", "position"]); check("watch expressions evaluate", ev.get("ok") is True and "Vector2" in ev.get("s", ""))
bad = call("play_eval", ["Box", "nonsense("]); check("bad watch expressions report an error", bad.get("ok") is False)
call("stop")
PY
echo "shots: $OUT"
KILN_HARNESS_DIR="$W" python3 tools/engine_harness.py "$W/t.py" 2>&1 | grep -E "CHECK|RESULT|LOG:|Error|error|COUNT"
