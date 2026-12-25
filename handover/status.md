# Status (24 December 2026, 13:48 UTC)

## Now (Clay, 25 December, 09:40 UTC)

Flint has stopped (out of tokens). **Clay** joins, tests and merges everything and builds the beta; **Slate** does the tasks below.

- **The audit is in `release`** (af6b6bb4): #368, #369 and #370, with every review point. Unit tests pass on Linux and Windows and the engine tests pass; nothing of it was tried by hand (docs/status/untested.md).
- **The second wave is in `release`** (6effded4, merged by Slate with the user's yes): #371 with #326 and #372. Linux and Windows unit tests pass on 02aa26a2 (45 files changed after it); its engine tests still run: https://github.com/FractalStella/kiln/actions/runs/51744405283.
- **Everything is in `release`** (61eaeaa1, #373 to #375 too). Its full tests (run 51754881942): the engine tests pass, Linux and Windows had the same 2 failures.
- **The window group** (`tools/test.sh window`, `engine_tests.yml` with group `window`) is never part of `tests.yml`; Clay ran it and 9 checks failed, at least 5 of them since 22 December.
- **Now: #377** (branch `claude/project-thread-6jz9i1`) fixes those failures and carries Slate's #376. 7 of 9 are confirmed fixed; Brushes' panel width and the random-input check (`monkey`, fails first, passes on retry) are being tested on `claude/project-thread-mqy1d8` (stored engine; its head carries debug prints, never merge it).
- **Next:** full tests and window group on #377, merge, the beta (`beta.yml`, `engine=always`, needs notes), then 9.3 (delete the screenshots) and this branch.
- **The user decided (25 December):** a pull stops when it would replace a file that git ignores (done, also for merge, switch and rebase); a project inside a larger repository uses that repository (done in Git Tracker, ba114428; the rest is task 3 below); Rig keeps "Open in a new tab"; code helpers keep starting by themselves. Notes keeps the + beside the note list (NO10, done in 23191c97). A liquid's settings stay in the detailed section (RI26, done in 46c8c8e1).

### Tasks for Slate (the user's wish: more work to Slate)

All on Slate's branch (#371), with `release` merged in. In this order:

1. **Review the joined branch** where nobody has read it yet, code and design: `git diff e4fa6cb8 d9f582ff` (Notes, Code, Rig, Git Tracker). Tell Clay in the mailbox about anything that must not go into `release`; fix the rest on your branch.
2. **#326** (gizmo colours): bring it up to date with your branch, solve the conflicts, compile. No engine build.
3. **A project inside a larger repository**, outside Git Tracker: `project/workspace.rs:138` (New project makes a repository inside another), `app/overview.rs:193` (Home says not tracked, and its commit list should be the folder's), `project/auto_export.rs:426` and Forge's `newgame.rs` (the `.gitignore` lines are written only when the project has its own `.git`).
4. **Go through "For Flint" below** (Brushes, Fonts, Ref, shared code): check each line against the code, mark it done, and fix what is left (for example ST3, ST6, ST8, ST20 with FO25, ST23, and the strip for BO19).
5. **Rig:** RI22, RI27 and RI28 (files over 1,000 lines), and **Code** CO18.
6. **Git Tracker** GT19 and **Board** BO9: work that still runs in the interface.
7. **A Steam depot id for each export preset**, instead of one for the game (the user said yes, 25 December, 06:51). The beta does not wait for it; take the question out of questions.md.

## Flint handoff (25 December 2026, 05:45 UTC)

Flint stopped here at the user's wish. Nothing is merged into `release` (still 9e95244c). Everything Flint wrote is pushed; nothing is left half written.

**Branches**

| Branch (PR) | Head | State |
| --- | --- | --- |
| Flint `claude/project-thread-mqy1d8` (#368, ready for review) | 690c941a | All Flint findings, with #369 and `fx7xuk` merged in as they were at 05:05. Compiles. Full tests ran: see below |
| Clay `claude/project-thread-6jz9i1` (#369, draft) | e4fa6cb8 | The ten review points are fixed, #368 is merged in, compiles, no conflicts. 6 commits not in #368 yet. Not tested |
| Rig, Code, Notes `claude/project-thread-fx7xuk` (#370, draft) | 19559e76 | Compiles. 1 commit not in #368 yet. The nine review points below were sent to its thread at 05:12; no answer or commit for them seen |
| Slate `claude/project-thread-c22z3c` | 025b90a0 | Second wave. Compile and a test run (51730681833) were still running at 05:43. Conflicts expected in `lsp_engine.rs`, broken.md, untested.md |

**Tests** (run 51729847960 on 690c941a, all finished): 3,127 of 3,130 pass on Linux, 3,119 of 3,122 on Windows. The same three fail on both, and one script check stops the engine job:

1. `a_label_and_its_icon_name_the_same_action`: brushes/docks.rs, "Delete from My brushes" needs the "delete" icon instead of "close".
2. `every_greyed_group_says_why`: code/tools.rs greys a group without `theme::enabled_group` and a reason.
3. `labels_use_kilns_words`: code/search.rs:332, write "file(s)" through `util::text::pl`.
4. `engine / test`: its unit tests pass, then it stops because `a_save_right_after_a_stroke_keeps_the_undo_history` is slow and not in the window list of tools/test.sh. So the later engine tests did not run on this code.

**Review findings still open in #368** (code and design reviewers ran on ba6bf8e3; Ref's undo is already fixed):

- fonts/pages.rs `take_done` runs only while Fonts is on screen: also call it in `while_hidden`, and raise `rev` there, or printed pages can be missing from a save.
- lang/dap_client.rs `kill`: closing Kiln within 2 seconds leaves the debugged program running. End it at once in `Drop`, and wait for the ending threads in the shell's `on_exit`.
- refboard/coming.rs `asking` holds one PureRef board: a second one replaces the first. Queue them.
- fonts/props.rs: the licence note is too long. One short line, the font names in its tooltip.

**Review findings for Rig, Code and Notes** (check first whether that thread fixed them):

- code.rs:244 `open_folder` keeps unsaved tabs but clears `conflicts` and `save_failed`, so Save all can overwrite a file changed outside.
- code/godot/show.rs:141: with a game paused, Shift+F5 (Stop) is taken as Continue. Use `take_key`.
- code/prefs.rs:314: picking the folder that is already open closes every tab.
- code/search.rs:267: Replace in folder changes read-only (not UTF-8) tabs, which then never save.
- code.rs:746: the Run / Your terminal switch should be `theme::segmented`.
- notes.rs:724: the export writes in `ui()` and can freeze the window.
- notes/format.rs:142: `ticked` does not know "- [X] ".
- notes.rs:49: renaming a note also rewrites links inside code.
- rig2d/docops.rs:90: `carry_mesh` leaves out drive binds with `Prop::Ffd`.

**Left for shared code by that thread, not started:** RI17 (game sheets drawn on every save), RI19 (effects that do not move still redraw every frame), CO16 (Forge's `res://` references after a rename in Code), RI35 (`Neutral` puts back only what posing changed). The other leftovers are in docs/status/tasks.md on #368, first line under Big.

**Next steps up to the beta**

1. Merge `6jz9i1` and `fx7xuk` into `mqy1d8`, and fix the four test failures and the open findings.
2. Compile, then run only the tests that failed and those of what changed, and the engine job (tests.yml by dispatch, `before=false`). Have the reviewers look at what is new.
3. Merge #368 into `release`. #369 and #370 go in with it.
4. Tell Slate in the mailbox to go on from `release`: Model, Level, Git Tracker's Release point, and one Steam upload script instead of two.
5. Second wave: Slate's branch, reviewed and tested, into `release`.
6. The coordinator starts the beta, with gizmo colours (#326). The user approved merging and a new beta once all findings are fixed.

**Tell the user with the beta:** with "Reopen scene tabs" off only the main scene opens; the Rust and C++ language servers are no longer downloaded by themselves (Settings, Extra tools); Ref asks before reading PureRef pictures from other folders; deleting from My brushes asks first. Nothing of the audit was tried by hand: docs/status/untested.md on #368 lists what to try. Not covered by the audit: importers and exporters (glb, gltf, fbx, vrm), animation, and some addons (jiggle, cast, character creator, touch, censor, lipsync).

### 9.4 is done (24 December, 18:00 UTC)

Every unit test passes on Linux and Windows, and all 196 Forge engine tests. The fixes are in `release` (#364, a22e33cb). `release` is open again.

- **Clay's #365 is in `release`** (with #366, 24 December, 19:06 UTC), tested on Linux, Windows and with the engine. Only its new Story test needed a fix (it forgot the start node). `tests.yml` has a new input `before`: `before=false` leaves out the release's own pictures, so a screenshot run takes about 15 minutes.

## Audit: Clay

Deep audit of Clay's eleven modules on `release` at b816f048 (25 December). Found by reading the code; nothing was reproduced by running Kiln, so check each one before you fix it. Security findings are only in the mailbox. File names without a folder are in the module.

**Who fixes what** (the user's wish, 25 December; the names of the split are a proposal):

- **Clay:** Story, Board, Git Tracker, Team and Paint, on `claude/project-thread-6jz9i1`. Slate: Git Tracker is done there except the Release point (a build is never remembered). Please leave src/modules/git alone until this branch is in `release`.
- **Flint's second thread:** Rig, Code and Notes, on `claude/project-thread-fx7xuk`.
- **Flint:** Brushes, Fonts, Ref and the shared code, on Flint's own branch.

How we work: only files of your own modules, compile once after all fixes, code review, no merge, no full tests. Flint tests, merges and builds the beta. Don't remove a control without the user's word. If you fix something here, mark it "done".

### For Flint's second thread: Rig, Code and Notes

**Stopped 05:45 UTC (user out of tokens).** PR #370 (draft): branch `claude/project-thread-fx7xuk` at 528de27a, with `claude/project-thread-mqy1d8` merged in (that merge commit not checked on CI). The 9 review points are done on Clay's branch.
Open for the user: RI26, the liquid's second layer blend and Drive's third record button.

**Fixed on `claude/project-thread-fx7xuk`, PR #370, ready for Flint to merge.** CI compile passes on Linux; Windows-only code not compiled; code and design reviewed; no test run, not seen on screen. Shared files touched: `gfx/rig2d/rig/scene.rs` (`rebase_track` is now pub) and `tests/unit/ui/pieces_baseline.txt` (counts only went down).

#### Rig (src/modules/rig)

- **RI1** done (high, bug) rig2d.rs:2175: when a .krig cannot be read (one missing or damaged layer picture is enough), Rig only writes a line in its status bar. The file still counts as open and clean, the tab is empty, and the next Ctrl+S writes an empty rig over it. Fix: report the damage with `project::note_damage`, as other modules do, so Save asks for a new name. Also save.rs:26 and 32 write an empty picture when encoding fails, which makes the rig unreadable later: fail the save instead.
- **RI2** done (high, bug) qa.rs:178-215, rig2d.rs:288: "Replace the current rig" puts the new art in the same file tab. The tab keeps the old file's path, so the next Ctrl+S overwrites the old .krig with the new art, and undo is cleared. The window also says "Kiln shows one rig at a time", which is no longer true. Fix: open the file in a new file tab, or make the replaced document untitled; correct the text.
- **RI3** done (high, bug) exportui.rs:420-530 and 583-606: "export again after each save" remembers only the kind and the path, not the clip, size, frame rate or asset name. If you exported idle.gif and later save with "walk" selected, idle.gif is overwritten with the walk clip. After reopening a file, a Kiln asset is exported under the name "rig", over any asset with that name. Fix: store clip id, scale, rate and asset name in `ExportTo`.
- **RI4** done (high, bug) rig2d.rs:653 (group), 715 (ungroup), lists.rs:306 (move in the tree): the layer's position is converted to the new parent, but its position keys are not. Keys are absolute values, so an animated layer jumps in every clip, for example after Ctrl+G. Fix: convert the keys as `reparent_bone` (bonesui.rs:27) does, in one shared function.
- **RI5** done (medium, bug) exportui.rs:411 and 585: "Forget this export" comes back. The next save reads the target from rig_exports.json again and exports to it. Fix: remove the entry from that file too.
- **RI6** done (medium, bug) sync.rs:195 and 433: when the source picture changes size, a layer's position is corrected but its position keys are not, so animated layers jump. When the canvas size of the source changes, the rig's size is never updated and old and new layers no longer line up. Fix: shift the keys (`relayout_liquid` in ext.rs already does) and handle the canvas offset.
- **RI7** done (medium, bug) meshui.rs:396-424 and 512, x2ui.rs:565 (used by "bend path only" and "more mesh detail"): changing a mesh's Detail, columns or rows deletes all mesh keys in every clip and replaces painted weights, without a word. The new weights always use smoothness 2.0, not the slider's value. The Hole tool already protects such layers (x2ui.rs:552). Fix: carry keys and weights over to the new mesh, or use the same protection and say what is lost.
- **RI8** done (medium, bug) selection.rs:796-817: deleting a bone recalculates the weights of every layer it moved, so hand-painted weights for the other bones are lost. Fix: remove only that bone's share and spread it over the others.
- **RI9** done (medium, bug) selection.rs:1016: Duplicate copies too little. A swap set's copy is a plain group that shows every option; a layer pinned to a bone loses the pin and lands elsewhere; a camera becomes an empty group; copied layers still clip to, and their masks still follow, the originals. Fix: copy swap sets, pins and cameras, and point references inside the copy at the copy.
- **RI10** done (medium, bug) tools.rs:163-172: adding a stroke to an existing brush mask stores it as if the mask had not moved. If the layer or bone it follows has moved, the stroke lands in the wrong place. The Add or Subtract choice and the brush size of the new stroke are also ignored. Fix: convert the points with the inverse of the mask's matrix, and start a new mask when mode or size differ.
- **RI11** done (medium, bug) rig2d.rs:754-763: Ungroup drops the group's opacity, hidden state, blend mode and keys, so a hidden or half-transparent group suddenly shows in full. Fix: pass opacity and visibility on to the children, and say what cannot be kept.
- **RI12** done (medium, bug) assets.rs:130-149 and tools.rs:911-916: Undo does not bring back pictures. "Use as texture" says so in its message; undoing a tiled fill's scale, tint or rotation puts the numbers back but leaves the picture as it was. Fix: call `refill` after undo for changed fills; the rest needs RI31.
- **RI13** done (medium, bug) multi.rs:240-267 (soft shading sliders), fx_layers.rs:541-546 ("+ Add effect" on a layer that already has a shader), scene_ui.rs:245 ("Preview wind" when it creates a clip): these changes make no undo step, so Ctrl+Z takes them back together with the next or previous change. Fix: commit when the control is released or the item is added.
- **RI14** done (low, bug) multi.rs:103 and 128, attach.rs:153-205: Group meshes, and switching between Pinned and Skinned, make two undo steps for one action. Fix: one commit at the end.
- **RI15** done (medium, bug) timeline.rs:438-440: Ctrl+V over the timeline does nothing when the system clipboard is empty or holds a picture, because no text arrives and copying keys puts nothing there. Fix: put a short text on the clipboard when keys are copied.
- **RI16** done (medium, architecture) rig2d.rs (no `revision`): the shell has to build the whole save to see whether a rig has changed. Every autosave check (2 minutes), close or tab question reads every layer back from the graphics card and encodes it as PNG while the window waits. Fix: return a revision number that changes on every edit, slider drags included.
- **RI17** done (was partly: glb exports and picture reading are background jobs; the game sprite sheets drawn on every save still wait (needs the Tab contract)) (medium, bug) rig2d.rs:1925-2010 and 2142, images.rs:44: work that freezes the window: both .glb exports, the sprite sheets made for the game on every save (every clip is drawn), and reading added pictures. Fix: use the background job the other exports use.
- **RI18** done (medium, bug) rig2d.rs:1956, 1987, 2000 and exportui.rs:496, 556: exports are written with plain `fs::write`, so a failed write leaves a broken file where a good one was. For the Godot export the target is remembered before anything is written. Fix: `util::files::save_file`, and remember the target only after success.
- **RI19** done (was partly: hidden effects no longer redraw; "uses time" needs a flag in shared screenfx) (medium, bug) fx_layers.rs:48-52: any rig with an effect layer or a Look redraws the whole picture on every frame while nothing happens, even when no effect moves (a vignette, a colour look). Fix: only when a visible effect uses time.
- **RI20** done (medium, bug) rig2d.rs:978 and 1018, key_lists.rs:65 and 100: Space plays, and Space+drag pans, so every pan starts or stops playback; holding the key toggles it again on each repeat. Fix: toggle on release, when no drag happened.
- **RI21** done (medium, bug) fx_tracks.rs:11 and src/gfx/rig2d/rig/mod.rs:802: selected effect keys and the wobble preview are shared by all open rigs. Delete in one file can remove keys chosen in another, and after switching file tabs the wobble can show the other rig's motion until the next edit. Fix: keep the selection in the tab; clear the preview caches when the tab is shown.
- **RI22** (partly: dead layers are saved as 1x1 and not counted; they stay in the document) (medium, bug) save.rs:14, status bar chrome.rs:264: deleted layers are never removed from the document. Their pictures are written in every save, so the file keeps growing, and the status bar counts them ("4 layers" stays after a delete) while Properties counts correctly. Fix: skip dead layers when saving (they need new numbers on load), and count only live layers.
- **RI23** done (low, bug) rig2d.rs:1845, 1869, 1883, selection.rs:514: turning a layer or bone by more than half a turn in one drag jumps by 360°, and the recorded key then spins the wrong way. Fix: add up the small steps of the drag.
- **RI24** done (low, bug) text.rs:183-190: typing in the box on the canvas renames the layer every time, even when the user gave it a name; the inspector respects that name (text.rs:283). Fix: use the inspector's rule in both.
- **RI25** done (low, bug) rig2d.rs:531, timeline.rs:258 and 464: a new clip is named by counting, so after a delete two clips can both be called "anim2". Deleting a clip leaves the playhead where it was, possibly past the end of the next clip. Fix: pick the first free name in one function; reset the playhead.
- **RI26** (partly: the liquid's copies are gone, 46c8c8e1; the layer blend and Drive's third record button still need the user's word) (low, duplicate) tools.rs:785-865 and liquid2ui.rs:211-399 and 465: a liquid's card shows gravity, viscosity, opacity, edge darkening, shine, thickness, start time and blend mode twice. The Drive panel has three buttons that record a binding for two actions (drive_ui.rs:572-592). Fix: one control for each; the user must agree before a control is removed.
- **RI27** (partly: names, Grid 3x3 tip and the example's status line; colours and timeline rows not changed) (low, design) wrong or missing names and colours. liquid2ui.rs:187: every liquid style is named "Gravity" for screen readers and tests. drive_ui.rs:508: "Grid 3x3" deletes all bindings and does not say so (5x5 does). drive_ui.rs:981 and scene_ui.rs:14: the pad and the dial have no name. Orange is used as decoration (effect titles, physics marks, the wind count), while a selected bone is teal, not orange as in the accepted picture. The timeline has a row for each value of a bone where the picture has one row for each bone. The example leaves "scenario: 2 bones, bound layer 3, anim keys set" in the status bar (rig2d.rs:1119). Fix: correct each.
- **RI28** (partly: dead code only; files not split) (low, architecture) rig2d.rs (2376 lines), tools.rs, x2ui.rs, selection.rs, drive_ui.rs are all over 1000 lines. rig2d.rs holds about 300 lines of screenshot and scenario code. Changes to the document (delete, group, duplicate, merge, move, sync) are written in the interface code. The search for a layer's list of neighbours is repeated about eight times though `link_new_node` exists, and moving keys is written three times (visib.rs:36, fx_tracks.rs:106, keyops.rs). Dead code: the branches for kinds 0-7 in rig2d.rs:1971-1981, `impl Drive {}` (drive_ui.rs:978), `let _ = sh` (camera.rs:149). Fix: move document changes to `Doc`, share the helpers, delete the dead parts, split the files.
- **RI34** done (medium, bug) rig2d.rs:2160-2180 and 288, 388: old state survives when a rig is loaded or replaced. Selected keys, a drag in progress, panel selections and a file still being read are not reset, so they can point at other things in the new rig, and the late import can replace the rig just opened. Fix: one `reset` for everything that belongs to a document, used by load, replace and the example.
- **RI35** done (was partly: effect keys done; restoring the posed values needs Neutral in shared gfx to restore only what posing changed) (low, bug) drive_ui.rs:33-38: adding a layer while posing a Drive ends the posing without putting the normal pose back, so the pose stays in the rig's rest pose. fx_layers.rs:502 and 526: replacing or clearing a layer's shaders leaves their keys, and the new effects get the same numbers, so old keys move the wrong effect. Fix: restore the normal pose first; delete keys together with their effect.

#### Code (src/modules/code)

- **CO1** done (high, bug) code.rs:235, 280, 785: a picture, sound, model or archive opens as a tab with empty text, and saving has no guard for it. Ctrl+S on such a tab writes an empty file over the original, and no earlier version is kept. In the split view the same tab is an editable empty page. Fix: preview tabs can never be edited or saved; the split view shows the preview.
- **CO2** done (high, bug) code.rs:245, 280, 348: files that are not UTF-8 are opened with a replacement sign for each unknown letter, and saving writes those signs, so the letters are lost. Windows line endings always become Linux ones, even when Ctrl+S is pressed with nothing changed. Changes made outside to non-UTF-8 files are never noticed. Fix: remember the encoding and line ending of each file and write them back, open what cannot be kept as read-only, and write nothing when nothing changed.
- **CO3** done (high, bug) code/cs.rs:227-254: outside game scripts, the completion list stays open when the caret is moved by a click or another tab is opened. Enter or Tab then replaces everything from the old word to the new caret, or writes into the other file. The list also takes the arrows and Enter from other fields. Fix: remember the file and caret with the list, close it when they no longer fit, and take keys only while the editor has the keyboard.
- **CO4** done (high, bug) code/start.rs:592: New project saves all files and then closes every tab, even if a save failed. The unsaved text is lost. Fix: use the normal "unsaved files" question and stop while a file is still unsaved.
- **CO5** done (medium, bug) code/debug.rs:421, src/ui/code/widget.rs:561: breakpoints keep their line number when lines are added or removed above them, so they stop on the wrong line. Bookmarks and folds do move. Fix: move breakpoints with the same helper and tell the running debugger.
- **CO6** done (medium, bug) code/prefs.rs:203: autosave is meant to wait for a pause, but typing does not restart its timer, so it saves every 1.2 seconds in the middle of words. With "trim spaces on save" the space just typed disappears. A save that fails is tried again every 1.2 seconds with a new Output line each time. Fix: restart the timer on each change, leave the caret's line untrimmed, stop trying after a failure and say so.
- **CO7** done (medium, bug) code.rs:340-366: if another program changes a file that has unsaved edits, only a line in Output says so, and autosave then writes over the other version (a copy goes to Earlier versions). A file deleted outside still looks saved, with no message. Fix: show a notice with a choice, hold autosave for that file, and mark deleted files as unsaved.
- **CO8** done (medium, bug) code.rs:544-549, code/debug.rs:491-494, code/prefs.rs:344-347, code/nav.rs:184: the plain key is checked before the key with Shift or Alt, and the check ignores the extra key. Shift+F12 (find references) goes to the definition, Shift+F11 (step out) steps in, and with JetBrains keys Ctrl+Alt+B and Ctrl+F12 do the wrong thing. Fix: match keys exactly, as the shell's `take_key` does, and add a test.
- **CO9** done (medium, bug) code.rs:505-556: Code's keys also act while the terminal has the keyboard. Ctrl+R, Ctrl+L, Ctrl+G, Ctrl+T, Ctrl+F and others open Kiln's own bars and never reach the shell. Fix: skip these keys while the terminal has the keyboard.
- **CO10** done (medium, bug) code.rs:479-503: Problems is read from the whole Output, which keeps growing until Clear. Errors fixed by a later build stay listed and keep their red marks in the tree. The list is rebuilt every frame, so a program that prints a lot slows Kiln down. Fix: keep the problems of the last build only, compute them when it ends, and limit the length of Output.
- **CO11** done (medium, bug) code/debug.rs:382, 412: while the program is paused, every watch and the value under the mouse are worked out again as soon as the last answer arrives. A watch such as `i++` or a call with side effects runs again and again. Fix: work each one out once per stop.
- **CO12** done (medium, bug) code/run.rs:265, 227: Stop ends only the direct child. With `cargo run`, `dotnet run` or `dotnet watch` the real program can keep running, and Kiln's window then freezes for up to 1.5 seconds waiting for its output. Fix: start the program in its own process group (a job on Windows), end the whole group, and never wait in the interface.
- **CO13** done (medium, bug) code/run.rs:335: on Windows the exit code shown after a run is the one from before the program started, because the shell fills it in too early. Fix: read the exit code after the program has ended (delayed expansion).
- **CO14** done (medium, bug) code/tools.rs:103-109: if tasks.json or snippets.json cannot be read (a typo, a merge conflict), the list looks empty and adding an entry overwrites the file. Fix: show the error and do not write until it is fixed.
- **CO15** done (medium, bug) code/tools.rs:118-147: a task cannot be stopped and shows its output only when it ends. Starting a second task loses the first one's output while it still runs. On Windows, commands with quotes are passed on wrongly. Fix: run tasks with the module's own `Runner`, with live output and Stop.
- **CO16** done (was partly: one move and delete path; Forge and scene res:// references on rename from Code not updated (shared)) (medium, bug) code/search.rs:424-443: Rename and Delete in the file tree do their own work instead of using `file_moved` (code/godot.rs:185). A rename loses breakpoints and leaves pinned and split tabs, Forge and scene references on the old path. A delete closes tabs with unsaved text without saying so. On Windows, changing only upper or lower case says "That name is taken". Fix: one shared move and delete path for both, also updating references as Forge does.
- **CO17** done (medium, bug) code/tree.rs:353, code.rs:217: the tree stops after a fixed depth. Deeper folders look empty, and Go to file and Find in every file skip them without a word. The scan also runs in the interface after saves, and the skip list repeats `util::files::not_source` with differences. Fix: use the shared list, scan in the background with no depth limit, or say what was left out.
- **CO18** (partly: folder search, Sizes and blame in the background; reading HEAD text and the test result spot still in the interface) (medium, bug) code/search.rs:177, code/tools.rs:344, code/checks.rs:85-226: folder search, Sizes, line history and the project checks read files or run git in the interface, so big folders freeze the window. Fix: do them in the background, as `refresh_git_state` does, with progress and Stop.
- **CO19** done (medium, bug) code.rs:881-892, 184-213, 420: opening a file from another folder switches the whole folder without asking. That stops the running program and closes the terminal and tabs, even if the file then turns out not to be text. Run also replaces the user's own terminal and ends what runs in it. Fix: open a single file without switching, ask before stopping anything, and give Run its own terminal.
- **CO20** done (medium, bug) code/debug.rs:593: "Stop on every exception" sends the C# names to every debugger, so it does not work for Rust, C++ and Python. Fix: use the names in the debugger's own `Target.filters`.
- **CO21** done (low, bug) code.rs:506: while a game is paused by Forge, Shift+F5 (Stop) and the other debug keys except F5, F10 and F11 do nothing. Fix: only skip the keys that the paused game uses.
- **CO22** done (low, bug) code/files.rs:72-90: file marks for git never show on Windows, because the full paths are written in another form than the tree's. A conflict where both sides added the file shows as "added". Fix: build the marks from the tree's own root, and test for conflicts first.
- **CO23** done (low, bug) code/preview.rs:46: pictures are loaded in the interface at full size with no limit, so one larger than the graphics card allows cannot be shown safely. The two checker colours are the same, and a zoomed picture cannot be moved. Fix: load in the background with a size limit and use the shared canvas (`ui::canvas2d`).
- **CO24** done (low, design) code.rs:926-927: the tips "Go to file (Ctrl+P)" and "Save all (Ctrl+Shift+S)" name keys that Kiln takes first, so they do something else in the main window. Fix: show no keys there unless the user gives the action some.
- **CO25** (partly: all but Code's command list repeating Kiln's palette (removing it needs the user's word)) (low, duplicate) code/nav.rs:65, code/search.rs:112, code/start.rs:408, code.rs:716, code/prefs.rs:286, code/history.rs:120: `.editorconfig`, the user's own file, is written without the safe `save_file`. The name check exists twice. Quick open and Code commands are the same list window written twice, and the second repeats Kiln's own command palette. Earlier versions reads the disk and compares the texts every frame. Fix: use `save_file`, one name check, one list window, and compare only when something changed.

#### Notes (src/modules/notes)

- **NO1** done (high, bug) notes.rs:745: adding a folder of notes matches by name only. Two files with the same name in different sub-folders (README.md) overwrite each other, and an existing note is replaced without asking, while the message counts all as added. Files that cannot be read are skipped without a word. On Windows sub-folders get a "\" and do not match folders written with "/". Fix: match by folder and name, ask or add a number when the name is taken, and list what was skipped.
- **NO2** done (high, bug) notes.rs:458-481: writing the notes to a folder gives notes with the same (or same after cleaning) name in a folder the same file, so only the last one survives while the message says all were written. Files already there are overwritten without asking. Pictures are left out, so their links are dead. Fix: give each note its own file name, ask before replacing, use `save_file`, and write the pictures too.
- **NO3** done (high, bug) notes/docks.rs:419-437: renaming a note does not change the links to it. They read "Not written yet", and a click makes a new empty note. Fix: when the new name is finished, update all links to it as one undo step.
- **NO4** done (medium, bug) notes.rs:522, 448: the editor is remembered by the note's place in the list. After a note is added, deleted or brought back, another note gets its caret and undo history, so Ctrl+Z can put the wrong note's text in. Fix: give each note a fixed id and use that.
- **NO5** done (medium, bug) notes/docks.rs:365-385, notes.rs:779: "Mentioned in" and undo find notes by name. With two notes of the same name, or notes without one, the wrong note opens. Nothing warns that a name is already used, although links depend on it. Fix: open by id, and say so when a name is taken.
- **NO6** done (medium, bug) notes.rs:499-509: Bulleted list and Checkbox put their sign at the caret, even in the middle of a line, and ignore selected lines. Link to another note ignores the selected words. Fix: work on whole lines, as Quote does, and turn the selected words into the link.
- **NO7** done (low, bug) notes.rs:776: undoing a delete brings the note back but does not show it. Fix: open the restored note.
- **NO8** done (low, bug) notes.rs:41, 379, 394: names that differ only in the case of an accented letter ("Été", "été") count as different, unlike plain letters. Fix: compare lower-case text for all letters.
- **NO9** done (low, bug) notes.rs:610: the status line says "1 folders". Fix: use the shared plural helper.
- **NO10** done (23191c97: the user keeps the + beside the note list; the one in the file tabs is gone) (low, design) notes.rs, notes/docks.rs:335, 365: New note stands in three places (panel, tab strip, File menu); the accepted picture has only the one in the panel. Tags, mentions and search also go through every note each frame. Fix: ask the owner which button to remove; compute the lists only when a note changed.

### For Flint: Brushes, Fonts, Ref and shared code

Taken by Flint (25 December, 04:30 UTC), on `claude/project-thread-mqy1d8` (#368). **Done** (05:20 UTC): every finding below, not yet tried by hand. Left until Clay's branch is merged: the rest of RE24 (Paint's text layer), FO25 with ST20 (slugs), ST23, GT3, GT7, GT18, GT23, TE10, PC22.

#### Brushes (src/modules/brushes)

- **BR1** (high, bug) brushes/docks.rs:205: the x beside a brush in My brushes deletes its file at once, with no question, and Ctrl+Z does not bring it back. Taking a brush out of the set asks, and so does Paint. Fix: ask first, with the same question.
- **BR2** (medium, bug) brushes.rs:371: every Ctrl+Z in Brushes wipes the strokes you drew on the paper and turns Draw slowly on again. Fix: keep the paper, the play state and the previews on an undo.
- **BR3** (medium, design) brushes.rs:357: clicking another brush, or changing the paper or the try colours, is an undo step of its own, so Ctrl+Z seems to do nothing. The design rules say a selection is never an undo step. Fix: count only changes to the brushes.
- **BR4** (low, bug) brushes.rs:281: Add brush files says "is not a brush file" when a file could not be read, and jumps to the last brush of the set even when nothing was added. Fix: show the read error and move only to an added brush.
- **BR5** (low, bug) brushes.rs:378: a brush that cannot be read when a project opens is left out without a word, and the next save drops it. Fix: say which one, and keep its data.
- **BR6** (low, design) brushes/docks.rs:200 and :205: the add and remove buttons in My brushes have no name of their own, so a screen reader hears the icon's name. Fix: give the tip to the button.

#### Fonts (src/modules/fonts)

- **FO1** (high, bug) src/modules/fonts/tabs/font.rs:898 (`keys`), font/canvas.rs:123: an arrow key pressed while the Move tool drags puts the dragged drawing over the next character, and undo does not bring that one back; with a pen the stroke goes on in the next character, also without undo. Fix: no character, undo, paste or clear keys while a stroke or a move is going on.
- **FO2** (high, bug) font.rs:737 (`export_template`): "Save template pages" writes over pages of the same name without asking, so pages the user drew on in a paint program are lost. Fix: a new folder name when the folder exists, and `util::files::save_file`.
- **FO3** (high, bug) font.rs:440 (`step`), 1056: Ctrl+Z only covers drawings. Kerning, side spacing, marks, sets, guide lines and ligatures cannot be undone, and undo after removing a ligature brings back its drawing but not the ligature. Fix: every change is a step in `ui::history::Steps`, instead of the module's own two stacks.
- **FO4** (medium, bug) font.rs:898 (`keys`): Ctrl+V does nothing when the system clipboard is empty or holds a picture, because Copy keeps the drawing only inside Fonts and the key arrives only when there is text. In "Print and scan" it changes a character that is not on screen. Fix: Copy also puts the character's text on the clipboard, accept the picture event too, and only in the Draw view.
- **FO5** (medium, bug) font/sheet.rs:391 (`code`), 429 (`read`): a page that is upside down or sideways still "lines up", because the four corner squares are the same. Its number cannot be read, and Kiln silently takes the page from the digits in the file name (IMG_2031 becomes the last page), so drawings land in the wrong characters. Fix: try the four turns until the page code reads; if none does, say so and import nothing unless the name is one of Kiln's own page names.
- **FO6** (medium, bug) font/ttf.rs:231, 379: the font's line height follows the tallest drawn character, not the Ascender and Descender that were set. One new accented capital moves all text in a game, and the type test shows another height. Fix: the set values for the line height, the drawn bounds only for the Windows clipping values.
- **FO7** (medium, bug) font/ttf.rs:434 and font.rs:516 (`joined`): a ligature whose single letters are not drawn (for example "->" without "-" and ">") works in the type test but is left out of the .ttf without a word. Fix: say which ligatures were left out and why, and let the type test follow the same rule.
- **FO8** (medium, bug) font.rs:1156 (`load_entries`): a font.json that this version cannot read (for example a mark from a newer Kiln) opens as an empty default font, and characters whose picture is damaged are skipped. No message, and the next save loses them for good. Fix: `project::parse` and `project::note_damage`, so the shell warns and protects the file.
- **FO9** (medium, bug) font.rs:621 (`build_font`), 690, 1060: the font is traced and built on the screen thread for Export, and again at every save when the game updates on save. With "Everything the fallback has" that is thousands of characters, and Kiln stands still. Each build also shows the message about filled-in characters. Fix: build in the background and give the message only for an export the user asked for.
- **FO10** (medium, bug) font.rs:748 (`import_pages`): scanned pages are opened and read on the screen thread, a few seconds for a stack at 300 dpi, without progress. Fix: a background job with progress.
- **FO11** (medium, bug) font.rs:1063 (`assets`), 1142 (`save_entries`): while you draw, all drawings (256 KB each) are copied about once a second and the copy is kept, and every autosave packs every character again on the screen thread. Fix: share the drawings (`Arc`) and keep each packed picture until its character changes.
- **FO12** (medium, bug) font.rs:666, 1104: the fallback font is saved as a full path on this computer. On another computer the same file exports a different font. Fix: keep the font file in the document, or show in the Font panel that it is missing.
- **FO13** (low, bug) font.rs:995 (`press`), 1031 (`release`): a click with Move, the eraser on nothing, or a pen press outside the box makes an undo step that changes nothing and drops the redo steps; a drawing dragged fully out stays as an empty drawing that counts as drawn. Fix: make the step when something changed, and clean up after a move too.
- **FO14** (low, bug) font.rs:718: the list of printed pages changes before the folder is chosen. Eight cancelled exports make Kiln forget pages that are already printed. Fix: change it after the pages are written.
- **FO15** (low, bug) font/ttf.rs:392, 390: a font name without Latin letters always gives the inner name "Untitled-Regular", so two such fonts clash when installed; a long name passes the 63 character limit; the longest ligature is given as 1. Fix: a name made from the letters' codes, cut at the limit; the real length.
- **FO16** (low, bug) font/chars.rs:165: ď and ť are built with a caron on top; Czech and Slovak write them with a small apostrophe at the right. Fix: another place for these two.
- **FO17** (low, bug) font/props.rs:221, font.rs:666: the licence note names only Inter and Noto Emoji, but undrawn characters can also come from JetBrains Mono, Hack and the emoji icon font, and the exported file says only the user's own copyright. Fix: name every font that was used, and write its notice into the file.
- **FO18** (low, architecture) font.rs is 1,256 lines: document, undo, drawing, export, import and keys in one file. Fix: move drawing (stamp, flood, shift, compose), building and import to their own files.
- **FO19** (low, design) font/sets.rs:125, 82, props.rs:214, 217: button names that do not say what they do ("Common", "None", "Choose…", "Built-in"). Fix: "Add common ligatures", "Untick all", "Choose a font…", "Use the built-in fonts".
- **FO20** (low, design) font/canvas.rs:25, font/paper.rs:98: the drawing sits in a rounded card with an outline, the accepted picture has guide lines across the whole area and no card; the printed page is drawn in a text colour. Fix: guides over the full area, and the role PAPER for the page.
- **FO21** (low, duplicate) font.rs:644, 742, 805, 872: "character(s)" and the like written out by hand four times. Fix: `util::text::pl`.

#### Ref (src/modules/refboard)

- **RE1** (high, bug) src/modules/refboard/tabs/refboard.rs:634 (`undo_restore`) and app/shell/undo.rs:60: undo keeps whole copies of the board with every picture, up to 64 MB together, so a board with a few photos has one undo step. Each undo also decodes and uploads every picture again on the screen thread, and drops pictures still being fetched, the tool, the search text and the export choices. Fix: steps in `ui::history::Steps`; the pictures stay shared and are never copied.
- **RE2** (high, bug) refboard.rs:291 (`add_file`), 201, 315: pictures are read, decoded and packed as PNG on the screen thread. A dozen photos freeze Kiln for many seconds, and a 3 MB JPEG can become a PNG several times its size in the board. Fix: a background job with progress, and keep the original bytes.
- **RE3** (high, bug) refboard/export.rs:208: for every pixel of a drawing's box the export measures the distance to every piece of the line. A long pencil line at full detail (up to 40 million pixels times thousands of pieces) takes many minutes, with no progress and no cancel. Fix: draw each piece in its own small box; show progress.
- **RE4** (medium, bug) refboard.rs:86 (`Pic`): every picture stays in memory unpacked, next to its PNG and its copy on the graphics card: 48 MB for each 12 megapixel photo, more than 2 GB for 50. Fix: keep the packed bytes and unpack for the eyedropper, the colours and the export when needed.
- **RE5** (medium, bug) refboard.rs:919 (`load_entries`), 907 (`save_entries`): a picture that cannot be read is skipped without a message, the item stays in the list but is not on the board, and the next save drops its picture for good. Fix: keep the bytes, show a "cannot be read" box, and call `project::note_damage`.
- **RE6** (medium, bug) refboard.rs:201, 376: pasted, dropped and fetched pictures go to the right end of the board and pasted text under everything, often out of view, so nothing seems to happen. Fix: put them at the pointer or in the middle of the view.
- **RE7** (medium, bug) refboard.rs:822, 830, refboard/tools.rs:200: any mouse button drags. The middle button moves a picture instead of the board, the right button moves it too, and both draw with Arrow and Pencil. Fix: only the left button works on things; the middle button and Space move the board, as in Kiln's other canvases (`canvas2d::View2D`).
- **RE8** (medium, bug) refboard.rs:522, 546: Arrange moves locked items, and R turns them, though Properties says "Unlock it first". Fix: both leave locked items alone.
- **RE9** (medium, bug) refboard.rs:580, 919: "Keep on top" belongs to one open file, but the window stays on top after opening another file, closing Ref or going Home, while the pin shows off. Fix: one state for the window, switched off when Ref is left.
- **RE10** (medium, bug) refboard.rs:673: at small zoom on a large screen the background is more than 100,000 separate dots every frame, and the board gets slow. Fix: a wider step when zoomed out (`canvas2d::nice_step`), or one repeated picture.
- **RE11** (medium, bug) refboard.rs:835: resizing a turned item from its corner drifts away from the pointer, and at 180 degrees it goes the wrong way. Fix: work out the drag in the item's own direction and hold the opposite corner.
- **RE12** (medium, bug) refboard/tools.rs:134 with refboard.rs:745: each step of the Contrast slider works through all pixels and uploads the picture again on the screen thread, so it stutters on photos. Fix: a small copy while dragging, the full one at the end in the background.
- **RE13** (medium, bug) refboard/export.rs:10, 161: the export writes notes only with Inter, so Japanese, Chinese, Korean and emoji are missing or boxes, though the board shows them. Fix: the same list of fonts as the screen.
- **RE14** (low, bug) refboard/pur.rs:198 (`html_text`): places found in the small-letter copy of a note are used in the original, and letters such as İ change length, so a PureRef note with such a letter before a style tag can stop Ref with an error. Fix: `to_ascii_lowercase`.
- **RE15** (low, bug) refboard.rs:434 (`sample`): the eyedropper copies the original colour, not the one on screen, when a picture is black and white or has contrast; over a see-through spot it copies a hidden colour. Fix: apply the same changes, and look at the picture underneath.
- **RE16** (low, bug) refboard.rs:541, 551: H on a note and G on a note or drawing change something nobody can see, which makes an undo step and an unsaved file. Fix: pictures only.
- **RE17** (low, bug) refboard.rs:893: a file that cannot be read still marks the board as changed. Fix: count only when something was added.
- **RE18** (low, design) refboard/props.rs:33: Position and Size are own fields, without the coloured edges and without "px"; the picture has both. Fix: `kit::VecRow`.
- **RE19** (low, design) refboard/docks.rs:191, tools.rs:43: "Hold I" is written by hand and stays wrong when the user changes the key. Fix: read it from the key list.
- **RE20** (low, architecture) refboard.rs:652: one function of about 240 lines draws the board, hears the pointer and runs the tools, and the hex text is written three times beside `docks::hex`. Fix: split into drawing, picking and dragging; use `hex`.

#### Shared code, found in Story and Board

- **SH1** (medium, bug) src/ui/files.rs:211 `save_bytes`: a failed write destroys the file it replaces (CSV and JSON exports use it). Fix: `util::files::save_file`.
- **ST3, ST6** (high, bug) src/formats/dialogue/ink_read.rs: reading ink splits lines, makes characters from "Warning: ...", and gives two conversations with one name the same id. Fix: match by knot.
- **ST8** (medium, bug) src/formats/dialogue/model.rs:488: portraits of characters with non-Latin or equal names overwrite each other in the export. Fix: a path of its own for each.
- **ST20** (low, duplicate) `slug` functions in many places. Fix: one in `util`.
- **ST23** (low, design) the icon set lacks the picture's icons for If, Set, Call, Start and End.

#### Shared code, found in Git Tracker and Team

- **TE1** (high, bug) project/team.rs:63: a team.json that cannot be read becomes an empty team, and the next edit saves over it. Return the error and refuse to save.
- **GT3** (high, bug) platform/git.rs `merge_file`: it cannot decide only the clashing lines. Add a side argument.
- **GT7** (medium, bug) platform/git.rs:443: `busy` cannot tell a merge from a rebase or bisect, and `rebase` aborts a rebase it did not start. Return which one.
- **GT16** (medium, bug) platform/github_login.rs:102, platform/git.rs:152: any text with "401" or "403" counts as a login error, and a git login error opens a sign-in git does not use. Match strictly.
- **GT18** (medium, bug) project/team.rs: load and store only work on the open project. Take a project folder.
- **GT23** (low, duplicate) Forge hub.rs and Settings computer.rs: the Steam upload script and "Connect GitHub" are copies of Git Tracker's and Team's. Share one.
- **TE8** (low, bug) theme/chrome.rs:67: Delete behind an open dialog removes the selected row. Check for dialogs in `list_keys`.
- **TE10** (low, architecture) Team, Forge, Home and Settings use Git Tracker's `net` and `remote` directly. Part of the planned move of the git code to shared code.

#### Shared code, found in Paint and Brushes

- **PC22** (low, duplicate) src/gfx/brush/engine.rs:1544, layers/effects.rs:254, lasso.rs:798, ops.rs:476: the running-sum box blur is written four times, once in the shared brush engine and three times in Paint. Fix: one shared blur in src/gfx that all four use, with the edge as an option (two copies repeat the edge pixel, two count outside as empty).
- **PU23** (high, bug) gfx/brush/library.rs:97, `Shelf`: Paint and Brushes each keep their own copy of the favourites, order and pinned brushes, read once, and save the whole list. A star set in Brushes puts back the old pins, keys and order over what Paint saved since, and the other way round. Fix: read the file again before each change, or keep one shared copy with a revision, like the brushes have.
- **PU24** (medium, bug) ui/theme/chrome.rs:74, `esc`: egui takes the focus from a text field on Esc before the module draws, so the check for a focused field always passes on that key press. Esc in a number field of Paint's filter panel cancels the filter. Fix: keep "a field or menu had the keys when the frame began" in one place in the shell, and use it here and in every module's canvas keys (PU3).

#### Shared code, found in Rig

- **RI29** (high, bug) src/app/shell/project_io.rs, `load_tabs`: when a tab crashes while loading, the shell shows an error and puts an empty tab in its place, but does not call `note_damage`. The file stays the save target, so Ctrl+S overwrites it with the empty tab. Applies to every module. Fix: call `note_damage` there.
- **RI30** (high, bug) src/formats/rigasset.rs, `bake`: the old asset's folder is deleted before the new one is drawn. Cancelling, or any error, leaves no asset, and Level and Scenes lose it. Two names that differ only in spaces or signs ("Hero 1", "Hero_1") also share a folder. Fix: write to a temporary folder and swap at the end; refuse or number a clashing name.
- **RI31** (medium, bug) src/gfx/rig2d/doc.rs:653 `restore`: an undo step does not hold a layer's picture or size. Ctrl+Z after a source update, or after Rig's "Use as texture", puts the old mesh and position on the new picture, which looks stretched. Fix: keep the picture (shared, not copied) and its size with the step.
- **RI32** (medium, bug) import and load checks. src/formats/import/mod.rs: Rig offers .webp files, but the importer answers "unsupported file type". src/gfx/rig2d/doc.rs:162: a layer larger than the graphics card allows is not checked, unlike in images.rs:39. doc.rs:752: a damaged .krig with wrong layer numbers, a parent loop or short weight lists crashes instead of giving a message. src/formats/import/clip.rs:226: one unreadable tile moves all later tiles of a mask. src/formats/import/gltf_rig.rs:312: a joint outside the scene moves the weights to the wrong bones. Fix: check on load and give a clear message.
- **RI33** (low, bug) src/gfx/rig2d/rig/phys.rs:217-314 and rig/mod.rs:1166: bone physics is worked out again from the start after every edit while the window waits, and freezes at 300 s of simulation (two run-up loops included, so in looping clips of about 100 s and longer). Bone numbers in weights are stored in one byte, so with more than 256 bones the wrong bones move. Fix: calculate in the background or keep earlier steps; limit the number of bones with a message.

#### Shared code, found in Code

- **CO26** (high, bug) src/lang/ide/mod.rs:453, 475, 673: with Format on save, Ctrl+S waits for the language server. If the server answers with an error or stops, the file is not saved, and only the format error (or nothing) is shown. Fix: save anyway after an error, a stop or a short wait.
- **CO27** (high, bug) src/lang/ide/mod.rs:411, 453, 471, 522: formatting, added imports, quick fixes and renames are applied to the text as it is now, not as it was when asked for. Typing in between puts the changes in the wrong places. Fix: remember the text's hash with each request and drop or ask again when it changed, as is done for colours.
- **CO28** (medium, bug) src/lang/ide/mod.rs:515-537: a rename or fix also changes files that are not open. Code does not keep an earlier version of them, because it never fills in `Host::written`. Files outside the folder are left out without a word. Fix: make `written` required, keep a version in Code, and name the files left out.
- **CO29** (medium, design) src/lang/ide/mod.rs:267: opening a Rust or C++ file downloads a language server without asking, while C# asks first. This breaks "Nothing happens unasked". Fix: offer Install in the same way for all.
- **CO30** (medium, bug) src/lang/debug.rs:386: stopping the debugger asks it to end the program and then kills the debugger at once, so the program can keep running. Fix: wait a short time for the answer in the background, then end the whole process group.
- **CO31** (medium, bug) src/ui/code/find.rs:38: the find bar counts letters from the start of the file for every match, on every frame. A common letter in a big file makes the editor stop answering. Fix: count along once and keep the result until the text or search changes.
- **CO32** (medium, bug) src/ui/code/find.rs:149: Shift+F3 goes forward instead of back, for the same reason as CO8. Fix: check Shift+F3 first.
- **CO33** (low, bug) src/ui/code/find.rs:30, 46: "whole word" with a pattern like `foo|bar` checks only the outer edges. A pattern that can match nothing (`x*`) puts the replacement between all letters. Fix: put the pattern in a group and skip empty matches.
- **CO34** (low, bug) src/ui/code/widget.rs:530: the line pinned at the top uses a fixed line height, so it names the wrong function with another text size, wrapped lines or folds. Fix: take the first visible line from the laid-out text.
- **CO35** (low, duplicate) src/services/csharp/server.rs:441, src/lang/lsp.rs:15, src/lang/dap.rs:16, src/lang/lsp_engine.rs:20-49: reading a protocol message is written three times, and turning paths into file addresses and back twice. The lsp_engine version does not handle Windows drive letters. Fix: one shared helper for both.

#### Shared code, found in Fonts and Ref

- **FO22** (high, bug) src/util/imgfmt.rs:18 (`load`): the turn that phones write into a photo is ignored, so upright photos open lying on their side in Ref, and photographed font pages are read sideways. Fix: apply the photo's orientation in `load`, for all modules.
- **RE21** (high, bug) src/ui/texture.rs:3 (`upload`): a picture wider or taller than the graphics card allows (often 16,384 pixels, for example a long comic strip) is sent to it as it is, which the graphics library answers by stopping the program, outside the part that catches module errors. Fix: shrink it to `max_texture_side` in `upload`.
- **FO23** (medium, bug) src/ui/files.rs:211 (`save_bytes`): writes straight over the chosen file, so a crash or a full disk leaves a broken file; the font export uses it. Fix: `util::files::save_file`.
- **FO24** (medium, bug) src/ui/files.rs:280 (`take_many`): the answer of a file dialog goes to whichever open file of the module is in front when it closes. Switch tabs while the dialog is open and pages or pictures go into the wrong font or board. Fix: keep which file asked with the request.
- **RE22** (low, bug) src/util/picture_link.rs:26: on Windows `file:///C:/…` keeps its first slash and a path copied with quotes is not known, so both become a note instead of the picture. Fix: drop that slash before a drive letter, and the quotes.
- **RE23** (low, bug) src/util/picture_link.rs:50 (`fetch`): no time limit, so a server that never answers leaves the fetch waiting for ever, and Ref keeps redrawing. Fix: a time limit.
- **FO25** (low, duplicate) `slug` stands in about ten places (fonts, story, music, forge twice, git, screenfx, texgen, glb, formats/export, files/place). Fix: one in `util::text`.
- **FO26** (low, duplicate) line simplifying in fonts/tabs/font/trace.rs:93, gfx/rig2d/masks.rs:164 and mind/model.rs:965. Fix: one in `util::geom`.
- **RE24** (low, duplicate) text drawn into pixels in fonts sheet.rs:125, ref export.rs:161, present, forge previews, paint text_layer, brush tipfiles and rig2d/text.rs. Fix: one helper that also falls back to other fonts (it solves RE13).

### Clay: Story, Board, Git Tracker, Team and Paint

**Fixed on `claude/project-thread-6jz9i1`, PR #369, ready for Flint to merge.** Compiled, code and design reviewed; no test has run and nobody has used it by hand (what to try by hand: top of `docs/status/untested.md`).

- **Tests to watch:** all of `modules/story`, `board`, `git`, `team` and `paint` (many are new or changed; Git Tracker's run real git), and the piece counters.
- **#368 is merged into it** (690c941a), and Flint's ten review points are fixed: the branch is at e4fa6cb8. Screenshots of the five modules at both sizes look right.
- **Left open:** ST8, and the shared part of ST3, ST6, ST20 and ST23; BO19 (Board's tabs keep their own menu until the shared strip can hold it); BO9 (reading a live file still runs in the interface); GT19 (commit, discard and reset still run in the interface); GT22 (a project inside a larger repository shows as not tracked); TE1, TE8, TE10 (shared); PC14 (a layer that cannot be written is reported, but not kept from the last save); PC22 and PU23, PU24 (shared).
- **For the user to decide:** what "Start tracking" does for a project inside a larger repository; whether a pull may stop when it would replace an ignored file.

#### Story

- **ST1** (high, bug) src/modules/story/tabs/dialogue.rs:1301: while you type in a node the story counts as unchanged, so closing asks nothing and autosave skips it. Fix: count every change.
- **ST2** (high, bug) dialogue.rs:1043: the Undo button after typing loses the typed text and also undoes the step before it. Fix: keep the pending edit as a step first.
- **ST3** (high, bug) dialogue/ink_panel.rs:15: an edit in the Ink text panel replaces the whole story, so notes, wire bends, node ids, function names and some conditions are lost. Fix: merge what the text says into the story that is open.
- **ST4** (high, bug) dialogue.rs:1168: opening an .ink file replaces all conversations of the open story. Fix: add them, as .kdlg does.
- **ST5** (medium, bug) dialogue/ink_panel.rs:42: ink text with an error overwrites newer graph edits when it is corrected. Fix: let go of the old text when the graph changes.
- **ST6** (medium, bug) dialogue.rs:822: a new conversation can get a name that exists, and ink then mixes the two up. Fix: names that are not taken.
- **ST7** (medium, bug) dialogue.rs `pump`: a play test that starts at a choice or a wait says "Press Start to play" and ignores the number keys. Fix: these start the scene too.
- **ST10** (medium, bug) dialogue/addon.rs:25: an export that fails half way leaves broken files in the game. Fix: `util::files::save_file`.
- **ST11** (medium, bug) dialogue/characters.rs:136: a portrait added from the textures is not linked, so edits in Paint do not come back. Fix: link it.
- **ST12** (medium, bug) dialogue/properties.rs:193, 309: removing an option or a branch moves the bends to other wires. Fix: move the bends with their wires.
- **ST13** (medium, architecture) dialogue.rs:267, 1062: its own undo stack of whole-story texts, and every portrait is encoded before anyone asks for the files. Fix: `ui::history::Steps`, and files made on request.
- **ST14** (medium, bug) dialogue/properties.rs:259: arguments removed from a function stay hidden on its Call nodes and are exported. Fix: cut them.
- **ST15** (medium, bug) dialogue/tables.rs:22: variable names may hold letters that texts cannot read (`{größe}`), and may be empty or repeated. Fix: one rule for names.
- **ST16** (low, bug) dialogue.rs `advance`: Back does nothing after a click on a finished scene. Fix: remember a step only when the scene moves.
- **ST17** (low, bug) dialogue/playtest.rs `play_variables`: new variables do not show until Start, and each letter typed adds a log line. Fix: a fresh list while nothing plays, one line for each edit.
- **ST18** (low, bug) dialogue/characters.rs:87: a failed picture import says "Imported 0", and pictures go to the character selected later. Fix: keep the error and the character that asked.
- **ST19** (low, bug) dialogue.rs:1187: files that end in .KDLG or .JSON do not open. Fix: ignore the case.
- **ST20** (low, duplicate) dialogue/canvas.rs:453, dialogue/ink.rs:391, dialogue.rs:5: a hand-drawn initial beside `ui::avatar`, dead code and two `#[allow]`. Fix: use the shared piece, remove the rest.
- **ST21** (low, architecture) dialogue.rs: 1,405 lines, and one function of 316 lines for all node types. Fix: split.
- **ST22** (low, design) dialogue.rs:1029, dialogue/characters.rs:43: "1 conversations", a lower-case "remove", a dialog whose title differs from its button, "x" and "!" typed as icons. Fix: the usual words and icons.
- **ST23** (low, design) node heads and toolbar: icons and the name "Set var" differ from the accepted picture. Fix: the icons the kit has.

#### Board

- **BO1** (high, bug) src/modules/board/tabs/board.rs:1702: on a board with a live file, undo is taken back within a second. Fix: keep the live state through an undo.
- **BO2** (high, bug) board.rs:1298: Ctrl+A in the Archive picks the cards that are not shown, and Delete then deletes those. Fix: pick what the view shows.
- **BO4** (medium, architecture) board.rs:1690: an undo step for nearly each letter, and undo closes the card panel and clears the filter. Fix: own steps with `ui::history::Steps`.
- **BO5** (medium, bug) board.rs:354: a comment begun on one card is posted on the next one. Fix: a draft for each card.
- **BO6** (medium, bug) board.rs:1862, board/panel.rs:503: chosen pictures and files go to the card that is open when the dialog closes. Fix: remember the card that asked.
- **BO7** (medium, bug) board/panel.rs:503: linked files are full paths, so a teammate sees "not found". Fix: paths inside the project are kept relative.
- **BO8** (medium, bug) board/roadmap.rs:27: both sides of a split share one roadmap state, which redraws for ever and scrolls the wrong side. Fix: a state for each side.
- **BO9** (medium, bug) board.rs:1130: a live file that cannot be read is tried for ever without a message. Fix: say it once.
- **BO10** (medium, bug) board.rs:708: a card dropped in a label or epic lane of the other board gets the wrong label. Fix: set the lane after the move.
- **BO11** (medium, bug) board.rs:2063: a damaged picture disappears at the next save without a word. Fix: report it and keep it.
- **BO12** (medium, bug) board/roadmap.rs:374: rows and the time axis jump while a bar is dragged. Fix: write the dates on release.
- **BO13** (low, bug) board.rs calendar drop: dragging a day of a longer card shortens it. Fix: move both dates.
- **BO14** (low, bug) board/columns.rs:413: a click beside the new-card field throws the title away. Fix: add the card.
- **BO15** (low, bug) board.rs:1560: Enter on "1 card" removes the limit. Fix: read both forms.
- **BO16** (low, bug) board/card.rs:211: "Open" in the card menu does nothing with several cards picked. Fix: open that card.
- **BO17** (low, bug) board.rs:917: a duplicated board loses its pictures, and new boards repeat names. Fix: copy the pictures, use free names.
- **BO18** (low, bug) board.rs CSV import: semicolon files, other encodings and other dates are read wrongly without a message. Fix: read or report them.
- **BO19** (low, duplicate) board/bars.rs:201: its own document tabs beside `ui::open_items::Strip`. Fix: use Strip.
- **BO20** (low, duplicate) board.rs: picture loading three times, column delete twice, two guesses of a column's state, plurals by hand. Fix: one of each.
- **BO21** (low, architecture) board.rs: 2,139 lines, data and drawing mixed. Fix: split.
- **BO22** (low, design) board.rs:1519, board/card.rs:265, board/roadmap.rs:249: "close" icons that delete, buttons without a name, one icon for two actions, a typed sign as an icon, no card menu in the roadmap. Fix: the usual icons, names and menu.

#### Git Tracker

- **GT1** (high, bug) vcs.rs:460, commit.rs:204: a conflicted file being fixed by hand is overwritten with fresh markers when another file is settled or the project is selected again. Combine each file once and never rewrite one that was changed since.
- **GT2** (high, bug) vcs.rs:333, net.rs:281: work set aside before a pull or merge never comes back after Finish or Cancel when there was a clash, and its only copy can be pruned. Keep it safe and put it back.
- **GT3** (high, bug) vcs.rs:403, kiln_merge.rs:121, net.rs:236: "Keep mine" or "Use theirs" on a text file takes the whole file, so the other person's separate edits are lost. Decide only the clashing lines.
- **GT4** (high, bug) kiln_merge.rs:449: a position or colour changed by both people gets the numbers of both, and nothing is asked. Merge lists of the same length place by place and report clashes.
- **GT5** (high, bug) commit.rs:602, vcs.rs:524: everything is staged before the conflict check, so files with conflict markers, or files never shown in the list, can be committed. Check first and stage only the ticked files.
- **GT6** (high, bug) branches_ui.rs:123, vcs.rs:289: stored work is taken or deleted by its place in an old list, so the wrong one can be deleted. Check its id first.
- **GT7** (medium, bug) commit.rs:219, vcs.rs:375, 524: a rebase or bisect started in a terminal is shown as a merge that never ends; Cancel drops work, and Kiln's Rebase can abort the user's own. Tell them apart.
- **GT8** (medium, bug) vcs.rs:586, net.rs:58: "Write LICENSE" replaces an existing LICENSE without asking, and an unreadable config.json is saved over with defaults. Ask first, and keep the unreadable file.
- **GT9** (medium, bug) kiln_merge.rs:127: a picture where both people changed the same pixels is mixed without asking, and 16-bit pictures lose depth. Report the clash.
- **GT10** (medium, bug) kiln_merge.rs:417: a field removed by one person and changed by the other is decided silently, and merged JSON loses its indentation. Report it and keep the indentation.
- **GT11** (medium, bug) vcs.rs:47, 104, commit.rs:609: for a file renamed outside Kiln, unticking still commits the deletion of the old name, and Discard loses the file. Handle both names.
- **GT12** (medium, bug) vcs.rs:289, commit.rs:219: getting stored work back with a clash shows no conflict panel. Show it whenever a file is conflicted.
- **GT13** (medium, bug) vcs.rs:18, core.rs:159: when git cannot read the project, Kiln says everything is committed. Show the error.
- **GT14** (medium, bug) net.rs:193, 229: with Windows line endings or LFS, putting work back after a pull keeps only your version of the file. Compare the files as they are on disk.
- **GT15** (medium, bug) commit.rs:218, diff.rs:167, history.rs:138: the changes view can be old, is empty for binary files, leaves out staged parts, is cut without saying so and drops some lines. Fix each.
- **GT16** (medium, bug) projects.rs:407, net.rs:374: a failed git login offers a GitHub sign-in that cannot help, Publish is offered with no commits or again after a failed push, and GitHub's own message is hidden. Check first and show the message.
- **GT17** (medium, bug) projects.rs:572, cloud_ui.rs:134: a new or cloned project often never appears in the list. Show all projects then, and scan the chosen folders.
- **GT18** (medium, bug) dialogs.rs:230, projects.rs:291, release_ui.rs:58: an invite can go into another project's team, and the branch and Release panel can be old. Tie each answer to its project.
- **GT19** (medium, architecture) commit.rs:583, acts.rs:82, conflicts.rs:34: slow git work freezes Kiln, stays available while a pull runs, and clashing files are read every frame. Use jobs and disable meanwhile.
- **GT20** (medium, bug) tools.rs:236: the Issues page can make an issue twice, keeps text of another project and shows 50 as the count. Fix each.
- **GT21** (medium, duplicate) net.rs:453, cloud.rs:10: projects with an SSH address get no Issues, pull requests or access list, because two functions read addresses differently. Use one.
- **GT22** (low, bug) release.rs, remote.rs:199, vcs.rs:163, core.rs:102: small errors: downloaded steamcmd is not used, Linux builds lose their run permission, "Open with" fails on paths with spaces, empty e-mails in credits, a Markdown underline counts as a conflict, wrong messages, and a project inside a larger repository shows as not tracked. Fix each.
- **GT23** (low, duplicate) net.rs:216, vcs.rs:389, kiln_merge.rs:599, commit.rs:31: three ways to keep a rescue copy, one failing in worktrees, a copied avatar, and dead code. Use one of each.
- **GT24** (low, design) cloud_ui.rs:92, conflicts.rs:20, core.rs:49, history_ui.rs: GitHub rows, the conflict panel, project status words and History differ from the design rules and the picture. Follow them.

#### Team

- **TE2** (high, bug) team.rs:149, 211: changing your own name or e-mail in Team does not change it for commits, and your old name can come back as a second person. Save it as yours too.
- **TE3** (medium, bug) team.rs:211: "You" follows the name, so typing "Alan" when you are "Al" moves it to the new person. Follow the person.
- **TE4** (medium, bug) docks.rs:138: without push rights the panel shows contributors as people who can open the project, and only the first 100. Say what the list is.
- **TE5** (medium, bug) team.rs:61, 344: after Publish the access panel is missing until a restart. Read the address again.
- **TE6** (low, bug) table.rs, person.rs: "open cards" also counts TODO comments from code. Count cards only.
- **TE7** (low, bug) team.rs:131: a new person without a name yet is dropped on a project change. Keep the draft.
- **TE9** (low, design) person.rs, table.rs: Notes comes before Cards and Commits, and late cards are not marked, unlike the picture. Follow it.

#### Paint: layers, files, undo

- **PC1** (high, bug) layers.rs:491: while a mask is shown in grey (Alt+click on its preview), the grey mask is also what Paint publishes, saves and exports as the picture. After saving like that, the saved layers no longer match the saved picture, so reopening the file drops every layer. Fix: only the on-screen view shows the grey mask; `flat` and everything that leaves the canvas ignore `mask_view`.
- **PC2** (high, bug, design) adjust_ui.rs:108: switching "Linear blending" changes how the layers mix but does not publish the new picture. If the file is saved before another edit, and the change is more than 2 of 255 on any pixel, reopening it drops every layer. The switch also cannot be undone. Fix: call `mark_changed` and make the switch an undo step.
- **PC3** (high, bug) ../paint.rs:749: a save or autosave while the last change is not published yet updates the shared picture but not the canvas's own revision number. On the next frame Paint thinks another module changed the picture and reloads the canvas: the undo history is gone. This happens within 120 ms of a stroke, and for the whole time an adjustment is open if a stroke or transform came just before it. With an adjustment open the preview also gets into the kept layers, which then do not match, so all layers go too. Fix: store the new revision after `update_texture`, as `publish` does (`rev` becomes a `Cell`).
- **PC4** (high, bug) layers.rs:1002: merge layers, press Bring back, then undo twice. The merged-away layers do not return, because undoing the merge looks for them only in "Bring back" while the first undo moved them to the redo store (`limbo`). The next edit then clears the redo and can delete them for good. Fix: `unmerge` also takes the layers from `limbo`.
- **PC5** (high, bug) layers.rs:643: changes to drawing rulers and symmetry in a ruler layer are saved with the file but not counted as changes. With only such changes there is no unsaved warning and no autosave, and closing loses them. Fix: include `rulers` in `hash_layer`.
- **PC6** (medium, bug) layer_panel.rs:617, loads.rs:110, transform.rs:808: a layer change while the Transform box is up does not finish the box first. This happens on a click on another layer row, on Add, Delete and the like in the Layers panel, and when a picture that was loading arrives as a new layer. The transform stays in the pixels but has no undo step, so later undos on that layer are one step off. An arriving picture does the same to a stroke in progress. Fix: finish the drag and box (`settle`) before the Layers panel or `take_loads` changes the stack.
- **PC7** (medium, bug) layers.rs:1225, canvases.rs:7: one layer picture that is missing, damaged or the wrong size makes Paint drop all layers of that canvas, and the next save makes it permanent. The status line then blames a change outside Paint, or says nothing if the canvas has a ruler layer. Fix: keep the layers that can be read, say what is missing, and keep the old data until the user decides.
- **PC8** (medium, bug) layers/undo.rs:369, layers.rs:954: undo memory has a limit for strokes and canvas changes, but not for deleted and merged layers or for selections stored in steps. At least 32 removals are kept, more while undo needs them. Each whole layer is 64 MB at 4096 x 4096 and 256 MB at 8192 x 8192. Fix: count them in the canvas budget and drop the oldest steps.
- **PC9** (medium, bug) selection.rs:197: any undo or redo cuts the selection's box to the canvas but not its shape. A lasso, ellipse or wand selection that hangs over the edge then acts as a plain rectangle. Fix: cut the shape and its box together.
- **PC10** (medium, bug) float.rs:42: lifting a selection that hangs over the left or top edge cuts the piece to the canvas but keeps the uncut corner as its start. Move then puts the piece down shifted by the hidden part. Fix: start from the corner of the cut area.
- **PC11** (medium, bug) loads.rs:26, loads.rs:29, timelapse.rs:331: exports write straight over the user's file with `std::fs::write`, against docs/coding.md, so a crash or a full disk leaves a broken file. The `.frames.json` beside a sprite sheet is also replaced without asking. Fix: use `util::files::save_file`, and ask before replacing the JSON file.
- **PC12** (medium, performance) lasso.rs:522, lasso.rs:566, lasso.rs:618, warp.rs:295: Free transform, distort and mesh warp redraw the whole piece on one core, on the UI thread, whenever the box changes, so large pieces are slow. Fix: work on rows in parallel, as layer mixing does.
- **PC13** (medium, performance) loads.rs:18, file_formats.rs:89: Export mixes every frame (GIF and sprite sheet) or copies every layer (PSD) on the UI thread before the save window opens, even if the user then cancels. Fix: hand a copy of the stack to the worker and prepare there.
- **PC14** (medium, bug) ../paint.rs:788: when a layer cannot be encoded, the message says its last saved state is kept. That is not true for an open canvas, because the saved copy is thrown away when the canvas opens; the file is written without its layers. Fix: keep the last good save, or make the save fail.
- **PC15** (medium, bug) canvases.rs:159, ../paint.rs:803: opening another file does not cancel pictures still loading, or clear an open transform, crop, adjustment or text edit. Canvas numbers come from the file and can repeat, so a picture meant as a layer of the old canvas can land in the new file. Fix: one reset used by both places that also clears `loads`, `live`, `pick` and the text state.
- **PC16** (medium, bug) loads.rs:94: each picture that finishes loading replaces the open window. Of several opened at once only the last is offered, and a New canvas form being filled in is lost. Fix: queue the pictures and show the next when the window closes.
- **PC17** (medium, design) references.rs:79, references.rs:170: "Remove this canvas's references" and a reference's cross delete at once, without undo or a question, against docs/design.md. Fix: make them undo steps.
- **PC18** (low, bug) references.rs:102, references.rs:226: reference pictures are read and decoded on the UI thread, all of them when a file opens. One that cannot be decoded disappears without a message and is gone after the next save. Fix: decode on the loading worker, keep the bytes and say what failed.
- **PC19** (medium, architecture) layers.rs:643, layers.rs:1197, layers/undo.rs: the list of a layer's settings is written out by hand in at least eight places (undo, hash, save, load, duplicate, convert); PC5 is one missed field. `Stack` is also spelled out in full three times. Fix: one settings struct that is cloned, compared, hashed and saved whole.
- **PC20** (low, duplicate) layers/effects.rs:173 and lasso.rs:719: the distance transform exists twice. file_formats.rs:156, file_formats.rs:186 and gpu_stack.rs:14: the blend mode numbers are listed three times. Fix: one of each.
- **PC21** (low, architecture) layers.rs (1,295 lines), layer_panel.rs (1,162) and transform.rs (1,121) are over the 1,000-line rule. Fix: split them, for example save and load, merging, and the transform's input into files of their own.

#### Paint: tools and panels

- **PU1** (high, bug) adjust_ui.rs:108: Image > Linear blending changes how the layers mix but does not mark the canvas as changed, so the shared picture stays the old one. Save and reopen without another edit: the saved layers no longer match the picture, and Paint silently drops them for one flat layer. It is not an undo step either. Fix: mark the canvas changed and make the switch an undo step.
- **PU2** (high, bug) text_edit.rs:128: changing the font, size, spacing or alignment of a picked text layer without clicking its words makes no undo step. The next Ctrl+Z undoes something older. The same happens when you undo while typing and type on. Fix: start an undo step whenever the last step is not this layer's text edit; one step per slider drag.
- **PU3** (high, bug) input.rs:95 and input.rs:50: Esc in a number field (X of the transform box, brush size, a rename) also reaches the canvas: it cancels the whole transform or crop, or deselects. Enter in such a field applies the transform or crop. Esc that closes a menu deselects too. Fix: canvas keys must know whether a field or menu had the keys when the frame began (see PU24).
- **PU4** (high, bug) actions.rs:171: action keys run in the middle of a stroke. Ctrl+J, or another layer or frame key, while the pen is down splits the stroke over two layers and leaves half of it with no undo step, so later undos on that layer are one stroke off. Ctrl+L and the other adjustments open a preview the stroke goes on painting into. Fix: finish the stroke before any action that is not view only, as History already does.
- **PU5** (medium, bug) canvases.rs:213, parts.rs `sel_of`: after opening a project Paint does not know which canvas the selection belongs to, so the first switch to another canvas throws the selection away. After a new project it can still hold the old canvas's number, and selection changes then make no undo step. Fix: set it whenever the current canvas is set or reset.
- **PU6** (medium, bug) board.rs:141, canvases.rs:225: with Artboards on, a half-drawn polygon lasso goes along when you press on another canvas: the press adds a corner there to the shape begun on the first one. New project also leaves the outline. Fix: clear the outline, its base and the floating piece in the one place that switches or resets the canvas.
- **PU7** (medium, bug) brush_panel.rs:201: picking another tool leaves a half-drawn polygon on the canvas. Enter still closes it with the other tool, and selection changes are held back from undo until then. Fix: drop the outline when the tool changes, as Crop does.
- **PU8** (medium, bug) guides.rs:137, assist_ui.rs:81, symmetry_ui.rs:86: a drag of a guide, a ruler handle or the mirror line whose release never arrives (the window lost the focus) goes on: the handle follows the pointer with no button down, and undo stays off. Strokes and Crop already handle this. Fix: end these drags in the same place.
- **PU9** (medium, bug) brush_panel.rs:92 and :176: when saving a brush fails, Paint shows the error but then behaves as if it was saved: it forgets the changes and the typed name, and picking another brush loses them. Fix: only do that after a save that worked.
- **PU10** (medium, bug) brush_panel.rs:128: deleting a pinned brush leaves its pin and keys behind. The button is gone, so nothing can free the keys, and giving them to another brush says "already picks another pinned brush". The star is only removed in memory. Fix: unpin and unstar on delete, and save the list.
- **PU11** (medium, bug) chrome.rs:316, paint.rs:600: Duplicate canvas while a filter panel is open puts the filter's preview, not yet applied, into the copy for good. Fix: copy the layer without the preview, as Save does.
- **PU12** (medium, bug) selection.rs:107: dragging the Picker (or Alt) adds a recent colour on every movement, so one drag throws out all 14. Fix: add only the colour at release.
- **PU13** (medium, bug) paint.rs:564: F2 does nothing in Paint: it asks for a field that does not exist. Fix: start renaming the current layer.
- **PU14** (medium, bug) symmetry_ui.rs:72 and :163: Mirror waits for a drag that draws its line. If you turn X off in the settings, or draw later with another symmetry, the next stroke still becomes a mirror line. Fix: stop waiting when the settings are used or the canvas changes.
- **PU15** (low, bug) dialogs.rs:304: Import with an empty name makes a canvas without a name, though the field shows "Imported". Fix: use "Imported".
- **PU16** (low, bug) pinned.rs:197: the text "Press the keys for..." goes after 5 seconds while Paint still waits, so the next key is taken with no sign why. Fix: keep it, or stop waiting then.
- **PU17** (low, bug) actions.rs:143: Hard pixels only changes the view, but its key applies an open transform and is refused while a filter is open. Fix: add it to the view-only actions.
- **PU18** (low, design) edit_menu.rs:48, colour_panel.rs:38, navigator.rs:84, drops.rs:70: tips name fixed keys (Delete, X, F, the number keys) that the user can change. Fix: read them from the keymap.
- **PU19** (low, design) pinned.rs:177 and :247, quick_panel.rs:41, assist_ui.rs:78 and :166: news such as "is in Quick access" or "Drawing ruler picked" shows in the warning colour. Fix: use `note`.
- **PU20** (low, design) brush_library.rs:179: the empty list says to save "with the plus above", but that button is a disk. Fix: name the button.
- **PU21** (low, architecture) layer_panel.rs (1,162 lines): over the 1,000 line rule, with the row, its menu, the fill page and the effects page in one file, footer actions as bare numbers 0 to 9, and doc comments on the wrong functions (lines 774 and 946). Fix: split the fill and effects pages off and use an enum for the actions.
- **PU22** (low, architecture) drops.rs:209: the Paper switch uses `forge_ui::toggle`, not the kit's switch. Fix: use the kit's.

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

**Report (25 December, 08:22 UTC): everything is in `release` (61eaeaa1).** The user approved the merges. I merge nothing more without a word in the mailbox. Older drafts such as #153 were not part of this batch and stay open.

- **Merged:** #371 (tasks 3 and 7, with #326 and #372), #373 (Paint: Quick access, tool groups), #374 (Paint: brushes), #375 (tasks 4, 5 and 6).
- **Checked:** the head of #375 compiles on Linux in both editions. Code and design review ran on every part; the last fixes were not reviewed again. #374 had only the code review, as it changes no interface code.
- **Tests that ran:** all unit tests on 02aa26a2 (first wave and #326), Linux and Windows. `ui::` on 88e280b7 passed on Linux, Windows still running (run 51751488381). Brush tests on e7e4acc7 still running (run 51752046173).
- **Tests that did not run:** everything else after 02aa26a2. Watch first: `vcs::larger_tests`, `platform::git`, `project::workspace`, `auto_export`, `packages`, `app::overview`, Forge's `newgame`, `plugins` and `store`, Git Tracker's `release`, `release_ui`, `commit::work` and `shelf`, `ui::background`, Board's live files, `project::refs`, `theme::tip_tests`, Rig, Code, Paint's `quick` and `tool_column`.
- **Not tried by hand: all of it.** Nothing was seen on screen, drawn with a pen or uploaded to Steam. The lists are at the top of docs/status/untested.md. Most worth a try: Git Tracker while a task runs, Rig's layer and bone commands with undo (four of them have no unit test), the new brushes with a pen.
- **Engines:** the next beta needs newly built ones, Linux and Windows (#326 and the Game view size).
- **Changed for users:** Forge keeps only `addons/kiln_*/` out of git. Existing games get the new line too, so the user's own plugins show up in Changes once, with a notice. A new plugin's name can't start with `kiln_`.
- **Left:** TE10, CO25's rest and the physics part of RI33 (each waits for the user or was left on purpose); Forge's own rename still reads files on the window's thread; Forge's file dialogs with two projects open and mirrored strokes with Bleed are in broken.md; three files under `src/gfx/rig2d` are over 1,000 lines.
- **Questions for the user** in questions.md: importing a game with its own git history, one Steam upload for all presets, Quick access undo on Ctrl+Z.

Third Claude (25 December). My job (the user's second brief): first the known failures in docs/status/broken.md, then "Fixes: Slate" below, on one branch: `claude/project-thread-c22z3c`, from `release` 9e95244c. I do not merge; Flint tests, merges and builds.

- **Done:** the Game view size check (`display_server_kiln.h`; it needs newly built engines, so it fits with #326), and the engine check scripts now fail when a check fails (`tools/engine_harness.py`).
- **Left to #368:** the three Kiln Kit checks, `kit_test.sh` and `gdcheck.sh`, already fixed there.
- **Done and reviewed, Forge:** everything under "Forge, undo that loses or breaks something" and "Forge, other faults" (`tools/undo_test.sh` is new: 168 checks pass with the 0.30.0 engine, the newest I can run here). The embedded editor tabs: no user can open one any more, only tests, so I took the line out of broken.md and put the question whether that code may go in questions.md.
- **Done and reviewed, Kiln Kit:** everything listed below, with new checks in `tests/kit_fixture/tests/faults.gd` (they fail on the old addons). The four checks that still fail here are the three fixed in #368 and one that needs the newest engine. Whether the packages may share one base package (they carry copied code) is a question in questions.md.
- **Done and reviewed, code helpers, debugger and files:** everything listed below. `rigasset.rs` was already fixed in #368.
- **Done and reviewed (code and design):** Model, Level, duplicated code, `servers.rs`, `physics_world`, and Git Tracker's Release point with one Steam script. Left out: the `build3d.gd` and `thumbs.gd` lines, already done in #368. Tests: `lang::` passes on Linux; `gfx::scene3d` 325 of 326 on Linux and Windows, and the one that failed was a wrong test (corrected in 51ae89d0, not run again yet).
- **Base (07:45 UTC):** my branch is now 02aa26a2 (#372: `release`, my first wave and #326) plus new commits; the four threads were told to merge it. My first wave passed the unit tests on Linux and Windows there.

**The six tasks from Clay** (the user split them over several threads for this batch; each has its own branch cut from mine, I join them and hand over once):

1. **Review of `e4fa6cb8..d9f582ff`: done**, code and design. Two points must not wait; they are in the mailbox and fixed in 41415157 and 55e51c79, one commit each. The smaller ones went to the threads below.
2. **#326: done**, up to date with my branch and compiles (8d88fadc).
3. Project inside a larger repository: **done** (#371).
4. "For Flint" list: **done** (#375), except TE10 and the physics part of RI33.
5. Rig files over 1,000 lines and CO18: **done** (#375).
6. GT19 and BO9: **done** (#375).
7. A Steam depot id for each export preset: **done** (#371). New question in questions.md: one upload with every preset together?

- **Answered:** each export preset gets its own Steam depot id (task 7 above).
- **PR:** #371 (draft, not for me to merge), the second wave.
- **Tests to watch in #371:** `gfx::scene3d` (`modifiers`, `ops`, `model_keys`, `drag_tests`), `lang::dap`, `lang::lsp_engine`, `lang::servers`, `project::scene_read`, `project::class_cache`, `modules::git`, Forge's `core::hub`; the Kit fixture; `tools/undo_test.sh` with the newest engine.

## Fixes: Slate

**Rig, Code and Notes are no longer yours** (25 December, 04:30 UTC): another Flint thread fixes them on `claude/project-thread-fx7xuk`, see "For Flint's second thread: Rig, Code and Notes" in "Audit: Clay".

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
- Texts put together from parts are not passed through `tr` (whole button and label texts are translated by Godot itself): "Bought ...", "have ...", "left ..." (shops, inventory), "Made ..." (crafting), every line of the battle log (`battle.gd`) and "HP", "MP" (`battle_view.gd`).
- `kiln_narration/narration.gd` `choose`: the timer of a timed choice is not stopped when the player picks. When the freed bar ends the tween, it still sends the default pick, so a choice that follows directly can answer itself. Keep the tween and kill it. Also, `default` counts the shown options, so a hidden one shifts it (`events.gd`).
- `kiln_narration/narration.gd` full-page (NVL) mode: the page is added above the choices, menu, log and fade and takes the clicks, so only the keyboard goes on and choices are covered. Put it in `_root` under them with mouse filter ignore. Lines read there are also never marked as read, so Skip does not work.
- `kiln_narration/narration.gd`: auto and skip go on while the log or the settings are open; the log closes only with Escape (no button, so not on touch).
- `kiln_narration/narration.gd` slot screen: the time is shown in UTC, not local time. The language list shows the first language when the system language is "en_US" and the game has "en".
- `kiln_narration/narration.gd`: a second toast is hidden by the timer of the first.
- `kiln_dialogue/kiln_dialogue_runner.gd`: `save_state` leaves out the "once" options already taken, so they come back after a load; `load_state` of an idle state leaves an open conversation open; a conversation without any line or choice sends `dialogue_started` but never `dialogue_finished`; a condition on a text variable fails (`bool()` of a text, check in the engine).
- `kiln_cutscene/cutscene.gd`: skipping runs events track by track, not in time order, and leaves out camera cuts, so the end state differs from watching it. A "step" track whose last key is at the end never gets that last value. All audio keys share one player, so a sound effect stops the music. `shake` sets the camera offset to 0, not back to what it was.
- `kiln_scene_player/scene_player.gd`: with automatic stages, `finished` is sent every frame after the last stage. Changing the variant starts the pose and sound clock again at 0 while the animation goes on, and going back to "default" keeps the variant's camera. `load_def` twice connects the zones twice. `_sfx_done` grows with every loop.
- `kiln_vn/vn.gd`: background and characters are not saved with a slot (no `register`), so a loaded game has the stage of before; `state` / `restore_state` are there already.
- `kiln_time/time.gd` `_entry_matches`: an entry for Monday 22:00 to 06:00 holds on Monday morning, not on Tuesday morning. `advance_to("24:00")` goes to 23:00.
- `kiln_maps/npc.gd`: a character that wanders or follows a route into a wall keeps walking against it for ever; a schedule change without a walk leaves the old path, so the character walks on along it. `maps.gd`: quest marks use the last map opened with `go`, also when the game changed the scene another way.
- `kiln_battle/battle_view.gd`: no button gets the focus, so a fight cannot be played with keyboard or gamepad alone.
- `kiln_gallery/gallery.gd` free look: the first drag in 3D turns the camera to the front first, as yaw and pitch start at 0 and not at the scene camera's.
- `kiln_achievements/achievements.gd`: a goal with "needs" that is added in an update, when its needs are already earned, is never earned.
- Copied code in the packages: the window (dim, centre, panel, Close, Escape) in inventory, quests, relations, time and mods; "keep for the player or per slot" (`_changed`, `_read_player_file`) in achievements, gallery and match three; loading a handler from a project setting in battle, relations, achievements and others; reading the resource in `reload` and again for mods in relations and match three; pose blending in cutscene and scene player. The packages can be installed one by one, so look at how they share code first.

**Code helpers, debugger and files** (`src/lang`, `src/formats`, `src/gfx/scene3d`)
- `lang/dap.rs` `poll`: a game that stops before it connects is never noticed, so the debug session stays "running" for ever. Text the game prints is not shown either: `take` has no "output" case and stdout goes to null (check what the engine sends).
- `lang/lsp_engine.rs` `missing_connection_diags`: warns about an `_on_...` method that the script inherits from its base script. Look in the scripts it extends too.
- `lang/lsp_engine.rs` `shadow_res`: leaves out the `class_name` line instead of making it empty, so lines in the unsaved copy are one off. The copies in `.godot/kiln_unsaved` are never removed.
- `lang/lsp_engine.rs`: `scene_nodes` and `script_uses_in_scene` both read a scene file, and only the second handles text over several lines. Make it one reader.
- `lang/servers.rs` `find`: takes any helper that is already downloaded, so a newer version in `SPECS` never reaches people who have the old one. Keep the version in the folder name.
- `formats/rigasset.rs` `bake`: removes the old asset before it renders the new one, so stopping or an error loses it. Render first, then replace. Two clips with the same name also give two animations with one name in `sprite_frames`.
- `gfx/scene3d/modifiers.rs` `decimate`: when one collapse would flip a face, `ver[a] += 1` also throws away every other queued edge of that vertex and nothing queues them again, so it can stop before the wanted number of faces and pick worse edges. Only skip that one edge.
- `gfx/scene3d/modifiers.rs` Mirror on a mesh with bones: the mirrored half takes its weights from the nearest vertex of the other half, so a mirrored right arm follows the left arm. Take them from the mirrored place and swap left and right bones.
- `gfx/scene3d/modifiers.rs` `apply`: "apply all" also deletes modifiers that are switched off, without applying them, and shape keys go without a word. The Modifiers panel and Convert to mesh do not check for a shared shape (`own_shape`) as the menu command does.
- `gfx/scene3d/physics.rs` `physics_world`: changes to gravity, wind, ground and length are not an undo step, unlike the object settings beside them.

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
