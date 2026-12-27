import bpy, sys, math
out = sys.argv[sys.argv.index("--") + 1]
bpy.ops.wm.read_factory_settings(use_empty=True)
arm = bpy.data.armatures.new("Armature")
rig = bpy.data.objects.new("Armature", arm)
bpy.context.collection.objects.link(rig)
bpy.context.view_layer.objects.active = rig
bpy.ops.object.mode_set(mode="EDIT")
def bone(name, head, tail, parent=None):
    b = arm.edit_bones.new(name)
    b.head, b.tail = head, tail
    if parent:
        b.parent = arm.edit_bones[parent]
bone("Hips", (0, 0, 1.0), (0, 0, 1.1))
bone("Spine", (0, 0, 1.1), (0, 0, 1.3), "Hips")
bone("Neck", (0, 0, 1.5), (0, 0, 1.6), "Spine")
bone("Head", (0, 0, 1.6), (0, 0, 1.8), "Neck")
for side, x in (("Left", 1), ("Right", -1)):
    bone(side + "UpperArm", (0.2 * x, 0, 1.45), (0.5 * x, 0, 1.45), "Spine")
    bone(side + "LowerArm", (0.5 * x, 0, 1.45), (0.78 * x, 0, 1.45), side + "UpperArm")
    bone(side + "Hand", (0.78 * x, 0, 1.45), (0.9 * x, 0, 1.45), side + "LowerArm")
    bone(side + "UpperLeg", (0.1 * x, 0, 0.98), (0.1 * x, 0, 0.52), "Hips")
    bone(side + "LowerLeg", (0.1 * x, 0, 0.52), (0.1 * x, 0, 0.08), side + "UpperLeg")
    bone(side + "Foot", (0.1 * x, 0, 0.08), (0.1 * x, -0.14, 0.02), side + "LowerLeg")
bpy.ops.object.mode_set(mode="OBJECT")
mesh = bpy.data.meshes.new("Body")
mesh.from_pydata([(0, 0, 1.0), (0.1, 0, 1.0), (0, 0, 1.2)], [], [(0, 1, 2)])
body = bpy.data.objects.new("Body", mesh)
bpy.context.collection.objects.link(body)
body.parent = rig
group = body.vertex_groups.new(name="Hips")
group.add([0, 1, 2], 1.0, "REPLACE")
body.modifiers.new("Armature", "ARMATURE").object = rig
scene = bpy.context.scene
scene.render.fps = 24
scene.frame_start, scene.frame_end = 1, 25
pose = rig.pose.bones["LeftUpperArm"]
pose.rotation_mode = "XYZ"
for frame, angle in ((1, 0.0), (25, math.radians(70))):
    pose.rotation_euler = (angle, 0, 0)
    pose.keyframe_insert("rotation_euler", frame=frame)
rig.animation_data.action.name = "wave"
bpy.ops.export_scene.fbx(filepath=out, add_leaf_bones=False, bake_anim=True)
