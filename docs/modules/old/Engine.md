# Engine (Forge)
- Tab id: `engine` · module `engine` (shelf GAME, no extension)
- Source: src/modules/engine.rs (tab), src/modules/engine/host/host.rs (child process + frames), godot/host/*.gd (host script, 18 files chained by `extends`), godot/patches/ (our additions to Godot's source)
- See [[Projects]] · [[Workflow]]
- C#: an optional extra download for Forge (Windows and Linux; no web export for C# games yet). Godot's own C# library is used as Godot builds it, on whatever .NET Godot targets (.NET 8 in Godot 4.7); Kiln does not change it. Games target .NET 10.
- Godot add-ons (owner 2026-11-30): parts of a project's add-ons (addons/...) that only work inside Godot's own editor and that Forge does not support are removed from Forge, not half-shown.
- Keys (owner 2026-11-30): F7 pauses, F8 steps one frame; F8 also stops, and that overlap is kept on purpose.
- Projects: Kiln projects are the only project list; Forge opens the active project's game and has no project manager of its own (owner 2026-11-28; how far Kiln projects drive everything is still to discuss).
## The screen (UI plan 4.2, 4.3)
- Top bar (Kiln's own, core/menubar.rs): Forge's menus in the ☰ (`Tab::menus`: Scene, Edit, Project, Debug, View, Help), Play, Play scene, Pause and Step in the middle (`Tab::bar_middle`), Export at the end (`Tab::bar_end`). Forge has no bar of its own.
- Row 1 (`document_row`, stage/view.rs): open scenes, open editors, the Game tab and the open page (Home, Story, Export, Settings), and a + menu. Row 2 (stage/tool_row.rs, on `theme::folding_bar`): tools, axes and snap at the left, then the tools for the selected node, which always start at the same place (stage/pick_tools.rs); camera, shading, Show, 3D and 2D at the right. The Game tab has the same row, working on the running game.
- Panels (core/docks.rs): Scene and History over Properties, Links and Groups at the right; Assets, Output (Messages, Problems), Debugger (Stops, Speed), Animation, Audio, Changes and Tiles (only for a tile layer) below. View > Windows has the saved layouts; Classic has the scene at the left.
- Status bar (core/status_row.rs): nodes, selection, errors, running work; statistics when Show > Statistics is on.
## How it works (R2)
Godot 4.7 (MIT, Juan Linietsky and contributors: credit in About) is built from source (~/Projects/base/godot-src, tag 4.7-stable) as an EDITOR executable with `godot/patches/` applied: a windowless display server `kiln` (headless + real Vulkan RenderingDevice, no surface) and a host loop (`--kiln-shm <file>`) that: reads commands on stdin, runs one Godot frame, copies the `KilnView` SubViewport to a shared-memory file (header: magic KFRM, w, h, seq; then RGBA). Kiln starts it as a CHILD PROCESS (a Godot crash cannot take Kiln down; switching project = restart), reads frames with pread, draws them as an egui texture, forwards mouse/keys.
Protocol: Kiln -> host lines `eval <len>\n<gdscript>` (script has `func run()` returning a string), `mouse x y buttons changed pressed wheel`, `key code unicode pressed mods`, `quit`. Host -> Kiln stdout: `\x01KILN READY`, `\x01KILN R <len>\n<reply>`; any other line is Godot's own log.
Play adds the main scene to the root window and captures the root viewport (`capture = "root"` in godot/host/play.gd), so `change_scene` and `current_scene` behave as in a real run (see [[Kit]]).
## R3: Kiln's own editor panels (all in Forge)
Godot runs in EDIT mode: the opened scene is instantiated under `KilnView` with processing disabled, and Kiln draws every panel itself:
- Scene tree (src/modules/forge/tabs/forge/core/scene_tree.rs, on `ui::tree_list::Row`): name, type (from 280 px wide; narrower it is in the picture's tooltip) and eye; a node that only holds others shows a folder and its count; the lock shows on a locked or hovered node; marks only where there is something to say (warning, script, links and groups, source scene, kept together). Rename, reorder, drag to reparent, right-click menu.
- Inspector (`inspect/`): `sections.rs` gives every property one home by what it is for (Transform or Layout, the node's own section, Look, Physics, Interaction, Light baking, Script, Advanced) and its plain name; `HOMES`, `EVERYDAY` and `GROUP_NAMES` are the tables to extend. `inspector_pages.rs` draws them, `traits_card.rs` one row (name, value, reset arrow, link, menu), `inspector_bar.rs` the header, `family_rail.rs` the column with the node's family, `special_cards.rs` the material and the tools of a kind. "Only what you changed" is the filter button beside the search. `links.rs`: connections as sentences and the Connect form; `groups_page.rs`: groups.
- Viewport (view.rs): 2D (pan/zoom, select, move gizmo, selection box) and 3D (orbit/pan/dolly, axis move gizmo, picking). Undo/redo with coalescing, Save, unsaved prompt.
- Output hides Godot's exit-time leak reports by default (`known_messages.rs`); Editor settings > Output > Show known Godot messages turns them on. Use `Engine::visible_log` for any new reader of the engine log, see Brain/Gotchas.md.
- Files dock (create scene/script/folder, rename, delete, add scene/sprite to the scene, Import = headless `--import`), script/shader text editor tabs (Ctrl+S, attach to node), Output, Animation (AnimationPlayer timelines, seek/play, insert keys), Debugger (running game's node tree + properties, errors), Project settings window.
- API: Kiln sends `api <len>\n<method>\n<json>` to the host, which calls `api()` on the host script (godot/host/*.gd, `_api_<method>` functions; `api()` is in kiln_host.gd). Edits use real Godot objects; scenes are saved with PackedScene.
- Play / Play scene run a fresh copy in the root window (capture switches to `root`); Esc stops.
- Verified windowless: Python harness (scratchpad apitest.py) for the API, and `KILN_ENGINE_SHOT=<project> KILN_GODOT=<bin> KILN_SHOTS=dir KILN_SHOT_TABS=engine tools/shots.sh here <dir>` (test-only boot hook; extra KILN_ENGINE_SHOT_SCENE/_SEL/_BOTTOM) for screenshots.
- (Checked 2026-12-02: tile painting (stage/tile_ed.rs), 2D/3D move/rotate/scale (godot/host/select.gd xform), box select (pick_rect), visual shader editor (vshader.rs), highlighting and editable children all exist. The old NOT-done list was stale.)

## R4: language + IDE
See [[Ember]]. The engine tab gained script editing with highlighting, IntelliSense, lint, refactoring, debugging (Godot remote-debugger protocol over TCP, `--remote-debug`), Problems, Changes. New host calls: `class_list`, `class_info`, `check_script`.

## Build the engine (Linux)
`python3 -m venv ~/Projects/base/godot-venv && ~/Projects/base/godot-venv/bin/pip install scons`, copy `godot/patches/kiln` into godot-src/platform/linuxbsd/, apply linuxbsd.patch, then
`scons platform=linuxbsd target=editor x11=no wayland=no module_mono_enabled=no debug_symbols=no -j10` (nice it). `./install.sh` copies bin/godot.linuxbsd.editor.x86_64 to data_dir/engine/kiln-godot. Patches: see godot/patches/README.md (what each one does and why, and the order tools/build_engine.sh applies them).
## Gotchas
- `pkill -f scons` inside a Bash call kills the call itself: use `pgrep -f 'godot-venv/bin/sco[n]s'`.
- Windows host is cross-built (`tools/build_engine_windows.sh`); macOS was dropped by the owner. The main engine is GDScript only (module_mono_enabled=no); C# uses the separate .NET engine pack (`tools/package_csharp.sh`), swapped in when a project needs it.
- First start imports the project headless (`--import`), then starts the host.

## R10 transform tools
Host: `snap`, `xbegin([paths])`, `xdrag(mode,...)` (absolute from the drag start, snapping done host-side), `xend` (one undo entry per changed property), `copy/paste/group/pick_rect`. `info` for 3D also returns `rg` (projected rings for the rotate gizmo). Client: Xf state in engine.rs, view.rs draws gizmos by tool (Q/W/E/R, Y snap, T local). Test: tools/xform_test.sh.

## W1 Stage navigation and viewport helpers (2026-11-23)
- Code: `engine/stage/nav.rs` (camera maths, tested), `engine/stage/viewcube.rs` (orientation cube), `engine/stage/grid2d.rs` (2D grid, rulers, guides), `engine/stage/stage_keys.rs` (hotkeys, input-driven tests), `engine/stage/stage_overlay.rs` (tool palette, view cube, node crumbs, fly, hints), `engine/stage/stage_sync.rs` (sends view settings, selection and the `live` flag to the host).
- Controls (decision D1): hold right mouse = freelook + WASD fly, Q/E down/up, Shift fast, wheel changes fly speed; Alt+left orbit; Alt+right drag zoom; middle drag pan; wheel dolly (passes through the pivot); F frames the selection's bounds. Tools Q W E R, Y snap, Z local, hold Ctrl flips snap while dragging; Space + left drag pans; Alt + right click lists the nodes under the pointer; Ctrl+1 zooms the 2D view to 100%. Digits 1/3/7 front/right/top (Ctrl = opposite), 5 ortho; the corner view cube does the same by click. The buttons of the view are in the row above the scene (The screen, above). Camera: fly speed, smooth fly, preview light, one, two or four views, saved views (double-click renames). Show: grid, rulers (2D; off removes the guides), statistics, Gizmos, Play heat (drop a scene-tree node on Show to choose what it follows, else the player group), Language (off, pseudo-language, game languages). A selected Camera3D previews itself in a corner. egui cannot tell numpad digits from the digit row, so both do the same.
- Host additions (godot/host/*.gd): `view3` (ortho, shade, grid, gizmos, env, look), `select` (paths for the outline), `drop` (selection rests on the surface below, one undo step), `_process` draws the selection outline, light/camera/collider/audio/marker/path gizmos in 3D (lines built in C++ by `KilnTools.scene_lines`; scene tree by `KilnTools.tree`, surface snap by `KilnTools.surface_hit`) and collider/marker/camera gizmos in 2D (inner class `Gizmo2D`). The 3D floor grid is a shader plane with axes (red X, blue Z) that fades with distance.
- Scene cameras (QA-0068): the host has the editor flag but no edited scene root, so cameras in the scene act as game cameras. `_keep_view_camera` (each frame) stops a scene Camera2D being current; `_keep_view_camera3` (node_added) gives the 3D view back to Kiln's camera or the Look through one when a Camera3D enters. Keep both.
- Host C++ (`godot/patches/kiln/kiln_host.cpp`): frame-on-demand. After any command the host renders and copies 12 frames, then drops to 10 iterations a second and copies one frame a second. `live 1` (sent while a game plays) keeps it at 60. The Rust side only asks for `info` while the view is active, and repaints every 120 ms when idle instead of 16 ms. Frames go through shared memory with a seqlock (odd count while writing) and are written straight into a wgpu texture (`host/frame_tex.rs`). The host prints `KILN CHANGED <n>` after any call that is not in `READS` (kiln_host.gd); Forge re-reads info, the Tiles/Frames/Audio panel and history on it, with a 3 s safety poll. The engine is found by `platform::engine` (Ready, Stale or Missing; Stale engines are refused, stock-Godot jobs take `engine::any()`).
- Tests: `tools/stage_view_test.sh` (real engine, pixel checks, screenshots via KILN_STAGE_OUT), `cargo test --release --lib -- nav:: grid2d:: stage_keys::`.
- Not done: vertex snap, ruler snapping and moving existing guides, freelook inertia, camera preview in a corner window (look-through exists), the stats overlay, saving guides and bookmarks in the project.

## Build the engine from Godot 4.8 (verified 2026-11-23, beta 4)
`git init kiln-godot-src48 && git fetch --depth 1 origin b070e63b161aa816afac71dcfc9d60859d38f220 && git checkout FETCH_HEAD` (no tag yet), copy `godot/patches/kiln` into `platform/linuxbsd/`, `git apply godot/patches/linuxbsd.patch godot/patches/rd.patch` (both apply cleanly), then the same scons line as above (18 minutes on 18 cores). `KILN_GODOT_BUILD=<bin> ./install.sh` installs it. All four harness scripts pass on 4.8 beta 4 and on 4.7.

## W2 to W5 first pass: Stage chrome, Kinds, Library, play loop (2026-11-23)
- Code: `kinds.rs` (catalog, families from the generated `classes.txt` (`build.rs`, from Godot's doc XML), labels, presets), `kind_glyphs.rs` (Kiln stroke icons + the visibility eye), `add_part.rs` (Add a node), `library.rs` (Library tab, globs, thumbnails with a 3-per-frame decode budget, `+ Scene` menu), `traits_card.rs` (Place / Look / Behaviour cards, All traits, reset arrows from the host's `d` default), `stage_drop.rs` (drop at the cursor: ground ray in 3D, page position in 2D, then `set position`), `stage_cmds.rs` (what the one search lists for Forge, `SOURCE`, and runs; pause/step), `stage_sync.rs`.
- Host: `add_kind(parent, class, name, preset)` (presets `new:Class` make resources, new parts are placed where the camera looks, one undo step), `props` returns `d` (default text), `pause`, `step` (exactly one frame), `stats`, play and stop unpause.
- Keys: Ctrl+N new scene, Ctrl+Space Library, Shift+Space maximise the view, F7 pause, F8 step.
- Tests: `tools/stage_view_test.sh` now also covers add_kind, defaults, presets, undo, stats, pause, step and resume; unit tests in `kinds`, `library` (globs), `nav` (ground ray).

## Batch 3 and the start page (2026-11-23, late)
- Start and games: `gate.rs` (picking or creating the game; the old start page was removed 2026-11-30), `start.rs` (wizard window, next-step card and progress), `newgame.rs` (six templates, starter files, kit install, tests). The gate page shows while `Extras.start_open` or no game is chosen; the top bar button `name ▾` returns to it. Shot hooks: `KILN_ENGINE_SHOT_START=1`, `KILN_ENGINE_SHOT_STATION=<station>`.
- Stage: `docks.rs` (panels on `ui::dock::host`, View > Windows menu), `workspaces.rs`, `stage_prefs.rs` (kiln/stage.json: saved views, guides), `settings.rs` (global stage_settings.json: nav style, keys, fly speed; project engine features through `refs::ini_set`), `help.rs`, `welcome.rs`, `console.rs`, `stage_menu.rs` (viewport right-click), `special_cards.rs`, `extras.rs` (all the new Stage state in one struct).
- Game view: `game_view.rs` (dual capture pane, aspect fit, runtime pick/edit, pop-out viewport). Host: `dual`, `game_size`, `play_pick`, `play_set`, `play_xbegin/xdrag/xend`, `play_undo`; C++ writes the game frame to `<shm>.game` while the scene view keeps the first file.
- Editors: `dope_sheet.rs`, `poly_edit.rs` (Affine and edge maths in nav.rs), `state_editor.rs`. Host: `anim_keys_move/del/ease`, `poly_get/set`, `shape2d(_set)`, `sm*`, `bones`, `bone_set`, `material(_set)`, `anchors`, `env_preset`, `nav_bake`, `history`, `lock`, `meta`, `pseudoloc`, vertex and guide snap in `xdrag`, rect mode, autotile in `tile_paint`.
- Files: `refs.rs` (reference rewriting on rename, replace in files, ini editing, all unit-tested). `tools/stage_view_test.sh` now has about 60 checks across these calls.
- Gotcha: `pick` prefers mesh hits over point picks (a group origin no longer steals clicks).

## Scripts, variants, assets, profiler (2026-11-23, night)
- `scripts.rs`: templates (5 x 3 languages), `create_script`, `runtime_for`/`source_for` (a `.kn` has a generated `.gd` next to it that scenes attach), `script_entries` (hides generated files), the Add a script window, the Script card, the Attach menu, the Code station file list and welcome page. Dlg::NewScript has `template`; Acts `NewScript`, `FindUses`, `NewVariant`.
- `assets.rs`: import parameter tables and the Import card (edits the `.import` file with `ini_set`, then Reimport), `create_variant` (inherited scene text), `copy_into_project` for OS file drops.
- `profiler.rs`: `Prof` ring buffer, charts, watch expressions (`play_eval` through the host's Expression class). Host: `_api_open` instantiates inherited scenes with GEN_EDIT_STATE_MAIN_INHERITED, `props` returns `rp` (resource path), `tree` returns `f` (scene file of instanced parts), `stats` has process/physics time, orphans, video memory.
- Gotcha: attach the compiled `.gd`, open the `.kn`; never list generated `.gd` files.
- Game pane (2026-11-24): `game.blank_since` times the wait for the first `.game` frame; after 8 s it shows an out-of-date-engine/failed-scene hint. Needs an engine built from the current `godot/patches/kiln` (see [[Gotchas]]).

## E2E suite (2026-11-24)
`tests/unit/modules/engine/e2e/e2e.rs`, run with `tools/e2e.sh` (set KILN_E2E_DUMP=1 to also run the label dump helpers; egui_kittest drives the real Engine UI by widget label; a real engine process; no window). 152 tests (plus 11 in `e2e/lint.rs`) including the click fuzzer (: `KILN_MONKEY_SEED=3 KILN_MONKEY_ROUNDS=500 tools/e2e.sh e2e_monkey` for more seeds), about 3 minutes: start page, new 2D/3D project, Play from Home and Stage, game frame, Stop/Pause/Step, Restart and crash recovery, auto-import before Play, script output and reload, syntax errors, Ember compile on Play, keyboard (polling) and mouse input, scene change/reload, add part + Undo + Save, Code/Build/Project stations, install every package, Cast/Moments/Ledger, and both dogfood games (`~/Projects/KilnKeeper`, `~/Projects/EmberRun`) playing with no engine errors. Rules: custom-drawn widgets need `resp.widget_info(...)` or tests cannot see them; use `click_last` when a label exists twice (toolbar Save vs station Save). Headless content generation: `tests/unit/app/shell/dogfood/dogfood.rs` (`dogfood_keeper`, `dogfood_ember`).
Host changes of the same night: READY 2 protocol version, input via `Input.parse_input_event` while playing, async GPU readback, editor helpers on render layer 20, scripts reloaded before Play.
- Game input (2026-11-24 audit): the pane (`game_pane_id()`, fixed id) is a raw key owner: `tabs::raw_key_owner` makes `Shell::ui` and `popped_ui` consume no shortcut while it has focus; Esc and the pause/step keys stay Kiln's. `translate_keys` turns egui events into host `key kc unicode pressed mods physical` lines (mods bit 8 = echo); modifier keys come from the modifier state; `Game.down/mods_sent/buttons` are released by `game_release_all` on blur, Stop, station change, `Tab::hidden` and mode change (`game_input_guard`, wrapped around `ui_frame`). Mouse: `mouse x y buttons changed pressed wheel rx ry`, coordinates include the letterbox margin, host replies `KILN MOUSE n` (display server stores the mode: 1 hidden, 2 captured, 3 confined, 4 confined hidden). Tests: `tests/unit/app/shell/dogfood/input.rs` (needs KILN_GODOT built from godot/patches: `cp godot/patches/kiln/* godot-src/platform/linuxbsd/kiln/`, scons, `./install.sh`).

## Library folders, colours, icons and docks (2026-11-24)
- `library.rs`: `xf.x.lib_dir` is the open folder ("" = project). All files + empty search = browse that folder (folders first); a chip or a search lists matches in the folder and below. Tree sidebar (toggle "Folders"), crumbs (also drop targets), `Act::MoveFile(res_path, dir)` -> `move_file` (rename + .import/.uid sidecars + `refs::move_references`). `addons/` and `builds/` stay hidden.
- Folder look: `icons.rs` `FolderColors` (colours in `[folder_colors]`, Godot compatible; icons in `[kiln_folder_icons]`, `FOLDER_ICONS`, `auto_icon(name)`). Right-click a folder (tile or tree row) for the colour swatches and the icon grid.
- `docks.rs`: every tab is a panel of Kiln's dock host. `open_tool`, `tool_open`, `hide_tool` ask by tool (`Bottom`) and take effect when the docks are next drawn; `set_page` turns the Animate or Output dock to one of its pages. The layout is Kiln-wide (egui memory), not in the game.
- Tests: `e2e_library_shows_folders_moves_files_and_never_overlaps_text`, `folder_colours_and_icons_are_saved_in_the_project_and_come_back`, `shell::dogfood::e2e_no_text_overlaps_on_home_and_every_module`.


## Engine download (2026-11-26)
`src/modules/engine/host/engine_dl.rs`: when `<data>/engine/kiln-godot(.exe)` is missing, Forge shows a page that looks up the newest non-draft release of FractalStella/kiln-releases having the asset `kiln-engine-linux-x86_64.tar.gz`, shows its size, downloads it with progress, checks the sha256 digest GitHub reports, unpacks only flat files into `engine/` (path tricks are skipped, the engine must be in the archive) and sets the executable bit. `KILN_ENGINE_RELEASES_URL` points the lookup elsewhere (the unit test serves a local release page). Windows and macOS show "not built for this computer yet" because the display server patch (godot/patches/) is Linux-only. Make the asset with `tools/package_engine.sh`.

Export templates (`src/modules/engine/project/export.rs` `install_pack`): Kiln's own, built by `tools/build_templates.sh` and uploaded by `tools/release.sh` (with `--engine`) as `kiln-templates-desktop.zip` (Linux, Windows, `slim/` 2D players) `kiln-templates-web.zip` and `kiln-templates-android.zip`, each downloaded only when a game is first exported to it. A release rebuilds web and Android only when a changed patch can reach those games (not linuxbsd/windows/kiln/ only), or when neither pack is among the last 11 releases; otherwise Forge takes them from an earlier release. Found through `engine_dl::release_asset` like the engine, refused without GitHub's SHA256, unpacked into `<data>/engine/templates/` and linked into Godot's templates folder. The export window downloads the packs its targets need; the Build page has a button per pack. The slim 2D toggle in the Linux and Windows presets points `custom_template/release` at `<data>/engine/templates/slim/`.

## Added 2026-11-27 (whole-board sweep), by file in src/modules/engine
- arrange.rs: smart snap and pivot sync, Ctrl+1 zoom, snap steps window, ruler, plane handles. wiring.rs: signal method stubs.
- No script editor since 2026-12-21: scripts open in the Code module. script/code_link.rs: the talk with Code (answers its questions, breakpoints, undo of saved scripts, `open_text`, `change_script`); script/project_check.rs: checks and compiles every script for Play, Problems and Home. keymap.rs, main_screen.rs: rebindable shortcuts, 2D/3D/Game switcher (the centre screen switcher; the Game bar tab is gone, see the 2026-12-03 section).
- libx.rs: favorites, history, sort, duplicate, thumbnails. asset_lib.rs: community add-on browser. git_dock.rs: per-file git panel.
- projset_more.rs: shader globals, overrides, translation remaps. vshader.rs: visual shader graph and shader previews.
- stage/pick_tools.rs: the tools for the selected node. `Tool::of(class)` lists them per kind, `face` gives icon, name and tip, `why_not` greys one with the reason, `use_tool` does it; the menus are in pick_menus.rs. The row keeps `LEAST_ROOM` for them, so nothing moves with the selection. With several nodes only shared tools show, and `for_picked` sends one call through the host's `each` (one undo step). A new tool is a `Tool`, its face, and a call in godot/host/seltools.gd. The points of 2D shapes and paths are edited in poly_edit.rs (`PointTool`), those of 3D paths and obstacles are handles (`handles` with mode `curve` or `tilt`).
- tile_ed.rs: tile tools, 3D drag handles; tile_panel.rs: the Tiles tab (the sheet, what to paint with, the tile set's setup). The tools stand in the row above the scene (`Tool::Tile` in pick_tools.rs) while a TileMapLayer is selected.
- Animation (2026-12-24, on `ui::timeline`): dope_sheet.rs is the model and the state (`Clip`, `Track`, `Key`, `Dope`), anim_keys.rs the rows, the keys and the bar, anim_curves.rs the curves under them, anim_fields.rs a key's values and its menu, anim_panel.rs which player and animation show, and making the first one, anim_ed.rs tracks, libraries, onion skin, blend spaces and trees. An AnimationTree shows its states in the same tab; an AnimatedSprite2D brings its own Frames tab.
- core/audio_panel.rs: the buses, on `ui::mixer`. Every change is kept in the project's bus layout (`bus_save` once the pointer is up) and can be undone.
- debug_more.rs: network, video memory, audio meters, clicked control. live_sync.rs: pushes edits into the running game.
- addons.rs: add-on custom types, autoloads, editor scripts.
- Saving (2026-11-28): Ctrl+S saves the scene and every changed script; closing Kiln warns about unsaved engine work; Play imports in the background.

- 0.27.0: which game is open follows the Kiln project (gate.rs). No project: Forge points to the Kiln home.

## Panels (2026-11-29)
- dock_tabs.rs (six bottom tabs), console.rs (messages), problems.rs, library.rs + library_bar.rs, anim_panel.rs (toolbar, list, tracks, curves, picked key, easy start), frame_strip.rs, state_editor.rs.

## Changes from the 2026-11-29 sweeps

- Card 245: Forge listed first in Add a module.
- Card 247: One export flow: to Forge or to a file.
- Card 258: A new script from a node attaches to it.
- Card 261: Play controls moved to the middle.
- Card 262: Fixed the invalid UID warning.
- Card 271: The getting-started guide moves on past Play.
- Card 272: File previews and colours in Forge.
- Card 273: Choosing the editor that opens files.
- Card 274: Text files open in the code editor.
- Card 275: Files with a module open in that module.
- Card 276: Ctrl+click opens documentation.
- Card 277: Show references and similar editor actions.
- Card 278: Delete and keys work in the Files list.
- Card 279: Simpler Windows and Linux export.
- Card 280: Icons on Play, step and friends.
- Card 281: Clearer mark for C# versus GDScript games.
- F6: modules export on save, or say why not.
- F8 (partly at the time; finished 2026-11-30): export work off the screen thread.
- F9: Git history read in the background.
- G6: Forge data reports failed saves.
- G15: FBX and video reading in the background.
- Source: the owner's board cards of 2026-11-30. Lines from that list were not re-checked against the code; verify before relying on one.

- 2026-12-01: Library Rescan, Text Rescan events and Ledger Refresh removed: they follow the file watcher.

- 2026-12-02: node editor: Shift+drag select, Ctrl+G groups, double-click a line to bend it (see Architecture.md, Node editors).

- 2026-12-02: Forge review vs Godot/VS Code: aligned inspector grid, single resource field, inline error messages, browsable docs, 3 checker false alarms fixed.

## Forge chrome as of 2026-12-03 (replaces older layout notes above where they differ)
- Top bar (`engine.rs`): Forge home, menu bar, `Home | Scene | Story | Code` (workspaces::BAR_ORDER; Game and Animation are no longer tabs), then Play and Play scene (`menubar.rs` `transport` + `play_chip`; Stop/Pause/Step while playing). Playing switches to the Game station by itself; while playing and away from it a Game chip (next to Stop, Pause, Step) brings it back. Below 1250 px the chips are icon-only. Right side: language badge, Ship, Settings.
- Docks are called Parts (left), Traits (right, tabs Traits and Links) and the bottom panel (tabs Files, Animate, Tiles, Audio, Output with the error count, Changes), as in docs/design/redesign-modules/M-Forge.png.
- Centre: scene tabs (`view.rs` `scene_tabs`) with the new-scene `+` menu right after the last tab; the opened scene scrolls into view. Bottom panel defaults to about a third of the height.
- Scene view overlay (`stage_overlay.rs`): a floating tool rail on the left (wraps into columns when short; select, move, rotate, scale, rect, pan, list select, lock group, snap, ruler) and a centred pill at the top (view menu, arrange menu, camera menu, node-specific popups; its width is remembered from the previous frame). Rulers are opaque; gizmos, guides and the origin cross are clipped below the rulers. The engine is told the new view size only after it has been stable for 140 ms; meanwhile the last picture is stretched to fill.
- Wallpaper: dock panels, centre and top bar call `wallpaper::dim` (art at 30 percent, not removed); the view calls `wallpaper::exclude`.
- Files (`src/modules/engine/assets/library.rs`): backups and leftovers (.bak .tmp .orig .swp ~ Thumbs.db) never appear (`watch::is_leftover`); the `kiln` folder (except `kiln/editors`) and `.kdlg` files are hidden unless "Show Kiln's own files" is on. Folders colour themselves from their name (`icons.rs` `icon_color`, `auto_icon` names include dialogue, portraits, kiln, kiln_samples) and pass it down; a colour picked by hand wins. Right-click menus (node, file, folder) keep the everyday actions and put the rest under More: a new action goes there unless it is used all the time.
- Import settings pane (`src/modules/engine/assets/assets.rs` `param_row`): label above the control, full-width buttons, details panel 200 to 250 px.
- Game view (`game_view.rs`): a press and release arriving in one frame is delivered one frame apart (`Game.deferred`), so polling `is_action_just_pressed` code sees it.
- Git: projects keep `kiln/stage.json`, `kiln/builds.json`, `kiln/thumbs/`, `kiln/web/`, `kiln/played`, `.kiln_preview/`, `addons/`, `kiln_samples/` out of git (`newgame.rs` `KILN_IGNORED`, `keep_generated_out_of_git`, `tidy_git_once` when a git status is read, and on the first write of stage.json). Tracked copies are removed from the index (files stay).
- Plugin and settings: Game settings is one list at the side with search (`projset::Sub`, `hub::hub_list`, Packages in it too); its pages show a Restart the engine button after a change that needs it; after an export, Kiln asks to switch on an add-on the module relies on (`Module::kit`, e.g. the dialogue plugin for Story) when it is in the game but off.
- C# in Forge runs on [[Modules/Ide]].
- Files (2026-12-05): generated `.gd` fold under their `.kn` (`library.rs` `nest_generated`, arrow on the `.kn`, `LibState.gen_open`). Dropping a scene-tree node on an exported node field fills it (`traits_card.rs` `takes_node`, used by every inspector row). The tree row sets one payload, `NodeDrop` (with `from`, the real path); it used to set a second plain-string payload that replaced it, so no field or editor drop ever saw a node. Reparenting in the tree reads `NodeDrop.from`.
- Add a node (`add_part.rs` `Picker`, a `ui::dialog`): pages by purpose (`kinds::GROUPS`, the kinds that fit the scene first), Often used, From add-ons and All nodes (Godot's class tree from the host's `classes` call; its first abstract level starts open). The search covers plain names, one-liners and every Godot class name, and chooses the best match, so Enter adds it. The one line of a class without a kind comes from the Godot reference (`ember::docs`).

## Moved from Developer notes (to sort when this note is rewritten)
- Games run in their own engine process and always attach the debugger: about 12% slower on script-heavy games. Debug menu > Run without the debugger turns it off, which also turns off the live inspector, breakpoints and profiler numbers.

- Forge new-game form (QA-0010..0012, 2026-12-10): newgame::clean_name turns dots, slashes and other odd characters into "-" (not a blank); "Goes in Folder/Name" has no spaces around the slash; the "Esc closes" caption is a close cross (Esc still works); the bring-in hint says where the folder will be moved (the project's folder name, full path on hover).

- Forge log 2026-12-10 (QA-0013/14): the new-game button says "Create" (plus icon comes from the label, before the word, in every module); "Bring in a Godot game you have…" is "Import from Godot" with the detail in its tooltip; Forge's "Open Godot game", "Send this game's improvements back…" and "Get the latest version…" buttons are short with tooltips.
- Gizmos from game scripts (2026-12-11): a `@tool` script with `func _kiln_gizmo(gizmo)` draws in the Stage with `gizmo.line(a, b, color)`, `gizmo.circle(center, radius, color)`, `gizmo.box(from, to, color)` (Vector2 or Vector3, the node's own space; `gizmo.selected`), under the Gizmos switch (godot/host/lines.gd). Debug lines in the running game: `KilnDebug.line(from, to, color, seconds)` / `line_2d`, shown with Run debug options > Visible debug lines.
- 2026-12-11 (QA-0019, QA-0020; written in after the review of PRs #27 and #28): while a project is opening and the host does not exist yet, Forge's Forge page shows the loader instead of an empty page (forge.rs). When the host script fails to load (`play.rs` `host_script_failed`), Kiln no longer blames the graphics: no OpenGL fallback and no simpler renderer; the error toast names the script and carries the engine log (`notify_detail`), shown in full on the Messages page.
- 2026-12-12 (QA-0098, 0099, 0100, 0101, 0103, 0107, 0108, 0115): new game name starts as the project folder's name; no close cross on the new game form (Esc still closes); Scene/Code chips 28 px tall like Play; the version chip moves to the far right of the top bar, after Help and away from Git; "New folder inside…" tops the folder menu (the duplicate in the file menu is gone); the kiln folder's README and project.godot never show in Files; the inspector's node title is plain text (the duplicate node dropdown is gone); the scene tree keeps room for the lock and visibility icons so they no longer jump on hover.
- Inspector layout rule: nothing moves while the user edits, nor after: a changed value keeps its place. `properties_page` runs the rows through `inspector_pages::hold_rows` while `inspector_pages::editing` is true (a press that started in the panel, any drag, keyboard focus in the panel, or any open popup), so rows the engine adds or drops wait until the edit ends. The reset arrow takes its room from the name, never from the value.
