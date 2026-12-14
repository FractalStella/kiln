from ui import *
import math

P.update({
 'cube': 'M12 3l8 4.5v9L12 21l-8-4.5v-9zM12 12l8-4.5M12 12v9M12 12L4 7.5',
 'sphere': 'M12 3a9 9 0 100 18 9 9 0 000-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18',
 'extrude': 'M5 19h10v-6H5zM10 13V4M7 7l3-3 3 3',
 'inset': 'M4 4h16v16H4zM9 9h6v6H9z',
 'bevel': 'M4 20V10l6-6h10M4 20h16V4',
 'loopcut': 'M4 6h16v12H4zM12 6v12M9 3l3 3 3-3M9 21l3-3 3 3',
 'knife': 'M4 20L18 6l2 2-8 12zM4 20l6-1',
 'scale': 'M5 19V9M5 19h10M5 19L19 5M19 5v5M19 5h-5',
 'bone': 'M6 18l12-12M5 15a2 2 0 100 4 2 2 0 000-4zM19 5a2 2 0 100 4 2 2 0 000-4z',
 'light': 'M12 3a6 6 0 014 10c-1 1-1 2-1 3H9c0-1 0-2-1-3a6 6 0 014-10zM9 19h6M10 21.5h4',
 'camera': 'M3 7h4l2-3h6l2 3h4v12H3zM12 10a3.5 3.5 0 110 7 3.5 3.5 0 010-7z',
 'uv': 'M4 4h16v16H4zM4 12h16M12 4v16M8 8l8 8',
 'room': 'M4 4h16v16H4zM4 14h6v6M14 4v6h6',
 'door': 'M6 21V4h12v17M3 21h18M15 12h.01',
 'corridor': 'M3 9h18M3 15h18M9 9v6M15 9v6',
 'stairs': 'M3 20h5v-4h5v-4h5V8h3v12H3z',
 'poly': 'M5 17l-1-8 8-5 8 6-3 8z',
 'clip': 'M4 20L20 4M7 4a3 3 0 100 6 3 3 0 000-6zM17 14a3 3 0 100 6 3 3 0 000-6z',
 'hollow': 'M4 6l8-3 8 3v12l-8 3-8-3zM9 9h6v6H9z',
 'measure': 'M3 16l13-13 5 5L8 21zM7 12l2 2M10 9l2 2M13 6l2 2',
 'terrain': 'M2 19l6-10 4 6 3-4 7 8z',
 'scatter': 'M6 6h.5M16 5h.5M11 11h.5M19 12h.5M6 16h.5M14 18h.5M10 4h.5',
 'decal': 'M5 5h14v14H5zM9 15l3-6 3 6z',
 'trigger': 'M12 3l9 5v8l-9 5-9-5V8zM12 8v5M12 16h.01',
 'spawn': 'M12 21s-6-6-6-11a6 6 0 0112 0c0 5-6 11-6 11zM12 7.5a2.5 2.5 0 110 5 2.5 2.5 0 010-5z',
 'link': 'M10 14a4 4 0 005.7 0l3-3a4 4 0 00-5.7-5.7l-1 1M14 10a4 4 0 00-5.7 0l-3 3a4 4 0 005.7 5.7l1-1',
 'check': 'M4 12l5 5L20 6',
 'play': 'M7 4l13 8-13 8z',
 'layers': 'M12 3l9 5-9 5-9-5zM3 13l9 5 9-5',
 'texture': 'M4 4h16v16H4zM4 12l8-8M4 20L20 4M12 20l8-8',
 'xray': 'M12 3l9 5v8l-9 5-9-5V8zM12 3v18M3 8l9 5 9-5',
 'snap': 'M6 4v8a6 6 0 0012 0V4M6 8h4M14 8h4',
 'edge': 'M4 20L20 4M3.5 20.5h2M18.5 3.5h2',
 'face': 'M5 5h14v14H5zM5 5l14 14',
 'wrench': 'M14 6a4 4 0 005 5l-9 9a2 2 0 01-3-3l9-9a4 4 0 01-2-2z',
 'orbit': 'M12 3a9 9 0 100 18 9 9 0 000-18zM4 12c0-2 4-3.5 8-3.5s8 1.5 8 3.5-4 3.5-8 3.5-8-1.5-8-3.5z',
 'empty': 'M12 4v16M4 12h16',
 'copy': 'M8 8h12v12H8zM4 16V4h12',
 'walk': 'M12 5a1.5 1.5 0 110 3 1.5 1.5 0 010-3zM10 21l2-7-3-2 2-4 3 3 3 1M12 14l3 7',
 'sound': 'M4 9v6h4l5 4V5L8 9zM17 9a4 4 0 010 6',
 'star': 'M12 3l2.5 6 6.5.5-5 4.3 1.5 6.2-5.5-3.4L6.5 20l1.5-6.2-5-4.3 6.5-.5z',
 'enemy': 'M5 12a7 7 0 1114 0v5H5zM9 13h.01M15 13h.01M10 20v-3M14 20v-3',
 'warn': 'M12 4l9 16H3zM12 10v4M12 17h.01',
 'tri': 'M4 19L12 5l8 14z',
 'share': 'M12 15V3M7 8l5-5 5 5M4 15v5h16v-5',
})

# ---------- 3D drawing (CSS-free SVG, painter's algorithm) ----------
def _mix(h, f):
    h = h.lstrip('#'); r, g, b = int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16)
    return '#%02x%02x%02x' % (max(0, min(255, int(r * f))), max(0, min(255, int(g * f))), max(0, min(255, int(b * f))))

class Cam:
    def __init__(s, yaw, pitch, scale, cx, cy, ctr=(0, 0, 0)):
        s.y = math.radians(yaw); s.p = math.radians(pitch); s.k = scale; s.cx = cx; s.cy = cy; s.c = ctr
    def rot(s, x, y, z):
        x -= s.c[0]; y -= s.c[1]; z -= s.c[2]
        xr = x * math.cos(s.y) - y * math.sin(s.y); yr = x * math.sin(s.y) + y * math.cos(s.y)
        return xr, yr, z
    def pt(s, x, y, z):
        xr, yr, z = s.rot(x, y, z)
        sx = s.cx + xr * s.k
        sy = s.cy - (z * math.cos(s.p) + yr * math.sin(s.p)) * s.k
        d = yr * math.cos(s.p) - z * math.sin(s.p)
        return sx, sy, d
    def toward(s, n):  # is face normal n facing the camera
        x = n[0] * math.cos(s.y) - n[1] * math.sin(s.y); y = n[0] * math.sin(s.y) + n[1] * math.cos(s.y)
        return -y * math.cos(s.p) + n[2] * math.sin(s.p) > 1e-6

FACES = [((0, 0, 1), [(0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)], 1.0), ((0, 0, -1), [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)], .45),
         ((1, 0, 0), [(1, 0, 0), (1, 1, 0), (1, 1, 1), (1, 0, 1)], .8), ((-1, 0, 0), [(0, 0, 0), (0, 1, 0), (0, 1, 1), (0, 0, 1)], .62),
         ((0, 1, 0), [(0, 1, 0), (1, 1, 0), (1, 1, 1), (0, 1, 1)], .7), ((0, -1, 0), [(0, 0, 0), (1, 0, 0), (1, 0, 1), (0, 0, 1)], .9)]

def cuboid(cam, b, col, edge='rgba(0,0,0,.35)', op=1, tex=None, wire=False):
    x0, y0, z0, x1, y1, z1 = b
    out = []
    for n, vs, sh in FACES:
        if not cam.toward(n): continue
        pts = [cam.pt(x0 + (x1 - x0) * a, y0 + (y1 - y0) * bb, z0 + (z1 - z0) * c) for a, bb, c in vs]
        d = sum(p[2] for p in pts) / 4
        fill = 'none' if wire else _mix(col, sh)
        out.append((d, f'<polygon points="{" ".join("%.1f,%.1f" % (p[0], p[1]) for p in pts)}" fill="{fill}" fill-opacity="{op}" stroke="{edge}" stroke-width="1" stroke-linejoin="round"/>'))
    return out

def draw(items):
    # items: list of (depth, svg) -> far first
    return ''.join(s for d, s in sorted(items, key=lambda t: -t[0]))

def boxes(cam, lst):
    items = []
    for b in lst:
        box, col = b[0], b[1]
        kw = b[2] if len(b) > 2 else {}
        cx = (box[0] + box[3]) / 2; cy = (box[1] + box[4]) / 2; cz = (box[2] + box[5]) / 2
        dc = cam.pt(cx, cy, cz)[2]
        faces = cuboid(cam, box, col, **kw)
        # shift each face depth toward its box centre so boxes sort as a unit with a small face offset
        for d, s in faces: items.append((dc + (d - dc) * .02, s))
    return items

def grid_floor(cam, x0, x1, y0, y1, step=1, z=0, col='#2a221e', major='#3a2f29', axes=True):
    out = ''
    for i in range(int(x0), int(x1) + 1, step):
        a = cam.pt(i, y0, z); b = cam.pt(i, y1, z)
        c = major if i % 5 == 0 else col
        out += f'<line x1="{a[0]:.1f}" y1="{a[1]:.1f}" x2="{b[0]:.1f}" y2="{b[1]:.1f}" stroke="{c}" stroke-width="1"/>'
    for j in range(int(y0), int(y1) + 1, step):
        a = cam.pt(x0, j, z); b = cam.pt(x1, j, z)
        c = major if j % 5 == 0 else col
        out += f'<line x1="{a[0]:.1f}" y1="{a[1]:.1f}" x2="{b[0]:.1f}" y2="{b[1]:.1f}" stroke="{c}" stroke-width="1"/>'
    if axes:
        a = cam.pt(x0, 0, z); b = cam.pt(x1, 0, z)
        out += f'<line x1="{a[0]:.1f}" y1="{a[1]:.1f}" x2="{b[0]:.1f}" y2="{b[1]:.1f}" stroke="#a24a44" stroke-width="1.2"/>'
        a = cam.pt(0, y0, z); b = cam.pt(0, y1, z)
        out += f'<line x1="{a[0]:.1f}" y1="{a[1]:.1f}" x2="{b[0]:.1f}" y2="{b[1]:.1f}" stroke="#5c9a4c" stroke-width="1.2"/>'
    return out

def gizmo(cam, o, ln=0.9, sw=2.4):
    s = cam.pt(*o); out = ''
    for v, col in [((ln, 0, 0), '#e5604f'), ((0, ln, 0), '#7fc060'), ((0, 0, ln), '#5aa0ee')]:
        e = cam.pt(o[0] + v[0], o[1] + v[1], o[2] + v[2])
        out += f'<line x1="{s[0]:.1f}" y1="{s[1]:.1f}" x2="{e[0]:.1f}" y2="{e[1]:.1f}" stroke="{col}" stroke-width="{sw}"/><circle cx="{e[0]:.1f}" cy="{e[1]:.1f}" r="5" fill="{col}"/>'
    return out

def svg(w, h, inner, bg='#15110f'):
    return f'<svg width="{w}" height="{h}" viewBox="0 0 {w} {h}" style="display:block;position:absolute;left:0;top:0" aria-hidden="true"><rect width="{w}" height="{h}" fill="{bg}"/>{inner}</svg>'

# ---------- shared chrome ----------
def mbar(docs, menus, main, extra=''):
    tabs = ''
    for i, (ico, col, name, dirty) in enumerate(docs):
        if i == 0:
            tabs += (f'<div class="row" style="height:35px;margin-bottom:-1px;padding:0 10px;background:{C["dock"]};border-radius:6px 6px 0 0;gap:8px">{ic(ico, col, 13)}<span>{name}</span>'
                     + (f'<span style="width:6px;height:6px;border-radius:3px;background:{col}"></span>' if dirty else '') + f'{ic("close", C["t3"], 12)}</div>')
        else:
            tabs += f'<div class="row" style="height:34px;padding:0 10px;color:{C["t3"]};gap:8px">{ic(ico, C["t3"], 13)}<span>{name}</span></div>'
    tabs = f'<div class="row" style="height:34px;gap:2px;align-items:flex-end">{tabs}<button class="ib" aria-label="New" title="New  Ctrl N" style="width:28px;height:28px;margin-bottom:3px">{ic("plus", C["t3"], 14)}</button></div>'
    mn = ''.join(f'<button class="menu">{n}{ic("chev", C["t3"], 12)}</button>' for n in menus)
    right = (ibtn('undo', 'Undo  Ctrl Z', C['t2']) + ibtn('redo', 'Redo  Ctrl Y', C['t3'])
             + f'<span class="row sm mut" style="gap:5px;margin:0 8px">{ic("dot", C["ok"], 10, 6)}Saved</span>' + extra
             + f'<button class="row" title="{main[1]}" aria-label="{main[0]}" style="height:26px;padding:0 12px;border-radius:4px;background:{C["fill"]};color:#fff;font-weight:600;gap:6px">{ic(main[2], "#fff", 14)}{main[0]}</button>')
    return (f'<div class="row" style="height:34px;padding:0 8px 0 4px;background:{C["head"]};border-bottom:1px solid {C["line"]};gap:2px;align-items:flex-end">'
            f'{tabs}<div class="row" style="height:34px;gap:2px"><span class="sep" style="margin:0 6px"></span>{mn}</div><span style="flex:1"></span><div class="row" style="height:34px;gap:2px">{right}</div></div>')

def tcol(groups, active):
    out = []
    for gi, g in enumerate(groups):
        for n, l, col in g:
            on = n == active
            out.append(f'<button class="ib" aria-label="{l}" title="{l}" style="position:relative;width:32px;height:32px;{"background:%s;" % C["esoft"] if on else ""}">'
                       + (f'<span style="position:absolute;left:-4px;top:6px;bottom:6px;width:2px;border-radius:2px;background:{C["ember"]}"></span>' if on else '')
                       + ic(n, C['ember'] if on else C[col], 18) + '</button>')
        if gi < len(groups) - 1: out.append(f'<span style="width:18px;height:1px;background:{C["line"]};margin:3px 0"></span>')
    return (f'<div style="width:40px;flex:none;background:{C["dock"]};border-right:1px solid {C["gap"]};display:flex;flex-direction:column;align-items:center;padding:6px 0;gap:2px">'
            + ''.join(out) + '</div>')

def ctxbar(glyph, name, gcol, parts, right=''):
    badge = f'<span class="row" style="height:26px;padding:0 10px 0 8px;border-radius:4px;background:{C["field"]};gap:6px;flex:none">{ic(glyph, C[gcol], 15)}<b style="font-weight:600">{name}</b></span>'
    return (f'<div class="row" style="height:36px;padding:0 8px;background:{C["dock"]};gap:10px;flex:none;overflow:hidden">{badge}<span class="sep"></span>{"".join(parts)}<span style="flex:1"></span>{right}</div>')

def statusbar(items, folder):
    s = '<span class="sep"></span>'.join(f'<span>{i}</span>' for i in items)
    return (f'<div class="row sm" style="height:24px;padding:0 8px;background:{C["head"]};border-top:1px solid {C["gap"]};color:{C["t3"]};gap:10px">{s}<span style="flex:1"></span>'
            f'{ic("folder", C["g7"], 12)}<span>{folder}</span></div>')

def vchip(txt, icon=None, col=None, on=False):
    return (f'<span class="row sm" style="height:22px;padding:0 8px;border-radius:11px;background:rgba(21,17,16,.88);gap:5px;{"color:%s" % C["t1"] if on else "color:%s" % C["t2"]}">'
            + (ic(icon, col or C['t2'], 12) if icon else '') + f'{txt}</span>')

def orow(ind, icon, col, name, sel=False, vis=True, extra='', chev=None, h=28, dim=False):
    bg = f'background:{C["sel"]};box-shadow:inset 2px 0 {C["t2"]};' if sel else ''
    cv = (ic('chev' if chev else 'chevr', C['t3'], 12) if chev is not None else '<span style="width:12px;flex:none"></span>')
    nm = C['t1'] if sel else (C['t3'] if dim else C['t2'])
    return (f'<div class="row" style="height:{h}px;padding:0 8px 0 3px;gap:6px;{bg}">' + ibtn('eye' if vis else 'eyeoff', 'Show or hide', C['t2'] if vis else C['t3'], s=24, isz=14)
            + f'<span style="width:{ind * 14}px;flex:none"></span>{cv}{ic(icon, col, 14)}<span style="flex:1;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;color:{nm}">{name}</span>{extra}</div>')

def xyz(label, vals, unit, cols=True):
    pills = ''.join(f'<span class="pill" style="flex:1;justify-content:space-between;padding:0 6px"><span style="color:{c}">{a}</span><span>{v}</span></span>' for (a, c), v in zip([('X', '#e5604f'), ('Y', '#7fc060'), ('Z', '#5aa0ee')], vals))
    return f'<div class="row" style="height:28px;padding:0 8px;gap:4px"><span class="lbl" style="width:62px;flex:none">{label}</span>{pills}<span class="sm mut" style="width:18px;text-align:right">{unit}</span></div>'

def sec(title, icon=None, col=None, open_=True):
    return (f'<div class="row" style="height:26px;padding:0 8px;gap:6px;margin-top:2px">{ic("chev" if open_ else "chevr", C["t3"], 12)}'
            + (ic(icon, col, 13) if icon else '') + f'<b style="font-weight:600;color:{C["t2"]}">{title}</b></div>')

def sw(label, on, icon=None, col=None):
    knob = f'<span style="width:26px;height:14px;border-radius:7px;background:{C["fill"] if on else C["ctl"]};position:relative;flex:none"><span style="position:absolute;top:2px;{"right" if on else "left"}:2px;width:10px;height:10px;border-radius:5px;background:{"#fff" if on else C["t3"]}"></span></span>'
    return f'<div class="row" style="height:26px;padding:0 8px">' + (ic(icon, col or C['t2'], 14) if icon else '') + f'<span class="lbl" style="flex:1">{label}</span>{knob}</div>'

def pick(label, val, icon=None):
    return (f'<div class="row" style="height:28px;padding:0 8px"><span class="lbl" style="width:78px;flex:none">{label}</span>'
            f'<button class="pill" style="flex:1;justify-content:space-between;height:22px">{val}{ic("chev", C["t3"], 12)}</button></div>')

def vline(w, h, col):
    return f'<div style="width:{w}px;height:{h}px;background:{col}"></div>'

def icon_tab_row(items, on=0):
    return ''.join('')

# ======================= MODEL =======================
def fox():
    O, W, D, T = '#d9622b', '#efe3d2', '#3a2418', '#e9a46a'
    ex = {'edge': 'rgba(20,10,5,.55)'}
    B = lambda b, c: (b, c, ex)
    parts = [
        B((-0.8, -0.32, 0.5, 0.8, 0.32, 1.12), O), B((0.35, -0.33, 0.52, 0.8, 0.33, 0.95), W),                # body, chest
        B((0.8, -0.36, 0.78, 1.42, 0.36, 1.42), O), B((1.42, -0.2, 0.82, 1.88, 0.2, 1.12), W), B((1.88, -0.1, 0.98, 1.98, 0.1, 1.1), D),  # head, snout, nose
        B((0.98, 0.14, 1.42, 1.2, 0.34, 1.9), O), B((0.98, -0.34, 1.42, 1.2, -0.14, 1.9), O),                # ears
        B((1.0, 0.18, 1.42, 1.14, 0.3, 1.74), D), B((1.0, -0.3, 1.42, 1.14, -0.18, 1.74), D),
        B((0.52, 0.1, 0, 0.82, 0.34, 0.52), D), B((0.52, -0.34, 0, 0.82, -0.1, 0.52), D), B((-0.82, 0.1, 0, -0.52, 0.34, 0.52), D), B((-0.82, -0.34, 0, -0.52, -0.1, 0.52), D),
        B((-1.55, -0.2, 0.6, -0.8, 0.2, 1.0), O), B((-2.4, -0.26, 0.7, -1.55, 0.26, 1.22), O), B((-2.9, -0.22, 0.78, -2.4, 0.22, 1.18), W),  # tail
    ]
    return parts

def csw(label, hexc, hexc2=None):
    sq = lambda c: f'<span style="width:22px;height:16px;border-radius:3px;background:{c};border:1px solid rgba(255,255,255,.2);flex:none"></span>'
    return (f'<div class="row" style="height:26px;padding:0 8px;gap:6px"><span class="lbl" style="width:78px;flex:none">{label}</span>{sq(hexc)}'
            + (f'<span class="mut sm">to</span>{sq(hexc2)}' if hexc2 else '') + f'<span class="mut sm" style="flex:1;text-align:right">{hexc.upper()}</span></div>')

def env_block(extra_open=True):
    return (sec('Environment', 'light', C['g5'])
            + csw('Sky', '#6fa8dc', '#f3d9b1') + sw('Gradient', True)
            + sec('Sun light', 'light', C['g5']) + bar_row('Angle', '45°', 50) + bar_row('Strength', '1.2', 60) + csw('Colour', '#fff1d0')
            + csw('Ambient', '#4a5568') + bar_row('Ambient str.', '0.4', 40)
            + sw('Fog', True) + bar_row('Fog density', '0.02', 20) + csw('Fog colour', '#b8c4d0')
            + csw('Ground', '#5b4a3a')
            + f'<div class="row" style="height:30px;padding:0 8px"><button class="pill" style="flex:1;justify-content:center;height:24px;gap:6px">{ic("export", C["g5"], 13)}Export .tres</button></div>')

def board_model():
    W, H = 1920, 1080
    CW, CH = 1576 - 40, 0
    vw, vh = 1576 - 40 - 0, 1080 - 34 - 34 - 36 - 24 - 3 - 3 - 150
    cam = Cam(-52, 24, 190, vw * .5, vh * .72, (-0.1, 0, 0))
    inner = grid_floor(cam, -10, 10, -10, 10)
    # soft shadow
    sp = [cam.pt(x, y, 0) for x, y in [(-3, -0.9), (2.2, -0.9), (2.2, 0.9), (-3, 0.9)]]
    inner += f'<polygon points="{" ".join("%.0f,%.0f" % (p[0], p[1]) for p in sp)}" fill="#000" opacity=".28"/>'
    its = boxes(cam, fox())
    inner += draw(its)
    # selected face: head top, plus vertices of the head
    hx = (0.8, 1.42); hy = (-0.36, 0.36); hz = 1.42
    top = [cam.pt(hx[0], hy[0], hz), cam.pt(hx[1], hy[0], hz), cam.pt(hx[1], hy[1], hz), cam.pt(hx[0], hy[1], hz)]
    inner += f'<polygon points="{" ".join("%.1f,%.1f" % (p[0], p[1]) for p in top)}" fill="#ff7a2e" fill-opacity=".38" stroke="#ff9a52" stroke-width="1.6"/>'
    for x in hx:
        for y in hy:
            for z in (0.78, 1.42):
                p = cam.pt(x, y, z)
                sel = z == 1.42
                inner += f'<rect x="{p[0] - 3.5:.1f}" y="{p[1] - 3.5:.1f}" width="7" height="7" fill="{"#ffb070" if sel else "#cbbcae"}" stroke="#15110f" stroke-width="1"/>'
    cen = cam.pt(1.11, 0, 1.42)
    inner += gizmo(cam, (1.11, 0, 1.42), 0.8)
    # mirror plane hint
    mp = [cam.pt(x, 0, z) for x, z in [(-3.2, 0), (2.3, 0), (2.3, 2.3), (-3.2, 2.3)]]
    inner += f'<polygon points="{" ".join("%.0f,%.0f" % (p[0], p[1]) for p in mp)}" fill="#5cb4ef" fill-opacity=".05" stroke="#5cb4ef" stroke-opacity=".35" stroke-dasharray="4 4"/>'
    # measure label
    inner += f'<rect x="{cen[0] + 34:.0f}" y="{cen[1] - 42:.0f}" width="72" height="20" rx="4" fill="#15110f" fill-opacity=".9" stroke="#3a2f29"/><text x="{cen[0] + 44:.0f}" y="{cen[1] - 28:.0f}" fill="#f3ebe4" font-size="11" font-family="Inter">Z +0.32 m</text>'
    view = svg(vw, vh, inner)

    # view overlays
    ov = (f'<div class="row" style="position:absolute;left:8px;top:8px;gap:6px">{vchip("Perspective", "orbit", C["t2"], True)}{vchip("Edit mode", "cube", C["g7"])}{vchip("Face select", "face", C["g7"])}</div>'
          f'<div style="position:absolute;right:8px;top:8px;display:flex;flex-direction:column;gap:4px;padding:3px;border-radius:6px;background:rgba(26,22,20,.92)">'
          + ibtn('orbit', 'Orbit view  Middle drag', C['t2']) + ibtn('hand', 'Pan view  Shift middle drag', C['t2']) + ibtn('zoom', 'Zoom view  Scroll', C['t2']) + ibtn('persp' if 'persp' in P else 'grid', 'Orthographic  5', C['t2'], isz=15) + ibtn('camera', 'Camera view  0', C['g5']) + '</div>'
          f'<div class="row" style="position:absolute;left:50%;bottom:12px;transform:translateX(-50%);height:30px;padding:0 4px;gap:2px;border-radius:15px;background:rgba(26,22,20,.92);box-shadow:0 6px 20px rgba(0,0,0,.45),0 0 0 1px #2a221e">'
          + ibtn('zoom', 'Zoom out  -', C['t2'], s=24, isz=14) + f'<span class="pill" style="height:22px;background:none;color:{C["t1"]}">1 : 1</span>' + ibtn('fit', 'Frame selection  Numpad .', C['t2'], s=24, isz=14) + '<span class="sep"></span>'
          + ibtn('grid', 'Grid and snap', C['t2'], s=24, isz=14) + f'<span class="sm mut" style="padding:0 4px">0.25 m</span>' + '</div>'
          f'<div class="row sm" style="position:absolute;left:8px;bottom:8px;gap:8px;color:{C["t2"]}">{keycap("G")}<span>move</span>{keycap("E")}<span>extrude</span>{keycap("Ctrl R")}<span>loop cut</span></div>')
    viewport = f'<div style="flex:1;min-height:0;position:relative;overflow:hidden">{view}{ov}</div>'

    # shelf
    def shape_tile(name, kind, sel=False):
        c = Cam(-35, 28, 17, 30, 36, (0, 0, 0.5))
        if kind == 'cube': g = draw(boxes(c, [((-1, -1, 0, 1, 1, 2), '#b9a898')]))
        elif kind == 'sphere': g = '<circle cx="30" cy="30" r="19" fill="url(#sp)"/><defs><radialGradient id="sp" cx=".35" cy=".3"><stop offset="0" stop-color="#e6d8c8"/><stop offset="1" stop-color="#5a4a40"/></radialGradient></defs>'
        elif kind == 'cyl': g = '<ellipse cx="30" cy="46" rx="16" ry="6" fill="#6f5f54"/><rect x="14" y="16" width="32" height="30" fill="#9c8b7e"/><ellipse cx="30" cy="16" rx="16" ry="6" fill="#cbbcae"/>'
        elif kind == 'cone': g = '<path d="M14 44L30 8l16 36z" fill="#9c8b7e"/><ellipse cx="30" cy="44" rx="16" ry="6" fill="#6f5f54"/><path d="M30 8l16 36" stroke="#cbbcae" stroke-width="1"/>'
        elif kind == 'stairs': g = draw(boxes(c, [((-1.2, -1, 0, 1.2, 1, 0.5), '#b9a898'), ((-0.6, -1, 0.5, 1.2, 1, 1.0), '#b9a898'), ((0, -1, 1.0, 1.2, 1, 1.5), '#b9a898')]))
        elif kind == 'arch': g = draw(boxes(c, [((-1.2, -0.5, 0, -0.6, 0.5, 2), '#b9a898'), ((0.6, -0.5, 0, 1.2, 0.5, 2), '#b9a898'), ((-1.2, -0.5, 2, 1.2, 0.5, 2.5), '#b9a898')]))
        elif kind == 'low': g = draw(boxes(c, [((-0.7, -0.4, 0, 0.7, 0.4, 1.2), '#d9622b'), ((-0.5, -0.45, 1.2, 0.5, 0.45, 2), '#e8dccd')]))
        else: g = draw(boxes(c, [((-1.4, -1.4, 0, 1.4, 1.4, 0.15), '#b9a898')]))
        bg = f'background:{C["sel"]};box-shadow:inset 0 0 0 1px {C["t2"]};' if sel else f'background:{C["field"]};'
        return (f'<div style="width:72px;flex:none;display:flex;flex-direction:column;align-items:center;gap:4px">'
                f'<div style="width:72px;height:60px;border-radius:5px;{bg}display:flex;align-items:center;justify-content:center"><svg width="60" height="60" viewBox="0 0 60 60">{g}</svg></div>'
                f'<span class="sm" style="color:{C["t1"] if sel else C["t2"]}">{name}</span></div>')
    shapes = [('Cube', 'cube'), ('Sphere', 'sphere'), ('Cylinder', 'cyl'), ('Cone', 'cone'), ('Plane', 'plane'), ('Stairs', 'stairs'), ('Arch', 'arch'), ('Low-poly', 'low'), ('Ramp', 'stairs'), ('Pillar', 'cyl')]
    shelf_body = (f'<div class="row" style="padding:8px;gap:10px;align-items:flex-start">' + ''.join(shape_tile(n, k, i == 0) for i, (n, k) in enumerate(shapes))
                  + f'<span style="flex:1"></span><div style="display:flex;flex-direction:column;gap:6px;width:200px"><div class="pill" style="height:24px">{ic("search", C["t3"], 13)}<span class="mut">Search shapes</span></div>'
                  f'<span class="sm mut">Click adds at the 3D cursor. Drag into the view to place.</span></div></div>')
    shelf = panel([('cube', 'Shapes', 'g2'), ('texture', 'Textures', 't3')], shelf_body, h=150)

    # context bar
    ctx = ctxbar('move', 'Move', 'g7', [seg([('cube', 'Object'), ('uv', 'Edit')], 1), seg([('dot', 'Vertex'), ('edge', 'Edge'), ('face', 'Face')], 2), '<span class="sep"></span>',
                 seg([(None, 'X'), (None, 'Y'), (None, 'Z')], -1), f'<button class="pill" style="height:24px">Global{ic("chev", C["t3"], 12)}</button>', chk('Snap  0.25 m', True), chk('Proportional', False), chk('Mirror X', True)],
                 right=seg([('wire', 'Wireframe') if 'wire' in P else ('grid', 'Wireframe'), ('cube', 'Solid'), ('texture', 'Textured')], 1) + chk('Low-poly look', False)
                 + '<span class="sep"></span>' + ibtn('xray', 'X-ray  Alt Z', C['t2']) + ibtn('sliders', 'All tool settings', C['t2']))
    ctx = ctx.replace('stroke="#', 'stroke="#', 1)

    center = (f'<div style="flex:1;min-width:0;display:flex;flex-direction:column;background:{C["bg"]}">{ctx}{split()}{viewport}{split()}{shelf}</div>')

    tools = tcol([[('rect', 'Select box  B', 'g6'), ('lasso', 'Lasso select  Ctrl RMB', 'g6')],
                  [('move', 'Move  G', 'g7'), ('rotate', 'Rotate  R', 'g7'), ('scale', 'Scale  S', 'g7')],
                  [('extrude', 'Extrude  E', 'g2'), ('inset', 'Inset  I', 'g2'), ('bevel', 'Bevel  Ctrl B', 'g2'), ('loopcut', 'Loop cut  Ctrl R', 'g2'), ('knife', 'Knife  K', 'g2')],
                  [('bone', 'Bone', 'g5'), ('light', 'Light', 'g5'), ('camera', 'Camera', 'g5')],
                  [('brush', 'Paint 3D', 'g8'), ('uv', 'UV editor', 'g8')],
                  [('measure', 'Measure  Shift R', 't2')]], 'move')

    # outliner
    tri = lambda t: f'<span class="sm mut">{t}</span>'
    ol = (orow(0, 'folder', C['g7'], 'fox_hero', chev=True, extra=ic('link', C['g6'], 13))
          + orow(1, 'bone', C['g5'], 'Armature', chev=True, extra=tri('14 bones'))
          + orow(2, 'cube', C['g7'], 'body', sel=False, extra=ic('wrench', C['t3'], 13))
          + orow(2, 'cube', C['g7'], 'head', sel=True, extra=ic('wrench', C['t3'], 13))
          + orow(2, 'cube', C['g7'], 'ears')
          + orow(2, 'cube', C['g7'], 'tail', extra=ic('wrench', C['t3'], 13))
          + orow(2, 'cube', C['g7'], 'legs')
          + orow(1, 'empty', C['t2'], 'hitbox', extra=tri('capsule'))
          + orow(0, 'light', C['g5'], 'Sun')
          + orow(0, 'camera', C['g5'], 'Preview camera', vis=False, dim=True))
    ol_foot = (ibtn('plus', 'Add  Shift A', C['ok'], s=26, isz=15) + ibtn('folder', 'New group', C['g7'], s=26, isz=15) + ibtn('copy', 'Duplicate  Shift D', C['t2'], s=26, isz=15)
               + '<span style="flex:1"></span>' + ibtn('trash', 'Delete  X', C['danger'], s=26, isz=15))
    outl = panel([('layers', 'Outliner', 'g7'), ('search', 'Find', 't3')], ol, footer=ol_foot, h=316)

    props = (sec('Transform', 'move', C['g7']) + xyz('Position', ['1.11', '0.00', '1.42'], 'm') + xyz('Rotation', ['0', '0', '0'], '°') + xyz('Scale', ['1.00', '1.00', '1.00'], '')
             + sec('Mesh', 'cube', C['g7'], False)
             + sec('Engine settings', 'game', C['g7'], False)
             + sec('Shape keys', 'face', C['g7'], False) + sec('Custom properties', 'plus', C['g7'], False))
    proptabs = [('cube', 'Object', 'g7'), ('wrench', 'Modifiers', 't3'), ('sphere', 'Look', 't3'), ('light', 'Env', 'g5')]
    pr = panel(proptabs, props, flex='1 1 0', menu=False)
    pr += split() + panel([('light', 'Env', 'g5')], env_block(), flex='1 1 0', menu=False)

    use = (f'<div style="padding:8px;display:flex;flex-direction:column;gap:8px">'
           f'<div class="row" style="gap:8px"><span class="lbl" style="width:62px;flex:none">Triangles</span><div class="bar"><b style="width:62%"></b><span></span><span>1,248 / 2,000</span></div></div>'
           f'<div class="row" style="gap:8px"><span class="lbl" style="width:62px;flex:none">Textures</span><div class="bar"><b style="width:25%"></b><span></span><span>1 of 4 · 128 px</span></div></div>'
           f'<div class="row" style="gap:6px">{ic("game", C["g7"], 13)}<span class="mut">Used in</span><a href="#" style="color:{C["g6"]};text-decoration:underline;text-underline-offset:2px">player.tscn</a><span style="flex:1"></span><span class="mut">Fox hero</span></div>'
           f'<div class="row" style="gap:6px">{ic("check", C["ok"], 13)}<span class="mut">Skeleton matches the Rig fox_run</span></div></div>')
    gu = panel([('game', 'Game use', 'g7'), ('uv', 'UV', 't3')], use, h=142)

    right = (f'<div style="width:304px;flex:none;display:flex;flex-direction:column;border-left:1px solid {C["gap"]}">{outl}{split()}{pr}{split()}{gu}</div>')
    strip = icon_strip([('uv', 'UV editor', 'g8'), ('brush', 'Paint 3D', 'g8'), ('ref', 'Reference images', 'g6'), ('history', 'History', 't2'), ('grid', 'Grid and snap', 't2')])

    body = (f'<div class="k" style="width:{W}px;height:{H}px;display:flex;flex-direction:column;background:{C["bg"]};overflow:hidden">'
            + shell_bar(W, 'Model', [('Paint', C['g2']), ('Ref', C['g6']), ('Model', C['g7']), ('Level', C['g4']), ('Forge', C['ember'])])
            + mbar([('cube', C['g7'], 'fox_hero.kmodel', True), ('cube', C['g7'], 'crate_wood.kmodel', False)], ['File', 'Edit', 'Add', 'Mesh', 'Select', 'View'], ('Export', 'Export  Ctrl Shift E', 'export'),
                   extra=f'<button class="row" style="height:26px;padding:0 10px;border-radius:4px;background:{C["ctl"]};gap:6px;margin-right:6px">{ic("play", C["g7"], 13)}Play{keycap("F5")}</button>' + ibtn('more', 'More: Import, History, Panels', C['t2'], isz=16))
            + f'<div style="flex:1;min-height:0;display:flex">{tools}{center}{right}{strip}</div>'
            + statusbar(['Edit mode', 'Face select · 1 of 312', 'Verts 642', 'Tris 1,248', 'Grid 0.25 m', 'Drag: move · Shift: snap · Alt: duplicate · Esc: cancel'], 'Forest jam / art / models')
            + '</div>')
    return 'Model', W, H, body

# ======================= LEVEL =======================
def level_scene():
    G, GL, ST = '#6d6258', '#9b8d7e', '#4c433b'
    ex = {'edge': 'rgba(0,0,0,.45)'}
    wl = []
    def wall(b, col=G): wl.append((b, col, ex))
    wt = 0.3
    # Entrance hall x0..9, y0..7
    wall((0, 0, -0.3, 9, 7, 0), '#4a5a3f')
    wall((0, 0, 0, 9, wt, 3)); wall((0, 7 - wt, 0, 9, 7, 3)); wall((0, 0, 0, wt, 7, 3))
    wall((9 - wt, 0, 0, 9, 2.4, 3)); wall((9 - wt, 4.6, 0, 9, 7, 3)); wall((9 - wt, 2.4, 2.2, 9, 4.6, 3))
    # corridor x9..15 y2.4..4.6
    wall((9, 2.4, -0.3, 15, 4.6, 0), '#4a5a3f')
    wall((9, 2.1, 0, 15, 2.4, 2.6)); wall((9, 4.6, 0, 15, 4.9, 2.6))
    # den x15..26, y-2..9
    wall((15, -2, -0.3, 26, 9, 0), '#4a5a3f')
    wall((15, -2, 0, 26, -1.7, 3.4)); wall((15, 8.7, 0, 26, 9, 3.4)); wall((25.7, -2, 0, 26, 9, 3.4))
    wall((15, -2, 0, 15.3, 2.4, 3.4)); wall((15, 4.6, 0, 15.3, 9, 3.4)); wall((15, 2.4, 2.4, 15.3, 4.6, 3.4))
    # inner pillars and platforms in the den
    wall((18, 1, 0, 19.2, 2.2, 3.4), ST); wall((18, 5.8, 0, 19.2, 7, 3.4), ST)
    wall((21, 2.2, 0, 25, 6.8, 0.6), '#8a6a3a'); wall((22.4, 3.4, 0.6, 24.6, 5.6, 1.1), '#a07a40')
    # door (selected): a block in the entrance east gap
    return wl

def level_view(kind, w, h, hl):
    wl = level_scene()
    if kind == 'persp':
        cam = Cam(-42, 38, 21, w * .22, h * .6, (13, 3.5, 0)); cam.cx = w * .5
    elif kind == 'top':
        cam = Cam(0, 90, 24, w * .5, h * .5, (13, 3.5, 0))
    elif kind == 'front':
        cam = Cam(0, 0, 28, w * .5, h * .5, (13, 3.5, 1.7))
    else:
        cam = Cam(90, 0, 62, w * .5, h * .5, (13, 3.5, 1.7))
    inner = ''
    if kind != 'persp': inner += grid_floor(cam, -4, 30, -6, 14, 1, 0, col='#211b18', major='#332a25', axes=False)
    else: inner += grid_floor(cam, -4, 32, -6, 14, 1, -0.3, col='#211b18', major='#332a25', axes=False)
    items = boxes(cam, wl)
    # entities
    ent = ''
    def marker(x, y, z, col, r=7, label=None, shape='c'):
        p = cam.pt(x, y, z)
        s = f'<circle cx="{p[0]:.1f}" cy="{p[1]:.1f}" r="{r}" fill="{col}" stroke="#15110f" stroke-width="1.4"/>' if shape == 'c' else f'<rect x="{p[0] - r:.1f}" y="{p[1] - r:.1f}" width="{2 * r}" height="{2 * r}" rx="2" fill="{col}" stroke="#15110f" stroke-width="1.4"/>'
        if label and kind in ('persp', 'top'): s += f'<rect x="{p[0] + r + 8:.1f}" y="{p[1] - 18:.1f}" width="{len(label) * 6.4 + 12:.0f}" height="18" rx="4" fill="#15110f" fill-opacity=".9" stroke="#3a2f29"/><text x="{p[0] + r + 14:.1f}" y="{p[1] - 5:.1f}" fill="#d8cbbf" font-size="11" font-family="Inter">{label}</text>'
        return s, p
    s1, spawn = marker(2, 3.5, 0.9, C['g4'], label='Player spawn')
    s2, en = marker(21.5, 2.6, 0.9, C['danger'], 6, 'Boar', 'r')
    s3, pk = marker(23.5, 4.5, 1.6, '#f3c27a', 6, 'Acorn x3')
    s4, btn = marker(5.5, 6.2, 0.9, C['g5'], 6, 'Button', 'r')
    s5, ck = marker(16.6, 3.5, 1.2, C['g6'], 6, 'Checkpoint', 'r')
    ent += s1 + s2 + s3 + s4 + s5
    # trigger volume (translucent blue box)
    tv = draw(boxes(cam, [((18.2, 2.6, 0, 20.6, 5.4, 2.4), '#5cb4ef', {'edge': '#5cb4ef', 'op': .16})]))
    # door (selected, orange outline) at entrance east wall
    door = draw(boxes(cam, [((8.7, 2.4, 0, 9, 4.6, 2.2), '#8a5a33', {'edge': '#ff9a52', 'op': .95})]))
    # link: button -> door
    d0 = cam.pt(8.85, 3.5, 1.1)
    link = f'<line x1="{btn[0]:.1f}" y1="{btn[1]:.1f}" x2="{d0[0]:.1f}" y2="{d0[1]:.1f}" stroke="{C["g5"]}" stroke-width="1.6" stroke-dasharray="5 3"/>'
    # leak line from spawn (checker)
    lk = cam.pt(9.4, 1.2, 0.2)
    leak = f'<line x1="{spawn[0]:.1f}" y1="{spawn[1]:.1f}" x2="{lk[0]:.1f}" y2="{lk[1]:.1f}" stroke="{C["danger"]}" stroke-width="2" opacity=".0"/>'
    # gizmo handles on door (face handles)
    hs = ''
    for p in [cam.pt(8.85, 2.4, 1.1), cam.pt(8.85, 4.6, 1.1), cam.pt(8.85, 3.5, 2.2)]:
        hs += f'<rect x="{p[0] - 4:.1f}" y="{p[1] - 4:.1f}" width="8" height="8" fill="#ff9a52" stroke="#15110f"/>'
    nm = {'persp': 'Perspective', 'top': 'Top', 'front': 'Front', 'side': 'Side'}[kind]
    if kind in ('top', 'front', 'side'):
        inner += draw(items) + tv + door + link + ent + hs
    else:
        inner += draw(items) + tv + door + link + ent + hs
    # scale bar for flat views
    sb = ''
    if kind != 'persp':
        sb = f'<g><line x1="14" y1="{h - 14}" x2="{14 + 5 * cam.k}" y2="{h - 14}" stroke="#a39385" stroke-width="1.4"/><text x="{14 + 5 * cam.k + 6}" y="{h - 10}" fill="#a39385" font-size="11" font-family="Inter">5 m</text></g>'
    chips = f'<div class="row" style="position:absolute;left:8px;top:8px;gap:6px">{vchip(nm, "grid" if kind != "persp" else "orbit", C["t2"], hl)}' + (vchip('Textured', 'texture', C['g8']) if kind == 'persp' else vchip('Grid 0.5 m')) + '</div>'
    if kind == 'persp':
        chips += f'<div class="row" style="position:absolute;right:8px;top:8px;gap:6px">{vchip("Fly  F", "walk", C["g4"])}</div>'
    return f'<div style="flex:1;min-width:0;min-height:0;position:relative;overflow:hidden">{svg(w, h, inner + sb, "#171310")}{chips}</div>'

def board_level():
    W, H = 1920, 1080
    cw = 1920 - 40 - 304 - 36 - 3
    vh_total = 1080 - 34 - 34 - 36 - 24 - 6 - 162
    vw, vh = (cw - 3) // 2, (vh_total - 3) // 2
    views = (f'<div style="flex:1;min-height:0;display:flex;flex-direction:column;gap:3px;background:{C["gap"]}">'
             f'<div style="flex:1;display:flex;gap:3px;min-height:0">{level_view("persp", vw, vh, True)}{level_view("top", vw, vh, False)}</div>'
             f'<div style="flex:1;display:flex;gap:3px;min-height:0">{level_view("front", vw, vh, False)}{level_view("side", vw, vh, False)}</div></div>')

    ctx = ctxbar('room', 'Room', 'g4', [bar('Wall', '0.30 m', 30, 90), bar('Height', '3.0 m', 55, 90), chk('Roof', False), chk('Join rooms', True), '<span class="sep"></span>',
                                      seg([('cube', 'Solid'), ('hollow', 'Hollow')], 0), chk('Snap  0.5 m', True), f'<span class="pill">W 9.0  D 7.0 m</span>'],
                 right=seg([(None, '1 view'), (None, '4 views')], 1) + ibtn('sliders', 'All tool settings', C['t2']))

    tools = tcol([[('rect', 'Select  Q', 'g6'), ('rotate', 'Transform  T', 'g7')],
                  [('cube', 'Block  B', 'g4'), ('room', 'Room  R', 'g4'), ('door', 'Door and window  D', 'g4'), ('corridor', 'Corridor, wall, stairs  C', 'g4'), ('poly', 'Polygon shape  Shift N', 'g4')],
                  [('clip', 'Clip  S', 'g1'), ('hollow', 'Hollow', 'g1'), ('measure', 'Measure  Shift R', 'g1')],
                  [('terrain', 'Terrain', 'g3'), ('scatter', 'Scatter  Shift S', 'g3'), ('decal', 'Decal', 'g3')],
                  [('spawn', 'Entity  Spawn, pickup, trigger', 'g5'), ('light', 'Light', 'g5'), ('link', 'Link entities', 'g5')],
                  [('texture', 'Texture faces  X', 'g8')]], 'room')

    # textures shelf
    def tex(name, bg, sel=False, star=False, used=False):
        st = f'background:{C["sel"]};box-shadow:inset 0 0 0 1px {C["t2"]};' if sel else ''
        return (f'<div style="width:78px;flex:none;display:flex;flex-direction:column;gap:4px;padding:4px;border-radius:5px;{st}">'
                f'<div style="width:70px;height:56px;border-radius:3px;background:{bg};position:relative;box-shadow:inset 0 0 0 1px rgba(255,255,255,.08)">'
                + (f'<span style="position:absolute;right:3px;top:3px">{ic("star", "#f3c27a", 12, 2)}</span>' if star else '')
                + f'</div><span class="sm" style="color:{C["t1"] if sel else C["t2"]};white-space:nowrap;overflow:hidden;text-overflow:ellipsis">{name}</span></div>')
    brick = 'repeating-linear-gradient(0deg,rgba(0,0,0,.28) 0 2px,transparent 2px 14px),repeating-linear-gradient(90deg,rgba(0,0,0,.2) 0 2px,transparent 2px 28px),#6f4f3c'
    stone = 'repeating-linear-gradient(45deg,rgba(255,255,255,.05) 0 6px,transparent 6px 12px),#6d6258'
    moss = 'radial-gradient(circle at 30% 40%,#6f8a52 0 10px,transparent 11px),radial-gradient(circle at 70% 65%,#56703f 0 12px,transparent 13px),#4a5a3f'
    wood = 'repeating-linear-gradient(90deg,rgba(0,0,0,.22) 0 2px,transparent 2px 11px),#8a6a3a'
    dirt = 'radial-gradient(circle at 20% 30%,#5e4631 0 3px,transparent 4px),radial-gradient(circle at 60% 70%,#5e4631 0 4px,transparent 5px),#7a5c42'
    rock = 'linear-gradient(135deg,#5a5249 0 50%,#4c443c 50%)'
    roots = 'repeating-linear-gradient(115deg,#3a2a1f 0 3px,#59432f 3px 9px)'
    sky = 'linear-gradient(#1f3b5c,#e9a46a)'
    tx = [('stone_wall', stone, True), ('brick_red', brick, False), ('moss', moss, False, True), ('wood_plank', wood, False), ('dirt', dirt, False), ('rock', rock, False, True), ('roots', roots, False), ('sky_dusk', sky, False)]
    shelf_body = (f'<div class="row" style="padding:6px 8px;gap:6px"><div class="pill" style="height:22px;width:190px">{ic("search", C["t3"], 13)}<span class="mut">Search textures</span></div>'
                  + ''.join(f'<span class="pill" style="height:22px;{"background:%s;color:%s" % (C["sel"], C["t1"]) if i == 1 else ""}">{t}</span>' for i, t in enumerate(['All', 'Used', 'Recent', 'Starred']))
                  + f'<span style="flex:1"></span><span class="sm mut">42 textures · 6 used in this level</span><button class="pill" style="height:22px">{ic("texture", C["g8"], 12)}Replace everywhere</button></div>'
                  f'<div class="row" style="padding:0 8px;gap:4px;align-items:flex-start">'
                  + ''.join(tex(t[0], t[1], t[2], len(t) > 3 and t[3]) for t in tx) + '</div>')
    shelf = panel([('texture', 'Textures', 'g8'), ('cube', 'Shapes', 't3')], shelf_body, h=162)

    center = f'<div style="flex:1;min-width:0;display:flex;flex-direction:column;background:{C["bg"]}">{ctx}{split()}{views}{split()}{shelf}</div>'

    # outliner with layers and entities
    tri = lambda t: f'<span class="sm mut">{t}</span>'
    ol = (orow(0, 'layers', C['g4'], 'Entrance', chev=True, extra=tri('6'))
          + orow(1, 'room', C['g4'], 'Entrance hall')
          + orow(1, 'door', C['g4'], 'door_den', sel=True, extra=ic('link', C['g5'], 13))
          + orow(1, 'link', C['g5'], 'button_door', extra=tri('to door_den'))
          + orow(1, 'spawn', C['g5'], 'Player spawn')
          + orow(0, 'layers', C['g4'], 'Den', chev=True, extra=tri('9'))
          + orow(1, 'enemy', C['g1'], 'Boar spawn')
          + orow(1, 'star', '#f3c27a', 'Acorn pickup x3')
          + orow(1, 'trigger', C['g6'], 'Boss trigger', extra=ic('link', C['g6'], 13))
          + orow(1, 'spawn', C['g6'], 'Checkpoint')
          + orow(0, 'layers', C['t3'], 'Secret cave', chev=False, vis=False, dim=True, extra=tri('4')))
    ol_foot = (ibtn('plus', 'Add entity  Shift A', C['ok'], s=26, isz=15) + ibtn('layers', 'New layer', C['g4'], s=26, isz=15) + ibtn('copy', 'Duplicate  Shift D', C['t2'], s=26, isz=15)
               + '<span style="flex:1"></span>' + ibtn('trash', 'Delete  X', C['danger'], s=26, isz=15))
    outl = panel([('layers', 'Outliner', 'g4'), ('search', 'Find', 't3')], ol, footer=ol_foot, h=348)

    props = (sec('Door', 'door', C['g4']) + pick('Class', 'Door') + pick('Opens on', 'button_door') + sw('Starts open', False, 'door', C['g4'])
             + bar_row('Open speed', '1.5 m/s', 50) + bar_row('Width', '2.2 m', 60) + bar_row('Height', '2.2 m', 65)
             + sec('Transform', 'move', C['g7']) + xyz('Position', ['8.85', '3.50', '1.10'], 'm') + xyz('Size', ['0.30', '2.20', '2.20'], 'm')
             + sec('Links', 'link', C['g5']) + link_row('button_door', 'opens') + link_row('Boss trigger', 'closes')
             + sec('Godot node', 'game', C['g7'], False))
    pr = panel([('door', 'Object', 'g4'), ('texture', 'Texture', 't3')], props, flex='1 1 0') + split() + panel([('light', 'Env', 'g5')], env_block(), flex='1 1 0')

    chk_body = (f'<div style="padding:4px 0">'
                + f'<div class="row" style="height:28px;padding:0 8px;gap:8px">{ic("warn", C["danger"], 14)}<span style="flex:1">Leak from the spawn</span><span class="sm mut">Entrance hall</span></div>'
                + f'<div class="row" style="height:28px;padding:0 8px;gap:8px">{ic("warn", "#f3c27a", 14)}<span style="flex:1">Texture missing on 2 faces</span><span class="sm mut">Den</span></div>'
                + f'<div class="row" style="height:28px;padding:0 8px;gap:8px">{ic("check", C["ok"], 14)}<span style="flex:1;color:{C["t2"]}">Spawn on the floor, 3 colliders ok</span></div></div>')
    chkp = panel([('check', 'Checker  F7', 'g6')], chk_body, h=130)
    right = f'<div style="width:304px;flex:none;display:flex;flex-direction:column;border-left:1px solid {C["gap"]}">{outl}{split()}{pr}{split()}{chkp}</div>'
    strip = icon_strip([('walk', 'Navigation preview', 'g4'), ('light', 'Baked lighting', 'g5'), ('ref', 'Reference images', 'g6'), ('history', 'History', 't2'), ('grid', 'Grid and snap', 't2')])

    body = (f'<div class="k" style="width:{W}px;height:{H}px;display:flex;flex-direction:column;background:{C["bg"]};overflow:hidden">'
            + shell_bar(W, 'Level', [('Paint', C['g2']), ('Ref', C['g6']), ('Model', C['g7']), ('Level', C['g4']), ('Forge', C['ember'])])
            + mbar([('room', C['g4'], 'forest_level.klevel', True), ('room', C['g4'], 'forest_gate.klevel', False)], ['File', 'Edit', 'Add', 'Select', 'View', 'Generate'], ('Export', 'Export  Ctrl Shift E', 'export'),
                   extra=f'<button class="row" title="Play  F5" aria-label="Play" style="height:26px;padding:0 10px;border-radius:4px;background:{C["ctl"]};gap:6px;margin-right:6px">{ic("play", C["g4"], 13)}Play{keycap("F5")}</button>' + ibtn('more', 'More: Import, Run in Godot, History', C['t2'], isz=16))
            + f'<div style="flex:1;min-height:0;display:flex">{tools}{center}{right}{strip}</div>'
            + statusbar(['Room · Drag: draw · Shift: square · Esc: cancel', 'Snap 0.5 m', 'Brushes 19', 'Entities 11', '2 problems'], 'Forest jam / levels / forest_level.klevel')
            + '</div>')
    return 'Level', W, H, body

def bar_row(label, val, pct):
    return f'<div class="row" style="height:26px;padding:0 8px"><span class="lbl" style="width:78px;flex:none">{label}</span><div class="bar"><b style="width:{pct}%"></b><span></span><span>{val}</span></div></div>'

def link_row(name, verb):
    return (f'<div class="row" style="height:26px;padding:0 8px;gap:8px">{ic("link", C["g5"], 13)}<span style="flex:1">{name}</span><span class="sm mut">{verb}</span>{ibtn("close", "Remove link", C["t3"], s=22, isz=12)}</div>')

BOARDS_M = [('M-Model.dc.html', board_model), ('M-Level.dc.html', board_level)]
