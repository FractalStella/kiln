# SPDX-License-Identifier: GPL-3.0-or-later
# Worker script that Kiln runs inside Blender as a separate program.
import os
import sys

import bpy


def say(share, text):
    print(f"KILN_PROGRESS {share} {text}", flush=True)


def load(path, name):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    new = [o for o in bpy.data.objects if o not in before]
    meshes = [o for o in new if o.type == "MESH" and o.data.polygons]
    if not meshes:
        raise SystemExit(f"KILN_ERROR No faces found in the {name} model")
    bpy.ops.object.select_all(action="DESELECT")
    for o in meshes:
        o.select_set(True)
    bpy.context.view_layer.objects.active = meshes[0]
    if len(meshes) > 1:
        bpy.ops.object.join()
    joined = bpy.context.view_layer.objects.active
    joined.name = name
    return joined


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    folder, size, cage, reach = args[0], int(args[1]), float(args[2]), float(args[3])
    bpy.ops.wm.read_factory_settings(use_empty=True)
    say(0.1, "Reading the models")
    high = load(os.path.join(folder, "high.glb"), "high")
    low = load(os.path.join(folder, "low.glb"), "low")
    if not low.data.uv_layers:
        raise SystemExit("KILN_ERROR The low model has no UVs. Unwrap it first")
    image = bpy.data.images.new("kiln_normal", size, size, alpha=False)
    image.colorspace_settings.name = "Non-Color"
    material = bpy.data.materials.new("kiln_bake")
    material.use_nodes = True
    node = material.node_tree.nodes.new("ShaderNodeTexImage")
    node.image = image
    material.node_tree.nodes.active = node
    low.data.materials.clear()
    low.data.materials.append(material)
    for face in low.data.polygons:
        face.material_index = 0
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 8
    bpy.ops.object.select_all(action="DESELECT")
    high.select_set(True)
    low.select_set(True)
    bpy.context.view_layer.objects.active = low
    say(0.35, "Baking")
    bpy.ops.object.bake(type="NORMAL", use_selected_to_active=True, cage_extrusion=cage,
                        max_ray_distance=reach, margin=max(2, size // 128),
                        normal_space="TANGENT")
    say(0.9, "Saving the picture")
    image.filepath_raw = os.path.join(folder, "normal.png")
    image.file_format = "PNG"
    image.save()


main()
