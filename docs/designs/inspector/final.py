import os
from rail3 import *

JOIN = '''
.joined .panel{height:820px;padding:0}
.joined .railwrap{flex:1;min-height:0;border-top:1px solid #251d1b}
.joined .rail{background:#050404;border-right:0;padding:0;gap:0;width:62px;min-height:0;position:relative}
.joined .rail:after{content:"";position:absolute;top:0;bottom:0;right:0;width:1px;background:#251d1b}
.joined .stop{height:58px;justify-content:center;padding:0;border-left:0}
.joined .stop.on{background:var(--deep,#0c0909);z-index:1;box-shadow:inset 3px 0 0 var(--c),inset 0 -1px 0 #251d1b,inset 0 1px 0 #251d1b}
.joined .stop:first-child.on{box-shadow:inset 3px 0 0 var(--c),inset 0 -1px 0 #251d1b}
.joined .stop.first-of-script{margin-top:0;box-shadow:inset 0 1px 0 #342824}.joined .stop.first-of-script.on{box-shadow:inset 3px 0 0 var(--c),inset 0 1px 0 #342824}
.joined .railbody{background:#0c0909;padding-top:0}
.joined .pagehead{height:58px;align-items:center;background:transparent;border-bottom:1px solid #251d1b;padding:0 12px}
.joined .pagehead b{font-size:16px}
'''
def rail_joined(items, on, changed=()):
    out = ""
    for icon_, name, c in items:
        pip = '<b class="pip"></b>' if name in changed else ""
        extra = " first-of-script" if name == "Script" else ""
        out += f'<div class="stop{" on" if name == on else ""}{extra}" style="--c:{c}">{ic(icon_, c, 19)}<span>{name}</span>{pip}</div>'
    return f'<div class="rail">{out}</div>'

def joined(on):
    body = j_main()
    old_rail = body[body.index('<div class="rail">'):body.index('<div class="railbody pages">')]
    body = body.replace(old_rail, rail_joined(HOME, "Main", ("Move",)))
    a = body.index('<div class="foot">'); b = body.index('</div></div>', a) + len('</div>')
    return body[:a] + body[a:].replace(body[a:b + 6], "", 1) if False else body[:a] + "</div></div>"

if __name__ == "__main__":
    css = darker(CSS) + MORE + MORE3 + JOIN
    html = doc(css, '<div class="col joined"><h1>Joined rail</h1><div class="why">The rail runs from the search box to the bottom edge. The picked stop flows into its page, and the page title is exactly as tall as one stop.</div><div class="panel">' + joined("Main") + '</div></div>')
    open(os.path.join(HERE, "final-rail.html"), "w").write(html)
