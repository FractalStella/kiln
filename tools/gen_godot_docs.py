#!/usr/bin/env python3
"""Packs the Godot class reference (doc/classes and module doc_classes XML) into assets/docs/godot_docs.json.gz.
Usage: tools/gen_godot_docs.py [path to godot-src]. The text is from the Godot Engine documentation, CC BY 3.0."""
import gzip, json, os, sys, glob
import xml.etree.ElementTree as ET

src = sys.argv[1] if len(sys.argv) > 1 else os.path.expanduser("~/Projects/base/godot-src")
files = sorted(glob.glob(f"{src}/doc/classes/*.xml") + glob.glob(f"{src}/modules/*/doc_classes/*.xml") + glob.glob(f"{src}/platform/*/doc_classes/*.xml"))

def text(node):
    if node is None or node.text is None: return ""
    lines = [l.strip() for l in node.text.strip("\n").split("\n")]
    out, blank = [], False
    for l in lines:
        if l == "": 
            if out and not blank: out.append("")
            blank = True
        else:
            out.append(l); blank = False
    return "\n".join(out).strip()

classes = {}
for f in files:
    try: root = ET.parse(f).getroot()
    except ET.ParseError: continue
    name = root.get("name")
    c = {"i": root.get("inherits", ""), "b": text(root.find("brief_description")), "d": text(root.find("description")), "m": [], "p": [], "s": [], "k": [], "c": [], "o": []}
    tut = [(l.get("title"), (l.text or "").strip()) for l in root.findall("tutorials/link")]
    if tut: c["t"] = tut
    for m in root.findall("methods/method"):
        ret = m.find("return"); args = [[a.get("name"), a.get("type"), a.get("default", "")] for a in m.findall("param")]
        c["m"].append({"n": m.get("name"), "r": ret.get("type") if ret is not None else "", "a": args, "q": m.get("qualifiers", ""), "d": text(m.find("description"))})
        if m.get("deprecated") is not None: c["m"][-1]["x"] = m.get("deprecated") or "Deprecated."
    for m in root.findall("constructors/constructor"):
        args = [[a.get("name"), a.get("type"), a.get("default", "")] for a in m.findall("param")]
        c["c"].append({"n": m.get("name"), "r": name, "a": args, "q": "", "d": text(m.find("description"))})
    for m in root.findall("operators/operator"):
        ret = m.find("return"); args = [[a.get("name"), a.get("type"), ""] for a in m.findall("param")]
        c["o"].append({"n": m.get("name"), "r": ret.get("type") if ret is not None else "", "a": args, "q": "", "d": text(m.find("description"))})
    for p in root.findall("members/member"):
        c["p"].append({"n": p.get("name"), "t": p.get("type", ""), "v": p.get("default", ""), "e": p.get("enum", ""), "d": text(p)})
        if p.get("deprecated") is not None: c["p"][-1]["x"] = p.get("deprecated") or "Deprecated."
    for s in root.findall("signals/signal"):
        c["s"].append({"n": s.get("name"), "a": [[a.get("name"), a.get("type"), ""] for a in s.findall("param")], "d": text(s.find("description"))})
    for k in root.findall("constants/constant"):
        c["k"].append({"n": k.get("name"), "v": k.get("value", ""), "e": k.get("enum", ""), "d": text(k)})
    classes[name] = {k: v for k, v in c.items() if v not in ("", [])}

out = os.path.join(os.path.dirname(__file__), "..", "assets", "docs", "godot_docs.json.gz")
with gzip.open(out, "wb", 9) as g: g.write(json.dumps(classes, separators=(",", ":"), ensure_ascii=False).encode())
print(len(classes), "classes,", os.path.getsize(out) // 1024, "KB")
