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
pins=[('A4',560,300,'Navigator floats over the canvas, 350 x 440'),('C2',250,115,'5 move controls above each dock title; disabled ones 1.6-2.7:1'),('D3',200,300,'Brush rows 46 px for a 24 px stroke, name pushed right'),('B4',130,494,'Name field truncated, Save brush wider than the field'),('C3',150,680,'Layer controls: 3 rows of unlabeled icons'),('A6',260,782,'Layer names centred, everything else left aligned'),('B1',1418,229,'16 px heading in a 13 px dock'),('E2',1530,274,'Draws-like badges: 3 colours, unselected 1.6:1'),('C4',1450,575,'Mirror X, Mirror Y, Wrap, Pen force: bare rows, no group'),('D2',1500,415,'Bar sliders: fill ratio has no scale, low affordance'),('A1',990,690,'Canvas is 24% of the width'),('D5',1840,325,'Wheel 280 px; H/S/V bars below repeat it'),('D5b',22,900,'Swatches also in the Colour dock'),('A5',700,65,'17 controls and 5 menus in one bar'),('C5',600,1161,'Two more hamburgers in the bottom bar'),('D4',112,728,'Opacity: a slider with a knob, unlike every other bar')]
dots=''.join(f'<div style="position:absolute;left:{x-14}px;top:{y-14}px;min-width:28px;height:28px;border-radius:14px;background:{ACC};color:#1a0d08;font:600 13px Inter,sans-serif;display:flex;align-items:center;justify-content:center;border:2px solid #fff;padding:0 4px;box-sizing:border-box">{k}</div>' for k,x,y,_ in pins)
legend=''.join(f'<div style="display:flex;gap:10px;margin-bottom:8px"><b style="color:{ACC};min-width:34px">{k}</b><span>{t}</span></div>' for k,_,_,t in pins)
ann=f'<div style="width:2500px;height:1182px;position:relative;background:{BG};{F}"><img src="{U["before"]}" style="width:2000px;height:1182px;display:block;position:absolute;left:0;top:0">{dots}<div style="position:absolute;left:2030px;top:20px;width:450px;font-size:15px;line-height:1.35"><b style="font-size:18px">Findings on the real screenshot</b><div style="height:12px"></div>{legend}<div style="color:{MUT};margin-top:12px">Codes match docs/design/paint-ui/critique.md</div></div></div>'
open(out+'/Annotated.dc.html','w').write(page('Paint findings',ann,2500,1182))
c=json.load(open(out+'/canvas.json'))
c['boards']['Annotated.dc.html']={"x":0,"y":1302,"w":2500,"h":1182,"title":"Findings: pins on the real screenshot"}
c['order'].insert(0,'Annotated.dc.html')
json.dump(c,open(out+'/canvas.json','w'))
def win(title,w,body,foot):
    return f'<div style="width:{w}px;background:{SURF};border:1px solid {BORD};border-radius:8px;box-shadow:0 12px 30px rgba(0,0,0,.5);overflow:hidden"><div style="height:40px;display:flex;align-items:center;padding:0 14px;border-bottom:1px solid #3a2a22"><b style="font-weight:600;color:{T2}">{title}</b><span style="flex:1"></span>{ico(MUT,18)}</div><div style="padding:14px;display:flex;flex-direction:column;gap:8px">{body}</div><div style="display:flex;justify-content:flex-end;gap:10px;padding:12px 14px;border-top:1px solid #3a2a22">{foot}</div></div>'
def b2(l,v,col,pct):return bar(l,v,col,pct).replace('margin:3px 12px','margin:0')
chip=lambda t,on=False:f'<span style="height:32px;padding:0 12px;display:inline-flex;align-items:center;border-radius:6px;background:{"rgba(255,122,46,.16)" if on else SUNK};{"box-shadow:inset 0 0 0 1px "+ACC if on else ""};color:{ACC if on else TXT}">{t}</span>'
menu_items=[('Colour','▸'),('Filters','▸'),('Palette','▸'),('Transform','▸'),('Tiling','▸')]
menu=f'<div style="width:240px;background:{SURF};border:1px solid {BORD};border-radius:8px;padding:6px;box-shadow:0 12px 30px rgba(0,0,0,.5)">'+''.join(f'<div style="height:34px;display:flex;align-items:center;gap:10px;padding:0 10px;border-radius:5px;{"background:%s"%RAISED if i==0 else ""}">{ico(["#df9a53","#5cb4ef","#a3a0f3","#25c2c2","#d58ecf"][i])}<span>{t}</span><span style="flex:1"></span><span style="color:{MUT}">{a}</span></div>' for i,(t,a) in enumerate(menu_items))+'</div>'
sub=f'<div style="width:260px;background:{SURF};border:1px solid {BORD};border-radius:8px;padding:6px;box-shadow:0 12px 30px rgba(0,0,0,.5)">'+''.join(f'<div style="height:34px;display:flex;align-items:center;gap:10px;padding:0 10px;border-radius:5px;{"background:%s"%RAISED if i==0 else ""}"><span>{t}</span><span style="flex:1"></span><span style="color:{MUT};font-size:13px">{k}</span></div>' for i,(t,k) in enumerate([('Hue and saturation…',''),('Brightness and contrast…',''),('Invert','Ctrl+I')]))+'</div>'
adjust=win('Hue and saturation',420,b2('Hue','+24°','#df9a53',57)+b2('Saturation','-12','#df9a53',44)+b2('Brightness','0','#df9a53',50)+f'<div style="color:{MUT}">Preview is live on the canvas. Applies to the selection if there is one.</div>',btn('Cancel')+btn('Apply',True))
newc=win('New canvas',560,f'<div style="display:flex;gap:8px;flex-wrap:wrap">{chip("Square 2048",True)}{chip("HD 1920 × 1080")}{chip("A4 300 dpi")}{chip("US Letter")}{chip("Icon 256")}{chip("Tile 64")}</div>'+b2('Name','canvas_2','#a3a0f3',0)+f'<div style="display:flex;gap:8px;align-items:center"><div style="flex:1">{b2("Width","2048 px","#25c2c2",0)}</div>{ico(ACC,22)}<div style="flex:1">{b2("Height","2048 px","#25c2c2",0)}</div></div>'+b2('Resolution','300 dpi','#25c2c2',0)+f'<div style="display:flex;gap:8px;align-items:center"><span style="width:48px;height:48px;background:#fff;border:1px solid {ACC}"></span><span style="color:{MUT}">2048 × 2048 px, 16 MB per layer</span></div>',btn('Cancel')+btn('Create canvas',True))
keys=win('Paint shortcuts',560,f'<div style="display:flex;gap:8px;align-items:center"><span style="color:{T2}">Key set</span><span style="flex:1"></span>{chip("Kiln",True)}{chip("Photoshop")}{chip("Custom")}</div>'+b2('Search','','#a3a0f3',0)+''.join(f'<div style="height:32px;display:flex;align-items:center;gap:10px"><span>{a}</span><span style="flex:1"></span><span style="border:1px solid {MUT};border-radius:4px;padding:1px 8px;font-size:13px;color:{T2}">{k}</span></div>' for a,k in [('Brush','B'),('Eraser','E'),('Fill','G'),('Undo','Ctrl+Z')]),btn('Reset all')+btn('Done',True))
dele=win('Delete canvas',420,f'<div>Delete <b>canvas_1</b> for good? Its 2 layers go too. This cannot be undone.</div>',btn('Cancel')+f'<span style="height:34px;padding:0 14px;display:inline-flex;align-items:center;border-radius:6px;background:#8a2a22;color:{TXT};font-weight:600">Delete canvas</span>')
wins=f'<div style="width:2000px;height:1000px;background:{BG};{F}position:relative"><div style="position:absolute;left:30px;top:20px;color:{ACC};font-weight:600">One window frame for every panel: Adjust menu, Hue and saturation panel, New canvas, Shortcuts, Delete</div><div style="position:absolute;left:40px;top:70px;display:flex;gap:6px">{menu}{sub}</div><div style="position:absolute;left:600px;top:70px">{adjust}</div><div style="position:absolute;left:1100px;top:70px">{newc}</div><div style="position:absolute;left:40px;top:430px">{keys}</div><div style="position:absolute;left:660px;top:430px">{dele}</div></div>'
open(out+'/Windows.dc.html','w').write(page('Paint windows',wins,2000,1000))
c=json.load(open(out+'/canvas.json'))
c['boards']['Windows.dc.html']={"x":2120,"y":1302,"w":2000,"h":1000,"title":"Windows and panels: one frame, Adjust as a menu"}
c['order'].append('Windows.dc.html')
json.dump(c,open(out+'/canvas.json','w'))
# ---- Modern direction board ----
def pill(t,w=None,on=False,ic=True):return f'<span style="height:32px;padding:0 12px;display:inline-flex;align-items:center;gap:8px;border-radius:16px;background:{"rgba(255,122,46,.16)" if on else "#241713"};color:{ACC if on else TXT};{("min-width:%dpx;justify-content:center;"%w) if w else ""}">{t}</span>'
def rail(label,pct,col):
    return f'<div style="position:absolute;width:30px;height:210px;border-radius:15px;background:#1c1411;box-shadow:0 4px 14px rgba(0,0,0,.5)"><div style="position:absolute;left:0;right:0;bottom:0;height:{pct}%;border-radius:15px;background:{col};opacity:.55"></div><div style="position:absolute;left:3px;right:3px;bottom:calc({pct}% - 12px);height:24px;border-radius:12px;background:{TXT}"></div></div>'
tiles=''.join(f'<div style="border-radius:10px;background:{"rgba(255,122,46,.14)" if i==0 else "#241713"};{"box-shadow:inset 0 0 0 1.5px "+ACC if i==0 else ""};padding:8px;display:flex;flex-direction:column;gap:6px;align-items:center"><img src="{U["stroke%d"%(i%5)]}" style="width:100%;height:44px;object-fit:cover;border-radius:6px;background:#e9dccf"><span style="font-size:14px;color:{ACC if i==0 else T2}">{n}</span></div>' for i,n in enumerate(['Hard round','Ink pen','Fine liner','Soft pencil','Hard pencil','Calligraphy']))
brushpop=f'<div style="position:absolute;left:150px;top:112px;width:400px;border-radius:14px;background:#1c1411;box-shadow:0 18px 44px rgba(0,0,0,.65);padding:14px"><div style="display:flex;gap:8px;margin-bottom:12px">{pill("Ink",None,True)}{pill("Pencil")}{pill("Paint")}{pill("Mine")}<span style="flex:1"></span>{pill("Search")}</div><div style="display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:10px">{tiles}</div></div>'
sw=''.join(f'<span style="width:30px;height:30px;border-radius:15px;background:{c}"></span>' for c in ['#111','#555','#999','#fff','#6b3b16','#c9893a','#e8b865','#4d7a2c','#2f4f9a','#c33','#b2b62b','#d58ecf'])
colpop=f'<div style="position:absolute;right:20px;top:112px;width:300px;border-radius:14px;background:#1c1411;box-shadow:0 18px 44px rgba(0,0,0,.65);padding:14px;display:flex;flex-direction:column;gap:12px;align-items:center"><img src="{U["wheel"]}" style="width:230px;height:230px"><div style="display:flex;gap:8px;align-items:center;width:100%"><span style="width:32px;height:32px;border-radius:16px;background:#b2b62b;box-shadow:0 0 0 2px {ACC}"></span><span style="width:32px;height:32px;border-radius:16px;background:#2b2320"></span><span style="flex:1"></span><span style="background:{SUNK};padding:5px 12px;border-radius:8px">#b2b62b</span></div><div style="display:flex;flex-wrap:wrap;gap:8px;width:100%">{sw}</div></div>'
lay=lambda n,im,on:f'<div style="height:56px;border-radius:10px;display:flex;align-items:center;gap:12px;padding:0 10px;background:{"rgba(255,122,46,.12)" if on else "transparent"}">{ico(ACC if on else MUT,20)}<img src="{U[im]}" style="width:40px;height:40px;border-radius:6px"><span>{n}</span><span style="flex:1"></span>{ico(MUT,16)}</div>'
layers_dock=f'<div style="width:280px;background:{SURF};padding:12px;display:flex;flex-direction:column;gap:8px"><div style="display:flex;align-items:center;gap:8px"><b style="font-weight:600;color:{T2}">Layers</b><span style="flex:1"></span>{ico(MUT,20)}{ico(MUT,20)}</div><div style="display:flex;gap:8px"><span style="flex:1;height:32px;border-radius:8px;background:#241713;display:flex;align-items:center;padding:0 12px">Normal ▾</span><span style="width:80px;height:32px;border-radius:8px;background:#241713;display:flex;align-items:center;justify-content:center">100 %</span></div>{lay("Layer 1","layerthumb",True)}{lay("Background","layerbg",False)}<div style="flex:1"></div><div style="align-self:flex-end;width:44px;height:44px;border-radius:22px;background:{ACC};color:#1a0d08;font-size:26px;display:flex;align-items:center;justify-content:center">+</div></div>'
ctx=f'<div style="position:absolute;left:50%;transform:translateX(-50%);top:12px;height:52px;border-radius:26px;background:#1c1411;box-shadow:0 8px 24px rgba(0,0,0,.55);display:flex;align-items:center;gap:10px;padding:0 14px"><img src="{U["stroke0"]}" style="width:92px;height:38px;object-fit:cover;border-radius:19px;background:#e9dccf"><b style="font-weight:600">Calligraphy</b>{pill("Size  192 px",120)}{pill("Opacity  100 %",130)}{pill("Flow  80 %",110)}<span style="width:1px;height:26px;background:#3a2a22"></span>{ico(T2,22)}{ico(T2,22)}{ico(ACC,22)}</div>'
canv=f'<div style="flex:1;position:relative;background:{BG};display:flex;align-items:center;justify-content:center"><img src="{U["art"]}" style="width:780px;height:780px;margin-top:40px">{ctx}<div style="position:absolute;left:16px;top:300px">{rail("size",62,"#df9a53")}</div><div style="position:absolute;left:16px;top:540px">{rail("op",100,"#df9a53")}</div><div style="position:absolute;left:62px;top:332px;width:{40}px;height:{40}px;border-radius:50%;border:2px solid {TXT};opacity:.8"></div>{brushpop}{colpop}</div>'
topm=f'<div style="height:52px;display:flex;align-items:center;gap:10px;padding:0 14px;background:{SURF}">{btn("canvas_1 ▾")}{btn("Edit ▾")}{btn("Import ▾")}{btn("View ▾")}{btn("Adjust ▾")}<span style="flex:1"></span><span style="width:40px;height:40px;border-radius:20px;background:#b2b62b;box-shadow:0 0 0 3px {ACC}, 8px 8px 0 -2px #2b2320"></span><span style="width:12px"></span>{btn("⬆ Export",True)}</div>'
modern=f'<div style="width:2000px;height:1182px;background:{BG};display:flex;flex-direction:column;{F}overflow:hidden"><img src="{U["appbar"]}" style="width:2000px;height:42px;display:block">{topm}<div style="flex:1;display:flex;min-height:0"><div style="width:50px;background:{SURF}"><img src="{U["tools"]}" style="width:48px;height:862px"></div>{canv}{layers_dock}</div>{bottom}</div>'
open(out+'/Modern.dc.html','w').write(page('Paint modern direction',modern))
c=json.load(open(out+'/canvas.json'))
c['boards']['Modern.dc.html']={"x":4240,"y":0,"w":2000,"h":1182,"title":"Modern: contextual bar, rails, popovers, Layers the only dock"}
c['order'].append('Modern.dc.html')
json.dump(c,open(out+'/canvas.json','w'))
