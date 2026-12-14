# Shell, adaptive layout, states, accessibility boards (Forest jam sample content).
from m_team import *

P.update({'wifioff': 'M3 3l18 18M5 10a10 10 0 016-2.500M9 14a5 5 0 014-1.500M12 19h.01M16 6a14 14 0 015 3',
          'home': 'M4 11l8-7 8 7v9H4zM10 20v-6h4v6', 'keyboard': 'M3 6h18v12H3zM7 10h1M11 10h1M15 10h1M8 14h8',
          'zap': 'M13 3L5 14h6l-1 7 8-11h-6z', 'save': 'M5 4h12l3 3v13H5zM8 4v5h7V4M8 20v-6h8v6'})
def vsp(n=8): return f'<div style="height:{n}px;flex:none"></div>'
def fpanel(inner, w=None, h=None, flex=None, pad=0, extra=''):
    return f'<div style="background:{C["dock"]};border-radius:6px;{"width:%dpx;" % w if w else ""}{"height:%dpx;" % h if h else ""}{"flex:%s;" % flex if flex else ""}display:flex;flex-direction:column;overflow:hidden;padding:{pad}px;{extra}">{inner}</div>'
def floatbox(inner, extra=''): return f'<div style="background:#2a2320;border-radius:8px;box-shadow:0 18px 48px rgba(0,0,0,.55),0 0 0 1px #3a2f29;{extra}">{inner}</div>'
def shell(title, body, w=W, h=H, sub=''):
    return (f'<div class="k" style="width:{w}px;height:{h}px;background:{C["bg"]};display:flex;flex-direction:column;overflow:hidden;position:relative">'
            f'<div class="row" style="height:56px;padding:0 24px;gap:12px;flex:none">{ic("kiln", C["ember"], 20, 1.8)}<b style="font:600 18px \'Chakra Petch\',sans-serif">{title}</b><span class="mut">{sub}</span></div>'
            f'<div style="flex:1;min-height:0;position:relative">{body}</div></div>')

# ---------- 1. SHELL ----------
GROUPS = [('Forge', [('flame', 'Forge', 'ember', '')], 'ember'),
 ('Art', [('brush', 'Paint', 'g8', 'open'), ('text', 'Fonts', 'g8', ''), ('pencil', 'Brushes', 'g8', ''), ('transform', 'Rig', 'g8', ''), ('ref', 'Ref', 'g6', 'open')], 'g8'),
 ('3D', [('box', 'Model', 'g7', 'open')], 'g7'), ('Levels', [('grid', 'Level', 'g4', '')], 'g4'), ('Writing', [('note', 'Story', 'g1', '')], 'g1'),
 ('Planning', [('grid', 'Board', 'g3', ''), ('note', 'Notes', 'g3', ''), ('user', 'Team', 'g5', ''), ('branch', 'Git Tracker', 'g4', '')], 'g3'),
 ('Kiln', [('settings', 'Settings', 't2', '')], 't2')]
def switcher():
    out = ''
    for g, items, gc in GROUPS:
        out += f'<div class="sm mut" style="padding:8px 8px 3px;letter-spacing:.04em">{g.upper()}</div>'
        for i, n, c, st in items:
            cur = n == 'Paint'
            out += (f'<div class="row" style="height:28px;padding:0 8px;border-radius:4px;gap:8px;{selrow(cur)}">{ic(i, C[c], 15)}<span style="flex:1;{"" if cur else "color:%s" % C["t2"]}">{n}</span>'
                    + (f'<span class="sm mut">{"Current" if cur else "Open"}</span>' if st else '') + '</div>')
    return floatbox(f'<div style="padding:4px 5px 6px">{out}</div>', 'width:250px')
def home(w=1100):
    pins = [('flame', 'Forge', 'ember'), ('transform', 'Rig', 'g8'), ('grid', 'Board', 'g3'), ('box', 'Model', 'g7'), ('brush', 'Paint', 'g8'), ('note', 'Story', 'g1')]
    pin = ''.join(f'<div style="flex:1;min-width:0;height:62px;border-radius:6px;background:{C["dock"]};position:relative;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:5px">{ic(i, C[c], 20)}<b style="font-weight:500">{n}</b><span class="sm mut" style="position:absolute;right:8px;top:4px">{k + 1}</span><span style="position:absolute;left:10px;right:10px;bottom:0;height:2px;border-radius:1px;background:{C[c]};opacity:.8"></span></div>' for k, (i, n, c) in enumerate(pins))
    rec = [('Dusk forest', 'Paint', 'yesterday', 'brush', 'g8'), ('Forest jam board', 'Board', 'yesterday', 'grid', 'g3'), ('Hero font', 'Fonts', '2 weeks ago', 'text', 'g8'), ('Fox rig', 'Rig', '3 weeks ago', 'transform', 'g8')]
    TH = ['background:url(%s) center/cover' % BLOB, 'background:repeating-linear-gradient(90deg,#241e1b 0 10px,#120f0e 10px 12px)', 'background:#1a1614', 'background:url(%s) 20%% 60%%/260%%' % BLOB]
    TT = ['', '', f'<b style="font:600 15px Chakra Petch,sans-serif;color:{C["t2"]}">Aa</b>', '']
    rc = ''.join(f'<div class="row" style="flex:1;min-width:0;height:46px;border-radius:6px;background:{C["dock"]};padding:0 8px;gap:10px;{selrow(k == 0)}"><span style="width:38px;height:30px;border-radius:4px;flex:none;box-shadow:inset 0 0 0 1px rgba(255,255,255,.08);display:flex;align-items:center;justify-content:center;{TH[k]}">{TT[k]}</span><div style="display:flex;flex-direction:column;line-height:1.3;min-width:0"><b style="font-weight:500;white-space:nowrap">{n}</b><span class="sm mut" style="white-space:nowrap">{m} · {t}</span></div></div>' for k, (n, m, t, g, c) in enumerate(rec))
    row = lambda i, n, c: f'<div class="row" style="height:28px;padding:0 8px;border-radius:4px;background:{C["dock"]};gap:8px">{ic(i, C[c], 15)}<span>{n}</span></div>'
    col = lambda g, c, ts: (f'<div style="display:flex;flex-direction:column;gap:3px"><span class="sm" style="color:{C[c]};font-weight:600;padding:0 2px 3px;border-bottom:2px solid {C[c]};opacity:.95">{g}</span>' + ''.join(row(i, n, cc) for i, n, cc, _ in ts) + '</div>')
    G = {g: (ts, c) for g, ts, c in GROUPS}
    stack = lambda names: '<div style="display:flex;flex-direction:column;gap:10px">' + ''.join(col(n, G[n][1], G[n][0]) for n in names) + '</div>'
    cols = f'<div style="display:grid;grid-template-columns:repeat(5,1fr);gap:14px;align-items:start">{col("Art", "g8", G["Art"][0])}{col("Planning", "g3", G["Planning"][0])}{stack(["3D", "Levels"])}{stack(["Writing", "Forge"])}{stack(["Kiln"])}</div>'
    lbl = lambda t, extra='': f'<div class="row" style="gap:8px"><b style="font-weight:600;color:{C["t2"]}">{t}</b>{extra}</div>'
    head = (f'<div class="row" style="gap:10px">{ic("flame", C["ember"], 22, 1.8)}<span style="font:600 22px \'Chakra Petch\',sans-serif;flex:1">What are you making?</span>{search("Find a module or file", 320)}</div>'
            f'<div class="row" style="gap:8px"><span class="mut">Project</span><button class="pill" style="height:24px;gap:6px">{ic("folder", C["g3"], 13)}Forest jam{ic("chev", C["t3"], 12)}</button><button class="pill" style="height:24px;gap:6px">{ic("sun", C["g6"], 13)}New to making games?</button><button class="pill" style="height:24px;gap:6px">{ic("download", C["g4"], 13)}Clone from GitHub</button><button class="pill" style="height:24px;gap:6px">{ic("branch", C["g4"], 13)}Git Tracker · 3 changes</button></div>')
    return (f'<div style="padding:18px 28px;display:flex;flex-direction:column;gap:12px;flex:1">{head}'
            f'{lbl("Pinned", "<span class=sm mut>drag a module here</span>")}<div class="row" style="gap:8px">{pin}</div>'
            f'{lbl("Recent files")}<div class="row" style="gap:8px">{rc}</div>'
            f'<div style="height:1px;background:{C["line"]}"></div><div class="row">{btn("Arrange modules", "grid")}</div>{cols}</div>')
def savedlg():
    return floatbox(f'<div style="padding:16px 18px;display:flex;flex-direction:column;gap:12px;width:360px"><div class="row" style="gap:10px">{ic("save", C["g2"], 20)}<b style="font-size:14px;font-weight:600">Save changes?</b></div>'
        f'<span style="color:{C["t2"]};line-height:1.5">dusk_forest_bg.kpaint has changes since 14:02. Closing without saving loses them.</span>'
        f'<div class="row" style="gap:8px;justify-content:flex-end">{btn("Don’t save", None, C["danger"])}{btn("Cancel")}{btn("Save", "save", main=True)}</div></div>')
def filemenu():
    return menu_list([('plus', 'New project…', 'Ctrl N'), ('folder', 'Open project…', 'Ctrl O'), ('history', 'Open recent', '>'), '-', ('save', 'Save', 'Ctrl S'), ('file', 'Save as…', 'Ctrl Shift S'), ('export', 'Export…', 'Ctrl E'), '-', ('folder', 'Show in folder'), ('close', 'Close project', 'Ctrl W')], 240)
def toast():
    return floatbox(f'<div style="padding:12px 14px;display:flex;flex-direction:column;gap:10px;width:320px"><div class="row" style="gap:10px">{ic("download", C["ok"], 18)}<div style="flex:1;line-height:1.35"><b style="font-weight:600">Kiln 0.32 is ready</b><div class="sm mut">Fixes the colour wheel, adds Git Tracker filters. 38 MB, already downloaded.</div></div>{ibtn("close", "Dismiss", C["t3"], s=22, isz=12)}</div>'
        f'<div class="row" style="gap:8px;justify-content:flex-end">{btn("Later", h=24)}{btn("Restart to update", "sync", main=True, h=24)}</div></div>')
def cap(t, x, y, w=300): return f'<div class="sm" style="position:absolute;left:{x}px;top:{y}px;width:{w}px;color:{C["t3"]}">{t}</div>'
def board_shell():
    mods = [('Paint', C['g8']), ('Ref', C['g6']), ('Model', C['g7']), ('Forge', C['ember'])]
    bar = shell_bar(W, 'Paint', mods)
    # row A: Home | right column of menus
    homebox = f'<div style="position:absolute;left:24px;top:0;width:1100px;height:700px;background:{C["bg"]};border-radius:8px;box-shadow:0 0 0 1px {C["line"]};overflow:hidden;display:flex;flex-direction:column">{shell_bar(1100, "Home", [("Home", C["ember"])]) .replace(">Home<", ">Home<")}<div style="flex:1;display:flex;background:{C["back"]}">{home()}</div></div>'
    sw_ = f'<div style="position:absolute;left:1160px;top:0;width:736px;height:300px;background:{C["bg"]};border-radius:8px;box-shadow:0 0 0 1px {C["line"]};overflow:hidden">{shell_bar(736, "Paint", mods)}'
    sw_ += f'<div style="position:absolute;left:24px;top:56px;width:690px;color:{C["t2"]};line-height:1.55"><b style="color:{C["t1"]};font-weight:600">Module tabs</b><br>Home tiles open a module. Open modules stay as tabs in the top bar: Home first, then one tab per open module with its group dot. The close button shows on hover. Search Kiln (Ctrl K) also jumps to modules.</div></div>'
    notes_in = None
    fm = (f'<div style="position:absolute;left:1160px;top:668px;width:360px;height:320px;background:{C["bg"]};border-radius:8px;box-shadow:0 0 0 1px {C["line"]};overflow:hidden">'
          f'<div class="row" style="height:30px;padding:0 8px;background:{C["head"]};border-bottom:1px solid {C["line"]}"><button class="menu" style="background:{C["hov"]};color:{C["t1"]}">File{ic("chev", C["t3"], 12)}</button><button class="menu">Edit</button><button class="menu">View</button></div>'
          f'<div style="position:absolute;left:8px;top:32px">{filemenu()}</div></div>')
    tt = (f'<div style="position:absolute;left:1540px;top:668px;width:356px;height:320px;background:{C["bg"]};border-radius:8px;box-shadow:0 0 0 1px {C["line"]};overflow:hidden"><div style="position:absolute;inset:0;background:{C["back"]}"></div>'
          f'<div style="position:absolute;right:8px;bottom:8px">{toast()}</div></div>')
    dlg = (f'<div style="position:absolute;left:24px;top:730px;width:1100px;height:260px;background:{C["bg"]};border-radius:8px;box-shadow:0 0 0 1px {C["line"]};overflow:hidden"><div style="position:absolute;inset:0;background:rgba(0,0,0,.45)"></div>'
           f'<div style="position:absolute;left:370px;top:50px">{savedlg()}</div></div>')
    notes = (f'<div style="position:absolute;left:1450px;top:280px;width:420px;color:{C["t2"]};line-height:1.6"><b style="color:{C["t1"]};font-weight:600">Shell rules</b><br>'
             f'Home opens with no project; recent projects keep the last-opened first and the selected row uses the standard edge.<br>'
             f'The one orange fill on each screen is the main action: New project, Save, Restart to update.<br>'
             f'The update toast never blocks: Later hides it until the next launch. Without a network it never appears.<br>'
             f'The Save dialog names the file, says what is lost, and puts the safe choice (Cancel, Save) at the right.</div>')
    sw_ += notes.replace('left:1450px','left:1160px').replace('top:280px','top:316px').replace('width:420px','width:700px') + ''
    return 'Shell', W, H, shell('Shell: Home, module tabs, File menu, dialog, updater', homebox + sw_ + fm + tt + dlg, sub='Forest jam')

# ---------- 2. ADAPTIVE ----------
def mini(w, h, mode, kind):
    s = .25
    def box(l, t, ww, hh, bg, extra=''): return f'<div style="position:absolute;left:{l}px;top:{t}px;width:{ww}px;height:{hh}px;background:{bg};{extra}"></div>'
    o = box(0, 0, w, 9, C['gap']) + box(0, 9, w, 9, C['head'])
    body = 18
    ph = h - body - 6
    lw = {'wide': 0.16 * w, 'laptop': 12, 'narrow': 12}[mode]
    rw = {'wide': 0.20 * w, 'laptop': 0.22 * w, 'narrow': 12}[mode]
    o += box(0, 18, w, h - 18, C['gap'])
    o += box(0, body, lw, ph, C['dock'])
    x0 = lw + 1
    ww_ = w - lw - rw - 2
    o += box(x0, body, ww_, ph, C['bg'])
    if kind == 'board':
        n = 4 if mode == 'wide' else 3 if mode == 'laptop' else 2
        cw = (ww_ - 6 * (n + 1)) / n
        for i in range(n):
            o += box(x0 + 6 + i * (cw + 6), body + 6, cw, 6, C['t3'])
            for j in range(3 - (i % 2)): o += box(x0 + 6 + i * (cw + 6), body + 16 + j * 20, cw, 16, C['ctl'], 'border-radius:2px')
    else:
        o += box(x0 + 8, body + 8, ww_ - 16, ph - 16, '#171210', 'border-radius:3px')
        o += box(x0 + ww_ * .35, body + ph * .3, ww_ * .25, ph * .4, C['g7'], 'opacity:.6;border-radius:3px')
    rx = x0 + ww_ + 1
    if mode == 'wide':
        o += box(rx, body, rw, ph * .5 - 1, C['dock']) + box(rx, body + ph * .5 + 1, rw, ph * .5 - 1, C['dock'])
    elif mode == 'laptop':
        o += box(rx, body, rw, ph, C['dock']) + box(rx + 3, body + 3, rw * .3, 3, C['ember']) + box(rx + rw * .4, body + 3, rw * .3, 3, C['t3'])
    else:
        o += box(rx, body, rw, ph, C['dock'])
        for k in range(5): o += box(rx + 3, body + 6 + k * 14, 6, 6, [C['g3'], C['g2'], C['g6'], C['g4'], C['t3']][k], 'border-radius:2px')
    if mode != 'wide':
        for k in range(5): o += box(3, body + 6 + k * 14, 6, 6, [C['g2'], C['g3'], C['g6'], C['g4'], C['t3']][k], 'border-radius:2px')
    # module bar actions
    o += box(w - 24, 11, 18, 5, C['fill'], 'border-radius:2px')
    acts = {'wide': 4, 'laptop': 2, 'narrow': 0}[mode]
    for k in range(acts): o += box(w - 34 - k * 10, 12, 7, 4, C['t3'], 'border-radius:2px')
    if mode != 'wide': o += box(w - 34 - acts * 10, 11, 7, 6, C['t2'], 'border-radius:2px')
    return f'<div style="position:relative;width:{w}px;height:{h}px;border-radius:4px;box-shadow:0 0 0 1px {C["line"]};overflow:hidden">{o}</div>'
def board_adaptive():
    sizes = [('Wide', 'wide', 1920, '1600 px and up'), ('Laptop', 'laptop', 1366, '1200 to 1600 px'), ('Narrow', 'narrow', 900, 'under 1200 px')]
    rows = ''
    for kind, kn in [('grid', 'Board'), ('model', 'Model')]:
        cells = ''
        for lab_, m, wpx, rng in sizes:
            mw = int(wpx * .3); mh = 380
            work = {'wide': 66, 'laptop': 74, 'narrow': 88}[m]
            cells += (f'<div style="display:flex;flex-direction:column;gap:8px;align-items:flex-start;width:{mw}px;flex:none;"><div class="row" style="gap:8px;white-space:nowrap"><b style="font-weight:600">{lab_}</b><span class="mut">{wpx} px · {rng}</span></div>{mini(mw, mh, m, kind)}'
                      f'<span class="sm mut">Work area {work}% of the width</span></div>')
        rows += f'<div style="background:{C["dock"]};border-radius:6px;padding:14px 18px"><div class="row" style="gap:8px;margin-bottom:10px">{ic("board" if kind == "board" else "box", C["g3"] if kind == "board" else C["g7"], 16)}<b style="font-weight:600">{kn}</b></div><div style="display:flex;gap:28px;align-items:flex-start">{cells}</div></div>'
    rules = [('1', 'Right docks fold into one dock with a tab strip', 'Panels stack in tabs; the active tab keeps the ember underline.', 'g6', 'sliders'),
             ('2', 'Left dock shrinks to an icon strip', 'Icons keep their group colour; a click opens the panel as a floating card, pin to dock it.', 'g2', 'grid'),
             ('3', 'Module bar actions move into ⋯', 'Order they leave: secondary tools, then the file menus. The one main action never moves.', 'ember', 'more'),
             ('4', 'The work area never drops below 60% of the width', 'If it would, the dock closes to an icon strip first. Tab hides every panel.', 'g4', 'fit')]
    rl = ''.join(f'<div class="row" style="gap:12px;align-items:flex-start;padding:10px 0;border-bottom:1px solid {C["line"]}"><span style="width:22px;height:22px;border-radius:11px;background:{C["ctl"]};display:flex;align-items:center;justify-content:center;font-weight:600;color:{C[c]}">{n}</span><div style="flex:1;line-height:1.45"><b style="font-weight:600">{t}</b><div class="mut">{d}</div></div>{ic(i, C[c], 16)}</div>' for n, t, d, c, i in rules)
    side = (f'<div style="width:360px;flex:none;background:{C["dock"]};border-radius:6px;padding:14px 18px;display:flex;flex-direction:column"><b style="font-weight:600;color:{C["t2"]}">What collapses first</b>{rl}'
            f'<div style="margin-top:14px;line-height:1.55;color:{C["t2"]}"><b style="color:{C["t1"]};font-weight:600">Also</b><br>Nothing resizes by itself while you work: layout changes only when the window crosses a size.<br>The layout choice in Settings can force Wide, Laptop or Narrow.<br>Minimum window: 800 x 560 px.</div></div>')
    return 'Adaptive', W, H, shell('Adaptive layout rules for every module', f'<div style="position:absolute;left:24px;top:0;right:24px;display:flex;gap:16px"><div style="flex:1;display:flex;flex-direction:column;gap:16px">{rows}</div>{side}</div>', sub='Shown with Board and Model; same rules for all modules')

# ---------- 3. STATES ----------
def spanel(title, icn, gc, body, foot=None, h=470):
    return (f'<div style="width:604px;height:{h}px;display:flex;flex-direction:column;gap:6px"><div class="row" style="gap:8px;padding-left:4px">{ic(icn, C[gc], 15)}<b style="font-weight:600;color:{C["t2"]}">{title}</b></div>'
            f'<div style="flex:1;background:{C["dock"]};border-radius:6px;display:flex;flex-direction:column;overflow:hidden">{body}</div></div>')
def center(icon, gc, head, sub, acts='', extra=''):
    return (f'<div style="flex:1;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:12px;text-align:center;padding:0 40px">'
            f'<span style="width:56px;height:56px;border-radius:28px;background:{C["field"]};display:flex;align-items:center;justify-content:center">{ic(icon, C[gc], 26)}</span>'
            f'<b style="font-size:14px;font-weight:600">{head}</b><span style="color:{C["t3"]};line-height:1.5;max-width:380px">{sub}</span><div class="row" style="gap:8px">{acts}</div>{extra}</div>')
def hdr(t, r=''): return f'<div class="row" style="height:28px;padding:0 8px;background:{C["head"]};border-bottom:1px solid {C["line"]}"><b style="font-weight:500;color:{C["t2"]};flex:1">{t}</b>{r}</div>'
def board_states():
    empty = hdr('Cards', ibtn('plus', 'Add card', C['ok'], s=24, isz=14)) + center('board', 'g3', 'No cards yet', 'Cards track what the forest jam still needs. Make the first one and drag it between columns.', btn('Add card', 'plus', main=True))
    drop = (f'<div style="flex:1;margin:12px;border-radius:6px;box-shadow:inset 0 0 0 1px {C["t3"]};background-image:repeating-linear-gradient(45deg,transparent 0 10px,rgba(255,255,255,.015) 10px 20px);display:flex">'
            + center('image', 'g2', 'Drop pictures here', 'PNG, JPG or WebP. They land in the project’s art folder and appear in Paint and Level.', btn('Choose files…', 'folder') + btn('New canvas', 'plus'), f'<span class="sm mut">Drop zone: striped on purpose</span>') + '</div>')
    sk = lambda w: f'<div style="height:10px;border-radius:5px;background:{C["ctl"]};width:{w}%"></div>'
    srows = ''.join(f'<div class="row" style="height:36px;padding:0 12px;gap:12px"><span style="width:22px;height:22px;border-radius:4px;background:{C["ctl"]}"></span>{sk(w)}<span style="flex:1"></span>{sk(10)}</div>' for w in [48, 62, 40, 55, 36, 58, 44, 66, 38, 52, 46, 60])
    load = (hdr('Assets') + f'<div style="padding:10px 12px"><div class="row" style="gap:8px"><span class="lbl">Reading project</span><span class="sm mut" style="flex:1">212 of 340 files</span>{btn("Cancel", h=22)}</div><div style="margin-top:8px;height:4px;border-radius:2px;background:{C["field"]}"><div style="width:62%;height:100%;border-radius:2px;background:{C["t2"]}"></div></div></div>' + srows)
    err = hdr('Export') + center('warn', 'danger', 'Export did not finish', 'The folder is read-only or full. Nothing was changed in your project.', btn('Try again', 'sync', main=True) + btn('Choose another folder…', 'folder'), f'<div style="width:420px;text-align:left;border-radius:6px;background:{C["field"]};padding:8px 10px;font:11px/1.5 ui-monospace,monospace;color:{C["t3"]}"><div class="row" style="gap:6px;margin-bottom:2px;color:{C["t2"]};font:600 11px Inter">{ic("chev", C["t3"], 12)}Details</div>EACCES: permission denied<br>~/Games/forest-jam/export/fox.png</div>')
    off = (hdr('Updates and downloads') + center('wifioff', 't2', 'Online extras are off', 'No network. Updates, downloads and GitHub wait; everything else in Kiln works as usual.', btn('Check again', 'sync'), f'<span class="row sm mut" style="gap:6px">{ic("check", C["ok"], 13)}Saving, exporting and the game preview are not affected</span>'))
    miss = (hdr('Tiles') + center('link', 'g1', 'fox_run.png was moved or deleted', 'Level uses it in 3 places. Find it to keep the links, or leave them blank.', btn('Find file…', 'folder', main=True) + btn('Leave blank'), f'<span class="sm mut">Last seen at art/characters/fox_run.png</span>'))
    cells = [spanel('Empty list', 'board', 'g3', empty), spanel('Empty canvas', 'image', 'g2', drop), spanel('Loading', 'sync', 'g6', load), spanel('Error', 'warn', 'danger', err), spanel('Offline', 'wifioff', 't2', off), spanel('Missing file', 'link', 'g1', miss)]
    grid = f'<div style="position:absolute;left:24px;top:0;display:grid;grid-template-columns:repeat(3,604px);gap:20px 24px">{"".join(cells)}</div>'
    rule = f'<div style="position:absolute;left:24px;right:24px;top:1000px;color:{C["t3"]}" class="sm">Every state says what happened, gives one clear action (orange only when it is the main way forward), never blocks the rest of Kiln, and keeps the user’s data safe.</div>'
    return 'States', W, H, shell('Empty, loading and error states', grid + rule, sub="Forest jam")

# ---------- 4. ACCESS ----------
def lum(h):
    h = h.lstrip('#'); r = [int(h[i:i+2], 16) / 255 for i in (0, 2, 4)]
    r = [x / 12.92 if x <= .03928 else ((x + .055) / 1.055) ** 2.4 for x in r]
    return .2126 * r[0] + .7152 * r[1] + .0722 * r[2]
def ratio(a, b):
    la, lb = sorted([lum(a), lum(b)], reverse=True); return (la + .05) / (lb + .05)
def board_access():
    fgs = [('Primary text', 't1'), ('Secondary text', 't2'), ('Muted text, units', 't3'), ('Ember (active)', 'ember'), ('Success', 'ok'), ('Danger', 'danger'), ('Group: Art', 'g2'), ('Group: Planning', 'g3'), ('Group: Levels', 'g4'), ('Group: Writing', 'g1')]
    bgs = [('Panel', 'dock'), ('Header', 'head'), ('Field', 'field'), ('Selected', 'sel')]
    th = f'<div class="row" style="height:30px;border-bottom:1px solid {C["line"]}"><span style="width:200px;padding-left:12px" class="mut">Role</span>' + ''.join(f'<span style="width:100px" class="mut">{n}</span>' for n, _ in bgs) + f'<span style="width:260px" class="mut">Result</span></div>'
    tr = ''
    for n, k in fgs:
        cells = ''; worst = 99
        for bn, bk in bgs:
            fc = '#ff9390' if (k == 'danger' and bk == 'sel') else C[k]  # lighter danger on selected rows keeps AA
            r = ratio(fc, C[bk]); worst = min(worst, r)
            cells += f'<span style="width:100px;display:flex;align-items:center;gap:6px"><span style="width:14px;height:14px;border-radius:3px;background:{C[bk]};box-shadow:inset 0 0 0 1px {C["line"]};color:{fc};font:600 9px Inter;display:flex;align-items:center;justify-content:center">A</span>{r:.1f}:1</span>'
        res = 'Passes AAA' if worst >= 7 else 'Passes AA' if worst >= 4.5 else 'Large text, icons' if worst >= 3 else 'Decoration only'
        rc = C['ok'] if worst >= 4.5 else C['t2']
        tr += f'<div class="row" style="height:32px;border-bottom:1px solid {C["line"]}"><span style="width:200px;padding-left:12px;color:{C[k]}">{n}</span>{cells}<span style="width:260px;color:{rc}">{res}</span></div>'
    table = (f'<div style="width:1180px;background:{C["dock"]};border-radius:6px"><div class="row" style="height:34px;padding:0 12px"><b style="font-weight:600;color:{C["t2"]}">Contrast of text roles on panel colours</b><span style="flex:1"></span><span class="sm mut">WCAG 2.1 · text needs 4.5:1, icons and large text 3:1</span></div>{th}{tr}'
             f'<div style="padding:10px 12px;color:{C["t3"]};line-height:1.5" class="sm">Muted text is never the only way to tell states apart: every state also changes an icon, a label or an edge.</div></div>')
    def sample(sc):
        z = lambda v: round(v * sc)
        rows = ''.join(f'<div class="row" style="height:{z(32)}px;padding:0 {z(8)}px;gap:{z(8)}px;{selrow(i == 0)}">{ic("board", C["g3"], z(14))}<span style="flex:1;font-size:{12*sc:.1f}px">{t}</span><span class="mut" style="font-size:{11*sc:.1f}px">{k}</span></div>' for i, (t, k) in enumerate([('Parallax layers', 'In progress'), ('Fox run cycle', 'To do')]))
        return (f'<div style="width:{z(200)}px;background:{C["dock"]};border-radius:6px;overflow:hidden"><div class="row" style="height:{z(28)}px;padding:0 {z(8)}px;background:{C["head"]};font-size:{12*sc:.1f}px;gap:{z(6)}px">{ic("board", C["g3"], z(13))}Cards</div>{rows}'
                f'<div class="row" style="padding:{z(8)}px;gap:{z(6)}px"><span style="height:{z(26)}px;padding:0 {z(12)}px;border-radius:4px;background:{C["fill"]};color:#fff;font-weight:600;display:flex;align-items:center;font-size:{12*sc:.1f}px">Add card</span></div></div>')
    scales = ''.join(f'<div style="display:flex;flex-direction:column;gap:8px"><b style="font-weight:600">{int(s*100)}%</b>{sample(s)}</div>' for s in (1, 1.25, 1.5))
    scalep = (f'<div style="background:{C["dock"]};border-radius:6px;padding:14px 18px"><div class="row"><b style="font-weight:600;color:{C["t2"]};flex:1">UI scale 90 to 150%</b><span class="sm mut">Settings › Interface</span></div>'
              f'<div style="display:flex;gap:20px;align-items:flex-start;margin-top:12px">{scales}</div><div class="sm mut" style="margin-top:10px;line-height:1.5">Row heights, icons and hit areas scale together; layout switches (Adaptive) use the scaled width, so 150% on a laptop behaves like Narrow.</div></div>')
    ring = f'box-shadow:0 0 0 2px {C["dock"]},0 0 0 4px {C["t2"]};'
    focus = (f'<div style="background:{C["dock"]};border-radius:6px;padding:14px 18px"><b style="font-weight:600;color:{C["t2"]}">Keyboard focus</b><div class="sm mut" style="margin:2px 0 14px">A 2 px ring in the secondary text colour with a 2 px gap; never ember, so it does not mean “active”.</div>'
             f'<div style="display:grid;grid-template-columns:150px 1fr;gap:16px 12px;align-items:center">'
             f'<span class="mut">Button</span><div class="row">{btn("Add card", "plus", extra=ring)}</div>'
             f'<span class="mut">List row</span><div class="row" style="height:32px;padding:0 8px;gap:8px;width:300px;border-radius:4px;{ring}">{ic("board", C["g3"], 14)}<span>Fox run cycle</span></div>'
             f'<span class="mut">Field</span><div class="pill" style="height:26px;width:300px;{ring}">Forest jam</div>'
             f'<span class="mut">Tab</span><div class="row" style="gap:0"><button class="tab on" style="{ring}border-radius:3px">{ic("board", C["g3"], 13)}Cards</button><button class="tab">{ic("history", C["t3"], 13)}History</button></div></div>'
             f'<div style="margin-top:16px;line-height:1.55;color:{C["t2"]}"><b style="color:{C["t1"]};font-weight:600">Tab order</b><br>Module bar, left dock, work area, right docks, status bar. Inside a dock: tabs, then body, then footer. F6 jumps between these areas; Esc leaves a popover or field; arrows move in lists and tabs.</div></div>')
    body = f'<div style="position:absolute;left:24px;top:0;right:24px;display:flex;gap:16px"><div style="display:flex;flex-direction:column;gap:16px">{table}{focus}</div><div style="flex:1;min-width:0">{scalep}</div></div>'
    return 'Access', W, H, shell('Accessibility: contrast, UI scale, keyboard focus', body, sub='Ratios computed from the Kiln palette')


def heat_pattern(w=1920, h=1080):
    import math, random
    r = random.Random(11); o = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" style="position:absolute;left:0;top:0;pointer-events:none"><g fill="none" stroke="#ff7a2e" stroke-width="1.3" opacity=".2">']
    for k in range(9):
        y0 = 120 + k * 110; a = 40 + r.random() * 50; ph = r.random() * 6; f = 0.0035 + r.random() * 0.003
        pts = ' '.join(f'{"M" if x == 0 else "L"}{x},{y0 + a * math.sin(x * f + ph) + a * 0.5 * math.sin(x * f * 2.7 + ph * 2):.0f}' for x in range(0, w + 40, 40))
        o.append(f'<path d="{pts}"/>')
    o.append('</g><g fill="#ff9a4e">')
    for _ in range(26):
        o.append(f'<circle cx="{r.randint(20, w - 20)}" cy="{r.randint(60, h - 20)}" r="{r.choice([1, 1.5, 2])}" opacity="{r.choice([.25, .4, .55])}"/>')
    o.append('</g></svg>')
    return ''.join(o)
def board_home():
    bar = shell_bar(1920, 'Home', [('Home', C['ember']), ('Paint', C['g8']), ('Ref', C['g6'])])
    return 'Home', W, H, f'<div class="k" style="width:{W}px;height:{H}px;background:linear-gradient(rgba(13,10,9,.86),rgba(13,10,9,.9)),url({BLOB}) center/cover;display:flex;flex-direction:column;overflow:hidden">{bar}<div style="flex:1;min-height:0;overflow:hidden;display:flex;justify-content:center;position:relative">{heat_pattern()}<div style="width:1500px;display:flex;position:relative">{home()}</div></div></div>'
BOARDS_M = [('M-Home.dc.html', board_home), ('M-Shell.dc.html', board_shell), ('M-Adaptive.dc.html', board_adaptive), ('M-States.dc.html', board_states), ('M-Access.dc.html', board_access)]
