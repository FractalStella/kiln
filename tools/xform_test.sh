#!/usr/bin/env bash
# Windowless check of the transform tools (move/rotate/scale, snapping, local axes, undo, multi, copy/paste, group) in the real engine. Needs KILN_GODOT.
set -euo pipefail
cd "$(dirname "$0")/.."
W="$(mktemp -d)"; mkdir -p "$W/project"; cd "$W/project"
printf 'config_version=5\n[application]\nconfig/name="X"\n' > game.kgame
printf '[gd_scene format=3]\n\n[node name="Root" type="Node2D"]\n\n[node name="S" type="Node2D" parent="."]\nposition = Vector2(100, 50)\n' > a.tscn
printf '[gd_scene format=3]\n\n[node name="Root" type="Node3D"]\n\n[node name="B" type="Node3D" parent="."]\n' > b.tscn
"${KILN_GODOT:?set KILN_GODOT}" --headless --path . --import >/dev/null 2>&1 || true
cd - >/dev/null
cat > "$W/t.py" <<'PY'
import math
def props(p):
    r = call("props", [p, []]); return {i["n"]: i["s"] for i in r["props"] if "n" in i and i["n"] in ("position", "rotation", "scale")}
call("open", ["res://a.tscn"])
call("xbegin", [["S"]]); call("xdrag", ["move", 10, 20]); call("xend"); check("2d move", props("S")["position"] == "Vector2(110, 70)")
call("snap", [{"on": True, "move": 8, "rot": 15, "scale": 0.5}])
call("xbegin", [["S"]]); call("xdrag", ["move", 13, 3]); call("xend"); check("2d snapped move", props("S")["position"] == "Vector2(120, 72)")
call("xbegin", [["S"]]); call("xdrag", ["rotate", 0.5]); call("xend"); check("2d snapped rotate", props("S")["rotation"].startswith("0.5235"))
call("xbegin", [["S"]]); call("xdrag", ["scale", 2.2, 1.0]); call("xend"); check("2d snapped scale", props("S")["scale"] == "Vector2(2, 1)")
for _ in range(4): call("undo")
call("xbegin", [["S"]]); call("xdrag", ["scale", 0.1, -0.1]); call("xend"); check("2d scale never gets to zero", props("S")["scale"] == "Vector2(0.001, -0.001)")
call("undo"); check("2d undo", props("S")["position"] == "Vector2(100, 50)" and props("S")["scale"] == "Vector2(1, 1)")
call("snap", [{"on": False}]); call("add", [".", "Node2D", "T"])
call("xbegin", [["S", "T"]]); call("xdrag", ["move", 5, 7]); call("xend"); check("multi move", props("T")["position"] == "Vector2(5, 7)" and props("S")["position"] == "Vector2(105, 57)")
check("copy", call("copy", [["S"]])["count"] == 1); check("paste", call("paste", ["T"])["paths"] == ["T/S"])
inner = props("T/S")["position"]
call("xbegin", [["T", "T/S"]]); call("xdrag", ["move", 10, 0]); call("xend"); check("a node picked with the one that holds it moves once", props("T")["position"] == "Vector2(15, 7)" and props("T/S")["position"] == inner)
call("undo")
check("group", call("group", [["S", "T"]])["path"] == "Group")
check("ungroup", call("ungroup", ["Group"])["ok"] and len(call("pick_rect", [0, 0, 1200, 800])["paths"]) >= 2)
check("pick_rect", len(call("pick_rect", [0, 0, 1200, 800])["paths"]) >= 2)
call("open", ["res://b.tscn"]); call("snap", [{"on": False, "local": False}])
call("xbegin", [["B"]]); call("xdrag", ["move", 0, 2.3]); call("xend"); check("3d move", props("B")["position"] == "Vector3(2.3, 0, 0)")
call("snap", [{"on": True, "move": 0.5}]); call("xbegin", [["B"]]); call("xdrag", ["move", 1, 1.3]); call("xend"); check("3d snapped move", props("B")["position"] == "Vector3(2.3, 1.5, 0)")
call("snap", [{"on": False, "local": True}]); call("xbegin", [["B"]]); call("xdrag", ["rotate", 1, math.pi / 2]); call("xend"); check("3d rotate", props("B")["rotation"].startswith("Vector3(0, 1.57"))
call("xbegin", [["B"]]); call("xdrag", ["move", 0, 1.0]); call("xend"); check("3d local move follows the turn", props("B")["position"] == "Vector3(2.3, 1.5, -1)")
call("xbegin", [["B"]]); call("xdrag", ["scale", 2, 3.0]); call("xend"); check("3d scale", props("B")["scale"] == "Vector3(1, 1, 3)")
PY
KILN_HARNESS_DIR="$W" python3 tools/engine_harness.py "$W/t.py" 2>&1 | grep -E "CHECK|RESULT|LOG:"
