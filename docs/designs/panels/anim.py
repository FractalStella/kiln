from common import *

W = 1180
def tool(i, c="#cebdaf", cls=""): return f'<span class="btn sq {cls}">{icon(i, c, 13)}</span>'
def transport(extra=""):
    return ('<div class="bar"><span class="btn pick"><b>walk</b><span class="car">▾</span></span>' + f'<span class="btn">{icon("plus", "#cebdaf", 12)}New</span>' + tool("dots")
            + '<span class="sep"></span>' + tool("prev") + f'<span class="btn go sq">{icon("play", "#140d0a", 13)}</span>' + tool("stop") + tool("next") + tool("loop", "#ffa65c", "on")
            + '<span class="clock">0.30 <em>/ 0.80 s</em></span><span class="grow"></span>' + extra + '<span class="btn rec"><i></i>Record keys</span><span class="btn">Onion skin</span><span class="btn">Snap 0.05</span></div>')
def views(on): return '<span class="seg3">' + "".join(f'<span class="{"on" if v == on else ""}">{v}</span>' for v in ["Keys", "Curves", "States"]) + '</span>'

LABEL = 240
def x_at(t, width): return 16 + t / 0.8 * (width - 40)
def ruler(width):
    out = f'<svg width="{width}" height="26">'
    for k in range(17):
        t = k * 0.05; x = x_at(t, width); big = k % 4 == 0
        out += f'<line x1="{x}" y1="{14 if big else 20}" x2="{x}" y2="26" stroke="#4a3a33"/>'
        if big: out += f'<text x="{x}" y="11" fill="#968277" font-size="10.5" text-anchor="middle">{t:.1f}s</text>'
    px = x_at(0.3, width); out += f'<path d="M{px-6} 15h12v5l-6 6-6-6z" fill="#ff7a2e"/>'
    return out + '</svg>'
def lane(width, keys, c, h=24, span=None, picked=None):
    out = f'<svg width="{width}" height="{h}">'
    for k in range(0, 17, 4): x = x_at(k * .05, width); out += f'<line x1="{x}" y1="0" x2="{x}" y2="{h}" stroke="#221917"/>'
    if span and len(keys) > 1: out += f'<line x1="{x_at(keys[0], width)}" y1="{h/2}" x2="{x_at(keys[-1], width)}" y2="{h/2}" stroke="{c}" stroke-opacity=".35" stroke-width="5"/>'
    for t in keys:
        x = x_at(t, width); sel = picked == t
        out += f'<path d="M{x} {h/2-6}l6 6-6 6-6-6z" fill="{"#f6ece0" if sel else c}" stroke="{"#ff7a2e" if sel else "#0a0807"}" stroke-width="{2 if sel else 1}"/>'
    px = x_at(0.3, width); out += f'<line x1="{px}" y1="0" x2="{px}" y2="{h}" stroke="#ff7a2e" stroke-width="1.5"/>'
    return out + '</svg>'

def anim_list():
    item = lambda n, d, on=False, extra="": f'<div class="al{" on" if on else ""}">{icon("film", "#e88ac4" if on else "#968277", 13)}<span>{n}</span>{extra}<small>{d}</small></div>'
    return '<div class="alist"><div class="sub">Animations</div>' + item("idle", "1.2 s", extra='<b class="auto">auto</b>') + item("walk", "0.8 s", True) + item("jump", "0.5 s") + item("hurt", "0.3 s") + '</div>'
def group(ico, c, name): return f'<div class="trow grp"><div class="tl">{icon(ico, c, 14)}<b>{name}</b></div><div class="tc"></div></div>'
def track(name, c, keys, width, sel=False, span=True, picked=None):
    return f'<div class="trow{" sel" if sel else ""}"><div class="tl sub2"><i style="background:{c}"></i><span>{name}</span><span class="eye">{icon("eye", "#968277", 12)}</span></div><div class="tc">{lane(width, keys, c, span=span, picked=picked)}</div></div>'

def a1(total=1180, side=True, height=340, bar=None, listing=True):
    width = total - (150 if listing else 0) - LABEL - (232 if side else 0)
    tracks = (f'<div class="trow head"><div class="tl"><span class="find grow">{icon("search", "#968277", 12)}Find a track</span></div><div class="tc">{ruler(width)}</div></div>'
        + group("sprite", SPRITE, "Look") + track("frame", SPRITE, [0, .1, .2, .3, .4, .5, .6, .7], width, span=False) + track("offset", SPRITE, [0, .4, .8], width)
        + group("node", BODY, "Player") + track("position", MOVE, [0, .2, .3, .6, .8], width, sel=True, picked=.3) + track("rotation", MOVE, [0, .8], width)
        + group("sound", AUDIO, "Steps") + track("play sound", AUDIO, [.2, .6], width, span=False)
        + f'<div class="trow add"><div class="tl"><span class="btn ghost">{icon("plus", "#cebdaf", 12)}Add track</span></div><div class="tc"></div></div>')
    curve = '<svg width="200" height="76"><rect width="200" height="76" rx="5" fill="#1a1413"/><path d="M12 62C70 62 110 14 188 14" fill="none" stroke="#ff7a2e" stroke-width="2"/><circle cx="12" cy="62" r="3.500" fill="#f6ece0"/><circle cx="188" cy="14" r="3.500" fill="#f6ece0"/></svg>'
    key = ('<div class="keyp"><div class="sub">Picked key</div>' + f'<div class="kf"><span>Time</span><span class="num"><b>0.30</b><em>s</em></span></div><div class="kf"><span>X</span><span class="num"><b>128</b></span></div><div class="kf"><span>Y</span><span class="num"><b>58</b></span></div>'
           + f'<div class="kf"><span>Ease</span><span class="drop">Ease in out<span class="car">▾</span></span></div><div class="pad">{curve}</div><div class="pad two"><span class="btn">Duplicate</span><span class="btn del">Delete</span></div></div>')
    return f'<div class="pbox" style="height:{height}px">{bar or transport(views("Keys"))}<div class="abody">{anim_list() if listing else ""}<div class="tracks">{tracks}</div>{key if side else ""}</div></div>'

def a2():
    width = 1180 - 150 - LABEL - 2
    def graph(h=168):
        out = f'<svg width="{width}" height="{h}"><rect width="{width}" height="{h}" fill="#0a0807"/>'
        for y, label in [(24, "160"), (84, "96"), (144, "32")]: out += f'<line x1="0" y1="{y}" x2="{width}" y2="{y}" stroke="#221917"/><text x="{width-8}" y="{y-5}" fill="#968277" font-size="10.5" text-anchor="end">{label}</text>'
        def pts(vals, c):
            ps = [(x_at(t, width), v) for t, v in vals]; d = f'M{ps[0][0]} {ps[0][1]}'
            for (ax, ay), (bx, by) in zip(ps, ps[1:]): m = (ax + bx) / 2; d += f'C{m} {ay} {m} {by} {bx} {by}'
            return f'<path d="{d}" fill="none" stroke="{c}" stroke-width="2"/>' + "".join(f'<circle cx="{x}" cy="{y}" r="4" fill="#0a0807" stroke="{c}" stroke-width="2"/>' for x, y in ps)
        out += pts([(0, 116), (.2, 66), (.3, 52), (.6, 100), (.8, 116)], "#e2543c") + pts([(0, 128), (.2, 140), (.3, 108), (.6, 138), (.8, 128)], "#96d66e")
        px = x_at(.3, width); return out + f'<line x1="{px}" y1="0" x2="{px}" y2="{h}" stroke="#ff7a2e" stroke-width="1.5"/></svg>'
    tracks = (f'<div class="trow head"><div class="tl"><span class="find grow">{icon("search", "#968277", 12)}Find a track</span></div><div class="tc">{ruler(width)}</div></div>'
        + group("node", BODY, "Player") + track("position", MOVE, [0, .2, .3, .6, .8], width, sel=True, picked=.3)
        + f'<div class="trow graph"><div class="tl leg"><span><i style="background:#e2543c"></i>x</span><span><i style="background:#96d66e"></i>y</span><span class="hint2">drag a dot to change it</span></div><div class="tc">{graph()}</div></div>'
        + track("rotation", MOVE, [0, .8], width))
    return f'<div class="pbox" style="height:340px">{transport(views("Curves"))}<div class="abody">{anim_list()}<div class="tracks">{tracks}</div></div></div>'

def a3():
    start = lambda i, c, t, d: f'<div class="starter">{icon(i, c, 26)}<b>{t}</b><span>{d}</span></div>'
    empty = ('<div class="emptya"><h2>Player has no animations yet</h2><p>Pick how to start. Kiln adds the animator for you.</p><div class="starters">'
             + start("grid", SPRITE, "From a sprite sheet", "Choose frames, get a walk or idle") + start("move", MOVE, "Move things", "Record while you drag in the scene") + start("film", AUDIO, "Empty animation", "A blank timeline") + '</div></div>')
    frames = "".join(f'<div class="frame{" on" if k == 3 else ""}"><span class="pose" style="height:{30 + (k % 4) * 3}px"></span><small>{k+1}</small></div>' for k in range(8))
    strip = f'<div class="sheetbar"><span class="title">FRAMES OF WALK</span><span class="grow"></span><span class="btn">10 per second</span></div><div class="frames">{frames}<div class="frame plus">{icon("plus", "#968277", 18)}</div></div>'
    return f'<div class="duo"><div class="pbox" style="height:300px;width:640px">{empty}</div><div class="pbox" style="height:300px;width:522px">{transport_small()}{strip}</div></div>'
def transport_small(): return '<div class="bar"><span class="btn pick"><b>walk</b><span class="car">▾</span></span><span class="sep"></span>' + tool("prev") + f'<span class="btn go sq">{icon("play", "#140d0a", 13)}</span>' + tool("next") + tool("loop", "#ffa65c", "on") + '<span class="grow"></span><span class="btn">Open timeline</span></div>'

def a4():
    def state(x, y, name, sub_, on=False): return f'<g><rect x="{x}" y="{y}" width="150" height="54" rx="8" fill="{"#3a1f12" if on else "#181211"}" stroke="{"#ff7a2e" if on else "#4a3a33"}" stroke-width="{2 if on else 1}"/><text x="{x+75}" y="{y+24}" fill="#f6ece0" font-size="14" text-anchor="middle" font-weight="600">{name}</text><text x="{x+75}" y="{y+42}" fill="#968277" font-size="11" text-anchor="middle">{sub_}</text></g>'
    def arrow(d, label, lx, ly): return f'<path d="{d}" fill="none" stroke="#cebdaf" stroke-opacity=".7" stroke-width="1.600" marker-end="url(#h)"/><text x="{lx}" y="{ly}" fill="#ffa65c" font-size="11.500" text-anchor="middle">{label}</text>'
    g = ('<svg width="936" height="250"><defs><marker id="h" markerWidth="9" markerHeight="9" refX="7" refY="4" orient="auto"><path d="M0 0L8 4L0 8z" fill="#cebdaf"/></marker></defs>'
         + state(40, 98, "idle", "plays on start") + state(390, 98, "walk", "now playing", True) + state(740, 28, "jump", "0.5 s") + state(740, 168, "hurt", "0.3 s")
         + arrow("M190 112H386", "speed &gt; 5", 288, 104) + arrow("M390 140H194", "speed &lt; 5", 292, 158) + arrow("M540 112C640 100 660 55 736 55", "jump pressed", 622, 62) + arrow("M540 138C640 150 660 195 736 195", "was hit", 628, 206) + '</svg>')
    return f'<div class="pbox" style="height:300px">{transport(views("States"))}<div class="abody">{anim_list()}<div class="graphbox">{g}</div></div></div>'

CSS2 = '''
.sep{width:1px;height:18px;background:var(--line);margin:0 3px;flex:none}.pick{min-width:110px}.clock{font:600 13px Chakra;color:var(--bone);margin-left:6px;white-space:nowrap}.clock em{font-style:normal;color:var(--bone3);font-weight:400}
.rec i{width:9px;height:9px;border-radius:5px;background:#e2543c}.btn.del{color:#f0604a}
.seg3{display:flex;background:var(--field);border-radius:5px;padding:2px;gap:2px;margin-right:6px}.seg3 span{padding:4px 11px;border-radius:4px;color:var(--bone3);white-space:nowrap}.seg3 span.on{background:#3a1f12;color:var(--bone)}
.abody{display:flex;flex:1;min-height:0}.alist{width:150px;flex:none;background:var(--deep);border-right:1px solid var(--line)}.al{display:flex;align-items:center;gap:7px;padding:7px 9px;color:var(--bone2)}.al span{flex:1}.al small{color:var(--bone3);font-size:10.5px}.al.on{background:#3a1f12;color:var(--bone);box-shadow:inset 3px 0 0 var(--ember)}.auto{font-size:9.5px;color:var(--hi);border:1px solid #96401c;border-radius:6px;padding:0 4px}
.alist .sub{padding-top:8px}.tracks{flex:1;min-width:0}.trow{display:flex;border-bottom:1px solid #1b1413;height:24px}.trow .tc{flex:1;min-width:0}.trow svg{display:block}
.tl{width:240px;flex:none;display:flex;align-items:center;gap:7px;padding:0 9px;border-right:1px solid var(--line);white-space:nowrap}.trow.head{height:34px}.trow.head .tc{padding-top:8px}
.trow.grp{background:#171110}.tl.sub2{padding-left:30px;color:var(--bone2)}.tl.sub2 i,.leg i{width:8px;height:8px;border-radius:2px;display:inline-block}.tl.sub2 span:nth-child(2){flex:1}.trow.sel{background:#22140d}.trow.sel .tl{color:var(--bone)}
.trow.add{height:38px;border:0}.trow.graph{height:168px}.tl.leg{flex-direction:column;align-items:flex-start;justify-content:center;gap:8px;padding-left:30px;color:var(--bone2)}.tl.leg span{display:flex;align-items:center;gap:7px}.hint2{color:var(--bone3);font-size:11px}
.keyp{width:232px;flex:none;background:var(--deep);border-left:1px solid var(--line)}.kf{display:grid;grid-template-columns:52px 1fr;align-items:center;padding:2px 10px;gap:6px;color:var(--bone2)}.pad{padding:7px 16px 0}.pad.two{display:flex;gap:6px;padding-top:6px}
.duo{display:flex;gap:18px}.emptya{padding:30px 26px;text-align:center}.emptya h2{font:600 18px Chakra;color:var(--bone)}.emptya p{color:var(--bone3);margin:7px 0 20px}.starters{display:grid;grid-template-columns:repeat(3,1fr);gap:10px}.starter{display:flex;flex-direction:column;align-items:center;gap:9px;padding:18px 10px;border:1px solid var(--line);border-radius:8px;background:var(--raise)}.starter b{font-size:13px}.starter span{color:var(--bone3);font-size:11.5px;line-height:1.4}
.sheetbar{display:flex;align-items:center;padding:10px 10px 6px}.frames{display:grid;grid-template-columns:repeat(5,1fr);gap:8px;padding:4px 10px}.frame{height:88px;border:1px solid var(--line);border-radius:6px;background:var(--field);display:flex;flex-direction:column;align-items:center;justify-content:flex-end;gap:6px;padding-bottom:6px}.frame.on{border-color:var(--ember);box-shadow:inset 0 0 0 1px var(--ember)}.frame small{color:var(--bone3);font-size:10.5px}.pose{width:22px;border-radius:10px 10px 4px 4px;background:#5cc8e8;opacity:.75}.frame.plus{justify-content:center;border-style:dashed;background:transparent}
.graphbox{flex:1;display:grid;place-items:center;background-image:radial-gradient(#2b211e 1px,transparent 1px);background-size:18px 18px}
'''
if __name__ == "__main__":
    body = '<div class="stack">' + card("A1 · Timeline", "Animations on the left, tracks grouped by node, and the picked key on the right. Play controls and Record are always in the same place.", a1(), W) + card("A2 · Timeline with curves", "The picked track opens into a curve you can drag, right where it sits. Same panel, second view.", a2(), W) + card("A3 · Easy start", "Left: an empty node offers three ways to begin. Right: a simple frame strip for sprite animations.", a3(), W) + card("A4 · States map", "The animation tree as boxes and arrows, with the rule written on each arrow. The playing state is lit.", a4(), W) + '</div>'
    write("anim", doc(body, CSS2))
