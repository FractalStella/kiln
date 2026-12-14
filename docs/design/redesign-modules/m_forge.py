from ui import *

P.update({
 'play': 'M7 4l13 8-13 8z', 'stop': 'M6 6h12v12H6z', 'pause': 'M8 5v14M16 5v14', 'step': 'M5 5l9 7-9 7zM19 5v14',
 'code': 'M9 7l-5 5 5 5M15 7l5 5-5 5', 'script': 'M6 3h9l4 4v14H6zM14 3v5h5M10 13l-2 2 2 2M14 13l2 2-2 2',
 'sprite': 'M4 4h16v16H4zM8.5 9h.01M4 16l5-5 4 4 3-3 4 4', 'body': 'M12 3a3 3 0 110 6 3 3 0 010-6zM6 21v-6a6 6 0 0112 0v6',
 'collider': 'M12 3l8 4.5v9L12 21l-8-4.5v-9z', 'camera': 'M3 7h13v10H3zM16 11l5-3v8l-5-3',
 'light': 'M12 3a6 6 0 013 11v3H9v-3a6 6 0 013-11zM9 20h6', 'audio': 'M4 9v6h4l5 4V5L8 9zM16 9a4 4 0 010 6M18.5 6.5a8 8 0 010 11',
 'scene': 'M3 4h18v6H3zM5 10v10h14V10M9 14h6', 'anim': 'M3 12h4l3-7 4 14 3-7h4',
 'bug': 'M9 8a3 3 0 016 0v1H9zM8 9h8v7a4 4 0 01-8 0zM4 11h4M16 11h4M4 18l4-2M20 18l-4-2M12 9v11',
 'warn': 'M12 4l9 16H3zM12 10v4M12 17h.01', 'link': 'M10 14a4 4 0 005.7 0l3-3a4 4 0 00-5.7-5.7l-1 1M14 10a4 4 0 00-5.7 0l-3 3a4 4 0 005.7 5.7l1-1',
 'ruler': 'M3 17L17 3l4 4L7 21zM7 13l2 2M10 10l2 2M13 7l2 2', 'snap': 'M6 4v8a6 6 0 0012 0V4h-4v8a2 2 0 01-4 0V4z',
 'cube': 'M12 3l8 4.5v9L12 21l-8-4.5v-9zM12 12l8-4.5M12 12v9M12 12L4 7.5', 'save': 'M5 4h12l3 3v13H5zM8 4v5h8V4M8 20v-6h8v6',
 'file': 'M6 3h9l4 4v14H6zM14 3v5h5', 'cursor': 'M5 3l14 7-6 2-2 6z', 'scale': 'M14 4h6v6M20 4l-7 7M10 20H4v-6M4 20l7-7',
 'rectt': 'M4 4h16v16H4zM4 4h4v4H4zM16 4h4v4h-4zM4 16h4v4H4zM16 16h4v4h-4z', 'tile': 'M4 4h8v8H4zM12 12h8v8h-8zM12 4h8v8M4 12h8v8',
 'branch': 'M7 4v12M7 16a2 2 0 100 .01M17 8a2 2 0 100 .01M17 10c0 4-10 2-10 6', 'bookmark': 'M7 4h10v16l-5-4-5 4z', 'diamond': 'M12 3l8 9-8 9-8-9z',
 'check': 'M5 12l5 5 9-10', 'func': 'M9 4c-3 0-3 3-3 5s0 3-2 3c2 0 2 1 2 3s0 5 3 5M15 4c3 0 3 3 3 5s0 3 2 3c-2 0-2 1-2 3s0 5-3 5',
})

MONO = "'JetBrains Mono','DejaVu Sans Mono',ui-monospace,monospace"
XC, YC = C['g1'], C['g6']   # axis colours: Kiln's own pair, not red/green


def dotc(c, s=6):
    return f'<span style="width:{s}px;height:{s}px;border-radius:{s}px;background:{c};flex:none"></span>'


def panelx(tabs, on, body, footer=None, flex=None, h=None, w=None, extra=None, badge=None):
    badge = badge or {}
    t = ''
    for i, (n, l, c) in enumerate(tabs):
        b = f'<span style="min-width:14px;height:14px;padding:0 4px;border-radius:7px;background:{C["ctl"]};font-size:10px;display:inline-flex;align-items:center;justify-content:center;color:{C["t1"]}">{badge[l]}</span>' if l in badge else ''
        t += f'<button class="tab{" on" if i == on else ""}">{ic(n, C[c] if i == on else C["t3"], 13)}{l}{b}</button>'
    hd = (f'<div class="row" style="height:28px;padding:0 3px 0 0;background:{C["head"]};gap:0;border-bottom:1px solid {C["line"]};flex:none">{t}<span style="flex:1"></span>{extra or ""}'
          + ibtn('more', 'Panel menu', C['t3'], s=24, isz=14) + ibtn('chev', 'Fold', C['t3'], s=24, isz=14) + '</div>')
    ft = f'<div class="row" style="height:30px;padding:0 4px;border-top:1px solid {C["line"]};gap:2px;flex:none">{footer}</div>' if footer else ''
    st = f'background:{C["dock"]};display:flex;flex-direction:column;min-height:0;overflow:hidden;'
    if flex: st += f'flex:{flex};'
    if h: st += f'height:{h}px;flex:none;'
    if w: st += f'width:{w}px;flex:none;'
    return f'<section style="{st}">{hd}<div style="flex:1;min-height:0;overflow:hidden;display:flex;flex-direction:column;position:relative">{body}</div>{ft}</section>'


def vsplit():
    return f'<div style="width:3px;flex:none;background:{C["gap"]}"></div>'


# ---------- bars ----------
def module_bar(code=False):
    menus = ''.join(f'<button class="menu">{n}{ic("chev", C["t3"], 12)}</button>' for n in ['File', 'Edit', 'Part', 'View', 'Project'])
    def doc(name, on, dirty=False, col='g3', g='scene'):
        if on:
            return (f'<div class="row" style="height:35px;margin-bottom:-1px;padding:0 10px;background:{C["dock"]};border-radius:6px 6px 0 0;gap:8px">{ic(g, C[col], 13)}<span>{name}</span>'
                    + (dotc(C['t3']) if dirty else '') + ic('close', C['t3'], 12) + '</div>')
        return f'<div class="row" style="height:34px;padding:0 10px;color:{C["t3"]};gap:8px">{ic(g, C["t3"], 13)}<span>{name}</span></div>'
    docs = (f'<div class="row" style="height:34px;gap:2px;align-items:flex-end">{doc("forest_level.kscene", True, True)}{doc("fox.kscene", False)}{doc("boss_arena.kscene", False)}'
            f'<button class="ib" aria-label="New scene" title="New scene  Ctrl N" style="width:28px;height:28px;margin-bottom:3px">{ic("plus", C["t3"], 14)}</button></div>')
    dim = 'opacity:.4;'
    right = (f'{ibtn("undo", "Undo  Ctrl Z", C["t2"])}{ibtn("redo", "Redo  Ctrl Y", C["t3"])}'
             f'<span class="row sm mut" style="gap:5px;margin:0 6px 0 8px">{dotc(C["t3"])}Unsaved</span><span class="sep" style="margin:0 6px"></span>'
             f'<span style="{dim}">{ibtn("pause", "Pause  F7", C["t2"])}</span>{ibtn("step", "Step one frame  F8", C["t2"])}<span style="{dim}">{ibtn("stop", "Stop  Esc", C["danger"])}</span>'
             f'<button class="row" title="Play  F5" aria-label="Play" style="height:26px;padding:0 14px 0 11px;margin-left:4px;border-radius:4px;background:{C["fill"]};color:#fff;font-weight:600;gap:6px">{ic("play", "#fff", 13, 2)}Play</button>'
             f'<span style="margin-left:2px">{ibtn("more", "More: play scene F6, play from here, build", C["t2"])}</span>')
    return (f'<div class="row" style="height:34px;padding:0 8px 0 4px;background:{C["head"]};border-bottom:1px solid {C["line"]};gap:2px;align-items:flex-end">'
            f'{docs}<div class="row" style="height:34px;gap:2px"><span class="sep" style="margin:0 6px"></span>{menus}</div><span style="flex:1"></span><div class="row" style="height:34px;gap:2px">{right}</div></div>')


def ctx_row(glyph, name, gcol, parts):
    badge = f'<span class="row" style="height:26px;padding:0 10px 0 8px;border-radius:4px;background:{C["field"]};gap:6px;flex:none">{ic(glyph, C[gcol], 15)}<b style="font-weight:600">{name}</b></span>'
    return (f'<div class="row" style="height:36px;padding:0 8px;background:{C["dock"]};border-bottom:1px solid {C["gap"]};gap:12px;flex:none">{badge}<span class="sep"></span>{"".join(parts)}</div>')


def ctx_stage():
    parts = [seg([(None, 'Local'), (None, 'World')], 1),
             f'<span class="row" style="gap:6px;flex:none">{ibtn("snap", "Snap to grid  Y", C["g7"], True, s=24, isz=14)}<div class="bar" style="width:110px;flex:none"><b style="width:30%"></b><span class="lbl">Step</span><span>16 px</span></div></span>',
             chk('Snap to parts', True), '<span class="sep"></span>',
             seg([(None, 'Pivot'), (None, 'Centre')], 0), '<span class="sep"></span>',
             ibtn('grid', 'Grid  G', C['t2'], s=24, isz=14), ibtn('ruler', 'Rulers and guides', C['t2'], s=24, isz=14), ibtn('collider', 'Show collision shapes', C['g5'], True, s=24, isz=14), ibtn('camera', 'Show camera frames', C['g6'], True, s=24, isz=14),
             '<span style="flex:1"></span>',
             f'<span class="pill" style="height:24px">{ic("game", C["g6"], 13)}Game view{ic("chev", C["t3"], 12)}</span>',
             seg([('rectt', '2D'), ('cube', '3D')], 0)]
    return ctx_row('move', 'Move', 'g7', parts)


def ctx_code():
    parts = [f'<span class="row" style="gap:6px;flex:none">{ic("func", C["g7"], 14)}<span class="lbl">Style</span></span>', seg([(None, 'Ember'), (None, 'GDScript')], 0),
             f'<span class="pill" style="height:24px">{ic("bookmark", C["g5"], 13)}Go to  F12</span>', f'<span class="pill" style="height:24px">{ic("search", C["t3"], 13)}Find  Ctrl F</span>',
             f'<span class="pill" style="height:24px">{ic("refresh" if "refresh" in P else "rotate", C["t3"], 13)}Rename  F2</span>', '<span class="sep"></span>',
             ibtn('bug', 'Breakpoint  F9', C['danger'], s=24, isz=14), ibtn('step', 'Step over  F10', C['t2'], s=24, isz=14), ibtn('play', 'Continue  F5', C['ok'], s=24, isz=13),
             '<span style="flex:1"></span>', f'<span class="row sm mut" style="gap:6px">{ic("link", C["g4"], 13)}Attached to Fox in forest_level.kscene</span>']
    return ctx_row('script', 'Script', 'g7', parts)


def tool_col():
    groups = [[('cursor', 'Select  Q', 'g7'), ('move', 'Move  W', 'g7'), ('rotate', 'Rotate  E', 'g7'), ('scale', 'Scale  R', 'g7'), ('rectt', 'Resize  T', 'g7')],
              [('tile', 'Paint tiles  B', 'g2'), ('eraser', 'Erase tiles  Shift B', 'g2')],
              [('hand', 'Pan  Space', 't2'), ('zoom', 'Zoom  Z', 't2'), ('ruler', 'Measure  M', 't2')]]
    out = []
    for gi, g in enumerate(groups):
        for n, l, col in g:
            on = n == 'move'
            out.append(f'<button class="ib" aria-label="{l}" title="{l}" style="position:relative;width:32px;height:32px;{"background:%s;" % C["esoft"] if on else ""}">'
                       + (f'<span style="position:absolute;left:-4px;top:6px;bottom:6px;width:2px;border-radius:2px;background:{C["ember"]}"></span>' if on else '')
                       + ic(n, C['ember'] if on else C[col], 18) + '</button>')
        if gi < len(groups) - 1:
            out.append(f'<span style="width:18px;height:1px;background:{C["line"]};margin:3px 0"></span>')
    return (f'<div style="width:40px;flex:none;background:{C["dock"]};border-right:1px solid {C["gap"]};display:flex;flex-direction:column;align-items:center;padding:6px 0;gap:2px">{"".join(out)}</div>')


def status_bar(code=False):
    if code:
        mid = '<span>Ln 21, Col 10</span><span class="sep"></span><span>fox.kn · Ember (indent style)</span><span class="sep"></span><span>1 error, 1 warning</span>'
    else:
        mid = '<span>forest_level.kscene · 41 parts · 1 selected</span><span class="sep"></span><span>x 412  y 640 px</span><span class="sep"></span><span>Tile layer: ground · 16 px</span>'
    return (f'<div class="row sm" style="height:24px;padding:0 8px;background:{C["head"]};border-top:1px solid {C["gap"]};color:{C["t3"]};gap:10px;flex:none">'
            f'{dotc(C["ok"])}<span>Engine ready</span><span class="sep"></span>{mid}<span style="flex:1"></span>'
            f'{ic("folder", C["g3"], 12)}<span>Forest jam / levels / forest_level.kscene</span></div>')


# ---------- scene tree ----------
def tree_row(d, g, col, name, sel=False, chev=None, note='', script=False, inst=False, eye=True, lock=False):
    bg = f'background:{C["sel"]};box-shadow:inset 2px 0 {C["t2"]};' if sel else ''
    ch = (ic('chev' if chev == 'open' else 'chevr', C['t3'], 12) if chev else '<span style="width:12px;flex:none"></span>')
    right = ''
    if note: right += f'<span class="sm mut">{note}</span>'
    if script: right += ic('code', C['g7'], 13)
    if lock: right += ic('lock', C['t3'], 12)
    right += ic('eye' if eye else 'eyeoff', C['t3'], 13)
    link = ic('link', C['g4'], 11) if inst else ''
    nm = C['t1'] if sel else C['t2']
    return (f'<div class="row" style="height:28px;padding:0 8px 0 {6 + d * 16}px;gap:5px;flex:none;{bg}">{ch}{ic(g, col, 15)}'
            f'<span style="flex:1;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;color:{nm}">{name}</span>{link}<span class="row" style="gap:7px;flex:none">{right}</span></div>')


def chips(items, on=0):
    out = ''
    for i, (t, c) in enumerate(items):
        st = f'background:{C["sel"]};color:{C["t1"]}' if i == on else ''
        d = dotc(C[c]) if c else ''
        out += f'<span class="pill" style="height:22px;padding:0 5px;gap:3px;font-size:11px;{st}">{d}{t}</span>'
    return f'<div class="row" style="padding:6px 8px;gap:3px;flex:none">{out}</div>'


def scene_tree():
    rows = [tree_row(0, 'scene', C['g3'], 'Level', chev='open', note='forest_level'),
            tree_row(1, 'sprite', C['g2'], 'Backdrop', chev='closed', note='3 layers'),
            tree_row(1, 'tile', C['g2'], 'Ground', note='forest_tiles', lock=True),
            tree_row(1, 'body', C['g5'], 'Fox', sel=True, chev='open', script=True, inst=True),
            tree_row(2, 'sprite', C['g2'], 'Sprite', note='run'),
            tree_row(2, 'collider', C['g5'], 'Hitbox'),
            tree_row(2, 'camera', C['g6'], 'Camera'),
            tree_row(2, 'flame', C['g2'], 'Dust puff'),
            tree_row(1, 'folder', C['g3'], 'Berries', chev='open', note='3'),
            tree_row(2, 'collider', C['g5'], 'Berry', script=True, inst=True),
            tree_row(2, 'collider', C['g5'], 'Berry 2', script=True, inst=True),
            tree_row(2, 'collider', C['g5'], 'Berry 3', script=True, inst=True, eye=False),
            tree_row(1, 'folder', C['g3'], 'Enemies', chev='open', note='2'),
            tree_row(2, 'body', C['g5'], 'Beetle', script=True, inst=True),
            tree_row(1, 'audio', C['g8'], 'Forest music'),
            tree_row(1, 'light', C['g3'], 'Sun light')]
    filt = (f'<div class="row" style="padding:6px 8px 0;gap:6px;flex:none"><div class="pill" style="flex:1;height:24px">{ic("search", C["t3"], 13)}<span class="mut">Filter parts</span></div>'
            f'{ibtn("link", "Show instances only", C["g4"], s=24, isz=14)}</div>')
    ch = chips([('Visual', 'g2'), ('Physics', 'g5'), ('View', 'g6'), ('Audio', 'g8'), ('Logic', 'g7')], on=-1)
    foot = (ibtn('plus', 'Add part  Ctrl A', C['ok'], s=26, isz=15) + ibtn('scene', 'Add scene as part', C['g4'], s=26, isz=15) + ibtn('code', 'Attach script', C['g7'], s=26, isz=15)
            + '<span style="flex:1"></span>' + ibtn('trash', 'Delete part  Del', C['danger'], s=26, isz=15))
    return filt + ch + f'<div style="flex:1;overflow:hidden;border-top:1px solid {C["line"]}">{"".join(rows)}</div>', foot


# ---------- files ----------
def frow(d, g, col, name, note='', sel=False, chev=None, used=''):
    bg = f'background:{C["sel"]};box-shadow:inset 2px 0 {C["t2"]};' if sel else ''
    ch = ic('chev' if chev == 'open' else 'chevr', C['t3'], 12) if chev else '<span style="width:12px;flex:none"></span>'
    u = f'<span class="sm mut">{used}</span>' if used else ''
    n = f'<span class="sm mut" style="width:90px;text-align:right">{note}</span>' if note else ''
    return (f'<div class="row" style="height:26px;padding:0 8px 0 {6 + d * 16}px;gap:6px;flex:none;{bg}">{ch}{ic(g, col, 14)}'
            f'<span style="flex:1;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;color:{C["t1"] if sel else C["t2"]}">{name}</span>{u}{n}</div>')


def files_body(outline=False):
    crumb = (f'<div class="row" style="height:32px;padding:0 8px;gap:6px;flex:none">{ic("folder", C["g3"], 14)}<span class="mut">Forest jam</span>{ic("chevr", C["t3"], 11)}<span>levels</span><span style="flex:1"></span>'
             f'<div class="pill" style="width:104px;height:22px">{ic("search", C["t3"], 12)}<span class="mut">Search</span></div></div>')
    rows = [frow(0, 'folder', C['g3'], 'levels', chev='open'),
            frow(1, 'scene', C['g3'], 'forest_level.kscene', sel=True, used='open'),
            frow(1, 'scene', C['g3'], 'cave_01.kscene'),
            frow(1, 'scene', C['g3'], 'boss_arena.kscene'),
            frow(0, 'folder', C['g4'], 'parts', chev='open'),
            frow(1, 'scene', C['g4'], 'fox.kscene', used='used 3x'),
            frow(1, 'scene', C['g4'], 'beetle.kscene', used='used 5x'),
            frow(0, 'folder', C['g7'], 'scripts', chev='closed', note='6 files'),
            frow(0, 'folder', C['g2'], 'art', chev='closed', note='Paint, 14'),
            frow(0, 'folder', C['g8'], 'audio', chev='closed', note='9 files')]
    foot = (ibtn('plus', 'New scene, script or folder', C['ok'], s=26, isz=15) + ibtn('folder', 'Reveal in file manager', C['g3'], s=26, isz=15) + ibtn('rotate', 'Import changed files', C['t2'], s=26, isz=15)
            + '<span style="flex:1"></span>' + ibtn('trash', 'Delete file', C['danger'], s=26, isz=15))
    return crumb + f'<div style="flex:1;overflow:hidden;border-top:1px solid {C["line"]}">{"".join(rows)}</div>', foot


def outline_body():
    def orow(g, col, name, sig, line, sel=False):
        bg = f'background:{C["sel"]};box-shadow:inset 2px 0 {C["t2"]};' if sel else ''
        return (f'<div class="row" style="height:26px;padding:0 8px 0 10px;gap:6px;flex:none;{bg}">{ic(g, col, 13)}<span style="color:{C["t1"] if sel else C["t2"]}">{name}</span>'
                f'<span class="sm mut" style="flex:1;overflow:hidden;white-space:nowrap">{sig}</span><span class="sm mut">{line}</span></div>')
    def ln(p): return next(i for i, l in enumerate(CODE, 1) if l.startswith(p))
    rows = [orow('flame', C['g4'], 'berry_picked', '(count)', ln('signal')), orow('sliders', C['g2'], 'speed', '220 px/s', ln('@export var speed')), orow('sliders', C['g2'], 'jump_height', '96 px', ln('@export var jump')), orow('sliders', C['g2'], 'coyote_time', '0.1 s', ln('@export var coyote')),
            orow('dot', C['t3'], 'berries', 'int', ln('var berries')), orow('func', C['g7'], '_ready', '()', ln('func _ready')), orow('func', C['g7'], '_physics_process', '(delta)', ln('func _physics'), True),
            orow('func', C['g7'], '_animate', '(dir)', ln('func _animate')), orow('func', C['g7'], 'pick_berry', '()', ln('func pick'))]
    top = f'<div class="row" style="padding:6px 8px;gap:6px;flex:none"><div class="pill" style="flex:1;height:24px">{ic("search", C["t3"], 13)}<span class="mut">Filter members</span></div></div>'
    return top + f'<div style="flex:1;overflow:hidden;border-top:1px solid {C["line"]}">{"".join(rows)}</div>', ibtn('plus', 'New function', C['ok'], s=26, isz=15) + f'<span class="sm mut" style="padding:0 6px">9 members</span>'


# ---------- inspector ----------
def card(g, col, title, body, note=''):
    return (f'<div style="border-top:1px solid {C["line"]}"><div class="row" style="height:30px;padding:0 8px;gap:6px">{ic("chev", C["t3"], 12)}{ic(g, col, 14)}<b style="font-weight:600;flex:1">{title}</b><span class="sm mut">{note}</span>{ibtn("rotate", "Reset all to defaults", C["t3"], s=22, isz=12)}</div>'
            f'<div style="padding:0 0 6px">{body}</div></div>')


def frow2(label, vals, wide=False):
    cells = ''.join(f'<span class="pill" style="flex:1;justify-content:space-between;height:22px"><span style="color:{ac}">{a}</span><span>{v}</span></span>' for a, v, ac in vals)
    return f'<div class="row" style="height:28px;padding:0 8px"><span class="lbl" style="width:84px;flex:none">{label}</span>{cells}</div>'


def frow1(label, val, unit=''):
    return (f'<div class="row" style="height:28px;padding:0 8px"><span class="lbl" style="width:84px;flex:none">{label}</span><span class="pill" style="flex:1;justify-content:space-between;height:22px">'
            f'<span>{val}</span><span class="sm mut">{unit}</span></span></div>')


def fbar(label, val, pct):
    return (f'<div class="row" style="height:28px;padding:0 8px"><span class="lbl" style="width:84px;flex:none">{label}</span><div class="bar"><b style="width:{pct}%"></b><span></span><span>{val}</span></div></div>')


def ftoggle(label, on):
    knob = f'<span style="width:26px;height:14px;border-radius:7px;background:{C["fill"] if on else C["ctl"]};position:relative;flex:none"><span style="position:absolute;top:2px;{"right" if on else "left"}:2px;width:10px;height:10px;border-radius:5px;background:{"#fff" if on else C["t3"]}"></span></span>'
    return f'<div class="row" style="height:28px;padding:0 8px"><span class="lbl" style="flex:1">{label}</span>{knob}</div>'


def flink(label, g, col, val, used):
    return (f'<div class="row" style="height:34px;padding:0 8px"><span class="lbl" style="width:84px;flex:none">{label}</span><span class="pill" style="flex:1;height:26px;justify-content:space-between">'
            f'<span class="row" style="gap:6px">{ic(g, C[col], 14)}<span>{val}</span></span><span class="sm mut">{used}</span></span></div>')


def layer_chips(label, items, on):
    ch = ''.join(f'<span class="pill" style="height:20px;padding:0 6px;font-size:11px;{"background:%s;color:%s" % (C["sel"], C["t1"]) if t in on else "color:%s" % C["t3"]}">{t}</span>' for t in items)
    return f'<div class="row" style="padding:2px 8px 4px;gap:4px;align-items:flex-start;flex-wrap:wrap"><span class="lbl" style="width:84px;flex:none;line-height:20px">{label}</span><div class="row" style="flex:1;gap:4px;flex-wrap:wrap">{ch}</div></div>'


def inspector_body():
    head = (f'<div class="row" style="padding:8px;gap:10px;flex:none">'
            f'<span style="width:34px;height:34px;border-radius:6px;background:{C["field"]};display:flex;align-items:center;justify-content:center">{ic("body", C["g5"], 20)}</span>'
            f'<div style="flex:1;min-width:0"><div class="row" style="gap:6px"><b style="font-weight:600;font-size:13px">Fox</b>{ic("link", C["g4"], 12)}<span class="sm" style="color:{C["g4"]}">fox.kscene</span></div>'
            f'<div class="sm mut">Character body · physics</div></div>{ibtn("link", "Open fox.kscene", C["g4"], s=24, isz=14)}</div>')
    filt = (f'<div class="row" style="padding:0 8px 8px;gap:6px;flex:none"><div class="pill" style="flex:1;height:24px">{ic("search", C["t3"], 13)}<span class="mut">Filter traits</span></div>'
            f'{seg([(None, "Basic"), (None, "All")], 0)}</div>')
    place = (frow2('Position', [('x', '412', XC), ('y', '640', YC)]) + frow1('Rotation', '0', 'deg') + frow2('Scale', [('x', '1', XC), ('y', '1', YC)]) + frow1('Layer order', '4', 'front'))
    look = (flink('Sprite sheet', 'sprite', 'g2', 'fox_run.kpaint', 'in Paint') + frow1('Animation', 'run', '8 fps') + ftoggle('Flip left-right', False)
            + f'<div class="row" style="height:28px;padding:0 8px"><span class="lbl" style="width:84px;flex:none">Tint</span><span class="pill" style="flex:1;height:22px;gap:8px">{dotc("#f3e1c8", 12)}<span>Project palette 4</span></span></div>'
            + fbar('Opacity', '100 %', 100))
    beh = (flink('Script', 'script', 'g7', 'fox.kn', 'line 18') + frow1('Speed', '220', 'px/s') + frow1('Jump height', '96', 'px') + frow1('Coyote time', '0.1', 's')
           + layer_chips('Is on', ['World', 'Player', 'Enemy', 'Pickup'], ['Player']) + layer_chips('Hits', ['World', 'Player', 'Enemy', 'Pickup'], ['World', 'Enemy', 'Pickup']))
    links = (f'<div class="row" style="height:28px;padding:0 8px;gap:6px">{ic("flame", C["g4"], 13)}<span class="lbl">berry_picked</span><span style="flex:1"></span>{ic("chevr", C["t3"], 11)}<span style="color:{C["g6"]}">Hud.on_berry</span></div>'
             f'<div class="row" style="height:28px;padding:0 8px;gap:6px">{ic("flame", C["g4"], 13)}<span class="lbl">landed</span><span style="flex:1"></span>{ic("chevr", C["t3"], 11)}<span style="color:{C["g6"]}">Dust puff.emit</span></div>'
             + layer_chips('Groups', ['player', 'saveable'], ['player']))
    foot_note = f'<div class="row sm mut" style="height:28px;padding:0 8px;gap:6px;border-top:1px solid {C["line"]}">{ic("link", C["g4"], 12)}Fox is used in 3 scenes. Edits to the instance override fox.kscene.</div>'
    return head + filt + f'<div style="flex:1;overflow:hidden">{card("move", C["g7"], "Place", place, "2D")}{card("sprite", C["g2"], "Look", look)}{card("code", C["g7"], "Behaviour", beh, "script")}{card("link", C["g4"], "Links", links, "2")}</div>' + foot_note


# ---------- output ----------
def log_row(t, tag, col, msg, loc=''):
    l = f'<span style="color:{C["g6"]};text-decoration:underline;text-underline-offset:2px">{loc}</span>' if loc else ''
    return (f'<div class="row" style="height:22px;padding:0 10px;gap:10px;flex:none"><span class="sm mut" style="width:56px">{t}</span>{ic(tag, col, 12) if tag else "<span style=width:12px></span>"}'
            f'<span style="color:{C["t2"] if col != C["danger"] else "#f6a6a4"};flex:1;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">{msg}</span>{l}</div>')


def output_body(problems=False):
    if problems:
        rows = [log_row('', 'close', C['danger'], 'Unknown name "velocty". Did you mean "velocity"?', 'fox.kn:21'),
                log_row('', 'warn', C['g2'], 'Number 980.0 is used twice. Use one gravity value.', 'fox.kn:26')]
    else:
        rows = [log_row('12:41:07', 'check', C['ok'], 'Engine ready. Forest jam (2D), 41 parts in the open scene.'),
                log_row('12:41:09', 'rotate', C['t3'], 'Imported 3 files: fox_run.kpaint, berry.kpaint, forest_tiles.kpaint'),
                log_row('12:41:22', 'play', C['ok'], 'Play. forest_level.kscene'),
                log_row('12:41:23', None, C['t3'], 'Fox: coyote_time is 0.1 s, jump_height is 96 px'),
                log_row('12:41:31', 'warn', C['g2'], 'Number 980.0 is used twice. Use one gravity value.', 'fox.kn:26'),
                log_row('12:41:40', 'close', C['danger'], 'Beetle: path "patrol" not found in beetle.kscene', 'beetle.kn:19'),
                log_row('12:41:41', 'stop', C['t3'], 'Stopped after 18.2 s')]
    foot = (f'<span class="pill" style="height:22px;background:{C["sel"]};color:{C["t1"]}">All</span><span class="pill" style="height:22px">{ic("warn", C["g2"], 12)}1</span><span class="pill" style="height:22px">{ic("close", C["danger"], 12)}1</span>'
            f'<span style="flex:1"></span>{ibtn("search", "Search output", C["t2"], s=26, isz=14)}{ibtn("trash", "Clear output", C["t2"], s=26, isz=14)}')
    return f'<div style="flex:1;overflow:hidden;padding-top:4px">{"".join(rows)}</div>', foot


# ---------- stage picture ----------
def stage_art():
    # Logical size 1224 x 700. Level art: the project background painting, tile ground, the fox, pickups, beetle.
    W, H = 1224, 700
    grid = (f'background-image:linear-gradient(rgba(255,255,255,.035) 1px,transparent 1px),linear-gradient(90deg,rgba(255,255,255,.035) 1px,transparent 1px);background-size:32px 32px;')
    ground = (f'<div style="position:absolute;left:0;top:560px;width:{W}px;height:140px;background:#2a1d17;{grid}border-top:14px solid #5b8a3c;box-sizing:border-box"></div>'
              f'<div style="position:absolute;left:700px;top:470px;width:288px;height:32px;background:#2a1d17;border-top:12px solid #5b8a3c;box-sizing:border-box;{grid}"></div>'
              f'<div style="position:absolute;left:200px;top:448px;width:192px;height:32px;background:#2a1d17;border-top:12px solid #5b8a3c;box-sizing:border-box;{grid}"></div>'
              f'<div style="position:absolute;left:1032px;top:528px;width:192px;height:32px;background:#2a1d17;border-top:12px solid #5b8a3c;box-sizing:border-box;{grid}"></div>')
    fox = ('<svg width="100" height="89" viewBox="0 0 72 64" style="position:absolute;left:486px;top:470px"><path d="M6 44c-6-4-4-16 4-18 2 4 6 6 10 6l6-14 8 8 10-2 8-8 4 14c6 2 8 8 6 14z" fill="#e0742b"/>'
           '<path d="M8 22l6-12 8 12zM46 14l6-10 4 14z" fill="#e0742b"/><path d="M26 48c6-8 16-8 22 0v8H26z" fill="#f3e1c8"/><path d="M52 24l16 4-10 6z" fill="#2a1d17"/><circle cx="46" cy="22" r="2" fill="#1a0d08"/>'
           '<path d="M4 38c-10 2-10 12-2 14 4 0 6-4 6-8z" fill="#f3e1c8"/></svg>')
    berries = ''.join(f'<span style="position:absolute;left:{x}px;top:{y}px;width:16px;height:16px;border-radius:8px;background:#d44a4a;box-shadow:0 0 0 2px rgba(0,0,0,.25)"></span>' for x, y in [(760, 430), (800, 424), (840, 430)])
    beetle = ('<svg width="48" height="30" viewBox="0 0 48 30" style="position:absolute;left:880px;top:440px"><path d="M4 26a20 20 0 0140 0z" fill="#3a2f46"/><path d="M24 8v18" stroke="#1a1420" stroke-width="2"/><circle cx="12" cy="24" r="3" fill="#8f7fa0"/></svg>')
    cam = (f'<div style="position:absolute;left:250px;top:238px;width:760px;height:380px;border:1px dashed {C["g6"]};box-sizing:border-box">'
           f'<span class="sm" style="position:absolute;left:6px;top:-18px;color:{C["g6"]}">Camera · 1920 × 1080 px</span></div>')
    coll = f'<div style="position:absolute;left:514px;top:490px;width:46px;height:68px;border:1px solid {C["g5"]};background:rgba(37,194,194,.12);box-sizing:border-box"></div>'
    coll2 = f'<div style="position:absolute;left:880px;top:442px;width:48px;height:28px;border:1px solid {C["g5"]};background:rgba(37,194,194,.10);box-sizing:border-box"></div>'
    sel = f'<div style="position:absolute;left:482px;top:466px;width:108px;height:96px;outline:1px solid #fff;box-shadow:0 0 0 1px rgba(0,0,0,.6)"></div>'
    gx, gy = 536, 526
    gizmo = (f'<svg width="200" height="200" viewBox="-100 -100 200 200" style="position:absolute;left:{gx - 100}px;top:{gy - 100}px;overflow:visible">'
             f'<path d="M0 0H70" stroke="{XC}" stroke-width="3"/><path d="M70 -7l14 7-14 7z" fill="{XC}"/><path d="M0 0V-70" stroke="{YC}" stroke-width="3"/><path d="M-7 -70l7 -14 7 14z" fill="{YC}"/>'
             f'<rect x="12" y="-32" width="18" height="18" fill="rgba(255,255,255,.18)" stroke="#fff" stroke-width="1"/><circle r="4" fill="#fff"/></svg>')
    tag = (f'<div class="row" style="position:absolute;left:604px;top:446px;height:22px;padding:0 8px;border-radius:4px;background:rgba(26,22,20,.92);gap:6px;white-space:nowrap">{ic("body", C["g5"], 12)}<span>Fox</span><span class="sm mut">x 412  y 640</span></div>')
    return (f'<div style="position:absolute;left:0;top:0;width:{W}px;height:{H}px;overflow:hidden;background:#0d0a09">'
            f'<div style="position:absolute;left:0;top:0;width:{W}px;height:{H}px;background:url({BLOB}) 30% 30%/1800px;opacity:.55"></div>'
            f'<div style="position:absolute;left:0;top:0;width:{W}px;height:{H}px;{grid}"></div>'
            f'{ground}{cam}{berries}{beetle}{coll2}{coll}{fox}{sel}{gizmo}{tag}</div>')


def rulers(w, h):
    top = ''.join(f'<span style="position:absolute;left:{i * 50}px;bottom:0;width:1px;height:{6 if i % 2 else 10}px;background:#5a4a40"></span>' + (f'<span class="mut" style="position:absolute;left:{i * 50 + 3}px;top:1px;font-size:9px">{i * 128}</span>' if i % 2 == 0 else '') for i in range(int(w / 50)))
    left = ''.join(f'<span style="position:absolute;top:{i * 50}px;right:0;height:1px;width:{6 if i % 2 else 10}px;background:#5a4a40"></span>' for i in range(int(h / 50)))
    return (f'<div style="position:absolute;left:18px;top:0;right:0;height:18px;background:{C["head"]};border-bottom:1px solid {C["gap"]}">{top}</div>'
            f'<div style="position:absolute;left:0;top:18px;bottom:0;width:18px;background:{C["head"]};border-right:1px solid {C["gap"]}">{left}</div>'
            f'<div style="position:absolute;left:0;top:0;width:18px;height:18px;background:{C["head"]}"></div>')


def hud():
    return (f'<div class="row" style="position:absolute;left:50%;bottom:14px;transform:translateX(-50%);height:30px;padding:0 4px;gap:2px;border-radius:15px;background:rgba(26,22,20,.92);box-shadow:0 6px 20px rgba(0,0,0,.45),0 0 0 1px #2a221e">'
            + ibtn('zoom', 'Zoom out  -', C['t2'], s=24, isz=14) + f'<span class="pill" style="height:22px;background:none;color:{C["t1"]}">100 %</span>'
            + ibtn('fit', 'Frame selection  F', C['t2'], s=24, isz=14) + '<span class="sep"></span>' + ibtn('rotate', 'Reset view', C['t2'], s=24, isz=14) + '</div>')


def stage_panel_body():
    return (f'<div style="flex:1;min-height:0;position:relative;overflow:hidden;background:{C["bg"]}"><div style="position:absolute;left:18px;top:18px;right:0;bottom:0;overflow:hidden">{stage_art()}</div>'
            f'{rulers(1224, 700)}{hud()}'
            f'<div class="row" style="position:absolute;left:30px;top:30px;height:24px;padding:0 8px;border-radius:4px;background:rgba(26,22,20,.85);gap:6px">{ic("tile", C["g2"], 13)}<span class="sm">Tile layer: ground</span></div></div>')


def mini_stage():
    return (f'<div style="flex:1;min-height:0;position:relative;overflow:hidden;background:{C["bg"]}">'
            f'<div style="position:absolute;left:0;top:0;width:1224px;height:700px;transform-origin:0 0;transform:translate(-330px,-15px) scale(1)">{stage_art()}</div>'
            f'<div class="row" style="position:absolute;left:10px;top:10px;height:22px;padding:0 8px;border-radius:4px;background:rgba(26,22,20,.85);gap:6px">{ic("play", C["ok"], 11)}<span class="sm">Plays from here with F6</span></div></div>')


# ---------- code editor ----------
KW = C['g7']
def hl(s):
    import re
    s = s.replace('&', '&amp;').replace('<', '&lt;').replace('>', '&gt;')
    if s.strip().startswith('#'):
        return f'<span style="color:{C["t3"]};font-style:italic">{s}</span>'
    s = re.sub(r'"([^"]*)"', lambda m: f'@@S{m.group(0)}@@E', s)
    s = re.sub(r'\b(func|var|const|signal|extends|class_name|if|elif|else|and|or|not|return|for|in|while|pass|await|true|false|null)\b', lambda m: f'@@K{m.group(0)}@@E', s)
    s = re.sub(r'(@export|@onready)', lambda m: f'@@A{m.group(0)}@@E', s)
    s = re.sub(r'\b(Input|Vector2|CharacterBody2D|AnimatedSprite2D|Fox|float|int|void|Area2D)\b', lambda m: f'@@T{m.group(0)}@@E', s)
    s = re.sub(r'(?<![\w@])(\d+\.?\d*)(?![\w@])', lambda m: f'@@N{m.group(0)}@@E', s)
    s = re.sub(r'\b(move_and_slide|move_toward|is_on_floor|get_axis|is_action_just_pressed|sqrt|emit|play|clampf)(?=\()', lambda m: f'@@F{m.group(0)}@@E', s)
    cmap = {'S': C['g3'], 'K': KW, 'A': C['g8'], 'T': C['g6'], 'N': C['g2'], 'F': C['g5']}
    out = ''
    for part in re.split(r'(@@[SKATNF].*?@@E)', s):
        m = re.match(r'@@([SKATNF])(.*?)@@E$', part)
        out += f'<span style="color:{cmap[m.group(1)]}">{m.group(2)}</span>' if m else part
    return out


CODE = [
 '# Fox: the player. Walks, jumps and picks berries.',
 'class_name Fox',
 'extends CharacterBody2D',
 '',
 'signal berry_picked(count: int)',
 '',
 '@export var speed := 220.0',
 '@export var jump_height := 96.0',
 '@export var coyote_time := 0.1',
 '',
 'var berries := 0',
 'var _coyote := 0.0',
 '@onready var sprite: AnimatedSprite2D = $Sprite',
 '',
 'func _ready() -> void:',
 '\tsprite.play("idle")',
 '',
 'func _physics_process(delta: float) -> void:',
 '\tvar dir := Input.get_axis("move_left", "move_right")',
 '\tvelocity.x = move_toward(velocity.x, dir * speed, 1800.0 * delta)',
 '\tvelocty.x = clampf(velocity.x, -speed, speed)',
 '\tif is_on_floor():',
 '\t\t_coyote = coyote_time',
 '\telse:',
 '\t\t_coyote -= delta',
 '\t\tvelocity.y += 980.0 * delta',
 '\tif Input.is_action_just_pressed("jump") and _coyote > 0.0:',
 '\t\tvelocity.y = -sqrt(2.0 * 980.0 * jump_height)',
 '\t\t_coyote = 0.0',
 '\tmove_and_slide()',
 '\t_animate(dir)',
 '',
 'func _animate(dir: float) -> void:',
 '\tif not is_on_floor():',
 '\t\tsprite.play("jump")',
 '\telif dir != 0.0:',
 '\t\tsprite.play("run")',
 '\t\tsprite.flip_h = dir < 0.0',
 '\telse:',
 '\t\tsprite.play("idle")',
 '',
 'func pick_berry() -> void:',
 '\tberries += 1',
 '\tberry_picked.emit(berries)',
]


def code_editor(cur=21):
    LH = 20
    lines = ''
    for i, ln in enumerate(CODE, 1):
        n = i
        text = hl(ln.replace('\t', '    '))
        bg = f'background:rgba(255,255,255,.035);' if i == cur else ''
        if i == 21:
            text = text.replace('velocty', f'<span style="text-decoration:underline wavy {C["danger"]};text-underline-offset:3px">velocty</span>')
        if i == 26:
            text = text.replace('velocity.y += 980.0 * delta', f'<span style="text-decoration:underline wavy {C["g2"]};text-underline-offset:3px">velocity.y += 980.0 * delta</span>')
        gut = ''
        if i == 18: gut = f'<span style="width:10px;height:10px;border-radius:5px;background:{C["danger"]};display:inline-block"></span>'
        elif ln.startswith('func') or ln.startswith('\tif') and False: gut = ic('chev', C['t3'], 11)
        elif ln.startswith('func'): gut = ic('chev', C['t3'], 11)
        lines += (f'<div style="height:{LH}px;display:flex;align-items:center;{bg}"><span style="width:22px;display:flex;justify-content:center">{gut}</span>'
                  f'<span style="width:30px;text-align:right;color:{C["ember"] if i == cur else C["t3"]};padding-right:12px;font-size:11px;box-sizing:content-box">{n}</span>'
                  f'<span style="white-space:pre">{text}</span></div>')
    # guide for indent, completion popup and hover card
    comp_items = [('sliders', 'g2', 'velocity', 'Vector2'), ('func', 'g7', 'velocity_limited', 'float'), ('func', 'g5', 'is_on_floor', 'bool'), ('func', 'g5', 'is_on_wall', 'bool'), ('dot', 'g2', 'up_direction', 'Vector2')]
    comp = ''.join(f'<div class="row" style="height:24px;padding:0 8px;gap:8px;{"background:%s;box-shadow:inset 2px 0 %s" % (C["sel"], C["t2"]) if i == 0 else ""}">{ic(g, C[c], 13)}<span style="flex:1">{n}</span><span class="sm mut">{t}</span></div>' for i, (g, c, n, t) in enumerate(comp_items))
    popup = (f'<div style="position:absolute;left:112px;top:{LH * 21 + 6}px;width:240px;border-radius:6px;background:#2a2320;box-shadow:0 14px 36px rgba(0,0,0,.6),0 0 0 1px #3a2f29;padding:4px">{comp}'
             f'<div class="sm mut" style="padding:4px 8px 2px;border-top:1px solid {C["line"]};margin-top:4px">Vector2 velocity · current velocity in px/s</div></div>')
    hover = (f'<div style="position:absolute;left:370px;top:{LH * 26 + 14}px;width:252px;border-radius:6px;background:#2a2320;box-shadow:0 10px 28px rgba(0,0,0,.55),0 0 0 1px #3a2f29;padding:8px 10px;font:12px/1.4 Inter,sans-serif">'
             f'<div class="row" style="gap:6px;color:{C["g2"]}">{ic("warn", C["g2"], 13)}<b style="font-weight:600">Magic number</b></div><div class="mut" style="margin-top:2px">980.0 appears twice. Use one gravity value.</div>'
             f'<div class="row" style="gap:6px;margin-top:6px"><span class="pill" style="height:22px">Extract to variable</span>{keycap("Ctrl .")}</div></div>')
    mm = ''.join(f'<span style="position:absolute;left:{6 + (len(l) - len(l.lstrip(chr(9)))) * 6}px;top:{4 + i * 4}px;height:2px;width:{min(len(l.strip()) * 1.6, 50)}px;background:{"#5b4b40" if l.strip() else "transparent"};opacity:.8"></span>' for i, l in enumerate(CODE))
    minimap = (f'<div style="width:74px;flex:none;position:relative;background:{C["field"]};border-left:1px solid {C["line"]}">{mm}'
               f'<span style="position:absolute;left:0;right:0;top:0;height:150px;background:rgba(255,255,255,.05)"></span></div>')
    sb = f'<div style="width:8px;flex:none"></div>'
    body = (f'<div style="flex:1;min-height:0;display:flex;background:{C["field"]};font:12.5px/{LH}px {MONO};position:relative">'
            f'<div style="flex:1;position:relative;overflow:hidden;padding-top:6px">{lines}{hover}{popup}</div>{minimap}</div>')
    return body


def script_panel():
    tabs = (f'<button class="tab on">{ic("code", C["g7"], 13)}fox.kn{dotc(C["t3"])}</button><button class="tab">{ic("code", C["t3"], 13)}beetle.kn</button><button class="tab">{ic("code", C["t3"], 13)}hud.kn</button>'
            f'<button class="ib" aria-label="New script" title="New script" style="width:24px;height:24px">{ic("plus", C["t3"], 13)}</button>')
    hd = (f'<div class="row" style="height:28px;padding:0 3px 0 0;background:{C["head"]};gap:0;border-bottom:1px solid {C["line"]};flex:none">'
          f'<button class="tab" style="color:{C["t3"]}">{ic("rectt", C["t3"], 13)}Stage</button><span class="sep" style="margin:0 4px"></span>{tabs}<span style="flex:1"></span>'
          + ibtn('more', 'Panel menu', C['t3'], s=24, isz=14) + ibtn('chev', 'Fold', C['t3'], s=24, isz=14) + '</div>')
    crumb = (f'<div class="row sm" style="height:26px;padding:0 10px;gap:6px;color:{C["t3"]};border-bottom:1px solid {C["line"]};flex:none">{ic("folder", C["g7"], 12)}scripts{ic("chevr", C["t3"], 10)}fox.kn{ic("chevr", C["t3"], 10)}'
             f'{ic("func", C["g7"], 12)}<span style="color:{C["t2"]}">_physics_process</span><span style="flex:1"></span><span>Saved as fox.gd on play</span></div>')
    ft = (f'<div class="row sm" style="height:30px;padding:0 10px;border-top:1px solid {C["line"]};gap:12px;flex:none;color:{C["t3"]}">'
          f'<span class="row" style="gap:4px">{ic("close", C["danger"], 12)}1 error</span><span class="row" style="gap:4px">{ic("warn", C["g2"], 12)}1 warning</span><span style="flex:1"></span>'
          f'<span>Ln 21, Col 10</span><span>Tab: 4 spaces</span><span>Ember</span></div>')
    return (f'<section style="background:{C["dock"]};display:flex;flex-direction:column;min-height:0;overflow:hidden;flex:1;min-width:0">{hd}{crumb}{code_editor()}{ft}</section>')


# ---------- boards ----------
def icon_strip_(active=None):
    return icon_strip([('game', 'Game view', 'g6'), ('anim', 'Animation', 'g7'), ('tile', 'Tiles', 'g2'), ('bug', 'Debugger', 'g1'), ('swatch', 'Library', 'g2'), ('settings', 'Project settings', 't2')], active=active)


def build(code):
    W, H = 1920, 1080
    tb, tf = scene_tree()
    fb, ff = outline_body() if code else files_body()
    left = (f'<div style="width:290px;flex:none;display:flex;flex-direction:column;border-right:1px solid {C["gap"]}">'
            + panelx([('folder', 'Parts', 'g3'), ('swatch', 'Library', 't3')], 0, tb, footer=tf, flex='1 1 0') + split()
            + (panelx([('func', 'Outline', 'g7'), ('folder', 'Files', 't3')], 0, fb, footer=ff, h=330) if code else panelx([('folder', 'Files', 'g3'), ('search', 'Search', 't3')], 0, fb, footer=ff, h=330)) + '</div>')
    ob, of_ = output_body(problems=code)
    out_tabs = [('script', 'Output', 'g3'), ('warn', 'Problems', 'g2'), ('bug', 'Debugger', 'g1'), ('anim', 'Animation', 'g7'), ('branch', 'Changes', 'g4')]
    outp = panelx(out_tabs, 1 if code else 0, ob, footer=of_, h=222, badge={'Problems': 2, 'Changes': 3})
    if code:
        stage = panelx([('rectt', 'Stage', 'g3'), ('game', 'Game', 't3')], 0, mini_stage(), w=430, footer=(ibtn('fit', 'Frame selection', C['t2'], s=26, isz=14) + f'<span class="sm mut" style="padding:0 6px">Fox selected · 100 %</span>'))
        centre = f'<div style="flex:1;min-width:0;display:flex;flex-direction:column"><div style="flex:1;min-height:0;display:flex">{script_panel()}{vsplit()}{stage}</div>{split()}{outp}</div>'
    else:
        stage = panelx([('rectt', 'Stage', 'g3'), ('script', 'fox.kn', 't3'), ('anim', 'Animation', 't3')], 0, stage_panel_body(), flex='1 1 0',
                       extra=f'<span class="sm mut" style="padding:0 6px">Space + drag pans</span>')
        centre = f'<div style="flex:1;min-width:0;display:flex;flex-direction:column">{stage}{split()}{outp}</div>'
    insp = panelx([('sliders', 'Traits', 'g7'), ('link', 'Links', 't3')], 0, inspector_body(), w=330,
                  footer=ibtn('plus', 'Add trait', C['ok'], s=26, isz=15) + f'<span class="sm mut" style="padding:0 6px">Add trait</span><span style="flex:1"></span>' + ibtn('rotate', 'Reset selection', C['t2'], s=26, isz=14))
    right = f'<div style="width:330px;flex:none;display:flex;flex-direction:column;border-left:1px solid {C["gap"]}">{insp}</div>'
    mid = f'<div style="flex:1;min-height:0;display:flex">{tool_col()}{left}{centre}{right}{icon_strip_("bug" if False else None)}</div>'
    body = (f'<div class="k" style="width:{W}px;height:{H}px;display:flex;flex-direction:column;background:{C["bg"]};overflow:hidden">'
            + shell_bar(W, active='Forge', open_mods=[('Paint', C['g2']), ('Ref', C['g6']), ('Model', C['g7']), ('Forge', C['ember'])])
            + module_bar() + (ctx_code() if code else ctx_stage()) + mid + status_bar(code) + '</div>')
    return body


def board_main():
    return 'Forge: scene editor', 1920, 1080, build(False)


def board_code():
    return 'Forge: script editor open', 1920, 1080, build(True)


BOARDS_M = [('M-Forge.dc.html', board_main), ('M-Forge-Code.dc.html', board_code)]
