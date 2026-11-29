from common import *
from scene import SCENETABS, toolbar, rows, CSS2 as SCENE_CSS
from anim import a1, views, tool, CSS2 as ANIM_CSS
from dock import groups, CSS2 as DOCK_CSS

def bar_compact():
    return ('<div class="bar"><span class="btn pick"><b>walk</b><span class="car">▾</span></span>' + tool("plus") + '<span class="sep"></span>' + tool("prev") + f'<span class="btn go sq">{icon("play", "#140d0a", 13)}</span>' + tool("stop") + tool("next") + tool("loop", "#ffa65c", "on")
            + '<span class="clock">0.30 <em>/ 0.80 s</em></span><span class="grow"></span>' + views("Keys") + '<span class="btn rec"><i></i>Record</span>' + tool("dots") + '</div>')
def editor():
    top = '<div class="top2"><b class="brand">FORGE</b><span>File</span><span>Edit</span><span>Project</span><span>Debug</span><span>Editor</span><span>Help</span><span class="stations">' + "".join(f'<span class="{"on" if n == "Scene" else ""}">{n}</span>' for n in ["Home", "Scene", "Animation", "Code", "Game"]) + '</span><span class="quiet">Ship</span><span class="quiet">Settings</span><span class="btn">Play scene</span><span class="btn go">' + icon("play", "#140d0a", 12) + 'Play</span></div>'
    tree = f'<div class="pbox tree">{SCENETABS}{toolbar()}<div style="padding-top:4px">{rows(sel="Look")}</div></div>'
    stage_bar = '<div class="bar"><span class="seg3"><span class="on">2D</span><span>3D</span></span><span class="sep"></span>' + tool("move", "#ffa65c", "on") + tool("loop") + tool("shape") + '<span class="btn">Snap</span><span class="btn">Local</span><span class="grow"></span><span class="btn">View ▾</span><span class="btn">Arrange ▾</span></div>'
    ruler = '<div class="ruler">' + "".join(f'<span style="left:{40+k*160}px">{k*250}</span>' for k in range(6)) + '</div>'
    stage = f'<div class="pbox stage2">{stage_bar}{ruler}<div class="field2"><div class="ground"></div><div class="player"></div><div class="selbox"><i></i><i></i><i></i><i></i></div></div></div>'
    dock = '<div class="dockwrap">' + a1(900, False, 346, bar_compact(), False).replace('<div class="pbox" style="height:346px">', '<div class="pbox" style="height:346px">' + groups("Animate", "1")) + '</div>'
    insp = f'<div class="panel insp">{j_main()}</div>'
    return f'<div class="art"></div><div class="win2">{top}{tree}{stage}{dock}{insp}</div>'
CSS3 = '''
body{padding:0;display:block;width:1600px;height:1000px;overflow:hidden;position:relative}
.art{position:absolute;inset:0;background:url(../../../assets/backgrounds/ember_pauline.jpg) center/cover;opacity:.3}
.win2{position:absolute;inset:0;display:grid;grid-template-columns:290px 900px 1fr;grid-template-rows:44px 1fr 346px;gap:5px;padding:5px}
.top2{grid-column:1/4;display:flex;align-items:center;gap:18px;padding:0 12px;background:rgba(10,8,8,.94);border:1px solid var(--line);border-radius:7px;color:var(--bone2);white-space:nowrap}.brand{font:600 15px Chakra;letter-spacing:1px;color:var(--ember)}.stations{display:flex;gap:2px;background:var(--field);border-radius:6px;padding:2px;margin:0 auto}.stations span{padding:5px 14px;border-radius:5px;color:var(--bone3)}.stations span.on{background:#3a1f12;color:var(--bone)}.quiet{color:var(--bone3)}
.tree{grid-row:2/4;background:rgba(17,13,12,.9)}.stage2{background:rgba(14,11,10,.72)}
.ruler{height:20px;position:relative;border-bottom:1px solid var(--line);flex:none}.ruler span{position:absolute;top:4px;font-size:10.5px;color:var(--bone3);border-left:1px solid #4a3a33;padding-left:5px}
.field2{flex:1;position:relative;background-image:linear-gradient(rgba(255,255,255,.045) 1px,transparent 1px),linear-gradient(90deg,rgba(255,255,255,.045) 1px,transparent 1px);background-size:32px 32px}.ground{position:absolute;left:0;right:0;bottom:44px;height:34px;background:rgba(150,214,110,.17);border-top:2px solid rgba(150,214,110,.5)}.player{position:absolute;left:392px;bottom:80px;width:46px;height:84px;border-radius:22px 22px 8px 8px;background:#4b9bb2}.selbox{position:absolute;left:386px;bottom:74px;width:58px;height:96px;border:1.5px solid var(--ember)}.selbox i{position:absolute;width:8px;height:8px;background:var(--ember)}.selbox i:nth-child(1){left:-4px;top:-4px}.selbox i:nth-child(2){right:-4px;top:-4px}.selbox i:nth-child(3){left:-4px;bottom:-4px}.selbox i:nth-child(4){right:-4px;bottom:-4px}
.dockwrap{grid-column:2;min-width:0}.dockwrap .pbox{background:rgba(17,13,12,.94)}
.insp{grid-column:3;grid-row:2/4;height:auto!important;border-radius:7px;border-color:#3c2e29!important;background:var(--deep)!important;box-shadow:-10px 0 26px rgba(0,0,0,.5)}
'''
from rail3 import j_main
if __name__ == "__main__":
    css = "@font-face{font-family:'JetBrains Mono';src:url(../../../assets/fonts/JetBrainsMono.ttf)}" + SCENE_CSS + ANIM_CSS + DOCK_CSS + CSS3
    write("editor", doc(editor(), css).replace("Alt 1 to 6 switches pages", "Alt 1 to 6").replace("<b>Player</b><small>Sprite2D", "<b>Look</b><small>Sprite2D"))
