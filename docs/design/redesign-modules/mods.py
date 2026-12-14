# Runner for the module redesign boards: python3 mods.py <module_file_stem> ...
# Each gen/m_<name>.py defines BOARDS_M = [(filename, fn)] where fn() returns (title, W, H, body) using ui.py helpers.
import importlib, json, os, sys
sys.path.insert(0, os.path.dirname(__file__))
import ui
OUT = '/home/user/pm/root/project'; LOCAL = '/home/user/pm/local/modules'
os.makedirs(OUT, exist_ok=True); os.makedirs(LOCAL, exist_ok=True)
for stem in sys.argv[1:]:
    m = importlib.import_module(stem)
    for fn, f in m.BOARDS_M:
        title, w, h, body = f()
        html = ui.page(title, w, h, body)
        open(f'{OUT}/{fn}', 'w').write(html)
        open(f'{LOCAL}/{fn.replace(".dc.html", ".html")}', 'w').write(ui.page(title, w, h, body, local=True))
        os.system(f'node /home/user/pm/gen/shot.js {LOCAL}/{fn.replace(".dc.html", ".html")} /home/user/pm/png/{fn.replace(".dc.html", ".png")} {w} {h} 1')
        print(fn, w, h)
