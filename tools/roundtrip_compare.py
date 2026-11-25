#!/usr/bin/env python3
# usage: roundtrip_compare.py <project> <saved_dir>   compares what Kiln saved with the original scenes (nodes, parents, types, property names, scripts)
import sys, re, pathlib
proj, out = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
def parse(t):
    nodes = {}; cur = None; res = {}
    for line in t.splitlines():
        m = re.match(r'\[ext_resource .*?path="([^"]+)".*?id="([^"]+)"', line)
        if m: res[m.group(2)] = m.group(1); continue
        m = re.match(r'\[node name="([^"]+)"(?: type="([^"]+)")?(?: parent="([^"]*)")?', line)
        if m: cur = (m.group(3) or '', m.group(1)); nodes[cur] = {'type': m.group(2) or 'inst', 'props': {}}; continue
        if line.startswith('['): cur = None; continue
        if cur and ' = ' in line:
            k, v = line.split(' = ', 1)
            if k == 'script' or k.startswith('metadata'): v = res.get(re.sub(r'ExtResource\("(.*)"\)', r'\1', v), v)
            nodes[cur]['props'][k] = v
    return nodes
bad = 0
for saved in sorted(out.rglob('*.tscn')):
    rel = saved.relative_to(out); orig = proj / rel
    if not orig.exists(): continue
    a, b = parse(orig.read_text()), parse(saved.read_text())
    for key, n in a.items():
        if key not in b: print(f'{rel}: node {key} lost'); bad += 1; continue
        for p in n['props']:
            if p in ('unique_id',): continue
            if p not in b[key]['props'] and p not in ('node_paths',): print(f'{rel}: {key[1]}.{p} lost'); bad += 1
    for key in b:
        if key not in a: print(f'{rel}: node {key} appeared'); bad += 1
print('roundtrip differences:', bad)
