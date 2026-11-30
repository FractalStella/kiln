import re, json, subprocess
from PIL import Image, ImageDraw, ImageFont
src = open('src/app/wallpaper.rs').read()
slots = re.findall(r'\("([a-z_]+)", "([^"]+)"\)', src[src.index('pub const SLOTS'):src.index('static CONTEXT')])
W, H, GAP = 1920, 1080, 90
CW, CH = W + 120, len(slots) * (H + GAP) + GAP
SH = '/tmp/kiln_mascot'
def shot(key):
    p = {'home': f'{SH}/shots2/home/wall.png'}.get(key, f'{SH}/shots/engine.png')
    try: return Image.open(p).convert('RGBA').resize((W, H))
    except Exception: return Image.new('RGBA', (W, H), (20, 16, 15, 255))
font = ImageFont.load_default(size=30); small = ImageFont.load_default(size=22)
refs = Image.new('RGBA', (CW, CH), (0, 0, 0, 0)); guides = Image.new('RGBA', (CW, CH), (0, 0, 0, 0)); gd = ImageDraw.Draw(guides)
manifest = []
for i, (key, note) in enumerate(slots):
    x, y = 60, GAP + i * (H + GAP)
    if key == 'loading':
        img = Image.new('RGBA', (W, H), (14, 11, 10, 255)); d = ImageDraw.Draw(img); d.text((W // 2 - 40, H // 2 - 10), 'KILN', fill=(240, 226, 208, 255), font=font); d.rounded_rectangle([W // 2 - 130, H // 2 + 60, W // 2 + 130, H // 2 + 66], 3, fill=(224, 94, 28, 255))
    else: img = shot(key)
    img.putalpha(int(255 * 0.45)); refs.alpha_composite(img, (x, y))
    gd.rectangle([x - 1, y - 1, x + W, y + H], outline=(255, 140, 70, 255), width=4)
    gd.text((x, y - 40), f'{key}  1920x1080  -  {note}   (any 16:9 picture, drawn behind the UI at partial opacity)', fill=(235, 220, 200, 255), font=small)
    manifest.append(dict(key=key, x=x, y=y, w=W, h=H, note=note))
refs.save('/tmp/kiln_mascot/wp_refs.png'); guides.save('/tmp/kiln_mascot/wp_guides.png'); Image.new('RGBA', (CW, CH), (0, 0, 0, 0)).save('/tmp/kiln_mascot/wp_draw.png')
canvas = f'{CW}x{CH}'
subprocess.check_call(['magick', '-depth', '8', '-size', canvas, 'xc:#1b1614', '-set', 'label', 'Background',
    '(', '/tmp/kiln_mascot/wp_draw.png', '-set', 'label', 'DRAW HERE: one picture per frame', ')',
    '(', '/tmp/kiln_mascot/wp_refs.png', '-set', 'label', 'UI REFERENCE: where the interface sits (hide when done)', ')',
    '(', '/tmp/kiln_mascot/wp_guides.png', '-set', 'label', 'FRAMES AND NAMES (hide when done)', ')', '/tmp/kiln_mascot/KilnWallpapers_Template.psd'])
flat = Image.new('RGBA', (CW, CH), (27, 22, 20, 255)); flat.alpha_composite(refs); flat.alpha_composite(guides); flat.convert('RGB').save('/tmp/kiln_mascot/KilnWallpapers_Flat.png')
json.dump(dict(canvas=[CW, CH], slots=manifest), open('assets/mascot/wallpaper_slots.json', 'w'), indent=1)
print(len(slots), canvas)
