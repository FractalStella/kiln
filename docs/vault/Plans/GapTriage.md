# Gaps triage (2026-11-30)

Every unticked line of [[Gaps]] sorted into one class. Line numbers are Gaps.md as read on 2026-11-30.
Checked by reading source and notes on disk. Nothing was built, run or tested.
Class A proof is code or a later written record; behaviour was not tried. Lines marked `[~]` are not included.

## Counts

| Class | Meaning | Items |
|---|---|---|
| A | Already done or obsolete | 39 |
| B | Can be built now with code | 58 |
| C | Needs a test run to close | 25 |
| D | Needs something we do not have | 70 |
| Total | | 192 |

## A. Already done or obsolete

| Line | Item | Proof |
|---|---|---|
| 33 | kiln_fx.gd files already written into projects (for example | Done. `refresh_fx_scripts` (src/export.rs:386) runs when a project opens (src/workspace.rs:94). Test at export.rs:897. |
| 34 | Ember lint has no type narrowing after `if | Done. `narrow` in src/ember/types.rs:55. Test at types.rs:142. |
| 63 | Switching project needs an engine restart (by design) | Not a task. The line itself says "by design". |
| 74 | 3D: mesh/material editor, VisualShader and shader graph editors | All listed tools exist. Material card, vshader.rs, bones, `_api_bake` (lightmap, voxel, occluder, CSG; kiln_host.gd:4575), preview sun (stage_overlay.rs:186), camera preview (stage_cmds.rs:49), four views, gm_paint.rs, navigation bake. |
| 75 | Animation: AnimationTree/state machine, easing/curve editor, method/audio/bezier tracks, onion | State machine (state_editor.rs), blend spaces and trees (anim_ed.rs:253), curve and bezier editing (anim_panel.rs:622), method, bezier and sound tracks (anim_ed.rs:4), onion skin (`_api_onion`), key duplicate. |
| 81 | Editor settings, themes, shortcut editor, layouts, command palette | editor_prefs.rs (settings, scale, shortcuts), docking.rs layouts, Ctrl+K commands (stage_cmds.rs). Colour themes are left out to keep Kiln's look. |
| 85 | Look: heat = state, Fire gauge, sci-fi HUD | Heat and the Fire gauge are in the Forge tab (forge.rs, home.rs:225, Gaps W4 line). The sci-fi HUD clashes with the later "keep Kiln's look" rule. |
| 109 | Flow: Story (.kdlg) integration is a one-way "play | `share_vars` in assets/kit/events.gd:417. G9 line: variables are shared with the save and the Story map links events, moments and dialogues. |
| 135 | W1 Viewport habits: RMB-held freelook + WASD fly | Built. See the later W1 `[~]` line: nav.rs, viewcube.rs, grid2d.rs, stage_keys.rs, gizmo_live.rs. Repaint is adaptive (ClunkAudit P1-8). Hand test is line 7. |
| 194 | texgen caustic seam test fails on the cloud | The test is not ignored (src/texgen/tests.rs:52). The log of 2026-11-28 has 853/853 passing on the home PC, later 987. |
| 227 | 2026-11-26 Release not cut: engine merged to master | Releases were cut after this (0.25.8, 0.26.x, 0.27.x, 0.29.x; Log/2026-11.md). |
| 237 | 2026-11-26 Ember parser vs Godot's own conformance scripts | Old measurement. Line 17 replaces it (11 of 337 false errors). The remaining work is counted there. |
| 240 | 2026-11-26 This machine's NVIDIA kernel module and user | Machine state of one day. Full engine runs passed afterwards (Gaps 305, 0.29.0 log). |
| 243 | The full list lives on the owner's board | The list is built: vshader.rs, network page (debug_more.rs:7), AnimationTree blends (anim_ed.rs:253), tile_ed.rs, import presets (assets.rs:84), folds and carets (code_extras.rs:8), editor_prefs.rs, C#. Add-on limits are line 249. |
| 244 | Everything built in this sweep was compiled and | Both test modules exist (pot.rs:147, find_replace.rs:163). Later full unit runs passed. |
| 270 | Not audited: other modules, undo, import settings, export | Replaced by the "Full audit", Overnight audit and AimCheck F1-F21 (undo across modules). |
| 272 | Windows 0.26.1 built on Linux with llvm-mingw (no | Out of date. A friend ran the Windows build (KLN-99). D3D12 and screen reader are build limits. Real Windows checks stay on lines 298 and 401. |
| 274 | Five engine UI checks fail on 0.26.0 code | Fixed as KLN-96: all five pass (Plans/QA-2026-11-28.md). |
| 275 | Web export check fails with an export configuration | Fixed as KLN-97: web export passes. Template download is line 27. |
| 276 | 7 buttons without accessible names (studio, brushes), 2 | Fixed as KLN-98: 0 unnamed widgets and 2 px overflow gone. The four older overflows are lines 302 and 354. |
| 278 | Stress test covers every tool except the engine | The engine has its own random-click test: `e2e_monkey_clicks_visible_controls_without_crashing` (src/tabs/engine/e2e.rs:456). |
| 309 | No example for Forge, Team, Jams, Projects or | Not a gap. These modules have no file type. Forge has starter templates. |
| 318 | C#: first export downloads Microsoft's runtime packs (about | A fact about first export, not a task. |
| 329 | The last folder used per module is forgotten | Done. The last folder is loaded from and saved to a memory file (src/tabs/fd/place.rs:27-37). |
| 335 | Random background: built-in pictures only, not your own | Done. "Add your own pictures" can join the random pool (src/tabs/customize.rs:151). |
| 343 | States map does not light the state that | Done. The running state is lit (state_editor.rs:136; `now` from kiln_host.gd:5258). It follows the tree being viewed. |
| 345 | Library "Add to scene" is not offered for | Done. Sounds have "Add to scene" (library_bar.rs:223). Scripts have "Attach to node" (library_bar.rs:227). |
| 346 | Node tree rows have no screen-reader name | Done. Tree rows set `widget_info` with name and kind (src/tabs/engine/panels.rs:217). |
| 364 | Autosaves made before this change have no project | Only affects old autosaves. They carry no project to restore, so nothing can be built. |
| 373 | tools/test.sh is Linux only; its full run was | Full Linux runs passed again later (1015, Gaps 421). Windows has tools/test_windows.sh. |
| 393 | Colour pass (282): files, module groups, badge, tab | Colour pass finished today. WARN, SUCCESS, DANGER and ACTION_FILL in theme.rs:378-381; `main_button` at theme.rs:395. Taste check is line 399. |
| 394 | Arrange modules reorders within a group only (257) | Done. Modules can move to another group (`Reshelve`, shell.rs:1110) and groups can move (`MoveGroup`). |
| 395 | Ligature switch affects Story only (242) | Done. App-wide switch (wallpaper.rs:77, theme.rs:49, customize.rs:36). |
| 400 | F3: Audio Studio has no undo (sounds live | Done. Audio Studio has undo that includes bank sounds (studio.rs:31-93, 643). |
| 404 | F11: Delete and F2 added to Notes, Playtest | Done. Shared `list_keys`, `esc`, `rename_key`, `delete_here` (theme.rs:532-546), used in about 20 files. |
| 405 | F16: only delete buttons unified. Main action, warning | Done today with line 393 (theme.rs:378-395). Taste check is line 399. |
| 414 | Dimming seen only in headless screenshots, not tried | Obsolete. Dimming was replaced by the "In this project" row (Now.md). |
| 415 | The tab bar, Ctrl+K and the add-module window | Obsolete for the same reason. |
| 423 | G10: export windows still differ. UI and Level | Done today. Export windows use `theme::export_window` (theme.rs:391). No "Export to Forge" text is left in src. Music, Rig and Assets keep their own windows. |

## B. Can be built now

Effort: S small, M medium, L large. Groups are in order of user value (a judgement). Items inside a group are roughly in order too.
Groups touch different files, except where a note says so. Shared points: pose/glbfig.rs (B2, and B1 if Model VRM export reuses it), shell.rs and shell/projects_ui.rs (B2, B9, B11), hub.rs (B5, B6), cut.rs and vector.rs (B2, B7, B8), engine.rs (B6 and any new Forge wiring), kiln_host.gd (B4, and parts of B6).
Lines with "hand test stays" can only become `[~]` after the code work.

### B1. Model and Level
2 items (1 M, 1 L). Files: src/tabs/build/panels.rs, glb.rs, sculptmesh.rs, new files in build/.

- **402** [M] F8: Model and Level bundles are still. Done means: The engine bundle for Model and Level is built off the screen thread. Use `ForgeFile::later` or `auto_export::start` with a scene copy (panels.rs:722).
- **120** [L] Model: sculpt has no dynamic topology/remesh, no. Done means: Most of this line is built. Left: sculpt layers, a cloth brush, real retopology tools (only Shrinkwrap now), VRM export from Model. Edge slide, remesh, dyntopo, masks, multires, pressure, vertex paint and Smart project exist.

### B2. Pose and character creator
6 items (3 M, 3 L). Files: src/tabs/pose.rs, src/tabs/pose/*, src/import/*, src/tabs/cut.rs.

- **116** [L] Character creator: no face morphs/shape keys (eyes. Done means: Face shape keys, fingers, clothing layers, accessories, more hair, textures, presets, random body, library thumbnails. Art quality needs the owner.
- **205** [L] G1 Character creator depth (face morphs, fingers. Done means: Same work as line 116. Tick both together.
- **119** [M] Posing: pose library (save/apply/delete), copy/paste pose between. Done means: Poses saved in .kchar, timeline preview, hand and face poses, copy between characters, send a clip to Animate.
- **118** [L] Import: VRM expressions (blendshapes) are listed but. Done means: VRM expressions usable in Pose, MToon read, retargeting, auto-rig for other meshes.
- **403** [M] F6: Rig, Pose and Cut do not. Done means: Pose and Cut export on save, and Rig no longer needs a first manual export. Also touches shell/projects_ui.rs:134 (coordinate with B9).
- **121** [M] Engine: exported characters are plain GLB (Godot. Done means: Exported characters carry Godot import settings and a humanoid bone map. A final check needs the engine.

### B3. Ember language and lint
7 items (4 M, 3 L). Files: src/ember/*, src/lsp*.rs, src/lint_worker.rs, src/tabs/engine/engine_complete.rs.

- **17** [L] The Rust checker (fallback, first answer while. Done means: The Rust checker passes the 11 false-error scripts and gains the missing warning codes. Measure with `kiln_against_the_whole_godot_gdscript_test_suite`. Full type analysis is the large part.
- **92** [M] The "two syntaxes interchangeably" promise: converting loses. Done means: Round trips keep `:=`, `-> void`, layout and inner comments.
- **238** [M] 2026-11-26 C#-like round trip is lossy on. Done means: Same as line 92, plus other scripts keep working after PascalCase const renames. The line calls the loss deliberate, so confirm first.
- **91** [L] Language: properties with get/set, generics beyond collections. Done means: get/set and delegate parsing exist (parse.rs:303, 324). Left: general `for` loops (parse.rs:353 rejects them), operators, ref/out, formats, lambdas, enum prefixes, name clashes.
- **19** [M] Lookup, go to definition and hover read. Done means: Unsaved scripts, `$` completion with a scene owner, no silent cap, UTF-16 columns.
- **20** [L] C#-style Ember: marks are placed by the. Done means: C#-style marks at real columns, a conformance set, and fewer of the 60 failing round trips.
- **22** [M] The home page check still re-sends the. Done means: The project check resends only a changed file and the files that depend on it.

### B4. Engine host and protocol
7 items (1 S, 4 M, 2 L). Files: assets/engine/kiln_host.gd, engine-patch/kiln/*, engine/live_sync.rs, tile_ed.rs, game_view.rs (needs engine rebuild for C++ parts).

- **277** [S] Engine logs "Parse Error: ." when opening. Done means: A freshly made scene opens with no "Parse Error" line. Confirm with the engine.
- **257** [M] Tile set changes on a .tres tile. Done means: Saved .tres tile sets get undo (kiln_host.gd:2165 saves directly). Live sync sends duplicate and sub-resource edits.
- **174** [M] 2026-11-24 ClunkAudit (Plans/ClunkAudit.md): engine/Kiln version lock, visible. Done means: Left from ClunkAudit: buffer reuse, smooth resize, idle redraw flag, request ids. Version lock, toasts and latency are done. Hand test stays.
- **258** [M] Surface snap uses mesh faces only (not. Done means: Surface snap also hits CSG and terrain and stays fast on dense meshes.
- **60** [L] Multiple windows, popups, OS dialogs from the. Done means: Game windows and popups show inside the Play view. OS dialogs from the game work.
- **250** [L] Compatibility renderer is drawn with the Mobile. Done means: The Compatibility renderer is really drawn, or the view says it differs. Real GL needs display server work.
- **229** [M] 2026-11-26 Slimmer export templates (still open). Done means: A script builds smaller export templates with unused parts off. The build itself is long.

### B5. Kits and Hub
8 items (4 M, 4 L). Files: assets/kit/*.gd, src/tabs/engine/hub.rs.

- **103** [L] Events: no editor preview/run-in-place, no undo inside. Done means: Event editor: undo (none in hub.rs), copy and paste, known-name completion, preview, and the missing commands.
- **104** [M] Dialogue UI: voice playback/rollback/translation were R7; settings. Done means: Voice blips, ruby text, text-box skins with an editor.
- **126** [M] Scene player: layered animation + timed lines. Done means: Scene player calls lip sync, plays Pose timelines, supports touch scenes and a region editor.
- **127** [M] Censor: regions are drawn from JSON/event data. Done means: A region painter in the editor. The patch no longer needs a manual base build. Auto-detect stays out.
- **128** [M] Gacha: simulate tab is a Rust mirror. Done means: Banner dates, shared pity, shop screen and buy flow. Real payments and ads need accounts.
- **208** [L] G14 Gacha live-ops: banner schedules, shared pity. Done means: Line 128 plus websockets, TLS and an admin page in src/server.
- **210** [L] G10 Puzzle/board kit (grid, swaps, cascades, scoring). Done means: New puzzle kit: grid, swaps, cascades, scoring, with kit tests.
- **106** [L] Hub: gallery is basic (grid, tag filter. Done means: Partly built already (music room, silhouettes, unlock all, relations, time). Left: voice room, wardrobe, replay with outfit, portraits from Rig or Model.

### B6. Forge editor panels (each bullet has its own files)
11 items (5 S, 5 M, 1 L). Files: engine/console.rs+host.rs; embed.rs+engine.rs; library*.rs; docking.rs; scripts.rs+profiler.rs+traits_card.rs; csharp_ui.rs+src/csharp+code_extras.rs; start.rs+e2e.rs.

- **269** [S] Embedded editors ("saves first" tabs) are not. Done means: The close warning counts unsaved embedded editors. `unsaved_work` (engine.rs:672) skips `emb` today.
- **344** [S] Output message times show when a line. Done means: A folded line shows its first time. host.rs:104 stores times by text, so a repeat overwrites.
- **180** [M] 2026-11-24 Library: dragging a folder onto another. Done means: Move several files at once; colour and icon for the project root. Godot ignoring Kiln icons stays.
- **314** [S] C#: exports are release only (no debug. Done means: C# debug export works (csharp/mod.rs:154 refuses it). Web is impossible; macOS needs a Mac.
- **315** [M] C#: new [Export] fields show in the. Done means: New [Export] fields appear after a build without reopening the scene.
- **316** [M] C#: the editor's find-in-project, outline and minimap. Done means: Find in project, outline and minimap understand C#. Typing speed measured later.
- **155** [L] Never used by hand: all of the. Done means: Typed script variables in the Script card, edit base scene from a variant, prefab override list, script profiler. Import presets and atlas packing already exist. Hand test stays.
- **179** [M] 2026-11-24 Docks: panels cannot be stacked as. Done means: Panels stack as tabs in one dock, split resize, keyboard handles, Code station docks. Hand test stays.
- **150** [S] Never used by hand: new project wizard. Done means: Rename leftover Fire and Anvil words (edit hub.rs after B5). Project thumbnails and tour are optional; Git import exists elsewhere. Hand test stays.
- **321** [M] Forge/projects: old start-page code remains for tests. Done means: Move old start-page tests to the gate and delete the old page.
- **236** [S] 2026-11-26 Floating Ship/Settings pages are excluded from. Done means: The window close button is at least 15.5 px and Ship and Settings are no longer filtered out (e2e.rs:1127).

### B7. Panel layout and module polish
6 items (2 S, 4 M). Files: dialogue.rs, jams.rs, scenes.rs, rig2d*, pixel.rs, mind, photo.rs, vector.rs, rooms.rs, others (overlaps B2 cut.rs and B8 vector.rs: run after them).

- **302** [S] Four older panel overflows remain in sample. Done means: No sample overflow in Story, Jams or Scenes. Check with `panel_overflow`.
- **354** [S] panel_overflow still reports Story (left, 6 px). Done means: Same fix as line 302.
- **428** [M] G21: 179 greyed buttons still give no. Done means: Every greyed button has a reason. About 308 enable calls and 246 reason notes, so go screen by screen.
- **424** [M] G14: module Undo buttons not moved; the. Done means: Undo and Redo sit in one place in every module.
- **407** [M] F18: only some long hints trimmed. Done means: Long hints trimmed on all screens.
- **427** [M] G19: Rig toolbar still has its own. Done means: Rig uses the shared toolbar and frames. Owner should look.

### B8. 2D art and audio tools
1 items (1 L). Files: src/tabs/vector.rs+vector/, src/tabs/paint*, src/tabs/wavedit.rs.

- **301** [L] Vector: no boolean shape operations, gradients or. Done means: Vector: boolean shapes, gradients, text on a path. Paint: lasso, transform, text. Audio editor: stereo and several tracks. Three separate file sets.

### B9. Shell, home and saving
5 items (3 S, 2 M). Files: src/home.rs, src/shell.rs, src/shell/*, src/tabs/fd*.

- **327** [M] The save window opens in the main. Done means: A popped-out module shows the save window in its own window.
- **333** [S] Opening and importing files still starts where. Done means: Open and import start in the project. `pick_file` passes only an explicit folder (fd.rs:40) and ignores `start_folder`.
- **363** [M] Second copies of a module are not. Done means: Second copies of a module come back after a project switch.
- **338** [S] Kind guesses come from the module and. Done means: Users can add their own file kind (fd/layout.rs list is fixed; also Project settings).
- **178** [S] 2026-11-24 Home wall: arrow-key navigation between bricks. Done means: Arrow keys move between Home bricks. Drag and pins already exist. Hand test stays.

### B10. Projects (git)
1 items (1 L). Files: src/tabs/projects/*.

- **53** [L] R9 leftovers: Patreon posting (needs a creator. Done means: Cherry-pick, interactive rebase, submodules, LFS, side-by-side diff, passphrase SSH keys. Blame (git_dock.rs:26) and keyring (secret.rs) are done. Patreon, ProjMan and Windows/macOS stay in class D.

### B11. Test tooling and notes (docs and test code only)
4 items (3 S, 1 M). Files: src/shell.rs test section (not at the same time as B9), docs/vault/Modules/*.

- **372** [M] The monkey test is not repeatable for. Done means: The random test repeats the same run for one seed.
- **396** [S] Module vault notes not updated for this. Done means: Module notes updated for the QA 238-290 sweep.
- **411** [S] Module vault notes not updated for the. Done means: Module notes updated for F1-F21.
- **430** [S] Module vault notes not updated. Done means: Module notes updated for the G fixes.

## C. Needs a test run

| Line | Item | What closes it |
|---|---|---|
| 9 | Automated tests: Hub tabs draw-smoke, studio/hub/icon/crash unit tests | Write tests: Hub tab draw smoke and Projects buttons. Some cloud and commit tests and many engine e2e tests exist now. |
| 26 | `e2e_content_package_cast_moments_ledger` fails on the commit before the lint | Run `e2e_content_package_cast_moments_ledger`. The "+ Character" button is in hub.rs:318, so it may pass now. |
| 28 | `e2e_one_undo_walks_back_through_scene_edits_scripts_and_files` (engine still "Starting…" when the test clicked) | Repeat `e2e_one_undo_walks_back...` and `e2e_play_and_stop_many_times...` in a full run. |
| 35 | Other generated scripts (kiln_rig_import.gd, kit and dialogue addons) | Write a lint test for kiln_rig_import.gd and the kit scripts against real class data. |
| 181 | 2026-11-24 Text overlap detector: popups, menus, tooltips and | Extend the overlap detector tests to popups, menus and floating windows, and add an engine screen. Node-on-node overlap is user placement. |
| 185 | 2026-11-24 Scene ops gaps (agent): one open scene | Test editable children and make local with real packing, and .tres dirty state. Close others (view.rs:30), slot New (scene_ops.rs:403), Delete and copy/paste exist now. |
| 215 | Test notes 2026-11-25: in the full single-threaded ignored | Rerun the three named e2e tests, `panel_overflow` and `monkey`. |
| 220 | Test note 2026-11-25: e2e_games_can_save_and_load_user_data_and_use_threads_timers_and_tweens timed out once in | Repeat `e2e_games_can_save_and_load_user_data...` in a full run. |
| 230 | Test note 2026-11-26: full single-threaded e2e run 104 | Repeat `e2e_play_and_stop_many_times...` in a full run. |
| 251 | Lightmap bake only tested up to its "needs | Write a test that bakes a lightmap on a mesh with a second UV set. |
| 254 | Editor view parity (tools/view_parity.py) covers UI, shapes, materials | Add pixel-filtered sprites and LOD to tools/view_parity.py and run it. |
| 255 | Not tried with a running game: free camera | Write e2e tests with a running game: free camera, pick override, network, video memory, audio meters, control pages. |
| 263 | ember::csharp_check a_call_on_a_project_class_survives_the_round_trip... failed once in a full run | Repeat the csharp_check round-trip test. The cause looks like shared name lists, so a fix may follow. |
| 303 | e2e_input_three_actions_by_keyboard_only failed once in a full run, then | Repeat `e2e_input_three_actions_by_keyboard_only`. The log blames shared input, since fixed by taking turns; confirm. |
| 305 | Full windowless engine run (2026-11-28): 129 pass; e2e_2d_gizmos_for_lights_rays_paths_and_notifiers | Repeat `e2e_2d_gizmos_for_lights...` and `e2e_play_and_stop...` in a full run. |
| 355 | hostile_files prints many SILENT lines because the test | Change `hostile_files` to a fresh session per case, then run it. |
| 356 | Not audited by hand-like flows: dragging in Cut | Write simulated-input tests: Cut drags, Paint strokes, Model editing, rig setup. |
| 358 | Why the engine sometimes freezes during its own | Repeated engine starts under load. The freeze has never been reproduced. |
| 378 | The Ctrl+K crash was seen twice in random | Write a Ctrl+K test at very small window sizes with random typing. |
| 379 | Other lists that shrink to their results could | Write a test that shrinks every searchable list to zero or one row at a small size. |
| 382 | Unit tests stalled once at the 3D drag | Run the 3D drag unit tests many times to find the stall. |
| 387 | Attaching a new C# script to a node | Test attaching a new C# script with a real C# build. |
| 390 | Auto-export on save covers Story, Paint, Pixel, Photo | Write engine tests that load each auto-exported file type in a real game (UI, Particles, Tiles, Model, Level, Wave). |
| 406 | F17: only fixed font sizes under 10 raised | Write a test that walks drawn text on every screen and fails under 10 px. |
| 422 | No automatic top bar overlap test was added | Write the top bar overlap test at several widths. |

## D. Needs something we do not have

Each line is listed once, under its main need.

### A person must try it by hand (29)

- **6** R1 Projects: every button (commit, history, clone, pull
- **7** R2/R3 Engine tab: mouse/keyboard in the view, gizmo
- **101** Never used by hand: the Kits & Hub
- **115** Never used by hand: the Look tab UI (also Blender and a VRM viewer)
- **124** Never used by hand: Hub tabs Gacha / (also real itch push and export)
- **173** Level (2026-11-23): Room join (`carve_room`) untested in the (room walls and stale room_in are fixed (ops.rs:366, shapes.rs:158); GUI try and lesson shots left)
- **248** None of the new screens has been used
- **256** Not tried in the window: asset library download (needs network)
- **260** KLN-1: H3 checked 2026-11-28 by headless screenshot (docs/designs/h3-built.png)
- **265** Not tried in the window: close warning with
- **273** Scene recovery tested on the real engine without
- **297** Nothing from the sweep was tried by hand
- **299** Photo and Vector clipboard, recording in the Audio
- **308** Patterns inside modules not seen by eye; strength
- **310** First-start examples question not tried by hand
- **312** C#: nothing tried by hand; never run on (also real Windows)
- **320** Forge/projects: not tried by hand. Forge's old start
- **325** Not tried by hand in any module; checked
- **337** Folder layout and the Folders list in Project (a layout test could cover part)
- **342** Nothing in the redesign has been tried by
- **350** Renumbering is tested on hand-built data for each
- **353** Not tried by hand: every change from the
- **362** Not tried by hand: switching, reopening and recovery
- **367** Not tried by hand before release. The Windows (also Windows run)
- **385** Nothing tried by hand. Tests: unit, window and
- **399** Nothing tried by hand. Linux full run and
- **410** F5, F14, F19: Rename, volume/mute and moving groups
- **417** The second hunt did not look at: Forge
- **421** Nothing tried by hand. Linux full run (1015)

### Real hardware or another OS (18)

- **50** Windows/macOS: builds untested (Open uses xdg-open/explorer/open; butler download (Windows, macOS)
- **65** Vulkan-only (no GL fallback) on machines without Vulkan (machines without Vulkan, other GPUs)
- **132** Kits: `censor` and `scene_player` register no autoload (classes (non-desktop kit test; no autoload is on purpose)
- **163** Low-end laptop performance pass (8 GB, integrated GPU) (8 GB integrated-GPU laptop)
- **191** Scene view lag on real low-end hardware only (low-end laptop)
- **209** G15 Mobile: Android export presets exist (Export > (phone; Mac for iOS)
- **233** 2026-11-26 macOS: release.yml builds the app for macOS (Mac, plus signing account)
- **298** Windows setup mode: logic tested on Linux; never (Windows PC)
- **319** Windows setup program never run on a Windows (Windows PC; only a friend's try so far)
- **359** A slow but healthy first start that prints (slow machine; watch item)
- **371** Paint pen pressure fix not tried with a (pen tablet)
- **375** 0.29.1: Windows build compiled but not run (Windows)
- **380** Pen changes in Fonts and the Brushes pad (pen tablet)
- **381** 0.29.2: Windows build compiled but not run (Windows)
- **386** Windows never run. The blank C# terminal and (Windows)
- **401** F4: Windows tests run under Wine only. Never (Windows)
- **409** F20: Windows DPAPI never run on real Windows (Windows; macOS password store)
- **425** G15: background FBX and video reading not tried (Windows, real video files, locked keyring)

### Accounts, credentials, real servers or a second computer (7)

- **47** DLsite/Fanza packaging beyond a zip (no mosaic/censor builds (DLsite/Fanza store rules and an account; mosaic builds already exist in the censor kit)
- **48** Patreon posting through its API (only copy-to-clipboard draft) (Patreon OAuth app)
- **212** G13 Platform: Steamworks, Patreon posting, store packaging beyond (Steamworks, Patreon, signing certificates)
- **317** C#: the "Download C#" button needs kiln-csharp-linux-x86_64.tar.gz on (owner must agree to upload the C# pack)
- **388** GitHub sign-in window, import from a Git address (GitHub OAuth app and a real remote)
- **392** Option C tried with the real engine only (two computers; the scene and editor parts could be tested here)
- **408** F7: sign-in button not tried against real GitHub (real GitHub sign-in)

### Downloads, third-party software or SDKs (8)

- **18** Without a running engine and outside a project (installed engine and imported project; a design limit)
- **27** `web::tests::e2e_web_export_makes_a_page_a_site_and_a_zip` needs Godot's Web export templates (`~/.local/share/godot/export_templates/4.7.stable/web_nothreads_*.zip`), which (Godot web export templates)
- **207** G3 Live2D and Spine runtimes (Live2D and Spine SDKs and licences)
- **252** GDExtension tested with a tiny test extension only (third-party GDExtensions)
- **253** Export presets: file round trip tested byte for (export templates and each target system)
- **300** No spelling dictionary is installed on this laptop (a real Hunspell dictionary)
- **313** C#: no breakpoints or step debugging (a third-party C# debugger)
- **389** One-button Windows/Linux export not run, including the template (export template download)

### Owner decision (8)

- **51** The old Python ProjMan is still installed (retire (retire the old ProjMan after hand testing)
- **156** Rethink (owner direction): what makes Kiln a better (direction of the engine)
- **175** 2026-11-24 Redesign (Plans/Redesign.md): not started by owner request (Redesign not requested; dogfood also needs ydotool)
- **249** Add-ons (KLN-50): docks, inspector extensions, importers, gizmos and (add-on docks need a full editor)
- **304** KLN-220 and KLN-221 are unclear and were not (only KLN-225 is still open and tentative; 220-224 are done or closed)
- **331** Kiln libraries (sound bank, studio takes, saved parts (shared or per-project libraries)
- **426** G18: waiting for the owner (team per project (team per project or shared)
- **429** G3: a sample counts as untouched only while (keep the exact-match sample rule or mark built-ins another way)
