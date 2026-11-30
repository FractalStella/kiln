# Kiln's Blender scripts

Licence: GPL-3.0-or-later (see `COPYING`). This covers the files in this folder only.

Kiln is a separate, closed program. It starts Blender as its own process and hands it these scripts, which only read and write files. Keep it that way: no Kiln code in this folder, and no script text inside the Kiln program.

| Script | Does | Arguments after `--` |
|---|---|---|
| `kiln_convert.py` | converts models between glTF and USD or Alembic | `from to` |
| `kiln_figure.py` | turns a .blend, .fbx or .dae figure into .glb | `from to` |
| `kiln_bake_normal.py` | bakes a normal map | `folder size cage reach` |

A release must ship this whole folder: `blender/` beside the program, or in Kiln's data folder.
