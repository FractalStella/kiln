# Art group redesign boards: Rig, Ref, Fonts, Brushes (siblings of Paint). Uses ui.py helpers.
from ui import *
import ui

P.update({
 'bone': 'M6 18l2-2M16 8l2-2M8 16l8-8M4 20a2 2 0 104 0 2 2 0 00-4 0zM16 4a2 2 0 104 0 2 2 0 00-4 0z',
 'mesh': 'M4 5h16v14H4zM4 12h16M12 5v14M4 5l8 7 8-7M4 19l8-7 8 7',
 'weights': 'M12 3c3 4 6 7 6 11a6 6 0 01-12 0c0-4 3-7 6-11zM9 15h6',
 'pivot': 'M12 9a3 3 0 110 6 3 3 0 010-6zM12 2v5M12 17v5M2 12h5M17 12h5',
 'liquid': 'M3 15c3-5 5 3 9-2s6-3 9-1M3 20c3-4 5 2 9-2s6-2 9-1M12 3c2 3 4 4 4 6a4 4 0 01-8 0c0-2 2-3 4-6z',
 'hole': 'M4 4h16v16H4zM12 8a4 4 0 110 8 4 4 0 010-8z',
 'play': 'M7 4l13 8-13 8z', 'pause': 'M7 5v14M17 5v14', 'skipb': 'M18 5v14M16 5l-9 7 9 7', 'skipf': 'M6 5v14M8 5l9 7-9 7',
 'key': 'M12 4l7 8-7 8-7-8z', 'loop': 'M4 11V9a3 3 0 013-3h11M15 3l3 3-3 3M20 13v2a3 3 0 01-3 3H6M9 21l-3-3 3-3',
 'bonetool': 'M5 19L19 5M5 19h.01M19 5h.01',
 'note': 'M5 4h14v12l-4 4H5zM15 20v-4h4M8 9h8M8 13h5',
 'keep': 'M9 4h6l-1 6 3 3H7l3-3zM12 13v8',
 'flipx': 'M12 3v18M8 7L3 12l5 5M16 7l5 5-5 5', 'grey': 'M12 3a9 9 0 100 18zM12 3v18',
 'arrange': 'M4 4h7v7H4zM13 4h7v4h-7zM13 10h7v10h-7zM4 13h7v7H4z',
 'pick2': 'M14 4l6 6M11 7l6 6M16 9L7 18l-3 1 1-3 9-9',
 'copy': 'M8 8h11v12H8zM5 16V4h11',
 'font': 'M5 20L11 5h2l6 15M7.5 14h9',
 'print': 'M7 9V4h10v5M7 17H4v-7h16v7h-3M7 14h10v6H7z',
 'tip': 'M12 3a9 9 0 100 18 9 9 0 000-18zM12 8a4 4 0 100 8 4 4 0 000-8z',
 'wave': 'M3 12c2-6 4-6 6 0s4 6 6 0 4-6 6 0',
 'drop': 'M12 3c3 4 6 7 6 11a6 6 0 01-12 0c0-4 3-7 6-11z',
 'taper': 'M3 12l18-5v10z', 'scatter': 'M6 6h.01M12 4h.01M18 7h.01M5 13h.01M11 11h.01M17 14h.01M8 19h.01M15 19h.01',
 'grain': 'M4 4h16v16H4zM8 8h.01M14 7h.01M11 12h.01M17 12h.01M8 16h.01M14 17h.01',
 'stab': 'M3 16c3 0 3-8 6-8s3 8 6 8 3-4 6-4',
 'lib': 'M5 4v16M10 4v16M15 5l4 1-3 14-4-1z',
 'dual': 'M9 9a5 5 0 110 .01M15 15a5 5 0 110 .01',
 'check': 'M5 12l5 5 9-10',
 'lig': 'M4 18V8a3 3 0 016 0v10M10 12h4M14 18V8a3 3 0 016 0',
 'accent': 'M12 3l2 3M6 20l6-14 6 14M8.5 15h7',
 'ruler': 'M3 8h18v8H3zM7 8v3M11 8v4M15 8v3M19 8v4',
 'upload': 'M12 15V3M7 8l5-5 5 5M4 15v5h16v-5',
 'link': 'M10 14a4 4 0 005.7 0l3-3a4 4 0 00-5.7-5.7l-1 1M14 10a4 4 0 00-5.7 0l-3 3a4 4 0 005.7 5.7l1-1',
})

W, H = 1920, 1080
ART = [('Paint', C['g2']), ('Rig', C['g2']), ('Ref', C['g2']), ('Fonts', C['g2']), ('Brushes', C['g2']), ('Forge', C['ember'])]

def mbar(doc, dot, icon='brush', mid='', main=('export', 'Export'), saved='Saved', extra_docs='', menus=(), switch=''):
    mn = ''.join(f'<button class="menu">{n}{ic("chev", C["t3"], 12)}</button>' for n in menus)
    docs = (f'<div class="row" style="height:34px;gap:2px;align-items:flex-end">'
            f'<div class="row" style="height:35px;margin-bottom:-1px;padding:0 10px;background:{C["dock"]};border-radius:6px 6px 0 0;gap:8px">{ic(icon, C["g2"], 13)}<span>{doc}</span>'
            f'<span style="width:6px;height:6px;border-radius:3px;background:{C["g2"] if dot else "transparent"}"></span>{ic("close", C["t3"], 12)}</div>{extra_docs}'
            f'<button class="ib" aria-label="New" title="New  Ctrl N" style="width:28px;height:28px;margin-bottom:3px">{ic("plus", C["t3"], 14)}</button></div>')
    right = (switch + mid + f'<span class="row sm mut" style="gap:5px;margin:0 8px">{ic("dot", C["ok"], 10, 6)}{saved}</span>'
             f'<button class="row" aria-label="{main[1]}" style="height:26px;padding:0 12px;border-radius:4px;background:{C["fill"]};color:#fff;font-weight:600;gap:6px">{ic(main[0], "#fff", 14)}{main[1]}</button>')
    sepm = f'<span class="sep" style="margin:0 6px"></span>{mn}' if menus else ''
    return (f'<div class="row" style="height:34px;padding:0 8px 0 4px;background:{C["head"]};border-bottom:1px solid {C["line"]};gap:2px;align-items:flex-end">'
            f'{docs}<div class="row" style="height:34px;gap:2px">{sepm}</div><span style="flex:1"></span><div class="row" style="height:34px;gap:2px">{right}</div></div>')

def stat(items, path):
    s = f'<span class="sep"></span>'.join(f'<span>{i}</span>' for i in items)
    return (f'<div class="row sm" style="height:24px;padding:0 8px;background:{C["head"]};border-top:1px solid {C["gap"]};color:{C["t3"]};gap:10px">{s}<span style="flex:1"></span>'
            f'{ic("folder", C["g2"], 12)}<span>{path}</span></div>')

def root(active, mb, main_row, status, extra=''):
    return (f'<div class="k" style="width:{W}px;height:{H}px;display:flex;flex-direction:column;background:{C["bg"]};overflow:hidden;position:relative">'
            + shell_bar(W, active, ART) + mb + f'<div style="flex:1;min-height:0;display:flex;flex-direction:column">{main_row}</div>' + status + extra + '</div>')

def col(w, inner, side='r'):
    return f'<div style="width:{w}px;flex:none;display:flex;flex-direction:column;border-{"right" if side == "r" else "left"}:1px solid {C["gap"]}">{inner}</div>'

def vsplit():
    return f'<div style="width:3px;flex:none;background:{C["gap"]}"></div>'

def srow(inner, sel=False, h=30, extra=''):
    bg = f'background:{C["sel"]};box-shadow:inset 2px 0 {C["t2"]};' if sel else ''
    return f'<div class="row" style="height:{h}px;padding:0 8px;gap:8px;flex:none;{bg}{extra}">{inner}</div>'

def pillb(t, on=False, flex=False, g=None):
    st = f'background:{C["sel"]};color:{C["t1"]}' if on else ''
    return f'<span class="pill" style="height:22px;padding:0 8px;{"flex:1;justify-content:center;" if flex else ""}{st}">{(ic(g[0], g[1], 13) if g else "")}{t}</span>'

def btn(t, g=None, gc=None, h=26, strong=False):
    return f'<button class="row" style="height:{h}px;padding:0 10px;border-radius:4px;background:{C["ctl"]};gap:6px;{"font-weight:600;" if strong else ""}flex:none">{ic(g, gc or C["t2"], 13) if g else ""}{t}</button>'

def search(ph, w=None):
    return f'<div class="pill" style="height:24px;{"width:%dpx;" % w if w else "flex:1;"}">{ic("search", C["t3"], 13)}<span class="mut">{ph}</span></div>'

def fabricate_dock_empty(): return ''

# ====================================================================== RIG
def fox_svg(w, h):
    o, d, wt, k = '#d9622b', '#a8451c', '#f1e2cc', '#2a1710'
    bone = lambda x1, y1, x2, y2, sel=False: (
        f'<path d="M{x1},{y1} L{(x1 * 3 + x2) / 4 + (y2 - y1) * .08:.0f},{(y1 * 3 + y2) / 4 - (x2 - x1) * .08:.0f} L{x2},{y2} L{(x1 * 3 + x2) / 4 - (y2 - y1) * .08:.0f},{(y1 * 3 + y2) / 4 + (x2 - x1) * .08:.0f} Z" '
        f'fill="{"rgba(255,122,46,.35)" if sel else "rgba(37,194,194,.28)"}" stroke="{C["ember"] if sel else C["g5"]}" stroke-width="1.5"/>'
        f'<circle cx="{x1}" cy="{y1}" r="4" fill="#0d0a09" stroke="{C["ember"] if sel else C["g5"]}" stroke-width="1.5"/>')
    mesh = ''.join(f'<path d="M{a},{b} L{c},{dd}" stroke="{C["g5"]}" stroke-width=".8" opacity=".7"/>' for a, b, c, dd in
                   [(120, 230, 230, 215), (112, 262, 232, 252), (118, 292, 236, 288), (150, 205, 150, 305), (190, 205, 190, 312), (230, 212, 230, 300), (120, 230, 190, 312), (150, 205, 236, 288), (112, 262, 190, 205)])
    return (f'<svg width="{w}" height="{h}" viewBox="0 0 700 480" style="display:block">'
            f'<path d="M232 276C170 316 112 308 84 250 62 202 98 160 126 168 112 206 150 238 232 238Z" fill="{o}"/><path d="M96 190C80 218 90 246 112 262 104 236 106 210 96 190Z" fill="{wt}"/>'
            f'<path d="M286 380h26l8 40h-36zM346 384h26l6 36h-34z" fill="{d}"/><path d="M262 384h26l4 38h-32zM402 372h24l-2 48h-30z" fill="{o}"/>'
            f'<ellipse cx="340" cy="290" rx="122" ry="66" fill="{o}"/><path d="M380 300c30 10 60 4 80-20 0 36-30 62-76 62z" fill="{wt}"/>'
            f'<path d="M440 230l42-66 30 44 60-8c20 4 40 24 46 40-18 22-50 32-90 28-36-2-70-14-88-38z" fill="{o}"/>'
            f'<path d="M482 164l-6 -50 36 38zM522 172l22-48 6 54z" fill="{d}"/><path d="M510 232c20 14 48 16 70 4-4 18-26 28-52 26-14-4-20-14-18-30z" fill="{wt}"/>'
            f'<circle cx="548" cy="214" r="5" fill="{k}"/><path d="M596 232l14 6-14 8z" fill="{k}"/>'
            + mesh + bone(340, 330, 340, 292) + bone(340, 292, 420, 262) + bone(420, 262, 500, 214) + bone(500, 214, 560, 226, True)
            + bone(332, 300, 250, 262) + bone(250, 262, 170, 248) + bone(170, 248, 104, 214)
            + bone(300, 330, 292, 410) + bone(372, 332, 376, 410) + bone(404, 320, 420, 410)
            + f'<circle cx="340" cy="330" r="7" fill="none" stroke="{C["t1"]}" stroke-width="1.5"/><path d="M340 322v16M332 330h16" stroke="{C["t1"]}" stroke-width="1.2"/>'
            f'<path d="M80 430h540" stroke="{C["line"]}" stroke-width="1.5" stroke-dasharray="6 5"/></svg>')

def board_rig():
    tools = [[('select', 'Select  V', 'g7'), ('pivot', 'Pivot  P', 'g7')],
             [('bone', 'Bone  B', 'g5'), ('weights', 'Weights  W', 'g5')],
             [('mesh', 'Mesh  M', 'g6'), ('liquid', 'Liquid  Q', 'g6')],
             [('mask', 'Mask  K', 'g8'), ('hole', 'Hole  H', 'g8'), ('text', 'Text  T', 'g8')],
             [('hand', 'Pan  Space', 't2'), ('zoom', 'Zoom  Z', 't2')]]
    P.setdefault('select', 'M5 3l13 9-6 1.5L9 20z')
    tc = ''
    for gi, g in enumerate(tools):
        for n, l, c in g:
            on = n == 'bone'
            tc += (f'<button class="ib" aria-label="{l}" title="{l}" style="position:relative;width:32px;height:32px;{"background:%s;" % C["esoft"] if on else ""}">'
                   + (f'<span style="position:absolute;left:-4px;top:6px;bottom:6px;width:2px;border-radius:2px;background:{C["ember"]}"></span>' if on else '')
                   + ic(n, C['ember'] if on else C[c], 18) + '</button>')
        if gi < len(tools) - 1: tc += f'<span style="width:18px;height:1px;background:{C["line"]};margin:3px 0"></span>'
    toolcol = f'<div style="width:40px;flex:none;background:{C["dock"]};border-right:1px solid {C["gap"]};display:flex;flex-direction:column;align-items:center;padding:6px 0;gap:2px">{tc}</div>'
    # left: Layers / Bones
    lay = [(0, 'Head', 'g6', True), (1, 'Ear front', 'g6', True), (1, 'Eye', 'g6', True), (0, 'Body', 'g6', True), (0, 'Chest white', 'g6', True), (0, 'Tail', 'g6', True),
           (0, 'Legs', 'grp', True), (1, 'Front leg', 'g6', True), (1, 'Back leg', 'g6', True), (1, 'Far legs', 'g6', False), (0, 'Shadow', 'g8', True)]
    rows = ''
    for i, (ind, n, c, vis) in enumerate(lay):
        sel = n == 'Head'
        if c == 'grp':
            rows += srow(ibtn('eye', 'Show or hide', C['t2'], s=24, isz=14) + ic('chev', C['t3'], 11) + ic('folder', C['g2'], 14) + f'<b style="font-weight:600;flex:1">{n}</b><span class="sm mut">3 layers · group</span>', h=32); continue
        rows += srow(ibtn('eye' if vis else 'eyeoff', 'Show or hide', C['t2'] if vis else C['t3'], s=24, isz=14) + f'<span style="width:{ind * 14}px;flex:none"></span>'
                     + f'<span style="width:30px;height:22px;border-radius:3px;flex:none;background:url({BLOB}) {(i*37)%90}% {(i*53)%90}%/420px auto;box-shadow:inset 0 0 0 1px rgba(255,255,255,.08)"></span>'
                     + f'<span style="flex:1;{"color:%s" % C["t3"] if not vis else ""}">{n}</span>' + (ic('mesh', C['g5'], 13) if n in ('Tail', 'Head') else ''), sel=sel, h=32)
    bones = ''
    bl = [(0, 'root'), (1, 'spine'), (2, 'neck'), (3, 'head'), (3, 'jaw'), (1, 'tail', ), (2, 'tail_2'), (3, 'tail_3'), (1, 'front_leg'), (1, 'back_leg')]
    for ind, n in bl[:6]:
        pass
    lbody = rows
    lfoot = (ibtn('plus', 'Add pictures', C['ok'], s=26, isz=15) + ibtn('folder', 'New group', C['g2'], s=26, isz=15) + ibtn('mesh', 'Auto mesh', C['g6'], s=26, isz=15)
             + '<span style="flex:1"></span>' + ibtn('trash', 'Remove layer', C['danger'], s=26, isz=15))
    left = col(264, panel([('folder', 'Layers', 'g6'), ('bone', 'Bones', 't3')], lbody, footer=lfoot, flex='1 1 0') + split()
               + panel([('game', 'Game use', 'g7')], srow(ic('link', C['g7'], 13) + '<span class="mut">Used in</span><a href="#" style="color:%s;text-decoration:underline;text-underline-offset:2px">forest_level.tscn</a>' % C['g6'], h=30)
                       + srow(f'<span class="mut">Exports</span><span style="flex:1"></span><span>.glb · Godot · Kiln asset</span>', h=26) + srow('<span class="mut">Clips</span><span style="flex:1"></span><span>6 · 30 fps</span>', h=26), h=118))
    # canvas
    badge = (f'<div class="row" style="position:absolute;left:12px;top:12px;height:24px;padding:0 10px;border-radius:12px;background:rgba(26,22,20,.92);box-shadow:0 0 0 1px {C["line"]};gap:6px">{ic("dot", C["danger"], 10, 6)}<b style="font-weight:600">Animate</b><span class="mut">hero_fox · run</span></div>')
    hud = (f'<div class="row" style="position:absolute;left:50%;bottom:12px;transform:translateX(-50%);height:30px;padding:0 4px;gap:2px;border-radius:15px;background:rgba(26,22,20,.92);box-shadow:0 6px 20px rgba(0,0,0,.45),0 0 0 1px {C["line"]}">'
           + ibtn('zoom', 'Zoom out', C['t2'], s=24, isz=14) + f'<span class="pill" style="height:22px;background:none;color:{C["t1"]}">100 %</span>' + ibtn('fit', 'Fit  Ctrl 0', C['t2'], s=24, isz=14) + '<span class="sep"></span>'
           + ibtn('grid', 'Grid', C['t2'], s=24, isz=14) + ibtn('eye', 'Show bones', C['g5'], on=False, s=24, isz=14) + ibtn('mesh', 'Show meshes', C['g5'], s=24, isz=14) + '</div>')
    cv = (f'<div style="flex:1;min-width:0;position:relative;background:{C["bg"]};display:flex;align-items:center;justify-content:center;overflow:hidden">'
          f'<div style="position:relative;width:760px;height:521px;flex:none;border-radius:4px;background:#161210;box-shadow:inset 0 0 0 1px {C["line"]}">'
          f'<div style="position:absolute;inset:0;background:linear-gradient(transparent 0,transparent 79px,rgba(255,255,255,.02) 80px) 0 0/100% 80px,linear-gradient(90deg,transparent 0,transparent 79px,rgba(255,255,255,.02) 80px) 0 0/80px 100%"></div>{fox_svg(760, 521)}</div>{badge}{hud}</div>')
    # ctx bar (tool options)
    cb = (f'<div class="row" style="height:36px;padding:0 8px;background:{C["dock"]};border-bottom:1px solid {C["gap"]};gap:10px">'
          f'<span class="row" style="height:26px;padding:0 10px 0 8px;border-radius:4px;background:{C["field"]};gap:6px">{ic("bone", C["g5"], 15)}<b style="font-weight:600">Bone</b></span><span class="sep"></span>'
          f'<span class="lbl">Parent</span><span class="pill" style="height:24px">spine{ic("chev", C["t3"], 12)}</span>' + chk('Name from chain', True) + chk('Keep length', False)
          + '<span class="sep"></span>' + seg([(None, 'Bone'), (None, 'IK'), (None, 'Drive')], 0)
          + f'<span style="flex:1"></span><span class="sm mut">Drag in the scene to draw a bone. Esc ends the chain.</span></div>')
    # inspector
    def kv(k, v, u=''):
        return f'<div class="row" style="height:26px;padding:0 8px"><span class="lbl" style="width:78px;flex:none">{k}</span><span class="pill" style="flex:1;height:22px;justify-content:space-between"><span>{v}</span><span class="sm mut">{u}</span></span></div>'
    ins = (srow(ic('bone', C['g5'], 14) + '<b style="font-weight:600;flex:1">head</b><span class="sm mut">parent neck</span>', h=32)
           + f'<div style="height:1px;background:{C["line"]};margin:0 8px 4px"></div>'
           + kv('Position', '84.0  −12.0', 'px') + kv('Rotation', '14.5', '°') + kv('Length', '62.0', 'px') + kv('Scale', '1.00  1.00')
           + srow('<span class="sm mut" style="flex:1">Skin</span>', h=26) + srow(ic('mesh', C['g6'], 14) + '<span style="flex:1">Head, Ear front, Eye</span>' + btn('Bind', 'link', C['g5'], 22), h=30)
           + kv('Weights', 'Auto', '') + kv('Inherit', 'Rotation', '')
           + srow('<span class="sm mut" style="flex:1">Keys at frame 8</span>', h=26)
           + ''.join(srow(ic('key', C['g2'], 12) + f'<span style="flex:1">{a}</span><span class="mut">{b}</span>', h=26) for a, b in [('Rotation', '14.5°'), ('Position', 'no key'), ('Scale', 'no key')]))
    extra_ins = (srow('<span class="sm mut" style="flex:1">Draw</span>', h=26) + kv('Order', '12', 'of 10') + kv('Blend', 'Normal') + kv('Opacity', '100', '%') + kv('Tint', 'None')
                 + srow('<span class="sm mut" style="flex:1">Constraints</span>', h=26) + srow(ic('link', C['g5'], 13) + '<span style="flex:1">Look at: fox</span>' + ic('close', C['t3'], 12), h=28))
    mini = (f'<div style="margin:8px;flex:1;min-height:0;border-radius:4px;background:#161210;position:relative;overflow:hidden">'
            f'<div style="position:absolute;left:50%;top:50%;transform:translate(-50%,-50%) scale(.3);transform-origin:center">{fox_svg(700, 480).replace(C["g5"], "#d9622b").replace("rgba(37,194,194,.28)", "transparent")}</div></div>'
            f'<div class="row" style="height:28px;padding:0 8px;gap:6px;flex:none">{ic("play", C["t2"], 13)}<span class="mut">run</span><span style="flex:1"></span><span class="mut">30 fps · loop</span></div>')
    right = col(300, panel([('sliders', 'Inspector', 'g5'), ('swatch', 'Effects', 't3')], ins + extra_ins, flex='1 1 0', footer=ibtn('key', 'Key selected  I', C['g2'], s=26, isz=15) + ibtn('rot', 'Reset to setup', C['t2'], s=26, isz=15) + '<span style="flex:1"></span>' + ibtn('trash', 'Delete bone', C['danger'], s=26, isz=15))
                + split() + panel([('play', 'Preview', 'g7')], mini, h=210), 'l')
    # timeline
    names = [('All keys', 'key', 't2', 0), ('root', 'bone', 'g5', 1), ('spine', 'bone', 'g5', 1), ('neck', 'bone', 'g5', 2), ('head', 'bone', 'g5', 3), ('tail_1', 'bone', 'g5', 1), ('tail_2', 'bone', 'g5', 2), ('front_leg', 'bone', 'g5', 1), ('back_leg', 'bone', 'g5', 1)]
    keys = {0: [0, 4, 8, 12, 16, 20, 24], 1: [0, 12, 24], 2: [0, 8, 16, 24], 3: [4, 12, 20], 4: [0, 8, 16, 24], 5: [0, 6, 12, 18, 24], 6: [2, 8, 14, 20], 7: [0, 6, 12, 18, 24], 8: [0, 6, 12, 18, 24]}
    fw = 28; x0 = 0
    lab, tr = '', ''
    for i, (n, g, c, ind) in enumerate(names):
        sel = n == 'head'
        lab += f'<div class="row" style="height:24px;padding:0 8px 0 {8 + ind * 12}px;gap:6px;{"background:%s;box-shadow:inset 2px 0 %s;" % (C["sel"], C["t2"]) if sel else ""}{"border-bottom:1px solid %s" % C["line"] if i == 0 else ""}">{ic(g, C[c], 12)}<span style="{"font-weight:600" if i == 0 else ""}">{n}</span></div>'
        dm = ''.join(f'<span style="position:absolute;left:{k * fw + 14 - 5}px;top:7px;width:10px;height:10px;transform:rotate(45deg);background:{C["ember"] if (sel and k == 8) else (C[c] if i else C["t2"])};border-radius:1px;"></span>' for k in keys[i])
        tr += f'<div style="height:24px;position:relative;{"background:%s;" % C["sel"] if sel else ""}{"background:rgba(255,255,255,.025);" if i % 2 == 0 and not sel else ""}{"border-bottom:1px solid %s;" % C["line"] if i == 0 else ""}">{dm}</div>'
    ruler = ''.join(f'<span class="sm mut" style="position:absolute;left:{k * fw + 14}px;top:2px;transform:translateX(-50%)">{k}</span><span style="position:absolute;left:{k * fw + 14}px;bottom:0;width:1px;height:5px;background:#5a4a40"></span>' for k in range(0, 25, 4))
    ph = 8 * fw + 14
    tl_body = (f'<div class="row" style="height:30px;padding:0 8px;gap:4px;flex:none;border-bottom:1px solid {C["line"]}">'
               f'<button class="pill" style="height:24px;gap:6px">{ic("frames", C["g7"], 13)}run{ic("chev", C["t3"], 12)}</button><span class="sep" style="margin:0 4px"></span>'
               + ibtn('skipb', 'Previous key  ,', C['t2'], s=24, isz=14) + ibtn('play', 'Play  Enter', C['ember'], on=True, s=26, isz=14) + ibtn('skipf', 'Next key  .', C['t2'], s=24, isz=14) + ibtn('loop', 'Loop', C['t2'], s=24, isz=14) + '' + f'<span class="sep" style="margin:0 4px"></span><span class="pill" style="height:24px;gap:6px;background:{C["esoft"]}" title="Onion skin: ghost frames before and after">{ic("eye", C["g7"], 13)}Onion skin<span class="mut">2 before · 2 after</span></span>'
               + f'<span class="sep" style="margin:0 4px"></span><span class="pill" style="height:22px">Frame 8 / 24</span><span class="pill" style="height:22px">0.27 s</span><span class="sep" style="margin:0 4px"></span>'
               + seg([('key', 'Dope sheet'), ('wave', 'Curves')], 0).replace('Dope sheet', '').replace('Curves', '') + f'<span class="sm mut" style="margin-left:4px">Dope sheet · Curves</span>'
               + '<span style="flex:1"></span>' + ibtn('key', 'Key selection  I', C['g2'], s=24, isz=14) + ibtn('copy', 'Copy keys  Ctrl C', C['t2'], s=24, isz=14) + ibtn('trash', 'Delete keys', C['danger'], s=24, isz=14) + ibtn('more', 'Keys menu', C['t3'], s=24, isz=14) + '</div>'
               f'<div style="flex:1;min-height:0;display:flex;overflow:hidden"><div style="width:220px;flex:none;border-right:1px solid {C["gap"]};padding-top:20px">{lab}</div>'
               f'<div style="flex:1;position:relative;overflow:hidden"><div style="height:20px;position:relative;background:{C["head"]}">{ruler}</div>{tr}'
               f'<span style="position:absolute;left:{ph}px;top:0;bottom:0;width:2px;background:{C["ember"]}"></span><span style="position:absolute;left:{ph - 6}px;top:0;width:14px;height:12px;background:{C["ember"]};clip-path:polygon(0 0,100% 0,100% 55%,50% 100%,0 55%)"></span></div></div>')
    bottom = panel([('frames', 'Timeline', 'g2'), ('wave', 'Clips', 't3')], tl_body, h=336)
    mid = f'<div style="flex:1;min-width:0;display:flex;flex-direction:column">{cb}<div style="flex:1;min-height:0;display:flex;flex-direction:column">{cv}</div>{split()}{bottom}</div>'
    modesw = (f'<div class="row" style="gap:2px;padding:2px;border-radius:5px;background:{C["field"]};margin-right:8px">'
              f'<span class="row" style="height:22px;padding:0 10px;border-radius:4px;color:{C["t2"]};gap:5px">{ic("bone", C["t3"], 13)}Setup</span>'
              f'<span class="row" style="height:22px;padding:0 10px;border-radius:4px;background:{C["hov"]};color:{C["t1"]};gap:5px">{ic("frames", C["t1"], 13)}Animate</span></div>')
    mb = mbar('hero_fox.krig', True, 'bone', mid=ibtn('undo', 'Undo  Ctrl Z', C['t2']) + ibtn('redo', 'Redo  Ctrl Y', C['t3']) + ibtn('more', 'More: close file, import options', C['t3'], s=26) , main=('export', 'Export'), menus=['File', 'Edit', 'Keys', 'View'], switch=modesw)
    main = f'<div style="flex:1;min-height:0;display:flex">{toolcol}{left}{mid}{right}</div>'
    st = stat(['Setup pose saved', '9 bones · 10 layers', 'Frame 8 / 24 · 30 fps', 'Selected: head'], 'Forest jam / art / characters')
    def fr(k, v): return f'<div class="row" style="height:26px;padding:0 8px;gap:8px"><span class="lbl" style="width:84px;flex:none">{k}</span><span class="pill" style="flex:1;height:22px;justify-content:space-between"><span>{v}</span>{ic("chev", C["t3"], 12)}</span></div>'
    pop = (f'<div style="position:absolute;right:10px;top:78px;width:280px;z-index:20;border-radius:8px;background:#2a2320;box-shadow:0 14px 36px rgba(0,0,0,.6),0 0 0 1px #3a2f29;padding:6px 0">'
           + srow('<b style="font-weight:600;flex:1">Export rig</b><span class="sm mut">hero_fox.krig</span>', h=28)
           + fr('Format', '.glb') + fr('Clips', 'All 6') + fr('Frame rate', '30 fps') + fr('Scale', '1.00')
           + srow(chk('Include meshes', True) + chk('Bake IK', True), h=28) + srow(ic('folder', C['g2'], 13) + '<span class="mut" style="flex:1">art/characters/</span>' + btn('Export', 'export', C['g2'], 24, True), h=34) + '</div>')
    return 'Rig redesigned', W, H, root('Rig', mb, main, st, pop)

# ====================================================================== REF
def pic(x, y, w, h, bg, label=None, sel=False, rot=0, extra=''):
    ring = f'box-shadow:0 0 0 1px {C["t1"]};' if sel else 'box-shadow:0 6px 18px rgba(0,0,0,.45);'
    hs = ''
    if sel:
        hs = ''.join(f'<span style="position:absolute;left:{px - 4}px;top:{py - 4}px;width:8px;height:8px;background:#fff;box-shadow:0 0 0 1px #000"></span>' for px, py in [(0, 0), (w / 2, 0), (w, 0), (0, h / 2), (w, h / 2), (0, h), (w / 2, h), (w, h)])
    return f'<div style="position:absolute;left:{x}px;top:{y}px;width:{w}px;height:{h}px;background:{bg};transform:rotate({rot}deg);{ring}">{extra}{hs}</div>'

def board_ref():
    fx = lambda c1, c2: f'linear-gradient(160deg,{c1},{c2})'
    fox_small = lambda s, bgc: (f'<svg viewBox="0 0 700 480" width="100%" height="100%" preserveAspectRatio="xMidYMid slice" style="display:block;background:{bgc}">' + fox_svg(700, 480).split('>', 1)[1].rsplit('</svg>', 1)[0].replace(C['g5'], 'transparent').replace('rgba(37,194,194,.28)', 'transparent') + '</svg>')
    items = [
        pic(90, 70, 330, 220, f'url({BLOB}) 30% 60%/cover'),
        pic(440, 50, 240, 300, fx('#7a8f6a', '#2f4a46'), extra=f'<div style="position:absolute;inset:0;background:url({BLOB}) 70% 50%/260% auto;opacity:.9"></div>'),
        pic(700, 90, 300, 200, '#e9a46a', sel=True, extra=fox_small(1, '#e9a46a')),
        pic(1030, 60, 250, 190, f'url({BLOB}) 50% 80%/cover', rot=-3),
        pic(110, 320, 260, 170, fx('#1f3b5c', '#e9a46a')),
        pic(400, 390, 300, 200, '#2f4a46', rot=2, extra=fox_small(1, '#2f4a46')),
        pic(720, 330, 220, 250, f'url({BLOB}) 20% 50%/320% auto'),
        pic(960, 290, 330, 230, f'url({BLOB}) 85% 65%/cover'),
        pic(110, 600, 240, 190, f'url({BLOB}) 10% 30%/cover', rot=-1),
        pic(380, 625, 260, 170, fx('#8f7fa0', '#1f3b5c'), extra=f'<div style="position:absolute;inset:0;background:url({BLOB}) 40% 90%/300% auto;opacity:.8"></div>'),
        pic(670, 610, 300, 190, f'url({BLOB}) 60% 20%/cover', rot=1),
        pic(1010, 665, 240, 150, f'url({BLOB}) 90% 90%/cover'),
        f'<div style="position:absolute;left:1010px;top:545px;width:230px;padding:10px 12px;background:#f3e3a8;color:#2a2310;font-size:13px;line-height:1.4;box-shadow:0 6px 18px rgba(0,0,0,.45);transform:rotate(1deg)">Fox pose: weight on back leg, tail low, ears forward. Keep the warm rim light from the sun.</div>',
        f'<div style="position:absolute;left:110px;top:510px;color:{C["t2"]};font-size:15px;font-weight:500">Hero fox: shape language</div>',
        f'<div style="position:absolute;left:720px;top:60px;color:{C["t2"]};font-size:11px">fox_idle_sketch.png · 300 × 200</div>',
    ]
    # floating selection bar above the picture
    selbar = (f'<div class="row" style="position:absolute;left:700px;top:34px;height:34px;padding:0 4px;border-radius:17px;background:rgba(26,22,20,.95);box-shadow:0 8px 24px rgba(0,0,0,.5),0 0 0 1px {C["line"]};gap:2px;z-index:4">'
              + ibtn('flipx', 'Flip  H', C['g6'], s=28, isz=15) + ibtn('rot', 'Turn  R', C['g6'], s=28, isz=15) + ibtn('grey', 'Greyscale  G', C['g6'], s=28, isz=15) + ibtn('lock', 'Lock position', C['t2'], s=28, isz=15)
              + '<span class="sep"></span>' + f'<div class="bar" style="flex:none;width:96px;height:22px;margin:0 4px"><b style="width:100%"></b><span class="mut">Opacity</span><span>100</span></div>'
              + ibtn('trash', 'Remove  Del', C['danger'], s=28, isz=15) + '</div>')
    picks = (f'<div class="row" style="position:absolute;left:12px;bottom:12px;height:34px;padding:0 6px 0 10px;border-radius:17px;background:rgba(26,22,20,.95);box-shadow:0 6px 20px rgba(0,0,0,.45),0 0 0 1px {C["line"]};gap:6px;z-index:4">'
             f'{ic("pick", C["g8"], 14)}<span class="mut">Picked</span>'
             + ''.join(f'<span class="sw" style="width:20px;height:20px;border-radius:10px;background:{c}"></span>' for c in ['#d9622b', '#f3c27a', '#2f4a46', '#e9a46a', '#8f7fa0', '#1f3b5c'])
             + f'<span class="sep"></span><button class="row" style="height:24px;padding:0 10px;border-radius:12px;background:{C["ctl"]};gap:6px">{ic("swatch", C["g2"], 13)}Add 6 to project palette</button></div>')
    cm = menu_list([('text', 'Edit note', 'Enter'), ('flipx', 'Flip', 'H', 'g6'), ('rot', 'Turn 90°', 'R', 'g6'), ('grey', 'Greyscale', 'G', 'g6'), ('lock', 'Lock', None), ('copy', 'Opacity', '>'), '-',
                    ('plus', 'Bring to front', 'Ctrl ]'), ('minusb', 'Send to back', 'Ctrl ['), ('swatch', 'Copy colours as palette', None, 'g2'), ('ref', 'Use as Paint reference', None, 'g6'), '-', ('trash', 'Remove', 'Del', 'danger')], 240)
    canvas = (f'<div style="flex:1;min-width:0;position:relative;background:{C["bg"]};overflow:hidden;background-image:radial-gradient(rgba(255,255,255,.045) 1px,transparent 1px);background-size:24px 24px">'
              f'<div style="position:absolute;left:30px;top:50px;width:1330px;height:830px">{"".join(items)}{selbar}</div>'
              f'<div style="position:absolute;left:960px;top:200px;z-index:6">{cm}</div>'
              f'<div class="row" style="position:absolute;right:12px;bottom:12px;height:30px;padding:0 4px;gap:2px;border-radius:15px;background:rgba(26,22,20,.92);box-shadow:0 0 0 1px {C["line"]}">{ibtn("zoom", "Zoom out", C["t2"], s=24, isz=14)}<span class="pill" style="height:22px;background:none;color:{C["t1"]}">72 %</span>{ibtn("fit", "Fit all  F", C["t2"], s=24, isz=14)}</div></div>')
    # right dock: Items / Palette
    its = [('fox_idle_sketch.png', 'g6', True, '300 × 200'), ('forest_dusk.jpg', 'g6', False, '330 × 220'), ('fern_study.png', 'g6', False, '240 × 300'), ('fox_run_ref.jpg', 'g6', False, '250 × 190'),
           ('sunset_gradient.png', 'g6', False, '260 × 170'), ('fox_side.png', 'g6', False, '300 × 200'), ('Note: fox pose', 'g2', False, 'note'), ('Hero fox: shape language', 'g2', False, 'label'), ('fern_detail.png', 'g6', False, '240 × 190'), ('moss_ref.png', 'g6', False, '260 × 170'), ('rocks.jpg', 'g6', False, '300 × 190'), ('creek.jpg', 'g6', False, '240 × 150')]
    ib = ''.join(srow(ic('ref' if t[3] != 'note' else 'note', C[t[1]], 14) + f'<span style="flex:1;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;{"color:%s" % C["t1"] if t[2] else "color:%s" % C["t2"]}">{t[0]}</span><span class="sm mut">{t[3]}</span>', sel=t[2], h=30) for t in its)
    items_p = (f'<div class="row" style="padding:6px 8px;gap:6px">{search("Search pictures and notes")}</div><div style="border-top:1px solid {C["line"]}">{ib}</div>')
    pal = ''.join(f'<div style="display:flex;flex-direction:column;gap:3px"><span class="sw" style="width:auto;height:34px;border-radius:4px;background:{c}"></span><span class="sm mut" style="text-align:center">{c[1:].upper()}</span></div>' for c in ['#d9622b', '#f3c27a', '#2f4a46', '#e9a46a', '#8f7fa0', '#1f3b5c', '#4f6d78', '#24392f'])
    pal_p = (f'<div class="row sm mut" style="padding:8px 8px 6px;justify-content:space-between"><span>Picked colours · hold I on the board</span><span>8</span></div><div style="display:grid;grid-template-columns:repeat(4,1fr);gap:8px;padding:0 8px 8px">{pal}</div>'
             f'<div class="row" style="padding:0 8px 8px;gap:6px">{btn("Add to project palette", "swatch", C["g2"])}</div>')
    right = col(264, panel([('ref', 'Items', 'g6'), ('swatch', 'Palette', 't3')], items_p, flex='1 1 0', footer=ibtn('plus', 'Add pictures  Ctrl O', C['ok'], s=26, isz=15) + ibtn('note', 'New note  N', C['g2'], s=26, isz=15) + '<span style="flex:1"></span>' + ibtn('trash', 'Remove', C['danger'], s=26, isz=15))
                + split() + panel([('swatch', 'Palette', 'g2'), ('game', 'Used in', 't3')], pal_p, h=250), 'l')
    mb = mbar('forest_fox.kref', False, 'ref', mid=btn('Keep on top', 'keep', C['t2']).replace('background:%s' % C['ctl'], 'background:transparent') + ibtn('fit', 'Fit all  F', C['t2']) + ibtn('arrange', 'Arrange', C['t2'])
              + ibtn('copy', 'Paste  Ctrl V', C['t2']) + ibtn('more', 'More: paste, new note, arrange, import board', C['t3'], s=26), main=('plus', 'Add pictures'), saved='Saved')
    st = stat(['12 items', '1 selected · 300 × 200 px', 'Right-click: flip H · turn R · grey G · lock · front ] · back [', 'I picks a colour · Tab hides panels'], 'Forest jam / art / reference')
    main = f'<div style="flex:1;min-height:0;display:flex">{canvas}{right}</div>'
    return 'Ref redesigned', W, H, root('Ref', mb, main, st)

# ====================================================================== FONTS
def board_fonts():
    sets = [('Basic', 'font', 'g2', [('Lowercase', '26 / 26'), ('Uppercase', '26 / 26'), ('Digits', '10 / 10'), ('Punctuation', '18 / 32')]),
            ('Extra', 'accent', 'g4', [('Latin accents', '12 / 48'), ('Currency', '0 / 6'), ('Game symbols', '4 / 8')]),
            ('Ligatures', 'lig', 'g5', [('fi, fl, ff', '1 / 3')])]
    sl = ''
    for g, gi, gc, rows in sets:
        sl += f'<div class="row sm" style="height:26px;padding:0 8px;gap:6px;color:{C["t3"]}">{ic("chev", C["t3"], 11)}{ic(gi, C[gc], 13)}<span style="flex:1;letter-spacing:.04em">{g}</span></div>'
        for r, n in rows:
            sel = r == 'Uppercase'
            sl += srow(f'<span style="width:13px;flex:none"></span><span style="flex:1;{"color:%s" % C["t1"] if sel else ""}">{r}</span><span class="sm mut">{n}</span>', sel=sel, h=28)
    left = col(240, panel([('font', 'Sets', 'g2'), ('accent', 'Accents', 't3')], sl, flex='1 1 0',
                          footer=ibtn('plus', 'Add characters', C['ok'], s=26, isz=15) + ibtn('accent', 'Build accents from letters', C['g4'], s=26, isz=15) + '<span style="flex:1"></span>' + ibtn('trash', 'Clear character', C['danger'], s=26, isz=15)))
    drawn = lambda ch: ch not in 'QXZJ'
    chars = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ' + 'abcdefghijklmnopqrstuvwxyz' + '01'
    tiles = ''
    for ch in chars[:54]:
        d = drawn(ch); sel = ch == 'F'
        st = (f'background:{C["field"]};' + (f'box-shadow:0 0 0 1px {C["t2"]};' if sel else '')) if d else f'background:transparent;box-shadow:inset 0 0 0 1px {C["line"]};'
        fc = C['t1'] if d else C['line']
        tiles += (f'<div style="height:112px;border-radius:6px;{st}position:relative;display:flex;align-items:center;justify-content:center">'
                  f'<span style="font:600 58px/1 \'Chakra Petch\',sans-serif;color:{fc}">{ch}</span>'
                  + (f'<span style="position:absolute;left:0;right:0;top:78px;height:1px;background:rgba(95,180,239,.28)"></span><span style="position:absolute;right:8px;bottom:6px;font-size:11px;color:{C["t3"]}">U+{ord(ch):04X}</span>' if d else
                     f'<span style="position:absolute;left:0;right:0;bottom:8px;text-align:center;font-size:11px;color:{C["t3"]}">{ic("plus", C["t3"], 11)} Draw {ch}</span>'
                  ) + '</div>')
    grid = (f'<div style="flex:1;overflow:hidden;padding:12px;display:grid;grid-template-columns:repeat(9,1fr);grid-auto-rows:112px;;gap:8px;align-content:start">{tiles}</div>')
    gh = (f'<div class="row" style="height:36px;padding:0 12px;gap:10px;background:{C["dock"]};border-bottom:1px solid {C["gap"]}">{ic("font", C["g2"], 15)}<b style="font-weight:600">Basic set</b><span class="mut">82 characters, 74 drawn</span><span style="flex:1"></span>'
          f'{seg([("grid", "Large"), ("ruler", "Small")], 0)}{search("Find character", 180)}</div>')
    # type test
    tt = (f'<div style="height:150px;flex:none;background:{C["dock"]};display:flex;flex-direction:column"><div class="row" style="height:28px;padding:0 8px;background:{C["head"]};border-bottom:1px solid {C["line"]};gap:8px">{ic("text", C["g2"], 13)}<b style="font-weight:600">Type test</b>'
          f'<span class="pill" style="height:22px">48 px</span>{chk("Use fallback for undrawn", True)}<span style="flex:1"></span>{ibtn("more", "Type test menu", C["t3"], s=24, isz=14)}</div>'
          f'<div style="padding:10px 16px;font:600 54px/1.1 \'Chakra Petch\',sans-serif;color:{C["t1"]};white-space:nowrap;overflow:hidden">FOX JUMPS OVER THE FERN</div>'
          f'<div style="padding:0 16px;font:600 22px/1.2 \'Chakra Petch\',sans-serif;color:{C["t2"]}">Level 3: Mossy ruins. Press START to continue.</div></div>')
    centre = f'<div style="flex:1;min-width:0;display:flex;flex-direction:column;background:{C["bg"]}">{gh}{grid}{split()}{tt}</div>'
    # right glyph panel
    big = (f'<div style="margin:8px;height:190px;border-radius:6px;background:{C["field"]};position:relative;display:flex;align-items:center;justify-content:center;overflow:hidden">'
           + ''.join(f'<span style="position:absolute;left:0;right:0;top:{y}px;height:1px;background:{c}"></span><span class="sm" style="position:absolute;right:6px;top:{y - 14}px;color:{c};font-size:10px">{n}</span>' for y, c, n in [(44, 'rgba(95,180,239,.5)', 'cap'), (66, 'rgba(95,180,239,.3)', 'x'), (140, 'rgba(241,77,76,.5)', 'base'), (162, 'rgba(95,180,239,.25)', 'desc')])
           + f'<span style="font:600 150px/1 \'Chakra Petch\',sans-serif;color:{C["t1"]};margin-top:-8px">F</span><span style="position:absolute;left:46px;top:0;bottom:0;width:1px;background:{C["g4"]};opacity:.6"></span><span style="position:absolute;right:46px;top:0;bottom:0;width:1px;background:{C["g4"]};opacity:.6"></span></div>')
    kv = lambda k, v, u='': f'<div class="row" style="height:26px;padding:0 8px"><span class="lbl" style="width:90px;flex:none">{k}</span><span class="pill" style="flex:1;height:22px;justify-content:space-between"><span>{v}</span><span class="sm mut">{u}</span></span></div>'
    gp = (srow(ic('font', C['g2'], 14) + '<b style="font-weight:600;flex:1">F</b><span class="sm mut">U+0046 · drawn</span>', h=30) + big
          + kv('Left room', '42', 'units') + kv('Right room', '38', 'units') + kv('Width', '520', 'units')
          + f'<div class="row" style="padding:6px 8px 0;gap:6px">{btn("Edit glyph", "brush", C["g2"], strong=True)}{btn("Copy", "copy")}{btn("Paste", "swatch")}</div>'
          + srow(ic('lig', C['g5'], 13) + '<span class="sm mut" style="flex:1">Ligatures</span>' + ''.join(f'<span class="pill" style="height:22px;margin-left:4px">{x}</span>' for x in ('fi', 'fl', 'ff')), h=30)
          + f'<div class="row sm mut" style="padding:12px 8px 4px;justify-content:space-between"><span>At game sizes</span><span>16 · 24 · 32 px</span></div>'
          + f'<div class="row" style="margin:0 8px;height:64px;border-radius:4px;background:{C["field"]};padding:0 12px;gap:14px;align-items:flex-end;padding-bottom:10px">' + ''.join(f'<span style="font:600 {z}px/1 \'Chakra Petch\',sans-serif">F</span>' for z in (16, 24, 32)) + '</div>'
          + srow(ic('game', C['g7'], 13) + '<span class="mut">Used in</span><a href="#" style="color:%s;text-decoration:underline;text-underline-offset:2px">hud.tscn</a><span style="flex:1"></span><span class="mut">Label Score</span>' % C['g6'], h=34))
    info = (f'<div class="row sm mut" style="padding:8px 8px 4px;justify-content:space-between"><span>Metrics</span><span>units per em 1000</span></div>'
            + kv('Ascender', '800', 'u') + kv('Cap height', '700', 'u') + kv('x height', '500', 'u') + kv('Descender', '−200', 'u') + kv('Space width', '320', 'u') + kv('Line gap', '120', 'u') + kv('Family', 'Fox Pixel') + kv('Style', 'Regular') + kv('Author', 'Forest jam team') + kv('Licence', 'OFL 1.1')
            + f'<div class="row sm mut" style="padding:8px 8px 4px">Spacing and guide heights</div>' + kv('Letter spacing', '0', 'u') + kv('Kerning pairs', '14') + kv('Baseline', '0', 'u') + kv('Overshoot', '12', 'u'))
    right = col(300, panel([('font', 'Glyph', 'g2'), ('ruler', 'Spacing', 't3')], gp, flex='1 1 0', footer=ibtn('copy', 'Copy to uppercase set', C['t2'], s=26, isz=15) + '<span style="flex:1"></span>' + ibtn('trash', 'Clear character', C['danger'], s=26, isz=15))
                + split() + panel([('ruler', 'Font info', 'g4')], info, h=470), 'l')
    views = (f'<div class="row" style="gap:2px;padding:2px;border-radius:5px;background:{C["field"]};margin-right:8px">'
             + ''.join(f'<span class="row" style="height:22px;padding:0 10px;border-radius:4px;gap:5px;{"background:%s;color:%s" % (C["hov"], C["t1"]) if i == 0 else "color:%s" % C["t2"]}">{ic(g, C["t1"] if i == 0 else C["t3"], 13)}{t}</span>' for i, (g, t) in enumerate([('grid', 'Characters'), ('brush', 'Draw'), ('print', 'Print and scan')])) + '</div>')
    prog = f'<span class="row" style="gap:8px;margin:0 6px 0 0"><span style="width:90px;height:4px;border-radius:2px;background:{C["ctl"]};position:relative;overflow:hidden"><span style="position:absolute;left:0;top:0;bottom:0;width:78%;background:{C["g4"]}"></span></span><span class="sm mut">74 / 95 drawn</span></span>'
    mb = mbar('fox_pixel.kfont', True, 'font', mid=prog + ibtn('undo', 'Undo  Ctrl Z', C['t2']) + ibtn('redo', 'Redo  Ctrl Y', C['t3']) + ibtn('ruler', 'Font info', C['t2']) + ibtn('more', 'More: save template pages, import filled pages, clear character, pen pressure', C['t3'], s=26),
              main=('export', 'Export font'), switch=views)
    st = stat(['Fox Pixel Regular', '95 characters', 'Fallback: for undrawn only', 'Exports .ttf'], 'Forest jam / ui / fonts')
    main = f'<div style="flex:1;min-height:0;display:flex">{left}{centre}{right}</div>'
    return 'Fonts redesigned', W, H, root('Fonts', mb, main, st)

# ====================================================================== BRUSHES
def board_brushes():
    # library
    mine_set = [('Soft pencil', 'pencil'), ('Hard pencil', 'ink2'), ('Ink pen', 'ink'), ('Marker', 'marker'), ('Chalk', 'chalk'), ('Oil flat', 'oil'), ('Watercolour', 'water'), ('Pixel 1 px', 'pixel')]
    lib = (f'<div class="row sm" style="height:26px;padding:0 8px;gap:6px;color:{C["t3"]}">{ic("chev", C["t3"], 11)}<span style="flex:1;letter-spacing:.04em">This set · Forest inks</span><span>8</span></div>'
           + ''.join(srow(f'<span style="flex:1;{"color:%s" % C["t1"] if i == 0 else ""}">{n}</span>{stroke_svg(k, 84, 20)}', sel=i == 0, h=30) for i, (n, k) in enumerate(mine_set))
           + f'<div class="row sm" style="height:26px;padding:0 8px;gap:6px;margin-top:6px;color:{C["t3"]};border-top:1px solid {C["line"]}">{ic("chev", C["t3"], 11)}<span style="flex:1;letter-spacing:.04em">My brushes · all projects</span><span>14</span></div>'
           + ''.join(srow(f'<span style="flex:1;color:{C["t2"]}">{n}</span>{stroke_svg(k, 84, 20)}', h=30) for n, k in [('Fur tuft', 'chalk'), ('Leaf stamp', 'pixel'), ('Dry brush', 'oil'), ('Wash', 'water')]))
    left = col(264, panel([('lib', 'Brush set', 'g2')], lib, flex='1 1 0', footer=ibtn('plus', 'New brush', C['ok'], s=26, isz=15) + ibtn('folder', 'Add .kbrush file', C['g2'], s=26, isz=15) + ibtn('copy', 'Duplicate', C['t2'], s=26, isz=15) + '<span style="flex:1"></span>' + ibtn('trash', 'Delete brush', C['danger'], s=26, isz=15)))
    cats = [('Brush', 'brush', False), ('Tip shape', 'tip', True), ('Size and opacity', 'sliders', True), ('Angle and roundness', 'rot', False), ('Scatter and count', 'scatter', False), ('Taper', 'taper', False),
            ('Grain and texture', 'grain', True), ('Dual brush', 'dual', False), ('Colour dynamics', 'colour', False), ('Spray', 'spray', False), ('Wet paint and mixing', 'drop', True), ('Edges and effects', 'blur', False),
            ('Rendering', 'eye', False), ('Stabilisation', 'stab', False), ('Pen and tilt', 'pressure', False), ('Limits', 'lock', False), ('Materials', 'swatch', False)]
    cl = (f'<div class="row" style="padding:6px 8px">{search("Search settings")}</div><div style="border-top:1px solid {C["line"]}"></div>'
          + ''.join(srow(ic(g, C['g2'], 14) + f'<span style="flex:1;{"color:%s" % C["t1"] if n == "Size and opacity" else ""}">{n}</span>' + (f'<span style="width:6px;height:6px;border-radius:3px;background:{C["ember"]}"></span>' if ch else ''), sel=n == 'Size and opacity', h=30) for n, g, ch in cats))
    mid1 = col(236, panel([('sliders', 'Categories', 'g2')], cl, flex='1 1 0', footer=f'<span class="sm mut" style="padding-left:4px">4 sections changed</span><span style="flex:1"></span>' + btn('Reset all', 'rot', C['t2'], h=22)))
    # props
    def prow(label, pct, val, apps, changed=False):
        b = ''.join(f'<span class="sm" style="height:16px;padding:0 5px;border-radius:3px;background:{C["field"]};color:{C["t3"]};display:inline-flex;align-items:center;font-size:10px">{a}</span>' for a in apps)
        return (f'<div class="row" style="height:30px;padding:0 10px;gap:10px;flex:none"><span style="width:6px;height:6px;border-radius:3px;background:{C["ember"] if changed else "transparent"}"></span>'
                f'<span class="lbl" style="width:140px;flex:none;{"color:%s" % C["t1"] if changed else ""}">{label}</span><span style="width:124px;flex:none;display:flex;gap:3px">{b}</span>'
                f'<div class="bar" style="height:22px"><b style="width:{pct}%"></b><span></span><span>{val}</span></div></div>')
    K, S, A, B = 'Kiln', '.sut', '.abr', '.brush'
    pr = (f'<div class="row" style="padding:6px 10px;gap:6px">{pillb("All apps", True)}{pillb("Kiln")}{pillb(".sut")}{pillb(".abr")}{pillb(".brush")}<span style="flex:1"></span>{chk("Changed only", False)}</div>'
          f'<div style="border-top:1px solid {C["line"]};padding-top:4px"></div>'
          + prow('Size', 34, '24 px', [K, S, A, B], True) + prow('Minimum size', 8, '8 %', [K, S, A, B]) + prow('Maximum size', 100, '2000 px', [K, A]) + prow('Size from pressure', 70, '70 %', [K, S, A, B], True)
          + prow('Size from speed', 0, '0 %', [S, A]) + prow('Opacity', 100, '100 %', [K, S, A, B]) + prow('Opacity from pressure', 45, '45 %', [K, S, A, B], True) + prow('Flow', 80, '80 %', [K, A], True) + prow('Opacity jitter', 0, '0 %', [S, A])
          + f'<div style="height:1px;background:{C["line"]};margin:8px 10px"></div><div class="row sm mut" style="padding:0 10px 4px;gap:6px">{ic("info" if False else "dot", C["info"], 8, 6)}Pressure curve</div>'
          f'<div style="margin:0 10px;height:520px;border-radius:4px;background:{C["field"]};position:relative"><svg width="100%" height="520" viewBox="0 0 400 150" preserveAspectRatio="none"><path d="M0 149H400M0 75H400M133 0V150M266 0V150" stroke="{C["line"]}" stroke-width="1"/><path d="M0 140C120 130 200 70 400 14" stroke="{C["g2"]}" stroke-width="2" fill="none"/><circle cx="200" cy="75" r="5" fill="{C["bg"]}" stroke="{C["t1"]}" stroke-width="1.5"/></svg>'
          f'<span class="sm mut" style="position:absolute;left:8px;bottom:6px">light</span><span class="sm mut" style="position:absolute;right:8px;bottom:6px">hard press</span></div>')
    mid2 = col(520, panel([('sliders', 'Size and opacity', 'g2')], pr, flex='1 1 0', footer=f'<span class="sm mut" style="padding-left:4px">Badges show which apps read the setting</span><span style="flex:1"></span>' + btn('Reset section', 'rot', C['t2'], h=22)))
    # pad
    def preview(name, badge, on, kind, w=520):
        return (f'<div style="border-radius:6px;background:{C["dock"]};overflow:hidden;flex:1;min-width:0;display:flex;flex-direction:column"><div class="row" style="height:28px;padding:0 8px;background:{C["head"]};border-bottom:1px solid {C["line"]}">'
                f'{ic("brush", C["g2"] if on else C["t3"], 13)}<b style="font-weight:600;flex:1">{name}</b><span class="sm mut">{badge}</span>{ibtn("eye", "Show or hide preview", C["t2"], s=22, isz=13)}</div>'
                f'<div style="flex:1;background:#0a0807 url({BLOB}) center/cover;position:relative;min-height:0">'
                f'<div style="position:absolute;inset:0;display:flex;align-items:center;justify-content:center;background:rgba(10,8,7,.35)">{stroke_svg(kind, 420, 90, "#f3ebe4")}</div></div></div>')
    pad = (f'<div class="row" style="height:36px;padding:0 10px;gap:10px;background:{C["dock"]};border-bottom:1px solid {C["gap"]}">'
           f'<span class="row" style="height:26px;padding:0 10px 0 8px;border-radius:4px;background:{C["field"]};gap:6px">{ic("pencil", C["g2"], 15)}<b style="font-weight:600">Drawing pad</b></span>'
           + ibtn('play', 'Replay stroke', C['g2'], s=26) + ibtn('rot', 'Redraw', C['t2'], s=26) + '<span class="sep"></span>'
           + '<span class="lbl">Ink</span><span class="sw" style="width:22px;height:22px;background:#f3ebe4"></span><span class="lbl">Paper</span><span class="sw" style="width:22px;height:22px;background:#0a0807"></span>'
           + seg([(None, 'Dark'), (None, 'Paper'), (None, 'Canvas')], 2) + '<span style="flex:1"></span>' + f'<span class="sm mut">Kiln Paint draws it like</span><span class="pill" style="height:24px">Soft pencil{ic("chev", C["t3"], 12)}</span></div>')
    prev = (f'<div style="flex:1;min-height:0;padding:8px;display:flex;flex-direction:column;gap:8px;background:{C["bg"]}">'
            f'<div style="display:flex;gap:8px;flex:1;min-height:0">{preview("Kiln Paint", "this app", True, "pencil")}{preview(".sut", "export preview", False, "pencil")}</div>'
            f'<div style="display:flex;gap:8px;flex:1;min-height:0">{preview(".abr", "export preview", False, "soft")}{preview(".brush", "export preview", False, "ink")}</div>'
            f'<div class="row" style="height:56px;flex:none;border-radius:6px;background:{C["dock"]};padding:0 12px;gap:12px">{ic("game", C["g7"], 14)}<span class="mut">Used in</span><a href="#" style="color:{C["g6"]};text-decoration:underline;text-underline-offset:2px">dusk_forest_bg.kpaint</a><span class="mut">· sketch layer</span><span style="flex:1"></span>{btn("Open in Paint", "brush", C["g2"])}</div></div>')
    centre = f'<div style="flex:1;min-width:0;display:flex;flex-direction:column;border-left:1px solid {C["gap"]}">{pad}{prev}</div>'
    # export popover
    exp = (f'<div style="position:absolute;right:8px;top:68px;z-index:6;width:300px;border-radius:8px;background:#2a2320;box-shadow:0 14px 36px rgba(0,0,0,.6),0 0 0 1px #3a2f29;padding:6px">'
           f'<div class="sm mut" style="padding:6px 8px 2px;letter-spacing:.04em">This brush</div>'
           + ''.join(f'<div class="row" style="height:28px;padding:0 8px;border-radius:4px;gap:8px">{ic(g, C["g2"], 14)}<span style="flex:1">{t}</span><span class="sm mut">{e}</span></div>' for g, t, e in [('brush', 'Brush file', '.kbrush'), ('export', 'App A brush', '.sut'), ('export', 'App B brush', '.abr'), ('export', 'App C brush', '.brush')])
           + f'<div style="height:1px;background:{C["line"]};margin:4px 6px"></div><div class="sm mut" style="padding:4px 8px 2px;letter-spacing:.04em">Whole set · 8 brushes</div>'
           + ''.join(f'<div class="row" style="height:28px;padding:0 8px;border-radius:4px;gap:8px;{"background:%s" % C["hov"] if i == 0 else ""}">{ic(g, C["g2"], 14)}<span style="flex:1">{t}</span><span class="sm mut">{e}</span></div>' for i, (g, t, e) in enumerate([('lib', 'Kiln set', '.kbrushes'), ('folder', 'Zip of .sut files', '.zip'), ('lib', 'Set for one app', '.abr, .brushset')]))
           + '</div>')
    mb = mbar('Soft pencil', True, 'brush', mid=f'<span class="sm mut" style="margin-right:8px">by Forest jam team</span>' + btn('Save to My brushes', 'plus', C['ok']).replace('background:%s' % C['ctl'], 'background:transparent') + ibtn('more', 'More: duplicate, delete, add .kbrush', C['t3'], s=26),
              main=('export', 'Export'), saved='Saved', extra_docs=f'<div class="row" style="height:34px;padding:0 10px;color:{C["t3"]};gap:8px">{ic("lib", C["t3"], 13)}<span>Forest inks</span></div>')
    main = f'<div style="flex:1;min-height:0;display:flex">{left}{mid1}{mid2}{centre}</div>'
    st = stat(['8 brushes in set', 'Soft pencil: 4 sections changed', 'Kiln Paint, .sut, .abr, .brush previews'], 'My brushes · Kiln-wide')
    return 'Brushes redesigned', W, H, root('Brushes', mb, main, st, exp)

BOARDS_M = [('M-Rig.dc.html', board_rig), ('M-Ref.dc.html', board_ref), ('M-Fonts.dc.html', board_fonts), ('M-Brushes.dc.html', board_brushes)]
