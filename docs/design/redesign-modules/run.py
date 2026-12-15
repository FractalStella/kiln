import sys,os,importlib
sys.path.insert(0,'/tmp/pm/gen')
import ui
stems=sys.argv[1:]
jobs=[]
if 1:
    for s in stems:
        m=importlib.import_module(s)
        for fn,f in m.BOARDS_M:
            t,w,h,body=f()
            h5=ui.page(t,w,h,body,local=True).replace('/home/user/pm/assets/land.jpg','/tmp/pm/assets/land.svg')
            path='/tmp/pm/local/'+fn.replace('.dc.html','.html'); open(path,'w').write(h5)
            jobs.append((path,'/tmp/pm/png/'+fn.replace('.dc.html','.png'),w,h))

import json;json.dump(jobs,open('/tmp/pm/jobs.json','w'))
