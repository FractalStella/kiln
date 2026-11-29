import os, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "inspector"))
from draw import ic, CSS, SPRITE, MOVE, DRAW, NODE, SCRIPT
from rail import darker, MORE
from rail3 import MORE3, j_main

BODY, AUDIO, UIC = "#c98cf0", "#e88ac4", "#6fb2ff"
def icon(name, c="#cebdaf", s=14):
    extra = {
        "plus": '<path d="M8 3v10M3 8h10"/>', "lock": '<rect x="3.5" y="7" width="9" height="6.5" rx="1.5"/><path d="M5.5 7V5.5a2.500 2.500 0 0 1 5 0V7"/>',
        "signal": '<path d="M3.500 11.500a6 6 0 0 1 0-7M12.500 4.500a6 6 0 0 1 0 7M5.800 9.800a2.800 2.800 0 0 1 0-3.600M10.200 6.200a2.800 2.800 0 0 1 0 3.600"/><circle cx="8" cy="8" r=".9"/>',
        "group": '<circle cx="6" cy="6" r="2.200"/><path d="M2 13c.5-2.500 2-3.500 4-3.500s3.500 1 4 3.500M10.500 4a2.200 2.200 0 0 1 0 4.200M11.500 9.800c1.500.4 2.300 1.400 2.600 3.200"/>',
        "eyeoff": '<path d="M2.500 2.500l11 11M6.200 4.200A6 6 0 0 1 8 3.800C12 3.800 14.500 8 14.500 8a12 12 0 0 1-2 2.500M9.800 11.900a6 6 0 0 1-1.800.3C4 12.200 1.500 8 1.500 8a12 12 0 0 1 2.700-3"/>',
        "play": '<path d="M5 3.500l8 4.500-8 4.500z"/>', "stop": '<rect x="4" y="4" width="8" height="8" rx="1"/>', "prev": '<path d="M11 3.500L5 8l6 4.500zM4 3.500v9"/>', "next": '<path d="M5 3.500L11 8l-6 4.500zM12 3.500v9"/>',
        "loop": '<path d="M4 6.500A3.500 3.500 0 0 1 7.500 4H12M12 4l-2-2M12 4l-2 2M12 9.500A3.500 3.500 0 0 1 8.500 12H4M4 12l2 2M4 12l2-2"/>',
        "camera": '<rect x="2" y="4.500" width="9" height="7" rx="1.500"/><path d="M11 7l3-2v6l-3-2z"/>', "shape": '<rect x="3" y="3" width="10" height="10" rx="3" stroke-dasharray="2.500 2"/>',
        "sound": '<path d="M2.500 6h2.500l3.500-3v10L5 10H2.500zM11 5.500a3.500 3.500 0 0 1 0 5"/>', "file": '<path d="M4 2h5l3 3v9H4zM9 2v3h3"/>', "film": '<rect x="2" y="3" width="12" height="10" rx="1.500"/><path d="M5 3v10M11 3v10M2 8h12"/>',
        "grid": '<path d="M3 3h4v4H3zM9 3h4v4H9zM3 9h4v4H3zM9 9h4v4H9z"/>', "list": '<path d="M3 4h10M3 8h10M3 12h10"/>', "dots": '<circle cx="3.500" cy="8" r=".8"/><circle cx="8" cy="8" r=".8"/><circle cx="12.500" cy="8" r=".8"/>',
        "warn": '<path d="M8 2.500l6 11H2zM8 6.500v3.200M8 11.600v.2"/>', "err": '<circle cx="8" cy="8" r="5.500"/><path d="M6 6l4 4M10 6l-4 4"/>', "info": '<circle cx="8" cy="8" r="5.500"/><path d="M8 7.500v3.500M8 5v.2"/>',
        "import": '<path d="M8 2.500v7M5 7l3 3 3-3M3 12.500h10"/>', "star": '<path d="M8 2.500l1.600 3.400 3.700.4-2.800 2.500.8 3.700L8 10.600l-3.300 1.900.8-3.700-2.8-2.500 3.700-.4z"/>', "git": '<circle cx="4.500" cy="4" r="1.700"/><circle cx="4.500" cy="12" r="1.700"/><circle cx="11.500" cy="6" r="1.700"/><path d="M4.500 5.700v4.600M11.500 7.700c0 2.500-3 2.300-5.500 3"/>',
    }
    if name in extra:
        return f'<svg width="{s}" height="{s}" viewBox="0 0 16 16" fill="none" stroke="{c}" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round">{extra[name]}</svg>'
    return ic(name, c, s)

BASE = '''
:root{--win:#050404;--stage:#0e0b0a;--panel:#110d0c;--deep:#0a0807;--field:#1a1413;--raise:#181211;--line:#2b211e;--bone:#f6ece0;--bone2:#cebdaf;--bone3:#968277;--ember:#ff7a2e;--hi:#ffa65c}
.sheet{display:flex;gap:24px;align-items:flex-start}.stack{display:flex;flex-direction:column;gap:22px}
.sc h1{margin-bottom:5px}.sc .why{height:auto;margin:0 0 10px;max-width:760px}
.pbox{background:var(--panel);border:1px solid var(--line);border-radius:7px;overflow:hidden;position:relative;display:flex;flex-direction:column}
.bar{display:flex;align-items:center;gap:6px;padding:7px 8px;border-bottom:1px solid var(--line);flex:none}
.title{font:600 12.5px Chakra;letter-spacing:1.2px;color:var(--hi);white-space:nowrap}
.grow{flex:1;min-width:0}
.btn{display:inline-flex;align-items:center;gap:6px;height:26px;padding:0 9px;border-radius:5px;background:var(--raise);color:var(--bone2);white-space:nowrap;flex:none}
.btn.sq{width:26px;padding:0;justify-content:center}.btn.go{background:var(--ember);color:#140d0a;font-weight:600}.btn.on{background:#3a1f12;color:var(--bone);box-shadow:inset 0 0 0 1px #96401c}.btn.ghost{background:transparent;border:1px solid var(--line)}
.find{display:flex;align-items:center;gap:7px;height:26px;padding:0 9px;background:var(--field);border-radius:5px;color:var(--bone3);white-space:nowrap;overflow:hidden}
.tabsline{display:flex;gap:2px;padding:5px 6px 0;border-bottom:1px solid var(--line);flex:none}
.stab{padding:6px 11px;border-radius:5px 5px 0 0;color:var(--bone3);display:flex;gap:7px;align-items:center;white-space:nowrap}.stab.on{background:var(--raise);color:var(--bone);box-shadow:inset 0 2px 0 var(--ember)}.stab small{color:var(--hi)}
.nrow{display:flex;align-items:center;gap:7px;height:26px;padding-right:6px;color:var(--bone2);position:relative;white-space:nowrap}
.nrow .tw{width:10px;color:var(--bone3);font-size:10px;flex:none}.nrow .nm{overflow:hidden;text-overflow:ellipsis;min-width:0}.nrow.sel{background:#3a1f12;color:var(--bone);box-shadow:inset 3px 0 0 var(--ember)}.nrow.hid{opacity:.5}
.guide{position:absolute;top:0;bottom:0;width:1px;background:#2b211e}
.badges{margin-left:auto;display:flex;gap:2px;flex:none}.bdg{width:20px;height:20px;display:grid;place-items:center;border-radius:4px}
.ntype{color:var(--bone3);font-size:11px}
'''

def doc(body, extra="", width_css=""):
    return f'<!doctype html><meta charset="utf-8"><style>{darker(CSS)}{MORE}{MORE3}{BASE}{extra}</style><body>{body}</body>'.replace("../../../assets", "../../../assets")
def write(name, html): open(os.path.join(HERE, name + ".html"), "w").write(html)
def card(title, why, inner, w): return f'<div class="sc" style="width:{w}px"><h1>{title}</h1><div class="why">{why}</div>{inner}</div>'
