#!/usr/bin/env python3
"""Move Rust source files/folders inside the Kiln repo and fix relative paths.

Usage: mv_tool.py REPO OLD NEW [OLD NEW ...]
Each OLD/NEW pair is a file or folder path relative to REPO (src or tests).
For every moved .rs file, #[path = "..."] and include_str!/include_bytes!("...") paths are
recomputed from the file's new location; targets that were themselves moved are followed.
Files that were not moved but point into moved files (tests including src, src linking tests)
are fixed too.
"""
import os, re, subprocess, sys

repo = sys.argv[1]
pairs = [(sys.argv[i], sys.argv[i + 1]) for i in range(2, len(sys.argv), 2)]
os.chdir(repo)

def files_under(p):
    if os.path.isfile(p):
        return [p]
    out = []
    for d, _, fs in os.walk(p):
        for f in fs:
            out.append(os.path.join(d, f))
    return out

# old path -> new path for every file
moved = {}
for old, new in pairs:
    for f in files_under(old):
        rel = os.path.relpath(f, old)
        moved[os.path.normpath(f)] = os.path.normpath(os.path.join(new, rel) if rel != '.' else new)

# Two passes through temporary names, so a folder can move inside its own old path (photo/ -> photo/tabs/photo/).
tmp = []
for i, (old, new) in enumerate(pairs):
    t = f'{old}.mv_tmp_{i}'
    subprocess.run(['git', 'mv', old, t], check=True)
    tmp.append((t, new))
for t, new in tmp:
    os.makedirs(os.path.dirname(new) or '.', exist_ok=True)
    subprocess.run(['git', 'mv', t, new], check=True)

pat = re.compile(r'(#\[path\s*=\s*"|include_(?:str|bytes)!\(\s*")([^"]+)(")')

def fix_file(path_now, path_before):
    try:
        s = open(path_now, encoding='utf-8').read()
    except (UnicodeDecodeError, FileNotFoundError):
        return
    base_before = os.path.dirname(path_before)
    base_now = os.path.dirname(path_now)
    is_mod_rs = os.path.basename(path_before) in ('mod.rs', 'lib.rs', 'main.rs')
    def rep(m):
        kind, target = m.group(1), m.group(2)
        if kind.startswith('#[path'):
            # #[path] is relative to the file's folder for mod.rs, else to a folder named after the file
            # only when inside an inline mod; Kiln uses top-level #[path] items, relative to the file's folder.
            pass
        old_target = os.path.normpath(os.path.join(base_before, target))
        new_target = moved.get(old_target, old_target)
        rel = os.path.relpath(new_target, base_now)
        return kind + rel.replace(os.sep, '/') + m.group(3)
    t = pat.sub(rep, s)
    if t != s:
        open(path_now, 'w', encoding='utf-8').write(t)

# moved files: recompute from old location
for old, new in moved.items():
    if new.endswith('.rs'):
        fix_file(new, old)
# files that stayed but point into moved files
out = subprocess.run(['git', 'grep', '-l', '-I', '-E', r'#\[path|include_(str|bytes)!', '--', 'src', 'tests'],
                     capture_output=True, text=True).stdout.split()
stayed = set(out) - set(moved.values())
for f in stayed:
    if f.endswith('.rs'):
        fix_file(f, f)
print(f'moved {len(moved)} files')
