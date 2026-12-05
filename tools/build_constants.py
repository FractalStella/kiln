#!/usr/bin/env python3
"""Builds assets/godot_api/constants.txt from Godot's class docs: one line per class, `Class:NAME NAME ...`.
Kiln's C#-like converter uses it to tell a constant (Input.MOUSE_MODE_CAPTURED) from a property (Input.mouse_mode) on the way back to GDScript.
Usage: tools/build_constants.py <godot-src>"""
import sys, glob, os, re
import xml.etree.ElementTree as ET
root = sys.argv[1] if len(sys.argv) > 1 else os.path.expanduser("~/Projects/base/godot-src")
files = glob.glob(os.path.join(root, "doc/classes/*.xml")) + glob.glob(os.path.join(root, "modules/*/doc_classes/*.xml")) + glob.glob(os.path.join(root, "platform/*/doc_classes/*.xml"))
out = []
for f in sorted(files):
    try: c = ET.parse(f).getroot()
    except Exception: continue
    name = c.get("name"); names = [k.get("name") for k in c.iter("constant") if k.get("name")]
    if name and names: out.append(f"{'@Global' if name == '@GlobalScope' else name}:{' '.join(names)}")
dest = os.path.join(os.path.dirname(__file__), "..", "assets", "engine", "constants.txt")
open(dest, "w").write("\n".join(out) + "\n")
funcs = set()
for f in files:
    if os.path.basename(f) in ("@GlobalScope.xml", "@GDScript.xml"):
        try:
            for m in ET.parse(f).getroot().iter("method"):
                if m.get("name"): funcs.add(m.get("name"))
        except Exception: pass
open(os.path.join(os.path.dirname(__file__), "..", "assets", "engine", "functions.txt"), "w").write("\n".join(sorted(funcs)) + "\n")
print(len(funcs), "global functions")
print(len(out), "classes,", sum(len(l.split(' ')) for l in out), "constants ->", os.path.getsize(dest), "bytes")
