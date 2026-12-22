# B. Popups, menus, tabs, dialogs, tooltips, help (read-only audit of the repository root  @ release)

Counts are grep counts over `src/` (call sites, not unique designs). Paths relative to the repository root .

## 1. Canonical kit pieces (what exists)
- `src/ui/theme/kit.rs` (627 lines) is a **thin newtype wrapper over egui**: `Button`, `Checkbox`, `RadioButton`, `Slider`, `DragValue`, `TextEdit`, `ComboBox` (kit.rs:81, only forwards width/height/icon/popup_style/close_behavior), `MenuButton` (:583), `menu_button` (:562, calls `ui.menu_button`), `settings_menu` (:575, `Popup::menu` + CloseOnClickOutside + background-press close), `selectable_value/label`. It adds a name for tests; it does NOT define its own look. Popup look is the global egui style in `src/ui/theme.rs` (popup_shadow :271, window_shadow :270).
- Menu entries: `theme::menu_item` / `menu_item_icon` (buttons.rs:130/138): 24px row, 4px hover fill CONTROL, icon inferred from label text (`infer_glyph`), tint from `glyph_tint`, shortcut key caps right. `sub_menu` / `sub_menu_open` (widgets.rs:612/618), `menu_text` (:963, 28px menu-bar title with chevron, becomes sub_menu when inside a menu), `icon_menu` (:951, min width 160), `icon_menu_text` (:995, min 160), `more_menu` (:847, min 220, uses `tool_button("menu")`), `fit_menu` (:647). Min widths differ: 160 / 180 / 220 / 300 (forge switcher) – no single menu width.
- Segmented switchers: `theme::segmented`, `segmented_icons`, `segmented_str` (widgets.rs:740/748/829) – pill group, wraps to rows via `segmented_rows`. `forge_ui::pick` (forge_ui.rs:700) is just a wrapper on `segmented_str`.
- Tabs in the kit: (a) dock panel tabs (`ui::dock::PanelSpec`, src/ui/dock.rs:24; host/movable/tree in src/ui/dock/) – drag to dock, fold, menu button – used by Paint (7 files), model (3), scene3d (2), board, brushes, fonts, git, notes, refboard, rig, settings, story, team, and Forge's floating docks (docking.rs); (b) `theme::tab_bar` (glyphs.rs:273) – equal-width text tabs with underline; used once (model/pose/panels.rs). (c) Shell module tab strip (app/shell/tab_strip.rs, `tab_shape`).
- Tooltips: plain `on_hover_text` (1660 uses of hover-ish helpers), `theme::steady_tip` (widgets.rs:49), `flyout::tip` (ui/dock/flyout.rs:48, name+keys+hint), `tool_button` (widgets.rs:3, title+shortcut+desc), `forge_ui::tip` (forge_ui.rs:34, bold title + secondary body, max_width 320).
- Dialogs: `theme::dialog_window` (chrome.rs:131, centred, fixed width, non-collapsible) + `dialog_look`. Used by **only Paint (2 sites)**. egui `Modal::` 32 refs (audio, git, shell, settings, scene3d).
- Shell top-bar: `theme::top_bar` / `bar_row` (widgets.rs:1132), `bars.rs` edge bars, rails.

## 2. Distinct implementations (counts)
| Kind | Total | Notes |
|---|---|---|
| kit::ComboBox | 254 refs (forge 22 files-hits, rig 16, paint 7, audio 5, texture 4, model 4) | consistent control, but popup list uses global style only |
| menu_button / MenuButton | 206 (forge 29, rig 7, texture 5, audio 3) | `ui.menu_button` wrapped by kit::menu_button |
| context_menu | 83 (forge 13 files, paint 7, rig 3, scene3d, git, code, audio) | content built ad hoc each time; forge uses `theme::btn` rows, others `menu_item` |
| egui::Popup:: direct | 67 | bypasses kit::settings_menu in forge (script/scripts.rs:427, core/gate.rs:465) |
| Window::new | 95 (forge 41 incl. all variants, code 9, scene3d 8, shell 7, rig 7, git 5) | forge never uses `dialog_window` |
| Area::new custom popups | 47 | paint 5, rig 4, forge 3 |
| Frame::popup custom | scene3d 10, rig 5, forge 2, story 1, audio 1 | |
| Modal | 32 | audio 4, git 3, shell 4; forge only core/recovery.rs:47 |
| selectable_value/label | 570 | |
| segmented/pick switchers | paint 28, forge 14(+58 pick/toggle refs), model 9, tiles 8, scene3d 8 | |
| tab_bar (kit) | 1 use | the "kit" tab bar is almost unused |

### Forge: tab systems (>=5 found, user said ~4)
1. **Scene/file tabs** – `scene_tabs` + private `tab_chip` (stage/view.rs:134, :1475): 26px, rounded 2, selected = CONTROL fill + 2px ACCENT underline, `×` close, ✎/• text markers, icon by extension, drag reorder, middle-click close, own context menu (view.rs:167).
2. **Bottom dock family tabs** – `dock_tabs` (core/dock_tabs.rs:158): 29px, top-rounded 6, selected fills DOCK with 2px family-tint line on TOP, icons only if width allows, red error badge, wrapped rows.
3. **Sub-tabs** – `sub_tabs` (dock_tabs.rs:246) = `theme::segmented` pills.
4. **Floating/docked panel tabs** – ui::dock `PanelSpec` via core/docking.rs (the kit dock tabs, Paint-style).
5. **Pill tab chips** – `forge_ui::tab_chip_icon` (forge_ui.rs:590, 26px fully rounded pill with tinted fill/stroke; used by Code module code.rs:682,735 not Forge itself).
6. **Segmented used as page tabs** in ~12 places: Library tab (assets/library_bar.rs:228), Stage help (core/help.rs:43), Hub (core/hub.rs:1393), Settings (core/settings.rs:219), Project settings (inspect/projset.rs:546), psettings.rs:625, anim_panel.rs:336, tile_ed.rs:167, code_tools.rs:213, panels.rs:1481 (inspector tabs), forge.rs:700 (station switch).
Result: 3 different tab *shapes* (underline-bottom, underline-top, pill) plus segmented, in one module; and a 4th/5th in shell strip and `theme::tab_bar`.

### Forge: popup/menu designs (~10)
1. Own **menu bar** (core/menubar.rs:13-136, drawn at forge.rs:845-855 with locally overridden widget visuals, padding 9x5) using `kit::menu_button` ("File", "Help"), compact fallback single "Menu".
2. **Game switcher** `Popup::menu` min 300, custom rows with picture (core/gate.rs:454-480), big DISPLAY-size dropdown button with ▾ char.
3. **Scene tab context menu** with `theme::btn` rows (stage/view.rs:167).
4. **Other context menus** (13 files: library.rs:479/1166/1205/1588, anim_panel.rs:855/1171/1258, frame_strip.rs:175, console.rs:424, vshader.rs:426/591, traits_card.rs:161, panels.rs:1381, ide_ui.rs:1267, scripts.rs:606, docking.rs:672, stage_menu.rs:28, view.rs:540/580, anim_ed.rs:483).
5. **List-select Area popup** `Frame::popup` + `btn_any` rows (stage/stage_overlay.rs:452), custom outside-click and Esc.
6. **Content drawer** custom Area, radius 12, own shadow, centred bottom (core/drawer.rs:27).
7. **IDE hint float** Area non-interactable (script/ide_ui.rs:1678); plus engine_complete autocomplete list.
8. **Popup::menu** raw (script/scripts.rs:427).
9. **ComboBox** (22 files) and **icon_menu/more_menu** menus.
10. **Dialogs**: ~23 hand-rolled `egui::Window::new(...).collapsible(false).anchor(...)` in core/panels.rs:2067-2363 (Fix errors, Clear cache, Place scene, New scene, New folder, Rename, Delete, Unsaved, Go to line, Find in files…), scene_ops.rs:329-449, parts_ui.rs:352/400/423, session.rs:368, add_part.rs:180, scripts.rs:224, ide_ui.rs:1536 – differing widths (default_width 520/560/none), some `.open(&mut open)` with X, some not; core/recovery.rs:47 is an egui Modal. Only some call `theme::dialog_look`.
11. **Floating dock windows** `Window::new(dock_title)` (core/docking.rs:548).
12. **Tooltips**: `forge_ui::tip` (32 uses), plain `on_hover_text`, `tool_button`, tip text in `on_disabled_hover_text`.

### Other modules
- Paint: dock group menu (ui/dock), flyout rows (ui/dock/flyout.rs), `dialog_window` x2, ShortcutsWindow (ui/shortcuts_window.rs, rebinding), quick_panel set menu `icon_btn("menu")` (quick_panel.rs:179), sel_bar `icon_menu` (sel_bar.rs:100), 7 context menus, 5 Area popups. Most consistent with kit.
- Rig: 7 Window, 5 Frame::popup, 4 Area, 16 ComboBox files, own popups.
- Scene3d (gfx, shared by model/scenes etc.): 10 `Frame::popup`, 8 Window.
- Code: 9 Window, uses `tab_chip_icon` (code.rs:682/735) – a pill tab system that differs from Forge's chips.
- Shell: 7 Window (help, prefs, usage, etc.), Modals in project_io/projects_ui/pinned_version.

## 3. Best candidate for the shared one
- Menus/items: `theme::menu_item*` + `sub_menu` + `kit::settings_menu` (Paint-flavoured: icon+colour+key caps, closes on outside click). Needs a fixed width scale and one `context_menu` helper that forces menu_item rows (Forge uses `btn`, `btn_any`, `selectable_label`, mixed).
- Tabs: the dock tabs in `ui::dock` (PanelSpec: drag, fold, menu) for panels; for document tabs the shell `tab_shape`/Forge `tab_chip` model (underline + close) – one of them should be lifted into theme. `theme::tab_bar` is unused-dead weight.
- Switcher: `theme::segmented*`.
- Dialog: `theme::dialog_window` + `dialog_look` (Paint) – Forge ignores it (0 uses in 23+ dialogs).
- Tooltip: `forge_ui::tip` (title+body) merged with `flyout::tip` (name+keys+hint).
- Help/shortcuts: `ui/shortcuts_window.rs` (searchable, rebinding).

## 4. Help panels / F1
- **Stage help**: `src/modules/forge/tabs/forge/core/help.rs` (126 lines), `Window::new("Stage help")` 560x520, opened via Stage cmd "help" (stage_cmds.rs:27/143), docking.rs:789/940, Help menu (menubar.rs:128). Two segmented tabs. "Controls": a 6-row mouse table, then ONE 2-column Grid of **~34 rows** – the settings ACTIONS list followed by **21 hard-coded rows** (e.g. "Cut, copy, paste  Ctrl+X, Ctrl+C, Ctrl+V", "Step over, step into, step out  F10, F11, Shift+F11"). Several rows combine 3-5 commands in one string, duplicate keys appear twice (Ctrl+C/V in two rows), IDE keys (Go to line, breakpoints) mixed with Stage keys, no grouping/headers except "Mouse"/"Keys", no search, no per-context separation. "Nodes" tab: search + a scrolling list of every node kind with a one-line blurb as truncated label next to an ember chip. Hard-coded text duplicates the real keymap (core/keymap.rs) so it can drift. No search on Controls tab. The key column uses `forge_ui::value` chips, not Kiln key caps.
- **Shell F1** "Help and shortcuts" (`src/app/shell/windows.rs:10-58`, F1 handled app/shell.rs:716, tab_strip.rs:66/878): 580x540, monospace walls of hard-coded text for global keys (ln 18-23), then for current + other tabs of the module: tab blurb + 2-col grid built from `Tab::actions()`; **only Paint implements `actions()`** (grep: 1 impl), so every other tab (38 `help()` impls incl. Forge's single sentence, forge.rs:656) falls back to a monospace text blob or "no shortcuts listed".
- **Paint shortcuts window** (`ui/shortcuts_window.rs`): searchable, rebinding, reset – the only editable shortcuts UI. Forge has its own separate keymap (core/keymap.rs, core/settings.rs:212 rebinding in "Stage settings") and its own Help; Forge keys are NOT in the shared `ui::keymap`.
- Other help-ish: Forge `script/docs_ui.rs` (610 lines, docs browser), Forge `editor_prefs.rs` Report a problem / About windows.

## 5. Menu bars / burger
- Shell has ONE module "burger" (main_menu, app/shell/tab_strip.rs:826-880): module-tinted square with "menu" glyph at left of top bar; contains File (Kiln + module file_items) then `Tab::menus`. Popped-out modules get a different one: `icon_menu("menu")` in app/shell/undo.rs:244 – a second design.
- `Tab::menus` implemented by **2 modules only**: Paint (paint.rs:696) and Audio wavedit; `file_items` 2 modules; `bar_end` 2 (mod.rs trait + Paint). So most modules' burger = just File.
- Forge does NOT use it: it draws its own in-module menu bar (core/menubar.rs, forge.rs:845-855) with File/…/Help via `kit::menu_button`, plus a compact "Menu" fallback and its own transport bar (menubar.rs:137). So Forge has burger (shell) + own menu bar = two menu systems.
- Per-module in-bar controls: `theme::top_bar`/`bar_row` used by ~34 module files (texture 6, model 3, audio 3, scribe 2, particles 2 …) and scene3d (panels.rs:151, animating.rs:187): module top strips exist but contents differ.
- "⋯"/more menus: `more_menu` (widgets.rs:847, min 220) used via `tool_button("menu")`; `icon_menu("menu")` min 160 (paint sel_bar.rs:100, quick_panel.rs:179, dock group menu dock.rs:282); the same "menu" glyph means burger, set menu, panel menu and more – overloaded icon.

## Key findings
1. kit is a name-wrapper only; looks of popups come from global egui style so every site picks its own rows/width/padding.
2. Forge: 5+ tab shapes, ~10 popup/menu designs, 23+ hand-rolled dialogs not using `dialog_window`.
3. Shortcut/F1 system is Paint-only; Forge has a parallel keymap + hard-coded help.
4. Burger exists shell-wide but only Paint/Audio fill it; Forge has its own menu bar.
