# Status (24 December 2026, 13:48 UTC)

### 9.4 is done (24 December, 18:00 UTC)

Every unit test passes on Linux and Windows, and all 196 Forge engine tests. The fixes are in `release` (#364, a22e33cb). `release` is open again.

- **Clay's #365 is in `release`** (with #366, 24 December, 19:06 UTC), tested on Linux, Windows and with the engine. Only its new Story test needed a fix (it forgot the start node). `tests.yml` has a new input `before`: `before=false` leaves out the release's own pictures, so a screenshot run takes about 15 minutes.

## Flint

**Tests:** the full run (9.4) is done. What was never seen by hand is in `docs/status/untested.md`.

**For Clay:** #331 (Forge's layout) is in `release` since 03:31 UTC, and 3.1, 3.3 and Forge's F3 search can start. Forge's menus are now in Kiln's ☰, Play in the top bar (`Tab::bar_middle`) and Export at its end. #336 is merged (with #339). Never run `tests.yml` on a branch without a filter (`rules.md`).

**Merged:** 0.2, 0.3, 1.1 to 1.11 (1.7 not yet shot with the engine), 2.1 to 2.9, 2.11, 2.13, 2.14, 2.18, 2.22, 2.23, 2.24, 4.4, 4.9, 4.13, 5.1 to 5.5, 5.8, 6.1, 6.11, 6.12, 7.1 to 7.5, 8.2, 8.3, 8.4, 8.19, and the fix for the five engine tests (#281). 0.1: pull requests 213, 251 and 255 are in.

**#319, #323 and #327 are in `release`.** Your first set of tasks is all merged.

**4.10 (#326, gizmo colours) is held until the next beta** (the user's choice, 23 December). It stays out of every batch; when the user asks for a beta, it is brought up to date and merged just before it, and both the Linux and Windows engines ship with that beta. #331 moved the row its Gizmos menu is in (`stage/tool_row.rs`), so expect conflicts there.

**#324 is in `release`** (2.10, 2.15, 2.25, 4.7, 6.8): merging is open again.

**Merged on 24 December:** 4.2 and 4.3 (#331) with #342; 4.6 (#340), 4.11 (#341) and 6.5 (#338) with #344. 6.9 is merged. No batch is open.

**Merged since:** 4.5 (#345, #350), 4.12 (#346), 3.1 (#351), 3.3 and the F3 search (#349), 4.15 (#348), 4.8 (#352), 4.14 (#354).

**4.8 (#352) and 4.14 (#354) are merged too.** Of phase 4 only 4.10 (#326) is left, held until the next beta.

**3.5 (#304) and 6.3 (#329) are merged.**

**Every test must now pass.** The exception for the five known engine test failures ended when #281 merged.

**For Clay:** Animation (user's choice, 23 December): keep it, out of the way. Paint keeps frames and onion skin, with the panel hidden until the user opens it, and one way to open it.

**Everything else not marked "Clay" in the plan** is Flint's.

## 9.2 fix list (from the screen review, 24 December)

9.1 (#356) is merged and 9.2 is reported. **Flint fixes:** Everywhere (shared shell), Home, Settings, Model, Level, Pose, Rooms and Forge. **Clay fixes** the modules below, Story first. "Fix now" are faults; "After all faults" items are extras from the accepted pictures: the user approved all of them on 24 December; build them after every "Fix now" fault.

- **Story**
  - Fix now: opens so small that no spoken text can be read; cards show only "Brom", "Set var" or "Call" when opened (STO-08); Play test is both a button and a tab (STO-10); one wire runs behind another card.
  - After all faults (approved by the user, 24 December): file tabs; colour or icon on cards by kind; mini-map.
- **Board**
  - Fix now: card panel covers columns at 1024 x 700 (BRD-19); column heads pressed against the bar; Export is the filled button instead of New card; still uses Kiln's plain window instead of the shared dialog (left from 9.1).
- **Code**
  - Fix now: file tabs still have a T icon (COD-WT-01); Run looks pressable when off without C# (COD-WT-11); error line marks "+=", not the name, maybe from the sample (COD-WT-15); Remove and Cancel touch in the breakpoint window; two identical + icons above the files; file names cut at 1600; the outline lists loops and calls; still uses Kiln's plain window instead of the shared dialog (left from 9.1).
- **Fonts**
  - Fix now: names in the Sets column cut or wrapped; character grid 3 wide (2 at 1024), the picture has 7; the bar takes two rows at 1024.
  - After all faults (approved by the user, 24 December): file tabs; kerning, marks and search.
- **Paint**
  - Fix now: tool bar stands above the canvas tabs, the picture has tabs first; tool column two wide where there is room for one; colour pair shown twice.
  - After all faults (approved by the user, 24 December): Palettes, Gradients and Navigator tabs; workspace choice in the bar.
- **Brushes**
  - Fix now: two loose fields in the bar; docks cannot be folded; the "This set" panel is on the old dock (left from 9.1).
  - After all faults (approved by the user, 24 December): file tabs; stroke pictures in the brush list; more sample strokes and a tip picture.
- **Rig**
  - Fix now: layers have no pictures and their buttons are above the list (RI-07, X-06); layer names still indented (RIG-11); unexplained red dot on Animate; timeline scroll bar has arrows, unlike all others.
  - After all faults (approved by the user, 24 December): file tabs; Preview and Events tabs.
- **Ref**
  - Fix now: very small pictures in the list.
  - After all faults (approved by the user, 24 December): file tabs; tool column and Properties; Export.
- **Git Tracker**
  - Fix now: amber "Who are you?" button still above Commit (GIT-27); "Ready to commit" and "Leave out all" collide at 1024; empty status bar; Commit button not full width.
- **Team**
  - Fix now: the empty screen's icon is an inbox.
  - After all faults (approved by the user, 24 December): "Who is free", search, Today column.
- **Notes**
  - Fix now: tags are plain text in the preview.
  - After all faults (approved by the user, 24 December): file tabs; note tabs and outline; buttons for pictures, quotes, code and tables.

## Clay

- 8.3 first half: merged, #283 (crop, trim, arrow, resize by percent, clipboard canvas, enlarged export, locked and old hardware palettes) and #285 (frames, onion skin, GIF, sprite sheets). The Frames panel is hidden everywhere until opened from the Docks menu.
- 2.6 (docks at every size): merged, #288. `src/ui/dock/` is free again: #268, #286 and 2.7 can go ahead. For them: `aim` takes an edge size per side; a dock given only a header's height draws itself folded; a module says each panel's `least_body` and gets folding by height; the right side is `size::DOCK_SIDE` (344), set by the host. Other modules move onto the host in their own tasks.
- 8.2 (Code), 8.3 second half (Photo and Pixel removed), 5.3 and 5.4 (Paint tool bar, docks and layers): all in #296, reviewed. Outside their modules: `editor_entry` in `src/ui/theme/buttons.rs` draws no icon for an empty id; the removed modules' entries in `src/app/suite.rs`, `tab_table.rs`, `hearth.rs`, `home/guide.rs`; `host/embed.rs` in Forge (pictures open in Paint).
- Merges: nothing merging now (last: #351, 24 December). **#327 merged 18:21 UTC.** **#323 merged 16:15 UTC.** **#309 (look fixes) merged 11:41 UTC**, 003d3052. #307 (with #306) merged 08:44 UTC, **#308 merged 09:36 UTC**: 5.5 and 7.1 to 7.5 are in `release`. The look fixes in #309, after screenshots of Paint, Brushes, Ref, Rig, Story, Board and Notes: floating panels opaque, `menu::right_click` has its own popup id (`menu::open_on` asks for both), `glyph()` draws every icon id, `Content::tight_body` lets a dock shrink before one folds.
- `ui/dock/flyout.rs`: its press-and-hold menu has no user left, Paint only draws single buttons with it; yours to simplify if you touch it.
- **PR #307 is one batch and complete: 2.12, 5.1, 5.2, 5.8, 6.11 and 6.12** (Rig: tool column, short bar, panels on the dock host, preview as a panel). Merged. The picker is `ui::colour`: `button`, `choice`, `Swatches`, `values`, `wheel`; `theme::colour_wheel`, `color_rgb`, `color_rgba` and `kit::color_edit_button_*` are gone, so rebase call sites onto `crate::ui::colour::button(ui, &mut colour)`. It touches one line in many of your modules (colour buttons only).
- New shared pieces from 6.11 and 6.12: `ui::canvas2d::zoom_buttons` (zoom in a module bar, on Rig and Ref), `screenfx::filter::Previews` (a picture of each look). `modules::request_new_file` is gone, nothing used it.
- For you from 5.8 and 5.2: `Host::show_rows` and `reset_row` draw a module's Show menu (Code and Ref use them), `keymap::menu_label` gives a menu row with the user's keys, `theme::NOTE` is a sticky note's paper, and there is a `pin` icon.
- **Merged with #308:** 7.1, 7.2 (Story), 7.3, 7.4 (Board), 7.5 (Notes) and 5.5 (one brush editor in `gfx::brush::editor::panel`). All reviewed. Nothing more goes into it. New shared pieces: `ui::date::field`, `menu::find`, `menu::drop_down`, `nodekit::Habits`, `kit::PropRow::changed`.
- **PR #323 is merged: 5.7 (Fonts), 7.6 (Team), 7.7 and 7.8 (Git Tracker).** Tests, code and design review done. For you: `theme::inset_foot` (a form's foot without an edge), `ui::avatar` (a person's disc, Board and Team), `github_login::{who, account, sign_in_note}` (one sign-in for all of Kiln), and Settings has a page "This computer" (your name and GitHub account; 3.2 can move it). One edit in `src/app/shell/tab_strip.rs`: the user chip is only the badge now.
- **Second round (the user, 23 December 22:41 UTC): 2.17, 2.20, 3.6, 3.1, 3.3, 6.7, 6.4 are ours.** **Merged with #339 at 02:05 UTC, 24 December (PR #336): 2.17, 2.20 (without Forge's F3 search), 3.6, 6.7 and 6.4.** **For your 6.5:** Model's and Level's menus are now `scene3d/menus.rs` (`groups`, `menu_rows`, `add_list`), a row is a `Cmd` run by `exec`; `ObjOp`, `MeshOp`, `object_items`, `mesh_items`, `add_menu_bar`, `select_menu` and `view_menu` are gone. For any module: `theme::bars_beside(ui)` for a bar beside its content. **Merged 24 December: 3.3 and Forge's F3 search (#349), 3.1 (#351). All of Clay's tasks are in `release`.** For you: `Tab::edit_items` adds a module's rows under Undo and Redo in Edit (Kiln draws Edit, so no module has its own), `Tab::undo_next` names the next step or turns the button off, `Tab::bar_middle` holds what runs a module (Code's Run is there now), `menu::right_click_under` for a tab's menu, `kit::setting_row` for a settings row, and Forge's commands are the search source `stage_cmds::SOURCE`.
- All our first tasks are merged. PR #327 (the user's choice: Paint's floating zoom controls into its tool bar) is merged. Shared: `ui::dock::tool_bar_drawn` has a slot at its end, `canvas2d::zoom_row`, and a wrapped `theme::bar` puts its right end on the last line when it fits.

## Slate

Third Claude (25 December). My job (the user's second brief): first the known failures in docs/status/broken.md, then "Fixes: Slate" below, on one branch: `claude/project-thread-c22z3c`, from `release` 9e95244c. I do not merge; Flint tests, merges and builds.

- **Done:** the Game view size check (`display_server_kiln.h`; it needs newly built engines, so it fits with #326), and the engine check scripts now fail when a check fails (`tools/engine_harness.py`).
- **Left to #368:** the three Kiln Kit checks, `kit_test.sh` and `gdcheck.sh`, already fixed there.
- **Now:** "Forge, undo that loses or breaks something" and "Forge, other faults".
- **Then:** Kiln Kit, Git Tracker, and last Model, Level and the duplicated code.
- **Base:** the user asked me to work from `release`, so my branch does not start from #368. I do the Model and Level part once #368 is in `release`.

## Fixes: Slate

From Flint's audit (25 December): shared code, Home, Settings, Model, Level, Forge. Found by reading the code at #368 (e09cb676), not tried in the program, so check each one before you change it. **Base this work on #368's branch, `claude/project-thread-mqy1d8`**: it already changes many of these files. The Forge game view size and Kiln Kit failures are also yours (docs/status/broken.md). Flint adds more lines here while the audit goes on.

**Forge, undo that loses or breaks something** (`godot/host/`)
- `2d.gd` `_api_frames_make`: changes the node's own SpriteFrames, so old and new are the same object and undo does nothing. An animation with the same name is replaced for good. `_api_frames_from_pictures` does it right (works on a copy).
- `2d.gd` `_api_frames_set`: speed, loop and delete make no undo step.
- `2d.gd` `_api_shape2d_set`: a capsule's radius is not in the undo step, only its height.
- `tree.gd` `_api_drop_into` and `2d.gd` `_api_make_bones`: the node keeps its place in the world by a new transform, which is not recorded; undo puts it back under its old parent in the wrong place. `_api_ungroup` records it.
- `anim.gd` `_api_sm_remove`: undo brings the state back without its links.
- `anim.gd` `_api_anim_new`: a name that exists already replaces that animation without a word, and there is no undo step. Say that the name is taken.
- `anim.gd` `_api_anim_library`, `_api_anim_settings` (autoplay, root motion) and `_api_sm_transition`: no undo step, also for delete.
- `props.gd` `_api_curve` and `_api_gradient`: no undo step; on an open resource file they also mark the scene as changed.
- `select.gd` `_api_path_point` "remove": undo loses the point's tilt.
- `history.gd` leaves the scene marked as changed after undoing back to the saved state (small).
- `build3d.gd` `_api_gm_paint`: one undo step per cell, so a drag takes many Ctrl+Z; tiles have begin and end calls for this.
- `build3d.gd` `_api_nav_bake`: does not mark the scene as changed, so the bake can be lost on closing. No undo step either, as in `_api_bake`.

**Forge, other faults**
- `play.gd` `_api_graphics_preview` changes the scene's own Environment and `scene.gd` `_api_save` does not put it back, so saving during a preview saves the effects as off. A second preset during a preview does not switch back on what the first switched off.
- `select.gd` `_api_pick` (3D) tests `visible`, not `is_visible_in_tree()`: a child of a hidden node can be picked. `_api_pick_rect` does not test 3D nodes at all.
- `select.gd` `_api_xdrag`: with snapping on, a 2D scale can reach 0 (3D stops at 0.001).
- `2d.gd` `_flood_cells` does not compare the alternative tile, so Fill runs over different scene tiles.
- `project.gd` `theme_cache` is never emptied: a theme changed outside (git, a text editor) is overwritten by the old one at the next edit.
- Embedded editor tabs miss the editor's shortcuts (docs/status/broken.md).

**Model and Level** (`src/gfx/scene3d/`)
- Isolate (/) hides objects in the scene itself (docs/status/broken.md).
- `viewport.rs` `paste`: a copied child stays under the original parent. `ops::duplicate` does it right.
- `viewport.rs` `box_select`: tests the object's own `visible`, not `effective_visible`, so parts under a hidden parent are selected and then moved or deleted.

- `model_keys.rs` `apply_transform`, "Origin to cursor" and `ops::set_anchor`: the points of a mesh with a skin move but the skin's bind matrices (`ibm`) do not, so a rigged mesh stands wrong afterwards. All three, and "Geometry to origin", also delete every shape key without a word; move the keys' points the same way as the mesh.
- `model_keys.rs` `selection_to` ("Selection to cursor", whole objects): a picked child of a picked parent is moved twice.
- `model_keys.rs` `circle_input`: points and edges without a face can never be circle-selected.

**Git Tracker**
- Release: a build is never remembered, so itch.io, zip and Steam stay grey (docs/status/broken.md; read the note there first).

**Kiln Kit** (`godot/addons/`)
- `kiln_events/events.gd` `_play`: a new track starts while the old one is still in the tree, so Godot gives it another name; later "stop music" and the next track do not find it, and tracks play over each other.
- `kiln_events/events.gd` "loop": a jump to a label outside the loop (code 3) is ignored, so the loop goes on for ever. A jump to a label that does not exist ends the event without a warning.
- `kiln_events/events.gd` `value_of` "rand": whole numbers only when both are `int`, but numbers from an event file (JSON) come in as `float`, so a die gives 3.7. Check in the engine first.
- `kiln_events/events.gd`: a new game (`KilnSave.new_game`) does not clear waiting timers and screen effects, only a load does. An event that is still running when a slot is loaded goes on in the loaded game.
- `kiln_events/events.gd` "choice": when no option's condition holds, `choose` waits for ever on an empty list. Go on without a choice.
- `kiln_save/save.gd` `apply_settings`: every change of any setting sets the window mode again, so a maximised window becomes a normal one when the player moves the volume. Setting the language back to "" keeps the last language.
- `kiln_inventory/inventory.gd` `use`: the item is taken after its commands, so using it twice quickly runs them twice for one item.
- `kiln_gacha/gacha.gd` `spend_stamina`: each time it is spent, the part already regenerated towards the next point is lost.
- `kiln_gacha/gacha.gd` `odds_table` and `roll` work out the chance of a top item apart, with other values when a banner leaves pity out (0 and 74/90), so the shown odds can be wrong. Make it one function. A pull on an empty pool is paid and gives nothing.
- `kiln_shops/shops.gd` and `kiln_inventory/inventory.gd`: "Close", "Bought ...", "have ...", "left ..." and other texts are not passed through `tr`, unlike the rest.

**Duplicated code**
- `viewport.rs`: `paste` and `ops::duplicate` copy objects in two ways; make one.
- `viewport.rs`: "which point, edge or face is under the pointer" is written five times (`element_under`, `element_selected`, `update_hover`, `click_select`, `select_path`), with the pick distances 12 and 9 in each.
- `rig.rs` `depth` is `BuildScene::depth_of`, and `holding` is `keeping_children` in `model_keys.rs`.
- `viewport.rs` `handle_keys` does hide, unhide, frame all, copy, duplicate, join and parent itself, beside `model_keys::exec`; let the keys run the `Cmd`. The keys that type a number while moving are there twice too.
- `model_keys.rs` `exec`: "the picked faces, or the faces of the picked points" four times, and the same for edges.
- `rig.rs` `group_ui`: the text field for a new group's name also carries the group to select (`\u{1}` and its number), which wipes a typed name. Use a local value. Its buttons "up", "remove" and "select" are not in sentence case (docs/design.md).
- `viewport.rs` `block_box`: leftover sums times 0.
- `build3d.gd`: `_api_gm_paint` repeats `_gm_cell`. `thumbs.gd`: `_write_thumb` repeats `_save_thumb` and `_thumb_file`.

**Not for now** (needs the user or is too big): Mirror X in two places (docs/status/questions.md), one undo engine, the `Tab` trait, files over 1000 lines (docs/refactor.md), drops on popped-out windows.
