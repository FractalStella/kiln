import os
from draw import *

DARK = {"#1f1817": "#0c0909", "#281f1d": "#16110f", "#171211": "#1c1514", "#483832": "#342824", "#2a211f": "#1b1413", "#352926": "#251d1b", "#0f0b0a": "#050404", "#221a19": "#150f0f", "#1a1413": "#0f0b0b"}
def darker(css):
    for a, b in DARK.items(): css = css.replace(a, b)
    return css

MORE = '''
.railwrap{border-top-color:#251d1b}
.rail{background:#060505;border-right:1px solid #251d1b}
.stop{position:relative}.stop .pip{position:absolute;top:6px;right:9px;width:7px;height:7px;border-radius:4px;background:#ffa65c}
.stop.on{background:color-mix(in srgb,var(--c) 15%,#0c0909)}
.seg{margin-bottom:10px}
.seghead{display:flex;align-items:center;gap:8px;padding:6px 10px}.seghead b{flex:1}.seghead small{font-size:11px;color:#ffa65c;white-space:nowrap}.seghead i{font-style:normal;color:#968277;font-size:10px}
.sum{overflow:hidden;text-overflow:ellipsis;min-width:0}
.slimrail .rail{width:40px}.slimrail .stop{padding:11px 0}.slimrail .stop span{display:none}.slimrail .stop .pip{top:5px;right:6px}
.slimrail .railbody .row{grid-template-columns:112px 1fr 20px}
.tip{position:absolute;left:46px;z-index:3;background:#241b19;border:1px solid #5a443c;border-radius:4px;padding:5px 9px;white-space:nowrap;font-size:11.5px;color:#f6ece0}.tip small{color:#968277;margin-left:8px}
.focus .railbody .row{min-height:34px}.focus .num,.focus .slot{height:26px}
.crumb{padding:8px 10px;color:#968277;font-size:11.5px;border-bottom:1px solid #1b1413}.crumb b{color:#ff7a2e;font-weight:600}
.step{display:flex;justify-content:space-between;gap:8px;padding:12px 10px}.step span{padding:6px 10px;border:1px solid #342824;border-radius:4px;color:#cebdaf;white-space:nowrap}
'''

STOPS = [("sprite", "Sprite", SPRITE), ("move", "Move", MOVE), ("brush", "Draw", DRAW), ("node", "Node", NODE), ("script", "Script", SCRIPT)]
def stops(on, changed=("Move",), all_stop=False, tip=False):
    items = ([("search", "All", "#f6ece0")] if all_stop else []) + STOPS
    out = ""
    for i, n, c in items:
        glyph = ic("node" if n == "All" else i, c, 18)
        if n == "All": glyph = '<svg width="18" height="18" viewBox="0 0 16 16" fill="none" stroke="#cebdaf" stroke-width="1.4" stroke-linecap="round"><path d="M3 4h10M3 8h10M3 12h10"/></svg>'
        pip = '<b class="pip"></b>' if n in changed else ""
        hover = '<div class="tip">Node2D<small>1 changed · Alt 2</small></div>' if tip and n == "Move" else ""
        out += f'<div class="stop{" on" if n == on else ""}" style="--c:{c}">{glyph}<span>{n}</span>{pip}{hover}</div>'
    return f'<div class="rail">{out}</div>'

def seg(c, name, body, note=""):
    n = f'<small>{note}</small>' if note else ""
    return f'<div class="seg" style="--c:{c}"><div class="seghead"><b>{name}</b>{n}<i>▾</i></div>{body}</div>'

MOVE_ROWS = row("Position", pair("128", "64", True, "px"), True) + row("Rotation", num("0.0", unit="°")) + row("Scale", pair("1.0", "1.0")) + row("Skew", num("0.0", unit="°"))
SPRITE_SHORT = row("Texture", empty()) + fold("Offset", summary="centered · 0, 0") + fold("Animation", summary="frame 0 of 1 × 1") + fold("Region", summary="off")
DRAW_ROWS = fold("Visibility", summary="visible " + swatch()) + fold("Ordering", summary="Z 0") + fold("Texture", summary="inherit") + fold("Material", summary="none")
NODE_ROWS = fold("Process", summary="inherit") + fold("Physics Interpolation", summary="inherit") + fold("Auto Translate", summary="inherit") + fold("Editor Description", summary="empty")
def full(): return seg(SPRITE, "Sprite2D", SPRITE_SHORT) + seg(MOVE, "Node2D", MOVE_ROWS, "1 changed") + seg(DRAW, "CanvasItem", DRAW_ROWS) + seg(NODE, "Node", NODE_ROWS) + seg(SCRIPT, "Script", row("Script", empty()) + '<div class="addm">+ Add Metadata</div><div class="gap"></div>')

def v4a(): return header() + f'<div class="railwrap">{stops("Sprite")}<div class="railbody">{full()}</div></div>'
def v4b(): return header() + f'<div class="railwrap slimrail">{stops("Sprite", tip=True)}<div class="railbody">{full()}</div></div>'
def v4c():
    body = '<div class="crumb">Showing only <b>Node2D</b> · press All to see everything</div>' + seg(MOVE, "Node2D", MOVE_ROWS, "1 changed") + '<div class="step"><span>‹ Sprite2D</span><span>CanvasItem ›</span></div>'
    return header() + f'<div class="railwrap focus">{stops("Move", all_stop=True)}<div class="railbody">{body}</div></div>'

VERSIONS = [
    ("4a-labels", "4a · Rail with names", "Your pick, tidied. An orange dot on the rail shows which part you changed. Closed groups show their values. The rail follows as you scroll.", v4a),
    ("4b-slim", "4b · Slim rail", "Icons only, so values get more room. Hover for the name and its shortcut. Takes a day or two to learn the icons.", v4b),
    ("4c-focus", "4c · Focus", "Click a rail stop to show only that part, with bigger rows. All brings the full list back. Search still looks everywhere.", v4c),
]

def doc(css, body): return f'<!doctype html><meta charset="utf-8"><style>{css}</style><body>{body}</body>'
def cols(list_): return "".join(f'<div class="col"><h1>{t}</h1><div class="why">{w}</div><div class="panel">{f()}</div></div>' for _, t, w, f in list_)

CONTEXT = '''
body{padding:0;display:block;width:1600px;height:960px;overflow:hidden;position:relative}
.art{position:absolute;inset:0;background:url(../../../assets/backgrounds/ember_pauline.jpg) center/cover;opacity:.34}
.win{position:absolute;inset:0;display:grid;grid-template-columns:270px 1fr 380px;grid-template-rows:44px 1fr 210px;gap:5px;padding:5px}
.bar{grid-column:1/4;background:rgba(10,8,8,.90);border:1px solid #251d1b;border-radius:6px;display:flex;align-items:center;gap:22px;padding:0 14px;color:#cebdaf;font-weight:600}.bar b{font:600 15px Chakra;color:#ff7a2e;letter-spacing:1px}.bar .play{margin-left:auto;background:#ff7a2e;color:#171211;border-radius:4px;padding:6px 18px}
.pane{background:rgba(22,16,15,.84);border:1px solid #342824;border-radius:6px;overflow:hidden}
.tree{grid-row:2/4}.dock{grid-column:2}
.ph{font:600 13px Chakra;letter-spacing:.8px;color:#ffa65c;padding:10px 12px;border-bottom:1px solid #251d1b}
.leaf{display:flex;gap:8px;align-items:center;padding:6px 12px;color:#cebdaf}.leaf.on{background:#3a1f12;color:#f6ece0}
.stage{margin:0;background:rgba(14,11,11,.55);border:1px solid #342824;border-radius:6px;position:relative}
.stage .grid{position:absolute;inset:0;background-image:linear-gradient(rgba(255,255,255,.05) 1px,transparent 1px),linear-gradient(90deg,rgba(255,255,255,.05) 1px,transparent 1px);background-size:40px 40px}
.obj{position:absolute;left:300px;top:200px;width:96px;height:96px;border:2px solid #ff7a2e;border-radius:4px;display:grid;place-items:center;color:#cebdaf}
.files{display:flex;gap:14px;padding:14px}.file{width:96px;height:96px;border:1px solid #342824;border-radius:6px;background:rgba(12,9,9,.75);display:grid;place-items:center;color:#968277;font-size:11.5px}
.side{grid-column:3;grid-row:2/4;height:auto!important;background:#0c0909!important;box-shadow:-10px 0 24px rgba(0,0,0,.45);border-color:#3c2e29!important}
.key{position:absolute;left:290px;bottom:232px;display:flex;gap:14px;background:#050404;border:1px solid #342824;border-radius:6px;padding:10px 14px}
.chipc{display:flex;flex-direction:column;gap:5px;align-items:center;font-size:11px;color:#cebdaf}.chipc span{display:flex}.chipc i{width:34px;height:26px;border:1px solid #5a443c}
'''
def context():
    leaf = lambda icon, c, n, d=0, on=False: f'<div class="leaf{" on" if on else ""}" style="padding-left:{12+d*18}px">{ic(icon, c)}{n}</div>'
    tree = '<div class="ph">SCENE</div>' + leaf("node", NODE, "Level") + leaf("sprite", SPRITE, "Player", 1, True) + leaf("node", NODE, "CollisionShape", 2) + leaf("move", MOVE, "Camera", 1) + leaf("sprite", SPRITE, "Background", 1) + leaf("script", SCRIPT, "GameRules", 1)
    files = '<div class="ph">LIBRARY</div><div class="files">' + "".join(f'<div class="file">{n}</div>' for n in ["scenes", "sprites", "audio", "scripts"]) + '</div>'
    def key(name, old, new): return f'<div class="chipc"><span><i style="background:{old}"></i><i style="background:{new}"></i></span>{name}</div>'
    swatches = '<div class="key"><div class="chipc" style="justify-content:center">today → new</div>' + key("Window", "#171211", "#050404") + key("Panels", "#1f1817", "#16100f") + key("Fields", "#171211", "#1c1514") + key("Inspector", "#1f1817", "#0c0909") + '</div>'
    return '<div class="art"></div><div class="win"><div class="bar"><b>FORGE</b><span>File</span><span>Project</span><span>Debug</span><span>Scene</span><span>Code</span><span class="play">Play</span></div>' + f'<div class="pane tree">{tree}</div><div class="stage"><div class="grid"></div><div class="obj">Player</div></div><div class="panel side">{v4a()}</div><div class="pane dock">{files}</div></div>' + swatches

if __name__ == "__main__":
    css = darker(CSS) + MORE
    for v in VERSIONS: open(os.path.join(HERE, v[0] + ".html"), "w").write(doc(css, cols([v])))
    open(os.path.join(HERE, "rail-all.html"), "w").write(doc(css, cols(VERSIONS)))
    open(os.path.join(HERE, "rail-in-editor.html"), "w").write(doc(css + CONTEXT, context()))
