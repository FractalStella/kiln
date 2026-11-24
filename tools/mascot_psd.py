import re, json, subprocess, os, sys
from PIL import Image, ImageDraw, ImageFont
src = open('src/suite.rs').read()
mods = re.findall(r'id: "([a-z0-9_]+)",\s*group: "([a-z0-9]+)",\s*title: "([^"]*)",\s*tagline: "([^"]*)"', src)
if not mods:
    mods = [(m[0], '', m[1], '') for m in re.findall(r'id: "([a-z0-9_]+)".{0,80}?title: "([^"]*)"', src, re.S)]
FULL, BUST, EXPR, ICON = (640, 960), (384, 384), (384, 384), (128, 128)
slots = []
def add(key, group, size, where, note): slots.append(dict(key=key, group=group, w=size[0], h=size[1], where=where, note=note))
add('home_hero', 'full body', FULL, 'Home screen, left of "What are you making?"', 'Standing, welcoming, facing right; leave the right third calm for text')
add('start_page', 'full body', FULL, 'Engine start page (new / open project)', 'Pointing at the three project cards')
add('about', 'full body', FULL, 'About / Help window', 'Relaxed, waving')
add('loading_kiln', 'full body', FULL, 'Engine "Warming up the kiln" screen', 'Fanning the furnace, sparks')
add('error_page', 'full body', FULL, 'Engine crashed / not installed / errors', 'Apologetic, holding a cracked brick')
add('empty_wall', 'full body', FULL, 'Home with no modules on the wall', 'Holding an empty brick tray')
for k, t, n in [('expr_happy','Happy','Success toasts, saved, built'),('expr_sad','Sad','Failures, errors'),('expr_surprised','Surprised','New feature tips'),('expr_thinking','Thinking','Loading, importing, searching'),('expr_working','Working','Play running, export in progress'),('expr_sleeping','Sleeping','Idle, nothing open'),('expr_angry','Angry','Script errors, blocked actions'),('expr_wink','Wink','Easter eggs, hints')]:
    add(k, 'expressions', EXPR, 'Toasts, dialogs, empty panels: '+t, n)
for k, t, n in [('empty_library','Empty folder / no files','Library with nothing in it'),('no_scene','No scene open','Stage with no scene'),('empty_output','Output is empty','Output / Problems panels'),('build_ok','Build finished','Ship page success'),('build_fail','Build failed','Ship page failure'),('first_run','First run','Welcome tour, first project')]:
    add('state_'+k, 'screen states', BUST, t, n)
for i, t in [('chibi_idle','Tab and window icon'),('chibi_notify','Notification badge'),('chibi_busy','Busy cursor / spinner companion'),('chibi_done','Done tick companion'),('chibi_heart','Favourite marker'),('chibi_help','Help button')]:
    add(i, 'chibi icons', ICON, t, 'Tiny, readable at 32 px')
for mid, grp, title, tag in mods:
    add('module_'+mid, 'modules', BUST, 'Corner of the '+title+' module'+(' ('+tag+')' if tag else ''), 'Bust or half body, posed for what '+title+' does; bottom-right corner of the module')
GAP = 40; WIDTH = 4200
font = ImageFont.load_default(size=22) if hasattr(ImageFont, 'load_default') else ImageFont.load_default()
x = y = GAP; rowh = 0; placed = []
for s in slots:
    if x + s['w'] > WIDTH - GAP: x = GAP; y += rowh + GAP + 70; rowh = 0
    s['x'], s['y'] = x, y; x += s['w'] + GAP; rowh = max(rowh, s['h']); placed.append(s)
H = y + rowh + GAP + 70
os.makedirs('/tmp/kiln_mascot', exist_ok=True)
cmd = ['magick', '-size', f'{WIDTH}x{H}', 'xc:#1b1614', '-set', 'label', 'Background (hide me)']
guide = Image.new('RGBA', (WIDTH, H), (0, 0, 0, 0)); gd = ImageDraw.Draw(guide)
for s in placed:
    gd.rectangle([s['x'], s['y'], s['x']+s['w']-1, s['y']+s['h']-1], outline=(255, 140, 70, 255), width=3)
    gd.text((s['x'], s['y']+s['h']+8), f"{s['key']}  {s['w']}x{s['h']}  -  {s['where']}", fill=(235, 220, 200, 255), font=font)
    gd.text((s['x'], s['y']+s['h']+36), s['note'], fill=(170, 150, 135, 255), font=font)
guide.save('/tmp/kiln_mascot/guides.png')
cmd += ['(', '/tmp/kiln_mascot/guides.png', '-set', 'label', 'GUIDES (labels and frames, hide before saving)', ')']
for s in placed:
    p = f"/tmp/kiln_mascot/{s['key']}.png"
    Image.new('RGBA', (s['w'], s['h']), (0, 0, 0, 0)).save(p)
    cmd += ['(', p, '-set', 'label', f"{s['group']} / {s['key']}", '-repage', f"{s['w']}x{s['h']}+{s['x']}+{s['y']}", ')']
canvas = f'{WIDTH}x{H}'
final = ['magick', '-depth', '8']
final += ['-size', canvas, 'xc:#1b1614', '-set', 'label', 'Background (hide me)']
for s in placed:
    final += ['(', f"/tmp/kiln_mascot/{s['key']}.png", '-set', 'label', f"{s['group']} / {s['key']} {s['w']}x{s['h']}", '-repage', f"{canvas}+{s['x']}+{s['y']}", ')']
final += ['(', '/tmp/kiln_mascot/guides.png', '-set', 'label', 'GUIDES (hide before saving)', ')', 'assets/mascot/KilnGirl_Template.psd']
subprocess.check_call(final)
json.dump(dict(canvas=[WIDTH, H], slots=placed), open('assets/mascot/slots.json', 'w'), indent=1)
print(len(placed), 'slots', canvas)
