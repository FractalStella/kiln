#!/usr/bin/env bash
# Windowless check of the Stage viewport helpers (grid, selection outline, gizmos, ortho, shading, drop to floor). Needs KILN_GODOT. KILN_STAGE_OUT=dir keeps the screenshots.
set -euo pipefail
cd "$(dirname "$0")/.."
W="$(mktemp -d)"; mkdir -p "$W/project"; cd "$W/project"
OUT="${KILN_STAGE_OUT:-$W/out}"; mkdir -p "$OUT"
printf 'config_version=5\n[application]\nconfig/name="X"\n' > project.godot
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
printf 'extends Node\nfunc _process(_delta):\n\tprint("TICK")\n' > tick.gd
cat > p.tscn <<'TSCN'
[gd_scene load_steps=2 format=3]

[ext_resource type="Script" path="res://tick.gd" id="1"]

[node name="Root" type="Node"]
script = ExtResource("1")
TSCN
"${KILN_GODOT:?set KILN_GODOT}" --headless --path . --import >/dev/null 2>&1 || true
cd - >/dev/null
cat > "$W/t.py" <<PY
import time, json
OUT = "$OUT"
ok = True
def check(name, cond):
    global ok; print("STAGE", name, "PASS" if cond else "FAIL"); ok = ok and cond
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
call("view3", [{"grid": False, "gizmos": False}]); shot("a_plain"); plain = count(bright)
call("view3", [{"grid": True}]); shot("b_grid"); check("floor grid draws", count(bright) > plain + 400)
call("view3", [{"gizmos": True}]); shot("c_gizmos"); check("collider gizmo is green", count(greenish) > 40)
before = count(ember); call("select", [["Cube"]]); shot("d_outline"); check("selection outline is ember", count(ember) > before + 100)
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
call("open", ["res://s.tscn"])
made = call("add_kind", [".", "MeshInstance3D", "Cube2", {"mesh": "new:BoxMesh"}]); check("add_kind makes a part", made.get("path") == "Cube2")
pr = call("props", ["Cube2", []]); check("the cube has a box mesh", any(i.get("n") == "mesh" and "BoxMesh" in i.get("s", "") for i in pr["props"]))
check("properties carry defaults", any(i.get("n") == "position" and i.get("d") == "Vector3(0, 0, 0)" for i in pr["props"]))
shape = call("add_kind", [".", "CollisionShape3D", "Shape2", {"shape": "new:BoxShape3D"}]); pr = call("props", ["Shape2", []])
check("presets make resources", any(i.get("n") == "shape" and "BoxShape3D" in i.get("s", "") for i in pr["props"]))
call("undo"); call("undo"); check("each new part is one undo step", call("props", [".", []]).get("ok") is True and "Cube2" not in json.dumps(call("tree")))
st = call("stats"); check("stats report fps and memory", "fps" in st and st.get("mem", 0) > 0)
def ticks(): return sum(1 for l in log if l.strip() == "TICK")
call("play", ["res://p.tscn"]); pump(1.5); running = ticks(); check("the game runs", running > 3)
call("pause", [True]); pump(0.6); frozen = ticks(); pump(0.8); check("pause freezes the game", ticks() == frozen)
call("step"); pump(0.8); check("step runs exactly one frame", ticks() == frozen + 1)
call("pause", [False]); pump(1.2); check("resume runs again", ticks() > frozen + 4)
call("stop")
print("RESULT", "OK" if ok else "FAILED")
PY
KILN_HARNESS_DIR="$W" python3 tools/engine_harness.py "$W/t.py" 2>&1 | grep -E "STAGE|RESULT|LOG:|Error|error|COUNT" ; echo "shots: $OUT"
