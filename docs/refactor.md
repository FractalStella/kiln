# Refactor: mandatory tasks

Every task here must be done as part of the refactor (the architecture review). Each one is approved. When a task is finished, delete it here; the commit message says how.

The refactor ships as a breaking release. Kiln is in closed beta with no users yet, so anything may change: file names in releases, file formats, settings, ids, even generated art (noise, hash and random functions may be merged or replaced).

## Icons are chosen, not guessed
`theme::infer_glyph` guesses each button's icon from its label words, for every button on every frame (lowercasing and building strings each time), and icons are drawn by name strings (`theme::glyph(painter, "plus", ...)`). Add an `Icon` enum, one value per icon in the icon atlas (the build script can generate it with the atlas); `theme::glyph` takes an `Icon`; every button passes its icon (`theme::btn(ui, Icon::Export, "Export PNG")`). About 1,360 button calls: about 1,000 have a fixed label, so a script fills in what infer_glyph picks today; about 350 build their label at run time and need their icon chosen by hand. Then delete infer_glyph. Do it on its own branch and pull request. Also remove the icon wells (`forge_ui::well`, icons in a recessed square): icons stand on their own (docs/design.md).

## Named sizes and spacing
UI sizes are raw numbers (button icon space 22.0, padding, corner radius 6.0, row height 28.0...). Define them in docs/design.md, make each a named constant in the theme, and replace the raw numbers (docs/coding.md: no magic numbers). Spacing already has a scale in docs/design.md: round today's gaps to it (6 to 8; 10, 12 and 14 to 16; 18 and 20 to 16 or 24, inside a group or between groups).

## One UI kit
The kit is `src/ui/` (docs/architecture.md, "Shared pieces": which piece for which job). This list says who builds each piece and what it replaces, so that threads working side by side never build the same thing twice. Numbers are the tasks of the UI plan (22 Dec 2026). Delete a line when its piece is in and its old names are gone.

How to work on it:
- **One owner per file.** A task writes only the files in its "Owns" column. Three files are split by part, as the rows say: `theme/kit.rs` (2.2, 2.3), `theme::apply` (2.1 the visuals, 2.17 the scroll settings) and `theme/chrome.rs` (2.5, 2.15, 2.17). There, touch only your part. It may delete its own "Replaces" lines anywhere, and change call sites. Need something from another row? Call what is there today; that owner moves your call later.
- **Move, do not rewrite.** Start from the best version named in the row. Take it out of `theme/widgets.rs`, `theme/buttons.rs`, `forge_ui.rs` or the module into the owned file.
- **Old names first point at the new piece,** so every screen changes at once. Then move the callers, then delete the old name in the same pull request when it has under about 50 callers, otherwise leave it for the module tasks and keep its line here.
- **Count it.** Run `tools/pieces.sh lower` with your change. If your piece replaces something not counted yet, add a rule; `lower` writes its first counts.
- **Guides.** Your pull request updates your row in "Shared pieces" ("being built" goes).

| Task | Owns | Starts from | Replaces |
|---|---|---|---|
| 2.1 Look (in, 22 Dec 2026; what is left goes with each module's task) | `theme/look.rs`, `theme/colours.rs`, `theme::apply` through `look::visuals` | done | hand-painted hover, selected and orange fills: `tools/pieces.sh` counts them as `state-fill` |
| 2.2 Buttons, switches, choices | `theme/kit.rs` (Button, Checkbox, Radio, closed ComboBox), `theme/buttons.rs`, new `theme/kit/switch.rs`, `choice.rs`, `chip.rs`, the control sizes in `theme::size` | `btn`, `primary_button`, `quiet_button`, `danger`, `icon_btn`, `tool_button`, `segmented_icons`, `forge_ui::toggle` | `main_button`, `btn_wide`, `btn_any`, `sbtn`, `sbtn_on`, `small`, `icon_text_button_min`, `tinted_icon_button`, `icon_btn_tinted`, `icon_toggle_tinted`, `chip_toggle`, `segmented_str`; `forge_ui` toggle, chip, chip_color, pick, brick, bricks; Pixel's `tool_btn`, 3D's `transport_btn`, Audio's `studio/kit.rs` buttons |
| 2.3 Rows, sliders, fields, sections | new `theme/kit/row.rs`, `field.rs`, `section.rs`, `theme/bar_slider.rs`, the TextEdit, DragValue and Slider part of `theme/kit.rs` | `slider_row`, `BarSlider`, `section`, `disclosure` | `bar_row`, `percent_slider`; `forge_ui` field, left_label, value, slab, slab_fold, fold_band, fold_band_with, card, card_marked, group; Rig's `sec` and `card`, texgen's `section`, `vec3` in 3D's `modpanel.rs`, the local `fn row` in Particles, Pose and Rooms, raw `CollapsingHeader`, the search fields written by hand |
| 2.4 Menu (in, 22 Dec 2026) | `ui/menu.rs` | done | Mind's strip of shapes beside its tool column, an always open popup: it goes with 2.7. The export cards still hold buttons: 2.21. Rows with no fitting icon (Save) have an empty column until 2.10 draws one. A plain button as a menu row is counted as `menu-row`, which stays at 0 |
| 2.5 Dialog | new `ui/dialog.rs` | `dialog_window` | `dialog_look`, `delete_twice` as a question, own `Window::new` and `Modal::new`, the confirm windows of Library, Studio, Music, Git Tracker, Settings and Forge |
| 2.6 Docks | `ui/dock.rs`, `ui/dock/` except `popout.rs` | `dock::host`, `tree`, `adaptive`, `workspace` | `dock::movable`, `dock::side_panel`, raw `egui::Panel` sides, `fixed_panel`; Forge's `core/docking.rs` goes in 4.1 |
| 2.7 Pop-out | new `ui/dock/popout.rs` | `dock::drop_panel`, `dock::card` | floating tool windows (brush settings, filters, UV editor, node editors, history), own `Area::new` |
| 2.8 Bars | `theme/bars.rs` | `bar`, `edge_bar`, `rail`, Paint's `status_bar.rs` and `zoom_pill` | `theme::top_bar`, `status_item`, the status bars of Model, Rig, Fonts, Scribe and Ref, own tool bars, second ☰ (rows move to `Tab::menus`) |
| 2.9 Tabs | new `ui/tabs.rs` | the dock host's tabs, Paint's `canvas_tabs` | `theme::tab_bar`, `forge_ui::tab_chip_icon`, Board's `tab_strip`, Forge's scene tabs, `sub_tabs` and dock tabs. Views inside a panel use `segmented` (2.2) |
| 2.10 Icons | new `theme/icons.rs` (`enum Icon`), `theme/glyphs.rs` | `theme::glyph` | `infer_glyph`, `icon_tip`, `kind_icon`, `forge_ui::icon`, Forge's `kind_glyphs.rs`, `tool_glyph`, `small_glyph`, font symbols. Also "Icons are chosen, not guessed", above |
| 2.11 Kinds | new `theme/kinds.rs` | `suite::colour_of`, Forge's `file_kinds::tint` | `glyph_tint`, `insight::colour_of`, `cutscene_ed::colour`, `vshader::port_color`, `lang::ide` `kind_colour`, `adjust_ui::kind_tint`, `bone_color`, `sound_color`, `Tone` for anything but a message |
| 2.12 Colour | new `ui/colour/` (wheel, button, swatches, hex) | `theme/colour_wheel.rs`, Paint's `colour_panel.rs` | the five `kit::color_edit_button_*`, `color_rgb`, `color_rgba`, stock pickers, the six hex readers, the swatch rows of Board, Texture, Ref, Rig and 3D |
| 2.13 Gradient, curve | new `ui/gradient.rs`, `ui/curve.rs` | Paint's `gradient.rs`, `adjust_ui::curve_editor` | Forge's `gradient_ed.rs` and `curve_ed.rs`, Paint's `pen_curve::curve_graph`, the brush editor's `curve_graph` (3D's `curveedit.rs` shapes objects, a different job: it stays. Curves of keys over time belong to 2.23) |
| 2.14 States, notices | `theme/states.rs`, new `theme/note.rs`, the toasts in `app/shell/windows.rs` | `state_card`, `modules::notify`, `forge_ui::callout` | `forge_ui` empty, callout, git_missing, heat_meter; Rig's two empty screens, both 3D `toast`s, Code's and Forge's banners, raw `ProgressBar` |
| 2.15 Pattern | `app/backdrop.rs`, `app/wallpaper.rs`, `theme/chrome.rs` heat lines | `wallpaper::solid`, `exclude` | `heat_lines` and `window_heat` in windows and panels |
| 2.16 Words | new `tests/unit/ui/words.rs`, `util/text.rs`, `util/time.rs` | `size_text`, `ago` | `storage::human`, `debug_more::bytes_text`, number text written by hand |
| 2.17 Stillness | the scroll settings in `theme::apply`, `scroll_list` | `scroll_list`, `enabled_group` | bold as a selected look, bare `ScrollArea` where a list jumps |
| 2.18 Tooltip | new `ui/tip.rs` | `steady_tip`, `flyout::tip` | `forge_ui::tip`, `rich_tip`, own `on_hover_ui` cards. `on_hover_text` stays and takes the shared look |
| 2.19 Actions, help window | `ui/actions.rs`, `ui/keymap.rs`, `ui/shortcuts_window.rs`, new `ui/help.rs` | the same files | Forge's `core/keymap.rs`, `core/help.rs` and Keys tab, the shell's F1 text, `Tab::commands`, `run_command`, keys read by hand |
| 2.20 Search | the palette in `app/shell/menus.rs` | the same | Forge's own command list and F3 |
| 2.21 Export | new `ui/export_card.rs` | `theme::export_window`, Paint's `export_dialog` | the export windows of Story, Studio, Music, Library and Rig |
| 2.22 Lists, pictures | new `ui/tree_list.rs`, `ui/thumbs.rs` | Paint's `layer_panel.rs` rows and `fresh_thumb` | `eye_toggle`, `lock_toggle`, `radio_eye`, Rig's `lists.rs`, 3D's `outliner` and `outliner_dock`, Forge's two `tree_row`s, the other picture caches |
| 2.23 Timeline | new `ui/timeline/` | Rig's `timeline.rs` | the timelines of 3D, Forge (animation, cutscene), Cut, Pixel and Audio; the curves of keys in Rig's `curves.rs` and 3D's `animate::curves`, drawn with `ui::curve` |
| 2.24 Nodes | `ui/nodekit.rs` | the same | Story's canvas wires, `nodeui::curve`, Forge's blend tree |
| 2.25 Help topics | `assets/help/` | the `help()` texts | `Tab::help`, once every text has moved |

Where two tasks meet:
- **2.2 and 2.4:** 2.2 draws the closed drop-down, `ui::menu::style` spaces the list it opens.
- **2.2 and 2.9:** switching a mode or a view is `segmented`; only panels and documents get tabs.
- **2.3 and 2.12, 2.13:** 2.3 lays out the row, the colour or curve button inside it comes from the other piece.
- **2.5 and 2.7:** a dialog asks for an answer and blocks; anything you keep open while working is a pop-out.
- **2.6, 2.7 and 2.9:** 2.6 owns where a panel sits, 2.7 the step from popup to panel, 2.9 how its tab is drawn.
- **2.10 and 2.11:** 2.10 owns the shape, 2.11 the colour.
- **2.19 and 2.25:** 2.19 builds the window with the key list, 2.25 adds the topics.
- **`forge_ui.rs`:** 2.2, 2.3, 2.9, 2.10, 2.14 and 2.18 each empty their part. The last one deletes the file.
- **No new `Tab` method is needed:** menus use `Tab::menus`, Export uses `Tab::bar_end`, keys and search use `Tab::actions`.

## Shared library: everyone reads, changes go through its functions
Modules get a read-only view of `Shared::textures`; adding, updating, renaming and removing go through `Shared` methods that record their own events; remove the per-frame comparison (`sync_events`), which also misses edits that forget to bump `rev`. 51 direct uses to move. Non-picture files (`Shared::files`, `keep`, `add_file`) already live there, and the shell saves them (`file_entries`, `load_file_entries`, only where the Library is saved). Do it with the shared assets library task (docs/status/tasks.md).

## One way to run games
Games can still run inside Kiln (the old in-process fallback, `KILN_GAME_INPROC=1`, `engine::inproc()`) besides their own engine process. Bring its two extras to the normal mode (Move/Rotate/Scale in the Game tab, profiler watch expressions), or ask the user to drop them, then delete the fallback.

## One path per module
`src/lib.rs` re-exports moved modules under their old names (`crate::theme` and `crate::ui::theme` are the same). Remove the old names so every module has one path.

## One glTF writer
`gfx/scene3d/glb.rs` and `formats/export.rs` (with `formats/export/gltf.rs`) each build glTF/GLB files with their own `Bin` buffer (data, views, accessors). Keep one writer in `formats/` and have Model call it. Check first whether the `gltf-json` crate (MIT/Apache) can replace the hand-built JSON.

## Safe saves everywhere
About 200 `std::fs::write` calls in src/ write files the user owns. Move them to `util::files::save_file` (docs/coding.md), module by module during the folder review.

## No macOS branches
Kiln runs on Windows and Linux only. Remove the leftover `cfg!(target_os = "macos")` branches (forge/project/export.rs, project_menu.rs, web.rs, projects/release.rs, app/shell.rs); where one opens a file or folder, call `platform::open_target`. Check first that a branch is not about exporting games to Mac.

## One slug
Nine functions turn a name into a file-safe name, each with its own rules: `formats/export.rs`, `scene3d/glb.rs`, `ui/files/place.rs`, `gfx/texgen/ui.rs`, `audio/sfx` (`slugify`), `music/export.rs`, `dialogue/addon.rs`, `projects/release.rs`, `formats/dialogue/model.rs` (`slug_s`). Keep one in `util::text` (with an option where a caller really needs different rules) and replace the others.

## One undo
Kiln has three undo paths: tabs with their own history (`undo_step`, 25 tabs, about 16 with hand-made stacks instead of `ui/history.rs`), shell snapshots (`shell_undo` + `undo_entries` + `undo_restore`, 14 tabs: the shell copies the tab's saved data after each action, src/app/shell/undo.rs), and passing Ctrl+Z on to the focused text field. Replace the first two with recorded steps: every change a tab makes is a step that knows how to undo and redo itself, kept in a shared step stack (an upgrade of `ui/history.rs`, owned by each tab) with a ready-made snapshot step for small documents. Each tab moves to it at its rework; when the last snapshot tab has moved, delete `shell_undo`, `undo_entries`, `undo_restore` and the shell's snapshot code. The trait then keeps `undo_step`, maybe with `undo_name` for the menu label.

## One export on save
After a successful save the shell asks each saved tab `export_files(for_game, stem, cx)` and writes the result in the background: files without a folder go into the game project (when it updates on save), files with `ForgeFile::to_folder` go to the folder the user chose. At each tab's rework: move its `forge_files` into `export_files`; Model moves its Godot sync and Rig 2D its export target out of `after_save` into `export_files` with `to_folder`. A tab opened with `OpenAs::InPlace` (a game file edited from Forge) also returns that file from `export_files`, with `to_folder` set to its folder; Forge's `write_back` (forge/host/embed.rs) then takes the file exported to that path for every type, instead of `assets` for .png (with its `pixel_sheet.png` exception), `forge_files` for .wav and `asset_bytes` for .glb. Model, Pixel and Audio do it at their rework. When the last one has moved, delete `forge_files`, `after_save`, `exports_itself_on_save`, `asset_bytes`, the shell's `"rig" | "cut"` check in `export_after_save` and write_back's per-type code.

## Review the Tab trait
Go through every method of the `Tab` trait (src/modules/mod.rs) one by one with the user and redo it where needed. Every method gets a doc comment saying exactly what it expects and returns, so no field is lost or misread. Methods are wired where the shell calls them even when no module fills them yet; modules fill them at their rework.

Applied: `id`, `ui`, `save_entries` and `load_entries` (kept, documented; tabs move to `project::entries` at their rework), `as_any_mut` (removed: the Library's file list moved into the shared library, and the dogfood test reads the selected stage tool from the screen), `on_show` (new), `on_hide` (was `hidden`), `while_hidden` (was `background`), `loaded` (was `ready`, test-only), `suggested_name` (was `doc_name`).

Decided, still to apply:
- Actions (built: `ui::actions::Action`, `Tab::actions` and `Tab::run`): each tab lists what it can do once (id, label, keys, mouse gesture); the shell fills the command palette and F1 from it and runs an action when its keys are pressed; buttons take their tooltip from it. At each tab's rework, move `help`, `commands`, `run_command` and the tab's own key handling into actions, and explanations into button tooltips or the module's docs note; then delete the three OLD methods.
- `placeholder` leaves the trait: the shell stores each slot as built or not built (an enum that derefs to the tab), and the `Unbuilt` stand-in with its fake `revision`/`reset` goes away. About 70 places index `tabs`, tests included.
- At their rework: Dialogue, Shader and Brushes fill `suggested_name` with their name, and Rig 2D, Model, Paint and Pixel with the file they were imported from; slow GPU tabs fill `loaded` if their screenshots come out half-drawn; the Library uses `on_show` to refresh.

Undo: see "One undo" above; `undo_step` stays, the three snapshot methods are marked OLD in the trait.

Export on save: see "One export on save" above; `export_files` is new, `forge_files`, `after_save` and `exports_itself_on_save` are marked OLD.

Applied: `revision` (kept, documented; `Steps::revision` gives it for free to tabs that record their changes).

Applied: `unsaved_files` / `save_files` (were `unsaved_work` / `save_work`: tabs that edit files on disk in place list the unsaved files, and the save prompt names them).

Applied: `reset` (kept, documented).

Opening files: `open(path, OpenAs, cx)` is new (`Here`, `Other`, `InPlace`) and the shell only calls it; its default calls the OLD `open_path_active`, `open_path` and `open_asset_file`, which each tab merges into `open` at its rework, then they are deleted.

Applied: `catches_drop` (was `takes_drop`, documented).

Applied: modules declare the file types they open (`suite::Module::opens`, kinds in `crate::formats`); `suite::opening(ext)` replaced the shell's `drop_targets` table and its ink/csv table.

Applied: `assets` (kept, documented; how it fits with the shared library is part of the shared assets library task in docs/status/tasks.md).

`asset_bytes`: marked OLD, see "One export on save".

`commands` / `run_command` / `help`: marked OLD, replaced by actions (above).

Examples: `example` is new and the shell, screenshots and tests call it; `make_example` is deleted (nothing overrode it); `test_scenario` and `load_example` are marked OLD and each tab merges them into `example` at its rework. Two audit tests still call `test_scenario` after `example`, as before; drop those calls when the last tab has merged.

All methods are reviewed. Still to apply from the decisions above: `placeholder` (shell slots), and each tab's move to the new methods at its rework.
