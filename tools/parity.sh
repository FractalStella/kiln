#!/usr/bin/env bash
# Pixel parity: plain Godot window vs the Kiln game pane, same project, same pixel size. Opens a Godot window briefly.
# usage: tools/parity.sh 2d|3d   (prints the number of differing pixels; 0 means identical)
set -eo pipefail
cd "$(dirname "$0")/.."
src="$PWD/tools/parity/$1"; work="$(mktemp -d)"; cp -r "$src/." "$work/"
# Plain Godot only reads project.godot; Kiln's engine reads project.kiln.
cp "$work/project.kiln" "$work/project.godot"
SHOT="$work/ref.png" godot --path "$work" --resolution 1264x711 >/dev/null 2>&1
read -r w h < <(python3 -c "from PIL import Image; print(*Image.open('$work/ref.png').size)")
KILN_GAME_PX="${w}x${h}" KILN_DUMP_GAME="$work/kiln.png" KILN_PIXEL_PROJECT="$work" tools/e2e.sh e2e_game_pixels >/dev/null 2>&1
python3 - "$work" <<'PY'
import sys; from PIL import Image, ImageChops; import numpy as np
d=sys.argv[1]; a=Image.open(d+'/ref.png').convert('RGB'); b=Image.open(d+'/kiln.png').convert('RGB')
assert a.size==b.size,(a.size,b.size); m=np.asarray(ImageChops.difference(a,b)).max(axis=2); print('differing pixels:',int((m>8).sum()),'of',m.size)
PY
