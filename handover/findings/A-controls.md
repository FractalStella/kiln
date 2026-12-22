# A. Controls and their states (read-only audit of the repository root  @ release)

## 1. The kit's canonical control set and states
**Defined once** (src/ui/theme/kit.rs wrappers over egui: Button, Checkbox, RadioButton, Slider, DragValue, TextEdit, ComboBox, MenuButton, checkbox/radio/selectable_*/toggle_value/small_button/link/color_edit_*; `hand_drawn`, `hand_drawn_selected`, `name` for custom painting). Raw egui widgets are effectively gone: 0 `egui::Button/Slider/DragValue/ComboBox`, 0 `ui.button/checkbox/...` outside kit.rs (1 `egui::TextEdit::load_state`, forge/core/panels.rs:138, not a widget).
**Global state colours** come from one place, src/ui/theme.rs:281-304 (egui `widgets.*`): inactive=CONTROL, hovered=HOVER, active/open=SELECTED, radius 3, selection=ACCENT_FILL, hyperlink=INFO, error_fg=DANGER. Only egui-drawn controls get these for free.
**Helper layer** (buttons.rs, widgets.rs): btn/btn_wide/btn_icon/btn_if/btn_any, main_button, primary_button, quiet_button, icon_btn(+_tinted/_if), icon_toggle(+_tinted), icon_text_button(+_min), tool_button, chip_toggle, segmented/segmented_icons/segmented_str, percent_slider, slider_row, slider/drag_value, BarSlider (bar_slider.rs), menu_item/menu_text/sub_menu, disclosure, section_row (rows.rs: selected_row_*), focus_ring (states.rs:174).
**State matrix – what is defined once vs per control**
- default/hover/pressed/selected: only egui-drawn controls share one table (theme.rs). Every painted helper re-picks its own colours/radius: tool_button & icon_text_button = ACCENT@30 fill + ACCENT@110 stroke, r6 (widgets.rs:11-12, 90-91); icon_btn_tinted selected = SELECTED fill r5, hover HOVER (widgets.rs:~880); chip_toggle = ACCENT@38/@170 r6 (widgets.rs:~566); segmented = CONTROL + ACCENT underline r5 in a BACKGROUND r7 trough (widgets.rs:~785); BarSlider = CONTROL/FIELD r(CORNER) + accent fill alpha (bar_slider.rs:159-171). No shared "selected" token exists (3 different selected looks in the kit itself: accent-tint, SELECTED grey, CONTROL+underline).
- focus: `focus_ring` is called in only 3 places (states.rs, widgets.rs); 63 uses of has_focus/focus_ring outside theme but most painted controls draw no ring. Ring is r6/TEXT, not matched to a control radius.
- disabled: no kit-wide rule for painted controls. Handled ad hoc via alpha: a(col,90) x5, a(col,120) x4, a(tint,70/60) in theme alone; editor_entry uses a(TEXT,90)/a(tint,60) (buttons.rs:20,43); transport_btn uses TEXT_MUTED (animate.rs:1695). 182 `add_enabled(_ui)` call sites vs only 10 `is_enabled()` reads outside theme, i.e. custom-painted controls mostly do not dim when wrapped disabled.
- error: **missing**. No kit error state for fields/sliders; only `danger()` text and `destroys()` label detection (widgets.rs:484-510). DANGER stroke outside theme: 14 hand-rolled uses (forge 3, audio 3, present 2, gfx 2, ui/tiles/scribe/paint 1 each).
- pressed: only egui visuals + 2 hand-painted ones (forge home_button forge.rs:1491 uses CONTROL for both pressed and hover; transport_btn animate.rs:1690 uses SEPARATOR).

## 2. Duplicates / bypasses per control type (file:line)
Scale: ~250 `allocate_exact_size(..click/hover)` sites outside src/ui/theme (forge 55, paint 31, app 31, gfx 22, ui 19, audio 16, rig 15, board 15, model 5, other ~40); 160 `hand_drawn/kit::name` uses (named = test-compliant, not same as using a kit control). ~86 hover/selected `rect_filled` with HOVER/CONTROL/SELECTED outside theme (forge 35, app 13, ui 8, paint 7, gfx 5, rest ~18). Radii literals in rect_filled/stroke outside theme: 0.0 x192, 4.0 x80, 2.0 x78, 6.0 x66, 3.0 x59, 5.0 x44, 8.0 x37, 10 x13, 9 x10 (no radius token used).

**Buttons / icon buttons / tool buttons (hand painted copies of tool_button / icon_btn)**
- forge: forge.rs:1485 home_button (r8, CONTROL/DOCK, ACCENT_FILL hover stroke), forge.rs:1520 top_button (r8, selected=ACCENT_FILL+ACCENT stroke), anim/anim_panel.rs:123 icon_button (r5, SELECTED+ACCENT_FILL stroke, play=solid ACCENT), assets/library_bar.rs:75 view_toggle (r5, no selected), core/panels.rs:2641 effect_button, stage/view.rs:1475 tab_chip (r2).
- pixel: pixel.rs:817 tool_btn (30x28, r6 ACCENT@30 – byte-for-byte clone of theme::tool_button).
- gfx: scene3d/animate.rs:1686 transport_btn (30x28 r6, clone of tool_button + own pressed/disabled).
- audio: studio/kit.rs:94 icon_button, :114 icon_toggle, :43 record_button, :63 play_button (circular), :193 toggle – a private mini-kit used by 1 file tree.
- paint: quick_panel.rs:291 entry_button, symmetry_ui.rs:146 sym_kind_buttons, tool_bar.rs:36 `switch` (thin wrapper over icon_text_button – good).
- app: shell/tab_strip.rs:127 (own hover r6), :371 tab fills tint*0.55/0.38.
- Plain "+"/"−" steppers are kit Buttons with ad-hoc sizes (board.rs:1849, cut/panels.rs:616, scribe/word.rs:589-594); no stepper control exists.

**Toggles / switches / checkboxes**
- ui/forge_ui.rs:662 `toggle` (pill track 32x16, r8, ACCENT@70) – a switch used by Forge only (127 files import forge_ui). Rest of app uses kit::checkbox / icon_toggle / chip_toggle / audio kit::toggle (studio/kit.rs:193) / forge anim_panel.rs:187 toggle_button (dot + SELECTED) / gfx scene3d/world.rs:142 switch_row. So **5+ toggle looks**: checkbox, switch pill, chip_toggle (check tick), icon_toggle, toggle_button.
**Chips / pills / badges (7+ implementations)**
- forge_ui.rs:492 chip (h18 r9 tone@26), :631 chip_color (h20 r10 col@30), :590 tab_chip_icon (h26 r13, selected tint@40/@190); forge/core/home.rs:27 chip (Frame r6, mono text); debug/console.rs:191 count_pill (h25 r12.5 DOCK/transparent); stage/stage_overlay.rs:91 mode_pill (h30 r15, selected ACCENT_FILL r12); jams/tabs/jams.rs:310 pill (r9, col*0.18); team/tabs/team.rs:15 state_chip (dot+text); forge ev_chip projset.rs:624, asset_chip traits_card.rs:74, work_chips forge.rs:1456, library_chips library_bar.rs:222. vs kit chip_toggle (r6, h?).
**Segmented / mode switch / tabs**
- kit `segmented*` is used by model rooms.rs:984 and gfx animating.rs:18 (good). Duplicates: forge stage_overlay mode_pill (2D/3D, hand drawn, r15), forge view_toggle, forge_ui.rs:700 `pick`, forge gate.rs:71 switcher_row, tab strips: app/shell/tab_strip.rs:36, paint/canvas_tabs.rs:66 (r=SPACE_S, accent bottom bar), board.rs:3317, forge stage/view.rs:1475 tab_chip (r2, 2px ACCENT underline), forge_ui tab_chip_icon (pill r13). 5 different tab/selected looks.
**Sliders / drag values**
- BarSlider 73 uses (paint 66, gfx 7); kit Slider/theme::slider 178 uses (rig 43, gfx 32, audio 22, texture 14, model 14, forge 12 ...). Two canonical-looking sliders coexist with different tracks (bar fill CORNER vs 4px track, circle handle).
- Own: audio/studio/kit.rs:4 bar3 + music.rs:2053 slider_row/2089 mix_sliders; gfx/texgen/ui.rs:107 slider, :119 simple_slider; rig/scene_ui.rs:13 dial, :71 env_slider, rig/opacity.rs:19 opacity_slider; paint colour_panel.rs:76 sliders_section; widgets.rs percent_slider/slider_row (kit-side but 3rd label+slider layout).
**Text / number fields and field rows**
- Label+field wrappers: forge_ui.rs:421 field, paint/sel_bar.rs:10 field, forge panels.rs:9 text_field, psettings.rs:418 text_field, data_editors.rs:325/462/502 edit_field/stats_field/objs_field, forge hub.rs:694 field_ui, shell tab_strip.rs:894 search_field, story dialogue.rs:1182 expr_field. All wrap kit::TextEdit but each sets its own width/frame; no `kit::field` row (label column + control + help).
**Combo boxes / menus** – kit ComboBox is the only combo (0 egui::ComboBox); menu rows are duplicated: editor_entry (buttons.rs:12, 260 min width, r4 hover CONTROL), menu_item, menu_text, sub_menu(_open), forge fold_band_with etc.
**List rows / selected rows** – rows.rs has selected_row_paint (used by few); 20+ modules hand-paint hovered/selected row rects (grep: forge 35 sites, app 13, paint 7, gfx 5). Selected colour varies: SELECTED, ACCENT@30, ACCENT_FILL, tint*0.38.

## 3. Best implementation to become shared
- **Buttons/tool buttons:** theme::tool_button + icon_text_button (ACCENT@30 tint + ACCENT@110 stroke, r6, hover CONTROL, TEXT stroke focus). Used by paint (best-tested module) and already cloned by pixel/gfx; every other hand-drawn selected look should map onto it.
- **Sliders:** BarSlider (paint) for labelled bar sliders – more compact, shows label/value/icon in one control, handles drag, double-click edit, accent fill. Keep kit::Slider as the plain fallback or retire it.
- **Segmented/tabs:** theme::segmented_icons for mode choice; paint canvas_tabs for document tabs (SPACE tokens, accent bar) as basis of one tab component.
- **Chips:** forge_ui::chip + chip_color unify into one `chip(tone, text)`; chip_toggle for clickable. forge_ui::toggle is the only switch and is nice; candidate to be the kit switch if switches stay.
- **Menu rows:** editor_entry (icon+label+keycaps) is the most complete; fold menu_item/menu_text into it.
- **Disabled/focus:** none good enough; need one `ControlState` painter (see section 4).

## 4. Same state, different look across modules
- Selected: ACCENT@30+@110 stroke r6 (tool_button/pixel/gfx) | SELECTED grey + ACCENT_FILL stroke r5 (forge anim) | ACCENT_FILL solid r8 (forge top_button) | ACCENT_FILL solid r12 (stage mode_pill) | tint@40/@190 r13 (tab_chip_icon) | ACCENT@38/@170 r6 (chip_toggle) | CONTROL + underline r5 (segmented) | 2px ACCENT underline r2 (forge tab_chip). 8 looks.
- Hover: HOVER (egui default, icon_btn) | CONTROL (nearly all painted) | tint@90 stroke (tab_chip_icon) | ACCENT_FILL stroke (home_button) | tint*0.55 (shell tabs). Note HOVER (0x2e2622) and SELECTED (0x2f2723) are nearly identical, so selected-vs-hover is unreadable in egui-drawn controls.
- Pressed: only 2 controls draw it (SEPARATOR / CONTROL).
- Disabled: alpha 40-120 on ink, or TEXT_MUTED, or nothing.
- Heights of click targets (literal): 26 x5, 28 x4, 24 x2, 22 x2; spacing.rs defines ROW 30, CONTROL 22, TOOL_BUTTON 32, ROW_H 28 but toolbar controls are 26/28/30/32 in different modules (anim_panel 28x26, pixel/gfx 30x28, forge top_button 28, tab_chip_icon 26, count_pill 25, mode_pill 30).
- Radii on buttons: 2,3,4,5,6,8,12,13,15 used for equivalent controls.
- Godot side: godot/host and addons are in-game (player) UI; only godot/host/project.gd builds a theme (StyleBoxFlat, :203-302) from exported data – not an editor control set, no duplication finding against the egui kit.

## Gaps summary
No error state, no unified disabled/pressed/focus painting, no shared selected token, no stepper, no label+field row, 8 selected looks, ~7 chip impls, ~5 toggle impls, ~5 tab/segment impls, 2 slider families + 5 private sliders, 3 private mini-kits (audio studio/kit.rs, forge_ui.rs, texgen/ui.rs).
