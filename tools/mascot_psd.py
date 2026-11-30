import re, json, subprocess, os, sys
from PIL import Image, ImageDraw, ImageFont
src = open('src/app/suite.rs').read()
mods = re.findall(r'id: "([a-z0-9_]+)",\s*group: "([a-z0-9]+)",\s*title: "([^"]*)",\s*tagline: "([^"]*)"', src)
TABS = dict(re.findall(r'id: "([a-z0-9_]+)".{0,400}?tabs: &\["([a-z0-9_]+)"', src, re.S))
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

SH = '/tmp/kiln_mascot/shots'
def load(p, w=1280, h=720):
    try: return Image.open(p).convert('RGBA').resize((w, h))
    except Exception: return Image.new('RGBA', (w, h), (30, 24, 22, 255))
def sil(draw, box, label=None):
    x0, y0, x1, y1 = box; w, h = x1-x0, y1-y0
    draw.rounded_rectangle(box, 10, fill=(255, 140, 70, 60), outline=(255, 170, 90, 255), width=3)
    cx = (x0+x1)//2; hr = int(min(w, h)*0.16)
    draw.ellipse([cx-hr, y0+int(h*0.08), cx+hr, y0+int(h*0.08)+2*hr], fill=(255, 190, 120, 150))
    draw.rounded_rectangle([cx-int(w*0.22), y0+int(h*0.08)+2*hr+4, cx+int(w*0.22), y1-int(h*0.06)], 12, fill=(255, 190, 120, 110))
    if label: draw.text((x0+6, y0+4), label, fill=(255, 230, 200, 255), font=font)
font = ImageFont.load_default(size=26)
small = ImageFont.load_default(size=20)
def ref_for(s):
    k = s['key']; W, H = 1280, 720; m = 192
    if k.startswith('module_'):
        mid = k[7:]; img = load(f"{SH}/tabs/{TABS.get(mid, mid)}.png"); box = (W-m-20, H-m-20, W-20, H-20)
    elif s['group'] == 'full body':
        img = load(f"{SH}/home/wall.png" if k in ('home_hero', 'empty_wall') else f"{SH}/engine.png", W, H); box = (W-330, H-500, W-10, H-10) if k == 'home_hero' else (W-340, H-510, W-20, H-20)
        if k == 'home_hero': box = (W-340, 60, W-20, 540)
    elif s['group'] == 'expressions':
        img = load(f"{SH}/home/wall.png"); d = ImageDraw.Draw(img); d.rounded_rectangle([W-420, H-120, W-20, H-20], 14, fill=(40, 32, 30, 255), outline=(255, 140, 70, 255), width=2); d.text((W-300, H-90), 'Saved. Nice work!', fill=(235, 220, 200, 255), font=font); box = (W-412, H-112, W-312, H-28)
    elif s['group'] == 'screen states':
        img = load(f"{SH}/engine.png"); box = (520, 250, 520+256, 250+256)
    else:
        img = load(f"{SH}/home/wall.png"); box = (14, 6, 14+44, 6+34)
    img = img.copy(); d = ImageDraw.Draw(img, 'RGBA'); sil(d, box, 'MASCOT')
    return img.resize((640, 360))
GAP = 40; WIDTH = 3600; REFW, REFH = 640, 360
x = y = GAP; rowh = 0
for s in slots:
    cw = s['w'] + 30 + REFW
    if x + cw > WIDTH - GAP: x = GAP; y += rowh + GAP + 90; rowh = 0
    s['x'], s['y'] = x, y; s['rx'], s['ry'] = x + s['w'] + 30, y; x += cw + GAP; rowh = max(rowh, s['h'], REFH)
H = y + rowh + GAP + 90
os.makedirs('/tmp/kiln_mascot', exist_ok=True)
guide = Image.new('RGBA', (WIDTH, H), (0, 0, 0, 0)); gd = ImageDraw.Draw(guide)
for s in slots:
    gd.rectangle([s['x'], s['y'], s['x']+s['w']-1, s['y']+s['h']-1], outline=(255, 140, 70, 255), width=3)
    gd.text((s['x'], s['y']+max(s['h'], REFH)+8), f"{s['key']}  {s['w']}x{s['h']}  -  {s['where']}", fill=(235, 220, 200, 255), font=small)
    gd.text((s['x'], s['y']+max(s['h'], REFH)+36), s['note'], fill=(170, 150, 135, 255), font=small)
    gd.text((s['rx'], s['ry']-26), 'where she goes (reference, hide me)', fill=(170, 150, 135, 255), font=small)
guide.save('/tmp/kiln_mascot/guides.png')
placed = slots; canvas = f'{WIDTH}x{H}'
refs = Image.new('RGBA', (WIDTH, H), (0, 0, 0, 0))
for s in placed:
    refs.alpha_composite(ref_for(s), (s['rx'], s['ry']))
    ImageDraw.Draw(refs).rectangle([s['x'], s['y'], s['x']+s['w']-1, s['y']+s['h']-1], fill=(255, 255, 255, 14))
refs.save('/tmp/kiln_mascot/refs_all.png')
Image.new('RGBA', (WIDTH, H), (0, 0, 0, 0)).save('/tmp/kiln_mascot/draw.png')
out = 'assets/mascot/KilnGirl_OneCanvas.psd'
subprocess.check_call(['magick', '-depth', '8', '-size', canvas, 'xc:#1b1614', '-set', 'label', 'Background',
    '(', '/tmp/kiln_mascot/refs_all.png', '-set', 'label', 'REFERENCES: where she goes (hide when done)', ')',
    '(', '/tmp/kiln_mascot/guides.png', '-set', 'label', 'GUIDES: frames and names (hide when done)', ')',
    '(', '/tmp/kiln_mascot/draw.png', '-set', 'label', 'DRAW HERE: draw inside the orange frames', ')', out])
json.dump(dict(canvas=[WIDTH, H], slots=placed), open('assets/mascot/slots.json', 'w'), indent=1)
print(len(placed), 'slots', canvas)
