# Status (24 December 2026, 13:48 UTC)

### 9.4 failures

The first rerun: every unit test but one passes on Linux and Windows, and 192 of 196 Forge engine tests. The last five are fixed on `claude/redesign-batch-5-1798028287` (PR 364); the whole run is on again since 16:50 UTC. **Clay: nothing to do**; your three were one line each, so they are done there too.

- **Flint**: Model shelf one pixel too low, Forge ledger's problems out of sight, Forge tool row too wide in a narrow 3D view, second Export button, a fixed white, icon and label pairs, a stale allowance, a greyed group without a reason, words in the animation and tool rows, the top bar test missing from `tools/test.sh`.
- **Clay**: Rig's Sounds help topic had two lines (now a topic of its own for Events), Ref's "Nothing picked", and `row` in `open_items.rs` read as an icon call (now `tab_row`).
- **Clay's branch to merge (Flint): `claude/project-thread-6jz9i1`, PR #365** (8af569a9). Faults seen in the screenshots of Clay's eleven modules, next to the accepted pictures. Compiled, code and design reviewed; no tests ran. It merges cleanly with PR 364 as of 18:00 UTC. New tests: `ui/dock/host.rs` (lists of two docks scroll apart), `story/tabs/dialogue/canvas/by_hand.rs`. Watch: `ui/dock` (each panel's body now has its own id), `nodekit`, `story`, `code`, `lang/ide`, `git/tabs/projects`, `team`, `fonts`, `brushes`, `rig2d`. `tests.yml` has a new input `before`: `before=false` leaves out the release's own pictures, so a screenshot run takes about 15 minutes.

## Flint

**Tests (the user's choice, 24 December): after #342, no test runs until the end.** A piece merges once it compiles and is code reviewed. Don't start test runs. See `rules.md`; the full run is task 9.4, before any beta. This applies to both sides.

**9.4, the full test run, is running since 15:30 UTC** on `release` at 4e9aac44 (branch `claude/redesign-batch-5-1798028287`). Clay: please don't merge into `release` until this line says it is done; fixes go in through that branch.

### Merged untested

Both sides add a line here (task, PR) after merging.

- 9.2 file tabs (#363, Clay): no tests ran, only compiled and code reviewed. New test: `ui/open_items`. Watch the `app/shell` tests and `dogfood` (opening files, the tab strip, Ctrl+N in Rig, Fonts and Ref now makes a new tab). By hand: closing a module with several unsaved files, recovery after a crash, popped-out windows. After a restart only the last file of a module comes back.
- 9.2 extras in Paint, Fonts, Rig, Ref, Team, Notes and Brushes (#362, Clay): no tests ran, only compiled and code reviewed. New or changed tests: `paint` docks, `ui/dock` (popout, workspace, tree), `gfx/brush/samples`, `brushes/paper`, `fonts` (kern, marks, find, names), `rig2d` docks and events, `refboard` (tools, props, export, docks), `team` free, `notes`, `ui/date`. By hand: Ref's Note and Text tools (a click makes one and edits it).
- 9.2 "Fix now" of Clay's eleven modules, and Story's colours by kind and mini-map (#361, Clay): no tests ran, only compiled and code reviewed. Watch the tests of `nodekit`, `story/tabs/dialogue`, `board`, `code`, `git/tabs/projects`, `paint` docks, `brushes` docks, `fonts` docks and `rig2d`. Shared: node wires go round cards (Model and Texture too), `theme::footer`, off buttons are grey, `dock::host::Content::work_share`.
- 9.2 Forge's look problems (#357): reviewed (code and design), no tests ran and no test was changed. It touches the docks, scene tree, scene windows and the overlay of the view, so watch `e2e.rs`.
- 9.2 shared parts, Home and Settings (#358, in #360): screenshots looked at by its thread, but no tests ran. Changed tests: `shell/top_bar`, `words_tests.rs`. Model's and Level's Object panel is now called Properties, so tests that look for the old name may fail.
- 9.3 Model, Level, Pose and Rooms (#359): no tests ran, only compiled and reviewed (code and design). The four-view test in `drag_tests.rs` was rewritten for one large view and three small. Shared: `src/ui/dock.rs` (tabs squeeze before they drop names) and `src/app/shell/tab_strip.rs`.
- 4.2 and 4.3 (#331, in #342): the last full run was green except 2 Forge tests. Both are fixed in c46749be, not run again: `e2e_shell_game_keeps_the_keyboard_through_maximise_restore_and_resize` and `e2e_output_is_visible_under_the_game_while_playing`. The fix also changes the app: Play no longer hides the panels, "Maximise the game view when playing starts" is off by default. So every Forge test that plays a game now runs with the panels showing.
- 6.5 (#338, in #344): only the scene3d tests ran (green) before the merge.
- 4.11 (#341, in #344): Forge's unit tests ran before its last fix. A control without a name in `audio_panel.rs` is fixed, not run again. `tools/stage_view_test.sh` and `tools/content_test.sh` never ran on a current engine.
- 9.1 (#356): tests only. The counters (`tests/unit/ui/pieces.rs`) ran and passed; the new check for egui's own windows (`tests/unit/ui/window.rs`) has only been compiled.
- 4.14 (#354): no tests ran, only compiled and code reviewed. New test `forge_uses_kilns_words` (`tests/unit/words_tests.rs`); changed `e2e.rs`, `e2e/lint.rs` and `known_messages`. Look on screen at Forge home's right column edge, Back on Export, F listed twice in Help, and gizmo lines at the top of the view.
- 4.8 (#352, in #355): no tests ran, only compiled and code reviewed. New or changed tests: `psettings`, `projset/e2e_keyboard.rs`, `customize`, `crash_tests.rs`, `shots.rs`, `e2e.rs`.
- 4.15 (#348, in #353): no tests ran, only compiled and code reviewed. New host script `godot/host/seltools.gd`; Emit from a mesh, Fit visible area, Scatter and Listen never ran in an engine. Undo after Anchors, Anchor ratio and Wrap in changed last (`LAYOUT_PROPS`, `_one_step`). New or changed tests: `pick_menus`, `pick_tools`, `poly_edit`, `tool_row`, `special_cards`, `e2e.rs`.
- 4.5 (#345 in #347, and #350): no tests ran, only compiled and code reviewed. The second half changed the crash, picture and engine tests (`crash_tests.rs`, `shots.rs`, `e2e.rs`). Try every scene, file, settings and library window in Forge.
- 4.12 (#346): no tests ran, only compiled and code reviewed. It changed tests for Forge's home, the crash message and the engine tests (`e2e.rs`).
- 3.3 and Forge's F3 search (#349, Clay): no tests ran, only compiled and code reviewed. New or changed tests: `settings/tabs/customize/tests.rs` (every page fits 1024x700 and 150%), `stage_cmds/tests.rs`, `shell/search/tests.rs`.
- 3.1 (#351, Clay): no tests ran, only compiled and code reviewed. New or changed tests: `shell/top_bar/tests.rs`, `the_top_bar_is_the_same_in_every_module` in `shell/audit.rs`, and `e2e.rs` in Forge now draws Kiln's Edit menu. Forge now answers the bar's Undo.
- 4.8 (#352) and 4.14 (#354): merged without a test run.
- 4.6 (#340, in #344): Forge's unit tests ran before release was merged in. `godot/host/props.gd` was never parsed by an engine.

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
