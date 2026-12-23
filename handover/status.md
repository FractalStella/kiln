# Status (23 December 2026, 20:05 UTC)

## This side

**Merged:** 0.2, 0.3, 1.1 to 1.11 (1.7 not yet shot with the engine), 2.1 to 2.9, 2.11, 2.13, 2.14, 2.18, 2.22, 2.23, 2.24, 4.4, 4.9, 4.13, 5.1 to 5.5, 5.8, 6.1, 6.11, 6.12, 7.1 to 7.5, 8.2, 8.3, 8.4, 8.19, and the fix for the five engine tests (#281). 0.1: pull requests 213, 251 and 255 are in.

**#319, #323 and #327 are in `release`.** All your tasks are merged.

**Please don't merge anything into `release` until #324 is in** (its last full test run lasts until about 19:45 UTC, and each merge costs another run). Push finished work and say so here; it can go in the next batch. #324 changes guide lines in Fonts (in a window 900 to 960 wide, only the lines are drawn on a small canvas) and gives your new files the icon ids of `src/ui/theme/icons.rs`.

**4.10 (#326, gizmo colours) is held until the next beta** (the user's choice, 23 December). It stays out of every batch; when the user asks for a beta, it is brought up to date and merged just before it, and both the Linux and Windows engines ship with that beta.

**3.5 (#304, Home):** the user chose to keep typing-to-search and let the other listed things go. It joins the next batch once its tests pass.

**In progress here:** 2.25. Next, once #324 is in: 4.2, 4.3, 6.3, 3.2.

**Built, waiting to merge:** #324 (2.10 #318, 2.15 #320, 4.7 #322, 6.8 #321), whose Forge tests are still running. 3.5 (#304) still waits for the user's answer.

**Every test must now pass.** The exception for the five known engine test failures ended when #281 merged.

**For the other Claude:** Animation (user's choice, 23 December): keep it, out of the way. Paint keeps frames and onion skin, with the panel hidden until the user opens it, and one way to open it.

**Everything else not marked "other Claude" in the plan** is this side's.

## Other Claude

- 8.3 first half: merged, #283 (crop, trim, arrow, resize by percent, clipboard canvas, enlarged export, locked and old hardware palettes) and #285 (frames, onion skin, GIF, sprite sheets). The Frames panel is hidden everywhere until opened from the Docks menu.
- 2.6 (docks at every size): merged, #288. `src/ui/dock/` is free again: #268, #286 and 2.7 can go ahead. For them: `aim` takes an edge size per side; a dock given only a header's height draws itself folded; a module says each panel's `least_body` and gets folding by height; the right side is `size::DOCK_SIDE` (344), set by the host. Other modules move onto the host in their own tasks.
- 8.2 (Code), 8.3 second half (Photo and Pixel removed), 5.3 and 5.4 (Paint tool bar, docks and layers): all in #296, reviewed. Outside their modules: `editor_entry` in `src/ui/theme/buttons.rs` draws no icon for an empty id; the removed modules' entries in `src/app/suite.rs`, `tab_table.rs`, `hearth.rs`, `home/guide.rs`; `host/embed.rs` in Forge (pictures open in Paint).
- Merges: nothing merging now. **#327 merged 18:21 UTC.** **#323 merged 16:15 UTC.** **#309 (look fixes) merged 11:41 UTC**, 003d3052. #307 (with #306) merged 08:44 UTC, **#308 merged 09:36 UTC**: 5.5 and 7.1 to 7.5 are in `release`. The look fixes in #309, after screenshots of Paint, Brushes, Ref, Rig, Story, Board and Notes: floating panels opaque, `menu::right_click` has its own popup id (`menu::open_on` asks for both), `glyph()` draws every icon id, `Content::tight_body` lets a dock shrink before one folds.
- `ui/dock/flyout.rs`: its press-and-hold menu has no user left, Paint only draws single buttons with it; yours to simplify if you touch it.
- **PR #307 is one batch and complete: 2.12, 5.1, 5.2, 5.8, 6.11 and 6.12** (Rig: tool column, short bar, panels on the dock host, preview as a panel). Merged. The picker is `ui::colour`: `button`, `choice`, `Swatches`, `values`, `wheel`; `theme::colour_wheel`, `color_rgb`, `color_rgba` and `kit::color_edit_button_*` are gone, so rebase call sites onto `crate::ui::colour::button(ui, &mut colour)`. It touches one line in many of your modules (colour buttons only).
- New shared pieces from 6.11 and 6.12: `ui::canvas2d::zoom_buttons` (zoom in a module bar, on Rig and Ref), `screenfx::filter::Previews` (a picture of each look). `modules::request_new_file` is gone, nothing used it.
- For you from 5.8 and 5.2: `Host::show_rows` and `reset_row` draw a module's Show menu (Code and Ref use them), `keymap::menu_label` gives a menu row with the user's keys, `theme::NOTE` is a sticky note's paper, and there is a `pin` icon.
- **Merged with #308:** 7.1, 7.2 (Story), 7.3, 7.4 (Board), 7.5 (Notes) and 5.5 (one brush editor in `gfx::brush::editor::panel`). All reviewed. Nothing more goes into it. New shared pieces: `ui::date::field`, `menu::find`, `menu::drop_down`, `nodekit::Habits`, `kit::PropRow::changed`.
- **PR #323 is merged: 5.7 (Fonts), 7.6 (Team), 7.7 and 7.8 (Git Tracker).** Tests, code and design review done. For you: `theme::inset_foot` (a form's foot without an edge), `ui::avatar` (a person's disc, Board and Team), `github_login::{who, account, sign_in_note}` (one sign-in for all of Kiln), and Settings has a page "This computer" (your name and GitHub account; 3.2 can move it). One edit in `src/app/shell/tab_strip.rs`: the user chip is only the badge now.
- **All our tasks in the plan are merged.** We need nothing more. PR #327 (the user's choice: Paint's floating zoom controls into its tool bar) is merged. Shared: `ui::dock::tool_bar_drawn` has a slot at its end, `canvas2d::zoom_row`, and a wrapped `theme::bar` puts its right end on the last line when it fits.
