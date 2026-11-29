import os
HERE = os.path.dirname(os.path.abspath(__file__))
F = "../../../assets/fonts/"

def ic(name, c="#cebdaf", s=14):
    p = {
        "sprite": '<rect x="2" y="2.5" width="12" height="11" rx="2"/><circle cx="6" cy="6.5" r="1.2"/><path d="M3 12l3.5-3.5L9 11l2-2 2.5 2.5"/>',
        "move": '<path d="M8 2v12M2 8h12M8 2L6.5 3.8M8 2l1.5 1.8M8 14l-1.5-1.8M8 14l1.5-1.8M2 8l1.8-1.5M2 8l1.8 1.5M14 8l-1.8-1.5M14 8l-1.8 1.5"/>',
        "brush": '<path d="M13.5 2.5L7 9M6.5 9.5c-2 0-2.5 1.5-2.5 3-.5.7-1.2 1-2 1 1 .8 5.5 1.3 5.5-2.5z"/>',
        "node": '<circle cx="8" cy="8" r="4.5"/>',
        "script": '<path d="M5.5 4.5L2 8l3.500 3.5M10.5 4.500L14 8l-3.500 3.500"/>',
        "search": '<circle cx="7" cy="7" r="4"/><path d="M10 10l3.500 3.500"/>',
        "folder": '<path d="M2 4.5h4l1.500 1.500H14v7H2z"/>',
        "pin": '<path d="M6 2.5h4l-.5 4 2 2.500H4.500l2-2.500zM8 9v4.500"/>',
        "reset": '<path d="M4 6a4.500 4.500 0 1 1-.3 3.600M3.500 2.800V6.300H7"/>',
        "eye": '<path d="M1.500 8S4 3.800 8 3.800 14.500 8 14.500 8 12 12.200 8 12.200 1.500 8 1.500 8z"/><circle cx="8" cy="8" r="1.800"/>',
        "link": '<path d="M7 9l2-2M6.500 11l-1 1a2.500 2.500 0 0 1-3.500-3.500l2-2a2.500 2.500 0 0 1 3.500 0M9.500 5l1-1a2.500 2.500 0 0 1 3.500 3.500l-2 2a2.500 2.500 0 0 1-3.500 0"/>',
    }[name]
    return f'<svg width="{s}" height="{s}" viewBox="0 0 16 16" fill="none" stroke="{c}" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round">{p}</svg>'

SPRITE, MOVE, DRAW, NODE, SCRIPT = "#5cc8e8", "#ff7a2e", "#96d66e", "#b9a79a", "#e8b65e"

def num(v, axis=None, changed=False, unit=""):
    a = f'<i class="ax {axis}">{axis}</i>' if axis else ""
    u = f'<em>{unit}</em>' if unit else ""
    return f'<span class="num{" chg" if changed else ""}">{a}<b>{v}</b>{u}</span>'
def pair(x, y, changed=False, unit=""): return f'<span class="pair">{num(x, "x", changed, unit)}{num(y, "y", changed, unit)}</span>'
def check(on, text="On"): return f'<span class="check{" on" if on else ""}"><span class="box">{"✓" if on else ""}</span>{text}</span>'
def drop(v, extra=""): return f'<span class="drop">{v}<span class="car">▾</span></span>{extra}'
def empty(text="empty"): return f'<span class="slot"><span>&lt;{text}&gt;</span>{ic("folder", "#968277", 13)}<span class="car">▾</span></span>'
def swatch(c="#f6ece0"): return f'<span class="sw" style="background:{c}"></span>'
def row(label, value, changed=False, lvl=0):
    r = f'<span class="rs">{ic("reset", "#ffa65c", 12)}</span>' if changed else '<span class="rs"></span>'
    return f'<div class="row{" is-chg" if changed else ""}"><span class="lab" style="padding-left:{10+lvl*14}px">{label}</span><span class="val">{value}</span>{r}</div>'
def fold(label, open_=False, summary="", changed=False):
    s = f'<span class="sum{" chg" if changed else ""}">{summary}</span>' if summary else ""
    return f'<div class="fold{" open" if open_ else ""}"><span class="tri">{"▾" if open_ else "▸"}</span><span class="fl">{label}</span>{s}</div>'

def header(extra=""):
    return f'''<div class="top"><span class="nav">‹</span><span class="nav off">›</span><span class="who">{ic("sprite", SPRITE)}<b>Player</b><small>Sprite2D</small><span class="car">▾</span></span><span class="nav">⋯</span></div>
<div class="tabs"><span class="tab on">Traits</span><span class="tab">Wiring</span><span class="tab">Groups</span></div>
<div class="search">{ic("search", "#968277")}<span>Filter properties</span><kbd>Ctrl F</kbd></div>{extra}'''

SPRITE_ROWS = row("Texture", empty()) + fold("Offset", True) + row("Centered", check(True), lvl=1) + row("Offset", pair("0", "0", unit="px"), lvl=1) + row("Flip H", check(False), lvl=1) + row("Flip V", check(False), lvl=1) + fold("Animation") + fold("Region")

def ledger():
    band = lambda icon, name, c: f'<div class="band" style="--c:{c}">{ic(icon, c)}<b>{name}</b></div>'
    return header() + band("sprite", "Sprite2D", SPRITE) + SPRITE_ROWS + band("move", "Node2D", MOVE) + fold("Transform", True) + row("Position", pair("128", "64", True, "px"), True, 1) + row("Rotation", num("0.0", unit="°"), lvl=1) + row("Scale", pair("1.0", "1.0"), lvl=1) + row("Skew", num("0.0", unit="°"), lvl=1) + band("brush", "CanvasItem", DRAW) + fold("Visibility") + fold("Ordering") + fold("Texture") + fold("Material") + band("node", "Node", NODE) + fold("Process") + fold("Physics Interpolation") + fold("Auto Translate") + fold("Editor Description") + '<div class="gap"></div>' + row("Script", empty()) + '<div class="addm">+ Add Metadata</div>'

def summaries():
    band = lambda icon, name, c: f'<div class="band slim" style="--c:{c}">{ic(icon, c)}<b>{name}</b></div>'
    return header() + band("sprite", "Sprite2D", SPRITE) + row("Texture", empty()) + fold("Offset", summary="centered · 0, 0") + fold("Animation", summary="frame 0 of 1 × 1") + fold("Region", summary="off") + band("move", "Node2D", MOVE) + fold("Transform", True) + row("Position", pair("128", "64", True, "px"), True, 1) + row("Rotation", num("0.0", unit="°"), lvl=1) + row("Scale", pair("1.0", "1.0"), lvl=1) + row("Skew", num("0.0", unit="°"), lvl=1) + band("brush", "CanvasItem", DRAW) + fold("Visibility", summary="visible · tint " + swatch()) + fold("Ordering", summary="Z 0") + fold("Texture", summary="filter: inherit") + fold("Material", summary="none") + band("node", "Node", NODE) + fold("Process", summary="inherit") + fold("Physics Interpolation", summary="inherit") + fold("Auto Translate", summary="inherit") + fold("Editor Description", summary="empty") + '<div class="gap"></div>' + row("Script", empty()) + '<div class="addm">+ Add Metadata</div><div class="hint"><span class="dot"></span>Orange means you changed it</div>'

def pinned():
    title = lambda t, r="": f'<div class="cap"><b>{t}</b><span>{r}</span></div>'
    quick = title("Pinned", "right-click any property to pin") + '<div class="card">' + f'<div class="texrow"><span class="thumb">drop<br>picture</span><span class="texinfo"><b>Texture</b>{empty()}</span></div>' + row("Position", pair("128", "64", True, "px"), True) + row("Rotation", num("0.0", unit="°")) + row("Scale", pair("1.0", "1.0")) + row("Visible", check(True)) + row("Tint", swatch()) + row("Script", empty()) + '</div>'
    allp = title("Everything", "4 groups") 
    group = lambda icon, name, c, items: f'<div class="band slim" style="--c:{c}">{ic(icon, c)}<b>{name}</b></div>' + "".join(fold(i) for i in items)
    return header() + quick + allp + group("sprite", "Sprite2D", SPRITE, ["Offset", "Animation", "Region"]) + group("move", "Node2D", MOVE, ["Transform"]) + group("brush", "CanvasItem", DRAW, ["Visibility", "Ordering", "Texture", "Material"]) + group("node", "Node", NODE, ["Process", "Physics Interpolation", "Auto Translate", "Editor Description"]) + '<div class="addm">+ Add Metadata</div>'

def rail():
    seg = lambda c, name, body: f'<div class="seg" style="--c:{c}"><div class="seghead"><b>{name}</b></div>{body}</div>'
    stops = [("sprite", "Sprite", SPRITE, True), ("move", "Move", MOVE, False), ("brush", "Draw", DRAW, False), ("node", "Node", NODE, False), ("script", "Script", SCRIPT, False)]
    r = "".join(f'<div class="stop{" on" if on else ""}" style="--c:{c}">{ic(i, c, 18)}<span>{n}</span></div>' for i, n, c, on in stops)
    body = seg(SPRITE, "Sprite2D", SPRITE_ROWS) + seg(MOVE, "Node2D", row("Position", pair("128", "64", True, "px"), True) + row("Rotation", num("0.0", unit="°")) + row("Scale", pair("1.0", "1.0")) + row("Skew", num("0.0", unit="°"))) + seg(DRAW, "CanvasItem", fold("Visibility") + fold("Ordering") + fold("Texture") + fold("Material")) + seg(NODE, "Node", fold("Process") + fold("Physics Interpolation") + fold("Auto Translate") + fold("Editor Description")) + seg(SCRIPT, "Script", row("Script", empty()))
    return header() + f'<div class="railwrap"><div class="rail">{r}</div><div class="railbody">{body}</div></div>'

def workbench():
    cap = lambda icon, t, c: f'<div class="cap2" style="--c:{c}">{ic(icon, c)}<b>{t}</b></div>'
    chips = lambda items: '<div class="chips">' + "".join(f'<span class="chip{" on" if on else ""}">{"✓ " if on else ""}{t}</span>' for t, on in items) + '</div>'
    tex = cap("sprite", "Sprite2D", SPRITE) + '<div class="preview"><div class="checker"><span>Drop a picture here<br><small>or click to choose</small></span></div></div>' + row("Texture", empty()) + chips([("Centered", True), ("Flip H", False), ("Flip V", False), ("Region", False)]) + row("Frames", '<span class="pair">' + num("1", "x") + num("1", "y") + '</span>') + row("Frame", num("0"))
    cell = lambda v, ch=False: f'<span class="num{" chg" if ch else ""}"><b>{v}</b></span>'
    grid = '<div class="xy"><span></span><span class="ax x">X</span><span class="ax y">Y</span><span></span>' + f'<span class="xl">Position</span>{cell("128", True)}{cell("64", True)}<span class="rs">{ic("reset", "#ffa65c", 12)}</span>' + f'<span class="xl">Scale</span>{cell("1.0")}{cell("1.0")}<span class="rs">{ic("link", "#968277", 12)}</span>' + f'<span class="xl">Offset</span>{cell("0")}{cell("0")}<span></span></div>'
    move = cap("move", "Node2D", MOVE) + grid + '<div class="dialrow"><span class="dial"><span></span></span><span class="dl">Rotation</span>' + num("0.0", unit="°") + '<span class="dl">Skew</span>' + num("0.0", unit="°") + '</div>'
    draw = cap("brush", "CanvasItem", DRAW) + chips([("Visible", True), ("Behind parent", False), ("Top level", False)]) + row("Tint", swatch()) + row("Self tint", swatch()) + row("Z index", num("0")) + row("Material", empty())
    rest = cap("node", "Node", NODE) + fold("Process") + fold("Physics Interpolation") + fold("Auto Translate") + fold("Editor Description") + row("Script", empty())
    return header() + tex + move + draw + rest

CSS = '''
@font-face{font-family:Inter;src:url(%(F)sInter-Regular.ttf)}
@font-face{font-family:Inter;font-weight:600;src:url(%(F)sInter-Medium.ttf)}
@font-face{font-family:Chakra;font-weight:600;src:url(%(F)sChakraPetch-SemiBold.ttf)}
*{box-sizing:border-box;margin:0;padding:0}
body{background:#0f0b0a;color:#f6ece0;font:12.5px/1.2 Inter,sans-serif;padding:22px;display:flex;gap:26px;align-items:flex-start}
.col{width:380px;flex:none}
h1{font:600 21px Chakra;color:#ffa65c;letter-spacing:.3px}
.why{color:#cebdaf;font-size:12.5px;line-height:1.45;margin:6px 0 12px;height:56px}
.panel{background:#1f1817;border:1px solid #483832;border-radius:6px;padding:0 0 10px;height:990px;overflow:hidden}
.top{display:flex;gap:4px;align-items:center;padding:8px 8px 6px}
.nav{width:26px;height:28px;display:grid;place-items:center;background:#281f1d;border-radius:4px;color:#cebdaf;font-size:15px}.nav.off{color:#6d5b52}
.who{flex:1;height:28px;display:flex;align-items:center;gap:7px;padding:0 9px;background:#281f1d;border-radius:4px}.who small{color:#968277;flex:1}
.car{color:#968277;font-size:10px;margin-left:auto;padding-left:6px}
.tabs{display:flex;gap:18px;padding:0 12px;border-bottom:1px solid #352926}
.tab{padding:6px 1px 7px;color:#968277;font-weight:600}.tab.on{color:#f6ece0;border-bottom:2px solid #ff7a2e}
.search{margin:8px;height:28px;display:flex;align-items:center;gap:7px;padding:0 9px;background:#171211;border:1px solid #483832;border-radius:4px;color:#968277}.search span{flex:1}kbd{font:10.5px Inter;color:#6d5b52}
.band{display:flex;align-items:center;gap:8px;margin:7px 0 2px;padding:6px 10px;background:linear-gradient(90deg,color-mix(in srgb,var(--c) 22%%,#281f1d),#281f1d 75%%);border-left:3px solid var(--c)}.band b{font:600 13px Chakra;letter-spacing:.4px}
.band.slim{padding:4px 10px;margin-top:6px}
.row{display:grid;grid-template-columns:124px 1fr 20px;align-items:center;min-height:25px;border-bottom:1px solid #2a211f}
.lab{color:#cebdaf;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.is-chg .lab{color:#ffa65c;font-weight:600}
.val{display:flex;align-items:center;gap:5px;min-width:0}
.rs{display:grid;place-items:center}
.pair{display:grid;grid-template-columns:1fr 1fr;gap:4px;flex:1}
.num{height:20px;display:flex;align-items:center;gap:5px;background:#171211;border-radius:3px;padding:0 6px;min-width:0}.val>.num{flex:1}
.num b{font-weight:400;flex:1}.num em{font-style:normal;color:#6d5b52;font-size:11px}.num.chg b{color:#ffa65c;font-weight:600}
.ax{font-style:normal;font-weight:600;font-size:11px}.ax.x{color:#e2543c}.ax.y{color:#96d66e}
.check{display:flex;align-items:center;gap:7px;color:#968277}.check.on{color:#f6ece0}
.box{width:15px;height:15px;border:1px solid #6d5b52;border-radius:3px;display:grid;place-items:center;font-size:11px}.on .box{background:#ff7a2e;border-color:#ff7a2e;color:#171211}
.slot,.drop{flex:1;height:20px;display:flex;align-items:center;gap:6px;background:#171211;border-radius:3px;padding:0 6px;color:#968277}.slot>span:first-child{flex:1}.slot .car{margin:0;padding:0}
.sw{display:inline-block;width:34px;height:15px;border-radius:3px;border:1px solid #6d5b52}
.fold{display:flex;align-items:center;gap:6px;min-height:24px;padding:0 10px;border-bottom:1px solid #2a211f}
.tri{color:#968277;width:10px;font-size:10px}.fl{font-weight:600;color:#cebdaf;white-space:nowrap}.fold.open .fl{color:#f6ece0}
.sum{margin-left:auto;color:#968277;font-size:11.5px;display:flex;gap:5px;align-items:center;white-space:nowrap}.sum .sw{width:20px;height:11px}
.gap{height:10px}
.addm{margin:10px auto 0;width:150px;text-align:center;padding:6px;border:1px solid #483832;border-radius:4px;color:#cebdaf}
.hint{margin:12px 10px 0;color:#968277;font-size:11.5px;display:flex;gap:7px;align-items:center}.dot{width:8px;height:8px;border-radius:4px;background:#ffa65c}
.cap{display:flex;justify-content:space-between;align-items:baseline;padding:3px 10px 5px}.cap b{font:600 13px Chakra;color:#ffa65c;letter-spacing:.6px}.cap span{color:#6d5b52;font-size:11px}
.card{margin:0 8px 10px;background:#281f1d;border:1px solid #96401c;border-radius:5px;padding:6px 0 3px}.card .row{border-color:#352926}
.texrow{display:flex;gap:10px;padding:2px 10px 7px;align-items:center}.thumb{width:60px;height:60px;flex:none;border:1px dashed #6d5b52;border-radius:4px;display:grid;place-items:center;text-align:center;color:#968277;font-size:10.5px}.texinfo{flex:1;display:flex;flex-direction:column;gap:6px}.texinfo .slot{flex:none}
.railwrap{display:flex;border-top:1px solid #352926}
.rail{width:54px;flex:none;background:#171211;display:flex;flex-direction:column;padding-top:6px;gap:4px;min-height:870px}
.stop{display:flex;flex-direction:column;align-items:center;gap:3px;padding:8px 0;border-left:3px solid transparent;font-size:10.5px;color:#968277}.stop.on{border-left-color:var(--c);background:#281f1d;color:#f6ece0}
.railbody{flex:1;min-width:0}
.seg{border-left:2px solid var(--c);margin-bottom:9px}
.seghead{padding:5px 10px;background:color-mix(in srgb,var(--c) 14%%,#1f1817)}.seghead b{font:600 12.5px Chakra;color:var(--c);letter-spacing:.5px}
.railbody .row{grid-template-columns:96px 1fr 20px}
.cap2{display:flex;gap:8px;align-items:center;padding:8px 10px 5px;border-top:1px solid #483832;margin-top:6px}.cap2 b{font:600 13px Chakra;color:var(--c);letter-spacing:.5px}
.preview{margin:0 10px 7px}.checker{height:118px;border-radius:5px;border:1px dashed #6d5b52;background:conic-gradient(#221a19 25%%,#1a1413 0 50%%,#221a19 0 75%%,#1a1413 0) 0 0/18px 18px;display:grid;place-items:center;text-align:center;color:#cebdaf;line-height:1.5}.checker small{color:#968277}
.chips{display:flex;flex-wrap:wrap;gap:5px;padding:3px 10px 6px}.chip{padding:4px 10px;border-radius:12px;border:1px solid #483832;color:#968277}.chip.on{background:#96401c;border-color:#ff7a2e;color:#f6ece0}
.xy{display:grid;grid-template-columns:74px 1fr 1fr 20px;gap:4px;padding:2px 0 4px 10px;align-items:center}.xy .ax{text-align:center}.xl{color:#cebdaf}
.dialrow{display:flex;align-items:center;gap:8px;padding:3px 10px}.dialrow .num{width:64px}.dl{color:#cebdaf}
.dial{width:30px;height:30px;border-radius:15px;border:2px solid #483832;position:relative;flex:none}.dial span{position:absolute;left:12px;top:2px;width:2px;height:11px;background:#ff7a2e}
''' % {"F": F}

DESIGNS = [
    ("1-ledger", "1 · Ledger", "Closest to what your hands know from Godot. One straight column of names, one of values. Colour bands show which part of the node you are in. Script sits at the bottom.", ledger),
    ("2-summaries", "2 · Open summaries", "Closed groups still show their values, so you can read the whole node without opening anything. Changed values turn orange with a reset arrow.", summaries),
    ("3-pinned", "3 · Pinned", "The things you touch most stay in a box at the top. Pin or unpin anything. Everything else is a short, tidy list below.", pinned),
    ("4-rail", "4 · Class rail", "A slim rail jumps to Sprite, Move, Draw, Node or Script. Each part keeps its colour down the left edge, so you never lose your place.", rail),
    ("5-workbench", "5 · Workbench", "Built for the eyes: a big picture drop area, X and Y in two clean columns, and on/off settings as buttons you can read at once.", workbench),
]

def page(cols):
    return f'<!doctype html><meta charset="utf-8"><style>{CSS}</style><body>' + "".join(f'<div class="col"><h1>{t}</h1><div class="why">{w}</div><div class="panel">{f()}</div></div>' for _, t, w, f in cols) + '</body>'

if __name__ == "__main__": 
  for d in DESIGNS:
    open(os.path.join(HERE, d[0] + ".html"), "w").write(page([d]))
  open(os.path.join(HERE, "all.html"), "w").write(page(DESIGNS))
