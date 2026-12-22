# C — Duplicated widgets (non-basic controls). Read-only audit of origin/release.

## 1. Colour pickers (the headline)
**Two pickers exist; only Paint uses the good one.**
- Shared, good: `src/ui/theme/colour_wheel.rs` (261 lines: ring/triangle/square `Shape`, `Hsv`, `hsv_from_rgb`, `rgb_from_hsv`, `wheel()`). Used ONLY by Paint (`modules/paint/tabs/paint/colour_panel.rs`, 282 lines: wheel + hex field `hex_commit` + harmony row + palette swatches). Nothing outside Paint calls `colour_wheel::`. It is in the shared place but unused by every other module.
- Everything else: `theme::kit::color_edit_button_{srgb,srgba,rgb,rgba_unmultiplied,srgba_unmultiplied}` (kit.rs:537-557, 5 thin wrappers) which just call egui's stock `ui.color_edit_button_*` (small swatch button + egui's default popup: SV square + hue slider + RGB drag values, no hex-first, no wheel, no palette/recent). Same popup in every module.
- **63 call sites in 40 files, 17 module/areas**: forge 9 files (kit_editors.rs:180, panels.rs:701/705, hub.rs:1520, psettings.rs:533, gradient_ed.rs:108, theme_ed.rs:91/109/110, special_cards.rs:76, tile_ed.rs:328), model 5 files (look.rs, look/detail.rs ×6, rooms.rs ×4, pose/panels.rs ×3, rooms/plan.rs), rig 4 (inspector.rs:488, text.rs:260, exportui.rs:131, tools.rs), texture 4 (texmix, patterns, shaders, nodes), gfx 4 (texgen/ui.rs:97, scene3d nodeui/viewtools/sprite), board 3 sites, vector 3, paint 3 (new_texture, gradient stop at gradient.rs:326, guides), cut, story/dialogue, tiles, pixel (2 sites, pixel.rs:1066/1078), particles, photo, present, brushes, ui/widgets.
- **Bypassing the kit entirely with egui's own picker** (violates CLAUDE.md kit rule): `ui/theme/widgets.rs:217` (`color_rgba`, uses `egui::color_picker::color_edit_button_srgba`), `gfx/scene3d/sprite.rs:182`, `paint/guides.rs:262`. Also `widgets.rs:204 color_rgb` is a 3rd wrapper layer (f32 → u8 → kit) next to the kit's own `_rgb` wrapper.
- Hex parsers: 5 separate (`gfx/texgen/defs.rs:1060 hex_rgb`, `gfx/shaderdef/mod.rs:331 hex_rgb` (f64), `gfx/screenfx/mod.rs:97 hex3`, `story/dialogue.rs:89 parse_hex`, `story/dialogue/canvas.rs:123 hex_color`) plus Paint's `hex_commit`.
- Swatch / palette widgets (all separate): Paint `colour_panel.rs:30 swatch` + `status_bar.rs:198 palette_swatches` + `chrome.rs:601 swatches` + `new_texture.rs:596 swatch`; Texture `patterns.rs:2703 swatch_strip`, `:2719 palette_menus`, `:2676 tile_palette`; scene3d `world.rs:133 swatch_hex` (hex field + swatch); rig `liquid2ui.rs:25 style_swatch`; Board ad-hoc colour rows (`board.rs:602`, 3173, 3215, "Pick any colour"). Palette extraction/quantise lives in Paint `ops.rs:763/811` (only Paint can use it); Pixel has its own palette (pixel.rs:1078) and no wheel; Vector, Rig, Model, Forge have no palettes/recents at all.
- Eyedropper: only Paint (tool icon in `tool_icons.rs`); no other module can sample a screen/canvas colour into a picker.
- Godot side (`godot/`): no colour-picker UI. godot/host is a headless host driven from egui; only `kiln_character_creator` and props.gd mention colours. No duplication there.
- Verdict: **Paint's wheel panel is best**; promote `colour_wheel` + hex field + swatch row + recent/palette into one kit widget `kit::colour_edit` (button → popup using the wheel), and make the 5 `color_edit_button_*` wrappers call it. One change reaches all 63 sites. Forge's "different wheel" = egui's default popup (via kit) at 9 files.

## 2. Gradient editors — 3 impls
1. Paint `paint/gradient.rs` 348 lines (stops, presets `preset_row`, `strip`, `editor`, `sample`, `panel`; colour via egui popup at :326). Best data model.
2. Forge `inspect/gradient_ed.rs` 121 lines: own bar painter + stop markers, edits go over a JSON call to Godot (`Act::Call("gradient"...)`); reads colours from reply, own `Stop` struct (`inspector_pages.rs:24`). Different look (rect segments, 28px bar, marker circles at 9px).
3. Particles/others: no UI (just serialises a Godot Gradient, particles.rs:523). Vector emits SVG gradients (`vector/svg.rs`) with no editor shown; Paint `adjust.rs:541 gradient_map_stops` reuses Paint's.
Shared? No: lives under `modules/paint`. Move to `ui/` and let Forge/Vector/UI Design/Particles/Present use `strip`+`editor`.

## 3. Curve / graph editors — 6 impls (~2,200 lines)
- Paint `adjust_ui.rs:653 curve_editor` (levels-style 0-255 square, histogram, snap reach), Paint `pen_curve.rs:104 curve_graph` (150 lines, pressure), brush `gfx/brush/editor.rs:213 curve_graph` (379-line file), Rig `rig2d/curves.rs` (524), `rig2d/fx_tracks.rs:328 curves`, scene3d `animate.rs:1286 curves` + `curveedit.rs` (583, spline objects, different concept), Forge `inspect/curve_ed.rs` (139, Godot-backed Curve). Cut has `model.rs:48 ease()` but no ease editor shared with them.
- Each has its own grid background, point handles, hit radius, add/delete gestures (Paint: click add / right-click delete; Forge: check differs).
- Best: Paint `curve_editor` (snap reach from `theme::size`, histogram). Not shared; none in src/ui.

## 4. Timelines / keyframe strips — 7 impls
Rig `rig2d/timeline.rs` (1091 lines, best featured), Cut `cut/panels.rs:53` (in a 1424-line file), Pixel `pixel.rs:621`, Jams `jams.rs:919`, Audio `music/arrange.rs:406`, scene3d `animate.rs:1302`, Forge `cutscene_ed.rs:318` (512-line file) + `anim/anim_panel.rs:1122 track_row`. Plus separate playheads: audio `foley.rs:361`, `studio.rs:592`, rig. No shared time ruler / scrub / playhead / keyframe diamond helper. `canvas2d::draw::ruler_h` exists but is Paint-style pixel rulers, not time.

## 5. Node graph editors — 3 impls, 1 shared kit partially used
`src/ui/nodekit.rs` (382 lines: `Wire`, `path`, `draw_wires`, `draw_frames`, `NodeGroup`) is the shared place. Used by 4 files: `gfx/texgen/anim.rs`, `gfx/scene3d/graph.rs`+`nodeui.rs`, `modules/texture/tabs/nodes.rs` (877 lines). Not used by: Story/dialogue canvas (`story/tabs/dialogue/canvas.rs`), Forge (anim blend tree `anim_ed.rs:389`, visual-script?), Mind (`mind.rs`), Board. scene3d/nodeui.rs:63 has its own private `curve()` wire painter next to nodekit's `path`. Partially adopted.

## 6. Tree / outliner / lists — 9+ impls
Tree rows: scene3d `animate.rs:773 outliner` + `docks.rs:145 outliner_dock`; Rig `lists.rs:9 layer_tree_ui` + `rig2d.rs:1473 layer_tree` + `visib.rs:136 tree_eye` + `opacity.rs:45 tree_opacity`; Code `files.rs:164 tree_panel`, `debug.rs:817 var_tree`; Forge `core/panels.rs:1104 tree_row`, `anim_ed.rs:257 tree_panel`, `assets/library.rs:421 tree_row` + `:901 library_tree`; Paint layer rows `layer_panel.rs`. Shared helpers exist only for row selection look: `theme/rows.rs` (selected_row_*, drop_line, 3 fns). `egui CollapsingHeader`/`collapsing` appear 101 times (kit rule says controls come from the kit; check `every_control_comes_from_the_kit` coverage).
List view: `ui/list_view.rs` (186 lines, Tiles/Names/Strokes with a view button) is the shared list body — used by only Paint (`brush_library.rs`, `chrome.rs`) and Board. Forge asset library, Assets library, Texture lists, Rig assets, Model rooms each have their own grid/list.

## 7. Section / card / property-row headers — 10+ impls
`theme/widgets.rs:1033 section` (+`section_row`, `section_title`) is the shared one. Competing: texgen `ui.rs:123 section`, Rig `chrome.rs:5 sec` + `inspector.rs:53 card`, Forge `inspect/traits_card.rs:52 card`, `inspector_pages.rs:346 group_head`, `core/home.rs:45 card`, `core/studio.rs:407 row`, Texture `shaders.rs:470 card`, Paint `drops.rs:343 section_row`. Local `fn row(ui, label, f)` redefined inline in particles.rs:1158, model pose/panels.rs:177, model rooms.rs:1343 (identical idea, 3 copies, inner fns). Brush `editor.rs:38 row`, Paint `pressure_panel.rs:51 rows`.

## 8. Number / vector / transform editors
No shared vec2/vec3/transform editor. Private: scene3d `modpanel.rs:44 vec3` (only copy as fn), Rig `inspector.rs:361 transform_section` (chan_field per channel), inline "X/Y/Z" DragValue triples in scene3d (viewport 7, model_keys 4, rig 3, panels 2, geonodes 2), forge `inspect/projset.rs`, `core/settings.rs`, `rig2d/drive_ui.rs`, Vector, Paint adjust/layers. `theme::drag_value` helper exists (kit) but no labelled-unit variant (px/%/deg); `widgets.rs` has a percent drag only. `rig2d/drive_ui.rs:996 xy_pad` is a unique 2D pad.

## 9. Search / filter boxes
`hint_text(` used 293 times in 111 files; ~35 are search/filter boxes (forge 15, audio 3, rig 2, + assets, board, code, database, git, jams, notes, paint, playtest, refboard, scribe, texture, scene3d ×3). The only named helper is the app shell's `app/shell/tab_strip.rs:894 search_field` (private). No shared `kit::search_box` (magnifier icon, clear x, Esc to clear, width rule). Each module sizes/looks different.

## 10. File / asset pickers
`ui/files.rs` (+ files/inbox, layout, place; 1,087 lines in total) wraps native `rfd` dialogs (`pick_file`/`pick_files`); only 2 raw `FileDialog` sites outside it — good, mostly unified. But no shared in-app asset-reference field (path text + browse + clear + thumbnail): Forge (`assets/asset_lib.rs`, `library.rs`), Assets module (`library.rs`), Rig (`assets.rs`), Texture (`texmix`/`patterns`), Model (`pose/look/library.rs`, rooms) each draw their own.

## 11. Canvas zoom / pan / ruler / grid / checker
Shared: `ui/canvas2d/` (584 lines: `View2D`, `zoom.rs`, `draw.rs` with `checker`, `checker_with`, `ruler_h/v`, `ruler_ticks`, `assist.rs`, `tool.rs`). Used by 17 files: paint 10, plus fonts, mind, particles, photo, pixel, refboard, rig, texture, tiles, vector (1 each). NOT used by: Cut (`cut/panels.rs:12 resp_wheel_zoom` own wheel-zoom), Forge stage (`stage/grid2d.rs:31 draw_grid` own Mapper), Board, Story canvas, Model rooms plan, scene3d 2D views, Scribe (`word.rs:308 ruler` text ruler).
Checkerboard duplicates (6): `canvas2d/draw.rs:4`, `forge/assets/library_bar.rs:7`, `code/preview.rs:57`, `texture/shaders/preview.rs:81 checker_px` (pixel version), `assets/library/thumbs.rs:203 checker`, scene3d `uv_tools.rs:517 checker_pixels` and `scene3d.rs:955 starter_checker` (texture ones). The painter ones differ in colours (SELECTED/BACKGROUND/DOCK), cell size (fixed 12, width/10 clamped 7-14, param) so transparency looks different per module.
Paint `status_bar.rs:63 zoom_pill` is the only zoom control UI; other canvases have none or their own.

## 12. Thumbnails / previews — ≥10 caches
Own thumb generators/caches: Forge `core/forge.rs:148 thumb`, `assets/library.rs:137 thumb` (+rayon pool :130, own budget), `assets/libx.rs`, `stage/pictures.rs:173`; Assets `library/thumbs.rs` (model/tex/flat); Paint `layer_panel.rs:1154 fresh_thumb` (versioned), `canvases.rs:280`; Rig `assets.rs:233`, `switch.rs:119`; Fonts `font.rs:343`; Particles `:627 preset_thumbs`; Model `rooms.rs:1175 make_thumbs`, `pose/look/library.rs:38`. No shared texture-thumbnail cache (key, version, budget, off-thread). Paint's versioned/age-throttled one (`thumb_wait`) is the most careful.

## 13. History / undo lists
`ui/history.rs` (168 lines, generic `History<T>` undo/redo) is the shared MODEL; used by cut, texture, vector, scenes, uidesign, mind, git tools, present. UI lists of history: Paint `history_panel.rs` (137 lines, glyph+text+time, current/undone states) — best; scene3d `viewport.rs:1277 history_window` (floating window), Forge `assets/store.rs:99 history_ui`. Other modules have no history panel.

## 14. Toolbars / tool rails / status bars
- Shared kit exists: `theme/bars.rs` (`bar`, `edge_bar`, `rail`, `rail_w`, slots/placement probe) and `theme/widgets.rs`. Users: Paint only (paint.rs, chrome.rs, status_bar.rs) + `ui/dock.rs`; `rail()` also used by Mind. Everything else hand-rolls: scene3d `docks.rs:290 tool_bar_row`, Audio `music/roll.rs:83 toolbar`, Fonts `font.rs:1611 tool_strip`, Rig `chrome.rs:92 toolbar` + `fx_tracks.rs:272`, Forge `game_view.rs:167`, `stage_overlay.rs:634/788/968 toolbar*`, `library_bar.rs:231`.
- Status bars (6, all separate): Paint `status_bar.rs:18`, scene3d `docks.rs:323`, Rig `chrome.rs:223`, Fonts `font.rs:1026`, Scribe `word.rs:551`, Refboard `docks.rs:129`. Paint's goes through `theme::bars::bar`; the rest do not.

## 15. Empty / loading / error states
Shared: `theme.rs:108 empty_state` (26 uses in 24 files) and `theme/states.rs` (178 lines: `state_card`, `offline_state`, `missing_file_state`, `error_state`, `loading_state`, `focus_ring`). Second implementation: `ui/forge_ui.rs:564 empty(ui, icon, title, body)` (different signature/look; used by scene3d modpanel/panels/sprite, Tiles, Cut, Story, Rig attach/camera, Jams, ...). Third: Rig `chrome.rs:261 empty_state` and `inspector.rs:135 empty_inspector`. So 3 empty-state looks. Progress: `egui ProgressBar` in 23 files directly (+ `loading_state`, Fonts `font.rs:366 progress`), no shared `kit::progress` with one look.

## 16. Toasts / notifications
Shared: `modules/mod.rs:455/530 notify(Level, msg)` → shell `windows.rs:303 toasts`. Duplicate private toasts: `gfx/scene3d/animate.rs:250 toast` and `gfx/scene3d.rs:561 toast` (each stores `(String, Instant)` and draws its own). Inline banners: Forge `script/csharp_ui.rs:320 cs_banner`, Code `cs.rs:227 banners`; `forge_ui::callout`/`chip_color` (751-line `forge_ui.rs`, Forge-style Tone colours via `tone_color`).

## 17. Counts
Colour picker impls 2 (+3 raw egui bypasses); gradient 2 UI; curve ~6; timeline 7; node graph 1 shared kit used by 4 files (4+ modules without); tree/outliner 9+; section/card 10+; search boxes ~35 inline, 0 shared; checkerboards 6; status bars 6; toolbars 10+; empty states 3; toasts 3; thumbnail caches 10+; hex parsers 6.
## 18. Already-shared but under-used (top)
colour_wheel (Paint only) · list_view (Paint+Board) · bars::rail/bar (Paint+Mind) · nodekit (texture, scene3d) · canvas2d (17 files, not Cut/Forge/Board/Story) · states::*_state vs forge_ui::empty · theme::section vs 5 rivals · History<T> (8 modules, no shared panel).
