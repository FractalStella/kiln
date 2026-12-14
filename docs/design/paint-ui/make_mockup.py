# Writes the artboards of the Paint UI mockup (project/*.dc.html). U maps crop names to the artifact's asset urls.
import json,sys
U=json.load(open(sys.argv[1])); out=sys.argv[2]
BG='#0c0605';SURF='#160f0d';SUNK='#110b09';BORD='#a8714f';TXT='#fff4e8';T2='#e0d0c2';MUT='#b8a396';ACC='#ff7a2e';RAISED='#3a2018'
F='font-family:Inter,system-ui,sans-serif;font-size:16px;color:%s;'%TXT
def ico(c='#e0d0c2',w=18):return f'<span style="display:inline-block;width:{w}px;height:{w}px;border:2px solid {c};border-radius:5px;box-sizing:border-box;opacity:.85"></span>'
def row(inner,h=32,extra=''):return f'<div style="height:{h}px;display:flex;align-items:center;gap:10px;padding:0 12px;{extra}">{inner}</div>'
def head(t,fold=True):return row(f'<span style="color:{MUT}">{"▾" if fold else "▸"}</span><b style="font-weight:600;color:{T2}">{t}</b><span style="flex:1"></span>{ico(MUT,16)}',34,f'border-top:1px solid #3a2a22;')
def bar(l,v,col,pct):return f'<div style="margin:3px 12px;height:30px;border-radius:5px;background:{SUNK};position:relative;display:flex;align-items:center;justify-content:space-between;padding:0 10px;overflow:hidden"><div style="position:absolute;left:0;top:0;bottom:0;width:{pct}%;background:{col};opacity:.28"></div><span style="position:relative;color:{T2}">{l}</span><span style="position:relative">{v}</span></div>'
def sec(h,b,fold=True):return head(h,fold)+(b if fold else '')
def img(k,w,h,extra=''):return f'<img src="{U[k]}" style="width:{w}px;height:{h}px;{extra}">'
tgl=''.join(f'<span style="width:34px;height:30px;border-radius:5px;background:{RAISED if i==4 else SUNK};display:flex;align-items:center;justify-content:center">{ico(ACC if i==4 else T2)}</span>' for i in range(6))
colour=(f'<div style="text-align:center;padding:6px 0">{img("wheel",190,190)}</div>'
  + row(f'<span style="width:26px;height:26px;border-radius:4px;background:#b2b62b;border:2px solid {ACC}"></span><span style="width:26px;height:26px;border-radius:4px;background:#2b2320;border:1px solid {BORD}"></span>{ico()}{ico()}<span style="flex:1"></span><span style="background:{SUNK};padding:3px 8px;border-radius:5px">#b2b62b</span>',38)
  + row(f'<span style="color:{MUT}">▸</span><span style="color:{T2}">Sliders</span><span style="flex:1"></span><span style="color:{MUT}">HSV · RGB</span>',30))
strokes=''.join(row(img(f'stroke{i}',100,32,'object-fit:cover;border-radius:4px')+f'<span style="color:{ACC if i==0 else TXT}">{n}</span>',34,f'background:rgba(255,122,46,.14);box-shadow:inset 3px 0 {ACC}' if i==0 else '') for i,n in enumerate(['Hard round','Ink pen','Fine liner','Soft pencil','Hard pencil']))
brush=(row(img('stroke0',110,34,'object-fit:cover;border-radius:4px;background:#e9dccf')+f'<b style="font-weight:600">Calligraphy</b><span style="flex:1"></span>{ico(ACC)}{ico()}',44)
  + bar('Size','192.6 px','#df9a53',60)+bar('Round','22 %','#df9a53',22)+bar('Angle','40°','#df9a53',11)+bar('Hardness','100 %','#df9a53',100)
  + row(tgl,40))
brushes=strokes
layers=(row(f'<span style="background:{SUNK};border-radius:5px;padding:4px 10px;flex:1">Normal ▾</span><span style="background:{SUNK};border-radius:5px;padding:4px 10px">100 %</span>',40)
  + row(''.join(ico() for _ in range(5)),30)
  + row(f'{ico(ACC)}{img("layerthumb",30,30,"border-radius:3px")}<span>Layer 1</span>',38,'background:rgba(255,122,46,.12)')
  + row(f'{ico(ACC)}{img("layerbg",30,30,"border-radius:3px")}<span>Background</span>',38))
nav=row(f'<div style="width:100%;height:96px;border-radius:4px;background:url({U["art"]}) center/cover"></div>',104)
col=(sec('Navigator',nav,False)+sec('Colour',colour)+sec('Brush',brush)+sec('Brushes',brushes)+sec('Layers',layers))
def btn(t,a=False):return f'<span style="height:34px;padding:0 14px;display:inline-flex;align-items:center;gap:8px;border-radius:6px;{"background:%s;color:#1a0d08;font-weight:600"%ACC if a else "background:%s;border:1px solid #4a3328"%SURF}">{t}</span>'
mod=(f'<div style="height:52px;display:flex;align-items:center;gap:10px;padding:0 14px;background:{SURF};border-bottom:1px solid {BORD}">'
  +btn('canvas_1  2048 × 2048 ▾')+btn('+ New')+f'<span style="width:1px;height:26px;background:#4a3328"></span>'+btn('Edit ▾')+btn('Import ▾')+btn('View ▾')+'<span style="flex:1"></span>'+btn('Adjust')+btn('⬆ Export',True)+'</div>')
bottom=(f'<div style="height:44px;display:flex;align-items:center;gap:8px;padding:0 14px;background:{SURF};border-top:1px solid {BORD}">'+''.join(f'<span style="width:22px;height:22px;border-radius:3px;background:{c}"></span>' for c in ['#111','#333','#666','#999','#ccc','#fff','#6b3b16','#c9893a','#e8b865','#4d7a2c','#2f4f9a','#c33'])+f'<span style="width:22px"></span>{ico()}<span style="flex:1"></span><span style="background:{SUNK};padding:4px 12px;border-radius:5px">18 %</span></div>')
tools=f'<div style="width:50px;background:{SURF};border-right:1px solid {BORD}"><img src="{U["tools"]}" style="width:48px;height:862px"></div>'
canvas=f'<div style="flex:1;background:{BG};display:flex;align-items:center;justify-content:center"><img src="{U["art"]}" style="width:760px;height:760px;border:1px solid {ACC}"></div>'
right=f'<div style="width:300px;background:{SURF};border-left:1px solid {BORD};overflow:hidden">{col}</div>'
def page(title,inner,w=2000,h=1182):
    return f'''<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>{title}</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<link rel="preconnect" href="https://fonts.googleapis.com"><link href="https://fonts.googleapis.com/css2?family=Inter:wght@400;600&display=swap" rel="stylesheet">
<style>body{{margin:0}}</style>
</helmet>
{inner}
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{{"$preview":{{"width":{w},"height":{h}}}}}'>
class Component extends DCLogic {{
renderVals() {{ return {{}}; }}
}}
</script>
</body>
</html>'''
after=f'<div style="width:2000px;height:1182px;background:{BG};display:flex;flex-direction:column;{F}overflow:hidden"><img src="{U["appbar"]}" style="width:2000px;height:42px;display:block">{mod}<div style="flex:1;display:flex;min-height:0">{tools}{canvas}{right}</div>{bottom}</div>'
open(out+'/Main.dc.html','w').write(page('Paint after',after))
before=f'<img src="{U["before"]}" style="width:2000px;height:1182px;display:block">'
open(out+'/Before.dc.html','w').write(page('Paint before (real screenshot)',before))
json.dump({"v":3,"createdOnFiles":{"v":1,"at":"2026-12-14T00:45:00Z"},"title":"Paint UI redesign mockups","launch":{"view":"canvas"},"pages":[],"boards":{"Before.dc.html":{"x":0,"y":0,"w":2000,"h":1182,"title":"Before: real screenshot, v0.32.0-beta.11"},"Main.dc.html":{"x":2120,"y":0,"w":2000,"h":1182,"title":"After: one right column, one type scale"}},"order":["Before.dc.html","Main.dc.html"],"notes":{},"designSystems":[]},open(out+'/canvas.json','w'))
