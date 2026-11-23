#!/usr/bin/env python3
import os, subprocess, sys, json
from PIL import Image
src = sys.argv[1] if len(sys.argv) > 1 else os.path.expanduser("~/Projects/base/godot-src/editor/icons")
out = os.path.join(os.path.dirname(__file__), "..", "assets", "godot_icons")
os.makedirs(out, exist_ok=True)
root = os.path.dirname(src.rstrip("/")) 
root = os.path.dirname(root)
dirs = [src] + [os.path.join(root, "modules", m, "icons") for m in sorted(os.listdir(os.path.join(root, "modules"))) if os.path.isdir(os.path.join(root, "modules", m, "icons"))]
paths = {}
for d in dirs:
    for f in os.listdir(d):
        if f.endswith(".svg") and f[:-4] not in paths: paths[f[:-4]] = os.path.join(d, f)
names = sorted(paths)
cell, cols = 32, 32
rows = (len(names) + cols - 1) // cols
atlas = Image.new("RGBA", (cols * cell, rows * cell), (0, 0, 0, 0))
for i, n in enumerate(names):
    tmp = f"/tmp/_icon_{os.getpid()}.png"
    subprocess.run(["rsvg-convert", "-w", str(cell), "-h", str(cell), paths[n], "-o", tmp], check=True)
    atlas.paste(Image.open(tmp).convert("RGBA"), ((i % cols) * cell, (i // cols) * cell))
atlas.save(os.path.join(out, "atlas.png"), optimize=True)
open(os.path.join(out, "names.txt"), "w").write("\n".join(names) + "\n")
print(len(names), "icons", os.path.getsize(os.path.join(out, "atlas.png")) // 1024, "KB")
