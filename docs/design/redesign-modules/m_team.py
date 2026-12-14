# Module boards: Team, Git Tracker, Settings (Kiln preferences) in the Paint redesign's design system.
from ui import *

P.update({
 'board': 'M4 4h16v16H4zM9 4v16M15 4v16M6 8h1M12 8h1M18 8h1',
 'branch': 'M7 4v12M7 16a3 3 0 100 .01M17 8a3 3 0 100 .01M17 11c0 4-4 4-10 5',
 'commit': 'M12 9a3 3 0 110 6 3 3 0 010-6zM3 12h6M15 12h6',
 'github': 'M9 19c-4 1-4-2-6-2M15 21v-3c0-1 .2-1.800-.5-2.500 3-.3 6-1.500 6-6.500 0-1.300-.5-2.400-1.300-3.300.3-.8.3-2.200-.2-3.200 0 0-1.100-.3-3.500 1.300a12 12 0 00-6 0C5.100 2.200 4 2.500 4 2.500c-.5 1-.5 2.400-.2 3.200A5 5 0 002.500 9c0 5 3 6.200 6 6.500-.6.600-.6 1.200-.5 2.500v3',
 'check': 'M5 12l5 5 9-10',
 'arrowup': 'M12 20V5M6 11l6-6 6 6', 'arrowdown': 'M12 4v15M6 13l6 6 6-6',
 'file': 'M6 3h8l4 4v14H6zM14 3v4h4',
 'link': 'M10 14a4 4 0 005.700 0l3-3a4 4 0 00-5.700-5.700l-1 1M14 10a4 4 0 00-5.700 0l-3 3a4 4 0 005.700 5.700l1-1',
 'mail': 'M3 6h18v12H3zM3 7l9 7 9-7',
 'note': 'M5 4h14v16H5zM8 9h8M8 13h8M8 17h5',
 'volume': 'M4 9h4l5-4v14l-5-4H4zM16 9a4 4 0 010 6M18.500 6.500a8 8 0 010 11',
 'download': 'M12 3v12M7 10l5 5 5-5M4 20h16',
 'sync': 'M20 11a8 8 0 00-14-4M4 4v4h4M4 13a8 8 0 0014 4M20 20v-4h-4',
 'box': 'M3 8l9-5 9 5v8l-9 5-9-5zM3 8l9 5 9-5M12 13v8',
 'tag': 'M3 12V4h8l10 10-8 8zM8 8h.01',
 'issue': 'M12 3a9 9 0 110 18 9 9 0 010-18zM12 8v5M12 16h.01',
 'pr': 'M6 4a2 2 0 100 .01M6 8v8M6 20a2 2 0 100 .01M18 20a2 2 0 100 .01M18 16V9a3 3 0 00-3-3h-3M14 3l-2 3 2 3',
 'terminal': 'M4 5h16v14H4zM8 10l3 2-3 2M13 15h3',
 'ext': 'M14 4h6v6M20 4l-9 9M18 14v6H4V6h6',
 'globe': 'M12 3a9 9 0 110 18 9 9 0 010-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18',
 'image': 'M4 5h16v14H4zM4 15l5-5 4 4 2-2 5 5M15 8.500h.01',
 'sound': 'M3 12h2M7 8v8M11 5v14M15 8v8M19 10v4',
 'code': 'M8 7l-5 5 5 5M16 7l5 5-5 5M14 4l-4 16',
 'cloud': 'M7 18a4 4 0 010-8 5 5 0 019.500-1A3.500 3.500 0 0117 18z',
 'warn': 'M12 4l9 16H3zM12 10v4M12 17h.01',
 'sun': 'M12 8a4 4 0 110 8 4 4 0 010-8zM12 2v2M12 20v2M2 12h2M20 12h2',
 'type': 'M4 19l6-14 6 14M6.500 14h7M18 8v11M18 8h3',
 'blender': 'M8 14h8l1 6H7zM12 4v10M8 8h8',
})

W, H = 1920, 1080
def vs(): return f'<div style="width:3px;flex:none;background:{C["gap"]}"></div>'
def sw(c, s=16): return f'<span class="sw" style="width:{s}px;height:{s}px;background:{c}"></span>'
def txt(t, col=None, sm=False, fl=False):
    return f'<span style="{"flex:1;" if fl else ""}overflow:hidden;white-space:nowrap;text-overflow:ellipsis;{"color:%s;" % col if col else ""}{"font-size:11px;" if sm else ""}">{t}</span>'
def selrow(sel): return f'background:{C["sel"]};box-shadow:inset 2px 0 {C["t2"]};' if sel else ''
def btn(label, icon=None, col=None, main=False, h=26, w=None, extra=''):
    bg = C['fill'] if main else C['ctl']
    ww = f'width:{w}px;justify-content:center;' if w else ''
    return (f'<button class="row" style="height:{h}px;padding:0 12px;border-radius:4px;background:{bg};{"color:#fff;font-weight:600;" if main else ""}gap:6px;white-space:nowrap;{ww}{extra}">'
            f'{ic(icon, "#fff" if main else (col or C["t2"]), 14) if icon else ""}{label}</button>')
def chk(label, on):
    box = f'<span style="width:14px;height:14px;border-radius:3px;display:inline-flex;align-items:center;justify-content:center;{"background:%s" % C["hov"] if on else ""};box-shadow:inset 0 0 0 1px {C["t2"] if on else C["t3"]}">' + ('<svg width=10 height=10 viewBox="0 0 24 24" fill=none stroke="#f3ebe4" stroke-width=4><path d="M5 12l5 5 9-10"/></svg>' if on else '') + '</span>'
    return f'<span class="row" style="gap:6px;flex:none">{box}{"<span class=lbl>%s</span>" % label if label else ""}</span>'
def chip(t, on=False): return f'<span class="pill" style="height:22px;padding:0 8px;{"background:%s;color:%s" % (C["sel"], C["t1"]) if on else ""}">{t}</span>'
def search(ph, w=None): return f'<div class="pill" style="height:24px;{"width:%dpx" % w if w else "flex:1"}">{ic("search", C["t3"], 13)}<span class="mut">{ph}</span></div>'
def lab(t): return f'<span class="lbl" style="width:84px;flex:none">{t}</span>'
def inp(v, w=None, icon=None, mut=False):
    return f'<div class="pill" style="height:26px;{"flex:1;" if not w else "width:%dpx;" % w}min-width:0;gap:6px">{ic(icon, C["t3"], 13) if icon else ""}<span style="{"color:%s" % C["t3"] if mut else ""}">{v}</span></div>'
def frow(l, inner): return f'<div class="row" style="min-height:30px;gap:8px">{lab(l)}{inner}</div>'
def avatar(name, c, s=24):
    return f'<span style="width:{s}px;height:{s}px;border-radius:50%;background:{c};color:#1a1210;font:600 {11 if s<30 else 15}px Inter;display:inline-flex;align-items:center;justify-content:center;flex:none">{name[:2]}</span>'
def sect(t, right=''): return f'<div class="row" style="height:30px;padding:0 8px;gap:8px"><b style="font-weight:600;color:{C["t2"]};flex:1">{t}</b>{right}</div>'
def hr(): return f'<div style="height:1px;background:{C["line"]};margin:4px 0"></div>'

def module_bar2(doc, doc_icon, gcol, extra_tabs=(), left_extra='', right='', main=None):
    docs = (f'<div class="row" style="height:34px;gap:2px;align-items:flex-end"><div class="row" style="height:35px;margin-bottom:-1px;padding:0 10px;background:{C["dock"]};border-radius:6px 6px 0 0;gap:8px">'
            f'{ic(doc_icon, C[gcol], 13)}<span>{doc}</span></div>' + ''.join(f'<div class="row" style="height:34px;padding:0 10px;color:{C["t3"]};gap:8px">{ic(i, C["t3"], 13)}<span>{t}</span></div>' for i, t in extra_tabs) + '</div>')
    m = (f'<button class="row" style="height:26px;padding:0 12px;border-radius:4px;background:{C["fill"]};color:#fff;font-weight:600;gap:6px">{ic(main[0], "#fff", 14)}{main[1]}</button>') if main else ''
    return (f'<div class="row" style="height:34px;padding:0 8px 0 4px;background:{C["head"]};border-bottom:1px solid {C["line"]};gap:2px;align-items:flex-end">{docs}{left_extra}'
            f'<span style="flex:1"></span><div class="row" style="height:34px;gap:4px">{right}{m}</div></div>')

def sbar(left, right):
    sep = '<span class="sep"></span>'
    return (f'<div class="row sm" style="height:24px;padding:0 8px;background:{C["head"]};border-top:1px solid {C["gap"]};color:{C["t3"]};gap:10px">'
            + sep.join(left) + f'<span style="flex:1"></span>{right}</div>')

def root(active, mods, bar, content, status):
    return (f'<div class="k" style="width:{W}px;height:{H}px;display:flex;flex-direction:column;background:{C["bg"]};overflow:hidden">'
            + shell_bar(W, active, mods) + bar + f'<div style="flex:1;min-height:0;display:flex;background:{C["gap"]}">{content}</div>' + status + '</div>')

def col(inner, w=None, flex=None):
    return f'<div style="{"width:%dpx;" % w if w else ""}{"flex:%s;" % flex if flex else ""}min-width:0;display:flex;flex-direction:column;gap:3px">{inner}</div>'

MODS = [('Team', C['g8']), ('Git Tracker', C['g4']), ('Board', C['g3']), ('Paint', C['g2'])]

# ---------------- TEAM ----------------
PEOPLE = [('Mira Lindqvist', 'Art', 'g2', True, 4), ('Tobi Haru', 'Code', 'g6', False, 4), ('Juno Park', 'Sound', 'g5', False, 3),
          ('Pip Okafor', 'Writing', 'g7', False, 3), ('Sol Brandt', 'Levels', 'g4', False, 3), ('Ada Reyes', 'Testing', 'g8', False, 4)]

def people_panel():
    rows = ''
    for i, (n, r, c, me, k) in enumerate(PEOPLE):
        sel = i == 0
        rows += (f'<div class="row" style="height:36px;padding:0 8px;gap:10px;{selrow(sel)}">{avatar(n, C[c], 24)}'
                 f'<div style="flex:1;min-width:0;display:flex;flex-direction:column;line-height:1.25"><span style="{"" if sel else "color:%s" % C["t2"]}">{n}{"  <span class=mut style=font-size:11px>you</span>" if me else ""}</span><span class="sm mut">{r}</span></div>'
                 f'<span class="row sm" style="gap:4px;color:{C["t3"]}">{ic("board", C["g3"], 12)}{k}</span></div>')
    top = f'<div class="row" style="padding:6px 8px;gap:6px">{search("Search people")}{ibtn("plus", "Add person", C["ok"], s=24, isz=14)}</div>'
    return top + f'<div style="border-top:1px solid {C["line"]};flex:1;overflow:hidden">{rows}</div>'

def team_detail():
    n = PEOPLE[0]
    head = (f'<div class="row" style="padding:16px 16px 12px;gap:16px">{avatar("Mira", C["g2"], 56)}<div style="flex:1;display:flex;flex-direction:column;gap:2px">'
            f'<span style="font-size:18px;font-weight:600">Mira Lindqvist</span><span class="row mut" style="gap:6px">{ic("brush", C["g2"], 13)}Art · 4 cards · 112 commits</span></div>'
            f'<span class="row" style="height:26px;padding:0 10px;border-radius:13px;background:{C["ctl"]};color:{C["t2"]};gap:6px">{ic("user", C["t2"], 13)}This is me</span></div>')
    form = (f'<div style="padding:0 16px;display:flex;flex-direction:column;gap:6px;max-width:640px">'
            + frow('Name', inp('Mira Lindqvist', icon='user')) + frow('Role', inp('Art', icon='brush'))
            + frow('E-mail', inp('mira@foxjam.example', icon='mail') ) + f'<div class="row" style="padding-left:92px;margin-top:-2px"><span class="sm mut">The address on their commits</span></div>'
            + frow('Colour', f'<div class="row" style="gap:6px">' + ''.join(f'<span style="width:22px;height:22px;border-radius:50%;background:{C[g]};{"box-shadow:0 0 0 2px %s,0 0 0 4px %s" % (C["dock"], C["t2"]) if g == "g2" else ""}"></span>' for g in ['g1', 'g2', 'g3', 'g4', 'g5', 'g6', 'g7', 'g8']) + f'</div>')
            + f'<div class="row" style="padding-left:92px"><span class="sm mut">As you want it on cards</span></div>'
            + frow('Notes', f'<div class="pill" style="flex:1;height:56px;align-items:flex-start;padding-top:6px;white-space:normal;line-height:1.4">Does the fox and the forest backgrounds. Free Tuesdays and Thursdays.</div>') + '</div>')
    cards = [('Fox run cycle, 8 frames', 'To do', 't3'), ('Parallax layers for the dusk forest', 'In progress', 'g2'), ('Mushroom tileset, autumn colours', 'To do', 't3'), ('Fox idle animation', 'Done', 'ok')]
    crow = ''.join(f'<div class="row" style="height:32px;padding:0 8px;gap:10px;border-radius:4px">{ic("board", C["g3"], 14)}<span style="flex:1">{t}</span><span class="pill" style="height:20px;padding:0 8px;background:{C["field"]}"><span style="width:6px;height:6px;border-radius:3px;background:{C[c]}"></span>{s}</span>{ic("ext", C["t3"], 13)}</div>' for t, s, c in cards)
    cardsec = (f'<div style="padding:12px 8px 0">{sect("Cards they own", f"<span class=sm style=color:{C["g6"]};text-decoration:underline>Open in Board</span>")}{crow}</div>')
    gh = (f'<div style="margin:12px 16px 0;padding:10px 12px;border-radius:6px;background:{C["field"]};display:flex;flex-direction:column;gap:8px">'
          f'<div class="row" style="gap:8px">{ic("github", C["g4"], 16)}<b style="font-weight:600;flex:1">Linked to GitHub as mira-l</b><span class="sm" style="color:{C["ok"]}">Commits matched</span></div>'
          f'<div class="row" style="gap:8px">{btn("Use my git name", "user")}{btn("Not me")}<span style="flex:1"></span><span class="sm mut">Uses the name and e-mail your commits already have</span></div></div>')
    foot = f'<div class="row" style="height:32px;padding:0 12px;border-top:1px solid {C["line"]};margin-top:auto;gap:8px">{btn("Remove from the team", "trash", C["danger"], h=24)}<span style="flex:1"></span><span class="sm mut">Cards they own keep their name</span></div>'
    com = ''.join(f'<div class="row" style="height:30px;padding:0 8px;gap:10px">{ic("commit", C["g4"], 14)}<span style="flex:1">{t}</span><span class="sm mut">{d}</span></div>' for t, d in [('Fox run cycle: 8 frames and a landing squash', 'now'), ('Merge art-pass', 'Mon'), ('Fox idle and jump sprites', 'Mon')])
    recent = f'<div style="padding:8px 8px 0">{sect("Recent commits", f"<span class=sm style=color:{C["g6"]};text-decoration:underline>Open in Git Tracker</span>")}{com}</div>'
    wk = ''.join(f'<div style="flex:1;display:flex;flex-direction:column;align-items:center;gap:4px"><span class="sm mut">{d}</span><span style="width:100%;height:22px;border-radius:4px;background:{C["t3"] if on else C["ctl"]};opacity:{1 if on else .6}"></span></div>' for d, on in [('Mon', 1), ('Tue', 0), ('Wed', 1), ('Thu', 0), ('Fri', 1), ('Sat', 0), ('Sun', 0)])
    load = ''.join(f'<div class="row" style="height:26px;padding:0 8px;gap:10px"><span style="width:96px;color:{C["t2"]}">{t}</span><span style="width:{p * 3}px;height:6px;border-radius:3px;background:{C[c]}"></span><span class="sm mut">{n}</span></div>' for t, p, c, n in [('To do', 20, 't3', '2 cards · 8 points'), ('In progress', 10, 'g2', '1 card · 5 points'), ('Done', 10, 'ok', '1 card · 3 points')])
    extra = (f'<div style="padding:12px 8px 0">{sect("Workload")}{load}</div>'
             f'<div style="padding:12px 8px 0">{sect("Usually free", f"<span class=sm mut>Tue and Thu, as in the notes</span>")}<div class="row" style="padding:4px 8px;gap:6px">{wk}</div></div>')
    return head + form + cardsec + extra + recent + gh + f'<div style="flex:1"></div>' + foot

def team_right():
    gh = (f'<div class="row" style="padding:8px;gap:8px;border-bottom:1px solid {C["line"]}">{ic("github", C["g4"], 16)}<div style="flex:1;display:flex;flex-direction:column;line-height:1.3"><span>Connected as mira-l</span><span class="sm mut">Everyone with access to this repository</span></div>{ibtn("sync", "Ask GitHub again", C["t2"], s=24, isz=14)}</div>')
    gp = [('Tobi Haru', 'tobih', 'g6', True), ('Juno Park', 'junopk', 'g5', True), ('Sol Brandt', 'sol-b', 'g4', True), ('Dev Anand', 'devanand', 'g1', False), ('Lena Moss', 'lenamoss', 'g3', False)]
    rows = ''.join(f'<div class="row" style="height:34px;padding:0 8px;gap:10px">{avatar(n, C[c], 22)}<div style="flex:1;display:flex;flex-direction:column;line-height:1.25"><span>{n}</span><span class="sm mut">@{u}</span></div>'
                   + (f'<span class="sm mut row" style="gap:4px">{ic("check", C["ok"], 12)}In team</span>' if inn else btn('Add', 'plus', C['ok'], h=22)) + '</div>' for n, u, c, inn in gp)
    cont = (f'<div style="padding:8px;display:flex;flex-direction:column;gap:8px"><div class="row sm mut">Copies the people you saved before</div>{btn("Bring my earlier list", "download", h=26)}'
            f'<div class="row" style="height:30px;gap:8px">{ic("user", C["t3"], 14)}<span class="mut">Alex Rivera, Sam Chu, 4 more</span></div></div>')
    return (panel([('github', 'GitHub', 'g4')], gh + rows, footer=btn('Add people from GitHub', 'plus', C['ok'], h=22, extra='background:none;') , flex='1 1 0')
            + split() + panel([('user', 'Your contacts', 'g8')], cont, h=180))

def board_team():
    left = col(panel([('user', 'People', 'g8'), ('swatch', 'Roles', 't3')], people_panel(), footer=btn('Add person', 'plus', C['ok'], h=22, extra='background:none;'), flex='1 1 0') , 330)
    mid = col(panel([('user', 'Mira Lindqvist', 'g8')], team_detail(), flex='1 1 0'), flex='1')
    right = col(team_right(), 380)
    bar = module_bar2('Forest jam team', 'user', 'g8', left_extra='', right=ibtn('undo', 'Undo  Ctrl Z', C['t2']) + ibtn('redo', 'Redo  Ctrl Y', C['t3']) + f'<span class="row sm mut" style="gap:5px;margin:0 8px">{ic("dot", C["ok"], 10, 6)}Saved</span>' + ibtn('more', 'More', C['t2']), main=('plus', 'Add person'))
    st = sbar(['6 people', '6 with cards', '3 linked to GitHub'], f'{ic("folder", C["g8"], 12)}<span>Forest jam / team.json</span>')
    return 'Team', W, H, root('Team', MODS, bar, left + vs() + mid + vs() + right, st)

# ---------------- GIT TRACKER ----------------
def stash_rows():
    it = [('Half-done fox rig', 'fox-rig · 2 h ago', '4 files'), ('Try new parallax', 'main · Mon', '2 files')]
    return ''.join(f'<div class="row" style="height:34px;padding:0 8px;gap:8px">{ic("box", C["g4"], 14)}<div style="flex:1;min-width:0;display:flex;flex-direction:column;line-height:1.25"><span>{n}</span><span class="sm mut">{s} · {k}</span></div>{btn("Apply", None, None, h=22)}{ibtn("trash", "Drop this stash", C["danger"], s=22, isz=13)}</div>' for n, s, k in it)

def git_left():
    projs = [('Forest jam', 'main', 'g4', True, '14 changes'), ('Fox sprites pack', 'main', 'g2', False, 'Up to date'), ('Moss tileset', 'art-pass', 'g4', False, '2 to pull'), ('Jam entry 12', 'main', 'g6', False, 'Not a git project'), ('Sound sketches', 'main', 'g5', False, 'Up to date')]
    rows = ''.join(f'<div class="row" style="height:34px;padding:0 8px;gap:10px;{selrow(s)}">{ic("folder", C[c], 15)}<div style="flex:1;min-width:0;display:flex;flex-direction:column;line-height:1.25"><span>{n}</span><span class="sm mut">{b} · {st}</span></div></div>' for n, b, c, s, st in projs)
    top = f'<div class="row" style="padding:6px 8px;gap:6px">{search("Search projects")}{chip("All", True)}{chip("Godot")}</div>'
    br = [('main', True, '3 ahead', 'g4'), ('art-pass', False, '', 't2'), ('level-2', False, '2 behind', 't2'), ('fox-rig', False, '', 't2'), ('origin/title-screen', False, 'remote', 't3')]
    brs = ''.join(f'<div class="row" style="height:30px;padding:0 8px;gap:8px;{selrow(s)}">{ic("branch", C[c], 14)}<span style="flex:1">{n}</span><span class="sm mut">{t}</span>{ic("check", C["ok"], 13) if s else ""}</div>' for n, s, t, c in br)
    return (panel([('folder', 'Projects', 'g4'), ('cloud', 'On GitHub', 't3')], top + f'<div style="border-top:1px solid {C["line"]};flex:1;overflow:hidden">{rows}</div>',
                  footer=ibtn('plus', 'New project from a template', C['ok'], s=26, isz=15) + ibtn('download', 'Clone from GitHub', C['g4'], s=26, isz=15) + '<span style="flex:1"></span>' + ibtn('ext', 'Open folder', C['t2'], s=26, isz=15), flex='1 1 0')
            + split() + panel([('branch', 'Branches', 'g4')], brs, footer=ibtn('plus', 'New branch', C['ok'], s=26, isz=15) + ibtn('merge', 'Merge a branch', C['g4'], s=26, isz=15), h=232)
            + split() + panel([('box', 'Stash', 'g4')], stash_rows(), footer=btn('Stash changes', 'download', h=22) + '<span style="flex:1"></span>' + '<span class="sm mut">2 saved</span>', h=140))

FILES = [('scenes/forest_level.tscn', 'game', 'g7', 'M', True), ('art/fox_run.kpaint', 'brush', 'g2', 'M', True), ('art/backgrounds/dusk_forest_bg.png', 'image', 'g2', 'A', True),
         ('audio/forest_loop.ogg', 'sound', 'g5', 'A', True), ('scripts/fox_controller.gd', 'code', 'g6', 'M', True), ('boards/jam_tasks.kboard', 'board', 'g3', 'M', False), ('project.godot', 'settings', 't2', 'M', False)]

def git_changes():
    stc = {'M': C['g2'], 'A': C['ok'], 'D': C['danger']}
    def rows(fs, on, sel=-1):
        out = ''
        for i, (p, g, c, st) in enumerate(fs):
            d, f = p.rsplit('/', 1) if '/' in p else ('', p)
            out += (f'<div class="row" style="height:30px;padding:0 8px;gap:8px;{selrow(i == sel)}">{chk("", on)}{ic(g, C[c], 14)}<span style="flex:1;min-width:0;overflow:hidden;white-space:nowrap;text-overflow:ellipsis"><span class="mut">{d + "/" if d else ""}</span>{f}</span>'
                    f'<span style="width:16px;text-align:center;font-weight:600;color:{stc[st]}">{st}</span></div>')
        return out
    staged = [('scenes/forest_level.tscn', 'game', 'g7', 'M'), ('art/fox_run.kpaint', 'brush', 'g2', 'M'), ('art/backgrounds/dusk_forest_bg.png', 'image', 'g2', 'A'), ('audio/forest_loop.ogg', 'sound', 'g5', 'A'), ('scripts/fox_controller.gd', 'code', 'g6', 'M')]
    unst = [('boards/jam_tasks.kboard', 'board', 'g3', 'M'), ('project.godot', 'settings', 't2', 'M'), ('art/fox_idle.kpaint', 'brush', 'g2', 'M'), ('art/tiles/mushroom_tileset.png', 'image', 'g2', 'A'), ('story/forest_story.kstory', 'msg', 'g6', 'M'), ('notes/level_1_flow.md', 'note', 'g3', 'M'), ('audio/owl_hoot.ogg', 'sound', 'g5', 'A'), ('art/old_fox_sketch.kpaint', 'brush', 'g2', 'D'), ('scenes/title_screen.tscn', 'game', 'g7', 'M')]
    hd = lambda t, n, act: f'<div class="row" style="height:28px;padding:0 8px;gap:8px;background:{C["head"]}"><b style="font-weight:600;color:{C["t2"]}">{t}</b><span class="pill" style="height:18px;padding:0 6px">{n}</span><span style="flex:1"></span>{btn(act, None, None, h=22)}</div>'
    top = f'<div class="row" style="padding:6px 8px;gap:8px">{search("Filter files")}</div>'
    cm = (f'<div style="padding:8px;display:flex;flex-direction:column;gap:6px;border-top:1px solid {C["line"]}"><div class="pill" style="height:26px">Fox run cycle: 8 frames and a landing squash</div>'
          f'<div class="pill" style="height:54px;align-items:flex-start;padding-top:6px;color:{C["t3"]};white-space:normal">Description (optional)</div>'
          f'<div class="row" style="gap:6px"><span class="sm mut" style="flex:1">5 files · as Mira Lindqvist</span>{btn("Commit 5 files", "commit", h=26)}</div></div>')
    cf = (f'<div class="row" style="height:28px;padding:0 8px;gap:8px;background:{C["head"]};border-top:1px solid {C["line"]}">{ic("warn", C["danger"], 14)}<b style="font-weight:600;color:{C["danger"]}">Merge conflict</b><span class="sm mut">2 files need a choice</span><span style="flex:1"></span>{btn("Abort merge", None, None, h=22)}</div>'
          + ''.join(f'<div class="row" style="height:30px;padding:0 8px;gap:8px">{ic(g, C[c], 14)}<span style="flex:1;min-width:0;overflow:hidden;white-space:nowrap;text-overflow:ellipsis">{p}</span>{btn("Keep mine", None, None, h=22)}{btn("Keep theirs", None, None, h=22)}{btn("Open", "ext", None, h=22)}</div>' for p, g, c in [('scenes/forest_level.tscn', 'game', 'g7'), ('project.godot', 'settings', 't2')]))
    return top + cf + f'<div style="border-top:1px solid {C["line"]};flex:1;overflow:hidden">{hd("Staged", 5, "Unstage all")}{rows(staged, True, 1)}{hd("Unstaged", 9, "Stage all")}{rows(unst, False)}</div>' + cm

def git_diff():
    # Art diff: before/after, then the scene-file text diff below; shows Kiln knows what a file is used for.
    pic = lambda f: f'<div style="flex:none;width:100%;height:260px;border-radius:4px;background:#0a0807 url({BLOB}) center/cover;{f};position:relative"></div>'
    top = (f'<div class="row" style="height:36px;padding:0 12px;gap:8px">{ic("brush", C["g2"], 15)}<b style="font-weight:600">art/fox_run.kpaint</b><span class="pill" style="height:20px">Modified</span><span style="flex:1"></span>'
           f'<span class="row sm mut" style="gap:5px">{ic("game", C["g7"], 13)}Used in <span style="color:{C["g6"]};text-decoration:underline">forest_level.tscn</span> · Fox sprite</span></div>')
    seg_ = f'<div class="row" style="padding:0 12px 8px;gap:8px">{seg([(None, "Side by side"), (None, "Overlay"), (None, "Swipe")], 0)}<span style="flex:1"></span><span class="sm mut">Frames 8 · 64 × 64 px · +2 frames</span></div>'
    imgs = (f'<div class="row" style="padding:0 12px;gap:12px;align-items:stretch"><div style="flex:1;display:flex;flex-direction:column;gap:4px"><span class="sm mut">Before · a3f9c1e</span>{pic("filter:saturate(.6) brightness(.8)")}</div>'
            f'<div style="flex:1;display:flex;flex-direction:column;gap:4px"><span class="sm mut">Now</span>{pic("filter:saturate(1.3) hue-rotate(-10deg)")}</div></div>')
    lines = [('', '@@ forest_level.tscn  [node name="Fox" ...]'), ('-', 'texture = ExtResource("fox_idle.png")'), ('+', 'texture = ExtResource("fox_run.png")'), ('+', 'hframes = 8'), ('', 'position = Vector2(184, 412)'), ('-', 'z_index = 1'), ('+', 'z_index = 2')]
    dl = ''.join(f'<div class="row" style="height:20px;padding:0 12px;gap:10px;font:11px/1 ui-monospace,monospace;{"background:rgba(136,200,104,.10);color:#bfe3a8" if k == "+" else "background:rgba(241,77,76,.10);color:#f1a09f" if k == "-" else "color:%s" % C["t3"]}"><span style="width:10px">{k}</span><span style="white-space:pre">{t}</span></div>' for k, t in lines)
    return top + seg_ + imgs + f'<div style="margin:14px 0 0;border-top:1px solid {C["line"]}"><div class="row" style="height:28px;padding:0 12px;gap:8px">{ic("game", C["g7"], 13)}<b style="font-weight:600;color:{C["t2"]}">scenes/forest_level.tscn</b><span class="sm mut">+3 −2 lines</span></div>{dl}</div>'

def git_right():
    cm = [('Fox run cycle: 8 frames', 'Mira', 'g2', 'now', 'main', True), ('Add forest loop music', 'Juno', 'g5', '2 h', '', False), ('Level 2 collision fixes', 'Sol', 'g4', 'Yesterday', 'level-2', False),
          ('Title screen layout', 'Tobi', 'g6', 'Yesterday', '', False), ('Merge art-pass', 'Mira', 'g2', 'Mon', '', False), ('Fox idle and jump sprites', 'Mira', 'g2', 'Mon', '', False), ('First playable', 'Tobi', 'g6', '12 Dec', 'v0.1', False)]
    rows = ''
    for i, (m, a, c, t, b, cur) in enumerate(cm):
        g = f'<svg width="30" height="32" style="flex:none"><path d="M10 0V32" stroke="{C["g4"]}" stroke-width="2"/>' + ('<path d="M10 16C10 24 22 20 22 32" stroke="#6fc082" stroke-opacity=".5" stroke-width="2" fill="none"/>' if i in (2, 3) else '') + f'<circle cx="10" cy="16" r="4" fill="{C["g4"] if not cur else C["dock"]}" stroke="{C["g4"]}" stroke-width="2"/></svg>'
        tag = f'<span class="pill" style="height:18px;padding:0 6px;font-size:11px;color:{C["g4"]}">{ic("tag" if b.startswith("v") else "branch", C["g4"], 11)}{b}</span>' if b else ''
        rows += f'<div class="row" style="height:32px;padding:0 8px 0 4px;gap:6px">{g}<span style="flex:1;min-width:0;overflow:hidden;white-space:nowrap;text-overflow:ellipsis">{m}</span>{tag}<span class="sm mut" style="width:62px;text-align:right">{t}</span>{avatar(a, C[c], 18)}</div>'
    hist = rows
    rel = (f'<div style="padding:8px;display:flex;flex-direction:column;gap:8px"><div class="row" style="gap:8px">{ic("box", C["g4"], 15)}<span style="flex:1">Windows desktop</span><span class="sm mut">Godot preset</span></div>'
           f'<div class="row" style="gap:8px">{btn("Build", "box", h=26, w=70)}{btn("Push to itch", "arrowup", h=26)}{btn("Zip", "download", h=26)}<span style="flex:1"></span><span class="sm" style="color:{C["ok"]}">Built 14:02</span></div>'
           f'<div class="row sm mut" style="gap:8px">{ic("tag", C["g4"], 13)}<span>Changelog since v0.1: 11 commits</span><span style="flex:1"></span>{ibtn("note", "Copy changelog", C["t2"], s=22, isz=13)}</div></div>')
    return (panel([('history', 'History', 'g4'), ('issue', 'Issues', 't3')], hist, footer=btn('Pull 2', 'arrowdown', h=22, extra='background:none;') + '<span style="flex:1"></span>' + btn('Push 3', 'arrowup', h=22, extra='background:none;'), flex='1 1 0')
            + split() + panel([('box', 'Release', 'g4'), ('github', 'GitHub', 't3')], rel, h=190))

def board_git():
    left = col(git_left(), 300)
    mid = col(panel([('diff' if 'diff' in P else 'file', 'Changes', 'g4'), ('history', 'History', 't3')], git_changes(), flex='1 1 0'), 420)
    ctr = col(panel([('file', 'Diff', 'g4')], git_diff(), flex='1 1 0'), flex='1')
    right = col(git_right(), 420)
    bar = module_bar2('Forest jam', 'folder', 'g4', left_extra=f'<span style="width:12px"></span><button class="pill" style="height:26px;margin-bottom:4px;gap:6px">{ic("branch", C["g4"], 13)}main{ic("chev", C["t3"], 12)}</button>',
                      right=f'<span class="sm mut" style="margin-right:6px">Checked 2 min ago</span>' + ibtn('sync', 'Check for new work', C['t2']) + btn('Pull 2', 'arrowdown', h=26) + ibtn('terminal', 'Open in terminal', C['t2']) + ibtn('more', 'More', C['t2']), main=('arrowup', 'Push 3'))
    st = sbar(['main · 3 ahead, 2 behind', '5 staged, 9 unstaged', 'Signed in to GitHub as mira-l'], f'{ic("cloud", C["g4"], 12)}<span>fox-jam / forest-jam</span>')
    return 'Git Tracker', W, H, root('Git Tracker', MODS, bar, left + vs() + mid + vs() + ctr + vs() + right, st)

# ---------------- SETTINGS ----------------
def sw_row(label, sub, on, icon, c='t2'):
    knob = f'<span style="width:26px;height:14px;border-radius:7px;background:{C["fill"] if on else C["ctl"]};position:relative;flex:none"><span style="position:absolute;top:2px;{"right" if on else "left"}:2px;width:10px;height:10px;border-radius:5px;background:{"#fff" if on else C["t3"]}"></span></span>'
    return f'<div class="row" style="min-height:34px;padding:0 16px;gap:10px">{ic(icon, C[c], 15)}<div style="flex:1;display:flex;flex-direction:column;line-height:1.3"><span>{label}</span><span class="sm mut">{sub}</span></div>{knob}</div>'
def slider(label, val, pct, icon=None, c='t2', unit=''):
    return f'<div class="row" style="height:32px;padding:0 16px;gap:10px">{ic(icon, C[c], 15) if icon else ""}<span class="lbl" style="width:120px;flex:none">{label}</span><div class="bar" style="max-width:300px"><b style="width:{pct}%"></b><span></span><span>{val}</span></div></div>'

def set_nav():
    items = [('sun', 'Look', 'g2', True), ('grid', 'Interface', 'g6', False), ('volume', 'Sound', 'g5', False), ('box', 'Storage', 'g3', False), ('blender', 'Tools and add-ons', 'g7', False), ('code', 'C# for Forge', 'g4', False)]
    rows = ''.join(f'<div class="row" style="height:34px;padding:0 10px;gap:10px;{selrow(s)}">{ic(g, C[c] if s else C["t3"], 16)}<span style="{"" if s else "color:%s" % C["t2"]}">{t}</span></div>' for t, g, c, s in [(a[1], a[0], a[2], a[3]) for a in items])
    return f'<div style="padding:4px 0">{rows}</div>'


def set_solid():
    items = [('sun', 'Colour wheel and sliders'), ('grid', 'Swatches and palettes'), ('image', 'Canvases, viewports and previews'), ('box', 'Thumbnails and layer images'), ('type', 'Text fields and code')]
    rows = ''.join(f'<div class="row" style="height:28px;padding:0 16px;gap:8px">{ic(g, C["g2"], 14)}<span style="flex:1;color:{C["t2"]}">{t}</span><span class="pill" style="height:20px;padding:0 8px;gap:4px">{ic("lock", C["t3"], 11)}Always solid</span></div>' for g, t in items)
    note = f'<div class="row" style="min-height:34px;padding:0 16px"><span class="sm mut">The picture shows only on panel backgrounds and the gaps between panels, behind a warm tint. Anywhere colour or pixels must be exact it is never drawn, so no lines in the colour wheel.</span></div>'
    return sect('Where the picture never shows') + note + rows

def set_main():
    areas = [('HOME', 'Home screen'), ('', 'Forge, UI and Scenes'), ('', 'Writing'), ('', 'Planning'), ('', 'Sound'), ('', 'Art tools'), ('', 'Level and tile editors')]
    def tile(g, on=False):
        return f'<span style="width:72px;height:46px;border-radius:4px;background:{g};flex:none;{"box-shadow:0 0 0 2px %s,0 0 0 3px %s" % (C["dock"], C["ember"]) if on else "box-shadow:inset 0 0 0 1px rgba(255,255,255,.08)"}"></span>'
    pics = (f'<div class="row" style="padding:4px 16px 8px;gap:8px">{tile("linear-gradient(135deg,#1c2b22,#2f4a46)")}{tile("linear-gradient(135deg,#3a1d12,#d9622b)", True)}{tile("linear-gradient(135deg,#1f3b5c,#e9a46a)")}{tile("url(%s) center/cover" % BLOB)}'
            f'<span class="row" style="width:72px;height:46px;border-radius:4px;box-shadow:inset 0 0 0 1px {C["line"]};justify-content:center;">{ic("plus", C["t3"], 16)}</span></div>')
    areas_rows = ''.join(f'<div class="row" style="height:30px;padding:0 16px;gap:8px"><span style="flex:1;color:{C["t2"]}">{t}</span><button class="pill" style="height:22px;min-width:140px;justify-content:space-between">{"Built-in background" if i % 3 else "Random from the ones you choose"}{ic("chev", C["t3"], 12)}</button></div>' for i, (_, t) in enumerate(areas[:5]))
    rand = f'<div class="row" style="min-height:34px;padding:0 16px;gap:8px">{ic("dice", C["g2"], 15)}<span style="flex:1">Random pool</span>{chip("Dusk forest", True)}{chip("Ember", True)}{chip("Brook", False)}{chip("+ pictures")}</div>'
    return (f'<div style="display:flex;gap:24px"><div style="flex:1;min-width:0;padding:16px 0 0">'
            + f'<div style="padding:0 16px 4px;font-size:15px;font-weight:600">Look</div>'
            + sect('Background', f'<span class="sm mut">One switch for the built-in background and your pictures</span>') + sw_row('Show backgrounds', 'Behind panels in every module', True, 'image', 'g2')
            + sw_row('Heat lines', 'The warm line pattern behind panels', True, 'flame', 'g2') + sw_row('Also inside modules', 'Not only on the home screen', True, 'grid', 'g2') + slider('Pattern strength', '40 %', 40, 'sliders', 'g2')
            + sw_row('Ligatures', 'Joined letters in headings', False, 'type', 'g2') + sw_row('Rising sparks', 'A few sparks drift up on the home screen', True, 'flame', 'g2')
            + sect('Colours') + slider('Warmth', '55 %', 55, 'sun', 'g2') + slider('Panel contrast', '60 %', 60, 'sliders', 'g2') + sw_row('Match the system dark mode', 'Follows Windows or your Linux theme', False, 'sun', 'g2') + f'<div class="row" style="min-height:34px;padding:0 16px;gap:10px">{ic("flame", C["g2"], 15)}<span style="flex:1">Motion</span>{seg([(None, "Full"), (None, "Reduced"), (None, "Off")], 0)}</div>'
            + sect('Text') + slider('Text size', '110 %', 46, 'type', 'g2') + sw_row('Bold small labels', 'Easier to read at small sizes', False, 'type', 'g2') + sw_row('Show tooltips', 'Names and shortcuts when you hover', True, 'sliders', 'g2')
            + sect('Panels') + sw_row('Rounded corners', 'On panels, cards and buttons', True, 'grid', 'g2') + sw_row('Compact rows', 'Smaller lists in every module', False, 'grid', 'g2') + slider('Panel gap', '3 px', 30, 'grid', 'g2')
            + '</div><div style="flex:1;min-width:0;padding:44px 0 0">' + sect('Pictures', f'{btn("Add your own pictures", "plus", C["ok"], h=22)}') + pics
            + sect('Background per module') + areas_rows + rand + sw_row('Adult backgrounds', 'Allow pictures marked 18+ in the pool', False, 'eye', 'g2') + slider('Strength', '70 %', 70, 'sliders', 'g2') + set_solid()
            + sect('Window') + sw_row('Start full screen', 'Opens Kiln on the whole screen', False, 'grid', 'g2') + sw_row('Show the status bar', 'Counts and file name along the bottom', True, 'grid', 'g2') + sw_row('Show module tabs', 'Paint, Story, Board and the rest', True, 'grid', 'g2') + slider('Background blur', '20 %', 20, 'image', 'g2')
            + sect('Home screen') + sw_row('Show recent projects', 'Up to 8 projects under the title', True, 'folder', 'g2') + sw_row('Show tips', 'One short tip at a time', False, 'sliders', 'g2')+ '</div></div>')

def set_preview():
    # Live preview of Kiln at the chosen layout and size (QA-0054 behaviour).
    mini = (f'<div style="margin:12px 12px 0;height:200px;border-radius:6px;background:{C["bg"]};box-shadow:0 0 0 1px {C["line"]};display:flex;flex-direction:column;overflow:hidden">'
            f'<div style="height:12px;background:{C["gap"]}"></div><div style="height:10px;background:{C["head"]}"></div><div style="flex:1;display:flex;gap:2px;background:{C["gap"]}"><div style="width:22%;background:{C["dock"]}"></div><div style="flex:1;background:{C["bg"]} url({BLOB}) center/cover;opacity:.9"></div><div style="width:26%;background:{C["dock"]}"></div></div><div style="height:8px;background:{C["head"]}"></div></div>')
    lay = (f'<div style="padding:12px;display:flex;flex-direction:column;gap:10px"><div class="row" style="gap:8px"><span class="lbl" style="width:74px">Layout</span>{seg([(None, "Wide"), (None, "Laptop"), (None, "Narrow")], 1)}</div>'
           f'<div class="row" style="gap:8px"><span class="lbl" style="width:74px">Size</span><div class="bar"><b style="width:46%"></b><span></span><span>110 %</span></div></div>'
           f'<div class="row" style="gap:6px;padding-left:82px">{chip("90")}{chip("100")}{chip("110", True)}{chip("125")}{chip("150")}</div>'
           f'<div class="row" style="gap:8px"><span class="lbl" style="width:74px">Volume</span><div class="bar"><b style="width:70%"></b><span></span><span>70 %</span></div>{ibtn("volume", "Play a test sound  at this volume", C["g5"], s=24)}</div>'
           f'<div class="row" style="gap:8px">{ic("volume", C["t3"], 14)}<span class="lbl" style="flex:1">Mute every sound Kiln plays</span><span style="width:26px;height:14px;border-radius:7px;background:{C["ctl"]};position:relative"><span style="position:absolute;top:2px;left:2px;width:10px;height:10px;border-radius:5px;background:{C["t3"]}"></span></span></div>'
           f'<span class="sm mut">A running game keeps its own volume. The size moves only the preview while you drag, and applies on release.</span></div>')
    return mini + lay

def set_storage():
    items = [('Pictures', 'image', 'g2', 38, '412 MB'), ('Asset library', 'box', 'g3', 12, '128 MB'), ('Converted models', 'box', 'g7', 20, '214 MB'), ('Recovery copies', 'history', 't2', 6, '61 MB'), ('Picture previews', 'image', 't3', 4, '38 MB')]
    rows = ''.join(f'<div class="row" style="height:30px;padding:0 12px;gap:8px">{ic(g, C[c], 14)}<span style="flex:1;color:{C["t2"]}">{t}</span><span style="width:{p * 3}px;height:6px;border-radius:3px;background:{C[c] if c != "t3" else "#4a3a31"}"></span><span class="sm mut" style="width:54px;text-align:right">{s}</span>{ibtn("trash", "Remove", C["t3"], s=22, isz=13)}</div>' for t, g, c, p, s in items)
    return (f'<div class="row" style="height:30px;padding:0 12px;gap:8px">{ic("folder", C["g3"], 14)}<span class="lbl" style="flex:1">Kiln uses 853 MB on this computer</span>{ibtn("sync", "Measure again", C["t2"], s=22, isz=13)}</div>' + rows)

def set_tools():
    r = lambda g, c, t, s, b: f'<div style="padding:8px 12px;display:flex;flex-direction:column;gap:6px"><div class="row" style="gap:10px">{ic(g, C[c], 16)}<div style="flex:1;display:flex;flex-direction:column;line-height:1.3"><span>{t}</span><span class="sm mut">{s}</span></div></div><div class="row" style="gap:6px;padding-left:26px">{b}</div></div>'
    return (r('blender', 'g7', 'Blender', 'Downloaded 4.2 · used to convert models', btn('Remove…', None, None, h=22))
            + r('code', 'g4', 'C# for Forge', 'Not set up. 64-bit Windows and Linux only', btn('Download C#', 'download', C['g4'], h=22) + btn('Install from a file…', None, None, h=22)))

def board_settings():
    mid = col(panel([('sun', 'Look', 'g2'), ('grid', 'Interface', 't3'), ('volume', 'Sound', 't3')], set_main(), flex='1 1 0', footer=btn('Reset the look', 'rotate', h=22, extra='background:none;') + '<span style="flex:1"></span><span class="sm mut" style="padding-right:8px">Changes apply as you make them</span>'), flex='1')
    right = col(panel([('grid', 'Preview', 'g6')], set_preview(), h=470) + split() + panel([('box', 'Storage', 'g3')], set_storage(), h=240) + split() + panel([('blender', 'Tools', 'g7')], set_tools(), flex='1 1 0'), 400)
    bar = module_bar2('Settings', 'settings', 't2', right=f'<span class="row sm mut" style="gap:5px;margin:0 8px">{ic("dot", C["ok"], 10, 6)}Saved</span>' + ibtn('more', 'More', C['t2']) + btn('Done', 'check', h=26))
    st = sbar(['Kiln 0.9 beta', 'Layout: Laptop · 110 %', 'Documents/Kiln'], f'{ic("folder", C["g3"], 12)}<span>Forest jam</span>')
    return 'Settings', W, H, root('Settings', MODS[:3] + [('Settings', C['t2'])], bar, mid + vs() + right, st)

BOARDS_M = [('M-Team.dc.html', board_team), ('M-Git.dc.html', board_git), ('M-Settings.dc.html', board_settings)]
