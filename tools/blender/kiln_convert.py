# SPDX-License-Identifier: GPL-3.0-or-later
import sys

import bpy


def operator(name):
    module, op = name.split(".")
    if op not in dir(getattr(bpy.ops, module)):
        print("KILN_ERROR This Blender can't handle that format. Blender 5 and newer no longer read or write .dae: use .glb or .fbx")
        raise SystemExit(1)
    return getattr(getattr(bpy.ops, module), op)


def main():
    source, target = sys.argv[sys.argv.index("--") + 1:][:2]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    into = source.lower().rsplit(".", 1)[-1]
    out = target.lower().rsplit(".", 1)[-1]
    if out == "glb":
        names = {"dae": "wm.collada_import", "abc": "wm.alembic_import"}
        operator(names.get(into, "wm.usd_import"))(filepath=source)
        bpy.ops.export_scene.gltf(filepath=target, export_format="GLB")
    else:
        bpy.ops.import_scene.gltf(filepath=source)
        names = {"dae": "wm.collada_export", "abc": "wm.alembic_export"}
        operator(names.get(out, "wm.usd_export"))(filepath=target)


main()
