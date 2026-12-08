#!/usr/bin/env python3
"""After moving modules: rewrite crate::tabs/modules::<old>, grouped imports, super::<old> (not inside Forge),
and tab_table.rs names, from tools/moved.json (old name -> [module, tab])."""
import re, json, subprocess
m = json.load(open('tools/moved.json'))
alt = '|'.join(sorted(m, key=len, reverse=True))
def tabpath(o): return f'crate::modules::{m[o][0]}::tabs::{m[o][1]}'
files = subprocess.run(['git', 'grep', '-l', '-I', '-E', rf'(tabs|modules)::|super::|\b({alt})::', '--', 'src', 'tests'], capture_output=True, text=True).stdout.split()
for p in files:
    s = open(p).read(); o = s
    s = re.sub(rf'crate::(tabs|modules)::({alt})\b(?!::tabs)', lambda t: tabpath(t.group(2)), s)
    import os
    def sup(t):
        depth = t.group(0).count('super::'); d = os.path.dirname(p)
        if os.path.basename(p) not in ('mod.rs',): d = os.path.join(d, os.path.splitext(os.path.basename(p))[0])
        for _ in range(depth): d = os.path.dirname(d)
        name = t.group(2)
        if os.path.exists(os.path.join(d, name + '.rs')) or os.path.isdir(os.path.join(d, name)): return t.group(0)
        return tabpath(name)
    # Forge's files are linked with #[path] from engine.rs, so super:: there does not follow folders: left alone.
    if not p.startswith('tests/') and not p.startswith('src/modules/forge/tabs/forge'):
        s = re.sub(rf'(?<![A-Za-z0-9_:])(super::)+({alt})\b(?!::tabs)', sup, s)
    if p == 'src/app/shell/tab_table.rs':
        s = re.sub(rf'(?<![A-Za-z0-9_:])({alt})::', lambda t: tabpath(t.group(1)) + '::', s)
    if s != o: open(p, 'w').write(s); print('fixed', p)
