#!/usr/bin/env bash
# Windowless check that changes in Forge can be undone in one step, and that undoing back to the saved scene leaves nothing to save; also that a scene waits for its new pictures. Needs KILN_GODOT.
set -euo pipefail
cd "$(dirname "$0")/.."
W="$(mktemp -d)"; mkdir -p "$W/project"; cd "$W/project"
printf 'config_version=5\n[application]\nconfig/name="X"\n' > game.kgame
python3 - <<'PY'
from PIL import Image
Image.new("RGBA", (64, 32), (200, 100, 50, 255)).save("sheet.png")
PY
printf 'v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n' > crate.obj
cat > part.tscn <<'TSCN'
[gd_scene format=3]

[node name="Part" type="Node2D"]

[node name="Own" type="Node2D" parent="."]

[node name="Deep" type="Node2D" parent="Own"]
TSCN
cat > placed.tscn <<'TSCN'
[gd_scene format=3]

[ext_resource type="PackedScene" path="res://part.tscn" id="1"]

[node name="Root" type="Node2D"]

[node name="Holder" type="Node2D" parent="."]

[node name="Part" parent="Holder" instance=ExtResource("1")]

[node name="Mine" type="Node2D" parent="Holder/Part"]
position = Vector2(3, 4)

[node name="Other" type="Node2D" parent="."]
TSCN
cat > leaf.tscn <<'TSCN'
[gd_scene format=3]

[node name="Leaf" type="Node2D"]
TSCN
cat > outer.tscn <<'TSCN'
[gd_scene format=3]

[ext_resource type="PackedScene" path="res://placed.tscn" id="1"]
[ext_resource type="PackedScene" path="res://leaf.tscn" id="2"]

[node name="Outer" type="Node2D"]

[node name="Placed" parent="." instance=ExtResource("1")]

[node name="Leaf" parent="." instance=ExtResource("2")]
TSCN
cat > camera.tscn <<'TSCN'
[gd_scene format=3]

[node name="Root" type="Node2D"]

[node name="Camera" type="Camera2D" parent="."]
position = Vector2(900, 700)

[node name="Box" type="Node2D" parent="."]
position = Vector2(300, 200)

[node name="Far" type="Parallax2D" parent="."]
scroll_scale = Vector2(0.5, 0.5)

[node name="Hill" type="Node2D" parent="Far"]
position = Vector2(600, 400)

[node name="Old" type="ParallaxBackground" parent="."]
scroll_offset = Vector2(20, 0)
TSCN
sed '/Camera/,/^$/d' camera.tscn > no_camera.tscn
cat > screen.tscn <<'TSCN'
[gd_scene format=3]

[node name="Root" type="Control"]
layout_mode = 3
anchors_preset = 0

[node name="Box" type="VBoxContainer" parent="."]
layout_mode = 0
offset_right = 200.0
offset_bottom = 200.0

[node name="Icon" type="Control" parent="Box"]
layout_mode = 2

[node name="Icon" type="Control" parent="."]
layout_mode = 0
anchor_right = 1.0
anchor_bottom = 1.0
offset_left = 300.0
offset_top = 90.0
grow_horizontal = 2

[node name="Holder" type="Control" parent="."]
layout_mode = 0
offset_left = 40.0
offset_top = 30.0

[node name="100%" type="Control" parent="."]
layout_mode = 0

[node name="Badge" type="Control" parent="Holder"]
layout_mode = 0
anchor_right = 1.0
offset_left = 5.0
offset_bottom = 12.0
TSCN
cat > based.tscn <<'TSCN'
[gd_scene format=3]

[ext_resource type="PackedScene" path="res://part.tscn" id="1"]

[node name="Part" instance=ExtResource("1")]

[node name="Extra" type="Node2D" parent="."]

[node name="Added" type="Node2D" parent="Own"]
TSCN
cat > flat.tscn <<'TSCN'
[gd_scene format=3]

[sub_resource type="CapsuleShape2D" id="1"]
radius = 10.0
height = 60.0

[sub_resource type="Gradient" id="2"]
offsets = PackedFloat32Array(0, 1)
colors = PackedColorArray(1, 0, 0, 1, 0, 0, 1, 1)

[sub_resource type="Curve" id="3"]
_data = [Vector2(0, 0), 0.0, 0.0, 0, 0, Vector2(1, 1), 0.0, 0.0, 0, 0]
point_count = 2

[sub_resource type="AnimationNodeAnimation" id="4"]

[sub_resource type="AnimationNodeStateMachine" id="5"]

[node name="Root" type="Node2D"]

[node name="Sprite" type="AnimatedSprite2D" parent="."]

[node name="Shape" type="CollisionShape2D" parent="."]
shape = SubResource("1")

[node name="Line" type="Line2D" parent="."]
gradient = SubResource("2")
width_curve = SubResource("3")

[node name="Holder" type="Node2D" parent="."]
position = Vector2(300, 200)
rotation = 0.5

[node name="Box" type="ColorRect" parent="Holder"]
offset_left = -40.0
offset_top = -40.0
offset_right = 40.0
offset_bottom = 40.0

[node name="Arm" type="Node2D" parent="."]
position = Vector2(100, 50)

[node name="Hand" type="Node2D" parent="."]
position = Vector2(140, 50)

[node name="Player" type="AnimationPlayer" parent="."]

[node name="Tree" type="AnimationTree" parent="."]
tree_root = SubResource("5")
anim_player = NodePath("../Player")
TSCN
cat > deep.tscn <<'TSCN'
[gd_scene format=3]

[sub_resource type="Curve3D" id="1"]
_data = {
"points": PackedVector3Array(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0),
"tilts": PackedFloat32Array(0, 0.7, 0)
}
point_count = 3

[sub_resource type="BoxMesh" id="2"]

[sub_resource type="NavigationMesh" id="3"]

[sub_resource type="Environment" id="4"]
ssao_enabled = true
glow_enabled = true

[node name="Root" type="Node3D"]

[node name="Path" type="Path3D" parent="."]
curve = SubResource("1")

[node name="Grid" type="GridMap" parent="."]

[node name="Region" type="NavigationRegion3D" parent="."]
navigation_mesh = SubResource("3")

[node name="Floor" type="MeshInstance3D" parent="Region"]
transform = Transform3D(8, 0, 0, 0, 0.1, 0, 0, 0, 8, 0, -1, 0)
mesh = SubResource("2")

[node name="Hidden" type="Node3D" parent="."]
visible = false

[node name="Inside" type="MeshInstance3D" parent="Hidden"]
mesh = SubResource("2")

[node name="Sky" type="WorldEnvironment" parent="."]
environment = SubResource("4")
TSCN
"${KILN_GODOT:?set KILN_GODOT}" --headless --path . --import >/dev/null 2>&1 || true
cd - >/dev/null
cat > "$W/t.py" <<'PY'
import re
def prop(path, name, sub=[]):
    return next((i["s"] for i in call("props", [path, sub])["props"] if i.get("n") == name), None) if call("props", [path, sub]).get("ok") else None
def dirty(): return call("snap", [{}])["dirty"]
def saved(path):
    # A node as it would be saved now, for what the inspector does not show.
    call("save_branch", [path, "res://look.tscn"]); text = open(S + "/project/look.tscn").read()
    return re.sub(r'(id=|unique_id=|Resource\()("[^"]*"|[0-9]+)', r"\1", text)
def undoes(name, look, *calls):
    # The calls change what `look` shows, as one step; one undo brings it back and leaves the saved scene, one redo does it again.
    call("save"); was = look(); steps = len(call("history")["undo"]); replies = [call(m, a) for m, a in calls]; now = look()
    check(name + " changes it", now != was and all(r.get("ok") for r in replies))
    check(name + " is one step", len(call("history")["undo"]) == steps + 1 and dirty())
    call("undo"); check(name + " undoes", look() == was)
    check(name + " leaves nothing to save after undo", not dirty())
    call("redo"); check(name + " redoes", look() == now and dirty())
    return now

# The camera of a scene does not move Forge's own view, here or in the scene opened after it.
for file in ("camera", "no_camera"):
    call("open", ["res://" + file + ".tscn"]); pump(0.5); cam = call("frame_all")["cam2"]; pump(0.5)
    check("the view of " + file + " is Forge's own", call("pick", [cam["ox"] + cam["zoom"] * 300, cam["oy"] + cam["zoom"] * 200])["path"] == "Box")
    check("a parallax layer of " + file + " is where the scene has it", call("pick", [cam["ox"] + cam["zoom"] * 600, cam["oy"] + cam["zoom"] * 400])["path"] == "Far/Hill")
    call("save"); text = open(S + "/project/" + file + ".tscn").read(); check("saving " + file + " leaves its parallax layers", "screen_offset" not in text and "scroll_offset = Vector2(20, 0)" in text)
call("open", ["res://no_camera.tscn"]); call("add", [".", "Camera2D", ""]); pump(0.3); call("set", ["Camera2D", "position", "Vector2(500, 90)"]); pump(0.3); call("save")
check("nor does a new camera move them", "Camera2D" in open(S + "/project/no_camera.tscn").read() and "screen_offset" not in open(S + "/project/no_camera.tscn").read())
call("cam2", [1, 0, 0])

# What a placed scene or the base of an inherited scene brings stays where it is: the file could not say that it is gone.
def stays(what, path):
    for m, a in (("delete", [path]), ("rename", [path, "Zed"]), ("reparent", [path, "."]), ("drop_into", [path, 5, 5]), ("nudge", [path, 1]), ("move", [path, 0]), ("group", [[path]]), ("ungroup", [path]), ("make_bones", [[path]]), ("change_type", [path, "Sprite2D"])):
        r = call(m, a)
        check(m + " leaves " + what, not r.get("ok") and "comes from part.tscn" in r.get("err", "") and "live" not in r and not dirty())
    check("no question before deleting " + what, not call("can_delete", [path]).get("ok"))
call("open", ["res://placed.tscn"]); call("editable", ["Holder/Part", True]); call("save")
stays("a part of a placed scene", "Holder/Part/Own")
stays("a deep part of a placed scene", "Holder/Part/Own/Deep")
check("a placed scene with parts cannot change its type", "Unlink" in call("change_type", ["Holder/Part", "Sprite2D"]).get("err", "") and not dirty())
for m, a in (("rename", ["Holder/Part/Mine", "Yours"]), ("delete", ["Holder/Part/Yours"]), ("rename", ["Holder/Part", "Piece"]), ("delete", ["Holder/Piece"])):
    check(m + " works on the scene's own " + a[0], call(m, a).get("ok"))
# What a running game is told to do as well.
call("open", ["res://placed.tscn"])
for m, a, told in (("rename", ["Other", "Last"], ["reparent", ["Other", ".", 1, "Last"]]), ("dup", ["Last"], ["dup", ["Last", "Last2", 2]]), ("reparent", ["Last2", "Holder"], ["reparent", ["Last2", "Holder", 1, "Last2"]]), ("delete", ["Holder/Last2"], ["delete", ["Holder/Last2"]])):
    check(m + " tells a running game", call(m, a).get("live") == told)
call("copy", [["Holder"]]); call("copy", [["Gone"]]); check("copying a node that is gone keeps what was copied", call("paste", ["."]).get("ok") and call("props", ["Holder2", []]).get("ok"))
check("a second delete of the same node is quiet", call("delete", ["Holder2"]).get("live") and call("delete", ["Holder2"]).get("ok"))
call("open", ["res://outer.tscn"]); call("editable", ["Placed", True]); call("save")
check("a placed scene in a placed scene cannot be unlinked", "comes from placed.tscn" in call("make_local", ["Placed/Holder/Part"]).get("err", "") and not dirty())
check("nor is it put back as another scene", "not put back" in call("save_branch", ["Placed/Holder/Part", "res://branch.tscn", True]).get("err", "") and not dirty())
call("add", ["Leaf", "Node2D", "Mine"]); check("a placed scene without parts can change its type", call("change_type", ["Leaf", "Sprite2D"]).get("ok"))
call("open", ["res://based.tscn"]); call("save")
stays("a node of the base scene", "Own"); stays("a deep node of the base scene", "Own/Deep")
for path in ("Extra", "Own/Added"):
    check("the inherited scene's own " + path + " can be deleted", call("delete", [path]).get("ok"))

# A node that was put under a placed scene belongs to the open scene: it is kept wherever the placed scene goes.
call("open", ["res://placed.tscn"])
mine = lambda: re.findall(r'\[node name="Mine"[^\]]* parent="([^"]*)"', saved("."))
check("a node under a placed scene is saved with its scene", mine() == ["Holder/Part"])
for name, wanted, step in [
    ("copying the placed scene", ["Holder/Part", "Holder/Part2"], ("dup", ["Holder/Part"])),
    ("copying what holds it", ["Holder/Part", "Holder2/Part"], ("dup", ["Holder"])),
    ("moving it", ["Other/Part"], ("reparent", ["Holder/Part", "Other"])),
    ("moving what holds it", ["Other/Holder/Part"], ("reparent", ["Holder", "Other"])),
    ("grouping it", ["Group/Holder/Part"], ("group", [["Holder"]])),
    ("deleting something else", ["Holder/Part"], ("delete", ["Other"])),
]:
    now = undoes(name, lambda: (mine(), saved(".")), step); check(name + " keeps the node under it", sorted(now[0]) == wanted)
    call("undo"); check(name + " keeps it after undo too", mine() == ["Holder/Part"])
call("editable", ["Holder/Part", True]); undoes("ungrouping a placed scene", lambda: saved("."), ("ungroup", ["Holder/Part"])); check("what was in it stays", sorted(mine()) == ["Holder"] and 'name="Deep" type="Node2D" parent="Holder/Own"' in saved("."))
call("undo"); check("and is back in it after undo", mine() == ["Holder/Part"])
call("undo")
call("copy", [["Holder/Part"]]); now = undoes("pasting the placed scene", mine, ("paste", ["Other"])); check("pasting keeps the node under it", sorted(now) == ["Holder/Part", "Other/Part"])
call("undo"); check("a branch keeps the node under its placed scene", 'name="Mine"' in saved("Holder"))
check("merging keeps it", call("merge", ["Other", "res://look.tscn"]).get("ok") and sorted(mine()) == ["Holder/Part", "Other/Part"])

# A container writes over the place of what is in it, and a node takes another name where its own is taken: undo brings both back.
call("open", ["res://screen.tscn"]); call("save"); sheet = lambda: (pump(0.3), call("save"), open(S + "/project/screen.tscn").read())[2]; at_first = sheet()
for name, step in [
    ("moving a screen part into a container", ("reparent", ["Icon", "Box"])),
    ("moving one out of a container", ("reparent", ["Box/Icon", "Holder"])),
    ("moving one up", ("nudge", ["Icon", -1])),
    ("moving one with a name that cannot be set", ("reparent", ["100%", "Holder"])),
    ("deleting one", ("delete", ["Icon"])),
    ("wrapping one", ("wrap", [["Icon"], "HBoxContainer"])),
    ("turning its parent into a container", ("change_type", ["Holder", "HBoxContainer"])),
    ("turning its parent into another kind", ("change_type", ["Holder", "Node2D"])),
]:
    check(name + " works", call(*step).get("ok")); after = sheet(); check(name + " changes the scene", after != at_first)
    call("undo"); check(name + " leaves the file as it was after undo", sheet() == at_first)
    call("redo"); check(name + " gives the same file after redo", sheet() == after); call("undo"); sheet()

call("open", ["res://flat.tscn"])
frames = lambda: [call("frames_info", ["Sprite"]).get(k) for k in ("has", "anims")]
undoes("a new animation of frames", frames, ("frames_make", ["Sprite", "res://sheet.png", 4, 2, "walk", 8]))
undoes("cutting it again", frames, ("frames_make", ["Sprite", "res://sheet.png", 2, 1, "walk", 4]))
undoes("the speed of frames", frames, ("frames_set", ["Sprite", "walk", "fps", 9]), ("frames_set", ["Sprite", "walk", "fps", 12]))
undoes("the loop of frames", frames, ("frames_set", ["Sprite", "walk", "loop", False]))
undoes("taking out a frame", frames, ("frames_set", ["Sprite", "walk", "frame_del", 0]))
undoes("deleting frames", frames, ("frames_set", ["Sprite", "walk", "delete", 0]))
call("undo"); call("save"); call("frames_set", ["Sprite", "walk", "play", 0]); call("frames_set", ["Sprite", "walk", "stop", 0]); check("playing frames in the view changes nothing", not dirty())
frame = lambda: (prop("Sprite", "animation"), prop("Sprite", "frame"))
open(S + "/project/late.png", "wb").write(open(S + "/project/sheet.png", "rb").read())
check("a file the engine can't load is refused with a reason", "late.png" in call("set", ["Sprite", [], "sprite_frames", "res://late.png"]).get("err", ""))
call("frames_make", ["Sprite", "res://sheet.png", 4, 2, "run", 8]); call("set", ["Sprite", [], "frame", "3"]); call("save"); was = frame()
call("frames_set", ["Sprite", "run", "stop", 0]); check("stopping keeps the frame", was[1] == "3" and frame() == was)
call("frames_set", ["Sprite", "run", "fps", 5]); check("a new speed keeps the frame", frame() == was)
call("frames_set", ["Sprite", "run", "play", 0]); pump(0.5); call("undo"); check("undo while frames play puts the frame back", frame() == was and not dirty())
call("frames_set", ["Sprite", "run", "play", 0]); call("frames_set", ["Sprite", "walk", "use", 0]); check("picking other frames while some play shows those", "walk" in prop("Sprite", "animation"))
call("frames_set", ["Sprite", "walk", "stop", 0]); check("and the scene keeps them", "walk" in prop("Sprite", "animation"))
undoes("a capsule's size", lambda: [call("shape2d", ["Shape"])[k] for k in ("r", "h")], ("shape2d_set", ["Shape", 40, 100]))
undoes("a point of a gradient", lambda: call("gradient", ["Line", ["gradient"], "get"])["stops"], ("gradient", ["Line", ["gradient"], "add", 0, 0.5]))
undoes("moving a gradient's colour", lambda: call("gradient", ["Line", ["gradient"], "get"])["stops"], ("gradient", ["Line", ["gradient"], "move", 1, 0.6]), ("gradient", ["Line", ["gradient"], "move", 1, 0.7]))
undoes("turning a gradient round", lambda: call("gradient", ["Line", ["gradient"], "get"])["stops"], ("gradient", ["Line", ["gradient"], "flip"]))
undoes("a point of a curve", lambda: call("curve", ["Line", ["width_curve"], "get"])["pts"], ("curve", ["Line", ["width_curve"], "add", 0, 0.5, 0.2]))
undoes("taking out a point of a curve", lambda: call("curve", ["Line", ["width_curve"], "get"])["pts"], ("curve", ["Line", ["width_curve"], "del", 1]))

place = lambda: [prop(p, k) for p in ("Arm", "Holder/Box/Arm") for k in ("position", "rotation")]
moved = undoes("dropping a node into another", place, ("drop_into", ["Arm", 300, 200])); check("a dropped node keeps its place", moved[2] not in (None, "Vector2(100, 50)") and moved[3].startswith("-0.5"))
call("undo")
bones = lambda: [prop(p, "position") for p in ("Arm", "Hand", "Skeleton2D/ArmBone", "Skeleton2D/ArmBone/HandBone", "Skeleton2D/ArmBone/HandBone/Hand")]
undoes("making bones", bones, ("make_bones", [["Arm", "Hand"]]))
order = lambda: re.findall(r'\[node name="(\w+)"[^\]]* parent="\."', saved("."))
at = order().index("Shape")
now = undoes("a copy of a node", order, ("dup", ["Shape"])); check("a copy comes right after its node, and is in the scene when that is saved as another", now[at:at + 3] == ["Shape", "Shape2", "Line"])
call("undo"); call("save")
undoes("placing an .obj", order, ("instance", [".", "res://crate.obj"])); check("an .obj stands as a mesh", "crate" in order() and 'type="MeshInstance3D"' in saved(".")); call("undo")
undoes("grouping", lambda: prop("Group/Shape", "position"), ("group", [["Shape", "Line"]])); check("a group stands where its first node stood", order()[at:at + 2] == ["Group", "Holder"])
undoes("ungrouping", lambda: prop("Group/Shape", "position"), ("ungroup", ["Group"]))

def anims():
    r = call("anims", ["Player"]); return [[(x["n"], x["len"]) for x in r["anims"]], r["libraries"], r["autoplay"], r["root_motion"]]
undoes("a new animation", anims, ("anim_new", ["Player", "walk", 2.0]))
taken = call("anim_new", ["Player", "walk", 5.0]); check("a name that is taken is refused", taken.get("ok") is False and "walk" in taken.get("err", "") and "5.0" not in json.dumps(anims()))
check("a name the engine refuses is no step", all(call(m, a).get("ok") is False for m, a in (("anim_new", ["Player", "a/b", 1.0]), ("anim_library", ["Player", "rename", "", "walk", "a:b"]), ("anim_library", ["Player", "add", "a,b", "", ""]))))
undoes("a copy of an animation", anims, ("anim_library", ["Player", "duplicate", "", "walk", ""]))
undoes("renaming an animation", anims, ("anim_library", ["Player", "rename", "", "walk", "run"]))
undoes("deleting an animation", anims, ("anim_library", ["Player", "delete", "", "run", ""]))
undoes("a library", anims, ("anim_library", ["Player", "add", "more", "", ""]))
undoes("moving an animation", anims, ("anim_library", ["Player", "move", "", "walk_copy", "more"]))
undoes("renaming a library", anims, ("anim_library", ["Player", "rename_library", "more", "", "other"]))
undoes("removing a library", anims, ("anim_library", ["Player", "remove", "other", "", ""]))
undoes("what plays on start", anims, ("anim_settings", ["Player", "walk", "autoplay", "walk"]))
undoes("root motion", anims, ("anim_settings", ["Player", "walk", "root_motion", "Arm"]))

states = lambda: [sorted(s["n"] for s in call("sm", ["Tree"])["states"]), sorted(call("sm", ["Tree"])["trans"])]
for i, s in enumerate(("Idle", "Walk", "Jump")): call("sm_add", ["Tree", s, "walk", i * 100, 0])
for a, b in (("Idle", "Walk"), ("Walk", "Idle"), ("Walk", "Jump"), ("Idle", "Jump")): call("sm_connect", ["Tree", a, b])
undoes("how two states change", lambda: call("sm_transition", ["Tree", "Idle", "Walk"])["xfade_time"], ("sm_transition", ["Tree", "Idle", "Walk", "xfade_time", 0.5]))
undoes("deleting a state with links", states, ("sm_remove", ["Tree", "Walk"]))

call("open", ["res://deep.tscn"])
undoes("taking out a point of a path", lambda: saved("Path"), ("path_point", ["Path", "remove", 1]))
undoes("baking navigation", lambda: saved("Region"), ("nav_bake", ["Region"]))
used = lambda: call("gm_info", ["Grid"])["used"]
undoes("a stroke on a grid map", used, ("tile_begin", ["Grid"]), ("gm_paint", ["Grid", 600, 500, 0, False, 0]), ("gm_paint", ["Grid", 700, 560, 0, False, 0]), ("tile_end", ["Grid"]))
call("save"); was = used(); call("tile_begin", ["Grid"]); call("gm_paint", ["Grid", 640, 420, 0, False, 0]); now = used(); call("undo")
check("a stroke whose end got lost can be undone", now != was and used() == was and not dirty())
size = [0, 0, 1280, 720]
check("a part under a hidden one is not picked", not any("Hidden/Inside" in json.dumps(call(m, a)) for m, a in (("pick", [640, 360]), ("pick_rect", size))))

env = lambda: [prop("Sky", k, ["environment"]) for k in ("ssao_enabled", "glow_enabled")]
call("save")
call("graphics_preview", [{"kiln/env/ssao": "false", "kiln/env/glow": "false"}]); pump(0.5); check("a graphics preview leaves the scene as it is", env() == ["true", "true"] and not dirty())
call("save"); check("saving during a preview keeps the effects", "ssao_enabled = true" in open(S + "/project/deep.tscn").read() and "glow_enabled = true" in open(S + "/project/deep.tscn").read())
call("graphics_preview", [None])

# One call for many nodes is one step, also for more nodes than there are steps kept.
names = lambda: [n["n"] for n in call("tree")["tree"]["k"]]
call("add", [".", "Node3D", "Many"]); first = names()[-1]
while len(names()) < 260: call("each", ["dup", names()[-100:], []])
call("paste", ["."]); call("save"); many = names()[-250:]; rest = names()[:-250]
undoes("deleting many nodes", names, ("each", ["delete", many, []])); check("only those nodes are gone", names() == rest)
call("undo"); undoes("hiding many nodes", lambda: [prop(n, "visible") for n in many[:3] + many[-3:]], ("each", ["set", many, [[], "visible", "false"]]))
call("copy", [many]); undoes("pasting many nodes", names, ("paste", ["."]))
said = call("each", ["delete", many[:3], []]); check("a running game hears of every node", said["live"] == [["delete", [n]] for n in many[:3]] and said["undo_n"] == len(call("history")["undo"]))
copies = call("each", ["dup", many[5:8], []]); check("the copies are picked", len(copies["picked"]) == 3 and not set(copies["picked"]) & set(many[3:])); check("a step says what it did", "Duplicate (3 nodes)" in json.dumps(call("history")))
steps = len(call("history")["undo"])
for x in range(4): call("each", ["set", many[5:8], [[], "position", "Vector3(%d, 0, 0)" % x]])
check("dragging a value of several nodes is one step", len(call("history")["undo"]) == steps + 1)
for x in range(230): call("add", [".", "Node3D", ""])
check("the oldest steps are dropped", len(call("history")["undo"]) == 200 and call("undo")["undo_n"] == 199)

# A change made while a scene waits is noticed by this number, also an undo.
call("open", ["res://flat.tscn"]); before = call("add_kind", [".", "Node2D", "Late", {}])["edits"]
undone = call("undo")["edits"]; check("undo and redo count as edits", before < undone < call("redo")["edits"])

# A scene is not opened before its new pictures are imported: it would come without them, and saving would remove them from the file.
import glob, os, shutil, subprocess
P = S + "/project/"
shutil.copy(P + "sheet.png", P + "new.png")
open(P + "inner.tscn", "w").write('[gd_scene format=3]\n\n[ext_resource type="Texture2D" path="res://new.png" id="1"]\n[ext_resource type="Texture2D" path="res://gone.png" id="2"]\n\n[node name="Inner" type="Sprite2D"]\ntexture = ExtResource("1")\n')
open(P + "outer.tscn", "w").write('[gd_scene format=3]\n\n[ext_resource type="PackedScene" path="res://inner.tscn" id="1"]\n\n[node name="Outer" type="Node2D"]\n\n[node name="Inner" parent="." instance=ExtResource("1")]\n')
check("a scene waits for the pictures of the scenes in it", call("open", ["res://outer.tscn"]).get("waiting") == ["res://new.png"])
subprocess.run([BIN, "--headless", "--path", P, "--import"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
check("it opens once they are imported", call("open", ["res://outer.tscn"]).get("root") == "Outer")
inner = call("open", ["res://inner.tscn"]); check("a file that is not there is named", inner.get("root") == "Inner" and inner.get("missing") == ["res://gone.png"])
call("save"); check("saving keeps the picture", "new.png" in open(P + "inner.tscn").read())

# The engine knows these two pictures, but has no picture to give: one came with its .import file only, the other cannot be read.
def scene_of(name):
    open(P + name + ".tscn", "w").write('[gd_scene format=3]\n\n[ext_resource type="Texture2D" path="res://' + name + '.png" id="1"]\n\n[node name="Root" type="Sprite2D"]\ntexture = ExtResource("1")\n')
shutil.copy(P + "sheet.png", P + "copied.png"); open(P + "broken.png", "w").write("no picture")
for name in ("copied", "broken"): scene_of(name)
import_all = lambda: subprocess.run([BIN, "--headless", "--path", P, "--import"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
import_all()
for made in glob.glob(P + ".godot/imported/copied.png-*"): os.remove(made)
check("a scene waits for a picture that has only its .import file", call("open", ["res://copied.tscn"]).get("waiting") == ["res://copied.png"])
import_all(); check("and opens once that is imported", call("open", ["res://copied.tscn"]).get("root") == "Root")
check("a scene waits for a picture that cannot be read", call("open", ["res://broken.tscn"]).get("waiting") == ["res://broken.png"])
broken = call("open", ["res://broken.tscn", "anyway"]); check("opened anyway, that picture is named", broken.get("root") == "Root" and broken.get("unread") == ["res://broken.png"])

# Reloading reads the file again: the version of a git pull, and a picture that was put back.
scene_of("back"); held = call("open", ["res://back.tscn"]); check("the picture is missing at first", held.get("missing") == ["res://back.png"])
shutil.copy(P + "sheet.png", P + "back.png"); import_all()
call("open", ["res://back.tscn", "fresh"]); call("save"); check("a picture that was put back is there after a reload", "back.png" in open(P + "back.tscn").read())
call("open", ["res://copied.tscn"]); shutil.copy(P + "sheet.png", P + "pulled.png")
text = open(P + "copied.tscn").read()
open(P + "copied.tscn", "w").write(text.replace("copied.png", "pulled.png").replace('"Root"', '"Pulled"'))
check("a changed scene waits for its new picture", call("open", ["res://copied.tscn", "fresh"]).get("waiting") == ["res://pulled.png"]); import_all()
check("then its new version is read", call("open", ["res://copied.tscn", "fresh"]).get("root") == "Pulled")
call("save"); check("and saved", "pulled.png" in open(P + "copied.tscn").read())
PY
KILN_HARNESS_DIR="$W" python3 tools/engine_harness.py "$W/t.py" 2>&1 | grep -E "CHECK|RESULT|LOG:"
