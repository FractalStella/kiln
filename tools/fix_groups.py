import re,subprocess,sys,json
m=json.loads(sys.argv[1])  # old -> [mod, tab]
files=subprocess.run(['git','grep','-l','-I','-E',r'(tabs|modules)::\{','--','src','tests'],capture_output=True,text=True).stdout.split()
def split_items(body):
    items=[];d=0;cur=''
    for ch in body:
        if ch=='{': d+=1
        if ch=='}': d-=1
        if ch==',' and d==0: items.append(cur.strip()); cur=''
        else: cur+=ch
    if cur.strip(): items.append(cur.strip())
    return items
for p in files:
    s=open(p).read(); o=s
    def fix(mt):
        items=split_items(mt.group(2)); out=[]
        for it in items:
            mm=re.match(r'([a-z0-9_]+)(::.*)?$',it,re.S)
            if mm and mm.group(1) in m and not (mm.group(2) or '').startswith('::tabs::'):
                mod,tab=m[mm.group(1)]
                rest=mm.group(2) or ''
                if rest: out.append(f'{mod}::tabs::{tab}{rest}')
                elif tab==mm.group(1): out.append(f'{mod}::tabs::{tab}')
                else: out.append(f'{mod}::tabs::{tab} as {mm.group(1)}')
            else: out.append(it)
        return mt.group(1)+'::{'+', '.join(out)+'}'
    s=re.sub(r'\b(tabs|modules)::\{((?:[^{}]|\{[^{}]*(?:\{[^{}]*\}[^{}]*)*\})*)\}',fix,s)
    if s!=o: open(p,'w').write(s); print('fixed',p)
