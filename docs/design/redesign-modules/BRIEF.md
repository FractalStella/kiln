# Brief: redesign Kiln modules in the Paint redesign's style

Kiln is a desktop suite of game-making tools (Rust, egui), warm dark "forge" theme. The owner said the UI looked amateur; a redesign of the Paint module was approved and must now be applied to every kept module. Your job: produce one realistic, full-screen mockup board per module assigned to you (1920x1080), in exactly the same design system, showing what that module looks like redesigned. Mockups only: do NOT edit anything under /home/user/kiln.

## Look at the approved Paint redesign first (Read these PNGs)
- /home/user/pm/Main.png (the workspace the owner likes most), /home/user/pm/System.png (panel frame, sizes, palette), /home/user/pm/Behaviour.png (UX rules), /home/user/pm/Tools.png, /home/user/pm/InUse.png.
- Notes: /home/user/kiln/docs/design/paint-ui/redesign/README.md (read it whole, it is short).

## Rules the boards must follow
- Quiet chrome: warm charcoal surfaces from `C` in ui.py; ember orange (#ff7a2e) only for what is current (active tab underline, active tool) and the one filled main action (C['fill'], e.g. Export, Play, Commit) at the right of the module bar. Selected rows: C['sel'] fill + 2 px C['t2'] left edge.
- Icons over text, in their group colour (C['g1']..C['g8']); related things share a colour. Every icon-only button has a label (ibtn does it).
- One panel frame for every panel: use `panel(tabs, body, footer=...)` from ui.py. Docks are split by dark gaps (`split()`), never outlines. 8 px inset everywhere. Rows 28 to 34 px, controls 22 px, 12 px text, 11 px for units and keys.
- Layout: the work gets the room (scene, document, list); tools take little space. Module bar: document or project name on the left, a few actions and the ONE main action on the right; rarely used actions in a ⋯ menu. Status bar at the bottom with real facts only.
- Module scope: inside a module, follow the habits of the apps its users know (a 3D modeller like the common 3D apps, a level editor like common level/tile editors, a story editor like writing tools, a board like kanban tools, git like common git clients), but give it Kiln's identity (the game-making context: links to where things are used in the game/project, the project palette, etc.). Do not copy any one app 1:1. Module names are generic; never name a real product in the UI.
- Sentence case, short labels, units next to numbers, no filler text, no invented features that Kiln does not have unless clearly small and obviously needed; prefer laying out the features the module really has (read its note and code).
- Believable sample content for a small indie game project ("Forest jam": a 2D forest platformer with a fox hero).

## Where the module's real features are
- Old note: /home/user/kiln/docs/modules/old/<Name>.md (may be stale; code wins). Code: /home/user/kiln/src/modules/<dir>/. Use `grep`/`head` sparingly: read only what you need to list the module's real panels, tools and actions. Global guide: /home/user/kiln/docs/design.md (Forge section at its end matters for Forge).

## How to build
- Helpers: /home/user/pm/gen/ui.py (read it: C, P icons, ic, ibtn, panel, split, shell_bar(w, active, open_mods), status_bar, icon_strip, menu_list, ctx_bar, bar, seg, chk, keycap, field, toggle, qa, page...). Add icons you need to `P` inside your own file (`ui.P.update({...})`), 24x24 stroke paths.
- Write ONE file per group: /home/user/pm/gen/m_<group>.py, starting with `from ui import *` and defining functions that return `(title, 1920, 1080, body)`, and `BOARDS_M = [('M-<Name>.dc.html', fn), ...]`. The body is one root `<div class="k" style="width:1920px;height:1080px;...">` like board_wide() in ui.py. Write your own module bar (copy module_bar's pattern) with the module's own document/project and main action; the shell bar uses shell_bar(1920, active='<Name>', open_mods=[...]).
- Inline styles only (no new <style> blocks). Pictures: draw with CSS/inline SVG; you may use the art image via `url({BLOB})` where a painting/texture fits.
- Render: `cd /home/user/pm/gen && python3 mods.py m_<group>` writes PNGs to /home/user/pm/png/M-<Name>.png. Read each PNG once, fix clear faults (overlaps, cut text, empty holes, misaligned margins), render again. At most 2 fix rounds.

## Report back (under 250 words)
For each module: the board file, 3 to 5 lines on the layout choices and what Kiln-specific identity it shows, and any real feature you could not place.
