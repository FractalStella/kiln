from ui import *

P.update({
 'play': 'M7 4l13 8-13 8z',
 'branch': 'M6 3v12M6 15a3 3 0 100 6 3 3 0 000-6M18 3a3 3 0 100 6 3 3 0 000-6M18 9c0 4-4 4-12 6',
 'tag': 'M3 12V4h8l10 10-8 8zM7.5 8h.01',
 'link': 'M10 14a4 4 0 005.7 0l3-3a4 4 0 00-5.7-5.7l-1 1M14 10a4 4 0 00-5.7 0l-3 3a4 4 0 005.7 5.7l1-1',
 'note': 'M5 3h10l4 4v14H5zM15 3v4h4M8 12h8M8 16h6',
 'check': 'M5 12l5 5 9-10',
 'calendar': 'M4 6h16v14H4zM4 10h16M8 3v4M16 3v4',
 'list': 'M8 6h12M8 12h12M8 18h12M4 6h.01M4 12h.01M4 18h.01',
 'board': 'M4 4h5v16H4zM10 4h4v10h-4zM15 4h5v7h-5z',
 'flag': 'M5 21V4M5 4h12l-2 4 2 4H5',
 'chat': 'M4 5h16v11H9l-5 4z',
 'var': 'M5 6c3 0 3 2 3 6s0 6 3 6M13 9l6 6M19 9l-6 6',
 'dice': 'M4 4h16v16H4zM8.5 8.5h.01M15.5 8.5h.01M12 12h.01M8.5 15.5h.01M15.5 15.5h.01',
 'clock': 'M12 3a9 9 0 110 18 9 9 0 010-18zM12 7v5l3 2',
 'jump': 'M5 12h12M13 7l5 5-5 5',
 'stop': 'M6 6h12v12H6z',
 'sync': 'M4 12a8 8 0 0114-5M18 3v4h-4M20 12a8 8 0 01-14 5M6 21v-4h4',
 'filter': 'M4 5h16l-6 8v6l-4-2v-4z',
 'file': 'M6 3h9l4 4v14H6zM15 3v4h4',
 'fn': 'M9 4c-3 0-3 2-3 4v8c0 2 0 4-3 4M15 4c3 0 3 2 3 4v8c0 2 0 4 3 4',
 'bug': 'M9 8a3 3 0 016 0v8a3 3 0 01-6 0zM5 10h4M15 10h4M5 16h4M15 16h4',
 'bulb': 'M9 18h6M10 21h4M12 3a6 6 0 00-3 11v2h6v-2a6 6 0 00-3-11z',
 'bolt': 'M13 3L5 14h6l-1 7 8-11h-6z',
 'bold': 'M7 4h6a4 4 0 010 8H7zM7 12h7a4 4 0 010 8H7z',
 'italic': 'M10 4h8M6 20h8M14 4l-4 16',
 'quote': 'M5 6h6v6H5zM13 6h6v6h-6z',
 'head': 'M5 5v14M5 12h10M15 5v14',
 'tidy': 'M4 5h6v4H4zM14 5h6v4h-6zM9 15h6v4H9zM7 9v3h10V9M12 12v3',
 'users': 'M9 4a3.5 3.5 0 110 7 3.5 3.5 0 010-7zM2 20c.8-3.5 3.5-5 7-5s6.2 1.5 7 5M17 5a3 3 0 010 6M19 15c2 .8 3 2.5 3 5',
 'msg': 'M4 5h16v11H9l-5 4zM8 9h8M8 12h5',
 'box': 'M4 8l8-4 8 4v8l-8 4-8-4zM4 8l8 4 8-4M12 12v8',
})

def av(t, col, s=20):
    return f'<span style="width:{s}px;height:{s}px;border-radius:50%;background:{col};color:#1a1210;font-size:10px;font-weight:600;display:inline-flex;align-items:center;justify-content:center;flex:none">{t}</span>'

def chip(t, col=None, on=False):
    st = f'background:{C["sel"]};color:{C["t1"]}' if on else ''
    dot = f'<span style="width:6px;height:6px;border-radius:3px;background:{col}"></span>' if col else ''
    return f'<span class="pill" style="height:20px;padding:0 7px;gap:5px;font-size:11px;{st}">{dot}{t}</span>'

def sel_row(inner, h=30, sel=False, pad='0 8px', extra=''):
    bg = f'background:{C["sel"]};box-shadow:inset 2px 0 {C["t2"]};' if sel else ''
    return f'<div class="row" style="height:{h}px;padding:{pad};gap:8px;{bg}{extra}">{inner}</div>'

def srch(txt, w=None):
    return f'<div class="pill" style="height:24px;margin:8px;{"width:%dpx;" % w if w else ""}">{ic("search", C["t3"], 13)}<span class="mut">{txt}</span></div>'

def mbar(docs, mid, undo=True, status='Saved', extra='', main=('export', 'Export', 'Export  Ctrl Shift E')):
    ds = ''
    for ico, col, name, on, dirty in docs:
        if on:
            ds += f'<div class="row" style="height:35px;margin-bottom:-1px;padding:0 10px;background:{C["dock"]};border-radius:6px 6px 0 0;gap:8px">{ic(ico, col, 13)}<span>{name}</span>' + (f'<span style="width:6px;height:6px;border-radius:3px;background:{col}"></span>' if dirty else '') + f'{ic("close", C["t3"], 12)}</div>'
        else:
            ds += f'<div class="row" style="height:34px;padding:0 10px;color:{C["t3"]};gap:8px">{ic(ico, C["t3"], 13)}<span>{name}</span></div>'
    ds += f'<button class="ib" aria-label="New" title="New" style="width:28px;height:28px;margin-bottom:3px">{ic("plus", C["t3"], 14)}</button>'
    right = ((ibtn('undo', 'Undo  Ctrl Z', C['t2']) + ibtn('redo', 'Redo  Ctrl Y', C['t3'])) if undo else '') + extra
    right += f'<span class="row sm mut" style="gap:5px;margin:0 8px">{ic("dot", C["ok"], 10, 6)}{status}</span>' + ibtn('more', 'More actions', C['t2'])
    ico, lab, tip_ = main
    right += f'<button class="row" title="{tip_}" aria-label="{lab}" style="height:26px;padding:0 12px;border-radius:4px;background:{C["fill"]};color:#fff;font-weight:600;gap:6px;margin-left:4px">{ic(ico, "#fff", 14)}{lab}</button>'
    return (f'<div class="row" style="height:34px;padding:0 8px 0 4px;background:{C["head"]};border-bottom:1px solid {C["line"]};gap:2px;align-items:flex-end">'
            f'<div class="row" style="height:34px;gap:2px;align-items:flex-end">{ds}</div><span class="sep" style="margin:0 6px;align-self:center"></span>'
            f'<div class="row" style="height:34px;gap:6px">{mid}</div><span style="flex:1"></span><div class="row" style="height:34px;gap:2px">{right}</div></div>')

def sbar(items, right):
    it = '<span class="sep"></span>'.join(f'<span class="row" style="gap:5px">{i}</span>' for i in items)
    return (f'<div class="row sm" style="height:24px;padding:0 8px;background:{C["head"]};border-top:1px solid {C["gap"]};color:{C["t3"]};gap:10px">{it}<span style="flex:1"></span>{right}</div>')

def shell(body, W=1920, H=1080):
    return f'<div class="k" style="width:{W}px;height:{H}px;display:flex;flex-direction:column;background:{C["bg"]};overflow:hidden">{body}</div>'

def segm(items, on=0):
    return seg(items, on)

# ======================================================= STORY
NODE = {'Start': ('flag', 'g4'), 'Line': ('chat', 'g6'), 'Choice': ('branch', 'g2'), 'If': ('filter', 'g7'), 'Set var': ('var', 'g5'),
        'Call': ('fn', 'g8'), 'Jump': ('jump', 'g3'), 'Random': ('dice', 'g8'), 'Wait': ('clock', 't2'), 'End': ('stop', 'g1'), 'Note': ('note', 'g3')}

def snode(x, y, w, kind, h, body, sel=False, title=None):
    ico, col = NODE[kind]
    ring = f'box-shadow:0 0 0 1px {C["t2"]},0 10px 28px rgba(0,0,0,.5);' if sel else 'box-shadow:0 6px 18px rgba(0,0,0,.4);'
    return (f'<div style="position:absolute;left:{x}px;top:{y}px;width:{w}px;height:{h}px;border-radius:6px;background:{C["dock"]};{ring}overflow:hidden">'
            f'<div class="row" style="height:24px;padding:0 8px;gap:6px;background:{C["head"]};box-shadow:inset 0 -1px {C["line"]}">{ic(ico, C[col], 13)}<b style="font-weight:600;color:{C[col]}">{kind}</b>'
            f'<span class="mut" style="flex:1;overflow:hidden;white-space:nowrap;text-overflow:ellipsis">{title or ""}</span></div>'
            f'<div style="padding:8px;display:flex;flex-direction:column;gap:6px">{body}</div></div>')

def port(x, y, col):
    return f'<span style="position:absolute;left:{x - 5}px;top:{y - 5}px;width:10px;height:10px;border-radius:5px;background:{C["bg"]};box-shadow:0 0 0 2px {col}"></span>'

def curve(x1, y1, x2, y2, col):
    dx = max(40, abs(x2 - x1) * .5)
    return f'<path d="M{x1} {y1} C{x1 + dx} {y1} {x2 - dx} {y2} {x2} {y2}" stroke="{col}" stroke-width="1.6" fill="none" opacity=".85"/>'

def btn(label, icon=None, col=None, h=26):
    return f'<button class="row" style="height:{h}px;padding:0 12px;border-radius:4px;background:{C["ctl"]};gap:6px;white-space:nowrap">{ic(icon, col or C["t2"], 14) if icon else ""}{label}</button>'

def overlay(body, inner, top, right):
    body = body.replace('<div class="k" style="', '<div class="k" style="position:relative;', 1)
    return body[:-6] + f'<div style="position:absolute;top:{top}px;right:{right}px;z-index:9">{inner}</div></div>'

def board_story():
    W, H = 1920, 1080
    # left: conversations / characters / variables
    convs = [('Meet the owl', 14, True, 'g6'), ('Fox den, morning', 9, False, 'g6'), ('Brook crossing', 11, False, 'g6'), ('Mushroom market', 21, False, 'g6'), ('Night camp', 8, False, 'g6'), ('Ending', 5, False, 'g1')]
    rows = ''.join(sel_row(ic('msg', C[c], 14) + f'<span style="flex:1;{"color:%s" % C["t1"] if s else "color:%s" % C["t2"]}">{n}</span><span class="sm mut">{k} nodes</span>', 30, s) for n, k, s, c in convs)
    chars = [('Fox', C['g2'], 'Hero'), ('Owl', C['g7'], 'Elder'), ('Hedgehog', C['g3'], 'Merchant'), ('Narrator', C['t3'], '')]
    crow = ''.join(sel_row(av(n[0], c, 20) + f'<span style="flex:1">{n}</span><span class="sm mut">{r}</span>', 30) for n, c, r in chars)
    sec = lambda t, n, add: f'<div class="row sm mut" style="height:26px;padding:0 8px;gap:6px;border-top:1px solid {C["line"]}">{ic("chev", C["t3"], 12)}<span style="text-transform:none">{t}</span><span class="pill" style="height:16px;padding:0 5px">{n}</span><span style="flex:1"></span>{ibtn(add, "Add", C["ok"], s=22, isz=13)}</div>'
    left_body = (srch('Search nodes and text') + f'<div style="border-top:1px solid {C["line"]}"></div>' + sec('Conversations', 6, 'plus') + rows + sec('Characters', 4, 'plus') + crow
                 + sec('Functions', 2, 'plus') + ''.join(sel_row(ic('fn', C['g5'], 14) + f'<span style="flex:1;font-family:monospace;font-size:11px;color:{C["t2"]}">{n}</span><span class="sm mut">{k}</span>', 30) for n, k in [('fox_mood()', 'returns text'), ('has_item(name)', 'returns true or false')])
                 + f'<div class="row" style="height:34px;padding:0 8px">{btn("New function", "plus", C["ok"], h=24)}</div>')
    left = panel([('msg', 'Story', 'g6'), ('var', 'Variables', 't3'), ('fn', 'Functions', 't3')], left_body,
                 footer=ibtn('plus', 'New conversation', C['ok'], s=26, isz=15) + ibtn('users', 'New character', C['g2'], s=26, isz=15) + '<span style="flex:1"></span>' + ibtn('trash', 'Delete', C['danger'], s=26, isz=15), w=272)
    # canvas
    cw, ch = 1328, 936
    nodes, links, ports = '', '', ''
    def L(a, b, col): return curve(a[0], a[1], b[0], b[1], col)
    SY = 1.45
    Y = lambda y: int(y * SY)
    def N(x, y, w, kind, h, body, **k): return snode(x, Y(y), w, kind, h, body, **k)
    nodes += N(30, 120, 130, 'Start', 62, '<span class="mut">Meet the owl</span>')
    nodes += N(190, 96, 260, 'Line', 126, f'<div class="row" style="gap:6px">{av("O", C["g7"], 18)}<b style="font-weight:600">Owl</b><span class="pill" style="height:18px;font-size:11px">wary</span></div><div style="line-height:1.5">Who goes wandering under my branches at dusk? Speak, little fox.</div>', title='3 lines')
    nodes += N(500, 70, 270, 'Choice', 160,
        ''.join(f'<div class="row" style="height:28px;padding:0 8px;border-radius:4px;background:{C["field"]};gap:6px"><span style="flex:1;overflow:hidden;white-space:nowrap;text-overflow:ellipsis">{t}</span><span class="sm mut">{k}</span></div>' for t, k in [('I seek the lost acorn.', 'A'), ('Show the golden acorn', 'if acorn'), ('Just passing through.', 'B')]), title='3 options', sel=True)
    fb = lambda t: f'<div class="row" style="height:24px;padding:0 8px;border-radius:4px;background:{C["field"]};font-family:monospace;font-size:11px">{t}</div>'
    # column 4 (x=820), ordered like the choice options so the wires never cross
    nodes += N(820, 90, 220, 'Line', 126, f'<div class="row" style="gap:6px">{av("O", C["g7"], 18)}<b style="font-weight:600">Owl</b><span class="pill" style="height:18px;font-size:11px">pleased</span></div><div style="line-height:1.5">That acorn fell from my tree. Take the path past the brook.</div>')
    nodes += N(820, 250, 220, 'If', 84, fb('trust &gt;= 2') + '<div class="row sm mut" style="justify-content:space-between"><span>true</span><span>false</span></div>')
    nodes += N(820, 410, 220, 'Jump', 62, '<span class="mut">to Brook crossing</span>')
    # column 5 (x=1080)
    nodes += N(1080, 90, 220, 'Call', 70, fb('play_sfx("owl")'))
    nodes += N(1080, 250, 220, 'Set var', 70, fb('trust += 1'))
    nodes += N(1080, 350, 220, 'Random', 98, ''.join(f'<div class="row sm" style="justify-content:space-between"><span>{a}</span><span class="mut">{b}</span></div>' for a, b in [('Owl hoots', '50 %'), ('Moth drifts by', '30 %'), ('Nothing', '20 %')]))
    nodes += N(1080, 500, 220, 'End', 62, '<span class="mut">Set flag met_owl</span>')
    # free notes fill the lower left; they have no wires
    nodes += N(30, 330, 200, 'Note', 96, '<span class="mut" style="line-height:1.45">Variables used here: trust, has_acorn, met_owl.</span>')
    nodes += N(260, 330, 200, 'Note', 96, '<span class="mut" style="line-height:1.45">Tone: dry, gentle. Owl never swears.</span>')
    nodes += N(500, 330, 270, 'Note', 96, '<span class="mut" style="line-height:1.45">To do: add a Wait of 0.5 s before the owl hoots.</span>')
    nodes += N(30, 470, 200, 'Note', 96, '<span class="mut" style="line-height:1.45">Art: owl portrait needs a wary and a pleased face.</span>')
    nodes += N(260, 470, 200, 'Note', 96, '<span class="mut" style="line-height:1.45">Check lines against the Owl voice and tone note.</span>')
    nodes += N(500, 470, 270, 'Note', 96, '<span class="mut" style="line-height:1.45">Idea: the moth could return in Night camp.</span>')
    links = ''; ptsA = []; ptsB = []
    def W_(a, b, col, ca='t3'):
        nonlocal links
        links += curve(a[0], a[1], b[0], b[1], C[col]); ptsA.append((a, col)); ptsB.append(b)
    W_((160, Y(120) + 31), (190, Y(96) + 54), 'g4')
    W_((450, Y(96) + 54), (500, Y(70) + 30), 'g6')
    W_((770, Y(70) + 46), (820, Y(90) + 54), 'g2')
    W_((770, Y(70) + 80), (820, Y(250) + 30), 'g2')
    W_((770, Y(70) + 114), (820, Y(410) + 30), 'g2')
    W_((1040, Y(90) + 54), (1080, Y(90) + 40), 'g6')
    W_((1040, Y(250) + 52), (1080, Y(250) + 40), 'g7')
    links += f'<path d="M1190 {Y(250) + 70} L1190 {Y(350)}" stroke="{C["g8"]}" stroke-width="1.6" fill="none" opacity=".85"/>'
    links += f'<path d="M1190 {Y(350) + 98} L1190 {Y(500)}" stroke="{C["g8"]}" stroke-width="1.6" fill="none" opacity=".85"/>'
    for p, c in ptsA: ports += port(p[0], p[1], C[c])
    for p in ptsB: ports += port(p[0], p[1], C['t3'])
    ports += port(1190, Y(250) + 70, C['g8']) + port(1190, Y(350) + 98, C['g8']) + port(1190, Y(350), C['t3']) + port(1190, Y(500), C['t3'])
    # add node palette (floating)
    pal = ''.join(f'<button class="ib" aria-label="Add {k} node" title="Add {k} node" style="width:30px;height:30px;position:relative">{ic(NODE[k][0], C[NODE[k][1]], 17)}</button>' for k in ['Line', 'Choice', 'If', 'Set var', 'Call', 'Jump', 'Random', 'Wait', 'End', 'Note'])
    palette = (f'<div class="row" style="position:absolute;left:50%;top:12px;transform:translateX(-50%);height:38px;padding:0 6px;gap:2px;border-radius:19px;background:rgba(26,22,20,.94);box-shadow:0 6px 20px rgba(0,0,0,.45),0 0 0 1px {C["line"]}">'
               f'<span class="sm mut" style="padding:0 6px">Add node</span>{pal}</div>')
    hud = (f'<div class="row" style="position:absolute;left:50%;bottom:14px;transform:translateX(-50%);height:30px;padding:0 4px;gap:2px;border-radius:15px;background:rgba(26,22,20,.94);box-shadow:0 6px 20px rgba(0,0,0,.45),0 0 0 1px {C["line"]}">'
           + ibtn('zoom', 'Zoom out  -', C['t2'], s=24, isz=14) + f'<span class="pill" style="height:22px;background:none;color:{C["t1"]}">90 %</span>' + ibtn('fit', 'Fit all  F', C['t2'], s=24, isz=14) + '<span class="sep"></span>'
           + f'<button class="row" style="height:24px;padding:0 8px;gap:5px;color:{C["t2"]}" title="Tidy layout">{ic("tidy", C["t2"], 14)}Tidy</button></div>')
    minimap = (f'<div style="position:absolute;right:12px;bottom:12px;width:150px;height:96px;border-radius:6px;background:{C["dock"]};box-shadow:0 0 0 1px {C["line"]};overflow:hidden">'
               + ''.join(f'<span style="position:absolute;left:{x}px;top:{y}px;width:{w}px;height:{h}px;border-radius:2px;background:{C[c]};opacity:.8"></span>' for x, y, w, h, c in [(8, 14, 16, 8, 'g4'), (30, 12, 20, 14, 'g6'), (58, 8, 20, 18, 'g2'), (86, 6, 18, 8, 'g7'), (86, 20, 18, 8, 'g5'), (30, 38, 20, 12, 'g6'), (58, 40, 16, 12, 'g8'), (86, 36, 18, 8, 'g8'), (86, 50, 18, 6, 'g3'), (30, 60, 20, 6, 't2'), (58, 60, 14, 6, 'g1')])
               + f'<span style="position:absolute;left:4px;top:4px;width:120px;height:76px;border:1px solid {C["ember"]};border-radius:2px"></span></div>')
    canvas = (f'<div style="flex:1;min-width:0;position:relative;overflow:hidden;background:{C["bg"]} radial-gradient(circle,#2a221e 1px,transparent 1.4px) 0 0/20px 20px">'
              f'<svg width="{cw}" height="{ch}" style="position:absolute;left:0;top:0">{links}</svg>{nodes}{ports}{palette}{hud}{minimap}</div>')
    # right: play test + character tabs
    bub = lambda who, col, t: f'<div class="row" style="align-items:flex-start;gap:8px;padding:6px 8px">{av(who[0], col, 22)}<div style="flex:1"><div class="sm mut">{who}</div><div style="line-height:1.5">{t}</div></div></div>'
    opt = lambda t, on=False, off=False: f'<div class="row" style="height:30px;margin:0 8px 4px;padding:0 10px;border-radius:4px;background:{C["sel"] if on else C["ctl"]};gap:8px;{"opacity:.4" if off else ""}"><span style="flex:1">{t}</span>' + (f'<span class="sm mut">needs golden acorn</span>' if off else '') + '</div>'
    play = (f'<div class="row" style="padding:8px;gap:6px">{seg([(None, "Node"), (None, "Character"), ("play", "Play test")], 2)}<span style="flex:1"></span>{ibtn("sync", "Restart  R", C["t2"], s=24, isz=14)}</div>'
            f'<div style="border-top:1px solid {C["line"]};flex:1;overflow:hidden;padding-top:6px">'
            + bub('Owl', C['g7'], 'Who goes wandering under my branches at dusk? Speak, little fox.')
            + bub('Fox', C['g2'], 'I seek the lost acorn.')
            + bub('Owl', C['g7'], 'Who goes wandering under my branches at dusk? Speak, little fox.') * 0
            + bub('Owl', C['g7'], 'Hm. Then you are braver than you look. The brook keeps what it takes.')
            + f'<div style="height:6px"></div>' + opt('Cross the brook', True) + opt('Ask about the tree') + opt('Show the golden acorn', False, True)
            + '</div>')
    vars_ = (f'<div class="row sm mut" style="height:26px;padding:0 8px;border-top:1px solid {C["line"]}">{ic("var", C["g5"], 13)}<span>Variables now</span></div><div style="padding:0 0 6px">' + ''.join(f'<div class="row" style="height:24px;padding:0 8px"><span style="font-family:monospace;font-size:11px;flex:1;color:{C["t2"]}">{k}</span><span class="pill" style="height:18px;font-size:11px">{v}</span></div>' for k, v in [('trust', '1'), ('has_acorn', 'false'), ('met_owl', 'true')]) + '</div>')
    right = panel([('play', 'Play test', 'g4'), ('users', 'Character', 't3'), ('note', 'Node', 't3')], play + vars_,
                  footer=ibtn('sync', 'Restart', C['g4'], s=26, isz=15) + f'<span class="sm mut" style="padding:0 6px">Plays from the selected node</span>', w=336)
    used = (f'<div class="row" style="height:28px;padding:0 8px;gap:6px;background:{C["dock"]}">{ic("game", C["g7"], 13)}<span class="mut">Used in</span>'
            f'<a href="#" style="color:{C["g6"]};text-decoration:underline;text-underline-offset:2px">owl_npc.tscn</a><span class="mut">· Level: forest_level</span></div>')
    main = (f'<div style="flex:1;min-width:0;display:flex;flex-direction:column;background:{C["dock"]}">'
            f'<div class="row" style="height:36px;padding:0 8px;background:{C["dock"]};border-bottom:1px solid {C["gap"]};gap:10px">'
            f'<span class="row" style="height:26px;padding:0 10px 0 8px;border-radius:4px;background:{C["field"]};gap:6px">{ic("msg", C["g6"], 15)}<b style="font-weight:600">Meet the owl</b></span><span class="sep"></span>'
            f'<span class="mut">Selected: Choice, 3 options</span><span style="flex:1"></span>'
            + chk('Ligatures', False) + f'<span class="sep"></span>' + ibtn('link', 'Where this is used', C['g6']) + ibtn('settings', 'Conversation settings', C['t2']) + '</div>'
            f'{canvas}{used}</div>')
    mid = (seg([('msg', 'Story'), ('branch', 'Graph'), ('file', 'Ink text')], 1))
    play_btn = f'<button class="row" title="Play test  F5" aria-label="Play test" style="height:26px;padding:0 10px;border-radius:4px;background:{C["ctl"]};gap:6px">{ic("play", C["g4"], 13)}Play test</button>'
    top = mbar([('msg', C['g6'], 'forest_story.kstory', True, True), ('msg', C['t3'], 'side_quests.kstory', False, False)], mid, extra=play_btn, main=('export', 'Export', 'Export  Ctrl Shift E'))
    stat = sbar([f'{ic("msg", C["g6"], 12)}14 nodes in this conversation', '6 conversations · 4 characters', f'{ic("sync", C["ok"], 12)}Ink text in sync'],
                f'{ic("folder", C["g6"], 12)}<span>Forest jam / story</span>')
    body = shell(shell_bar(W, 'Story', [('Paint', C['g2']), ('Story', C['g6']), ('Board', C['g4']), ('Forge', C['ember'])]) + top
                 + f'<div style="flex:1;min-height:0;display:flex">{left}<div style="width:3px;background:{C["gap"]}"></div>{main}<div style="width:3px;background:{C["gap"]}"></div>{right}</div>' + stat)
    return 'Story redesign', W, H, body

# ======================================================= BOARD
def kind_ic(k):
    return {'Task': ('check', 'g6'), 'Bug': ('bug', 'g1'), 'Story': ('chat', 'g4'), 'Epic': ('bolt', 'g7'), 'Idea': ('bulb', 'g2'), 'Chore': ('settings', 't3')}[k]

PRI = {0: None, 1: ('chev', 't3'), 2: ('minusb', 'g3'), 3: ('plusb', 'g2'), 4: ('flag', 'danger')}

def bcard(kind, title, no, labels=(), pri=2, who=None, due=None, chk_=None, waits=None, link=None, sel=False, pts=None):
    ico, col = kind_ic(kind)
    ring = f'box-shadow:0 0 0 1px {C["t2"]};' if sel else f'box-shadow:0 0 0 1px {C["line"]};'
    bg = C['sel'] if sel else C['ctl']
    lab = ''.join(chip(t, c) for t, c in labels)
    meta = []
    if pts: meta.append(f'<span class="pill" style="height:18px;padding:0 6px;font-size:11px">{pts}</span>')
    if due: meta.append(f'<span class="row sm" style="gap:4px;color:{C["danger"] if due[1] else C["t3"]}">{ic("calendar", C["danger"] if due[1] else C["t3"], 12)}{due[0]}</span>')
    if chk_: meta.append(f'<span class="row sm mut" style="gap:4px">{ic("check", C["t3"], 12)}{chk_}</span>')
    pr = PRI[pri]
    pri_i = ic(pr[0], C[pr[1]], 13) if pr else ''
    wt = f'<div class="row sm" style="gap:5px;color:{C["danger"]}">{ic("lock", C["danger"], 12)}Waits for {waits}</div>' if waits else ''
    lk = f'<div class="row sm" style="gap:5px;color:{C["g6"]}">{ic(link[0], C[link[1]], 12)}<span style="text-decoration:underline;text-underline-offset:2px">{link[2]}</span></div>' if link else ''
    return (f'<div style="border-radius:6px;background:{bg};{ring}padding:8px;display:flex;flex-direction:column;gap:6px;flex:none">'
            f'<div class="row" style="gap:6px;align-items:flex-start">{ic(ico, C[col], 14)}<span style="flex:1;line-height:1.4">{title}</span>{pri_i}</div>'
            + (f'<div class="row" style="gap:4px;flex-wrap:wrap">{lab}</div>' if lab else '') + wt + lk
            + f'<div class="row" style="gap:10px;height:20px"><span class="sm mut">#{no}</span>{"".join(meta)}<span style="flex:1"></span>{av(*who, 20) if who else ""}</div></div>')

def board_board():
    W, H = 1920, 1080
    A = ('Mi', C['g2']); B = ('To', C['g6']); Cc = ('Pi', C['g7']); D = ('Ad', C['g8']); J = ('Ju', C['g5']); S = ('So', C['g4'])
    LB = lambda t: (t, {'Art': C['g2'], 'Level': C['g4'], 'Code': C['g6'], 'Audio': C['g7'], 'Story': C['g8'], 'Polish': C['g3']}[t])
    cols = [
        ('Backlog', C['t3'], 0, [
            bcard('Idea', 'Fireflies that react to the fox\'s jump', 61, [LB('Art')], 1, None, None, None),
            bcard('Epic', 'Night forest area', 58, [LB('Level')], 3, D, None, '2 / 7', None, ('board', 'g4', 'Levels: night_forest.klevel'), pts='21'),
            bcard('Task', 'Ambient owl and cricket loop', 63, [LB('Audio')], 2, J, None, None),
            bcard('Task', 'Title screen art', 64, [LB('Art')], 2, None, None, None),
            bcard('Task', 'Hero hurt and win poses', 67, [LB('Art')], 2, None, None, None),
            bcard('Task', 'Wind sound for the cliffs', 68, [LB('Audio')], 1, None, None, None),
            bcard('Chore', 'Rename sprite folders to snake_case', 66, [], 1, None, None, None)]),
        ('To do', C['g6'], 8, [
            bcard('Task', 'Fox run cycle, 8 frames', 47, [LB('Art')], 3, A, ('14 Dec', False), '3 / 8', None, ('brush', 'g2', 'fox_run.kpaint'), pts='5'),
            bcard('Story', 'Owl asks about the lost acorn', 52, [LB('Story')], 2, Cc, ('16 Dec', False), None, None, ('msg', 'g6', 'Story: Meet the owl'), pts='3'),
            bcard('Bug', 'Fox clips through the brook bridge', 55, [LB('Code'), LB('Level')], 4, B, ('12 Dec', True), None, None, None, pts='2'),
            bcard('Task', 'Mushroom tileset, autumn colours', 49, [LB('Art')], 2, A, None, '0 / 4', None, None, pts='3'),
            bcard('Story', 'Hedgehog shop dialogue', 53, [LB('Story')], 2, Cc, ('17 Dec', False), None, None, ('msg', 'g6', 'Story: Mushroom market'), pts='3'),
            bcard('Task', 'Footstep sounds on grass', 54, [LB('Audio')], 2, J, None, '0 / 3', None, None, pts='2'),
            bcard('Task', 'Playtest the brook crossing', 56, [LB('Polish')], 2, D, ('19 Dec', False), None, None, None, pts='2')]),
        ('In progress', C['g2'], 5, [
            bcard('Task', 'Parallax layers for the dusk forest', 44, [LB('Art')], 3, A, ('15 Dec', False), '4 / 6', None, ('brush', 'g2', 'dusk_forest_bg.kpaint'), True, pts='5'),
            bcard('Task', 'Level 1: brook and stepping stones', 45, [LB('Level')], 3, S, ('18 Dec', False), '5 / 9', None, ('board', 'g4', 'Levels: forest_level.klevel'), pts='8'),
            bcard('Task', 'Jump buffer and coyote time', 50, [LB('Code')], 2, B, None, '1 / 3', '#55 Fox clips through the bridge', None, pts='3'),
            bcard('Task', 'Camera follow and screen shake', 46, [LB('Code')], 2, B, None, '2 / 5', None, None, pts='3'),
            bcard('Task', 'Mushroom market layout', 48, [LB('Level')], 2, S, ('20 Dec', False), '1 / 4', None, ('board', 'g4', 'Levels: forest_level.klevel'), pts='5')]),
        ('Done', C['ok'], 0, [
            bcard('Task', 'Fox idle animation', 40, [LB('Art')], 2, A, None, '4 / 4', None, ('brush', 'g2', 'fox_idle.kpaint')),
            bcard('Task', 'Pick a palette for the forest', 38, [LB('Art')], 2, D, None, None, None, ('swatch', 'g2', 'forest_palette')),
            bcard('Story', 'Write the opening scene', 36, [LB('Story')], 2, Cc, None, None, None, ('msg', 'g6', 'Story: Fox den, morning')),
            bcard('Chore', 'Set up the project folders', 31, [], 1, B, None, None),
            bcard('Task', 'Menu click sounds', 34, [LB('Audio')], 2, J, None, '3 / 3'),
            bcard('Task', 'Collision shapes for the roots', 35, [LB('Level')], 2, S, None, '4 / 4', None, ('board', 'g4', 'Levels: forest_level.klevel')),
            bcard('Task', 'Test the first playable build', 33, [LB('Polish')], 2, D, None, None)])]
    colh = ''
    cwid = 364
    out = ''
    for name, col, wip, cards in cols:
        wipt = f'<span class="sm" style="color:{C["g2"] if name == "In progress" else C["t3"]}">{len(cards)} / {wip}</span>' if wip else f'<span class="sm mut">{len(cards)}</span>'
        out += (f'<div style="width:{cwid}px;flex:none;display:flex;flex-direction:column;min-height:0;background:{C["dock"]};border-radius:6px 6px 0 0">'
                f'<div class="row" style="height:34px;padding:0 6px 0 10px;gap:8px;border-bottom:2px solid {col}"><b style="font-weight:600">{name}</b>{wipt}<span style="flex:1"></span>{ibtn("plus", "New card in " + name, C["ok"], s=24, isz=14)}{ibtn("more", "Column menu", C["t3"], s=24, isz=14)}</div>'
                f'<div style="flex:1;min-height:0;padding:8px;display:flex;flex-direction:column;gap:6px;overflow:hidden">{"".join(cards)}</div></div>')
    folded = f'<div style="width:36px;flex:none;background:{C["dock"]};border-radius:6px 6px 0 0;display:flex;flex-direction:column;align-items:center;padding-top:8px;gap:10px">{ic("chevr", C["t3"], 14)}<span style="writing-mode:vertical-rl;color:{C["t3"]}">Cancelled · 2</span></div>'
    filt = (f'<div class="row" style="height:40px;padding:0 8px;gap:8px;background:{C["bg"]}">'
            f'<div class="pill" style="height:26px;width:240px">{ic("search", C["t3"], 13)}<span class="mut">Search cards</span><span style="flex:1"></span><span class="sm mut">/</span></div>'
            + chip('Mine', None) + chip('Overdue', C['danger'], False) + chip('Due this week', None) + chip('Blocked', C['danger']) + '<span class="sep"></span>'
            + f'<button class="pill" style="height:26px;gap:6px">{ic("filter", C["t2"], 13)}Filter<span class="pill" style="height:16px;padding:0 5px;background:{C["sel"]}">2</span></button>'
            + f'<button class="pill" style="height:26px;gap:6px">{ic("list", C["t2"], 13)}Swimlanes: none{ic("chev", C["t3"], 12)}</button>'
            + '<span style="flex:1"></span>' + f'<span class="sm mut">26 cards · 66 points</span><span class="sep"></span>' + ibtn('board', 'Split view', C['t2']) + '</div>')
    stage = (f'<div style="flex:1;min-width:0;display:flex;flex-direction:column;background:{C["bg"]}">{filt}'
             f'<div style="flex:1;min-height:0;display:flex;gap:8px;padding:0 8px;overflow:hidden">{out}{folded}</div></div>')
    # right: card detail
    fld = lambda ico, col, l, v: f'<div class="row" style="height:28px;padding:0 8px">{ic(ico, C[col], 14)}<span class="lbl" style="width:78px">{l}</span><span class="pill" style="flex:1;height:22px;justify-content:space-between">{v}</span></div>'
    chks = ''.join(f'<div class="row" style="height:26px;padding:0 8px;gap:8px"><span style="width:14px;height:14px;border-radius:3px;display:inline-flex;align-items:center;justify-content:center;{"background:%s" % C["t2"] if d else "box-shadow:inset 0 0 0 1px %s" % C["t3"]}">{ic("check", C["bg"], 10, 2.6) if d else ""}</span><span style="{"color:%s;text-decoration:line-through" % C["t3"] if d else ""}">{t}</span></div>' for d, t in [(True, 'Far mountains'), (True, 'Near hills'), (True, 'Tree line'), (True, 'Sun glow'), (False, 'Mist and clouds'), (False, 'Export as 6 layers')])
    sect = lambda t, r='': f'<div class="row sm mut" style="height:26px;padding:0 8px;border-top:1px solid {C["line"]}"><span>{t}</span><span style="flex:1"></span>{r}</div>'
    linkrow = lambda ico, col, t, sub: f'<div class="row" style="height:30px;padding:0 8px;gap:8px">{ic(ico, C[col], 14)}<a href="#" style="color:{C["g6"]};text-decoration:underline;text-underline-offset:2px;flex:1">{t}</a><span class="sm mut">{sub}</span></div>'
    detail = (f'<div class="row" style="padding:8px 8px 4px;gap:8px;align-items:flex-start">{ic("check", C["g6"], 16)}<b style="font-weight:600;font-size:13px;line-height:1.4;flex:1">Parallax layers for the dusk forest</b></div>'
              f'<div class="row sm mut" style="padding:0 8px 8px">#44 · created 2 Dec · Art</div>'
              + fld('dot', 'g2', 'State', 'In progress' + ic('chev', C['t3'], 12)) + fld('check', 'g6', 'Type', 'Task' + ic('chev', C['t3'], 12)) + fld('flag', 'g2', 'Priority', 'High' + ic('chev', C['t3'], 12))
              + fld('user', 'g7', 'Owner', 'Mira, Art lead' + ic('chev', C['t3'], 12)) + fld('calendar', 'g3', 'Due', '15 Dec') + fld('bolt', 'g7', 'Epic', 'Forest level')
              + sect('Checklist', f'<span>4 / 6</span>') + chks
              + sect('Waits for / blocks') + linkrow('lock', 'g1', '#41 Final colour palette', 'done')
              + sect('Used in the project') + linkrow('brush', 'g2', 'dusk_forest_bg.kpaint', 'Paint') + linkrow('board', 'g4', 'forest_level.klevel', 'Levels · ParallaxLayer 3')
              + sect('Comments', '<span>2</span>') + f'<div class="row" style="padding:4px 8px;gap:8px;align-items:flex-start">{av("To", C["g6"], 20)}<span style="line-height:1.45;flex:1">Need the mist layer as a separate file for the shader.</span></div>')
    right = panel([('check', 'Card', 'g6'), ('history', 'Activity', 't3')], detail,
                  footer=ibtn('plus', 'Add subtask', C['ok'], s=26, isz=15) + ibtn('file', 'Attach file', C['g2'], s=26, isz=15) + '<span style="flex:1"></span>' + ibtn('trash', 'Delete card', C['danger'], s=26, isz=15), w=372)
    mid = seg([('board', 'Board'), ('list', 'List'), ('calendar', 'Calendar'), ('flag', 'Roadmap'), ('box', 'Archive')], 0)
    top = mbar([('board', C['g4'], 'Sprint 3: forest level', True, False), ('board', C['t3'], 'Backlog', False, False), ('board', C['t3'], 'Art pipeline', False, False)], mid,
               main=('plus', 'New card', 'New card  N'), status='Live file')
    stat = sbar([f'{ic("sync", C["ok"], 12)}Live file: forest_jam.kboard', '26 cards · 3 overdue or blocked', 'Sprint 3 ends 21 Dec'], f'{ic("folder", C["g4"], 12)}<span>Forest jam / planning</span>')
    body = shell(shell_bar(W, 'Board', [('Paint', C['g2']), ('Story', C['g6']), ('Board', C['g4']), ('Forge', C['ember'])]) + top
                 + f'<div style="flex:1;min-height:0;display:flex">{stage}<div style="width:3px;background:{C["gap"]}"></div>{right}</div>' + stat)
    bulk = (f'<div class="row" style="height:36px;padding:0 10px;gap:8px;border-radius:8px;background:#2a2320;box-shadow:0 10px 28px rgba(0,0,0,.6),0 0 0 1px #3a2f29"><b style="font-weight:600">3 cards selected</b><span class="sep"></span>'
            + btn('Move to', 'chevr', C['g4'], 24) + btn('Owner', 'user', C['g7'], 24) + btn('Label', 'tag', C['g2'], 24) + btn('Priority', 'flag', C['g2'], 24) + btn('Delete', 'trash', C['danger'], 24) + ibtn('close', 'Clear selection', C['t3'], s=24, isz=13) + '</div>')
    body = overlay(body, bulk, 940, 1100)
    body = overlay(body, menu_list([('sync', 'Keep this board in a live file', None, 'ok'), ('jump', 'Open the live file'), ('stop', 'Stop keeping it live', None, 'danger'), '-', ('export', 'Export cards'), ('settings', 'Board settings')], 250), 76, 120)
    return 'Board redesign', W, H, body

# ======================================================= NOTES
def board_notes():
    W, H = 1920, 1080
    tags = [('design', C['g2']), ('story', C['g8']), ('level', C['g4']), ('todo', C['danger']), ('audio', C['g7'])]
    tr = lambda d, ico, col, t, sub='', sel=False, ch=False: sel_row(f'<span style="width:{d * 14}px;flex:none"></span>' + (ic('chev', C['t3'], 12) if ch else '') + ic(ico, C[col], 14) + f'<span style="flex:1;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;{"color:%s" % C["t1"] if sel else ""}">{t}</span><span class="sm mut">{sub}</span>', 30, sel)
    lb = (srch('Search notes')
          + f'<div class="row" style="padding:0 8px 8px;gap:4px;flex-wrap:wrap">' + ''.join(chip('#' + t, c, t == 'level') for t, c in tags) + '</div>'
          + f'<div style="border-top:1px solid {C["line"]}"></div>'
          + f'<div class="row sm mut" style="height:26px;padding:0 8px">{ic("pin", C["t3"], 12)}<span>Pinned</span></div>'
          + tr(0, 'note', 'g3', 'Game pillars', '', False) + tr(0, 'note', 'g3', 'Release checklist')
          + f'<div class="row sm mut" style="height:26px;padding:0 8px;border-top:1px solid {C["line"]};margin-top:4px"><span>Folders</span></div>'
          + tr(0, 'folder', 'g3', 'Design', '6', False, True) + tr(1, 'note', 'g3', 'Fox abilities') + tr(1, 'note', 'g3', 'Level 1 flow', '', True) + tr(1, 'note', 'g3', 'Combat? No.') + tr(1, 'note', 'g3', 'Camera and parallax')
          + tr(0, 'folder', 'g8', 'Story', '4', False, True) + tr(1, 'note', 'g3', 'The lost acorn') + tr(1, 'note', 'g3', 'Owl voice and tone')
          + tr(0, 'folder', 'g7', 'Audio', '3', False, True) + tr(0, 'folder', 'g2', 'Meetings', '11', False, True))
    left = panel([('note', 'Notes', 'g3'), ('tag', 'Tags', 't3')], lb, footer=ibtn('plus', 'New note  Ctrl N', C['ok'], s=26, isz=15) + ibtn('folder', 'New folder', C['g3'], s=26, isz=15) + '<span style="flex:1"></span>' + ibtn('trash', 'Delete note', C['danger'], s=26, isz=15), w=288)
    # editor
    ln = lambda n, t, h=22: f'<div class="row" style="gap:14px;align-items:flex-start;min-height:{h}px"><span class="sm" style="width:22px;text-align:right;color:#5a4d44;flex:none;line-height:22px">{n}</span><div style="flex:1;line-height:22px">{t}</div></div>'
    wl = lambda t: f'<span style="color:{C["g6"]};text-decoration:underline;text-underline-offset:2px">[[{t}]]</span>'
    hs = lambda t: f'<span style="color:{C["g2"]};font-weight:600;font-size:14px">{t}</span>'
    src = (ln(1, hs('# Level 1 flow')) + ln(2, '') +
           ln(3, f'The player enters from the <b style="font-weight:600">fox den</b> and follows the brook east. Target time: <span style="color:{C["g3"]}">4 min</span>.') + ln(4, '') +
           ln(5, hs('## Beats')) + ln(6, f'- Tutorial jump over roots (see {wl("Fox abilities")})') + ln(7, f'- Meet the owl, who gives the first quest ({wl("The lost acorn")})') +
           ln(8, '- Stepping stones: first real risk, no checkpoint') + ln(9, f'- Mushroom market, safe zone, the hedgehog sells a lantern') + ln(10, '') +
           ln(11, hs('## Open')) + ln(12, f'- [ ] Where does the lantern help? <span style="color:{C["danger"]}">#todo</span>') + ln(13, f'- [x] Pick the camera zoom, see {wl("Camera and parallax")}') + ln(14, f'- [ ] Decide if the owl can be skipped <span style="color:{C["danger"]}">#todo</span>') + ln(15, '') +
           ln(16, hs('## Pacing')) + ln(17, 'Calm start, one scare at the stepping stones, then a long breather at the market.') + ln(18, '- 0:00 to 1:00 tutorial jumps, no enemies') + ln(19, '- 1:00 to 2:30 brook, owl quest, first moths') +
           ln(20, '- 2:30 to 3:30 stepping stones, falling means a restart from the brook') + ln(21, '- 3:30 to 4:00 market, buy the lantern, exit east') + ln(22, '') +
           ln(23, hs('## Hazards')) + ln(24, '- Slippery moss on the third stone, lasts 2 s after rain') + ln(25, '- Coyote time of 0.1 s must be kept (card #50)') + ln(26, f'- Moths push the fox, never hurt it, see {wl("Fox abilities")}') + ln(27, '') +
           ln(28, hs('## Sound')) + ln(29, '- Brook loop fades in at the first bend') + ln(30, '- Owl hoot plays once, never twice in a row') + ln(31, '- Market music starts when the lantern shop is visible') + ln(32, '') +
           ln(33, hs('## Art needs')) + ln(34, '- Parallax set: mountains, hills, trees, mist (card #44)') + ln(35, '- Mushroom tileset in autumn colours (card #49)') + ln(36, f'- Level file: <span style="color:{C["g6"]};text-decoration:underline">forest_level.klevel</span>'))
    rd = (f'<div style="line-height:1.6;font-size:12px"><div style="font-size:20px;font-weight:600;margin-bottom:10px">Level 1 flow</div>'
          f'<p style="margin:0 0 10px">The player enters from the <b style="font-weight:600">fox den</b> and follows the brook east. Target time: 4 min.</p>'
          f'<div style="font-size:15px;font-weight:600;margin:14px 0 6px">Beats</div>'
          + ''.join(f'<div class="row" style="gap:8px;align-items:flex-start"><span style="width:5px;height:5px;border-radius:3px;background:{C["t3"]};margin-top:8px;flex:none"></span><span>{t}</span></div>' for t in [f'Tutorial jump over roots (see {wl("Fox abilities")})', f'Meet the owl, who gives the first quest ({wl("The lost acorn")})', 'Stepping stones: first real risk, no checkpoint', 'Mushroom market, safe zone, the hedgehog sells a lantern'])
          + f'<div style="font-size:15px;font-weight:600;margin:14px 0 6px">Open</div>'
          + f'<div class="row" style="gap:8px"><span style="width:14px;height:14px;border-radius:3px;box-shadow:inset 0 0 0 1px {C["t3"]}"></span>Where does the lantern help? {chip("#todo", C["danger"])}</div>'
          + f'<div class="row" style="gap:8px;margin-top:4px"><span style="width:14px;height:14px;border-radius:3px;box-shadow:inset 0 0 0 1px {C["t3"]}"></span>Decide if the owl can be skipped {chip("#todo", C["danger"])}</div>'
          + f'<div class="row" style="gap:8px;margin-top:4px;color:{C["t3"]}"><span style="width:14px;height:14px;border-radius:3px;background:{C["t2"]};display:inline-flex;align-items:center;justify-content:center">{ic("check", C["bg"], 10, 2.6)}</span><span style="text-decoration:line-through">Pick the camera zoom</span></div>'
          + f'<div style="font-size:15px;font-weight:600;margin:14px 0 6px">Pacing</div><p style="margin:0 0 6px">Calm start, one scare at the stepping stones, then a long breather at the market.</p>'
          + ''.join(f'<div class="row" style="gap:8px;align-items:flex-start"><span style="width:5px;height:5px;border-radius:3px;background:{C["t3"]};margin-top:8px;flex:none"></span><span>{t}</span></div>' for t in ['0:00 to 1:00 tutorial jumps, no enemies', '1:00 to 2:30 brook, owl quest, first moths', '2:30 to 3:30 stepping stones, falling means a restart from the brook', '3:30 to 4:00 market, buy the lantern, exit east'])
          + f'<div style="font-size:15px;font-weight:600;margin:14px 0 6px">Hazards</div>'
          + ''.join(f'<div class="row" style="gap:8px;align-items:flex-start"><span style="width:5px;height:5px;border-radius:3px;background:{C["t3"]};margin-top:8px;flex:none"></span><span>{t}</span></div>' for t in ['Slippery moss on the third stone, lasts 2 s after rain', 'Coyote time of 0.1 s must be kept (card #50)', f'Moths push the fox, never hurt it, see {wl("Fox abilities")}'])
          + f'<div style="font-size:15px;font-weight:600;margin:14px 0 6px">Sound</div>'
          + ''.join(f'<div class="row" style="gap:8px;align-items:flex-start"><span style="width:5px;height:5px;border-radius:3px;background:{C["t3"]};margin-top:8px;flex:none"></span><span>{t}</span></div>' for t in ['Brook loop fades in at the first bend', 'Owl hoot plays once, never twice in a row', 'Market music starts when the lantern shop is visible'])
          + f'<div style="font-size:15px;font-weight:600;margin:14px 0 6px">Art needs</div>'
          + ''.join(f'<div class="row" style="gap:8px;align-items:flex-start"><span style="width:5px;height:5px;border-radius:3px;background:{C["t3"]};margin-top:8px;flex:none"></span><span>{t}</span></div>' for t in ['Parallax set: mountains, hills, trees, mist (card #44)', 'Mushroom tileset in autumn colours (card #49)', 'Level file: forest_level.klevel'])
          + '</div>')
    tb = (f'<div class="row" style="height:36px;padding:0 8px;background:{C["dock"]};border-bottom:1px solid {C["gap"]};gap:4px">'
          + ibtn('head', 'Heading', C['t2']) + ibtn('bold', 'Bold  Ctrl B', C['t2']) + ibtn('italic', 'Italic  Ctrl I', C['t2']) + ibtn('list', 'List', C['t2']) + ibtn('check', 'Checklist', C['t2']) + ibtn('quote', 'Quote', C['t2']) + '<span class="sep" style="margin:0 4px"></span>'
          + ibtn('link', 'Link a note  [[', C['g6']) + ibtn('tag', 'Tag  #', C['g2']) + ibtn('ref', 'Insert picture', C['g6'])
          + '<span style="flex:1"></span>' + f'<span class="sm mut">Autosaved 12:04</span></div>')
    head = (f'<div class="row" style="padding:14px 24px 6px;gap:10px"><span style="font-size:22px;font-weight:600;flex:1">Level 1 flow</span>{ic("pin", C["g3"], 15)}</div>'
            f'<div class="row sm mut" style="padding:0 24px 12px;gap:8px">{ic("folder", C["g3"], 12)}Design<span class="sep" style="height:12px"></span>Edited today 12:04<span class="sep" style="height:12px"></span>402 words</div>')
    pane = lambda t, inner, pad='0 24px 24px': f'<div style="flex:1;min-width:0;overflow:hidden;padding:{pad}">{inner}</div>'
    center = (f'<div style="flex:1;min-width:0;display:flex;flex-direction:column;background:{C["dock"]}">{tb}{head}'
              f'<div style="flex:1;min-height:0;display:flex"><div style="flex:1;min-width:0;padding:0 8px 24px 0;overflow:hidden;font-family:\'Inter\',sans-serif">{src}</div>'
              f'<div style="width:1px;background:{C["line"]};margin:0 0 24px"></div>{pane("", rd, "0 28px 24px")}</div></div>')
    # right: properties, links, backlinks
    sect = lambda ico, col, t, n='': f'<div class="row" style="height:28px;padding:0 8px;gap:6px;border-top:1px solid {C["line"]}">{ic(ico, C[col], 13)}<b style="font-weight:600">{t}</b><span style="flex:1"></span><span class="sm mut">{n}</span></div>'
    lrow = lambda ico, col, t, sub: f'<div class="row" style="height:28px;padding:0 8px;gap:8px">{ic(ico, C[col], 14)}<a href="#" style="color:{C["g6"]};text-decoration:underline;text-underline-offset:2px;flex:1">{t}</a><span class="sm mut">{sub}</span></div>'
    props = (f'<div class="row" style="height:28px;padding:0 8px"><span class="lbl" style="width:70px">Folder</span><span class="pill" style="flex:1;justify-content:space-between">Design{ic("chev", C["t3"], 12)}</span></div>'
             f'<div class="row" style="height:28px;padding:0 8px"><span class="lbl" style="flex:1">Pinned</span>'
             f'<span style="width:26px;height:14px;border-radius:7px;background:{C["ctl"]};position:relative"><span style="position:absolute;top:2px;left:2px;width:10px;height:10px;border-radius:5px;background:{C["t3"]}"></span></span></div>'
             f'<div class="row" style="padding:4px 8px 8px;gap:4px">{chip("#level", C["g4"])}{chip("#design", C["g2"])}{chip("#todo", C["danger"])}<button class="pill" style="height:20px;padding:0 6px">{ic("plus", C["t3"], 11)}</button></div>')
    rb = (sect('info' if False else 'link', 'g6', 'Properties') + props
          + sect('jump', 'g6', 'Links out', '4') + lrow('note', 'g3', 'Fox abilities', 'note') + lrow('note', 'g3', 'The lost acorn', 'note') + lrow('note', 'g3', 'Camera and parallax', 'note')
          + lrow('board', 'g4', 'forest_level.klevel', 'Levels') + lrow('brush', 'g2', 'dusk_forest_bg.kpaint', 'Paint')
          + sect('link', 'g3', 'Mentioned in', '3') + lrow('note', 'g3', 'Game pillars', 'note') + lrow('note', 'g3', 'Sprint 3 plan', 'meeting') + lrow('check', 'g6', '#45 Level 1: brook', 'Board card') + lrow('check', 'g6', '#48 Mushroom market layout', 'Board card')
          + sect('history', 'g3', 'Earlier versions', '5') + lrow('history', 't3', 'Today 12:04', 'now') + lrow('history', 't3', 'Today 10:41', '+38 words') + lrow('history', 't3', 'Yesterday 17:20', '+61 words') + lrow('history', 't3', 'Mon 09:15', '+112 words')
          + sect('note', 'g3', 'Related notes', '3') + lrow('note', 'g3', 'Camera and parallax', 'note') + lrow('note', 'g3', 'Combat? No.', 'note') + lrow('note', 'g3', 'Owl voice and tone', 'note')
          + sect('tag', 'g2', 'Tags in this note', '3') + f'<div class="row" style="padding:4px 8px 8px;gap:4px">{chip("#level", C["g4"])}{chip("#design", C["g2"])}{chip("#todo", C["danger"])}</div>')
    right = panel([('link', 'Links', 'g6'), ('list', 'Outline', 't3')], rb[rb.index('<div'):], w=312)
    mid = seg([('note', 'Write'), ('columns' if False else 'board', 'Split'), ('eye', 'Read')], 1)
    top = mbar([('note', C['g3'], 'Forest jam notes', True, False)], mid, main=('plus', 'New note', 'New note  Ctrl N'), undo=True, status='Saved')
    stat = sbar(['24 notes · 6 folders', '402 words in this note', f'{ic("link", C["g6"], 12)}7 links, 3 backlinks'], f'{ic("folder", C["g3"], 12)}<span>Forest jam / notes</span>')
    body = shell(shell_bar(W, 'Notes', [('Paint', C['g2']), ('Story', C['g6']), ('Notes', C['g3']), ('Forge', C['ember'])]) + top
                 + f'<div style="flex:1;min-height:0;display:flex">{left}<div style="width:3px;background:{C["gap"]}"></div>{center}<div style="width:3px;background:{C["gap"]}"></div>{right}</div>' + stat)
    body = overlay(body, menu_list([('folder', 'Import folder', None, 'g3'), ('export', 'Export files', None, 'g3'), '-', ('trash', 'Delete note', None, 'danger')], 220), 76, 120)
    return 'Notes redesign', W, H, body

BOARDS_M = [('M-Story.dc.html', board_story), ('M-Board.dc.html', board_board), ('M-Notes.dc.html', board_notes)]
