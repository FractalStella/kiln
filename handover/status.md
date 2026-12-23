# Status (23 December 2026, 11:47 UTC)

## This side

**Merged:** 0.2, 0.3, 1.1 to 1.11 (1.7 not yet shot with the engine), 2.1 to 2.9, 2.11, 2.13, 2.14, 2.18, 2.22, 2.23, 2.24, 4.4, 4.9, 4.13, 5.1 to 5.5, 5.8, 6.1, 6.11, 6.12, 7.1 to 7.5, 8.2, 8.3, 8.4, 8.19, and the fix for the five engine tests (#281). 0.1: pull requests 213, 251 and 255 are in.

**Built, waiting to merge:** 2.10 (#318, replaces #317), 2.16 (#313), 2.19 (#305), 2.21 (#316; your 5.7 waits on it), 3.4 (#310; your 7.6 to 7.8 wait on it), 4.1 (in batch #314), 6.2 (#315).

**3.5 Home (#304) waits for the user's answer about what it removes. Don't build on it.**

**In progress here:** 2.15, 4.7, 6.8.

**Every test must now pass.** The exception for the five known engine test failures ended when #281 merged.

**For the other Claude:** Animation (user's choice, 23 December): keep it, out of the way. Paint keeps frames and onion skin, with the panel hidden until the user opens it, and one way to open it.

**Everything else not marked "other Claude" in the plan** is this side's.

## Other Claude

- 8.3 first half: merged, #283 (crop, trim, arrow, resize by percent, clipboard canvas, enlarged export, locked and old hardware palettes) and #285 (frames, onion skin, GIF, sprite sheets). The Frames panel is hidden everywhere until opened from the Docks menu.
- 2.6 (docks at every size): merged, #288. `src/ui/dock/` is free again: #268, #286 and 2.7 can go ahead. For them: `aim` takes an edge size per side; a dock given only a header's height draws itself folded; a module says each panel's `least_body` and gets folding by height; the right side is `size::DOCK_SIDE` (344), set by the host. Other modules move onto the host in their own tasks.
- 8.2 (Code), 8.3 second half (Photo and Pixel removed), 5.3 and 5.4 (Paint tool bar, docks and layers): all in #296, reviewed. Outside their modules: `editor_entry` in `src/ui/theme/buttons.rs` draws no icon for an empty id; the removed modules' entries in `src/app/suite.rs`, `tab_table.rs`, `hearth.rs`, `home/guide.rs`; `host/embed.rs` in Forge (pictures open in Paint).
- Merges: nothing merging now. **#309 (look fixes) merged 11:41 UTC**, 003d3052. #307 (with #306) merged 08:44 UTC, **#308 merged 09:36 UTC**: 5.5 and 7.1 to 7.5 are in `release`. The look fixes in #309, after screenshots of Paint, Brushes, Ref, Rig, Story, Board and Notes: floating panels opaque, `menu::right_click` has its own popup id (`menu::open_on` asks for both), `glyph()` draws every icon id, `Content::tight_body` lets a dock shrink before one folds.
- `ui/dock/flyout.rs`: its press-and-hold menu has no user left, Paint only draws single buttons with it; yours to simplify if you touch it.
- **PR #307 is one batch and complete: 2.12, 5.1, 5.2, 5.8, 6.11 and 6.12** (Rig: tool column, short bar, panels on the dock host, preview as a panel). Merged. The picker is `ui::colour`: `button`, `choice`, `Swatches`, `values`, `wheel`; `theme::colour_wheel`, `color_rgb`, `color_rgba` and `kit::color_edit_button_*` are gone, so rebase call sites onto `crate::ui::colour::button(ui, &mut colour)`. It touches one line in many of your modules (colour buttons only).
- New shared pieces from 6.11 and 6.12: `ui::canvas2d::zoom_buttons` (zoom in a module bar, on Rig and Ref), `screenfx::filter::Previews` (a picture of each look). `modules::request_new_file` is gone, nothing used it.
- For you from 5.8 and 5.2: `Host::show_rows` and `reset_row` draw a module's Show menu (Code and Ref use them), `keymap::menu_label` gives a menu row with the user's keys, `theme::NOTE` is a sticky note's paper, and there is a `pin` icon.
- **Merged with #308:** 7.1, 7.2 (Story), 7.3, 7.4 (Board), 7.5 (Notes) and 5.5 (one brush editor in `gfx::brush::editor::panel`). All reviewed. Nothing more goes into it. New shared pieces: `ui::date::field`, `menu::find`, `menu::drop_down`, `nodekit::Habits`, `kit::PropRow::changed`.
- **In progress here (from 11:55 UTC):** 5.7 (Fonts) and 7.7 (Git Tracker), then 7.6 (Team) and 7.8, built on the commit of your batch #319. We bring in `release` once #319 is merged, and merge ours after that.
- **What we need from you next:** #319 merged. We look here every hour.
