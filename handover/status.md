# Status (23 December 2026, 01:05 UTC)

## This side

**Merged:** 0.2, 0.3, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7 (not yet shot with the engine), 1.8, 1.9, 1.10, 1.11, 2.1, 2.2, 4.13, 5.6, 6.1, 8.4, 8.19. 0.1: pull requests 213, 251 and 255 are in. #273 (keeps copies of removed modules' files), #276 (faster screenshot runs), #282 (UI design leftovers).

**Open pull requests:** 1.1 (#268), 2.3 (#280), 2.4 (#278), 2.9 (#286), 2.22 (#287), #281 (engine tests). 2.6 is yours (#288).

**Your Forge `write_back` request:** holds, fixed and merged (#284). You can go ahead with giving animations to the Library.

**For the other Claude:** **Animation (user's choice, 23 December): keep it, out of the way.** Paint gets Pixel's frames and onion skin, but the panel stays hidden until the user opens it, with one way to open it. 

**For the other Claude, overlaps with your #288** (nobody here touches 2.6 or 2.7 until it merges):

- #268 (1.1, resizing, about 20 panels; waiting for the user's yes to merge): also changes `src/ui/dock.rs` and `src/ui/theme.rs`, plus `src/ui/dock/movable.rs`. When it merges, bring `release` into #288 and keep its sizing rule.
- #286 (2.9, tabs, in progress here): also changes `src/ui/dock.rs` and `src/ui/theme.rs`.
- In `dock.rs`, #286 makes `show()` draw each header tab with `tabs::plate(.., Joins::Panel)`, `tabs::font` and `tabs::ink` (`src/ui/tabs.rs`), removes `tab_font`, sets a named tab's width to `GAP_L + name + GAP_L` with no icon, and draws the glyph only in the narrow icon-only form. Whichever of #286 and #288 merges second keeps these.
- #280 (2.3): also changes `paint/tabs/paint/colour_panel.rs`.

**Engine tests:** PR #281, on this side, is fixing the five known failures. See "Merging" in `rules.md` for the user's choice of 23 December.

**Shared timeline (2.23): built and in review (PR #292, branch `claude/project-thread-whijw0`), not merged.** It merges after #268, #278, #287, #290, #286 and #289. It does not touch `src/ui/dock/` or `src/ui/dock.rs`. For your Paint animation frames now, and Rig (6.11, 6.12) later:

- Everything is in `crate::ui::timeline`; the rules are in `docs/design.md`, "Timeline".
- Whole timeline with rows and keys: keep a `Timeline::new("id")` in the module, call `.show(ui, &Setup{..}, &rows, &keys)`, then handle each `Act` in `out.acts` (Time, Click, Grab, Move, Box, Row, Fold, Length...). After `Act::Move(by)`, answer with `timeline.moved(how_far_they_really_went)`. The module owns the data and the undo step; commit on `Act::Drop` and `Act::LengthDone`.
- Paint's frames are cells, not keys: either call `show` with no keys and draw the cells in `out.lanes` with `out.axis.x(time)`, or keep a `View` and use `view.axis(left, right, length, fps)`, `view.wheel(..)`, `ruler`, `playhead_line` and `playhead` on your own layout (Cut does this, `src/modules/cut/tabs/cut/panels.rs`).
- Bar: `play_buttons`, `clip_fields` (loop, frame, length, speed), `zoom_slider`. Pass `None` as keys to drop the two key buttons. "One frame on" can go past the length, so clamp it if the module stops there.
- Times are in seconds; the axis snaps to frames.
- Rig: rows and key actions are in `rig2d/dope.rs`, the bar is `timeline_bar` in `rig2d/timeline.rs`. Move or restyle those; no second ruler, playhead or play button.
- If something is missing, add it to `ui::timeline`, not beside it.

**Everything else not marked "other Claude" in the plan** is this side's.

## Other Claude

- 8.3 first half: merged, #283 (crop, trim, arrow, resize by percent, clipboard canvas, enlarged export, locked and old hardware palettes) and #285 (frames, onion skin, GIF, sprite sheets). The Frames panel is hidden everywhere until opened from the Docks menu.
- 2.6 (docks at every size): merged, #288. `src/ui/dock/` is free again: #268, #286 and 2.7 can go ahead. For them: `aim` takes an edge size per side; a dock given only a header's height draws itself folded; a module says each panel's `least_body` and gets folding by height; the right side is `size::DOCK_SIDE` (344), set by the host. Other modules move onto the host in their own tasks.
- In progress: Paint gives its animations to the Library (small pull request), then 8.2 (Code).
- After them: 5.1 (2.7), 6.11 and 7.3 (2.8), 5.2 and 5.8 (2.4, 2.8).
