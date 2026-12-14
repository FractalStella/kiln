# Generates the Kiln Paint workspace mockup artboards (design canvas) and local preview pages.
import json, math, os, sys

OUT = '/home/user/pm/root/project'
LOCAL = '/home/user/pm/local'
BLOB = '/_blob/e6e9bb640a5ec86838a2ff0a563ec58e'

# Quiet chrome: Kiln's warm coal, low chroma; the ember accent only marks what is current.
C = dict(bg='#0d0a09', back='#120f0e', dock='#1a1614', head='#151110', field='#0f0c0b', ctl='#241e1b',
         hov='#2e2622', line='#2a221e', gap='#080606', sel='#2f2723', t1='#f3ebe4', t2='#c9bbb0',
         t3='#a39385', ember='#ff7a2e', fill='#d44a00', esoft='rgba(255,122,46,.15)',
         g1='#ed8b8b', g2='#df9a53', g3='#afb151', g4='#6fc082', g5='#25c2c2', g6='#5cb4ef', g7='#a3a0f3', g8='#d58ecf',
         ok='#88c868', info='#3fc4b2', danger='#f14d4c')

P = {  # 24x24 stroke icons
 'move': 'M12 3v18M3 12h18M12 3l-3 3M12 3l3 3M12 21l-3-3M12 21l3-3M3 12l3-3M3 12l3 3M21 12l-3-3M21 12l-3 3',
 'transform': 'M5 5h4M5 5v4M19 5h-4M19 5v4M5 19h4M5 19v-4M19 19h-4M19 19v-4M9 9h6v6H9z',
 'rect': 'M4 6h3M10 6h4M17 6h3v3M20 12v3M20 18v0M4 9v3M4 15v3h3M10 18h4M17 18h3',
 'lasso': 'M12 4c5 0 8 2.5 8 5.5S16.5 15 12 15 4 12.5 4 9.5 7 4 12 4zM7 14c-1 2 0 4 2 4s2 2 1 3',
 'wand': 'M4 20L14 10M16 3v3M16 12v3M12 7h-1M21 7h-3M19 4l-1.5 1.5M19 10l-1.5-1.5',
 'brush': 'M14 4l6 6-8 8c-1 1-3 1-4 0l-2-2c-1-1-1-3 0-4zM6 16c-2 1-2 3-3 5 2-1 4-1 5-3',
 'pencil': 'M4 20l1-5L16 4l4 4L9 19zM14 6l4 4',
 'eraser': 'M8 20h12M5 15l9-9 5 5-8 8H8z M9 11l5 5',
 'smudge': 'M9 21V11a2 2 0 014 0v-1a2 2 0 014 0v6c0 3-2 5-5 5H9zM9 13l-2-2a1.5 1.5 0 00-2 2l4 6',
 'blur': 'M12 3c3 4 6 7 6 11a6 6 0 01-12 0c0-4 3-7 6-11z',
 'fill': 'M5 11l7-7 7 7-7 7zM5 11h14M20 15c0 1.5 1 2.5 1 3.5a1 1 0 01-2 0c0-1 1-2 1-3.5z',
 'gradient': 'M4 4h16v16H4zM8 4v16M12 4v16M16 4v16',
 'shape': 'M4 14h8v6H4zM17 4l4 7h-8z',
 'text': 'M5 5h14M12 5v14M9 19h6',
 'pick': 'M14 4l6 6M11 7l6 6M16 9L7 18l-3 1 1-3 9-9',
 'hand': 'M8 13V6a1.5 1.5 0 013 0v5V4.5a1.5 1.5 0 013 0V11V6a1.5 1.5 0 013 0v8c0 4-2.5 7-6 7-3 0-4-2-6-5l-2-3a1.5 1.5 0 012.5-1.5z',
 'zoom': 'M10.5 4a6.5 6.5 0 110 13 6.5 6.5 0 010-13zM15.5 15.5L21 21M8 10.5h5',
 'undo': 'M9 7L4 12l5 5M4 12h11a5 5 0 010 10h-3',
 'redo': 'M15 7l5 5-5 5M20 12H9a5 5 0 000 10h3',
 'export': 'M12 15V3M7 8l5-5 5 5M4 15v5h16v-5',
 'eye': 'M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12zM12 9a3 3 0 110 6 3 3 0 010-6z',
 'eyeoff': 'M3 3l18 18M10 6c.7-.1 1.3-.2 2-.2 6 0 10 6.2 10 6.2a17 17 0 01-3 3.5M6.5 7.5C3.8 9.3 2 12 2 12s4 7 10 7c1.4 0 2.7-.3 3.8-.9',
 'help': 'M12 21a9 9 0 100-18 9 9 0 000 18zM9.5 9.5a2.5 2.5 0 114 2c-1 .7-1.500 1-1.500 2M12 17h.01',
 'lock': 'M6 11h12v9H6zM9 11V8a3 3 0 016 0v3',
 'alock': 'M6 11h12v9H6zM9 11V8a3 3 0 016 0v3M9 14h2v2H9zM13 16h2v2h-2z',
 'clip': 'M7 5v8a3 3 0 003 3h8M15 13l3 3-3 3',
 'mask': 'M4 4h16v16H4zM12 8a4 4 0 110 8 4 4 0 010-8z',
 'folder': 'M3 7a2 2 0 012-2h4l2 2h8a2 2 0 012 2v8a2 2 0 01-2 2H5a2 2 0 01-2-2z',
 'plus': 'M12 5v14M5 12h14',
 'trash': 'M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13',
 'merge': 'M7 4v5l5 5 5-5V4M12 14v6',
 'more': 'M5 12h.01M12 12h.01M19 12h.01',
 'chev': 'M7 10l5 5 5-5',
 'chevr': 'M10 7l5 5-5 5',
 'close': 'M6 6l12 12M18 6L6 18',
 'search': 'M10.5 4a6.5 6.5 0 110 13 6.5 6.5 0 010-13zM15.5 15.5L21 21',
 'history': 'M4 12a8 8 0 108-8 8 8 0 00-6 3M4 4v4h4M12 8v4l3 2',
 'ref': 'M4 5h16v14H4zM4 15l5-5 4 4 2-2 5 5M15 8.5h.01',
 'frames': 'M3 6h18v12H3zM8 6v12M16 6v12M3 10h2M3 14h2M19 10h2M19 14h2',
 'swatch': 'M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z',
 'nav': 'M3 5h18v14H3zM8 9h6v5H8z',
 'game': 'M7 8h10a4 4 0 014 4v1a3 3 0 01-5 2l-1-1H9l-1 1a3 3 0 01-5-2v-1a4 4 0 014-4zM8 11v3M6.5 12.5h3M16 11h.01M18 13h.01',
 'settings': 'M12 9a3 3 0 110 6 3 3 0 010-6zM12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M4.9 19.1L7 17M17 7l2.1-2.1',
 'sliders': 'M4 7h10M18 7h2M4 17h4M12 17h8M16 5v4M10 15v4',
 'mirror': 'M12 3v18M9 6L4 18h5zM15 6l5 12h-5z',
 'wrap': 'M4 4h7v7H4zM13 13h7v7h-7zM13 4h7v7h-7zM4 13h7v7H4z',
 'pressure': 'M4 18c4 0 5-12 8-12s4 12 8 12',
 'swap': 'M7 4l-3 3 3 3M4 7h11a4 4 0 014 4M17 20l3-3-3-3M20 17H9a4 4 0 01-4-4',
 'fit': 'M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5',
 'rotate': 'M20 12a8 8 0 11-3-6.2M20 4v4h-4',
 'flip': 'M12 3v18M8 7L3 12l5 5M16 7l5 5-5 5',
 'pin': 'M9 4h6l-1 6 3 3H7l3-3zM12 13v8',
 'dot': 'M12 9a3 3 0 110 6 3 3 0 010-6z',
 'grid': 'M4 4h16v16H4zM4 12h16M12 4v16',
 'user': 'M12 4a4 4 0 110 8 4 4 0 010-8zM4 21c1-4 4-6 8-6s7 2 8 6',
 'kiln': 'M5 21V11a7 7 0 0114 0v10M9 21v-5a3 3 0 016 0v5M12 4V2',
 'colour': 'M12 3a9 9 0 100 18c1.5 0 2-1 2-2s-1-1.5-1-2.5 1-1.5 2-1.5h2a4 4 0 004-4c0-4.5-4-8-9-8zM7.5 11h.01M10 7.5h.01M15 7.5h.01',
 'flame': 'M12 3c1 4 6 6 6 11a6 6 0 01-12 0c0-3 2-4 3-6 0 2 1 3 2 3 0-3-1-5 1-8z',
}

def ic(name, col=None, s=16, sw=1.6):
    col = col or C['t2']
    return (f'<svg width="{s}" height="{s}" viewBox="0 0 24 24" fill="none" stroke="{col}" stroke-width="{sw}" '
            f'stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" style="flex:none"><path d="{P[name]}"/></svg>')

def ibtn(name, label, col=None, on=False, s=26, isz=16):
    st = f'width:{s}px;height:{s}px;' + (f'background:{C["esoft"]};' if on else '')
    return f'<button class="ib" aria-label="{label}" title="{label}" style="{st}">{ic(name, C["ember"] if on else col, isz)}</button>'

def stroke_svg(kind, w=120, h=22, col='#eadfd5'):
    # A brush preview stroke: a tapered S curve, styled per brush family.
    pts = [(x, h / 2 + math.sin(x / w * math.pi * 2) * (h * .28)) for x in range(4, w - 3, 3)]
    def poly(wmax, taper=True):
        up, dn = [], []
        for i, (x, y) in enumerate(pts):
            t = i / (len(pts) - 1)
            r = wmax * (math.sin(t * math.pi) ** .6 if taper else 1)
            up.append(f'{x:.1f},{y - r:.1f}'); dn.append(f'{x:.1f},{y + r:.1f}')
        return 'M' + ' L'.join(up + dn[::-1]) + 'Z'
    line = 'M' + ' L'.join(f'{x:.1f},{y:.1f}' for x, y in pts)
    if kind == 'pencil':   body = f'<path d="{line}" stroke="{col}" stroke-width="1.6" fill="none" stroke-dasharray="3 1 1 1" opacity=".85"/>'
    elif kind == 'ink':    body = f'<path d="{poly(2.6)}" fill="{col}"/>'
    elif kind == 'marker': body = f'<path d="{line}" stroke="{col}" stroke-width="5" fill="none" opacity=".75" stroke-linecap="square"/>'
    elif kind == 'soft':   body = f'<path d="{line}" stroke="{col}" stroke-width="9" fill="none" opacity=".22" stroke-linecap="round"/><path d="{line}" stroke="{col}" stroke-width="4" fill="none" opacity=".35" stroke-linecap="round"/>'
    elif kind == 'chalk':  body = f'<path d="{line}" stroke="{col}" stroke-width="5" fill="none" stroke-dasharray="2 1.5 4 1" opacity=".8"/>'
    elif kind == 'oil':    body = f'<path d="{poly(5, False)}" fill="{col}" opacity=".9"/><path d="{line}" stroke="#8c7d72" stroke-width="1" fill="none" stroke-dasharray="6 3"/>'
    elif kind == 'water':  body = f'<path d="{poly(5)}" fill="{col}" opacity=".3"/><path d="{poly(5)}" fill="none" stroke="{col}" stroke-width=".8" opacity=".6"/>'
    elif kind == 'pixel':
        body = ''.join(f'<rect x="{x - x % 3}" y="{round(y / 3) * 3 - 1.5}" width="3" height="3" fill="{col}"/>' for x, y in pts)
    else:                  body = f'<path d="{poly(1.4)}" fill="{col}"/>'
    return f'<svg width="{w}" height="{h}" viewBox="0 0 {w} {h}" aria-hidden="true" style="flex:none">{body}</svg>'

HELMET = '''<helmet>
<link rel="preconnect" href="https://fonts.googleapis.com">
<link href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600&family=Chakra+Petch:wght@600&display=swap" rel="stylesheet">
<style>
body{margin:0;background:#0d0a09}
.k{font:12px/1.35 Inter,system-ui,sans-serif;color:#f3ebe4;font-variant-numeric:tabular-nums;-webkit-font-smoothing:antialiased}
.k button{font:inherit;color:inherit;border:0;background:none;padding:0;cursor:pointer}
.k .ib{display:inline-flex;align-items:center;justify-content:center;border-radius:4px;flex:none}
.k .row{display:flex;align-items:center;gap:8px;min-width:0}
.k .tab{height:28px;display:inline-flex;align-items:center;gap:6px;padding:0 8px;color:#a39385;font-weight:500;position:relative}
.k .tab.on{color:#f3ebe4}
.k .tab.on::after{content:"";position:absolute;left:8px;right:8px;bottom:-1px;height:2px;background:#ff7a2e}
.k .pill{height:22px;display:inline-flex;align-items:center;gap:6px;padding:0 8px;border-radius:4px;background:#0f0c0b;color:#c9bbb0;white-space:nowrap}
.k .sep{width:1px;height:18px;background:#2a221e;flex:none}
.k .mut{color:#a39385}
.k .sm{font-size:11px}
.k .lbl{color:#c9bbb0}
.k .bar{position:relative;height:22px;border-radius:4px;background:#0f0c0b;display:flex;align-items:center;justify-content:space-between;padding:0 8px;overflow:hidden;flex:1;min-width:0}
.k .bar i{display:none}
.k .bar b{position:absolute;left:0;top:0;bottom:0;background:#3a2f29}
.k .bar i{z-index:1}
.k .bar span{position:relative}
.k .sw{width:16px;height:16px;border-radius:3px;flex:none;box-shadow:inset 0 0 0 1px rgba(255,255,255,.08)}
.k .menu{height:26px;display:inline-flex;align-items:center;gap:6px;padding:0 8px;border-radius:4px;color:#c9bbb0}
.k .menu:hover,.k .ib:hover{background:#2e2622}
</style>
</helmet>'''

def page(title, w, h, body, local=False):
    head = '' if local else '<script src="./support.js"></script>\n'
    helm = HELMET.replace('<helmet>', '').replace('</helmet>', '') if local else HELMET
    props = json.dumps({"$preview": {"width": w, "height": h}})
    html = (f'<!doctype html>\n<html lang="en">\n<head>\n<meta charset="utf-8">\n<title>{title}</title>\n{head}</head>\n<body>\n'
            + ('' if local else '<x-dc>\n') + helm + '\n' + body + ('' if local else '\n</x-dc>')
            + f"\n<script type=\"text/x-dc\" data-dc-script data-props='{props}'>\nclass Component extends DCLogic {{\nrenderVals() {{ return {{}}; }}\n}}\n</script>\n</body>\n</html>\n")
    if local:
        html = html.replace(BLOB, '/home/user/pm/assets/land.jpg')
    return html

# ---------- shared pieces ----------
def shell_bar(w, active='Paint', open_mods=None):
    open_mods = open_mods or [('Paint', C['g2']), ('Ref', C['g6']), ('Model', C['g7']), ('Forge', C['ember'])]
    mods = [(n, c, n == active) for n, c in open_mods]
    tabs = ''.join(f'<button class="tab" style="height:34px;{"color:%s" % C["t1"] if on else ""}">{ic("dot", col, 10, 6)}{n}</button>' for n, col, on in mods)
    search = '' if w < 1200 else f'<div class="pill" style="width:220px;height:24px">{ic("search", C["t3"], 13)}<span class="mut">Search Kiln</span><span style="flex:1"></span><span class="sm mut">Ctrl K</span></div>'
    wide = w >= 1200
    chip = lambda i, t, col: f'<span class="row" style="height:26px;padding:0 8px;gap:6px;border-radius:4px;color:{C["t2"]}">{ic(i, col, 15)}{t if wide else ""}</span>'
    acct = (chip("user", "fractalstella", C["g2"]) + chip("settings", "Settings", C["t3"]) + chip("help", "Help", C["t3"])
            + (f'<span class="sm" style="color:{C["t3"]};margin-left:6px;white-space:nowrap"><span style="color:{C["ok"]}">●</span> v0.32.0-beta.11 · up to date</span>' if wide else ''))
    return (f'<div class="row" style="height:34px;padding:0 6px 0 12px;background:{C["gap"]};border-bottom:1px solid {C["line"]};gap:4px">'
            f'{ic("flame", C["ember"], 16, 1.8)}<b style="font:600 13px \'Chakra Petch\',sans-serif;letter-spacing:.02em;margin:0 10px 0 4px">Kiln</b>{tabs}'
            f'<span style="flex:1"></span>{search}{acct}</div>')

def module_bar(w, doc='dusk_forest_bg.kpaint'):
    narrow = w < 1200
    menus = '' if narrow else ''.join(f'<button class="menu">{n}{ic("chev", C["t3"], 12)}</button>' for n in ['File', 'Edit', 'Image', 'Layer', 'Select', 'Filter', 'View'])
    docs = (f'<div class="row" style="height:34px;gap:2px;align-items:flex-end">'
            f'<div class="row" style="height:35px;margin-bottom:-1px;padding:0 10px;background:{C["dock"]};border-radius:6px 6px 0 0;gap:8px">{ic("brush", C["g2"], 13)}<span>{doc}</span><span style="width:6px;height:6px;border-radius:3px;background:{C["g2"]}"></span>{ic("close", C["t3"], 12)}</div>'
            + ('' if narrow else f'<div class="row" style="height:34px;padding:0 10px;color:{C["t3"]};gap:8px">{ic("brush", C["t3"], 13)}<span>hero_idle.kpaint</span></div>')
            + f'<button class="ib" aria-label="New canvas" title="New canvas  Ctrl N" style="width:28px;height:28px;margin-bottom:3px">{ic("plus", C["t3"], 14)}</button></div>')
    right = (f'{ibtn("undo", "Undo  Ctrl Z", C["t2"])}{ibtn("redo", "Redo  Ctrl Y", C["t3"])}'
             f'<span class="row sm mut" style="gap:5px;margin:0 8px">{ic("dot", C["ok"], 10, 6)}Saved</span>'
             f'<button class="row" title="Export  Ctrl Shift E" aria-label="Export" style="height:26px;padding:0 12px;border-radius:4px;background:{C["fill"]};color:#fff;font-weight:600;gap:6px">{ic("export", "#fff", 14)}{"" if narrow else "Export"}</button>')
    lead = f'<button class="ib" aria-label="Menu" style="width:28px;height:28px">{ic("more", C["t2"], 16, 2.4)}</button>' if narrow else ''
    return (f'<div class="row" style="height:34px;padding:0 8px 0 4px;background:{C["head"]};border-bottom:1px solid {C["line"]};gap:2px;align-items:flex-end">'
            f'{lead}{docs}<div class="row" style="height:34px;gap:2px"><span class="sep" style="margin:0 6px"></span>{menus}</div><span style="flex:1"></span><div class="row" style="height:34px;gap:2px">{right}</div></div>')

def opt_bar(level):
    # The tool's context bar: what the current tool needs, nothing else. level 2 wide, 1 laptop, 0 narrow.
    brush = (f'<button class="row" style="height:26px;padding:0 6px 0 4px;border-radius:4px;background:{C["field"]};gap:6px">'
             f'<span style="display:flex;width:56px;height:20px;border-radius:3px;background:#0a0807;align-items:center;justify-content:center;overflow:hidden">{stroke_svg("pencil", 52, 18)}</span>'
             f'<span>Soft pencil</span>{ic("chev", C["t3"], 12)}</button>')
    def bar(l, v, pct, wd=150):
        return f'<div class="row" style="gap:6px"><span class="lbl">{l}</span><div class="bar" style="width:{wd}px;flex:none"><b style="width:{pct}%"></b><i style="width:{pct}%"></i><span></span><span>{v}</span></div></div>'
    parts = [brush, '<span class="sep"></span>', bar('Size', '24 px', 34), bar('Opacity', '80 %', 80, 110 if level else 90)]
    if level >= 1: parts += [bar('Flow', '100 %', 100, 100)]
    if level >= 2: parts += [bar('Smoothing', '30 %', 30, 100), '<span class="sep"></span>',
                             f'<button class="pill" style="height:24px">Normal{ic("chev", C["t3"], 12)}</button>']
    tog = [('pressure', 'Pen pressure changes size', True), ('mirror', 'Mirror across X', False), ('wrap', 'Wrap around edges (tiles)', False), ('alock', 'Lock transparent pixels', False)]
    if level >= 1:
        parts += ['<span class="sep"></span>'] + [ibtn(n, l, C['g2'], on) for n, l, on in tog]
    parts += ['<span style="flex:1"></span>', ibtn('more' if level < 2 else 'sliders', 'All brush settings', C['t2'])]
    return f'<div class="row" style="height:36px;padding:0 8px;background:{C["dock"]};border-bottom:1px solid {C["gap"]};gap:10px">{"".join(parts)}</div>'

TOOLS = [[('move', 'Move  V', 'g7'), ('transform', 'Free transform  Ctrl T', 'g7')],
         [('rect', 'Rectangle select  M', 'g6'), ('lasso', 'Lasso  L', 'g6'), ('wand', 'Magic wand  W', 'g6')],
         [('brush', 'Brush  B', 'g2'), ('pencil', 'Pencil  N', 'g2'), ('eraser', 'Eraser  E', 'g2'), ('smudge', 'Smudge  S', 'g2'), ('blur', 'Blur  R', 'g2')],
         [('fill', 'Fill  G', 'g4'), ('gradient', 'Gradient  Shift G', 'g4')],
         [('shape', 'Shapes  U', 'g5'), ('text', 'Text  T', 'g5')],
         [('pick', 'Colour picker  I', 'g8')],
         [('hand', 'Pan  H / Space', 't2'), ('zoom', 'Zoom  Z', 't2')]]

def tool_col(compact=False):
    out = []
    groups = TOOLS if not compact else [[g[0]] if len(g) > 1 and g[0][0] != 'pencil' else g[:1] for g in TOOLS]
    if compact: groups[2] = [('brush', 'Brush  B', 'g2'), ('eraser', 'Eraser  E', 'g2')]
    for gi, g in enumerate(groups):
        for n, l, col in g:
            on = n == 'brush'
            tri = '' if not compact or n == 'eraser' else f'<span style="position:absolute;right:3px;bottom:3px;width:0;height:0;border-left:4px solid transparent;border-bottom:4px solid {C["t3"]}"></span>'
            out.append(f'<button class="ib" aria-label="{l}" title="{l}" style="position:relative;width:32px;height:32px;{"background:%s;" % C["esoft"] if on else ""}">'
                       + (f'<span style="position:absolute;left:-4px;top:6px;bottom:6px;width:2px;border-radius:2px;background:{C["ember"]}"></span>' if on else '')
                       + ic(n, C['ember'] if on else C[col], 18) + tri + '</button>')
        if gi < len(groups) - 1: out.append(f'<span style="width:18px;height:1px;background:{C["line"]};margin:3px 0"></span>')
    chips = (f'<div style="position:relative;width:32px;height:34px;margin-top:6px">'
             f'<span style="position:absolute;right:0;bottom:0;width:20px;height:20px;border-radius:4px;background:#e8dccd;box-shadow:0 0 0 2px {C["dock"]}"></span>'
             f'<span style="position:absolute;left:0;top:0;width:22px;height:22px;border-radius:4px;background:#d9622b;box-shadow:0 0 0 2px {C["dock"]},0 0 0 3px {C["t3"]}"></span></div>')
    return (f'<div style="width:40px;flex:none;background:{C["dock"]};border-right:1px solid {C["gap"]};display:flex;flex-direction:column;align-items:center;padding:6px 0;gap:2px">'
            + ''.join(out) + '<span style="flex:1"></span>' + chips + '</div>')

def panel(tabs, body, menu=True, footer=None, flex=None, h=None, float_=False, w=None):
    # One frame for every panel: tab header (icon + name), panel menu, body, optional footer of actions.
    t = ''.join(f'<button class="tab{" on" if i == 0 else ""}">{ic(n, C[c] if i == 0 else C["t3"], 13)}{l}</button>' for i, (n, l, c) in enumerate(tabs))
    hd = (f'<div class="row" style="height:28px;padding:0 3px 0 0;background:{C["head"]};gap:0;border-bottom:1px solid {C["line"]}">{t}<span style="flex:1"></span>'
          + (ibtn('more', 'Panel menu', C['t3'], s=24, isz=14) if menu else '') + ibtn('chev', 'Fold', C['t3'], s=24, isz=14) + '</div>')
    ft = ''
    if footer:
        ft = f'<div class="row" style="height:30px;padding:0 4px;border-top:1px solid {C["line"]};gap:2px;flex:none">{footer}</div>'
    st = f'background:{C["dock"]};display:flex;flex-direction:column;min-height:0;overflow:hidden;'
    if flex: st += f'flex:{flex};'
    if h: st += f'height:{h}px;flex:none;'
    if w: st += f'width:{w}px;'
    if float_: st += 'border-radius:8px;box-shadow:0 18px 48px rgba(0,0,0,.55),0 0 0 1px #3a2f29;'
    return f'<section style="{st}">{hd}<div style="flex:1;min-height:0;overflow:hidden;display:flex;flex-direction:column">{body}</div>{ft}</section>'

def wheel(sz):
    ring = 12
    inner = (sz - 2 * ring) / math.sqrt(2) - 6
    return (f'<div style="position:relative;width:{sz}px;height:{sz}px;flex:none;border-radius:50%;background:conic-gradient(from 90deg,#f00,#ff0,#0f0,#0ff,#00f,#f0f,#f00)">'
            f'<div style="position:absolute;inset:{ring}px;border-radius:50%;background:{C["dock"]}"></div>'
            f'<div style="position:absolute;left:{(sz - inner) / 2:.0f}px;top:{(sz - inner) / 2:.0f}px;width:{inner:.0f}px;height:{inner:.0f}px;border-radius:3px;background:linear-gradient(to top,#000,transparent),linear-gradient(to right,#fff,#ff5a00)"></div>'
            f'<span style="position:absolute;left:{sz / 2 + inner * .28:.0f}px;top:{sz / 2 - inner * .15:.0f}px;width:10px;height:10px;margin:-5px;border-radius:50%;border:2px solid #fff;box-shadow:0 0 0 1px #000"></span>'
            f'<span style="position:absolute;left:{sz / 2 + (sz / 2 - ring / 2) * math.cos(-0.42):.0f}px;top:{sz / 2 + (sz / 2 - ring / 2) * math.sin(-0.42):.0f}px;width:12px;height:12px;margin:-6px;border-radius:50%;border:2px solid #fff;box-shadow:0 0 0 1px #000"></span></div>')

RECENT = ['#d9622b', '#f3c27a', '#2f4a46', '#4f6d78', '#8f7fa0', '#1f3b5c', '#e9a46a', '#24392f', '#c98a52', '#fff1cf', '#121b15', '#6a6f8e']

def colour_panel(sz=150, compact=False):
    right = (f'<div style="display:flex;flex-direction:column;gap:8px;flex:1;min-width:0">'
             f'<div class="row" style="gap:6px"><span style="width:30px;height:30px;border-radius:5px;background:#d9622b;box-shadow:0 0 0 2px {C["ember"]}"></span><span style="width:22px;height:22px;border-radius:4px;background:#e8dccd"></span>{ibtn("swap", "Swap colours  X", C["t3"], s=22, isz=13)}</div>'
             f'<div class="pill" style="justify-content:space-between"><span class="mut">Hex</span><span>D9622B</span></div>'
             f'<div class="row sm mut" style="gap:4px"><span class="pill" style="height:20px;padding:0 6px;background:{C["sel"]};color:{C["t1"]}">HSV</span><span class="pill" style="height:20px;padding:0 6px">RGB</span><span class="pill" style="height:20px;padding:0 6px">Mix</span></div></div>')
    top = f'<div class="row" style="padding:8px;gap:12px;align-items:flex-start">{wheel(sz)}{right}</div>'
    rec = (f'<div style="padding:0 8px 8px"><div class="row sm mut" style="justify-content:space-between;margin-bottom:6px"><span>Recent</span><span>Project palette{ic("chev", C["t3"], 11)}</span></div>'
           f'<div style="display:grid;grid-template-columns:repeat(12,minmax(0,1fr));gap:4px">' + ''.join(f'<span class="sw" style="width:auto;aspect-ratio:1;background:{c}"></span>' for c in RECENT) + '</div></div>')
    return top + ('' if compact else rec)

LAYERS = [  # (indent, name, thumb css, visible, extra icons, selected, folder)
    (0, 'Ink sketch', 'linear-gradient(#e9e2d8,#e9e2d8)', True, ['alock'], True, False),
    (0, 'Character guide', 'linear-gradient(#123,#123)', True, ['lock'], False, False),
    (0, 'Foreground trees', 'linear-gradient(#121b15,#24392f)', True, [], False, False),
    (0, 'Hills', None, True, [], False, True),
    (1, 'Shading', 'linear-gradient(#1c2b22,#2f4a46)', True, ['clip'], False, False),
    (1, 'Near hills', 'linear-gradient(#2f4a46,#4f6d78)', True, [], False, False),
    (1, 'Far mountains', 'linear-gradient(#7a6e93,#8f7fa0)', False, [], False, False),
    (0, 'Sun glow', 'radial-gradient(#fff4dc,#e9a46a 60%,#6a6f8e)', True, [], False, False),
    (0, 'Sky', 'linear-gradient(#1f3b5c,#e9a46a)', True, ['lock'], False, False),
]

def layers_panel(rows=9, compact=False):
    tools = (f'<div class="row" style="padding:6px 8px;gap:6px"><button class="pill" style="flex:1;justify-content:space-between">Normal{ic("chev", C["t3"], 12)}</button>'
             f'<div class="bar" style="flex:0 0 92px"><b style="width:100%"></b><i style="width:100%"></i><span class="mut">Opacity</span><span>100</span></div></div>'
             f'<div class="row" style="padding:0 8px 6px;gap:2px"><span class="sm mut" style="margin-right:4px">Lock</span>'
             + ''.join(ibtn(n, l, C['t2'], on, s=24, isz=14) for n, l, on in [('alock', 'Lock transparent pixels', True), ('brush', 'Lock painting', False), ('move', 'Lock position', False), ('lock', 'Lock all', False)])
             + f'<span class="sep" style="margin:0 4px"></span>' + ibtn('clip', 'Clip to layer below', C['t2'], s=24, isz=14) + ibtn('ref', 'Reference layer', C['t2'], s=24, isz=14) + '</div>')
    out = []
    for ind, name, th, vis, ex, sel, folder in LAYERS[:rows]:
        bg = f'background:{C["sel"]};box-shadow:inset 2px 0 {C["t2"]};' if sel else ''
        thumb = (f'<span style="width:30px;height:22px;border-radius:3px;flex:none;background:{th};box-shadow:inset 0 0 0 1px rgba(255,255,255,.08)"></span>' if th
                 else f'<span style="width:30px;height:22px;display:flex;align-items:center;justify-content:center">{ic("folder", C["g2"], 16)}</span>')
        exs = ''.join(ic(e, C['t3'], 13) for e in ex)
        name_st = '' if vis else f'color:{C["t3"]}'
        out.append(f'<div class="row" style="height:34px;padding:0 8px 0 3px;gap:6px;{bg}">'
                   + ibtn('eye' if vis else 'eyeoff', 'Show or hide', C['t2'] if vis else C['t3'], s=24, isz=14)
                   + f'<span style="width:{ind * 14}px;flex:none"></span>' + (ic('chev', C['t3'], 12) if folder else '')
                   + thumb + f'<span style="flex:1;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;{name_st}">{name}</span>{exs}</div>')
    foot = (''.join(ibtn(n, l, col, s=26, isz=15) for n, l, col in [('plus', 'New layer  Ctrl Shift N', C['ok']), ('folder', 'New folder', C['g2']), ('mask', 'Add mask', C['t2']), ('merge', 'Merge down  Ctrl E', C['t2'])])
            + '<span style="flex:1"></span>' + ibtn('trash', 'Delete layer', C['danger'], s=26, isz=15))
    return (tools if not compact else '') + f'<div style="flex:1;overflow:hidden;border-top:1px solid {C["line"]}">{"".join(out)}</div>', foot

BRUSHES = [('Soft pencil', 'pencil'), ('Hard pencil', 'ink2'), ('Ink pen', 'ink'), ('Marker', 'marker'), ('Airbrush', 'soft'),
           ('Chalk', 'chalk'), ('Oil flat', 'oil'), ('Watercolour', 'water'), ('Pixel 1 px', 'pixel'), ('Blender', 'soft'), ('Gouache', 'oil')]

def brushes_body(n=11, chips=True):
    ch = ''
    if chips:
        ch = (f'<div class="row" style="padding:6px 8px;gap:4px">'
              + ''.join(f'<span class="pill" style="height:22px;padding:0 7px;{"background:%s;color:%s" % (C["sel"], C["t1"]) if i == 0 else ""}">{t}</span>' for i, t in enumerate(['Sketch', 'Ink', 'Paint', 'Texture', 'Pixel']))
              + '</div>')
    rows = ''.join(
        f'<div class="row" style="height:30px;padding:0 8px;gap:10px;{"background:%s;box-shadow:inset 2px 0 %s" % (C["sel"], C["t2"]) if i == 0 else ""}">'
        f'<span style="flex:1;overflow:hidden;white-space:nowrap;{"color:%s" % C["t1"] if i == 0 else "color:%s" % C["t2"]}">{nm}</span>{stroke_svg(k, 110, 22)}</div>'
        for i, (nm, k) in enumerate(BRUSHES[:n]))
    return ch + f'<div style="border-top:1px solid {C["line"]};flex:1;overflow:hidden">{rows}</div>'

def field(label, val, pct=None):
    if pct is None:
        return f'<div class="row" style="height:26px;padding:0 8px"><span class="lbl" style="flex:1">{label}</span><span class="pill" style="min-width:64px;justify-content:flex-end">{val}</span></div>'
    return f'<div class="row" style="height:26px;padding:0 8px"><span class="lbl" style="width:78px;flex:none">{label}</span><div class="bar"><b style="width:{pct}%"></b><i style="width:{pct}%"></i><span></span><span>{val}</span></div></div>'

def toggle(label, on, icon):
    knob = f'<span style="width:26px;height:14px;border-radius:7px;background:{C["fill"] if on else C["ctl"]};position:relative;flex:none"><span style="position:absolute;top:2px;{"right" if on else "left"}:2px;width:10px;height:10px;border-radius:5px;background:{"#fff" if on else C["t3"]}"></span></span>'
    return f'<div class="row" style="height:26px;padding:0 8px">{ic(icon, C["g2"], 14)}<span class="lbl" style="flex:1">{label}</span>{knob}</div>'

def settings_body():
    seg = (f'<div class="row" style="padding:6px 8px;gap:4px">' + ''.join(f'<span class="pill" style="height:22px;flex:1;justify-content:center;{"background:%s;color:%s" % (C["sel"], C["t1"]) if i == 0 else ""}">{t}</span>' for i, t in enumerate(['Shape', 'Pen', 'Texture', 'Mixing'])) + '</div>')
    preview = f'<div style="margin:2px 8px 8px;height:46px;border-radius:4px;background:#0a0807;display:flex;align-items:center;justify-content:center">{stroke_svg("pencil", 220, 40)}</div>'
    rows = (field('Hardness', '45 %', 45) + field('Spacing', '8 %', 8) + field('Angle', '0°', 0) + field('Roundness', '100 %', 100) + field('Scatter', '0 %', 0)
            + f'<div style="height:1px;background:{C["line"]};margin:6px 8px"></div>'
            + toggle('Pressure changes size', True, 'pressure') + toggle('Pressure changes opacity', False, 'pressure') + toggle('Tilt changes angle', False, 'pencil'))
    return seg + preview + rows

def game_preview(w, h):
    ih = int(h * 0.56)
    return (f'<div class="row" style="padding:6px 8px;gap:4px"><span class="pill" style="height:22px;background:{C["sel"]};color:{C["t1"]}">1×  640 × 360</span><span class="pill" style="height:22px">Tiled</span><span style="flex:1"></span>{ibtn("fit", "Fit", C["t3"], s=22, isz=13)}</div>'
            f'<div style="margin:0 8px;flex:1;min-height:0;border-radius:4px;background:#000 url({BLOB}) center/cover;image-rendering:pixelated;position:relative">'
            f'<span style="position:absolute;left:38%;top:34%;width:24%;height:30%;border:1px solid {C["ember"]};border-radius:2px"></span></div>'
            f'<div class="row" style="height:28px;padding:0 8px;gap:6px">{ic("game", C["g7"], 13)}<span class="mut">Used in</span><a href="#" style="color:{C["g6"]};text-decoration:underline;text-underline-offset:2px">forest_level.tscn</a><span style="flex:1"></span><span class="mut">ParallaxLayer 3</span></div>')

def canvas_area(img_w, img_h, hud=True, brush_ring=True):
    ring = f'<span style="position:absolute;left:58%;top:62%;width:34px;height:34px;margin:-17px;border-radius:50%;border:1px solid rgba(255,255,255,.85);box-shadow:0 0 0 1px rgba(0,0,0,.6)"></span>' if brush_ring else ''
    hudh = ''
    if hud:
        hudh = (f'<div class="row" style="position:absolute;left:50%;bottom:14px;transform:translateX(-50%);height:30px;padding:0 4px;gap:2px;border-radius:15px;background:rgba(26,22,20,.92);box-shadow:0 6px 20px rgba(0,0,0,.45),0 0 0 1px #2a221e">'
                + ibtn('zoom', 'Zoom out  -', C['t2'], s=24, isz=14) + f'<span class="pill" style="height:22px;background:none;color:{C["t1"]}">68 %</span>'
                + ibtn('fit', 'Fit to window  Ctrl 0', C['t2'], s=24, isz=14) + '<span class="sep"></span>'
                + ibtn('rotate', 'Rotate view  R + drag', C['t2'], s=24, isz=14) + f'<span class="sm mut" style="padding:0 4px">0°</span>' + ibtn('flip', 'Flip view  F', C['t2'], s=24, isz=14) + '</div>')
    return (f'<div style="flex:1;min-width:0;position:relative;background:{C["bg"]};display:flex;align-items:center;justify-content:center;overflow:hidden">'
            f'<div style="position:relative;width:{img_w}px;height:{img_h}px;flex:none;background:url({BLOB}) center/cover;box-shadow:0 10px 40px rgba(0,0,0,.6)">{ring}</div>{hudh}</div>')

def status_bar(w):
    extra = '' if w < 1200 else f'<span class="sep"></span><span>x 1184  y 702</span><span class="sep"></span><span>Layer: Ink sketch</span>'
    return (f'<div class="row sm" style="height:24px;padding:0 8px;background:{C["head"]};border-top:1px solid {C["gap"]};color:{C["t3"]};gap:10px">'
            f'<span>1920 × 1080 px</span><span class="sep"></span><span>RGBA 8-bit · sRGB</span>{extra}<span style="flex:1"></span>'
            f'{ic("folder", C["g2"], 12)}<span>Forest jam / art / backgrounds</span></div>')

def icon_strip(items, active=None):
    out = ''.join(f'<button class="ib" aria-label="{l}" title="{l}" style="width:30px;height:30px;{"background:%s;" % C["esoft"] if n == active else ""}">{ic(n, C["ember"] if n == active else C[c], 17)}</button>' for n, l, c in items)
    return f'<div style="width:36px;flex:none;background:{C["dock"]};border-left:1px solid {C["gap"]};display:flex;flex-direction:column;align-items:center;padding:6px 0;gap:4px">{out}</div>'

def split():
    return f'<div style="height:3px;flex:none;background:{C["gap"]}"></div>'

# ---------- boards ----------
def board_wide():
    W, H = 1920, 1080
    lp_body = brushes_body(11)
    left = (f'<div style="width:272px;flex:none;display:flex;flex-direction:column;border-right:1px solid {C["gap"]}">'
            + panel([('brush', 'Brushes', 'g2'), ('swatch', 'Library', 't3')], lp_body, flex='1 1 0',
                    footer=ibtn('plus', 'New brush', C['ok'], s=26, isz=15) + ibtn('folder', 'Import brushes', C['g2'], s=26, isz=15) + '<span style="flex:1"></span>' + ibtn('trash', 'Delete brush', C['danger'], s=26, isz=15))
            + split() + panel([('sliders', 'Brush settings', 'g2')], settings_body(), h=430) + '</div>')
    lb, lf = layers_panel()
    right = (f'<div style="width:304px;flex:none;display:flex;flex-direction:column;border-left:1px solid {C["gap"]}">'
             + panel([('colour', 'Colour', 'g2'), ('swatch', 'Swatches', 't3'), ('sliders', 'Sliders', 't3')], colour_panel(150), h=250)
             + split() + panel([('folder', 'Layers', 'info'), ('history', 'History', 't3')], lb, footer=lf, flex='1 1 0')
             + split() + panel([('game', 'Game preview', 'g7'), ('nav', 'Navigator', 't3')], game_preview(304, 230), h=236) + '</div>')
    strip = icon_strip([('ref', 'References', 'g6'), ('frames', 'Frames', 'g7'), ('history', 'History', 't2'), ('swatch', 'Swatch library', 'g2'), ('grid', 'Grid and guides', 't2')])
    body = (f'<div class="k" style="width:{W}px;height:{H}px;display:flex;flex-direction:column;background:{C["bg"]};overflow:hidden">'
            + shell_bar(W) + module_bar(W) + opt_bar(2)
            + f'<div style="flex:1;min-height:0;display:flex">{tool_col(compact=True)}{left}{canvas_area(1088, 612)}{right}{strip}</div>'
            + status_bar(W) + '</div>')
    return 'Paint workspace, wide', W, H, body

def board_laptop():
    W, H = 1366, 768
    lb, lf = layers_panel(rows=9)
    right = (f'<div style="width:276px;flex:none;display:flex;flex-direction:column;border-left:1px solid {C["gap"]}">'
             + panel([('colour', 'Colour', 'g2'), ('brush', 'Brushes', 't3'), ('sliders', 'Brush', 't3')], colour_panel(118, compact=False), h=222)
             + split() + panel([('folder', 'Layers', 'info'), ('history', 'History', 't3')], lb, footer=lf, flex='1 1 0') + '</div>')
    strip = icon_strip([('game', 'Game preview', 'g7'), ('nav', 'Navigator', 't2'), ('ref', 'References', 'g6'), ('frames', 'Frames', 'g7'), ('swatch', 'Swatch library', 'g2')])
    body = (f'<div class="k" style="width:{W}px;height:{H}px;display:flex;flex-direction:column;background:{C["bg"]};overflow:hidden">'
            + shell_bar(W) + module_bar(W) + opt_bar(1)
            + f'<div style="flex:1;min-height:0;display:flex">{tool_col(compact=True)}{canvas_area(880, 495)}{right}{strip}</div>'
            + status_bar(W) + '</div>')
    return 'Paint workspace, laptop', W, H, body

def board_narrow():
    W, H = 1024, 700
    lb, lf = layers_panel(rows=8, compact=False)
    fly = (f'<div style="position:absolute;right:44px;top:8px;width:288px;height:470px;display:flex">'
           + panel([('folder', 'Layers', 'info'), ('history', 'History', 't3')], lb, footer=lf, flex='1', float_=True)
           + f'<button class="ib" aria-label="Dock this panel" title="Dock this panel" style="position:absolute;right:58px;top:2px;width:24px;height:24px">{ic("pin", C["t3"], 13)}</button></div>')
    strip = icon_strip([('colour', 'Colour', 'g2'), ('brush', 'Brushes', 'g2'), ('sliders', 'Brush settings', 'g2'), ('folder', 'Layers', 'info'), ('game', 'Game preview', 'g7'), ('history', 'History', 't2'), ('ref', 'References', 'g6')], active='folder')
    body = (f'<div class="k" style="width:{W}px;height:{H}px;display:flex;flex-direction:column;background:{C["bg"]};overflow:hidden">'
            + shell_bar(W) + module_bar(W) + opt_bar(0)
            + f'<div style="flex:1;min-height:0;display:flex;position:relative">{tool_col(compact=True)}{canvas_area(800, 450)}{strip}{fly}</div>'
            + status_bar(W) + '</div>')
    return 'Paint workspace, narrow', W, H, body

def note(x, y, txt, w=210):
    return (f'<div style="position:absolute;left:{x}px;top:{y}px;width:{w}px;font:12px/1.45 Inter,sans-serif;color:{C["t2"]}">'
            f'<span style="display:inline-flex;width:18px;height:18px;border-radius:9px;background:{C["ember"]};color:#1a0d08;font-weight:700;align-items:center;justify-content:center;font-size:11px;margin-right:6px">{txt[0]}</span>{txt[1]}</div>')

def board_system():
    W, H = 1600, 1060
    lb, lf = layers_panel(rows=6)
    anat = panel([('folder', 'Layers', 'info'), ('history', 'History', 't3')], lb, footer=lf, w=300, h=420)
    marks = [(332, 0, ('1', 'Header 28 px: tabs with icon and name. The active tab is bright with an ember underline. A panel menu and a fold button sit at the right, the same on every panel.')),
             (332, 112, ('2', 'Panel toolbar rows: 22 px controls (dropdown, bar slider, icon toggles) on an 8 px grid.')),
             (332, 200, ('3', 'Body rows 30 to 34 px. Selected row: warm fill plus a 2 px ember edge. Names left, badges right.')),
             (332, 372, ('4', 'Footer 30 px: create actions in their colour on the left, Delete in red at the far right.'))]
    states = []
    for label, inner in [('Docked', panel([('colour', 'Colour', 'g2')], colour_panel(96, True), w=230, h=150)),
                         ('Floating', panel([('colour', 'Colour', 'g2')], colour_panel(96, True), w=230, h=150, float_=True)),
                         ('Folded', f'<div style="width:230px">{panel([("dot", "Colour", "ember")], "", w=230, h=28)}</div>'),
                         ('Icon in the strip', f'<div class="row" style="gap:10px">{icon_strip([("dot", "Colour", "ember"), ("folder", "Layers", "info"), ("game", "Game preview", "g7")], active="dot")}<span class="mut" style="width:150px">Click opens the panel as a floating card. The pin docks it.</span></div>')]:
        states.append(f'<div style="display:flex;flex-direction:column;gap:8px"><b style="font-weight:600;color:{C["t2"]}">{label}</b>{inner}</div>')
    tok = [('Header', 28), ('Row', 30), ('Control', 22), ('Icon', 16), ('Tool button', 32), ('Hit area, pen', 28)]
    toks = ''.join(f'<div class="row" style="height:24px;gap:10px"><span class="lbl" style="width:110px">{n}</span><span style="height:10px;width:{v * 4}px;border-radius:2px;background:{C["ember"] if n == "Row" else "#4a3a31"}"></span><span class="mut">{v} px</span></div>' for n, v in tok)
    old = [('#6a3425', 'Button today'), ('#a8714f', 'Border today'), ('#160f0d', 'Panel today')]
    new = [('#241e1b', 'Control'), ('#2a221e', 'Separator'), ('#1a1614', 'Panel'), ('#151110', 'Header'), ('#0d0a09', 'Canvas back'), ('#33241c', 'Selected'), ('#ff7a2e', 'Ember: current'), ('#d44a00', 'Export only')]
    def chips(lst):
        return ''.join(f'<div style="display:flex;flex-direction:column;gap:4px;width:64px"><span style="height:34px;border-radius:5px;background:{c};box-shadow:inset 0 0 0 1px rgba(255,255,255,.08)"></span><span class="sm lbl">{n}</span><span class="sm mut">{c}</span></div>' for c, n in lst)
    groups = ''.join(f'<span class="row" style="gap:5px">{ic(n, C[c], 16)}<span class="sm lbl">{l}</span></span>' for n, l, c in [('move', 'Move', 'g7'), ('lasso', 'Select', 'g6'), ('brush', 'Paint', 'g2'), ('fill', 'Fill', 'g4'), ('text', 'Shape, text', 'g5'), ('pick', 'Pick', 'g8')])
    typ = (f'<div style="display:flex;flex-direction:column;gap:6px"><span style="font-size:12px;font-weight:600">Panel tab, 12 semibold</span><span>Body, rows and values, 12</span><span class="sm mut">Units, hints, keys, 11</span>'
           f'<span style="font:600 13px \'Chakra Petch\',sans-serif">Kiln, Chakra Petch: only the app mark</span></div>')
    h2 = lambda t: f'<h2 style="margin:0 0 12px;font-size:15px;font-weight:600">{t}</h2>'
    body = (f'<div class="k" style="width:{W}px;height:{H}px;background:{C["back"]};position:relative;padding:40px;box-sizing:border-box">'
            f'<h1 style="margin:0 0 6px;font-size:28px;font-weight:600">One panel frame, used by every panel</h1>'
            f'<p class="mut" style="margin:0 0 28px;font-size:13px">Panels are data (name, icon, size limits, body). The dock host draws the frame, so no panel builds its own header, sizes or menu.</p>'
            f'<div style="position:relative;height:500px;width:620px">{anat}' + ''.join(note(*m) for m in marks) + '</div>'
            f'<div style="position:absolute;left:720px;top:118px;width:840px;display:flex;flex-direction:column;gap:34px">'
            f'<div>{h2("Four states, one frame")}<div class="row" style="gap:22px;align-items:flex-start;flex-wrap:wrap">{"".join(states)}</div></div>'
            f'<div class="row" style="gap:48px;align-items:flex-start"><div>{h2("Sizes (tokens, never numbers in code)")}{toks}</div><div>{h2("Type")}{typ}</div></div>'
            f'<div>{h2("Quiet chrome: same warm coal, less colour")}<div class="row" style="gap:10px;align-items:flex-start;flex-wrap:wrap">{chips(old)}<span style="width:16px;align-self:center">{ic("chevr", C["t3"], 18)}</span>{chips(new)}</div></div>'
            f'<div>{h2("Colour means something")}<div class="row" style="gap:18px;flex-wrap:wrap">{groups}</div><p class="mut" style="margin:10px 0 0;max-width:720px">Tool icons keep their group colour. Ember marks only what is current (tool, tab, row, value) and the one Export button. The artwork is the most colourful thing on screen.</p></div>'
            f'</div>'
            f'<div style="position:absolute;left:40px;bottom:40px;width:620px">{h2("How it resizes")}'
            f'<div style="display:flex;flex-direction:column;gap:6px">'
            + ''.join(f'<div class="row" style="gap:10px"><span class="pill" style="width:96px;justify-content:center">{a}</span><span class="lbl">{b}</span></div>' for a, b in
                      [('1600 px +', 'Two docks: brushes left, colour, layers and game preview right'),
                       ('1200 to 1600', 'One right dock with tabs; the rest goes to the icon strip'),
                       ('under 1200', 'Icon strip only; panels open as floating cards, tool groups fold'),
                       ('Tab', 'Hides every panel; the canvas and the tool bar stay')])
            + '</div></div></div>')
    return 'Panel system', W, H, body

BOARDS = [('Main.dc.html', board_wide), ('Laptop.dc.html', board_laptop), ('Narrow.dc.html', board_narrow), ('System.dc.html', board_system)]

def _main():
    os.makedirs(OUT, exist_ok=True); os.makedirs(LOCAL, exist_ok=True)
    layout = {}; x = 0; y = 0
    pos = {'Main.dc.html': (0, 0), 'Laptop.dc.html': (2000, 0), 'Narrow.dc.html': (2000, 900), 'System.dc.html': (0, 1220), 'Behaviour.dc.html': (0, 2400), 'Tools.dc.html': (1720, 2400), 'InUse.dc.html': (3500, 0), 'More.dc.html': (3500, 1200)}
    for fn, f in BOARDS:
        title, w, h, body = f()
        open(f'{OUT}/{fn}', 'w').write(page(title, w, h, body))
        open(f'{LOCAL}/{fn.replace(".dc.html", ".html")}', 'w').write(page(title, w, h, body, local=True))
        layout[fn] = {"x": pos[fn][0], "y": pos[fn][1], "w": w, "h": h, "title": title}
        print(fn, len(body))
    json.dump(layout, open('/home/user/pm/layout.json', 'w'))

def keycap(k):
    return f'<span style="display:inline-flex;height:16px;padding:0 4px;border-radius:3px;box-shadow:inset 0 0 0 1px rgba(201,187,176,.55);font-size:11px;align-items:center;color:{C["t2"]}">{k}</span>'

def tip(name, keys):
    return (f'<div class="row" style="height:26px;padding:0 8px;border-radius:5px;background:#2a2320;box-shadow:0 6px 18px rgba(0,0,0,.5);gap:8px;width:max-content">'
            f'<span>{name}</span>{"".join(keycap(k) for k in keys)}</div>')

def card(title, rule, demo, w=480, h=300):
    return (f'<div style="width:{w}px;height:{h}px;box-sizing:border-box;background:{C["dock"]};border-radius:8px;padding:16px;display:flex;flex-direction:column;gap:12px">'
            f'<h2 style="margin:0;font-size:15px;font-weight:600">{title}</h2><p class="lbl" style="margin:0;font-size:12px;line-height:1.5">{rule}</p>'
            f'<div style="flex:1;min-height:0;border-radius:6px;background:{C["bg"]};padding:16px;display:flex;flex-direction:column;gap:10px;justify-content:center;position:relative">{demo}</div></div>')

def board_behaviour():
    W, H = 1600, 1100
    def b(label, st, extra=''):
        return f'<div style="display:flex;flex-direction:column;gap:6px;align-items:center"><span class="row" style="height:28px;padding:0 12px;border-radius:4px;gap:6px;white-space:nowrap;{st}">Merge</span><span class="sm mut">{label}</span>{extra}</div>'
    states = ('<div class="row" style="gap:14px;justify-content:center">'
              + b('Rest', f'background:{C["ctl"]}') + b('Hover', f'background:{C["hov"]}') + b('Pressed', f'background:#3a302a;box-shadow:inset 0 1px 2px rgba(0,0,0,.5)')
              + b('Key focus', f'background:{C["ctl"]};box-shadow:0 0 0 2px {C["bg"]},0 0 0 4px {C["ember"]}') + b('Off', f'background:{C["ctl"]};opacity:.4') + '</div>'
              + f'<p class="sm mut" style="margin:6px 0 0;text-align:center">Off controls still show a tooltip saying why: "Pick a layer first".</p>')
    hover = (f'<div class="row" style="gap:6px;justify-content:center">{ibtn("pencil", "Pencil", C["g2"], s=32, isz=18)}<span style="position:relative;display:inline-flex">'
             f'<button class="ib" style="width:32px;height:32px;background:{C["hov"]}">{ic("eraser", C["g2"], 18)}</button>'
             f'<span style="position:absolute;left:0;top:40px">{tip("Eraser", ["E"])}</span></span>{ibtn("smudge", "Smudge", C["g2"], s=32, isz=18)}</div>'
             f'<div style="height:30px"></div><p class="sm mut" style="margin:0;text-align:center">Tooltip after 500 ms, below the control, never over the pointer. Name plus keys, the same everywhere.</p>')
    still = (f'<div class="row" style="gap:20px;justify-content:center;align-items:flex-start">'
             f'<div style="display:flex;flex-direction:column;gap:6px;width:170px"><span class="sm mut">Value changes width</span>'
             f'<div class="bar" style="flex:none"><b style="width:9%"></b><span class="lbl">Size</span><span>9 px</span></div>'
             f'<div class="bar" style="flex:none"><b style="width:100%"></b><span class="lbl">Size</span><span>100 px</span></div><span class="sm" style="color:{C["ok"]}">Fixed width, tabular figures</span></div>'
             f'<div style="display:flex;flex-direction:column;gap:6px;width:170px"><span class="sm mut">Row under the pointer</span>'
             f'<div class="row" style="height:30px;padding:0 8px;background:{C["hov"]};border-radius:4px"><span style="flex:1">Near hills</span>{ic("eye", C["t2"], 14)}{ic("more", C["t2"], 14, 2.4)}</div>'
             f'<span class="sm" style="color:{C["ok"]}">Hover shows its actions in space it already had: no shift, no bold</span></div></div>')
    pop = (f'<div style="position:relative;height:150px">'
           f'<span style="position:absolute;left:10px;top:4px">{ibtn("brush", "Brushes", C["ember"], on=True, s=30, isz=16)}</span>'
           f'<span style="position:absolute;left:24px;top:34px;width:0;height:0;border:6px solid transparent;border-bottom-color:#2a2320"></span>'
           f'<div style="position:absolute;left:0;top:46px;width:250px;border-radius:8px;background:#2a2320;box-shadow:0 14px 36px rgba(0,0,0,.55);padding:6px">'
           + ''.join(f'<div class="row" style="height:28px;padding:0 8px;border-radius:4px;{"background:%s" % C["sel"] if i == 0 else ""}"><span style="flex:1">{n}</span>{stroke_svg(k, 90, 18)}</div>' for i, (n, k) in enumerate(BRUSHES[:3]))
           + f'</div><div style="position:absolute;left:280px;top:50px;width:150px" class="sm lbl">Opens at its button, never moves. Esc or a click outside closes it. {ic("pin", C["t2"], 12)} Pin docks it.</div></div>')
    toast = (f'<div style="height:120px;position:relative;border-radius:4px;background:url({BLOB}) center/cover">'
             f'<div class="row" style="position:absolute;left:50%;bottom:10px;transform:translateX(-50%);height:32px;padding:0 6px 0 12px;border-radius:16px;background:rgba(26,22,20,.95);box-shadow:0 6px 20px rgba(0,0,0,.5);gap:10px;white-space:nowrap">'
             f'{ic("merge", C["t2"], 14)}<span>Merged Shading into Near hills</span><button class="row" style="height:24px;padding:0 10px;border-radius:12px;background:{C["ctl"]};gap:6px">{ic("undo", C["t2"], 13)}Undo{keycap("Ctrl Z")}</button></div></div>'
             f'<p class="sm mut" style="margin:0">Every action says what it did, in place, with Undo. It fades after 4 s and never covers the tool bar.</p>')
    danger = (f'<div style="width:330px;align-self:center;border-radius:8px;background:{C["dock"]};box-shadow:0 14px 36px rgba(0,0,0,.55),0 0 0 1px #3a2f29">'
              f'<div class="row" style="height:36px;padding:0 12px;border-bottom:1px solid {C["line"]}">{ic("trash", C["danger"], 15)}<b style="font-weight:600">Delete layer "Shading"?</b></div>'
              f'<p class="lbl" style="margin:10px 12px">It has 1,284 strokes. Ctrl Z brings it back.</p>'
              f'<div class="row" style="padding:0 12px 12px;justify-content:flex-end;gap:8px"><span class="row" style="height:28px;padding:0 12px;border-radius:4px;background:{C["ctl"]}">Cancel{keycap("Esc")}</span>'
              f'<span class="row" style="height:28px;padding:0 12px;border-radius:4px;background:#8f2b22;color:#fff;font-weight:600;gap:6px">Delete layer{keycap("Enter")}</span></div></div>')
    drag = (f'<div style="width:260px;align-self:center;background:{C["dock"]};border-radius:4px;overflow:hidden;position:relative">'
            + ''.join(f'<div class="row" style="height:30px;padding:0 8px;gap:8px">{ic("eye", C["t2"], 14)}<span style="width:26px;height:18px;border-radius:3px;background:{t}"></span>{n}</div>' for n, t in [('Foreground trees', 'linear-gradient(#121b15,#24392f)'), ('Near hills', 'linear-gradient(#2f4a46,#4f6d78)'), ('Sky', 'linear-gradient(#1f3b5c,#e9a46a)')])
            + f'<span style="position:absolute;left:6px;right:6px;top:29px;height:2px;background:{C["ember"]}"></span>'
            f'<div class="row" style="position:absolute;left:150px;top:16px;height:30px;padding:0 10px;border-radius:4px;background:{C["sel"]};opacity:.92;box-shadow:0 8px 20px rgba(0,0,0,.5);gap:8px">{ic("move", C["t2"], 13)}Sun glow</div></div>'
            f'<p class="sm mut" style="margin:0;text-align:center">Drag shows where it will land. Rows open a gap only on drop, so nothing slides under the pen.</p>')
    preview = (f'<div class="row" style="gap:12px;align-items:stretch;height:150px">'
               f'<div style="flex:1;border-radius:4px;background:url({BLOB}) center/cover;filter:saturate(1.6) hue-rotate(-12deg)"></div>'
               f'<div style="width:190px;border-radius:8px;background:{C["dock"]};display:flex;flex-direction:column">'
               f'<div class="row" style="height:28px;padding:0 8px;border-bottom:1px solid {C["line"]}">{ic("sliders", C["g4"], 13)}<b style="font-weight:600">Hue and saturation</b></div>'
               f'<div style="padding:8px;display:flex;flex-direction:column;gap:6px;flex:1"><div class="bar" style="flex:none"><b style="width:40%"></b><span class="lbl">Hue</span><span>-12°</span></div><div class="bar" style="flex:none"><b style="width:80%"></b><span class="lbl">Saturation</span><span>+60</span></div></div>'
               f'<div class="row" style="padding:0 8px 8px;justify-content:flex-end;gap:6px"><span class="row" style="height:24px;padding:0 10px;border-radius:4px;background:{C["ctl"]}">Cancel</span><span class="row" style="height:24px;padding:0 10px;border-radius:4px;background:#4a3a30;font-weight:600">Apply to layer</span></div></div></div>'
               f'<p class="sm mut" style="margin:0">Live on the canvas, beside it, never over it. Cancel puts back every pixel.</p>')
    empty = (f'<div style="width:260px;align-self:center;background:{C["dock"]};border-radius:4px;padding:8px">'
             f'<div class="pill" style="height:24px;margin-bottom:8px">{ic("search", C["t3"], 13)}<span>charc</span></div>'
             f'<div style="display:flex;flex-direction:column;align-items:center;gap:8px;padding:12px 0">{ic("brush", C["t3"], 22)}<span class="lbl">No brush matches "charc"</span>'
             f'<span class="row" style="height:26px;padding:0 10px;border-radius:4px;background:{C["ctl"]};gap:6px">{ic("close", C["t2"], 12)}Clear search</span></div></div>'
             f'<p class="sm mut" style="margin:0;text-align:center">An empty or failed state says what happened and gives the button that fixes it.</p>')
    cards = [('Five states, one look', 'Every control has rest, hover, pressed, keyboard focus and off. Hover is a lighter fill, never a new colour or size.', states),
             ('Hover helps, it does not shout', 'Hover lightens the target and, after a pause, names it with its keys.', hover),
             ('Nothing moves under the pointer', 'Sizes never depend on the value or the hover. Panels never resize themselves.', still),
             ('Popovers stay put', 'Short lists open as a card anchored to their button. Anything you work in for long is a panel.', pop),
             ('Say what happened', 'One toast per action, with Undo and its keys.', toast),
             ('Ask only when it cannot be undone', 'Name the thing, say what is lost, put the safe choice first. Esc cancels, Enter confirms.', danger),
             ('Drag shows the landing spot', 'A 2 px line marks the drop. The dragged row follows the pointer, half see-through.', drag),
             ('Preview, then commit', 'Adjustments preview live. Apply names its target.', preview),
             ('Empty and error states help', 'Never a blank panel.', empty)]
    grid = ''.join(card(t, r, d) for t, r, d in cards)
    body = (f'<div class="k" style="width:{W}px;height:{H}px;background:{C["back"]};padding:40px;box-sizing:border-box">'
            f'<h1 style="margin:0 0 6px;font-size:28px;font-weight:600">How it behaves: calm, predictable, out of the way</h1>'
            f'<p class="mut" style="margin:0 0 24px;font-size:13px">These rules hold in every Kiln module. Motion: hover 80 ms, popover 120 ms, tooltip delay 500 ms. Nothing animates while you draw.</p>'
            f'<div style="display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:20px">{grid}</div></div>')
    return 'How it behaves', W, H, body

BOARDS.append(('Behaviour.dc.html', board_behaviour))

P.update({
 'dither': 'M4 4h4v4H4zM12 4h4v4h-4zM8 8h4v4H8zM16 8h4v4h-4zM4 12h4v4H4zM12 12h4v4h-4zM8 16h4v4H8zM16 16h4v4h-4z',
 'spray': 'M9 9h6v12H9zM10 9V6h4v3M17 5h.01M20 3h.01M20 7h.01M17 9h.01M21 10h.01',
 'line': 'M5 19L19 5M5 19h.01M19 5h.01',
 'ellipse': 'M12 6c4.4 0 8 2.7 8 6s-3.6 6-8 6-8-2.7-8-6 3.6-6 8-6z',
 'plusb': 'M12 7v10M7 12h10', 'minusb': 'M7 12h10',
 'resize': 'M5 5l14 14M5 5h5M5 5v5M19 19h-5M19 19v-5',
 'rot': 'M5 12a7 7 0 0112-5M17 3v4h-4',
})

TOOLSET = [('Paint', 'g2', [('brush', 'Brush', 'P'), ('pencil', 'Pixel pencil', 'B'), ('eraser', 'Eraser', 'E'), ('spray', 'Spray', 'S'), ('dither', 'Dither', 'D'), ('smudge', 'Smudge', 'K'), ('blur', 'Blur', 'N')]),
           ('Fill', 'g4', [('fill', 'Fill', 'G'), ('gradient', 'Gradient', 'J')]),
           ('Shapes and text', 'g5', [('line', 'Line', 'L'), ('rect', 'Rectangle', 'R'), ('ellipse', 'Ellipse', 'O'), ('text', 'Text', 'U')]),
           ('Select', 'g6', [('rect', 'Select', 'M'), ('lasso', 'Lasso', 'Q'), ('wand', 'Magic wand', 'W')]),
           ('Move', 'g7', [('move', 'Move layer', 'V'), ('transform', 'Free transform', 'Ctrl T')]),
           ('Pick', 'g8', [('pick', 'Picker', 'I')]),
           ('View', 't2', [('hand', 'Pan', 'Space'), ('zoom', 'Zoom', 'Ctrl Space')])]

def cursor(glyph=None, col='#fff', ring=None, badge=None, cross=True):
    # A Kiln cursor: a precise hotspot (small cross) with the tool's glyph beside it, white with a dark halo.
    halo = 'filter:drop-shadow(0 0 1px #000) drop-shadow(0 0 1px #000)'
    out = f'<span style="position:relative;display:inline-block;width:56px;height:56px">'
    if ring:
        out += f'<span style="position:absolute;left:{28 - ring}px;top:{28 - ring}px;width:{ring * 2}px;height:{ring * 2}px;border-radius:50%;border:1px solid #fff;box-shadow:0 0 0 1px rgba(0,0,0,.7),inset 0 0 0 1px rgba(0,0,0,.7)"></span>'
    if cross:
        out += (f'<svg width="56" height="56" style="position:absolute;left:0;top:0;{halo}" aria-hidden="true"><path d="M28 21v5M28 30v5M21 28h5M30 28h5" stroke="#fff" stroke-width="1.4"/></svg>')
    if glyph:
        out += f'<span style="position:absolute;left:33px;top:33px;{halo}">{ic(glyph, col, 15, 1.8)}</span>'
    if badge:
        out += f'<span style="position:absolute;left:22px;top:34px;{halo}">{ic(badge, "#fff", 11, 2.4)}</span>'
    return out + '</span>'

def ctx_bar(glyph, name, gcol, parts):
    badge = (f'<span class="row" style="height:26px;padding:0 10px 0 8px;border-radius:4px;background:{C["field"]};gap:6px;flex:none">{ic(glyph, C[gcol], 15)}<b style="font-weight:600">{name}</b></span>')
    return (f'<div class="row" style="height:36px;padding:0 8px;background:{C["dock"]};border-radius:6px;gap:10px;overflow:hidden">{badge}<span class="sep"></span>{"".join(parts)}</div>')

def bar(l, v, pct, wd=110):
    return f'<div class="row" style="gap:6px;flex:none"><span class="lbl">{l}</span><div class="bar" style="width:{wd}px;flex:none"><b style="width:{pct}%"></b><span></span><span>{v}</span></div></div>'

def seg(items, on=0):
    return '<div class="row" style="gap:2px;flex:none;padding:2px;border-radius:5px;background:%s">' % C['field'] + ''.join(
        f'<span class="row" title="{t}" style="height:22px;padding:0 6px;border-radius:4px;gap:4px;{"background:%s;color:%s" % (C["hov"], C["t1"]) if i == on else "color:%s" % C["t2"]}">{ic(g, C["t1"] if i == on else C["t3"], 13) if g else ""}{t if not g else ""}</span>' for i, (g, t) in enumerate(items)) + '</div>'

def chk(label, on):
    return f'<span class="row" style="gap:6px;flex:none"><span style="width:14px;height:14px;border-radius:3px;{"background:%s" % C["fill"] if on else "box-shadow:inset 0 0 0 1px %s" % C["t3"]};display:inline-flex;align-items:center;justify-content:center">{ic("chevr", "#fff", 10, 3) if False else ("<svg width=10 height=10 viewBox=\'0 0 24 24\' fill=none stroke=#fff stroke-width=4><path d=\'M5 12l5 5 9-10\'/></svg>" if on else "")}</span><span class="lbl">{label}</span></span>'

def board_tools():
    W, H = 1600, 1290
    h2 = lambda t, sub: f'<h2 style="margin:0 0 4px;font-size:17px;font-weight:600">{t}</h2><p class="mut" style="margin:0 0 14px">{sub}</p>'
    # 1. cursors
    curs = [('Brush', cursor(None, ring=14)), ('Small brush, under 4 px', cursor('brush', '#fff')), ('Pixel pencil', cursor(None, ring=0) .replace('', '') if False else f'<span style="position:relative;display:inline-block;width:56px;height:56px"><span style="position:absolute;left:24px;top:24px;width:8px;height:8px;box-shadow:0 0 0 1px #fff,0 0 0 2px #000"></span></span>'),
            ('Eraser', cursor(None, ring=12).replace('border:1px solid #fff', 'border:1px dashed #fff')), ('Fill', cursor('fill')), ('Gradient', cursor('gradient')),
            ('Line, shapes', cursor('line')), ('Text', cursor('text', cross=False).replace('left:33px;top:33px', 'left:20px;top:20px')), ('Select', cursor('rect')),
            ('Add to selection  Shift', cursor('rect', badge='plusb')), ('Take away  Alt', cursor('lasso', badge='minusb')), ('Magic wand', cursor('wand')),
            ('Move', cursor('move', cross=False).replace('left:33px;top:33px', 'left:20px;top:20px')), ('Picker  Alt', cursor('pick')), ('Smudge, blur', cursor(None, ring=16).replace('border:1px solid #fff', 'border:1px solid #fff;background:rgba(255,255,255,.06)')),
            ('Pan  Space', cursor('hand', cross=False).replace('left:33px;top:33px', 'left:20px;top:20px')), ('Over a corner handle', cursor('resize', cross=False).replace('left:33px;top:33px', 'left:20px;top:20px')), ('Outside: rotate', cursor('rot', cross=False).replace('left:33px;top:33px', 'left:20px;top:20px'))]
    cgrid = ''.join(f'<div style="display:flex;flex-direction:column;align-items:center;gap:6px"><div style="width:96px;height:96px;border-radius:6px;background:url({BLOB}) {30 + i * 7}% 70%/900px;display:flex;align-items:center;justify-content:center"><span style="transform:scale(1.5);display:inline-flex">{c}</span></div><span class="sm lbl" style="text-align:center;max-width:90px">{n}</span></div>' for i, (n, c) in enumerate(curs))
    cur_block = (f'<div>{h2("Every tool has its own cursor", "Kiln draws them itself (the system has no bucket or picker). A cross marks the exact pixel; the tool glyph sits off the hotspot so it never hides what you hit. White with a dark halo reads on any picture. Shown here at 1.5x.")}'
                 f'<div style="display:grid;grid-template-columns:repeat(9,minmax(0,1fr));gap:14px 8px">{cgrid}</div></div>')
    # 2. context bars
    bars = [
        ctx_bar('brush', 'Brush', 'g2', [f'<button class="pill" style="height:24px">{stroke_svg("pencil", 40, 14)}Soft pencil{ic("chev", C["t3"], 12)}</button>', bar('Size', '24 px', 34), bar('Opacity', '80 %', 80), bar('Flow', '100 %', 100), bar('Smoothing', '30 %', 30), ibtn('pressure', 'Pressure changes size', C['g2'], True), ibtn('mirror', 'Mirror', C['g2']), ibtn('alock', 'Lock transparent pixels', C['g2'])]),
        ctx_bar('fill', 'Fill', 'g4', [bar('Tolerance', '12', 12), seg([(None, 'This layer'), (None, 'All layers')]), chk('Touching only', True), chk('Soft edge', False), bar('Grow', '1 px', 10, 80), ibtn('alock', 'Lock transparent pixels', C['g4'])]),
        ctx_bar('gradient', 'Gradient', 'g4', [f'<span class="row" style="width:120px;height:20px;border-radius:4px;background:linear-gradient(90deg,#d9622b,#e8dccd);flex:none"></span>', seg([('line', 'Linear'), ('ellipse', 'Radial'), ('rot', 'Angle')]), seg([(None, 'Colours'), (None, 'To clear')]), chk('Dither', True), bar('Opacity', '100 %', 100)]),
        ctx_bar('rect', 'Rectangle', 'g5', [seg([(None, 'Outline'), (None, 'Filled'), (None, 'Both')], 1), bar('Line', '3 px', 15, 80), bar('Corners', '8 px', 20, 80), chk('From centre  Alt', False), chk('Square  Shift', False), f'<span class="pill">W 320  H 180 px</span>']),
        ctx_bar('lasso', 'Lasso', 'g6', [seg([('rect', 'New'), ('plusb', 'Add  Shift'), ('minusb', 'Take away  Alt'), ('mask', 'Overlap')]), bar('Feather', '0 px', 0, 80), chk('Smooth edge', True), seg([('lasso', 'Freehand'), ('line', 'Polygon')]), '<span style="flex:1"></span>', f'<span class="pill">Select all  Ctrl A</span>']),
        ctx_bar('text', 'Text', 'g5', [f'<button class="pill" style="height:24px;width:130px;justify-content:space-between">Inter{ic("chev", C["t3"], 12)}</button>', bar('Size', '48 px', 30, 90), seg([(None, 'B'), (None, 'I')], -1), seg([(None, 'Left'), (None, 'Centre'), (None, 'Right')]), bar('Line', '1.2', 40, 70), chk('Pixel font, no blur', False)]),
        ctx_bar('transform', 'Free transform', 'g7', [f'<span class="pill">X 412  Y 198</span>', f'<span class="pill">W 100 %  H 100 %</span>', f'<span class="pill">{ic("rot", C["t3"], 12)}0°</span>', seg([(None, 'Smooth'), (None, 'Pixel')], 1), chk('Keep ratio', True), '<span style="flex:1"></span>', f'<span class="row" style="height:26px;padding:0 10px;border-radius:4px;background:{C["ctl"]};gap:6px">Cancel{keycap("Esc")}</span>', f'<span class="row" style="height:26px;padding:0 10px;border-radius:4px;background:#4a3a30;font-weight:600;gap:6px">Apply{keycap("Enter")}</span>']),
    ]
    bar_block = f'<div>{h2("The tool bar changes with the tool", "Same place, same height, same order: the tool, then its main values, then its switches. Only what this tool uses; the rest of its settings open from the tool bar menu.")}<div style="display:flex;flex-direction:column;gap:8px">{"".join(bars)}</div></div>'
    # 3. flyout + behaviour rules
    fly = (f'<div style="position:relative;width:300px;height:230px;flex:none">'
           f'<div style="position:absolute;left:0;top:0;width:40px;background:{C["dock"]};border-radius:6px;display:flex;flex-direction:column;align-items:center;padding:6px 0;gap:2px">'
           + ''.join(f'<button class="ib" style="position:relative;width:32px;height:32px;{"background:%s" % C["esoft"] if n == "brush" else ""}">{ic(n, C["ember"] if n == "brush" else C[c], 18)}<span style="position:absolute;right:3px;bottom:3px;border-left:4px solid transparent;border-bottom:4px solid {C["t3"]}"></span></button>' for n, c in [('move', 'g7'), ('rect', 'g6'), ('brush', 'g2'), ('fill', 'g4'), ('line', 'g5'), ('pick', 'g8')])
           + '</div>'
           f'<div style="position:absolute;left:48px;top:72px;width:220px;border-radius:8px;background:#2a2320;box-shadow:0 14px 36px rgba(0,0,0,.55);padding:6px">'
           + ''.join(f'<div class="row" style="height:28px;padding:0 8px;border-radius:4px;gap:10px;{"background:%s" % C["sel"] if i == 0 else ""}">{ic(g, C["g2"], 15)}<span style="flex:1">{n}</span>{keycap(k)}</div>' for i, (g, n, k) in enumerate(TOOLSET[0][2]))
           + '</div></div>')
    rules = [('Hold a key for a moment, let go to go back', 'Hold I to pick, Space to pan, Ctrl Space to zoom, E to erase; the cursor shows the borrowed tool; release returns to the brush with its settings.'),
             ('Each tool keeps its own settings', 'Eraser size is not brush size. Switching never changes another tool.'),
             ('See it before it happens', 'Line, shapes and gradients draw a live outline with handles and a size readout. Enter or a click applies, Esc drops it.'),
             ('Esc always backs out one step', 'It cancels the stroke, shape, transform or selection in progress, never more.'),
             ('Group flyout', 'Press and hold, or right-click, a tool button to see its group with keys. The column shows the last tool used in each group.'),
             ('The switch is visible', 'On a key press the new tool name shows for 1 s beside the cursor, then fades. The tool bar swaps in place without moving the canvas.')]
    rl = ''.join(f'<div style="display:flex;gap:10px"><span style="width:6px;height:6px;border-radius:3px;background:{C["ember"]};margin-top:6px;flex:none"></span><div><b style="font-weight:600">{t}</b><p class="lbl" style="margin:2px 0 0">{d}</p></div></div>' for t, d in rules)
    beh = (f'<div>{h2("How tools behave", "Fast for experts, discoverable for everyone, and nothing surprising.")}'
           f'<div class="row" style="gap:28px;align-items:flex-start">{fly}<div style="display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:14px 28px;flex:1">{rl}</div></div></div>')
    body = (f'<div class="k" style="width:{W}px;height:{H}px;background:{C["back"]};padding:40px;box-sizing:border-box;display:flex;flex-direction:column;gap:34px">'
            f'<h1 style="margin:0;font-size:28px;font-weight:600">Tools: a cursor, a tool bar and a behaviour for each</h1>'
            + cur_block + bar_block + beh + '</div>')
    return 'Tools', W, H, body

BOARDS.append(('Tools.dc.html', board_tools))


def qa(n):
    return f'<span style="display:inline-flex;height:16px;padding:0 5px;border-radius:8px;background:#ff7a2e;color:#1a0d08;font:600 10px Inter,sans-serif;align-items:center;flex:none">QA-{n}</span>'

def tagat(x, y, n):
    return f'<span style="position:absolute;left:{x}px;top:{y}px;z-index:5">{qa(n)}</span>'

def menu_list(items, w=230):
    out = ''
    for it in items:
        if it == '-':
            out += f'<div style="height:1px;background:{C["line"]};margin:4px 6px"></div>'; continue
        g, t, k, c = (it + (None,) * 4)[:4]
        out += (f'<div class="row" style="height:26px;padding:0 8px;border-radius:4px;gap:8px">{ic(g, C[c] if c else C["t2"], 14) if g else "<span style=width:14px></span>"}'
                f'<span style="flex:1;white-space:nowrap">{t}</span>{(keycap(k) if k and k != ">" else "") }{ic("chevr", C["t3"], 12) if k == ">" else ""}</div>')
    return f'<div style="width:{w}px;border-radius:8px;background:#2a2320;box-shadow:0 14px 36px rgba(0,0,0,.6),0 0 0 1px #3a2f29;padding:5px">{out}</div>'

def board_inuse():
    W, H = 1920, 1080
    # module bar with a workspace switcher
    mb = module_bar(W).replace('<span class="row sm mut" style="gap:5px;margin:0 8px">',
        f'<button class="pill" style="height:24px;margin-right:8px">{ic("grid", C["t3"], 12)}Workspace: Painting{ic("chev", C["t3"], 12)}</button><span class="row sm mut" style="gap:5px;margin:0 8px">', 1)
    tb = ctx_bar('transform', 'Free transform', 'g7', [f'<span class="pill">X 412  Y 198</span>', f'<span class="pill">W 112 %  H 112 %</span>', f'<span class="pill">{ic("rot", C["t3"], 12)}-8°</span>', seg([(None, 'Smooth'), (None, 'Pixel')], 0), chk('Keep ratio', True), '<span style="flex:1"></span>', f'<span class="row" style="height:26px;padding:0 10px;border-radius:4px;background:{C["ctl"]};gap:6px">Cancel{keycap("Esc")}</span>', f'<span class="row" style="height:26px;padding:0 10px;border-radius:4px;background:#4a3a30;font-weight:600;gap:6px">Apply{keycap("Enter")}</span>']).replace('border-radius:6px;gap:10px', 'border-radius:0;gap:10px;border-bottom:1px solid #080606')
    # canvas with rulers, guides, transform box + rotate handles and the selection bar
    ruler_h = ''.join(f'<span style="position:absolute;left:{i * 50}px;bottom:0;width:1px;height:{8 if i % 2 else 12}px;background:#5a4a40"></span>' + (f'<span class="sm mut" style="position:absolute;left:{i * 50 + 3}px;top:1px;font-size:9px">{i * 100}</span>' if i % 2 == 0 else '') for i in range(30))
    ruler_v = ''.join(f'<span style="position:absolute;top:{i * 50}px;right:0;height:1px;width:{8 if i % 2 else 12}px;background:#5a4a40"></span>' for i in range(20))
    hx, hy, hw, hh = 520, 300, 300, 200
    handles = ''.join(f'<span style="position:absolute;left:{x - 4}px;top:{y - 4}px;width:8px;height:8px;background:#fff;box-shadow:0 0 0 1px #000"></span>' for x, y in [(0, 0), (hw / 2, 0), (hw, 0), (0, hh / 2), (hw, hh / 2), (0, hh), (hw / 2, hh), (hw, hh)])
    rot = ''.join(f'<span style="position:absolute;left:{x - 6}px;top:{y - 6}px;width:12px;height:12px;border-radius:6px;background:#fff;box-shadow:0 0 0 1px #000;display:flex;align-items:center;justify-content:center">{ic("rot", "#000", 9, 3)}</span>' for x, y in [(-16, -16), (hw + 16, -16), (hw + 16, hh + 16), (-16, hh + 16)])
    tbox = (f'<div style="position:absolute;left:{hx}px;top:{hy}px;width:{hw}px;height:{hh}px;transform:rotate(-8deg);outline:1px solid #fff;box-shadow:0 0 0 1px #000">{handles}{rot}'
            f'<span style="position:absolute;left:50%;top:50%;width:10px;height:10px;margin:-5px;border-radius:5px;border:1px solid #fff;box-shadow:0 0 0 1px #000"></span></div>')
    selbar = (f'<div class="row" style="position:absolute;left:{hx - 30}px;top:{hy + hh + 62}px;height:34px;padding:0 4px;border-radius:17px;background:rgba(26,22,20,.95);box-shadow:0 8px 24px rgba(0,0,0,.5),0 0 0 1px #2a221e;gap:2px">'
              + ''.join(f'<button class="row" title="{t}" style="height:28px;padding:0 9px;border-radius:14px;gap:6px">{ic(g, C[c], 14)}<span>{t}</span></button>' for g, t, c in [('fill', 'Fill', 'g4'), ('transform', 'Transform', 'g7'), ('close', 'Deselect', 't2'), ('swap', 'Invert', 't2'), ('plus', 'Grow', 't2'), ('minusb', 'Shrink', 't2')])
              + ibtn('more', 'More selection actions', C['t2'], s=28, isz=14) + '</div>')
    guides = f'<span style="position:absolute;left:0;right:0;top:250px;height:1px;background:#3fc4b2;opacity:.85"></span><span style="position:absolute;top:0;bottom:0;left:700px;width:1px;background:#3fc4b2;opacity:.85"></span>'
    cv = (f'<div style="flex:1;min-width:0;position:relative;background:{C["bg"]};overflow:hidden">'
          f'<div style="position:absolute;left:0;top:0;right:0;height:18px;background:{C["head"]};border-bottom:1px solid {C["gap"]};overflow:hidden;padding-left:18px"><div style="position:relative;height:18px">{ruler_h}</div></div>'
          f'<div style="position:absolute;left:0;top:18px;bottom:0;width:18px;background:{C["head"]};border-right:1px solid {C["gap"]};overflow:hidden"><div style="position:relative;height:100%">{ruler_v}</div></div>'
          f'<div style="position:absolute;left:18px;top:18px;right:0;bottom:0;display:flex;align-items:center;justify-content:center">'
          f'<div style="position:relative;width:1088px;height:612px;flex:none;background:url({BLOB}) center/cover;box-shadow:0 10px 40px rgba(0,0,0,.6)">{guides}{tbox}{selbar}'
          + tagat(hx + hw + 30, hy - 30, '0212') + tagat(hx + 470, hy + hh + 70, '0181') + tagat(710, 225, '0186') + '</div></div></div>')
    # layers with multi-select and the right-click menu
    rows = []
    for i, (ind, name, th, vis, ex, sel, folder) in enumerate(LAYERS):
        selx = name in ('Near hills', 'Shading')
        bg = f'background:{C["sel"]};box-shadow:inset 2px 0 {C["t2"]};' if selx else ''
        thumb = (f'<span style="width:30px;height:22px;border-radius:3px;flex:none;background:{th}"></span>' if th else f'<span style="width:30px;height:22px;display:flex;align-items:center;justify-content:center">{ic("folder", C["g2"], 16)}</span>')
        rows.append(f'<div class="row" style="height:34px;padding:0 8px 0 3px;gap:6px;{bg}">' + ibtn('eye' if vis else 'eyeoff', 'Show or hide. Alt click shows only this layer', C['t2'] if vis else C['t3'], s=24, isz=14) + f'<span style="width:{ind * 14}px;flex:none"></span>' + (ic('chev', C['t3'], 12) if folder else '') + thumb + f'<span style="flex:1">{name}</span>{"".join(ic(e, C["t3"], 13) for e in ex)}</div>')
    lb = (f'<div class="row" style="padding:6px 8px;gap:6px"><button class="pill" style="flex:1;justify-content:space-between">Normal{ic("chev", C["t3"], 12)}</button><div class="bar" style="flex:0 0 92px"><b style="width:100%"></b><span class="mut">Opacity</span><span>100</span></div></div>'
          f'<div class="row sm" style="height:24px;padding:0 8px;color:{C["t2"]};gap:6px;background:{C["field"]}">2 layers picked<span style="flex:1"></span><span class="mut">Ctrl or Shift click</span></div>'
          f'<div style="flex:1;overflow:hidden;border-top:1px solid {C["line"]}">{"".join(rows)}</div>')
    lf = (''.join(ibtn(n, l, col, s=26, isz=15) for n, l, col in [('plus', 'New layer', C['ok']), ('folder', 'Group picked layers  Ctrl G', C['g2']), ('mask', 'Add mask', C['t2']), ('merge', 'Merge picked  Ctrl E', C['t2'])]) + '<span style="flex:1"></span>' + ibtn('trash', 'Delete picked layers', C['danger'], s=26, isz=15))
    cm = menu_list([('plus', 'New layer above', 'Ctrl Shift N', 'ok'), ('plus', 'New layer below', None, 'ok'), ('folder', 'Group 2 layers', 'Ctrl G', 'g2'), ('copy' if False else 'swatch', 'Duplicate', 'Ctrl J'), ('text', 'Rename', 'F2'), '-',
                    ('clip', 'Clip to layer below', 'Ctrl Alt G'), ('lock', 'Lock', None), ('rect', 'Select pixels', 'Ctrl click', 'g6'), '-', ('merge', 'Merge 2 layers', 'Ctrl E'), ('trash', 'Delete 2 layers', 'Del', 'danger')], 250)
    right = (f'<div style="width:304px;flex:none;display:flex;flex-direction:column;border-left:1px solid {C["gap"]};position:relative">'
             + panel([('colour', 'Colour', 'g2'), ('swatch', 'Swatches', 't3')], colour_panel(130, True), h=170)
             + split() + panel([('folder', 'Layers', 'info'), ('history', 'History', 't3')], lb, footer=lf, flex='1 1 0') + '</div>')
    menu = f'<div style="position:absolute;right:250px;top:560px;z-index:6">{cm}</div>' + f'<span style="position:absolute;left:1404px;top:550px;z-index:7">{qa("0182")}</span>'
    body = (f'<div class="k" style="width:{W}px;height:{H}px;display:flex;flex-direction:column;background:{C["bg"]};overflow:hidden;position:relative">'
            + shell_bar(W) + mb + tb
            + f'<div style="flex:1;min-height:0;display:flex">{tool_col(compact=True).replace(ic("brush", C["ember"], 18), ic("brush", C["g2"], 18)).replace("background:rgba(255,122,46,.15);", "", 1)}{cv}{right}{icon_strip([("game", "Game preview", "g7"), ("nav", "Navigator", "t2"), ("ref", "References", "g6"), ("frames", "Frames", "g7")])}</div>'
            + status_bar(W) + menu + f'<span style="position:absolute;left:1500px;top:44px;z-index:7">{qa("0202")}</span></div>')
    return 'Paint in use', W, H, body

def board_more():
    W, H = 1600, 1010
    h2 = lambda t, n: f'<div class="row" style="gap:8px;margin-bottom:10px"><h2 style="margin:0;font-size:15px;font-weight:600">{t}</h2>{"".join(qa(x) for x in n)}</div>'
    # brush library
    cats = ''.join(f'<div class="row" style="height:28px;padding:0 8px;border-radius:4px;gap:8px;{"background:%s;box-shadow:inset 2px 0 %s" % (C["sel"], C["t2"]) if i == 1 else ""}">{ic(g, C[c], 14)}<span style="flex:1">{t}</span><span class="sm mut">{n}</span></div>'
                   for i, (g, t, c, n) in enumerate([('pin', 'Favourites', 'g2', 6), ('pencil', 'Sketch', 'g2', 9), ('pen' if False else 'brush', 'Ink', 'g2', 7), ('brush', 'Paint', 'g2', 12), ('blur', 'Texture', 'g2', 8), ('dither', 'Pixel', 'g2', 5), ('folder', 'Imported', 'g2', 14)]))
    tiles = ''.join(f'<div style="border-radius:6px;background:{C["field"]};padding:8px;display:flex;flex-direction:column;gap:6px;{"box-shadow:0 0 0 1px %s" % C["t2"] if i == 0 else ""}">'
                    f'<div style="height:44px;border-radius:4px;background:#0a0807;display:flex;align-items:center;justify-content:center">{stroke_svg(k, 200, 40)}</div>'
                    f'<div class="row" style="gap:6px"><span style="flex:1">{n}</span>{ic("pin", C["g2"] if i in (0, 2) else C["t3"], 12)}</div></div>'
                    for i, (n, k) in enumerate(BRUSHES[:8]))
    lib = (f'<div style="width:700px;height:470px;border-radius:8px;background:{C["dock"]};box-shadow:0 0 0 1px #3a2f29;display:flex;flex-direction:column">'
           f'<div class="row" style="height:36px;padding:0 8px;border-bottom:1px solid {C["line"]};gap:8px">{ic("brush", C["g2"], 15)}<b style="font-weight:600">Brush library</b><span style="flex:1"></span>'
           f'<div class="pill" style="width:200px;height:24px">{ic("search", C["t3"], 13)}<span class="mut">Search 61 brushes</span></div>{seg([("swatch", "Big"), ("frames", "List")])}{ibtn("close", "Close  Esc", C["t3"], s=24, isz=14)}</div>'
           f'<div style="flex:1;display:flex;min-height:0"><div style="width:170px;padding:8px;border-right:1px solid {C["line"]};display:flex;flex-direction:column;gap:2px">{cats}</div>'
           f'<div style="flex:1;padding:8px;display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:8px;overflow:hidden;align-content:start">{tiles}</div></div>'
           f'<div class="row" style="height:36px;padding:0 8px;border-top:1px solid {C["line"]};gap:6px">{ibtn("plus", "New brush from current", C["ok"], s=26, isz=15)}{ibtn("folder", "Import brushes", C["g2"], s=26, isz=15)}<span class="sm mut">Drag tiles to reorder. Star keeps a brush in Favourites.</span><span style="flex:1"></span>{ibtn("trash", "Delete brush", C["danger"], s=26, isz=15)}</div></div>')
    # adjustments: image menu + levels window
    im = menu_list([('sliders', 'Adjustments', '>', 'g4'), ('transform', 'Canvas size', 'Ctrl Alt C'), ('fit', 'Image size', 'Ctrl Alt I'), ('rotate', 'Turn and flip', '>'), '-', ('blur', 'Filters', '>', 'g8')], 220)
    sub = menu_list([('sliders', 'Levels…', 'Ctrl L', 'g4'), ('pressure', 'Curves…', 'Ctrl M', 'g4'), ('colour', 'Hue and saturation…', 'Ctrl U', 'g4'), ('swap', 'Colour balance…', 'Ctrl B', 'g4'), ('gradient', 'Gradient map…', None, 'g4'), ('dither', 'Threshold…', None, 'g4'), '-', ('folder', 'As an adjustment layer', '>', 'info')], 250)
    hist = ''.join(f'<span style="flex:1;align-self:flex-end;height:{h}%;background:#6a5a50"></span>' for h in [4, 6, 9, 14, 20, 28, 35, 44, 50, 58, 62, 70, 66, 60, 55, 48, 52, 61, 72, 80, 75, 63, 50, 41, 30, 24, 18, 12, 8, 5])
    lev = (f'<div style="width:330px;border-radius:8px;background:{C["dock"]};box-shadow:0 14px 36px rgba(0,0,0,.55),0 0 0 1px #3a2f29;display:flex;flex-direction:column">'
           f'<div class="row" style="height:32px;padding:0 8px;border-bottom:1px solid {C["line"]}">{ic("sliders", C["g4"], 14)}<b style="font-weight:600">Levels</b><span class="sm mut">on Near hills</span><span style="flex:1"></span>{chk("Preview", True)}</div>'
           f'<div style="padding:8px;display:flex;flex-direction:column;gap:8px"><div class="row" style="gap:4px">{seg([(None, "RGB"), (None, "R"), (None, "G"), (None, "B")])}</div>'
           f'<div style="height:80px;border-radius:4px;background:{C["field"]};display:flex;gap:1px;padding:4px">{hist}</div>'
           f'<div style="position:relative;height:12px">' + ''.join(f'<span style="position:absolute;left:{x}%;top:0;width:0;height:0;margin-left:-6px;border:6px solid transparent;border-bottom:9px solid {c};border-top:0"></span>' for x, c in [(8, '#000'), (46, '#888'), (92, '#fff')]) + '</div>'
           f'<div class="row" style="gap:6px"><span class="pill">In 20</span><span class="pill">1.10</span><span class="pill">235</span><span style="flex:1"></span><span class="pill">Out 0 to 255</span></div></div>'
           f'<div class="row" style="padding:0 8px 8px;gap:6px;justify-content:flex-end"><span class="row" style="height:26px;padding:0 10px;border-radius:4px;background:{C["ctl"]};gap:6px">Cancel{keycap("Esc")}</span><span class="row" style="height:26px;padding:0 10px;border-radius:4px;background:#4a3a30;font-weight:600;gap:6px">Apply to Near hills{keycap("Enter")}</span></div></div>')
    adj = f'<div style="position:relative;height:330px"><div style="position:absolute;left:0;top:0">{im}</div><div style="position:absolute;left:232px;top:4px">{sub}</div><div style="position:absolute;left:500px;top:24px">{lev}</div></div>'
    # history
    steps = [('brush', 'Brush stroke', 'g2'), ('brush', 'Brush stroke', 'g2'), ('fill', 'Fill', 'g4'), ('transform', 'Free transform', 'g7'), ('sliders', 'Levels', 'g4'), ('brush', 'Brush stroke', 'g2'), ('eraser', 'Eraser stroke', 'g2'), ('merge', 'Merge 2 layers', 't2')]
    hrows = ''.join(f'<div class="row" style="height:28px;padding:0 8px;gap:8px;{"background:%s;box-shadow:inset 2px 0 %s" % (C["sel"], C["t2"]) if i == 5 else ""}{"opacity:.45;" if i > 5 else ""}">{ic(g, C[c], 14)}<span style="flex:1">{t}</span><span class="sm mut">{["2 min", "2 min", "90 s", "70 s", "50 s", "now", "", ""][i]}</span></div>' for i, (g, t, c) in enumerate(steps))
    histp = panel([('history', 'History', 't2'), ('folder', 'Layers', 't3')], f'<div class="sm mut" style="padding:6px 8px">Click a step to go back to it. Greyed steps are redo.</div>' + hrows, w=280, h=330, footer=ibtn('undo', 'Undo  Ctrl Z', C['t2'], s=26, isz=15) + ibtn('redo', 'Redo  Ctrl Y', C['t2'], s=26, isz=15) + '<span style="flex:1"></span><span class="sm mut">50 steps kept</span>')
    # size drag on canvas
    drag = (f'<div style="width:280px;height:230px;border-radius:6px;position:relative;background:url({BLOB}) 40% 60%/700px">'
            f'<span style="position:absolute;left:140px;top:110px;width:64px;height:64px;margin:-32px;border-radius:50%;border:1px solid #fff;box-shadow:0 0 0 1px rgba(0,0,0,.7)"></span>'
            f'<span style="position:absolute;left:140px;top:110px;width:64px;height:64px;margin:-32px;border-radius:50%;background:rgba(217,98,43,.35)"></span>'
            f'<div class="row" style="position:absolute;left:182px;top:84px;height:24px;padding:0 8px;border-radius:12px;background:rgba(26,22,20,.95);gap:8px"><b style="font-weight:600">64 px</b><span class="mut">80 %</span></div>'
            f'<p class="sm" style="position:absolute;left:10px;bottom:8px;margin:0;padding:4px 8px;border-radius:4px;background:rgba(26,22,20,.9);color:{C["t2"]}">Alt + right drag: sideways for size, up and down for opacity</p></div>')
    # keys
    keys = (f'<div style="width:420px;border-radius:8px;background:{C["dock"]};box-shadow:0 0 0 1px #3a2f29;padding:12px;display:flex;flex-direction:column;gap:10px">'
            f'<div class="row" style="gap:8px">{ic("settings", C["t2"], 15)}<b style="font-weight:600">Keys for Paint</b><span style="flex:1"></span><span class="sm mut">Help › Keyboard shortcuts  Ctrl /</span></div>'
            f'{seg([(None, "Kiln keys"), (None, "Photoshop-style keys"), (None, "My keys")], 1).replace("flex:none", "flex:none;align-self:flex-start")}'
            f'<div class="row" style="gap:8px;padding:8px;border-radius:6px;background:{C["field"]}">{ic("dot", C["ok"], 10, 6)}<span>Brush is now B, Pixel pencil N, Eraser E. 42 keys changed.</span><span style="flex:1"></span><span class="row" style="height:24px;padding:0 8px;border-radius:4px;background:{C["ctl"]};gap:6px">{ic("undo", C["t2"], 12)}Undo</span></div>'
            f'<p class="sm mut" style="margin:0">Picking a scheme answers at once and says what changed. The full list opens from Help; the old ☰ menu is gone.</p></div>')
    # workspaces
    ws = menu_list([('pin', 'Painting', None, 'g2'), (None, 'Pixel art', 'Alt 2'), (None, 'Compact', 'Alt 3'), '-', ('plus', 'Save this layout as…', None, 'ok'), ('rotate', 'Reset Painting to default', None)], 240)
    body = (f'<div class="k" style="width:{W}px;height:{H}px;background:{C["back"]};padding:40px;box-sizing:border-box;position:relative">'
            f'<h1 style="margin:0 0 28px;font-size:28px;font-weight:600">More panels from the Ember cards, on the same frame</h1>'
            f'<div style="position:absolute;left:40px;top:100px">{h2("Brush library", ["0191", "0214"])}{lib}</div>'
            f'<div style="position:absolute;left:800px;top:100px">{h2("History panel", ["0189"])}{histp}</div>'
            f'<div style="position:absolute;left:1120px;top:100px">{h2("Size and opacity on the canvas", ["0177"])}{drag}</div>'
            f'<div style="position:absolute;left:1120px;top:400px">{h2("Workspaces", ["0202"])}{ws}</div>'
            f'<div style="position:absolute;left:40px;top:650px;width:860px">{h2("Adjustments in a menu, each in its own window with live preview", ["0218", "0195"])}{adj}</div>'
            f'<div style="position:absolute;left:1000px;top:690px">{h2("Key schemes that answer", ["0219"])}{keys}</div>'
            '</div>')
    return 'More panels', W, H, body

BOARDS += [('InUse.dc.html', board_inuse), ('More.dc.html', board_more)]

if __name__ == '__main__':
    _main()
