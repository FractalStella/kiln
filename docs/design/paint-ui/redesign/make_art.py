import math,random
random.seed(7)
W,H=1920,1080
def ridge(y0,amp,seed,step=40,rough=0.5):
    r=random.Random(seed);pts=[];y=y0
    for x in range(-40,W+80,step):
        y=y0+amp*math.sin(x/310+seed)+amp*0.5*math.sin(x/97+seed*2)+r.uniform(-amp*rough*0.3,amp*rough*0.3)
        pts.append((x,y))
    d='M-40,%d '%H+' '.join('L%.0f,%.0f'%p for p in pts)+' L%d,%d Z'%(W+80,H)
    return d
def pine(x,y,h,c,shade):
    w=h*0.36;s=''
    for i in range(4):
        t=i/4;yy=y-h*t*0.85;ww=w*(1-t*0.7)
        s+=f'<path d="M{x-ww:.0f},{yy:.0f} L{x:.0f},{yy-h*0.38:.0f} L{x+ww:.0f},{yy:.0f} Z" fill="{c}"/>'
        s+=f'<path d="M{x:.0f},{yy-h*0.38:.0f} L{x+ww:.0f},{yy:.0f} L{x+ww*0.15:.0f},{yy:.0f} Z" fill="{shade}"/>'
    s+=f'<rect x="{x-w*0.07:.0f}" y="{y-2:.0f}" width="{w*0.14:.0f}" height="{h*0.12:.0f}" fill="#1a1410"/>'
    return s
o=[f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}">',
'<defs><linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#1f3b5c"/><stop offset=".55" stop-color="#6a6f8e"/><stop offset=".8" stop-color="#e9a46a"/><stop offset="1" stop-color="#f6c98a"/></linearGradient>',
'<radialGradient id="sun" cx=".5" cy=".5" r=".5"><stop offset="0" stop-color="#fff1cf"/><stop offset=".25" stop-color="#ffd58a" stop-opacity=".9"/><stop offset="1" stop-color="#ffb066" stop-opacity="0"/></radialGradient>',
'<linearGradient id="mist" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#f2b67c" stop-opacity="0"/><stop offset="1" stop-color="#f2b67c" stop-opacity=".55"/></linearGradient></defs>',
f'<rect width="{W}" height="{H}" fill="url(#sky)"/>',
'<circle cx="1330" cy="560" r="330" fill="url(#sun)"/><circle cx="1330" cy="560" r="62" fill="#fff4dc"/>']
# clouds
for cx,cy,s in [(380,230,1),(900,170,.7),(1600,290,.9)]:
    o.append(f'<g fill="#f4c9a6" opacity=".55">'+''.join(f'<ellipse cx="{cx+dx*s:.0f}" cy="{cy+dy*s:.0f}" rx="{rx*s:.0f}" ry="{ry*s:.0f}"/>' for dx,dy,rx,ry in [(0,0,150,26),(60,-22,90,30),(-70,-10,70,22),(150,6,80,16)])+'</g>')
o.append(f'<path d="{ridge(600,60,1,30,1)}" fill="#8f7fa0"/>')
o.append(f'<path d="{ridge(640,40,2,40)}" fill="#7a6e93"/>')
o.append(f'<rect y="560" width="{W}" height="200" fill="url(#mist)"/>')
o.append(f'<path d="{ridge(720,45,3,40)}" fill="#4f6d78"/>')
for i in range(40):
    x=random.uniform(0,W);o.append(pine(x,760+random.uniform(-15,25),random.uniform(50,80),'#3f5b62','#4d6c70'))
o.append(f'<path d="{ridge(800,35,4,40)}" fill="#2f4a46"/>')
for i in range(26):
    x=random.uniform(0,W);o.append(pine(x,850+random.uniform(-10,30),random.uniform(90,140),'#24392f','#2f4a3b'))
o.append(f'<path d="{ridge(900,30,5,40)}" fill="#1c2b22"/>')
# path
o.append('<path d="M760,1080 C820,1000 900,960 1010,930 C1120,905 1180,900 1240,896 L1262,900 C1200,912 1120,930 1060,960 C980,1000 930,1040 900,1080 Z" fill="#c98a52" opacity=".85"/>')
for x,h in [(120,330),(260,260),(1750,360),(1600,250),(1880,300)]:
    o.append(pine(x,1080,h,'#121b15','#1b281f'))
# ink sketch layer: unfinished tree outlines + character guide
o.append('<g fill="none" stroke="#1d1410" stroke-width="3" stroke-linecap="round" opacity=".8"><path d="M560,1000 L600,760 L640,1000"/><path d="M520,930 L600,800 L690,930"/><path d="M540,880 Q600,760 670,870"/></g>')
o.append('<g fill="none" stroke="#7fe0ff" stroke-width="2" stroke-dasharray="6 6" opacity=".7"><rect x="980" y="770" width="90" height="140" rx="6"/><circle cx="1025" cy="800" r="20"/></g>')
o.append('</svg>')
open('/tmp/pm/assets/land.svg','w').write(''.join(o))
