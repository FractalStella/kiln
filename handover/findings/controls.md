# UI audit: controls, popups, tabs, pickers, alignment, colours, icons

Repo: FractalStella/kiln, `release` (c6d4937). Audit only, no code changed. Counts are grep call sites, not unique designs.
Detail with file:line is in `parts/` (same folder): A-controls, B-popups-tabs, C-widgets, D-colours, E-icons, F-alignment-layout.
Builds on ui-solidity/ (csp.md, ps-and-others.md): their lesson is that written rules drift unless one shared component library, lint checks and a veto owner enforce them. That is exactly what is missing here.

## Headline findings
1. The kit (`src/ui/theme/kit.rs`) is only a thin naming wrapper over egui. It guarantees nobody uses raw egui widgets (0 left), but not one look: every painted control picks its own states.
2. There are three docking systems: `dock::host::Host` (Paint only, best), `dock::movable` (8 modules), and Forge's own `core/docking.rs` (952 lines). About 20 of 34 modules use raw `egui::Panel` with hard-coded sizes, so their panels cannot move or float.
3. Forge is a parallel UI stack: `forge_ui.rs` (25 pub fns, imported by 127 files), its own menu bar, tab chips, keymap, help, dialogs.
4. The colour picker in every non-Paint module is egui's stock popup (63 sites, 40 files). Paint's `theme::colour_wheel` is in the shared folder but only Paint calls it.
5. Only Paint implements `Tab::actions()` (generated, rebindable shortcuts and F1). The other 38 modules fall back to a one-line help string.
6. Icons are nine mechanisms, with real clashes (same shape, different meaning; same meaning, different shape).
7. Colour roles are used for meanings they were not given, and the same file kind has different colours in different modules.

## 1. Controls and states (point 1)  — parts/A
- Default, hover, pressed, selected and open colours are defined once (`theme.rs:281-304`) but only reach controls egui draws itself. About 250 `allocate_exact_size` click sites outside theme paint their own (forge 55, paint 31, app 31, gfx 22, ui 19, audio 16, rig 15, board 15), with about 86 hand-painted hover/selected fills (forge 35).
- Selected has 8 looks (ACCENT@30 r6; SELECTED+ACCENT_FILL r5; solid ACCENT_FILL r8, r12; tint@40 r13; ACCENT@38; CONTROL+underline; 2 px underline).
- HOVER #2e2622 and SELECTED #2f2723 are nearly the same colour, so the two states are hard to tell apart.
- Disabled has no rule (alpha 40 to 120, or TEXT_MUTED, or nothing). Error has no kit state (about 14 hand-made DANGER strokes). Focus ring (`states.rs:174`) is used by few helpers. Pressed is painted by 2 custom controls only.
- No radius token: literals 0, 2, 3, 4, 5, 6, 8, 9, 10, 12, 13, 15. Click-target heights 22, 24, 25, 26, 28, 30, 32 for equivalent buttons.
- Duplicates: `pixel.rs:817 tool_btn` and gfx `animate.rs:1686 transport_btn` are clones of `tool_button`; Forge has `home_button`, `top_button`, anim `icon_button`, `view_toggle`; Audio has a private mini-kit (`studio/kit.rs`). Toggles: 5+ looks. Chips/pills: 7+ looks. Sliders: BarSlider (73 uses) and kit Slider (178) plus private sliders in audio, texgen, rig, paint. Field rows: 8+ local label+field wrappers; no kit field row, no stepper.
- Best to share: `tool_button`/`icon_text_button` (buttons), `BarSlider` (labelled sliders), `segmented_icons` (mode choice), `forge_ui::toggle` as the one switch, merged chip (`forge_ui::chip` + `chip_toggle`). Disabled, error, pressed, focus need one new shared state painter.

## 2. Popups, dropdowns, menus, tabs, help (points 12, burger)  — parts/B
- Counts: ComboBox 254, menu_button 206, context_menu 83, raw `egui::Popup` 67, `Window::new` 95 (forge 41), `Area::new` 47, `Frame::popup` 19, Modal 32. Menu min widths 160, 180, 220, 300.
- `dialog_window` (shared) is used only by Paint (2 sites); Forge has 23+ hand-rolled dialog windows (e.g. `core/panels.rs:2067-2363`, `scene_ops.rs:329-449`).
- Forge has about 10 popup designs: own menu bar (`menubar.rs`), game switcher (`gate.rs:465`), context menus from `btn` rows, area list (`stage_overlay.rs:452`), content drawer (`drawer.rs:27`), IDE hint (`ide_ui.rs:1678`), raw `Popup::menu` (`scripts.rs:427`), modal (`recovery.rs:47`), floating dock windows, `forge_ui::tip` tooltips.
- Tab systems: 5-6, not 4: scene tabs (`stage/view.rs:134/1475` underline), bottom dock family tabs (`dock_tabs.rs:158`), `sub_tabs` pills (`dock_tabs.rs:246`), dock panel tabs, `forge_ui::tab_chip_icon` pill (`forge_ui.rs:590`), and about 12 `theme::segmented` page tabs. `theme::tab_bar` has 1 use. Elsewhere: app `tab_strip`, Paint `canvas_tabs`, Board `tab_strip`.
- Best to share: `menu_item` + `sub_menu` + `settings_menu` for menus; `dialog_window`; `segmented` for switching; dock tabs for panels; Paint `canvas_tabs`/Forge `tab_chip` (underline + close) lifted into one document-tab control; merge `forge_ui::tip` with `flyout::tip`.
- Help: Forge "Stage help" is `core/help.rs` (126 lines). The Controls tab is a 6-row mouse table plus a grid of about 34 rows; 21 rows are hard-coded strings bundling 3-5 commands each, keys duplicated, Stage and IDE keys mixed, no grouping or search, can drift from `core/keymap.rs`. Shell F1 (`app/shell/windows.rs:10-58`) is monospace walls of hard-coded text. Best: Paint's generated `ShortcutsWindow` (`ui/shortcuts_window.rs`).
- Shortcuts: only Paint is generated and rebindable. Forge keeps its own keymap and rebinding in Stage settings, outside `ui::keymap`.
- Burger / top bar: one shell burger (`tab_strip.rs:826`); only Paint and Audio wavedit implement `Tab::menus`, so most burgers show only File. Forge also has its own in-module menu bar (two menu systems). Popped-out modules get a different `icon_menu` burger (`undo.rs:244`). The "menu" glyph is overloaded (burger, panel menu, set menu, more). `theme::top_bar` is used by 26 modules; 8 do not (brushes, forge, level, paint, pixel, refboard, rig, translate). The ⋯ `more_menu` is missing from 9 (code, level, photo, rig, scenes, settings, team, translate, vector).

## 3. Colour pickers and other duplicated widgets (point 5)  — parts/C
- Colour picker: 2 implementations. Paint's `colour_wheel.rs` (261 lines) + `colour_panel.rs` (wheel, hex, harmony, palette, recents, eyedropper) versus `kit::color_edit_button_*` (kit.rs:537-557, egui's default popup), 63 sites in 40 files (Forge 9 files, Model 5, Rig 4, Texture 4, gfx 4...). 3 direct egui picker calls break the kit rule (`widgets.rs:217`, `scene3d/sprite.rs:182`, `paint/guides.rs:262`). 6 hex parsers, about 10 swatch/palette widgets. Share Paint's wheel behind the 5 kit wrappers: one change reaches all 63 sites.
- Gradient editors: 2 (Paint `gradient.rs` best; Forge `gradient_ed.rs`). Curve editors: about 6 (Paint `curve_editor` best; brush editor, Rig `curves.rs`, scene3d `curveedit.rs`, Forge `curve_ed.rs`). Timelines: 7 (Rig, Cut, Pixel, Jams, Audio, scene3d, Forge x2), no shared ruler/playhead/keyframe helper.
- Node graphs: `ui/nodekit.rs` shared but used by 4 files; Story, Forge, Mind, Board do not use it; scene3d has its own wire painter. Trees/outliners: 9+ with only `theme/rows.rs` shared. `ui/list_view.rs` used by Paint and Board only.
- Others: section/card/row helpers 10+ rivals to `theme::section`; no shared vec3/transform editor (about 25 inline X/Y/Z triples) and no unit-aware number field; about 35 inline search boxes; checkerboards 6 copies; thumbnail caches 10+; status bars 6 (only Paint's uses `theme::bars`); toolbars 10+ (`bars::rail` used by Paint, Mind); empty states 3 looks (`theme::empty_state`, `forge_ui::empty`, Rig's); `egui::ProgressBar` raw in 23 files; toasts: shell `notify` plus 2 private in scene3d; `canvas2d` used by 17 files but not Cut, Forge stage, Board, Story, Model plan.
- Already shared but under-used: `colour_wheel`, `list_view`, `bars::rail/bar`, `nodekit`, `canvas2d`, `states::*_state`, `theme::section`.

## 4. Alignment and layout stability (point 7, and point 6 of the brief)  — parts/F
- No centring rule: about 28 centring calls chosen per site. Paint colour panel: `colour_panel.rs:112` centres the wheel via `vertical_centered`, the rows below are left-aligned; `wheel_size` (:47) is `width.max(160)`, so a narrower float overflows left. This is a reading of the code, not a run. Docked and floating share one body, so only width differs. Empty states are always centred inside left-aligned panels.
- Property rows: `theme/rows.rs` has no property-row helper. Best row: `slider_row` (`widgets.rs:1099`, name column min(36%, 150), value box 76 px), used by audio 19, paint 3, forge/rig/model 0. Forge, rig, model use `add_sized([N,..])` (12, 12, 9). Literal widths in about 20 modules.
- Folding headers: raw `CollapsingHeader` (about 55), `theme::disclosure`, Forge `fold_band`.
- Layout-shift hazards: `theme.rs:241` sets `scroll.floating = false` app-wide, so a scroll area that starts overflowing takes 10 px and reflows (261 ScrollAreas; Paint's own comment says its bar "floats", contradicting this); `horizontal_wrapped` about 280 uses (toolbars wrap and push content); about 140 `.strong()` calls (bold is wider; some on the selected state); 105 `right_to_left` blocks with unfixed value width; only 5 uses of `add_visible`/`set_invisible`, so show-only-when items don't reserve space.
- Panel frame: `PanelSpec` used in 13 modules but most switch menu/fold/control rows/footer off. `dialog_window` 2 uses vs 72 raw `Window::new`.
- Best: `dock::host::Host` (docking, float, adaptive), `theme::bar` slots, `slider_row` + `section_title`, `dialog_window`.

## 5. Colours (point 8)  — parts/D
- 387 raw colour literals outside `colours.rs` (modules 127, gfx 172, ui 26, app 12, formats 20); most are user-data or preset swatches. Forge 39, paint 22, model 14, texture 10, rig 10. Tests miss f32-array colours (133 in gfx/scene3d, 87 in model), `[u8;3]`, and `.gd`.
- Parallel palettes: Forge web export (`project/web.rs:73-76`, blue-tinted), Story/texgen old palette (`#e8400c`, `#1f5fd6`), Forge visual-shader port colours (`vshader.rs:7-17`), two raw-RGB code themes (`ui/code/highlight.rs`), three extra oranges (model `EMBER`, scene3d `HOT`, Godot PiP frame). `forge/branding.rs:9` claims to copy BACKGROUND but holds #100908, not #120f0e.
- Godot side: Forge chrome is egui, so no Godot editor theme; `godot/host` has 46 raw `Color(` hits; 3D viewport background about #201c1b (`view.gd:43`) is lighter than BACKGROUND; gizmo colours in `lines.gd` are their own. The palette cannot reach GDScript.
- Role misuse: ACCENT used 696 times (forge 176, rig 115) as decoration/identity, not just "current"; SUCCESS/INFO as kind colours (`widgets.rs:660-661`); WARNING for Dialogue assets and Files; PLAY = "linked" (`texture/nodes.rs:296`), "Moss" (`editor_prefs.rs:120`); STOP = "muted" (`audio/tracker.rs:383`); two reds (Missing = GROUP_1 pink vs DANGER).
- GROUP_n: module groups (Art 2, Planning 3, 3D 6, Levels 4, Game 1, Sound 5, Writing 7, Kiln 8) clash with in-module meanings (Forge 2D family = Writing lavender; Game pink = Forge 3D family). GROUPS also used as a plain cycle (audio `TRACK_COLORS`, `rig/images.rs:9`). Axis colours drawn 3 slightly different ways.
- Same concept, different colour: 8 kind-to-colour functions; Image G1 in Forge vs G2 in Assets; Shader G8 vs G7; Audio G4 / SUCCESS / G7; Scripts G5 / INFO / G7 / G2. Timeline clips coloured 4 ways (Cut, Audio, Rig, Forge anim). Selection: 3 px ACCENT bar in forge/rig vs documented SELECTED fill + 2 px TEXT_SECONDARY edge. No shared status-badge map.
- Source of truth: the egui palette (`colours.rs`, `docs/design.md`; contrast-tested). Missing: one kind-to-colour table, status-badge map, track/channel rule, viewport overlay/gizmo palette, export to GDScript, and a test for role meaning.

## 6. Icons (point 9)  — parts/E
- Nine mechanisms: `theme::glyph(id)` (about 146 vector ids, 16 px, strokes 1.1/1.5/1.6), module marks twice (`theme::icon` 15 ids, `hearth::mark` 33 ids), `kind_icon` (5) + `forge_ui::icon` (13), Forge's own 33-shape `Glyph` (`kind_glyphs.rs`), `tool_glyph`/`small_glyph` (`stage_overlay.rs:6, :547`), dock-family marks (`dock_tabs.rs:100`), Godot SVG atlas (folder emblems), unused `KilnIcons.ttf`, plus text characters. `infer_glyph(label)` (`widgets.rs:240`) guesses menu icons from keywords. Unknown ids fall back to a circle (`"save"` at `app/shell/windows.rs:146` has no glyph).
- Same shape, different tint (Forge): glyph `"collider"` on two different buttons (`stage_overlay.rs:898` teal mesh colliders, `:922` pink sprite collider); node kinds use one glyph for 2D and 3D, split only by tint (`kinds.rs:218`): Node, StaticBody, CharacterBody, RigidBody, Area, Camera, Marker, Path, AudioStreamPlayer, CPUParticles. Toolbar tints repeat across unrelated tools (`stage_overlay.rs:536-543`); `.tscn`/`.kn` share a tint, so do `.gd`/`.tres`.
- Near-identical shapes, different meaning: Move and Pan (both 4-arrow cross, `stage_overlay.rs:24, :608`); group/folder/switch/open (one folder shape); duplicate vs overlays (two squares); cube = build module, mesh kind, `cube` glyph, Forge Mesh; bone shape same four ways; collider/camview/fit/trigger (corner brackets differing by a dot); `pen` = rename and Paint brush; `check` = save, apply, commit; `fit` stands in for scale; `setup` stick figure = Forge Inspector dock; text: `⧉` Duplicate and open scene, `▲` warning/scroll up/floor up, `●` recording/dirty/connected/done, `◆` key/shape tool/class. Visibility drawn 5 ways; unlocked-lock colour nearly invisible.
- Same function, different icons: Delete = `sbtn("x")` 13, `×` 4 in Forge, bin glyph, `✖`, `🗑`, `✕` elsewhere; folder 6 drawings; rotate/scale/move drawn twice (`glyphs.rs:635-660` and Forge `tool_glyph`); curl arrow = undo, reset, rotate, restart; overflow `⋯` (Forge) vs `☰` (Mind); disclosure text triangle in about 60 places vs chevron glyph; 25 Forge buttons use a text character.
- Text/emoji stand-ins: `▶ ■ ⏸ ⏮ ⏭ ●`, `★ ☆`, `✂`, `🔒 🗑 📁 🔍`, `☰ •≡`, Mind tools `▤ ▦ ◉ ↗ ✎`.
- Conventions the field uses (general knowledge, no web research was done): save = floppy; delete = trash (× only for close/remove-chip); hide = eye with slash; pan = hand; rotate = circular arrow distinct from undo; inspector = "i" or sliders; hierarchy = tree; overflow = ⋯, hamburger reserved for the app menu; warning = triangle with "!"; empty state = neutral illustration, not a plus; dedicated align/list glyphs. Full per-cluster list in parts/E-icons.md section 5.

## Which implementation wins (summary table)
| Thing | Shared one | Lives now |
|---|---|---|
| Docking, float, layout | `dock::host::Host` (Paint) | src/ui/dock/host.rs |
| Colour picker | Paint wheel + colour panel | theme/colour_wheel.rs |
| Gradient, curve editor | Paint | paint/ |
| Tool/icon button | `tool_button`, `icon_text_button` | theme/ |
| Labelled slider | `BarSlider` | theme/bar_slider.rs |
| Property row | `slider_row` + `section_title` | theme/widgets.rs |
| Menus | `menu_item`, `sub_menu`, `settings_menu` | theme/ |
| Dialog | `dialog_window` | theme/chrome.rs:131 |
| Mode switch | `segmented` / `segmented_icons` | theme/ |
| Document tab | Paint `canvas_tabs` (+ Forge `tab_chip` close) | paint/chrome.rs, forge stage/view.rs |
| Shortcuts + help | `ShortcutsWindow`, `Tab::actions()` | ui/shortcuts_window.rs, ui/actions.rs |
| Bars | `theme::bar` slots | theme/bars.rs |
| Palette | colours.rs | theme/colours.rs |

## Gaps and caveats
- Static reading only: nothing was built or run, no screenshots taken. Findings about centring in floats (Paint wheel) and layout shifts are from code, not observed.
- Counts are grep call sites. Some facts rest on file names and signatures (see the end of parts/C and parts/A).
- Icon conventions are from general knowledge, not fresh research.
- Not covered here: points 2, 3, 4, 6, 10, 11, 13 of the request (global layout, drag/dock behaviour, burger beyond top-bar counts), except where they overlap above.
