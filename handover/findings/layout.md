# UI audit: layout, docking, menus, layout shifts, dense panels

Date 2026-12-21. Source: FractalStella/kiln `release` (c6d4937). Covers points 2, 3, 4, 6, 10 of the owner's list.
Method: three read-only code surveys (grep and file reads). Nothing was run, no screenshots were taken (the app is not built in the cloud container; CI builds only), so every behaviour below comes from code and docs, and anything marked (unverified) was not checked. Builds on /mnt/project-files/ui-solidity/ (Blender HIG: "no layout jumps"; Unity: windows dockable, layouts persist; "behaviour defined once").

## Headline
- Paint is the only module on the full shared dock host. Everything else is a lesser or separate system.
- There are 5 docking approaches, 10+ tab strips, 3 menu styles, and one help system that only Paint uses.
- `movable.rs:1` claims "every module's docks go through movable, never their own copy". That is false today.
- The task list already knows this (tasks.md, "Docks everywhere on the shared host", owner 2026-12-17). This audit widens it to menus, help and layout stability.

## 1. Paint baseline (what the others must match)
Files: src/ui/dock.rs (560), dock/host.rs (701), tree.rs (721), adaptive.rs (179), workspace.rs (183), flyout.rs (188), movable.rs (191). Wiring: src/modules/paint/tabs/paint/docks.rs.
User can:
- Drag any panel's tab to: a window edge (new column/row), a group's middle (add tab), a group's outer quarter (split), a seam between docks, or anywhere else (float). Works at any tree depth. Landing zone lights up.
- Resize by seams and edges. Floats have corner-grip resize, are clamped to screen, fold to a header-only tab.
- Fold a dock, or use the dock menu (Move up/down, Move to other side, Hide). Top-bar Docks menu shows/hides a family.
- Switch built-in templates (6) and saved workspaces: Save as, Reset, Delete. Force layout: Follow window / Docks / Icon strips.
- On narrow windows docks narrow, then fold to icon strips opening pinnable cards (adaptive.rs, based on room not breakpoints). Narrowed width never overwrites saved width.
- Layout persists (insert_persisted, host.rs:54).
Every panel uses one frame: `dock::show` / `PanelSpec` (28 px header with tabs, menu, fold; control rows; body; footer).
Doc drift: docs/modules/Paint.md:26 vs :93/:115 contradict each other on arrows and floats. Code wins.

## 2. Every separate docking / layout implementation
| # | Implementation | Files (lines) | Used by | Lacks versus Paint |
|---|---|---|---|---|
| A | Full host (baseline) | ui/dock/host.rs, tree.rs, adaptive.rs, workspace.rs | Paint only | n/a |
| B | Forge's own docks | forge/tabs/forge/core/docking.rs (952), dock_tabs.rs (259), forge_ui.rs (751), panels.rs (2734 incl. bodies) | Forge | Only 3 docks (Parts, Traits, Shelf), no tree, no splits, no seam drops, no float split, no adaptive folding, fixed per-dock widths/float geometry (docking.rs:102-123). Own 8 workspaces (WORKSPACES :271) and layouts (:770), own hand-drawn switcher (forge.rs:877-898) instead of workspace::switcher. Own Reset (:930). Reuses only movable::zones and zone_at. |
| C | `dock::movable` | ui/dock/movable.rs (191) | Model (Pose pose.rs:429, Rooms rooms.rs:1839), Board (board.rs:2400,2958), Team (team.rs:282), Notes (notes.rs:561,751), Git projects (projects.rs:685,760), Settings Customize (customize.rs:270,336), Brushes (brushes.rs:674,808), Fonts (font.rs:2175-2217) | Moves a panel to left/right/bottom edge or a float only. No seams, splits, folding, templates, workspaces, reset. Resize is plain egui panel resize. |
| D | `dock::show` panel inside a fixed egui Panel | dock.rs + module Panels | Level/Model scene3d (src/gfx/scene3d/docks.rs), Rig, Story, Fonts, Refboard, Brushes | Same frame as Paint, but position fixed, no move, no reset. |
| E | Raw `egui::Panel` sides, resize only | per module | audio (13 hits), texture (12), scribe, rig, story, pixel, tiles, scenes, refboard, present, particles, jams, cut, uidesign, code, assets, vector, playtest, photo, database | No drag, float, fold, template, reset, fold button, panel menu. Widths set per module, some computed from window width (particles.rs:935, generate.rs:281). `dock::side_panel` + `size::DOCK_*` tokens used at only 3 call sites (model/rooms/plan.rs:702,710; fonts/font.rs:1228). Whether widths persist across restarts: (unverified). |
Level, Mind, Translate: layout mechanism not checked (unverified).

### Module table
| Module | System | Move panels | Resize persisted | Reset layout | Floats |
|---|---|---|---|---|---|
| Paint | A | yes, full | yes | yes (workspace Reset) | yes |
| Forge | B | between 3 zones | (unverified; widths are constants) | yes (own) | yes (fixed size) |
| Model Pose/Rooms | C + D + side_panel | movable panels only | place yes, width (unverified) | no | yes |
| Board, Brushes, Notes, Fonts, Team, Git, Settings | C + E | movable panels only | place yes, width (unverified) | no | yes |
| Level, Rig, Story, Refboard | D | no | (unverified) | no | no |
| audio, texture, scribe, pixel, tiles, scenes, present, particles, jams, cut, uidesign, code, assets, vector, playtest, photo, database | E | no | (unverified) | no | no |

### Tab strips (all different code)
1. Shell module tabs: app/shell/tab_strip.rs (911), tab_shape in shell.rs:61, overflow "More".
2. Paint canvas tabs: paint/tabs/paint/canvas_tabs.rs (193).
3. Board tabs: board.rs:3317 tab_strip.
4. Forge scene tabs: forge/stage/view.rs:134 scene_tabs + tab_chip :1475; forge_ui::tab_chip_icon (forge_ui.rs:590) used by code.rs and stage/view.rs.
5. Forge dock tabs: core/dock_tabs.rs.
6. Dock header tabs: dock.rs (tab_width, icon_tab_width) for Paint and movable modules.
7. theme/glyphs.rs:273 tab_bar: shared helper, used by one module only (model pose/panels.rs).
8. Forge console/problems tabs (debug/console.rs, script/problems.rs), node_tab in panels.rs, tasks/tests/snippets tabs in script/code_tools.rs.
9. theme/widgets.rs:829 segmented_str, possibly used as tabs (unverified).
Matches the owner's "Forge has 4 different tab systems": confirmed, and the rest of the app adds more.

## 3. Global layout per module
Shared shell: top bar (burger, Home tab, module tabs; right side: module bar_end, Help F1, Settings popup, user chip, undo/redo, Search Ctrl+K). tab_strip.rs:36 and :825. No shell status bar: each module draws its own, or none.
| Module | Left | Top | Right | Bottom | Status bar |
|---|---|---|---|---|---|
| Paint | tool rail (theme::rail) | tool/options bars | docks | docks | yes (theme::bar) |
| Brushes | props Panel + dock | bar_card | none | previews dock | none |
| Model | tools (side_panel) | top_bar | props | movable | none |
| Level | build_tools | top_bar | side + outliner | Panel | yes (dock_bar) |
| Rig | layers dock | top + options | inspector | timeline | yes (hand-built Panel, rig2d/chrome.rs:237) |
| Forge | own docks | eng_bar (menu bar + transport) | own docks | own docks | none found |
| Code | file tree | top_bar | none | bottom panel | none |
| Board | none | tabs + top_bar | movable detail | none | none |
| Notes | movable host | top_bar | movable host | none | yes |
| Story | left + ink | top_bar | right | none | yes |
| Git | none | top_bar | none | none | none |
| Team | none | top_bar | movable | none | none |
| Fonts | tools | top + options | info | none | yes |
| Refboard | none | none | side | palette | yes |
| Settings | none | top_bar | none | none | none |
Legitimate specialist differences: Paint's left tool rail, Forge's engine bar with transport, Rig's bottom timeline, Code's file tree, Board/Git/Team as page-like screens.
Accidental drift: menus (section 4), status bar present in 7 modules and missing in 8 (each hand-built), different side panel widths and sizes, only Paint remappable shortcuts, only Paint has a workspace/layout menu (Forge has a different one).
Missing shared skeleton: nothing defines "tool column left? options bar top? inspector right? status bottom?" so a user moving from Paint to Model to Forge sees different rails, bars and heights. A common frame (module bar slots, optional rail, dock areas, status bar slot) is the thing to add.
Doc drift: docs/design.md:36-37 says module bar = mode+document left, main action right, rare actions in a "..." menu. That is followed broadly, but menus themselves are not specified. design.md:166 presents adaptive docks and saved workspaces as Kiln-wide, while adaptive is only in Paint (and a layout chooser in Settings > Customize).

## 4. Burger / menus per module
Shell burger (tab_strip.rs:825, tinted with module colour): File submenu (shell file entries, then Tab::file_items under module name, then Preferences, Help F1, Feature usage, About), then the module's `Tab::menus`. Hooks at src/modules/mod.rs:635-654.
Reality:
- Only Paint (paint.rs:696) feeds the burger with Edit, Image, Layer, Select, Filter, View. Paint also has the workspace switcher and "Keyboard shortcuts…". Paint is the only Tab implementing `Tab::actions`, so the only one with remappable shortcuts in F1.
- Forge has no burger content except File. It draws its own text menu bar (File, Edit, History, Project, Debug, Editor, Help) in its own bar (core/menubar.rs:27-128, forge.rs:805), collapsing to a "Menu" button when compact. Its Layout submenu (scene_ops.rs:964), Help and shortcuts are separate from the shell. Whether F1 shows the shell window or Forge's help on Forge: (unverified).
- Every other module: burger shows File only. Their menus are "..." (`theme::more_menu`, widgets.rs:847) in the module bar, with ad hoc tooltips ("More", "Board", "Notebook", "Effect"...) and 1 to 18 hand-placed `menu_button`s inside panels (Rig 18, Board 16, Code 3).
- No module except Paint and Forge has a Window/Layout/Reset-layout menu. Settings > Customize has an adaptive layout chooser.
- Looks differ: burger is a filled tinted bordered button, Forge's menus are transparent with hover fill, `more_menu` is a tool_button.
- Hidden modules (Scribe, audio wavedit) use raw `egui::MenuBar` (wavedit.rs:748, scribe/word.rs:379), a fourth style.
Answer to point 4 ("if each module has a burger"): every module has the shell burger, but only Paint puts module menus in it; Forge opts out with its own bar.
Standard to move to (Paint's): burger carries File, Edit, View/Window (panels, layouts, reset), module menus, Help; "..." only for rare per-screen actions; nothing module-specific draws its own menu bar.

## 5. Layout shifts (point 6)
There is no general stable-layout rule. design.md:166-167 only covers adaptive docks ("nothing cut or pushed off screen") and panel_check::paint_layout_rules checks Paint only. Blender's HIG rule ("no layout jumps or pop-in") has no equivalent. Helpers that exist: theme::fixed_panel (glyphs.rs:245, stops a resizable panel growing each frame), theme::bar wraps instead of cutting (bars.rs:100), theme::rail floating scrollbar (bars.rs:248). No helper reserves space for conditional rows or changing status text.
Candidates (from code, not seen on screen):
1. src/ui/theme.rs:241 sets scroll.floating=false app-wide. A list that overflows gains a 10 px scrollbar, narrowing content and re-wrapping it. Only theme::rail opts out. Biggest global cause.
2. forge/assets/library_bar.rs:368-400 "Add to scene" / "Attach to node" appear by selection and file type.
3. forge/anim/anim_panel.rs:395-402 swaps empty view for track editor on selection; :279 and :1259 selection-dependent sections; :1457 auto_shrink; :564 auto-sized "Picked key" window.
4. Collapsing headers push content: forge/debug/profiler.rs:396,401 (header label changes with scene cost), forge/assets/assets.rs:471, forge/project/desk_export.rs:214.
5. Content-sized Forge windows: asset_lib.rs:227, inspect/editor_prefs.rs:580, assets/parts_ui.rs:352,400,423; Board board.rs:3125.
6. board/tabs/board.rs:1910-1915 column width and min height flip with col.folded; :1981 auto_shrink.
7. Popups with min width that grow with content: board.rs:2793,3814,3894; rig/rig2d/chrome.rs:117,134,155; model/rooms.rs:1770, pose.rs:321; audio/wavedit.rs:750-777; present.rs:821,1698.
8. rig/rig2d/inspector.rs:200 set_min_width(keys) recomputed per frame: label column jumps with selection.
9. jams.rs:1169 right panel size_range(380..=560) resizes to content.
10. paint/layers.rs:557,1145 mask rows only when a layer has a mask (row height varies, unverified).
11. model/rooms/plan.rs:706,714 and pose.rs:437,459 inspector content depends on selection inside a scroll.
12. Status text (e.g. app/shell/usage_window.rs:301) has no fixed width or reservation (unverified).
Not checked: Paint bar/dock label changes, Level, Brushes, Forge Stage inspector, Model viewport overlays. Real shifts need a screenshot pass of selecting/deselecting in each module.

## 6. Dense / unreadable panels (point 10)
Forge "Stage help": forge/tabs/forge/core/help.rs:36-122, opened at forge.rs:1196, a free window 560x520 with two tabs.
- Controls tab: two flat Grids, no search or collapse. "Mouse (style)" 6 rows hard-coded per NavStyle (:6-34; the 3 styles are mostly identical). "Keys" = settings ACTIONS table plus 21 hard-coded rows (:70-90), some compound ("Step over, step into, step out"), Ctrl+C/V twice. About 30 rows, 250 words. Key strings are literals, not read from ui::keymap (breaks design.md:57), so remapped keys show wrong.
- Nodes tab: search + scroll of ~58 node kinds (kinds.rs:93+), Ember chip plus one-line truncated blurb. `Kind.group` exists (kinds.rs:78) but is unused. About 350 words.
Other text-heavy places: about 24 modules still implement the old monospace `Tab::help()` (marked OLD, mod.rs:657; mostly one-liners), Forge About Kiln (editor_prefs.rs:580), asset library blurb (asset_lib.rs:227), rig chan_help (rig2d/chrome.rs:66), Forge profiler/console (dense by nature). Tours: none found (unverified).
What the shared kit already offers and Forge ignores: the F1 window (shell/windows.rs:43-52) lists a tab's Actions with keys from keymap; src/ui/shortcuts_window.rs (640 px, search, click a key to rebind, saved to shortcuts.json) used by Paint only; src/ui/markdown.rs used only by Board and Notes; theme::section headers are static (no collapsing variant).
Direction (finding, not a plan): Forge help groups into Navigation / Selection and editing / Files and scenes / Run and debug / Script editing; keys read from the keymap; Nodes grouped by Kind.group. The wider fix is the shared F1/shortcut window for all modules, with Forge's actions registered through Tab::actions.

## 7. What each module needs to reach Paint's level
- Forge: replace docking.rs, dock_tabs.rs, hand-drawn workspace switcher with dock::host + workspace; map Parts/Traits/Shelf to dock groups; drop fixed widths; adopt shared tabs; move menu bar into burger (File/Edit/View/Window/Help) with keymap-backed actions; replace Stage help. Largest job (~4k lines touched), last, as tasks.md already says.
- movable users (Model, Board, Team, Notes, Git, Settings, Brushes, Fonts): move to host in batches; delete movable.rs once empty; give each a Window menu and reset.
- Panel-only modules (audio, texture, pixel, particles, cut, ...): wrap their sides as dock groups on the host; at least adopt `dock::side_panel` + `DOCK_*` tokens and dock::show frame as a first step.
- Level/Model/Rig/Story/Refboard (dock::show in fixed Panels): make their Panel positions host groups.
- All: one status-bar slot in the shared frame; menus in the burger; a Window submenu (panels on/off, reset layout, workspaces) from shared code; Tab::actions so F1/shortcuts window and rebinding work.
- Shared: one tab strip component (shell, canvas, scene, dock tabs, sub tabs); one scroll-bar policy (floating) so lists don't narrow; a stable-layout rule with a checker like panel_check::paint_layout_rules extended beyond Paint.

## 8. Gaps / needs a second look
- No screenshots: layout shifts and visual differences are from code only. Next: windowless screenshot pass with selection toggles (screenshot_every_module test).
- Level, Mind, Translate, hidden modules not examined for layout mechanism.
- Persistence of plain egui panel widths across restarts not checked.
- Which F1 window Forge shows not checked.
