from common import *

TREE = [(0, "node", "#cebdaf", "Level", "Node2D", "▾", ["script"]), (1, "sprite", SPRITE, "Background", "Sprite2D", "", []), (1, "grid", "#96d66e", "Ground", "TileMapLayer", "", []),
        (1, "node", BODY, "Player", "CharacterBody2D", "▾", ["script", "signal", "group"]), (2, "sprite", SPRITE, "Look", "Sprite2D", "", []), (2, "shape", "#7fa8f5", "Body", "CollisionShape2D", "", []), (2, "camera", MOVE, "Camera", "Camera2D", "", []), (2, "film", AUDIO, "Moves", "AnimationPlayer", "", []),
        (1, "node", "#cebdaf", "Enemies", "Node2D", "▸", []), (1, "sound", AUDIO, "Music", "AudioStreamPlayer", "", ["hidden"]), (1, "list", UIC, "HUD", "CanvasLayer", "▸", ["script"])]

def badge(kind):
    return {"script": f'<span class="bdg" title="Has a script">{icon("script", SCRIPT, 13)}</span>', "signal": f'<span class="bdg">{icon("signal", "#3fc4b2", 13)}</span>', "group": f'<span class="bdg">{icon("group", "#cebdaf", 13)}</span>', "hidden": f'<span class="bdg">{icon("eyeoff", "#968277", 13)}</span>'}[kind]

def rows(sel="Player", types=False, spine=False, counts=False):
    out = ""
    for depth, ico, c, name, kind, tw, marks in TREE:
        guides = "".join(f'<span class="guide" style="left:{15+k*17}px"></span>' for k in range(depth))
        cls = "nrow" + (" sel" if name == sel else "") + (" hid" if "hidden" in marks else "")
        extra = f'<span class="ntype">{kind}</span>' if types and name == sel else ""
        if counts and tw == "▸": extra = f'<span class="ntype">{3 if name == "Enemies" else 4} inside</span>'
        shown = [m for m in marks if not (name != sel and m in ("group",))]
        eye = f'<span class="bdg">{icon("eye", "#cebdaf", 13)}</span>' if name == sel else ""
        style = f'padding-left:{9+depth*17}px'
        if spine and name in ("Look", "Body", "Camera", "Moves"): style += f';box-shadow:inset 2px 0 0 {BODY}'
        out += f'<div class="{cls}" style="{style}">{guides}<span class="tw">{tw}</span>{icon(ico, c, 15)}<span class="nm">{name}</span>{extra}<span class="badges">{"".join(badge(m) for m in shown)}{eye}</span></div>'
    return out

SCENETABS = f'<div class="tabsline"><span class="stab on">level_1<small>●</small></span><span class="stab">menu</span><span class="stab">player</span><span class="grow"></span><span class="stab">{icon("plus", "#968277", 13)}</span></div>'
def toolbar(): return f'<div class="bar"><span class="btn go">{icon("plus", "#140d0a", 13)}Node</span><span class="find grow">{icon("search", "#968277", 13)}Find a node</span><span class="btn sq">{icon("dots")}</span></div>'

def s1(): return f'<div class="pbox" style="height:560px">{SCENETABS}{toolbar()}<div style="padding-top:4px">{rows()}</div></div>'
def s2():
    act = lambda i, t, c="#cebdaf": f'<span class="act">{icon(i, c, 17)}<span>{t}</span></span>'
    bar = '<div class="picked"><div class="who2"><b>Player</b><span>CharacterBody2D · 4 children</span></div><div class="acts">' + act("plus", "Child") + act("film", "Scene") + act("script", "Script", SCRIPT) + act("signal", "Wire", "#3fc4b2") + act("dots", "More") + '</div></div>'
    return f'<div class="pbox" style="height:560px">{SCENETABS}{toolbar()}<div style="padding-top:4px" class="grow">{rows(types=True)}</div>{bar}</div>'
def s3():
    scene = lambda n, s, on=False: f'<div class="scard{" on" if on else ""}"><span class="shot"></span><b>{n}</b><small>{s}</small></div>'
    strip = '<div class="bar"><span class="title">SCENES</span><span class="grow"></span><span class="btn sq">' + icon("plus") + '</span></div><div class="strip">' + scene("level_1", "11 nodes", True) + scene("menu", "6 nodes") + scene("player", "5 nodes") + '</div>'
    head = f'<div class="bar" style="border-top:1px solid var(--line)"><span class="title">NODES</span><span class="grow"></span><span class="btn">{icon("search", "#cebdaf", 13)}Find</span><span class="btn go">{icon("plus", "#140d0a", 13)}Node</span></div>'
    return f'<div class="pbox" style="height:560px">{strip}{head}<div style="padding-top:4px">{rows(spine=True, counts=True)}</div></div>'

CSS2 = '''
.picked{border-top:1px solid #96401c;background:var(--deep);padding:8px}.who2{display:flex;gap:8px;align-items:baseline;margin-bottom:7px;white-space:nowrap}.who2 span{color:var(--bone3);font-size:11px}
.acts{display:grid;grid-template-columns:repeat(5,1fr);gap:5px}.act{display:flex;flex-direction:column;align-items:center;gap:4px;padding:7px 0 6px;background:var(--raise);border-radius:5px;font-size:11px;color:var(--bone2)}
.strip{display:grid;grid-template-columns:repeat(3,1fr);gap:7px;padding:8px}.scard{display:flex;flex-direction:column;gap:3px;padding:5px;border-radius:6px;border:1px solid var(--line);font-size:11.5px}.scard.on{border-color:var(--ember);background:#1c110b}.scard small{color:var(--bone3);font-size:10.5px}.shot{height:44px;border-radius:3px;background:linear-gradient(#1d2a33,#171211 62%,#26301c 63%)}
'''
if __name__ == "__main__":
    body = '<div class="sheet">' + card("S1 · Clear tree", "Open scenes are tabs. Lines show what is inside what. Small icons show scripts, signals and hidden nodes. One toolbar row.", s1(), 320) + card("S2 · Action bar", "The same tree, plus big buttons for the picked node at the bottom, so common jobs need no right-click.", s2(), 320) + card("S3 · Scene shelf", "Scenes shown as small pictures above the tree. Children of the picked node get a coloured edge. Closed nodes say how much is inside.", s3(), 320) + '</div>'
    write("scene", doc(body, CSS2 + ".sc .why{height:64px}"))
