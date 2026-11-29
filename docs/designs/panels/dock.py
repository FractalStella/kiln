from common import *
W = 1180

def groups(on, badge="2"):
    items = [("file", "Files"), ("film", "Animate"), ("grid", "Tiles"), ("sound", "Audio"), ("list", "Output"), ("git", "Changes")]
    out = ""
    for i, n in items:
        mark = f'<b class="count">{badge}</b>' if n == "Output" else ""
        out += f'<span class="dtab{" on" if n == on else ""}">{icon(i, "#ffa65c" if n == on else "#968277", 13)}{n}{mark}</span>'
    return f'<div class="dtabs">{out}<span class="grow"></span><span class="btn sq">{icon("dots")}</span></div>'

def thumb(kind, name, note, sel=False):
    art = {"folder": '<span class="art folder"></span>', "pic": f'<span class="art check">{icon("sprite", SPRITE, 26)}</span>', "scene": f'<span class="art">{icon("film", "#ff7a2e", 26)}</span>', "script": f'<span class="art">{icon("script", SCRIPT, 26)}</span>', "sound": f'<span class="art">{icon("sound", AUDIO, 26)}</span>'}[kind]
    return f'<div class="fitem{" sel" if sel else ""}">{art}<b>{name}</b><small>{note}</small></div>'

def crumbs(): return '<span class="crumbs">Project <i>›</i> assets <i>›</i> <b>sprites</b></span>'
def kinds(): return '<span class="chips2">' + "".join(f'<span class="{"on" if i == 0 else ""}">{n}</span>' for i, n in enumerate(["All", "Pictures", "Scenes", "Models", "Sounds", "Scripts", "Saved"])) + '</span>'

def l1():
    bar = f'<div class="bar"><span class="btn sq">‹</span>{crumbs()}<span class="grow"></span><span class="find" style="width:130px">{icon("search", "#968277", 12)}Find files</span>{kinds()}<span class="btn sq">{icon("grid")}</span><span class="btn">{icon("import", "#cebdaf", 12)}Import</span><span class="btn go">{icon("plus", "#140d0a", 12)}New</span></div>'
    leaf = lambda d, n, tw="", on=False, c="#7fa8f5": f'<div class="nrow{" sel" if on else ""}" style="padding-left:{9+d*14}px"><span class="tw">{tw}</span><span class="fold-ic" style="background:{c}"></span><span class="nm">{n}</span></div>'
    tree = '<div class="ftree">' + f'<div class="nrow" style="padding-left:9px">{icon("star", "#e8b65e", 13)}<span class="nm">Favourites</span></div>' + leaf(0, "Project", "▾") + leaf(1, "assets", "▾") + leaf(2, "audio", "▸", c="#e88ac4") + leaf(2, "sprites", "", True, "#5cc8e8") + leaf(2, "ui", "") + leaf(1, "scenes", "▸", c="#ff7a2e") + leaf(1, "scripts", "▸", c="#e8b65e") + '</div>'
    grid = '<div class="fgrid">' + thumb("folder", "enemies", "6 files") + thumb("pic", "hero_idle.png", "64 × 64", True) + thumb("pic", "hero_walk.png", "512 × 64") + thumb("pic", "crate.png", "32 × 32") + thumb("pic", "coin.png", "16 × 16") + thumb("pic", "door.png", "32 × 48") + '</div>'
    info = f'<div class="finfo"><span class="art check big">{icon("sprite", SPRITE, 46)}</span><b>hero_idle.png</b><small>64 × 64 · 3 KB</small><small>Used in player</small><span class="btn go">Add to scene</span><span class="btn">Edit in Pixel</span></div>'
    return f'<div class="pbox" style="height:340px">{groups("Files")}{bar}<div class="abody">{tree}{grid}{info}</div></div>'
def tool_(i): return f'<span class="btn sq">{icon(i, "#cebdaf", 12)}</span>'

def l2():
    bar = f'<div class="bar"><span class="find grow">{icon("search", "#968277", 12)}Find any file in the project</span>{kinds()}<span class="btn">{icon("import", "#cebdaf", 12)}Import</span><span class="btn go">{icon("plus", "#140d0a", 12)}New</span></div>'
    def column(title, items): return f'<div class="mcol"><div class="sub">{title}</div>' + "".join(f'<div class="nrow{" sel" if on else ""}" style="padding-left:10px">{ic_}<span class="nm">{n}</span><span class="badges ntype">{m}</span></div>' for ic_, n, m, on in items) + '</div>'
    f = lambda c: f'<span class="fold-ic" style="background:{c}"></span>'
    cols_ = column("Project", [(f("#7fa8f5"), "assets", "›", True), (f("#ff7a2e"), "scenes", "›", False), (f("#e8b65e"), "scripts", "›", False)]) + column("assets", [(f("#e88ac4"), "audio", "›", False), (f("#5cc8e8"), "sprites", "›", True), (f("#7fa8f5"), "ui", "›", False)]) + column("sprites", [(icon("sprite", SPRITE, 13), "hero_idle.png", "64 px", True), (icon("sprite", SPRITE, 13), "hero_walk.png", "512 px", False), (icon("sprite", SPRITE, 13), "crate.png", "32 px", False), (icon("sprite", SPRITE, 13), "coin.png", "16 px", False)])
    info = f'<div class="finfo wide"><span class="art check big">{icon("sprite", SPRITE, 56)}</span><b>hero_idle.png</b><small>64 × 64 · 3 KB · used in player</small><span class="btn go">Add to scene</span></div>'
    return f'<div class="pbox" style="height:300px">{groups("Files")}{bar}<div class="abody">{cols_}{info}</div></div>'

def sub_tabs(on): return '<span class="seg3">' + "".join(f'<span class="{"on" if v == on else ""}">{v}</span>' for v in ["Messages", "Problems", "Debugger", "Speed"]) + '</span>'
def o1():
    bar = f'<div class="bar">{sub_tabs("Messages")}<span class="grow"></span><span class="pill info">{icon("info", "#cebdaf", 12)}4</span><span class="pill warn">{icon("warn", "#f0b840", 12)}1</span><span class="pill err">{icon("err", "#f0604a", 12)}1</span><span class="find" style="width:200px">{icon("search", "#968277", 12)}Search messages</span><span class="btn">Clear</span></div>'
    line = lambda t, kind, text, src="", n="": f'<div class="log {kind}"><span class="time">{t}</span>{icon({"i":"info","w":"warn","e":"err"}[kind], {"i":"#968277","w":"#f0b840","e":"#f0604a"}[kind], 13)}<span class="msg">{text}</span><span class="rep">{n}</span><span class="src">{src}</span></div>'
    logs = line("0.0s", "i", "The engine started") + line("1.2s", "i", "Level loaded", "level.gd : 12") + line("2.0s", "i", "coin picked up", "coin.gd : 8", "×14") + line("3.4s", "w", "Camera has no limits set", "player.gd : 41") + line("5.1s", "e", "Attempt to call a function on a missing node: Door", "door.gd : 23") + line("5.1s", "i", "Game stopped")
    return f'<div class="pbox" style="height:260px">{groups("Output", "1")}{bar}<div class="logs">{logs}</div></div>'
def o2():
    bar = f'<div class="bar">{sub_tabs("Problems")}<span class="grow"></span><span class="btn">Check the whole game</span></div>'
    item = lambda kind, t, w, on=False: f'<div class="prob{" on" if on else ""}">{icon("err" if kind == "e" else "warn", "#f0604a" if kind == "e" else "#f0b840", 15)}<div><b>{t}</b><small>{w}</small></div></div>'
    left = '<div class="plist">' + item("e", "There is no node called Door", "door.gd, line 23", True) + item("w", "Camera has no limits", "player.gd, line 41") + '</div>'
    code = '<div class="detail"><b>What happened</b><p>The script looks for a child named <em>Door</em>, but this scene has none.</p><pre><span>22</span>func open():\n<span class="bad">23</span><mark>    $Door.play("open")</mark>\n<span>24</span>    sound.play()</pre><div class="fixes"><span class="btn go">Go to the line</span><span class="btn">Show the node list</span></div></div>'
    return f'<div class="pbox" style="height:310px">{groups("Output", "2")}{bar}<div class="abody">{left}{code}</div></div>'

CSS2 = '''
.dtabs{display:flex;align-items:center;gap:2px;padding:5px 7px 0;border-bottom:1px solid var(--line);background:var(--deep);flex:none}.dtab{display:flex;align-items:center;gap:7px;padding:7px 13px;border-radius:5px 5px 0 0;color:var(--bone3);white-space:nowrap}.dtab.on{background:var(--panel);color:var(--bone);box-shadow:inset 0 2px 0 var(--ember)}.count{font-size:10.5px;background:#f0604a;color:#140d0a;border-radius:8px;padding:0 6px}
.abody{display:flex;flex:1;min-height:0}.crumbs{color:var(--bone3);white-space:nowrap;padding:0 6px}.crumbs i{font-style:normal;margin:0 5px}.crumbs b{color:var(--bone)}
.chips2{display:flex;background:var(--field);border-radius:5px;padding:2px;gap:2px}.chips2 span{padding:4px 9px;border-radius:4px;color:var(--bone3);white-space:nowrap}.chips2 span.on{background:#3a1f12;color:var(--bone)}
.ftree{width:200px;flex:none;border-right:1px solid var(--line);background:var(--deep);padding-top:4px}.fold-ic{width:14px;height:11px;border-radius:2px;flex:none;opacity:.85}
.fgrid{flex:1;display:flex;flex-wrap:wrap;align-content:flex-start;gap:9px;padding:10px}.fitem{width:104px;display:flex;flex-direction:column;gap:3px;align-items:center;padding:5px;border-radius:6px;border:1px solid transparent;white-space:nowrap}.fitem.sel{border-color:var(--ember);background:#1c110b}.fitem b{font-size:11.5px;font-weight:400}.fitem small{color:var(--bone3);font-size:10.5px}
.art{width:90px;height:76px;border-radius:5px;background:var(--field);display:grid;place-items:center;flex:none}.art.check{background:conic-gradient(#1a1413 25%,#130e0d 0 50%,#1a1413 0 75%,#130e0d 0) 0 0/14px 14px}.art.folder{background:linear-gradient(#0000 18%,#3d5a86 18%)}.art.big{width:150px;height:100px}
.finfo{width:200px;flex:none;border-left:1px solid var(--line);background:var(--deep);display:flex;flex-direction:column;align-items:center;gap:5px;padding:10px}.finfo small{color:var(--bone3);white-space:nowrap}.finfo .btn{width:150px;justify-content:center}.finfo.wide{flex:1;width:auto}
.mcol{width:240px;flex:none;border-right:1px solid var(--line)}.mcol .sub{padding-top:8px}
.pill{display:flex;gap:6px;align-items:center;height:24px;padding:0 10px;border-radius:12px;border:1px solid var(--line);white-space:nowrap}.pill.warn{border-color:#6b551f}.pill.err{border-color:#6e2c22}
.logs{font:12px 'JetBrains Mono',monospace}.log{display:grid;grid-template-columns:44px 16px 1fr 40px 130px;gap:9px;align-items:center;padding:4px 11px;border-bottom:1px solid #1b1413}.log.w{background:#1c1509}.log.e{background:#24100c}.time{color:var(--bone3)}.msg{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.rep{color:var(--hi)}.src{color:#5cc8e8;text-align:right;white-space:nowrap;text-decoration:underline}
.plist{width:330px;flex:none;border-right:1px solid var(--line);background:var(--deep)}.prob{display:flex;gap:10px;padding:10px 12px;border-bottom:1px solid #1b1413}.prob.on{background:#3a1f12;box-shadow:inset 3px 0 0 var(--ember)}.prob div{display:flex;flex-direction:column;gap:3px}.prob small{color:var(--bone3)}
.detail{flex:1;padding:12px 16px}.detail p{color:var(--bone2);margin:5px 0 8px}.detail em{font-style:normal;color:var(--hi)}.detail pre{font:12px 'JetBrains Mono',monospace;background:var(--field);border-radius:5px;padding:8px 10px;line-height:1.7;color:var(--bone2)}.detail pre span{display:inline-block;width:32px;color:var(--bone3)}.detail pre .bad{color:#f0604a}.detail mark{background:#3a1712;color:var(--bone)}.fixes{display:flex;gap:7px;margin-top:9px}
'''
from anim import CSS2 as ANIM_CSS
if __name__ == "__main__":
    css = "@font-face{font-family:'JetBrains Mono';src:url(../../../assets/fonts/JetBrainsMono.ttf)}" + ANIM_CSS + CSS2
    lib = '<div class="stack">' + card("L1 · One toolbar", "The dock has 6 tabs instead of 11. One row of tools, a folder tree, pictures you can see, and details with one-click actions.", l1(), W) + card("L2 · Columns", "Walk through folders left to right, with a big preview. Good for deep folders, shows fewer pictures at once.", l2(), W) + '</div>'
    out = '<div class="stack">' + card("O1 · Messages", "Output, Problems, Debugger and Profiler share one tab. Repeats fold into a count and every line links to its script.", o1(), W) + card("O2 · Problems you can act on", "Pick a problem to see what happened in plain words, the line, and a button that takes you there.", o2(), W) + '</div>'
    write("library", doc(lib, css)); write("output", doc(out, css))
