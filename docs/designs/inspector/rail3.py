import os
from rail import *

MORE3 = '''
body{gap:24px}
.col .why{height:62px}
.panel{height:760px;display:flex;flex-direction:column}.panel>.top,.panel>.tabs,.panel>.search{flex:none}
.railwrap{flex:1;min-height:0}
.rail{min-height:0;width:60px}
.sub{display:flex;align-items:center;gap:8px;padding:12px 10px 4px;font:600 11px Chakra;letter-spacing:1.2px;color:#968277;text-transform:uppercase;white-space:nowrap}.sub:after{content:"";height:1px;background:#251d1b;flex:1}
.pagehead{display:flex;align-items:baseline;gap:9px;padding:9px 10px 8px;background:color-mix(in srgb,var(--c) 15%,#0c0909);border-bottom:2px solid var(--c)}.pagehead b{font:600 14px Chakra;color:var(--c);letter-spacing:.5px;white-space:nowrap}.pagehead span{flex:1;font-size:11px;color:#968277;white-space:nowrap}.pagehead small{font-size:11px;color:#ffa65c;white-space:nowrap}
.pages .row{grid-template-columns:128px 1fr 20px;min-height:29px}.pages .num,.pages .slot,.pages .drop{height:23px}
.pages .checker{height:104px}.pages .preview{margin:9px 10px 5px}
.foot{margin-top:auto;display:flex;justify-content:space-between;gap:8px;padding:8px 10px;border-top:1px solid #251d1b;font-size:11px;color:#6d5b52;white-space:nowrap}
.railbody.pages{display:flex;flex-direction:column}
.from{margin-left:auto;font-size:10.5px;color:#6d5b52;white-space:nowrap;padding-right:10px}
.rail .push{margin-top:auto}
.short .panel{height:430px}.tall .panel{height:760px}
.fade{position:relative}.scrollcut{height:34px;margin-top:-34px;position:relative;background:linear-gradient(transparent,#0c0909)}
'''

def sub(t): return f'<div class="sub">{t}</div>'
def head(c, name, plain, note=""):
    n = f'<small>{note}</small>' if note else ""
    return f'<div class="pagehead" style="--c:{c}"><b>{name}</b><span>{plain}</span>{n}</div>'
def railx(items, on, changed=()):
    out = ""
    for i, (icon, name, c) in enumerate(items):
        pip = '<b class="pip"></b>' if name in changed else ""
        extra = " push" if name == "Script" else ""
        out += f'<div class="stop{" on" if name == on else ""}{extra}" style="--c:{c}">{ic(icon, c, 19)}<span>{name}</span>{pip}</div>'
    return f'<div class="rail">{out}</div>'
def paged(rail_, body, foot="Alt 1 to 5 switches pages", extra=""):
    return header() + f'<div class="railwrap">{rail_}<div class="railbody pages">{body}<div class="foot"><span>{foot}</span><span>{extra}</span></div></div></div>'

PICTURE = '<div class="preview"><div class="checker"><span>Drop a picture here<br><small>or click to choose</small></span></div></div>' + row("Texture", empty())
SPRITE_PAGE = PICTURE + sub("Offset") + row("Centered", check(True)) + row("Offset", pair("0", "0", unit="px")) + row("Flip H", check(False)) + row("Flip V", check(False)) + sub("Animation") + row("Hframes", num("1")) + row("Vframes", num("1")) + row("Frame", num("0")) + sub("Region") + row("Enabled", check(False))
MOVE_PAGE = row("Position", pair("128", "64", True, "px"), True) + row("Rotation", num("0.0", unit="°")) + row("Scale", pair("1.0", "1.0")) + row("Skew", num("0.0", unit="°"))
DRAW_PAGE = sub("Visibility") + row("Visible", check(True)) + row("Modulate", swatch()) + row("Self modulate", swatch()) + row("Behind parent", check(False)) + row("Top level", check(False)) + row("Clip children", drop("Disabled")) + sub("Ordering") + row("Z index", num("0")) + row("Z as relative", check(True)) + row("Y sort", check(False)) + sub("Texture") + row("Filter", drop("Inherit")) + row("Repeat", drop("Inherit")) + sub("Material") + row("Material", empty()) + row("Use parent's", check(False))

def h_sprite(): return paged(railx(STOPS, "Sprite", ("Move",)), head(SPRITE, "Sprite2D", "what it shows") + SPRITE_PAGE)
def h_draw(): return paged(railx(STOPS, "Draw", ("Move",)), head(DRAW, "CanvasItem", "how it draws") + DRAW_PAGE)

JOBS = [("sprite", "Picture", SPRITE), ("move", "Place", MOVE), ("brush", "Look", DRAW), ("node", "Behave", NODE), ("script", "Script", SCRIPT)]
def i_look():
    body = head(DRAW, "Look", "how it appears") + sub("Colour") + row("Visible", check(True)) + row("Tint", swatch()) + row("Own tint only", swatch()) + row("Material", empty()) + sub("What is in front") + row("Z index", num("0")) + row("Y sort", check(False)) + row("Behind parent", check(False)) + row("Top level", check(False)) + sub("Pixels") + row("Filter", drop("Inherit")) + row("Repeat", drop("Inherit")) + sub("Clipping and light") + row("Clip children", drop("Disabled")) + row("Light mask", num("1")) + row("Visibility layer", num("1"))
    return paged(railx(JOBS, "Look", ("Place",)), body, "Filter finds the Godot names too")

HOME = [("pin", "Main", "#f6ece0")] + STOPS
def tag(label, source, value, changed=False): return row(label, value, changed)
def j_main():
    changed = sub("You changed") + row("Position", pair("128", "64", True, "px"), True)
    body = head("#ffa65c", "Main", "what you reach for most", "1 changed") + PICTURE + changed + sub("Everyday") + row("Rotation", num("0.0", unit="°")) + row("Scale", pair("1.0", "1.0")) + row("Visible", check(True)) + row("Tint", swatch()) + row("Z index", num("0")) + row("Flip H", check(False)) + row("Script", empty()) + '<div class="addm">+ Pin a property</div>'
    return paged(railx(HOME, "Main", ("Move",)), body, "Alt 1 to 6 switches pages")

def plain_list(): return header() + '<div>' + seg(SPRITE, "Sprite2D", SPRITE_SHORT) + seg(MOVE, "Node2D", MOVE_ROWS, "1 changed") + seg(DRAW, "CanvasItem", DRAW_ROWS) + seg(NODE, "Node", NODE_ROWS) + seg(SCRIPT, "Script", row("Script", empty()) + '<div class="addm">+ Add Metadata</div><div class="gap"></div>') + '</div>'
def short_rail(): return paged(railx(STOPS, "Move", ("Move",)), head(MOVE, "Node2D", "where it is", "1 changed") + MOVE_PAGE, "Alt 1 to 5")

def col(title, why, body, cls=""): return f'<div class="col {cls}"><h1>{title}</h1><div class="why">{why}</div><div class="panel">{body}</div></div>'

SHEETS = {
 "4h-pages": [col("4h · One page at a time", "The rail replaces the long list. Click Sprite and you get only Sprite2D, with everything open. No fold arrows to hunt through.", h_sprite()),
              col("4h · The Draw page", "The same panel after one click on Draw. Its settings are all in view, in the same place every time.", h_draw())],
 "4i-jobs": [col("4i · Pages by what you want", "Pages are named for the job: Picture, Place, Look, Behave. Easier for newcomers, but further from Godot's class order.", i_look())],
 "4j-main": [col("4j · A Main page first", "Opens on what you usually need, drawn from several parts, with your changes at the top. The other rail stops hold the full pages.", j_main())],
 "4k-when-needed": [col("4k · Tall panel: no rail", "When the folded list fits, there is no rail. You get the full width and one list.", plain_list(), "tall"),
                    col("4k · Short panel: rail appears", "When the list would need scrolling, it turns into pages with a rail. The same node, in a short dock.", short_rail(), "short")],
}

if __name__ == "__main__":
    css = darker(CSS) + MORE + MORE3
    for name, cols_ in SHEETS.items(): open(os.path.join(HERE, name + ".html"), "w").write(doc(css, "".join(cols_)))
