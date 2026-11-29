import os
from rail import *

MORE2 = '''
.map .rail{width:62px;padding-top:0;gap:2px}
.map .stop{justify-content:center;border-left:4px solid color-mix(in srgb,var(--c) 40%,#060505);padding:0}
.map .stop.on{border-left-color:var(--c)}
.map .view{position:absolute;left:0;right:0;border:1px solid #f6ece0;border-radius:3px;opacity:.55;pointer-events:none}
.map .rail{position:relative}.map .tick{position:absolute;right:3px;width:10px;height:2px;background:#ffa65c}
.tabsrail .rail{width:60px;background:#040303;border-right:0;padding:8px 0 0 6px;gap:6px}
.tabsrail .stop{border-left:0;border-radius:7px 0 0 7px;margin:0}.tabsrail .stop.on{background:color-mix(in srgb,var(--c) 24%,#16100f);box-shadow:inset 0 0 0 1px color-mix(in srgb,var(--c) 55%,#16100f)}
.tabsrail .railbody{padding:8px 8px 0 8px;background:#060505}
.tabsrail .seg{border:1px solid #2b201d;border-radius:7px;overflow:hidden;background:#0c0909;margin-bottom:8px}
.tabsrail .seg.on{border-color:color-mix(in srgb,var(--c) 65%,#0c0909)}
.tabsrail .railbody .row{grid-template-columns:86px 1fr 18px}
.quiet .seg{border-left:0;margin-bottom:0}
.quiet .seghead{background:#0c0909;border-top:1px solid #342824;padding:13px 12px 6px}.quiet .seghead b{color:#f6ece0;font-size:13.5px}
.quiet .seghead:before{content:"";width:8px;height:8px;border-radius:2px;background:var(--c)}
.quiet .row,.quiet .fold{border-bottom:0;min-height:28px}.quiet .row:nth-child(odd){background:#100c0b}
.quiet .rail .stop svg{opacity:.55}.quiet .rail .stop.on svg{opacity:1}.quiet .rail .stop.on{background:#16100f}
.quiet .lab{color:#e2d3c5}
.heavy .rail{width:58px;gap:0}.heavy .stop{padding:7px 0;font-size:10px}.heavy .stop.dim{opacity:.55}
.rail .rule{height:1px;background:#342824;margin:5px 10px}
.rail .lbl{font-size:9px;letter-spacing:.8px;color:#6d5b52;text-align:center;padding:3px 0}
.heavy .railbody .row{grid-template-columns:132px 1fr 20px;min-height:23px}.heavy .fold{min-height:22px}.heavy .seg{margin-bottom:5px}.heavy .seghead{padding:4px 10px}
'''

def rail_html(items):
    return f'<div class="rail">{items}</div>'
def stop(icon, name, c, on=False, changed=False, style="", dim=False):
    pip = '<b class="pip"></b>' if changed else ""
    return f'<div class="stop{" on" if on else ""}{" dim" if dim else ""}" style="--c:{c};{style}">{ic(icon, c, 18)}<span>{name}</span>{pip}</div>'
def wrap(kind, rail_, body): return header() + f'<div class="railwrap {kind}">{rail_}<div class="railbody">{body}</div></div>'

def v4d():
    heights = [("sprite", "Sprite", SPRITE, 168, True), ("move", "Move", MOVE, 176, False), ("brush", "Draw", DRAW, 168, False), ("node", "Node", NODE, 168, False), ("script", "Script", SCRIPT, 130, False)]
    items = "".join(stop(i, n, c, on, False, f"height:{h}px") for i, n, c, h, on in heights) + '<div class="view" style="top:2px;height:352px"></div><div class="tick" style="top:214px"></div>'
    return wrap("map", rail_html(items), full())

def v4e():
    items = "".join(stop(i, n, c, n == "Move", n == "Move") for i, n, c in STOPS)
    body = full().replace(f'<div class="seg" style="--c:{MOVE}">', f'<div class="seg on" style="--c:{MOVE}">')
    return wrap("tabsrail", rail_html(items), body)

def v4f():
    items = "".join(stop(i, n, c, n == "Sprite", n == "Move") for i, n, c in STOPS)
    return wrap("quiet", rail_html(items), full())

def v4g():
    BODY, PHYS, COL = "#c98cf0", "#f08a8a", "#7fa8f5"
    items = '<div class="lbl">THIS NODE</div>' + stop("node", "Walk", BODY, True, True) + '<div class="rule"></div><div class="lbl">INHERITED</div>' + stop("node", "Physics", PHYS, dim=True) + stop("node", "Collide", COL, dim=True) + stop("move", "Move", MOVE, changed=True) + stop("brush", "Draw", DRAW, dim=True) + stop("node", "Node", NODE, dim=True) + '<div class="rule"></div>' + stop("script", "Script", SCRIPT)
    walk = row("Motion mode", drop("Grounded")) + row("Up direction", pair("0", "-1")) + row("Slide on ceiling", check(True)) + row("Max slides", num("6", changed=True), True) + fold("Floor", summary="stop on slope · 45°") + fold("Moving platform", summary="add velocity") + fold("Recovery", summary="on")
    move = row("Position", pair("128", "64", True, "px"), True) + row("Rotation", num("0.0", unit="°")) + row("Scale", pair("1.0", "1.0")) + fold("Skew", summary="0°")
    body = seg(BODY, "CharacterBody2D", walk, "1 changed") + seg(PHYS, "PhysicsBody2D", fold("Axis lock", summary="none")) + seg(COL, "CollisionObject2D", fold("Layers and masks", summary="layer 1 · mask 1") + fold("Input", summary="pickable") + fold("Priority", summary="1")) + seg(MOVE, "Node2D", move, "1 changed") + seg(DRAW, "CanvasItem", fold("Visibility", summary="visible " + swatch()) + fold("Ordering", summary="Z 0") + fold("Texture", summary="inherit") + fold("Material", summary="none")) + seg(NODE, "Node", fold("Process", summary="inherit") + fold("Auto Translate", summary="inherit") + fold("Editor Description", summary="empty")) + seg(SCRIPT, "Script", row("Script", empty()))
    return wrap("heavy", rail_html(items), body).replace("<b>Player</b><small>Sprite2D</small>", "<b>Hero</b><small>CharacterBody2D</small>").replace(ic("sprite", SPRITE) + "<b>Hero", ic("node", BODY) + "<b>Hero")

VERSIONS2 = [
    ("4d-map", "4d · Map rail", "The rail is a map of the whole list: taller parts get taller blocks. The white box is what you can see now, and orange ticks mark changes. Drag it to scroll.", v4d),
    ("4e-cards", "4e · Linked cards", "Each part is its own card. The selected rail stop and its card share an outline, so the link is obvious. Roomier, a little less on screen.", v4e),
    ("4f-quiet", "4f · Quiet", "The calmest and easiest to read. Colour is only a small square and the rail icons. Soft striped rows replace most lines.", v4f),
    ("4g-heavy", "4g · Big node test", "A CharacterBody2D has seven parts. The rail splits what is special to this node from what every node shares, and dims parts you have not changed.", v4g),
]

if __name__ == "__main__":
    css = darker(CSS) + MORE + MORE2
    for v in VERSIONS2: open(os.path.join(HERE, v[0] + ".html"), "w").write(doc(css, cols([v])))
    open(os.path.join(HERE, "rail2-all.html"), "w").write(doc(css, cols(VERSIONS2)))
