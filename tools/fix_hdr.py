#!/usr/bin/env python3
"""Drop names from the helper import line (`#[allow(unused_imports)] use std::{any::Any, ...};`) that the file
already imports elsewhere. Usage: fix_hdr.py FILE..."""
import re, sys
for p in sys.argv[1:]:
    s = open(p).read()
    line = 'use std::{any::Any, collections::HashMap, path::Path, sync::Arc, sync::Mutex};'
    m = re.search(r'#\[allow\(unused_imports\)\]\nuse std::\{([^}]*)\};\n', s)
    if not m: continue
    rest = s[:m.start()] + s[m.end():]
    uses = ' '.join(re.findall(r'use [^;]*;', rest, re.S))
    keep = [x.strip() for x in m.group(1).split(',') if x.strip() and not re.search(rf"\b{x.strip().split('::')[-1]}\b", uses)]
    new = ('#[allow(unused_imports)]\nuse std::{' + ', '.join(keep) + '};\n') if keep else ''
    s = s[:m.start()] + new + s[m.end():]
    open(p, 'w').write(s)
