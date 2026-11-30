# SPDX-License-Identifier: GPL-3.0-or-later
import sys

import bpy


def main():
    source, target = sys.argv[sys.argv.index("--") + 1:][:2]
    kind = source.lower().rsplit(".", 1)[-1]
    if kind == "blend":
        bpy.ops.wm.open_mainfile(filepath=source, use_scripts=False)
    else:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        if kind == "fbx":
            bpy.ops.import_scene.fbx(filepath=source)
        elif "collada_import" in dir(bpy.ops.wm):
            bpy.ops.wm.collada_import(filepath=source)
        else:
            print("KILN_ERROR Blender 5 and newer no longer read .dae. Save the figure as .glb or .fbx")
            raise SystemExit(1)
    for thing in bpy.data.objects:
        if thing.type == "ARMATURE":
            thing.data.pose_position = "REST"
    bpy.ops.export_scene.gltf(filepath=target, export_format="GLB", export_apply=True, export_animations=False, export_skins=True)


main()
