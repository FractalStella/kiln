#!/usr/bin/env python3
"""Move one single-tab module: src/modules/<old>.rs (+ <old>/) -> src/modules/<module>/tabs/<tab>.rs (+ <tab>/).
Usage: b_move.py <old> <module> <tab>"""
import os, re, subprocess, sys
old, mod, tab = sys.argv[1:4]
os.chdir('.')
args = [f'src/modules/{old}.rs', f'src/modules/{mod}/tabs/{tab}.rs']
if os.path.isdir(f'src/modules/{old}'): args += [f'src/modules/{old}', f'src/modules/{mod}/tabs/{tab}']
if os.path.isdir(f'tests/unit/modules/{old}'): args += [f'tests/unit/modules/{old}', f'tests/unit/modules/{mod}/tabs/{tab}']
subprocess.run(['python3', 'tools/mv_rust.py', '.'] + args, check=True)
# module files
os.makedirs(f'src/modules/{mod}/tabs', exist_ok=True)
mm = f'src/modules/{mod}/mod.rs'
if not os.path.exists(mm): open(mm, 'w').write('pub mod tabs;\n')
tm = f'src/modules/{mod}/tabs/mod.rs'
t = open(tm).read() if os.path.exists(tm) else ''
if f'pub mod {tab};' not in t: open(tm, 'w').write(t + f'pub mod {tab};\n')
# modules/mod.rs declaration
p = 'src/modules/mod.rs'; s = open(p).read()
if old != mod:
    s = re.sub(rf'(?m)^(#\[[^\n]*\]\n)*pub mod {old};\n', lambda m: (m.group(0).replace(f'pub mod {old};', f'pub mod {mod};') if f'pub mod {mod};' not in s else ''), s, count=1)
open(p, 'w').write(s)
# super:: inside moved files
hdr = ('use crate::gpu::Gpu;\nuse crate::modules::*;\n#[allow(unused_imports)]\nuse eframe::{egui, egui_wgpu};\n'
       '#[allow(unused_imports)]\nuse std::{any::Any, collections::HashMap, path::Path, sync::{Arc, Mutex}};\n')
def fix(path, depth):
    s = open(path).read(); o = s
    up = 'super::' * depth
    if depth == 1 and 'use super::*;\n' in s:
        uses = '\n'.join(l for l in s.split('\n') if l.startswith('use '))
        names = ['Gpu', 'egui', 'egui_wgpu', 'Any', 'HashMap', 'Path', 'Arc', 'Mutex']
        have = {n for n in names if re.search(rf'\b{n}\b', uses)}
        h = 'use crate::modules::*;\n'
        if 'Gpu' not in have: h += 'use crate::gpu::Gpu;\n'
        e = [n for n in ['egui', 'egui_wgpu'] if n not in have]
        if e: h += '#[allow(unused_imports)]\nuse eframe::{' + ', '.join(e) + '};\n'
        st = [x for x, n in [('any::Any', 'Any'), ('collections::HashMap', 'HashMap'), ('path::Path', 'Path'), ('sync::Arc', 'Arc'), ('sync::Mutex', 'Mutex')] if n not in have]
        if st: h += '#[allow(unused_imports)]\nuse std::{' + ', '.join(st) + '};\n'
        s = s.replace('use super::*;\n', h, 1)
    s = re.sub(r'(?<![A-Za-z0-9_:])' + re.escape(up) + r'(?!super)', 'crate::modules::', s)
    if s != o: open(path, 'w').write(s)
fix(f'src/modules/{mod}/tabs/{tab}.rs', 1)
if os.path.isdir(f'src/modules/{mod}/tabs/{tab}'):
    for d, _, fs in os.walk(f'src/modules/{mod}/tabs/{tab}'):
        for f in fs:
            if f.endswith('.rs'):
                depth = os.path.relpath(os.path.join(d, f), f'src/modules/{mod}/tabs/{tab}').count(os.sep) + 2
                fix(os.path.join(d, f), depth)
# paths everywhere
out = subprocess.run(['git', 'grep', '-l', '-I', '-E', rf'(tabs|modules)::{old}\b', '--', 'src', 'tests', 'build'], capture_output=True, text=True).stdout.split()
for p in out:
    s = open(p).read(); o = s
    s = re.sub(rf'crate::(tabs|modules)::{old}\b', f'crate::modules::{mod}::tabs::{tab}', s)
    s = re.sub(rf'(?<![A-Za-z0-9_:])(tabs|modules)::{old}\b', f'crate::modules::{mod}::tabs::{tab}', s)
    if s != o: open(p, 'w').write(s)
print('done', old, '->', mod, tab)
