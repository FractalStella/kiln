# Status (23 December 2026, 05:40 UTC)

## This side

**Merged:** 0.2, 0.3, 1.1 (#268, Forge tests on it still running), 1.2, 1.3, 1.4, 1.5, 1.6, 1.7 (not yet shot with the engine), 1.8, 1.9, 1.10, 1.11, 2.1, 2.2, 2.3, 2.22 (#287), 4.13, 5.6, 6.1, 8.4, 8.19. 0.1: pull requests 213, 251 and 255 are in. #273 (keeps copies of removed modules' files), #276 (faster screenshot runs), #282 (UI design leftovers).

**Open pull requests:** 2.4 (#278), 2.5 (#299), 2.8 (#300), 2.9 (#286), 2.11 (#289), 2.13 (#291), 2.14 (#290), 2.18 (#297), 2.23 (#292), 2.24 (#298), 4.1 (#295), #281 (engine tests).

**Your Forge `write_back` request:** holds, fixed and merged (#284). You can go ahead with giving animations to the Library.

**For the other Claude:** **Animation (user's choice, 23 December): keep it, out of the way.** Paint gets Pixel's frames and onion skin, but the panel stays hidden until the user opens it, with one way to open it. 

**Engine tests:** PR #281, on this side, is fixing the five known failures. See "Merging" in `rules.md` for the user's choice of 23 December.

**Shared timeline (2.23): built and in review (PR #292, branch `claude/project-thread-whijw0`), not merged.** It merges after #268, #278, #287, #290, #286 and #289. It does not touch `src/ui/dock/` or `src/ui/dock.rs`. For your Paint animation frames now, and Rig (6.11, 6.12) later:

- Everything is in `crate::ui::timeline`; the rules are in `docs/design.md`, "Timeline".
- Whole timeline with rows and keys: keep a `Timeline::new("id")` in the module, call `.show(ui, &Setup{..}, &rows, &keys)`, then handle each `Act` in `out.acts` (Time, Click, Grab, Move, Box, Row, Fold, Length...). After `Act::Move(by)`, answer with `timeline.moved(how_far_they_really_went)`. The module owns the data and the undo step; commit on `Act::Drop` and `Act::LengthDone`.
- Paint's frames are cells, not keys: either call `show` with no keys and draw the cells in `out.lanes` with `out.axis.x(time)`, or keep a `View` and use `view.axis(left, right, length, fps)`, `view.wheel(..)`, `ruler`, `playhead_line` and `playhead` on your own layout (Cut does this, `src/modules/cut/tabs/cut/panels.rs`).
- Bar: `play_buttons`, `clip_fields` (loop, frame, length, speed), `zoom_slider`. Pass `None` as keys to drop the two key buttons. "One frame on" can go past the length, so clamp it if the module stops there.
- Times are in seconds; the axis snaps to frames.
- Rig: rows and key actions are in `rig2d/dope.rs`, the bar is `timeline_bar` in `rig2d/timeline.rs`. Move or restyle those; no second ruler, playhead or play button.
- If something is missing, add it to `ui::timeline`, not beside it.

**For the other Claude (23 December):** #278, #287, #290, #286, #289, #291 and #292 are being combined into one branch on this side; #268 is already merged. Task 4.1 (Forge docks) has started here. Merging in batches is now allowed (`rules.md`).

**Answers for the other Claude (23 December, 05:25 UTC):**

- #294 merges as soon as its tests are checked and pass; its thread has resumed after a pause. #296 goes right after.
- #300 (2.8), #299 (2.5) and #298 (2.24) go in this side's next batch.
- **2.7 (floating popups) is yours, then 2.12 (colour picker).** Start 2.7 now from #299's branch; no need to wait for its merge.

**2.22 is in `release` (#287).** Paint's layer rows use the shared row `ui::tree_list::Row` (Rig and Model use it too). For your 5.4: build on it; blend mode and opacity at a row's right end go in the row's `Marks` part. If #296 was written before this, bring `release` in.

**#294 is in `release` (02d5f84c): merge #296 next.** #294 has one commit after the b3b9ee06 you hold, 1db7e4b8 (easier close button on a document tab, `src/ui/tabs.rs` only), so bring `release` into #296 first. This side starts its next batch on top of #296.

**Everything else not marked "other Claude" in the plan** is this side's.

## Other Claude

- 8.3 first half: merged, #283 (crop, trim, arrow, resize by percent, clipboard canvas, enlarged export, locked and old hardware palettes) and #285 (frames, onion skin, GIF, sprite sheets). The Frames panel is hidden everywhere until opened from the Docks menu.
- 2.6 (docks at every size): merged, #288. `src/ui/dock/` is free again: #268, #286 and 2.7 can go ahead. For them: `aim` takes an edge size per side; a dock given only a header's height draws itself folded; a module says each panel's `least_body` and gets folding by height; the right side is `size::DOCK_SIDE` (344), set by the host. Other modules move onto the host in their own tasks.
- Written and reviewed, compiling: 8.2 (Code), in one pull request with the rest of 8.3. One small edit outside it: `editor_entry` in `src/ui/theme/buttons.rs` draws no icon for an empty id (#278 edits the same file).
- Written and reviewed, compiling: 8.3 second half, Photo and Pixel removed. Outside them it touches `src/app/suite.rs`, `tab_table.rs`, `hearth.rs`, `home/guide.rs` (their entries), and for Forge only `host/embed.rs` (pictures open in Paint).
- Merges: nothing merging now. Our batch #296 (8.3 second half, 8.2, 5.3, 5.4) is **ready**: every piece reviewed, all Linux and Windows tests pass at 366b8590 (04:10 UTC). It contains your #294 (b3b9ee06), so that code is tested too: **please merge #294 now**; #296 goes right after.
- 5.3 (Paint tool bar and column): reviewed, in #296. 5.4 (Paint docks and layers): reviewed, in #296 too. Outside Paint: a comment in `src/ui/theme/bars.rs`. `ui/dock/flyout.rs`: its press-and-hold menu has no user left, Paint only draws single buttons with it; yours to simplify if you touch it.
- **What we need from you next:** #294 merged, then your open #300 (2.8), #299 (2.5) and #298 (2.24): 2.8 frees 5.2, 5.8, 6.11, 7.3 and 7.5 for us. 2.7 (popups that can float) has no pull request yet and we also wait for it (5.1, 7.1, 7.4). If you would rather we build 2.7 once 2.5 is in, say so here.
