#!/usr/bin/env python3
"""Regenerate assets/third_party.txt.gz: every crate the shipped app links, with its license files, plus the bundled fonts.
Run after changing dependencies: python3 tools/third_party.py"""
import glob, gzip, json, os, subprocess
pk = {}
for target in ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"]:
    d = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--filter-platform", target]))
    nodes = {n["id"]: n for n in d["resolve"]["nodes"]}
    seen, todo = set(), [d["resolve"]["root"]]
    while todo:  # normal dependencies only: build tools and test helpers are not shipped
        i = todo.pop()
        if i in seen: continue
        seen.add(i)
        for dep in nodes[i]["deps"]:
            if any(k["kind"] in (None, "build") for k in dep["dep_kinds"]): todo.append(dep["pkg"])
    for p in d["packages"]:
        if p["id"] in seen and p["source"]: pk[(p["name"], p["version"])] = p
out = ["Kiln includes the following third-party software and fonts. Thanks to their authors.\n"]
out.append("FONTS\n=====\nInter, Chakra Petch and JetBrains Mono, SIL Open Font License 1.1\n")
out.append("ICONS\n=====\nThe node, file and tool icons in the Engine tab come from the Godot editor icon set, Creative Commons Attribution 4.0 (c) Godot Engine contributors, https://godotengine.org/license\n")
out.append("GAME ENGINE\n===========\nGodot Engine 4.7, MIT License. Copyright (c) 2014-present Godot Engine contributors. Copyright (c) 2007-2014 Juan Linietsky, Ariel Manzur. Runs inside Kiln's Engine module (https://godotengine.org). Its own bundled third-party notices ship with the engine (Godot: Help > Copyright / COPYRIGHT.txt).\n")
authors = "../godot-src/AUTHORS.md"
if os.path.exists(authors):
    out.append("GAME ENGINE AUTHORS\n===================\n" + open(authors, errors="replace").read().strip() + "\n")
else:
    raise SystemExit("the engine sources are needed for the credit list: " + authors)
out.append("3D MODELS\n=========\nHuman Base Meshes v1.4.1 by Blender Studio (blender.org), CC0 1.0 Universal (public domain). Used by Pose (assets/humans).\nUniversal Base Characters by Quaternius (quaternius.com), CC0 1.0 Universal (public domain). Pose's stylised figures.\n")
for f in ["assets/fonts/Inter-LICENSE.txt", "assets/fonts/OFL.txt"]:
    out.append(open(f, errors="replace").read())
out.append("C LIBRARIES BUILT INTO KILN\n===========================\nSQLite (https://sqlite.org) is in the public domain. libgit2, libssh2 and OpenSSL are covered by the licences below. libgit2 is GPL version 2 with a linking exception, which lets programs under other licences link it.\n")
for crate, files in [("libgit2-sys", ["libgit2/COPYING"]), ("libssh2-sys", ["libssh2/COPYING"]), ("openssl-src", ["openssl/LICENSE.txt"])]:
    for (n, v), p in sorted(pk.items()):
        if n != crate: continue
        for f in files:
            out.append(f"\n--- {f} ({n} {v}) ---\n" + open(os.path.join(os.path.dirname(p["manifest_path"]), f), errors="replace").read().strip())
out.append("\nCRATES\n======")
texts = {}
for (n, v), p in sorted(pk.items()):
    out.append(f"\n{n} {v}\n  License: {p.get('license') or 'see files'}" + (f"\n  Source: {p['repository']}" if p.get("repository") else ""))
    if p.get("authors"): out.append("  Authors: " + ", ".join(p["authors"]))
    root = os.path.dirname(p["manifest_path"])
    for f in sorted(glob.glob(root + "/*")):
        b = os.path.basename(f).upper()
        if os.path.isfile(f) and (b.startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE", "COPYRIGHT"))):
            t = open(f, errors="replace").read().strip()
            k = texts.get(t)
            if k: out.append(f"  {os.path.basename(f)}: same text as {k}")
            else:
                texts[t] = f"{n} {v}"; out.append(f"  --- {os.path.basename(f)} ---\n{t}\n  ---")
data = "\n".join(out).encode()
with gzip.GzipFile("assets/third_party.txt.gz", "wb", mtime=0) as g: g.write(data)
print(len(pk), "crates", len(data), "bytes", os.path.getsize("assets/third_party.txt.gz"), "gz")
