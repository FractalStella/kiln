# Gaps already closed (moved from [[Gaps]] on 2026-11-30)

## Lint parity with Godot

- [x] 2026-11-26 With an engine running, script problems, completion, call hints, hover information and go to definition come from Godot's own analyzer (`KilnLint`); positions are Godot's; 496 of 496 of Godot's own test scripts identical (`tools/engine_lint_conformance.py`, also `KILN_VERIFY_LINT=1 ./install.sh`); end-to-end tests in e2e/lint.rs. Never used with a real mouse in the Problems panel or editor
- [x] 2026-11-26 The engine's answer is kept while typing (no flicker), the Problems tab says who checked and offers Ignore, project warning settings reach the running engine, the project check only resends what changed, Ember in the GDScript style is checked directly, Kiln's language server uses an engine worker for files inside a project
- [x] 2026-11-26 Unsafe member access no longer shown by default (Godot ignores it by default); level, ignore and directory rules come from the project

## Generated scripts and lint

- [x] 2026-11-26 kiln_fx.gd lint warnings ("Node has no member") fixed in the generator, with a regression test on real class data
- [x] kiln_fx.gd files already written into projects (for example YfeUsriMciaE rigs Ichigoko and MonsterCock) keep the old script and its 8 warnings until the rig is exported or imported again; there is no automatic refresh Closed 2026-11-30: Done. `refresh_fx_scripts` (src/export.rs:386) runs when a project opens (src/workspace.rs:94). Test at export.rs:897.
- [x] Ember lint has no type narrowing after `if x is T:` (or `and`), so the common GDScript idiom `if n is Node3D: n.transform` on a `Node`-typed value still warns in user scripts; Godot itself only reports this with UNSAFE_* warnings, which are off by default Closed 2026-11-30: Done. `narrow` in src/ember/types.rs:55. Test at types.rs:142.

## R1 Projects (ProjMan port): left out

- [x] 2026-11-23 Merge / rebase / conflict UI (Git tools > Merge; pull now merges and reports conflicts) [untested by hand]
- [x] 2026-11-23 SSH remotes (ssh-agent, then ~/.ssh ed25519/ecdsa/rsa keys without passphrase) [untested against a real server; passphrase-protected keys not supported]
- [x] 2026-11-23 Per-file staging, diff viewer, discard, stash, amend, revert, tags, branch delete/rename (vcs.rs, tested on temp repos)
- [x] 2026-11-23 Create issue/PR, comment, review, close (request building unit-tested; never sent to GitHub)
- [x] 2026-11-23 .gitignore (Godot, Rust, Python, Node, Unity, Web) and licence (MIT, CC0, Proprietary) templates; not offered in the New project form yet
- [x] 2026-11-23 steamcmd download button (Git tools > Setup); the Release page upload still looks for steamcmd on PATH [untested]

## R2 Engine host: left out

- [x] 2026-11-23 A game that calls change_scene no longer escapes the Play view (Play uses the real root scene, autoloads reload per Play)
- [x] Switching project needs an engine restart (by design) Closed 2026-11-30: Not a task. The line itself says "by design".
- [x] 2026-11-23 Crash recovery: host auto-restarts up to 3 times with backoff and reopens the scene (R8)

## R3 Editor panels: left out

- [x] 3D: mesh/material editor, VisualShader and shader graph editors, skeleton/bones, light/probe baking, preview lights/sun toggles, camera preview, multi-view, GridMap, CSG, navigation Closed 2026-11-30: All listed tools exist. Material card, vshader.rs, bones, `_api_bake` (lightmap, voxel, occluder, CSG; kiln_host.gd:4575), preview sun (stage_overlay.rs:186), camera preview (stage_cmds.rs:49), four views, gm_paint.rs, navigation bake.
- [x] Animation: AnimationTree/state machine, easing/curve editor, method/audio/bezier tracks, onion skin, copy keys (only value-track keys) Closed 2026-11-30: State machine (state_editor.rs), blend spaces and trees (anim_ed.rs:253), curve and bezier editing (anim_panel.rs:622), method, bezier and sound tracks (anim_ed.rs:4), onion skin (`_api_onion`), key duplicate.
- [x] 2026-11-23 Script editor: syntax highlighting, autocomplete, lint, go-to-definition, find/replace, breakpoints, stepping done in R4. Left: documentation browser/help
- [x] Editor settings, themes, shortcut editor, layouts, command palette inside the engine Closed 2026-11-30: editor_prefs.rs (settings, scale, shortcuts), docking.rs layouts, Ctrl+K commands (stage_cmds.rs). Colour themes are left out to keep Kiln's look.
- [x] Look: heat = state, Fire gauge, sci-fi HUD (design direction) not applied to the Engine tab yet Closed 2026-11-30: Heat and the Fire gauge are in the Forge tab (forge.rs, home.rs:225, Gaps W4 line). The sci-fi HUD clashes with the later "keep Kiln's look" rule.

## R4 Language + IDE: left out

- [x] 2026-11-23 Per-file staging, diff, discard, branches, merge: Projects > Git tools (R9)

## R5 General kits: left out

- [x] 2026-11-23 Fire store packaging (zip, itch, Steam files + upload, uncensored patch, per-language builds, changelog, history) done in R7/R16. Left: tier gating at run time, references to removed files are not rewritten
- [x] Flow: Story (.kdlg) integration is a one-way "play this dialogue" command; no shared variables between Story and KilnSave except through function callbacks; no flow graph overview of events/moments Closed 2026-11-30: `share_vars` in assets/kit/events.gd:417. G9 line: variables are shared with the save and the Story map links events, moments and dialogues.

## Audit 2026-11-23: found missing ([[EngineAudit]], all closed by packages in [[Instructions]])

- [x] W1 Viewport habits: RMB-held freelook + WASD fly, Alt+LMB orbit, MMB pan, Q/W/E/R/T tool keys (1-4 remap must be reverted), ortho toggle + view cube + numpad views, shading modes, 3D floor grid + 2D grid/rulers/guides, 3D selection outline, vertex snap, drop to floor, camera bookmarks, camera latency measurement and idle repaint (currently a constant 16 ms repaint) Closed 2026-11-30: Built. See the later W1 `[~]` line: nav.rs, viewcube.rs, grid2d.rs, stage_keys.rs, gizmo_live.rs. Repaint is adaptive (ClunkAudit P1-8). Hand test is line 7.
- [x] 2026-11-25 Stage feedback items from the handoff are built (fly, view_mode, Library tab/search, New scene menu are all in use; W1/W2 lines above). Only hand-testing is open.

## Direction change: a general engine (owner, 2026-11-23 evening)

- [x] 2026-11-23 Start page: New project = 2D, 3D or Empty (one scene, nothing installed, unit-tested), Projects list, Open a folder. No genre templates, no workflow pipeline.
- [x] 2026-11-23 Rail is Home, Stage, Code, Play, Build, Project. Cast, Moments, Flow and Ledger appear only when the Content package (kit `hub`) is installed; the Library's Cast and Moments chips likewise. Home shows scenes, code problems, build profiles, packages, recent scenes and files changed since the last build.
- [x] 2026-11-23 Systems became Project: Project settings and Packages first; Gacha, Online, Translations and Achievements pages appear only for installed packages. Module wording, guide and tab help rewritten.
- [x] 2026-11-23 Scripts (owner: "cannot add scripts to things, Ember is not an option"): the Script card at the top of Traits (New script with Ember C#-style as the default, Ember GDScript-style or GDScript, five templates; Attach existing; Edit; Detach), `+ Add` menu in Traits, `+ New > Script` in the Library, Add a script in the part's right-click menu, Ctrl+K commands, a Scripts list in the Code station with language badges and a write-your-first-script page. Every template compiles in all three languages (unit-tested); attaching, detaching and the script path are checked in the real engine.
- [x] 2026-11-23 Scene variants (inherited scenes): Library > New variant of this scene; variants open as inherited, keep inheriting when saved (engine-tested); instanced parts have "Open the scene this comes from".
- [x] 2026-11-23 Asset pipeline: import settings card for pictures, models and sounds (keys verified against the engine's own .import files), Apply reimports, files dropped from the OS are copied into assets/ and imported, "Find where it is used" for any file or script.
- [x] 2026-11-23 Profiler tab (frame time, draw calls, parts running, memory, plus orphans and video memory) and watch expressions evaluated on a picked running part; play-mode debugger already had breakpoints, stepping, remote tree and editable values.

## Roadmap steps not started

- [x] 2026-11-23 Editions: Cargo feature `kiln` (no engine, 28 MB vs 43 MB; `./install.sh --kiln`; renamed from `studio` on 2026-11-25 so Kiln = modules only and Kiln Studio = with the engine, `tools/package.sh studio`), project format 2 (manifest.json, older files load, newer ones warn). Left: Studio users cannot yet download the engine as an add-on from inside Kiln

## Done (move finished items here with a date)

- [x] 2026-11-23 R7 core: KilnVN, KilnI18n, KilnCensor, KilnScenePlayer, KilnGacha, KilnOnline kits (53 in-engine checks + online client against the real server), Kiln server (--serve: accounts, cloud saves, rooms), Hub tabs Gacha/Online/Text, Fire ship step (zip, itch, Steam files, patch, changelog, per-language, history)
- [x] 2026-11-23 R6 core: character creator in Pose (Look tab, outfits, hair, save/load .kchar), skinned GLB + VRM 1.0 export (engine-verified), FBX import through the engine (no Blender), VRM reading, Model sculpt mesh tool + extrude individually + cylinder/sphere UV (see R6 left out)
- [x] 2026-11-23 R5 core: Kiln Kit (saves/settings/state, dialogue UI, events interpreter + event node, maps/player/warp/spawn, hub/gallery), Kits & Hub window (kit installer, cast, moments, ledger, fire profiles, event editor), Play runs the real current scene (see R5 left out)
- [x] 2026-11-23 R4 core: Ember language (two syntaxes, compile to GDScript, convert, format), lint, IntelliSense, hover, go to definition/references/rename, Problems, outline, find/replace/in files, breakpoints + call stack + variables + stepping over the real Godot debugger protocol, source control tab (see R4 left out)
- [x] 2026-11-23 R1 core: list, git, GitHub token, clone/pull/push, branches, issues, tasks, builds, itch, zip, Steam files, changelog, templates (untested by hand)
- [x] 2026-11-23 R2 core: windowless Godot host, frames in Kiln, input, play
- [x] 2026-11-23 R3 core: scene tree, inspector, viewports + move gizmo, files, scripts, output, animation, debugger, settings
- [x] 2026-11-24 Redesign first pass shipped: workspaces, content drawer, asset-bound editors, quick open, shelf/collections, budget (Plans/Redesign.md Status). Not built on purpose: Rewind, share link. Open: type-scale/token rework, live game reload while editing an asset, collections with their own manifest.
- [x] 2026-11-25 (passes again, both ctrl+s tests green) FAILING: `shell::dogfood::input::e2e_shell_ctrl_s_saves_a_script_in_the_code_editor` (agent test): Ctrl+S in the Code editor inside the Shell does not write the file since the merge of the lanes + one-bar nav; passed in the agent's branch before the merge. Not diagnosed. Also flaky once: `e2e_shell_ctrl_s_saves_the_open_scene_in_the_engine`.
- [x] 2026-11-25 Checked against the code: export presets editor (presets_ed.rs: features, filters, icons, per-platform options), profiler graphs, importer defaults and glTF import options (assets.rs) and the bottom dock resize test all exist. Left from that plan: SVG preview in settings pickers, hot/live dots next to workspace tabs.

## Game in its own process (2026-11-24)

- [x] 2026-11-25 Remote scene tree, property inspector and live property edits of the running game work in process mode through Godot's own debugger (the game always connects; the editor engine no longer takes the connection). Test e2e_running_game_tree_and_properties_can_be_inspected_and_edited. Select mode in the Game view uses Godot's own runtime node selection (click a part, see it outlined, its path and properties appear; test e2e_select_mode_picks_a_part_in_the_running_game). Move/Rotate/Scale in the Game view now work in process mode too (2026-11-25, runtime_xform.rs: pick a part with Select, then drag in Move/Rotate/Scale; sets position/rotation/scale through the debugger, Undo edit restores; test e2e_move_tool_drags_a_part_of_the_running_game_and_undo_puts_it_back). Left: the drag ignores the game's Camera2D and parent transforms (the delta is in game pixels), 2D/Control parts only (3D parts do nothing), no gizmo handles drawn in the Game view, never dragged with a real mouse.
- [x] 2026-11-25 Hot reload of scripts in a running game works in process mode (host command `greload`, test e2e_running_game_picks_up_a_saved_script_without_restarting). Scenes and assets still need Play again.
- [x] texgen caustic seam test fails on the cloud container GPU (edge 33.1 vs inner 9.5, same with constants cells=6/sharp=0.16 and with only the first Voronoi layer; 625/626 unit tests pass there). Voronoi wrap code looks correct and the 13 other tile checks pass; likely GPU/driver specific, unconfirmed. Re-run `cargo test --release --lib noise_and_patterns_tile_seamlessly` on the home GPU. Closed 2026-11-30: The test is not ignored (src/texgen/tests.rs:52). The log of 2026-11-28 has 853/853 passing on the home PC, later 987.

## Genre study 2026-11-25 ([[GenreStudy]]: ten popular adult games checked against Kiln)

- [x] 2026-11-26 Release not cut: engine merged to master and the site deployed, but no tag, no GitHub release, Cargo version still 0.21.0, so the site download buttons give 0.21.0 and the Engine section says it arrives in the next release. Do the checklist in Plans/Release.md when releasing. Closed 2026-11-30: Releases were cut after this (0.25.8, 0.26.x, 0.27.x, 0.29.x; Log/2026-11.md).
- [x] 2026-11-26 One undo across scene edits, script saves, file moves/renames/creates/deletes (history.rs, host undo_n/redo_n, e2e_one_undo_walks_back_through_scene_edits_scripts_and_files). Left: project/import settings, saved assets, typing inside an unsaved code buffer.
- [x] 2026-11-27 superseded by the Windows engine entry above (port written, unverified)
- [x] 2026-11-26 Ember parser vs Godot's own conformance scripts (godot-src/modules/gdscript/tests/scripts, GDTEST_OK files, `KILN_CORPUS=<dirs> cargo test --lib probe_corpus -- --ignored --nocapture`): 51 of 314 valid scripts still show a syntax error in Kiln: match patterns (var binds, array/dict patterns, `when` guards), `@abstract`, variadic `...args`, number separators in odd places, `var x: = v`, unicode identifiers, `class A: pass` on one line, `extends "x.gd".Inner`. None occur in the 11 real projects. Godot's own check is what gates Play, so these only show red marks in the editor. Closed 2026-11-30: Old measurement. Line 17 replaces it (11 of 337 false errors). The remaining work is counted there.
- [x] 2026-11-26 This machine's NVIDIA kernel module and user library mismatch (`nvidia-smi`: Driver/library version mismatch), so Vulkan finds no GPU: the engine host cannot start, every e2e test times out at "engine host ready" and `texgen::tests::noise_and_patterns_tile_seamlessly` fails. A reboot (or reloading the nvidia modules) is needed before any GPU test can be trusted. Closed 2026-11-30: Machine state of one day. Full engine runs passed afterwards (Gaps 305, 0.29.0 log).

## 2026-11-27 Godot parity sweep (tracked on the Kiln board)

- [x] The full list lives on the owner's board (~/Documents/Kiln/KilnBoard.kboard, 40 open cards, each with CHECKED/WORKED notes). Not built yet: Visual Shader editor, Network Profiler, EditorPlugin support, AnimationTree blend spaces, TileSet atlas editor, per-file import presets, code folding and multiple carets, Editor Settings window, C# (tentative, owner unsure). Closed 2026-11-30: The list is built: vshader.rs, network page (debug_more.rs:7), AnimationTree blends (anim_ed.rs:253), tile_ed.rs, import presets (assets.rs:84), folds and carets (code_extras.rs:8), editor_prefs.rs, C#. Add-on limits are line 249.
- [x] Everything built in this sweep was compiled and, where possible, run headlessly (tools/engine_harness.py); none of it was used in the real GUI. Unit tests written but not run: pot.rs, find_replace.rs. Closed 2026-11-30: Both test modules exist (pot.rs:147, find_replace.rs:163). Later full unit runs passed.
- [x] 2026-11-27 Interactive side views: clicking a small view swaps it in as the main view (view.rs pick_quad_view, host quad_view/quad_persp). Not seen in the GUI.

## 2026-11-27 Whole-board sweep (all cards, not released yet)

- [x] Launch page redesign (KLN-1): design H3 built 2026-11-28.
- [x] KLN-91 2026-11-28: the 31 old test failures were the egui TexturesDelta check (tests dropped texture updates) and a brush seed overflow. Text overlap and view key tests run again.
- [x] KLN-91 2026-11-28: with free graphics memory all 853 tests pass. The other ignored tests were not run (home click test and text overlap check were: both pass).

## 2026-11-28 Solidness pass (partial: engine saving and Play only, from reading code)

- [x] Engine crash loses unsaved scene edits (board card).
- [x] Ctrl+W and scene tab switching save without asking (board card).
- [x] Play's script check still runs on the UI thread, first 12 changed files only (board card).
- [x] Not audited: other modules, undo, import settings, export. Closed 2026-11-30: Replaced by the "Full audit", Overnight audit and AimCheck F1-F21 (undo across modules).

## 2026-11-28 Full audit

- [x] Windows 0.26.1 built on Linux with llvm-mingw (no D3D12, no screen reader support in the engine). Never run on real Windows; only the engine was started headless in Wine (--version). Closed 2026-11-30: Out of date. A friend ran the Windows build (KLN-99). D3D12 and screen reader are build limits. Real Windows checks stay on lines 298 and 401.
- [x] Five engine UI checks fail on 0.26.0 code too (and passed it once): content_package, double_click_a_picture, class_reference_search, inspector_widgets_never_run_past, middle_click_closes (board card). Closed 2026-11-30: Fixed as KLN-96: all five pass (Plans/QA-2026-11-28.md).
- [x] Web export check fails with an export configuration error (board card). Closed 2026-11-30: Fixed as KLN-97: web export passes. Template download is line 27.
- [x] 7 buttons without accessible names (studio, brushes), 2 px right panel overflow in Model and Level (board card). Closed 2026-11-30: Fixed as KLN-98: 0 unnamed widgets and 2 px overflow gone. The four older overflows are lines 302 and 354.
- [x] Stress test covers every tool except the engine; it needs KILN_MONKEY_NO_WINDOWS=1 because test windows cannot be created. Closed 2026-11-30: The engine has its own random-click test: `e2e_monkey_clicks_visible_controls_without_crashing` (src/tabs/engine/e2e.rs:456).

## 0.27.0: patterns, examples, C#

- [x] No example for Forge, Team, Jams, Projects or Settings: they have no file type of their own. Forge has starter templates. Closed 2026-11-30: Not a gap. These modules have no file type. Forge has starter templates.
- [x] C#: Windows C# engine (0.27.1). Passes under Wine.
- [x] C#: first export downloads Microsoft's runtime packs (about 55 MB) from nuget.org. Closed 2026-11-30: A fact about first export, not a task.

## Saving into projects (0.28.0)

- [x] The last folder used per module is forgotten when Kiln closes. Closed 2026-11-30: Done. The last folder is loaded from and saved to a memory file (src/tabs/fd/place.rs:27-37).
- [x] Random background: built-in pictures only, not your own pictures. Closed 2026-11-30: Done. "Add your own pictures" can join the random pool (src/tabs/customize.rs:151).
- [x] The last folder used per module is now remembered after Kiln closes.
- [x] Forge: the View button no longer covers the 2D ruler label.

## Panel redesign (2026-11-29)

- [x] States map does not light the state that is playing. Closed 2026-11-30: Done. The running state is lit (state_editor.rs:136; `now` from kiln_host.gd:5258). It follows the tree being viewed.
- [x] Library "Add to scene" is not offered for sounds or scripts. Closed 2026-11-30: Done. Sounds have "Add to scene" (library_bar.rs:223). Scripts have "Attach to node" (library_bar.rs:227).
- [x] Node tree rows have no screen-reader name. Closed 2026-11-30: Done. Tree rows set `widget_info` with name and kind (src/tabs/engine/panels.rs:217).

## Texture numbers (2026-11-29)

- [x] Several modules open: the opened file's clashing pictures now get new numbers before any module loads it (shell/renumber.rs).

## Overnight audit (2026-11-29)

- [x] Engine stuck on "Starting…": Kiln now restarts an engine that is silent for 60 s without being ready (3 tries, then Try again).

## Work stays in its project (2026-11-29)

- [x] Autosaves made before this change have no project recorded and recover into the open project. Closed 2026-11-30: Only affects old autosaves. They carry no project to restore, so nothing can be built.

## 0.29.0

- [x] Pressing / on a Board froze Kiln.

## Pen and tests (2026-11-29)

- [x] tools/test.sh is Linux only; its full run was done once with all passing. Closed 2026-11-30: Full Linux runs passed again later (1015, Gaps 421). Windows has tools/test_windows.sh.
- [x] Pen, Ctrl+K and project path fixes released in 0.29.1.

## QA cards 238-290 (2026-11-29)

- [x] Game files in git: owner chose C, with B as a project setting.
- [x] Colour pass (282): files, module groups, badge, tab groups, widgets, module colour on headings and top bars. Buttons and warnings not reviewed (AimCheck F16). Closed 2026-11-30: Colour pass finished today. WARN, SUCCESS, DANGER and ACTION_FILL in theme.rs:378-381; `main_button` at theme.rs:395. Taste check is line 399.
- [x] Arrange modules reorders within a group only (257). Closed 2026-11-30: Done. Modules can move to another group (`Reshelve`, shell.rs:1110) and groups can move (`MoveGroup`).
- [x] Ligature switch affects Story only (242). Closed 2026-11-30: Done. App-wide switch (wallpaper.rs:77, theme.rs:49, customize.rs:36).

## AimCheck F1 to F21 (2026-11-29)

- [x] F3: Audio Studio has no undo (sounds live in a shared bank; delete asks first). Undo test covers 14 modules. Closed 2026-11-30: Done. Audio Studio has undo that includes bank sounds (studio.rs:31-93, 643).
- [x] F11: Delete and F2 added to Notes, Playtest, Particles, Sound FX and Team lists. Other lists not checked. Closed 2026-11-30: Done. Shared `list_keys`, `esc`, `rename_key`, `delete_here` (theme.rs:532-546), used in about 20 files.
- [x] F16: only delete buttons unified. Main action, warning and success looks not reviewed. Closed 2026-11-30: Done today with line 393 (theme.rs:378-395). Taste check is line 399.

## Used-module marking and second hunt (2026-11-29)

- [x] Dimming seen only in headless screenshots, not tried by hand. "Used" means a saved file in the project folder (Forge: a game in it). Hovering a dimmed module brings it to full brightness. Closed 2026-11-30: Obsolete. Dimming was replaced by the "In this project" row (Now.md).
- [x] The tab bar, Ctrl+K and the add-module window do not dim unused modules. Closed 2026-11-30: Obsolete for the same reason.
- [x] AimCheck2 G fixes done (see below).
- [x] Linux full run and Windows tests under Wine (1010) pass after the dimming change.

## AimCheck2 G fixes and "In this project" row (2026-11-29)

- [x] G10: export windows still differ. UI and Level say "Export to Forge". Closed 2026-11-30: Done today. Export windows use `theme::export_window` (theme.rs:391). No "Export to Forge" text is left in src. Music, Rig and Assets keep their own windows.

- [x] 2026-11-30 Blender scripts for Windows releases and self-updates: `blender/` folder is not delivered by the Windows installer, the self-updater or the CI release -> closed 2026-11-30: kiln-blender-scripts.zip is fetched by the updater and Windows setup; CI attaches it
- [x] 2026-11-24 Home wall: arrow-key navigation between bricks (Tab reaches each brick through its accessible label; arrows do not move), drag to reorder bricks or groups, per-module pin/favourite. Not hand-tested with a real mouse (screenshots and kittest only). -> closed 2026-11-30: Down from search enters the wall, arrows move
- [x] Embedded editors ("saves first" tabs) are not part of the close warning check. -> closed 2026-11-30: already in the code (Engine::unsaved_work counts embedded editors)
- [x] Opening and importing files still starts where the system decides. -> closed 2026-11-30: open and import now start in the project
- [x] Kind guesses come from the module and file type; no way yet to add a kind of your own (type a folder instead). -> closed 2026-11-30: own kinds can be added in Project settings > Folders
- [x] Output message times show when a line was last printed, so a folded repeat shows its latest time. -> closed 2026-11-30: already in the code (a folded row shows its first time)
- [x] Packaged releases may not include tools/blender (install.sh / install.ps1 copy it). -> closed 2026-11-30: see the release zip
- [x] The old Python ProjMan is still installed (retire after hand-testing) -> closed 2026-11-30: retired, moved to ~/Documents/Retired/projman-2026-11-30
- [x] Add-ons (KLN-50): docks, inspector extensions, importers, gizmos and main screens cannot run (no full editor). Only custom types, autoloads and editor scripts. Editor script changes are not undoable. -> closed 2026-11-30: owner: unsupported parts are dropped; not planned. Custom types, autoloads and editor scripts stay
- [x] C#: the "Download C#" button needs kiln-csharp-linux-x86_64.tar.gz on the releases page (not uploaded until the owner agrees); "Install from a file" works. -> closed 2026-11-30: both C# archives are on release v0.29.2 (checked with gh)
- [x] G18: waiting for the owner (team per project or shared). -> closed 2026-11-30: already built: Team tab can give a project its own team
- [x] G3: a sample counts as untouched only while it matches the built-in one exactly. -> closed 2026-11-30: owner: keep the rule
- [x] Old bpy converter scripts are still inside the binary (owner decision pending). -> closed 2026-11-30: no "import bpy" left in src or assets
- [x] 2026-11-30 refactor: no tests run (new ones: History, zoom_about, tab table) -> closed 2026-11-30: full run 2026-11-30: 1201 unit and 151 window/engine tests passed
- [x] `e2e_content_package_cast_moments_ledger` fails on the commit before the lint work as well (checked with the old installed engine): after installing the Content package the Cast station shows no "+ Character" button; needs a look at what the Content package install does now -> closed 2026-11-30: full run 2026-11-30 passed; each engine test now runs in its own process (the old one-process order was not retried)
- [x] `e2e_one_undo_walks_back_through_scene_edits_scripts_and_files` (engine still "Starting…" when the test clicked) and `e2e_play_and_stop_many_times_leaves_no_engine_processes_behind` (2 child processes counted after the cycles) failed once in the long full run and passed alone twice in a row; they are timing-sensitive (engine start time, child processes not yet reaped) -> closed 2026-11-30: full run 2026-11-30 passed; each engine test now runs in its own process (the old one-process order was not retried)
- [x] Test notes 2026-11-25: in the full single-threaded ignored run, e2e_running_game_tree_and_properties_can_be_inspected_and_edited, e2e_saving_a_scene_keeps_script_exports_including_node_paths and e2e_library_send_to_game_button_writes_every_module_asset_into_the_game failed once and passed alone (order or load dependent, cause not found). panel_overflow still reports the Customize left panel 12 px too wide; monkey still has its harness-only popped-window crash; dump_presets and dump_sample_project are generators that need an environment variable, not tests. -> closed 2026-11-30: full run 2026-11-30 passed; each engine test now runs in its own process (the old one-process order was not retried)
- [x] Test note 2026-11-25: e2e_games_can_save_and_load_user_data_and_use_threads_timers_and_tweens timed out once in the full e2e run and passed alone (same kind of timing flake as the three listed above) -> closed 2026-11-30: full run 2026-11-30 passed; each engine test now runs in its own process (the old one-process order was not retried)
- [x] Test note 2026-11-26: full single-threaded e2e run 104 pass, 1 fail: e2e_play_and_stop_many_times_leaves_no_engine_processes_behind counted 2 leftover engine children after the preceding tests; passes alone (28 s). Same family as the earlier ordering flakes. Library chips are now forge_ui::tab_chip (e2e library tests pass). -> closed 2026-11-30: full run 2026-11-30 passed; each engine test now runs in its own process (the old one-process order was not retried)
- [x] e2e_input_three_actions_by_keyboard_only failed once in a full run, then passed 6 times. -> closed 2026-11-30: passed in the 2026-11-30 unit run; turns are now taken
- [x] Full windowless engine run (2026-11-28): 129 pass; e2e_2d_gizmos_for_lights_rays_paths_and_notifiers and e2e_play_and_stop_many_times failed in the long run and passed 3/3 alone. Cause not found. -> closed 2026-11-30: full run 2026-11-30 passed; each engine test now runs in its own process (the old one-process order was not retried)
- [x] Four older panel overflows remain in sample content (Story left, Jams right, Scenes both). -> closed 2026-11-30: panel_overflow passed 2026-11-30
- [x] panel_overflow still reports Story (left, 6 px) and Jams (right, 4 px) with sample content; nothing visibly cut in screenshots. -> closed 2026-11-30: panel_overflow passed 2026-11-30
- [x] Cleanup: full test suite not run after dead-code removal and cargo fix; the test that creates `./\\` junk is not fixed. -> closed 2026-11-30: full run passed 2026-11-30; no junk file left in the project folder
- [x] Housekeeping pass 2 (2026-11-30) is compile-checked only: no tests run, including the new tests/unit/util/tests.rs. (Split-build module crates all compile again.) -> closed 2026-11-30: full run passed 2026-11-30
- [x] Button centring and even tab rows: run tools/test.sh full before publishing (layout tests may need new numbers). -> closed 2026-11-30: full run passed 2026-11-30
- [x] F8: Model and Level bundles are still built on the screen thread. Closed 2026-11-30: ForgeFile::set builds them on the export worker. Compiles; test written, not run.
- [x] F6: Rig, Pose and Cut do not export on save (a one-time message says so). Closed 2026-11-30: Rig and Cut already did; Pose now writes its current scene picture into the game on save. Compiles; test written, not run.
- [x] G10 Puzzle/board kit: built and installable from the Hub (KilnPuzzle). Kit tests written but NOT run (2026-11-30: engine run blocked by the permission check). Run: KILN_GODOT=<engine> tools/kit_test.sh. Closed 2026-11-30: Built, installable from the Hub; kit tests pass in the headless engine. Not played by hand.
- [x] Rig empty screen boxes line up. Closed 2026-11-30 (checked by off-screen render).
- [x] Pose does not export on save (Rig and Cut do). Closed 2026-11-30: Pose exports its scene picture on save (2026-11-30).
- [x] No in-app Blender download with hash check; the button opens the official page. Closed 2026-11-30: In-app download with a pinned version and checksum built (src/blender/get.rs). Running it from inside Kiln is still unverified (see the other Blender lines).
- [x] ember::csharp_check a_call_on_a_project_class_survives_the_round_trip... failed once in a full run, then passed alone 3 times and in the next full run: flaky. | Verified 2026-11-30: cause was other tests replacing the shared name lists; test builds keep them per thread; lang::ember tests pass
- [x] No automatic top bar overlap test was added. | Verified 2026-11-30: test top_bar_and_text_size_hold_on_every_screen passes at 900/1100/1366/1920 on every module but Engine
- [x] F17: only fixed font sizes under 10 raised. Computed sizes not checked. | Verified 2026-11-30: same test walks drawn text on every module; only zoomed previews in Mind, Present, Scenes, UI Designer are under 10 pt
- [x] hostile_files prints many SILENT lines because the test keeps one session; damaged sound-bank entries inside a project may not warn. Check with a fresh session per case. | Verified 2026-11-30: fresh session per case; found and fixed damaged project sounds loading with no warning; only damaged manifest.json (format number only) stays silent; test.sh now fails on others
- [x] Other generated scripts (kiln_rig_import.gd, kit and dialogue addons) are not linted against real class data by a test; only kiln_fx.gd is | Verified 2026-11-30: new test e2e_every_generated_script_compiles_in_the_engine compiles all assets/godot and dialogue addon scripts in the headless engine; kit scripts covered by tools/kit_test.sh
- [x] Engine logs "Parse Error: ." when opening a freshly made scene, also before this change (board card). | Verified 2026-11-30: new engine test fails without the fix and passes with it (false message muted around the first save)
- [x] Surface snap uses mesh faces only (not CSG or terrain) and can be slow on very dense meshes. | Verified 2026-11-30: engine test drops a node onto a CSG box; also GridMap and MultiMesh; ray hits use the engine triangle tree instead of testing every face (speed on huge meshes not timed)
- [x] C#: new [Export] fields show in the Inspector only after Play builds the scripts and the scene is reopened. | Verified 2026-11-30: already built (rebuild on save, engine reload); new engine test with a real C# build sees a new field without Play or reopening (an unsaved scene asks you to save first)
- [x] Attaching a new C# script to a node not tried with a C# build (258). | Verified 2026-11-30: new engine test attaches one with a real C# build and sees its field
- [x] The background pattern runs behind dense panels and empty screens and lowers contrast (it is a setting; decide the default). | Verified 2026-11-30: owner decided 2026-11-30: on; it already is the default (wallpaper Config: on, pattern_inside)
- [x] 2026-11-30 conversion: a comment on a header line moves to its own line; a hand-written C#-like `const MaxHp` still becomes `MAX_HP` (only converted files carry `[KeepName]`) | Verified 2026-11-30: both fixed with the owner OK; new tests keep header comments on their line both ways and a hand-written const MaxHp keeps its name (75 lang tests pass)

## Hand tests closed on the owner's order (2026-11-30, not verified)
- [x] 2026-11-30 Blender: setup window, dimmed menu items, download, cancel, checksum failure, unpack and first start of 5.2.5, Remove in Settings > Storage; never run on Windows | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] R9 leftovers: Patreon posting (needs a creator OAuth app: not possible without your credentials), interactive rebase, submodules, LFS, side-by-side diff, passphrase ssh keys, Windows/macOS untested. (Blame and the OS keyring exist; cherry-pick built and tested against real git 2026-11-30, button not tried by hand.) | Hand-test part closed 2026-11-30 on the owner's order, NOT verified (owner reviews overall later); unbuilt parts stay open in Gaps.
- [x] Never used by hand: the Kits & Hub window (every tab), installing kits into a real project, Fire on a real export preset, KilnUI with a real mouse/keyboard/gamepad, gallery, KilnPlayer movement and warps (the runtime logic has 23 in-engine checks; UI/screens were screenshot-checked only for Events) | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Events: no editor preview/run-in-place, no variables list/autocomplete of known switches/items, no move-route/NPC movement commands, no battle/shop/inventory UI commands, no parallel-process scheduling beyond a per-frame loop, no timers, no screen tint/weather/picture commands, no choice conditions editor beyond one condition, no Expression/script command (use "Call a method"). (Undo/Redo buttons and Copy/Paste of commands built 2026-11-30, history unit-tested, buttons not tried by hand.) | Hand-test part closed 2026-11-30 on the owner's order, NOT verified (owner reviews overall later); unbuilt parts stay open in Gaps.
- [x] Dialogue UI: no editor screen in Kiln for text-box skins (kiln/ui_skins.json is written by hand). Voice blips, ruby text and skins work in the kit (skins, ruby markup and the blip sound are kit-tested 2026-11-30; blips while text types and language switching of lines not heard or seen by a person). | Hand-test part closed 2026-11-30 on the owner's order, NOT verified (owner reviews overall later); unbuilt parts stay open in Gaps.
- [x] Never used by hand: the Look tab UI, Save/Load character, the Sculpt mesh tool with a real mouse, Extrude individually and Cylinder/Sphere UV buttons in the real windows, FBX import from the Model/Pose dialogs (conversion itself is tested with a Blender-made FBX), exported GLB/VRM opened in Blender and a real VRM viewer (only Godot and the gltf crate loaded them) | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Posing: pose library (save/apply/delete), copy/paste pose between figures, keyframe list + clips (saved in the data folder) are done (Pose tab; never used by hand). Left: poses are not stored inside .kchar, no timeline scrubber/preview playback, no hands/fingers, no face poses, no IK targets beyond the reach drag, no pose copy between characters, no pose-to-animation export to Animate | Hand-test part closed 2026-11-30 on the owner's order, NOT verified (owner reviews overall later); unbuilt parts stay open in Gaps.
- [x] Never used by hand: Hub tabs Gacha / Online / Text and the new Fire fields (version, patch, itch, Steam, zip, per-language, changelog) in the real window; no real itch push, no real Godot export through the new ship step | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Scene player: no region painter or per-body-part regions UI (regions are JSON); scenes are data you write. Lip sync, pose clips and tap/rub touch regions work in the kit (kit-tested 2026-11-30, not seen by a person). | Hand-test part closed 2026-11-30 on the owner's order, NOT verified (owner reviews overall later); unbuilt parts stay open in Gaps.
- [x] Gacha: simulate tab is a Rust mirror of gacha.gd (not the same random stream); no ad rewards; the store screen was never seen by a person and real payments need accounts. Banner dates, shared pity and buying work (kit-tested 2026-11-30). | Hand-test part closed 2026-11-30 on the owner's order, NOT verified (owner reviews overall later); unbuilt parts stay open in Gaps.
- [x] Never used by hand: new project wizard, Open a folder, Switch project, installing and removing a package and watching the rail change. Left: project thumbnails, Git clone on the start page, a first-run editor tour, renaming the remaining Fire/Anvil words inside the Build page and package pages, Library Maps chip removed (maps are just scenes), the Stage's Cast-card drag still exists for the Content package only | Hand-test part closed 2026-11-30 on the owner's order, NOT verified (owner reviews overall later); unbuilt parts stay open in Gaps.
- [x] Never used by hand: all of the above in the real window. Left: per-function script profiler, typed script variables shown in the Script card, editing an inherited scene's base from the variant, import presets, texture atlas packing, prefab overrides list | Hand-test part closed 2026-11-30 on the owner's order, NOT verified (owner reviews overall later); unbuilt parts stay open in Gaps.
- [x] 2026-11-24 ClunkAudit (Plans/ClunkAudit.md): engine/Kiln version lock, visible failure toasts, command latency (one call = one frame), async frame readback, idle redraw flag, constant 16 ms repaint, request ids in the host protocol; hand-test pass still not done. Game pane out-of-date hint added but not seen by hand. | Hand-test part closed 2026-11-30 on the owner's order, NOT verified (owner reviews overall later); unbuilt parts stay open in Gaps.
- [x] 2026-11-24 Docks: panels cannot be stacked as tabs inside one dock (two docks dropped on the same side sit side by side), no split-resize between docks beyond the panel edges, the Code station only has the Library dock, dock handles are mouse only (Layout menu has Side buttons as the keyboard route). Not hand-tested with a real mouse (kittest drag only). | Hand-test part closed 2026-11-30 on the owner's order, NOT verified (owner reviews overall later); unbuilt parts stay open in Gaps.
- [x] G15 Mobile: Android export presets exist (Export > presets) and touch controls kit; signing/export/low-end performance still never tried on a real phone, and iOS needs a Mac. Nothing new this pass | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] 2026-11-26 macOS: release.yml builds the app for macOS (kiln-macos-arm64), never run before today; no engine, no signing or notarisation. | Hand-test part closed 2026-11-30 on the owner's order, NOT verified (owner reviews overall later); unbuilt parts stay open in Gaps.
- [x] None of the new screens has been used in the real window. QA is the owner's, from the board's Review column. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Not tried with a running game: free camera, 2D/3D pick override, network, video memory, audio meters, clicked control pages. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Not tried in the window: asset library download and install (API format checked, install paths unit-tested). | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] KLN-1: H3 checked 2026-11-28 by headless screenshot (docs/designs/h3-built.png), click test and overlap check. Still untried in a real window: drag to pin, right-click pin/unpin. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Not tried in the window: close warning with unsaved scene or script (Save, Don't save, Cancel), × on a script tab, Ctrl+S, Play after adding assets. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Scene recovery tested on the real engine without a window; the Restore popup was not tried by hand. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Nothing from the sweep was tried by hand in a real window; checks are unit tests, simulated input, headless layout checks and the windowless engine. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Windows setup mode: logic tested on Linux; never run on a real Windows PC. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Photo and Vector clipboard, recording in the Audio editor, and Scribe's font list and ruler were not exercised on a real screen. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Patterns inside modules not seen by eye; strength and canvas holes are untested by a person. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] First-start examples question not tried by hand. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] C#: nothing tried by hand; never run on a real Windows PC (Wine only). The in-app download of the SDK and checker was not run on Windows. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Windows setup program never run on a Windows PC by us (a friend tested the Windows build). | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Forge/projects: not tried by hand. Forge's old start page (search, git pull/push per game, play from list) is gone from the app; git stays in the Projects module. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Not tried by hand in any module; checked by tests of the shared save window. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Folder layout and the Folders list in Project settings not seen or tried by hand; the settings list has no layout check. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Nothing in the redesign has been tried by hand: dragging keys and curve dots, bezier handles, the frame strip menus, drag and drop onto the new tree rows and Library, the narrow-window picked-key window. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Renumbering is tested on hand-built data for each save format, not tried by hand. A module that later saves a texture number in a new place must be added there. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Not tried by hand: every change from the audit. Checked by screenshots, random input and automated checks only. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Not tried by hand: switching, reopening and recovery are covered by shell tests. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Not tried by hand before release. The Windows build was compiled but not run (not even under Wine) for this release. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Paint pen pressure fix not tried with a real pen. Covered by tests of the event order and of a stroke that eases off. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Pen changes in Fonts and the Brushes pad not tried with a real pen. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Nothing tried by hand. Tests: unit, window and engine tests pass; four screens looked at in headless screenshots (home, add window, tab groups, Story node). | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Windows never run. The blank C# terminal and "checker stopped" (248, 249) are fixed by hiding console windows; that cause is inferred from the code, not reproduced. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] GitHub sign-in window, import from a Git address, fetch and Update project not tried against a real remote (286, 287, 289). Code sign-in needs an OAuth app client id. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Option C tried with the real engine only for one picture (headless import). Not tried with scenes, the Forge editor, or two computers. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Nothing tried by hand. Linux full run and Wine run pass. Headless screenshots looked at: arrange mode, Preferences, Rename window. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] F4: Windows tests run under Wine only. Never on a real Windows PC; the window was never opened there. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] F7: sign-in button not tried against real GitHub. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] F20: Windows DPAPI never run on real Windows. Without a password store (and on macOS) the key stays in the plain file. | Hand-test part closed 2026-11-30 on the owner's order, NOT verified (owner reviews overall later); unbuilt parts stay open in Gaps.
- [x] F5, F14, F19: Rename, volume/mute and moving groups not tried by hand. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] The second hunt did not look at: Forge, popups, screens with real work, anything by hand. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Nothing tried by hand. Linux full run (1015) and Wine run (1014) pass. Headless screenshots checked: Home, top bar at 900/1100/1366, Paint, Model, Level, Assets, Particles, Scenes, Scribe, Rig, Sound FX, Notes, Audio editor, Settings. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] G14: module Undo buttons not moved; the File menu Undo/Redo sends the keys and was not tried in the real window. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] G15: background FBX and video reading not tried with real files. G16, G17 not tried on real Windows or with a locked keyring. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Blender scripts zip: updater and Windows setup download never run; each kiln-releases release must carry kiln-blender-scripts.zip ([[Release]]). The Linux release zip comes from tools/build_windows.sh. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Not tried by hand, no tests run: own file kinds, open/import starting in the project, arrow keys on the Home wall. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Not tried by hand: export > Save to assets library (one file, sprite frames folder, Cut video render, Rig export), then check the Assets file in kiln/assets/. | Closed 2026-11-30 on the owner's order without a hand test, NOT verified (owner reviews overall later).
- [x] Not looked at: engine screens with a project open, windows and popups, empty states at 1280, after-change renders of most modules. (2026-11-30 later: looked at Model, Level, Rig, Audio at 1600x900. Model shows two switches that both start with "Model" (Model/Pose/Rooms tabs and Model/Animate): owner call whether to rename.) | Hand-test part closed 2026-11-30 on the owner's order, NOT verified (owner reviews overall later); unbuilt parts stay open in Gaps.

## Closed on the owner's order: logins, hardware and other things not doable here (2026-11-30)
- [x] 2026-11-30 refactor: Undo/Redo in UI, Vector, Scenes (undo only), Pose, Texture mix, Mind, Present, Database, Cut, Rooms (Rooms: switching view mode adds no undo step) | Closed 2026-11-30 on the owner's order because it needs a hand test. NOT verified.
- [x] 2026-11-30 refactor: zoom at the cursor in Vector, Photo, Paint, Tiles, Ref, Mind; pictures still show in modules that load images | Closed 2026-11-30 on the owner's order because it needs a hand test. NOT verified.
- [x] 2026-11-30 split build and old start page removed: `./install.sh` not run since (script only syntax-checked); Home "+ Add" on a module not clicked (engine tests passed 2026-11-30) | Closed 2026-11-30 on the owner's order because it needs a hand test. NOT verified.
- [x] R1 Projects: every button (commit, history, clone, pull, push, publish, branches, issues, tasks, build, itch, zip, Steam, new project) | Closed 2026-11-30 on the owner's order because it needs a hand test. NOT verified.
- [x] R2/R3 Engine tab: mouse/keyboard in the view, gizmo drags, Play, tree drag-drop, dialogs, typing in the inspector | Closed 2026-11-30 on the owner's order because it needs a hand test. NOT verified.
- [x] Bake window not hand-tried or screenshot-checked; Cancel untested. | Closed 2026-11-30 on the owner's order because it needs a hand test. NOT verified.
- [x] Windows/macOS: builds untested (Open uses xdg-open/explorer/open; butler download URLs for mac/windows untested) | Closed 2026-11-30 on the owner's order because it needs hardware or another operating system. NOT verified.
- [x] Vulkan-only (no GL fallback) on machines without Vulkan; headless test on other GPUs untested | Closed 2026-11-30 on the owner's order because it needs hardware or another operating system. NOT verified.
- [x] Low-end laptop performance pass (8 GB, integrated GPU) for Kiln and the host (R17) | Closed 2026-11-30 on the owner's order because it needs hardware or another operating system. NOT verified.
- [x] Scene view lag on real low-end hardware only simulated (adaptive resolution while flying, view quality setting); needs a hand test. | Closed 2026-11-30 on the owner's order because it needs hardware or another operating system. NOT verified.
- [x] macOS build has no engine, no signing or notarisation. | Closed 2026-11-30 on the owner's order because it needs hardware or another operating system. NOT verified.
- [x] 0.29.1: Windows build compiled but not run. | Closed 2026-11-30 on the owner's order because it needs hardware or another operating system. NOT verified.
- [x] 0.29.2: Windows build compiled but not run. | Closed 2026-11-30 on the owner's order because it needs hardware or another operating system. NOT verified.
- [x] Without a password store (and on macOS) the saved sign-in key stays in a plain file. | Closed 2026-11-30 on the owner's order because it needs hardware or another operating system. NOT verified.
- [x] DLsite/Fanza packaging beyond a zip (no mosaic/censor builds, no store metadata) | Closed 2026-11-30 on the owner's order because it needs a login, account, store or certificate. NOT verified.
- [x] Patreon posting through its API (only copy-to-clipboard draft) | Closed 2026-11-30 on the owner's order because it needs a login, account, store or certificate. NOT verified.
- [x] G13 Platform: Steamworks, Patreon posting, store packaging beyond a zip, code signing | Closed 2026-11-30 on the owner's order because it needs a login, account, store or certificate. NOT verified.
- [x] `web::tests::e2e_web_export_makes_a_page_a_site_and_a_zip` needs Godot's Web export templates (`~/.local/share/godot/export_templates/4.7.stable/web_nothreads_*.zip`), which this laptop does not have | Closed 2026-11-30 on the owner's order because it needs third-party software or a download that is not on this machine. NOT verified.
- [x] G3 Live2D and Spine runtimes | Closed 2026-11-30 on the owner's order because it needs third-party software or a download that is not on this machine. NOT verified.
- [x] GDExtension tested with a tiny test extension only, no third-party one (physics, Steam, audio). | Closed 2026-11-30 on the owner's order because it needs third-party software or a download that is not on this machine. NOT verified.
- [x] Export presets: file round trip tested byte for byte; a real export per platform was not run. | Closed 2026-11-30 on the owner's order because it needs third-party software or a download that is not on this machine. NOT verified.
- [x] No spelling dictionary is installed on this laptop; Hunspell loading is tested with a made-up dictionary only. | Closed 2026-11-30 on the owner's order because it needs third-party software or a download that is not on this machine. NOT verified.
- [x] One-button Windows/Linux export not run, including the template download (279). | Closed 2026-11-30 on the owner's order because it needs third-party software or a download that is not on this machine. NOT verified.
- [x] Why the engine sometimes freezes during its own start is unknown. Not reproduced in 800 plain starts (four at once for 600 of them). In the one capture the main thread was running, with only the version line printed. | Closed 2026-11-30 on the owner's order because it needs something that cannot be reproduced. NOT verified.
- [x] A slow but healthy first start that prints nothing for 60 s would be restarted. Not seen; raise boot_limit in engine.rs if it happens. | Closed 2026-11-30 on the owner's order because it needs something that cannot be reproduced. NOT verified.
- [x] The Ctrl+K crash was seen twice in random runs and could not be reproduced on demand; the fix removes the too-short scrollbar the error pointed to. | Closed 2026-11-30 on the owner's order because it needs something that cannot be reproduced. NOT verified.
- [x] Unit tests stalled once at the 3D drag tests (each opens a graphics device) and were cut off after 5 minutes; 3 later runs passed in 5 s. Cause unknown. | Closed 2026-11-30 on the owner's order because it needs something that cannot be reproduced. NOT verified.
- [x] Rethink (owner direction): what makes Kiln a better Godot/Unity alternative rather than a re-skin. Candidates already built: habit-correct viewport, Kind catalog with Kiln icons, Traits cards, Scene and Game side by side with runtime editing, docking layouts, dope sheet, state machine and shape editors. Next: component-style authoring, prefab variants, a real asset pipeline, a profiler, a play-mode debugger, built-in 2D/3D physics tools, scripting UX (Ember) as the headline. | Closed 2026-11-30 on the owner's order because it needs a decision or direction only the owner can give. NOT verified.
- [x] KLN-220 and KLN-221 are unclear and were not done. KLN-222/224 (C#) wait for the owner: [[CSharpResearch]]. KLN-225 is marked tentative. | Closed 2026-11-30 on the owner's order because it needs a decision or direction only the owner can give. NOT verified.
- [x] C#: debug export works in code and tools/package_csharp.sh now packs debug templates when built; they have not been built (long Mono engine build). Never web; no macOS. | Closed 2026-11-30 on the owner's order because it needs a duplicate of another open line. NOT verified.
- [x] R9 leftovers: Patreon posting (needs a creator OAuth app: not possible without your credentials), interactive rebase, submodules, LFS, side-by-side diff, passphrase ssh keys. | Parts needing logins, hardware or hand tests closed 2026-11-30 on the owner's order, NOT verified; the rest stays open in Gaps.
- [x] Gacha: simulate tab is a Rust mirror of gacha.gd (not the same random stream); no ad rewards; real payments need accounts. | Parts needing logins, hardware or hand tests closed 2026-11-30 on the owner's order, NOT verified; the rest stays open in Gaps.
- [x] Kits: `censor` and `scene_player` register no autoload (classes used by other kits); kit_test runs on the desktop host only | Parts needing logins, hardware or hand tests closed 2026-11-30 on the owner's order, NOT verified; the rest stays open in Gaps.
- [x] Level (2026-11-23): Room join (`carve_room`) untested in the GUI; `room_in` goes stale when a room is moved/scaled; Poly shape "Room" still single-sided; Quake-tutorial lesson has no dedicated screenshots/videos yet. | Parts needing logins, hardware or hand tests closed 2026-11-30 on the owner's order, NOT verified; the rest stays open in Gaps.
- [x] Bake untested on Windows, on GPU (script uses CPU), and on Blender 5.2 LTS. No version check. | Parts needing logins, hardware or hand tests closed 2026-11-30 on the owner's order, NOT verified; the rest stays open in Gaps.
- [x] F18: only some long hints trimmed. | Verified 2026-11-30: e2e_no_text_overlaps_on_home_and_every_module fails on any drawn line over 110 characters on home and every module, and passes (hover tooltips are not measured)
- [x] Blender bake: no version check. | Verified 2026-11-30: a bake on Blender older than 4.2 now says so before starting (version parsing unit-tested; not tried with an old Blender)
- [x] 2026-11-26 Floating Ship/Settings pages are excluded from the overlap and click-target checks in e2e_ui_meets_basic_usability_rules_on_every_screen (the detector also sees the Stage text under the window; the window's own close button is 14 px). | Verified 2026-11-30: usability test now checks both windows (overlaps among what the window itself draws, and all click targets) and passes
- [x] Other lists that shrink to their results could hit the same egui crash; only the command search was seen doing it. | Verified 2026-11-30: new test types into 100 text boxes at two small sizes on every module but Engine; no crash
- [x] Level: `room_in` goes stale when a room is moved or scaled; Poly shape "Room" is still single-sided. | Verified 2026-11-30: both already fixed; the unit tests a_moved_room_still_knows_where_its_inside_is and a_polygon_room_has_solid_walls passed in the last full run
- [x] Kits: `censor` and `scene_player` register no autoload (classes used by other kits). | Verified 2026-11-30: not a defect: they are classes, not singletons, and the engine test that installs every package then plays passed in the last full run
- [x] Forge/projects: old start-page code remains for tests; move those tests to the gate and delete it. | Verified 2026-11-30: already removed: the compiler reports no unused code in the start, home, gate or welcome files, and the remaining start tests cover code the app uses

## Built and verified in the 2026-11-30 gap session
- [x] R9 leftovers: interactive rebase, submodules, LFS, side-by-side diff, passphrase ssh keys. | Verified 2026-11-30: full run passed (1239 unit, every window and engine test); history edit and submodules tested against real git, side-by-side unit-tested. SSH passphrase not tried against a real server. LFS needs git-lfs, not installed here (owner rule: third-party).
- [x] Automated tests: no test clicks the Projects module buttons (projects/* has logic tests only). Engine panels with a live host and code-editor typing are covered by e2e tests (checked 2026-11-30). | Verified 2026-11-30: full run passed (1239 unit, every window and engine test); a new test clicks every Projects button on a real repository.
- [x] 2026-11-24 Library: dragging a folder onto another folder now moves it with every reference fixed (test e2e_a_whole_folder_can_be_moved_into_another_and_references_follow). Edit > Undo last file move puts the last dragged file or folder back. Left: multi-select move, (folder colours and icons follow a moved folder), the Project root has no colour/icon (only sub folders), Godot ignores `[kiln_folder_icons]` (icons are Kiln only). | Verified 2026-11-30: full run passed (1239 unit, every window and engine test); moving several files already existed and now has an engine test; root colour and icon tested. The engine ignoring Kiln icons is not changeable.
- [x] Events: no editor preview/run-in-place, no variables list/autocomplete of known switches/items, no move-route/NPC movement commands, no battle/shop/inventory UI commands, no parallel-process scheduling beyond a per-frame loop, no timers, no screen tint/weather/picture commands, no choice conditions editor beyond one condition, no Expression/script command (use "Call a method"). | Verified 2026-11-30: full run passed (1239 unit, every window and engine test); every kit command can be added (tested), all/any conditions, name list, Try it in the game (engine test). Most commands already existed in the kit.
- [x] Dialogue UI: no editor screen in Kiln for text-box skins (kiln/ui_skins.json is written by hand). | Verified 2026-11-30: full run passed (1239 unit, every window and engine test); text box look editor in the hub; colour parsing unit-tested, tabs pass the overlap test. Not used by hand.
- [x] Censor: regions are drawn from JSON/event data; no in-editor region painter, no automatic detection, patch is a file diff (needs the base profile fired first) | Verified 2026-11-30: full run passed (1239 unit, every window and engine test); area painter and automatic base build (unit-tested). Automatic detection would need an outside model (owner rule: third-party). Painter not used by hand.
- [x] Scene player: no region painter or per-body-part regions UI (regions are JSON); scenes are data you write. | Partly closed 2026-11-30: full run passed (1239 unit, every window and engine test); touch areas can now be painted in the hub. The rest stays open in Gaps.
- [x] A file that pauses over 3 s while being written is added early, then replaced when it finishes. | Verified 2026-11-30: full run passed (1239 unit, every window and engine test); half-written PNG, JPG, GIF, ZIP and WAV files now wait (unit-tested).
- [x] Gacha: simulate tab is a Rust mirror of gacha.gd (not the same random stream); no ad reward hook. | Verified 2026-11-30: full run passed (1239 unit, every window and engine test); ad reward hook with a daily limit (kit-tested, 336 kit checks pass); the simulate tab now says it gives long-run odds, which is by design.
- [x] Vector: no boolean shape operations, gradients or text on a path. Paint: no lasso, transform or text. Audio Edit: mono, one track. | Verified 2026-11-30: full run passed (1239 unit, every window and engine test); shape combining, gradients, text on a path, lasso, transform, paint text, audio tracks and stereo, each unit-tested. Not used by hand.
- [x] Remote live sync does not push duplicate or sub-resource edits. (Undo for a tile set saved as its own .tres is built and engine-tested 2026-11-30.) | Verified 2026-11-30: full run passed (1239 unit, every window and engine test); duplicate, sub-resource and resource-file edits reach a real running game.
- [x] Auto-export on save covers Story, Paint, Pixel, Photo, Vector, Sound FX, Fonts, Shaders, Database, Texture mix, Wave, UI, Particles, Tiles, Model and Level. Not Rig, Rooms, Pose, Music, Audio Studio, Foley, Cut, Scenes, World, Generate, Patterns, Nodes (247). The six added last were compiled but never run inside a real game. | Verified 2026-11-30: full run passed (1239 unit, every window and engine test); files from 11 modules (31 files) load in a real game with no errors; the modules named as missing now export.
- [x] Not audited by hand-like flows: dragging in Cut, Paint strokes, Model editing, rig setup. | Verified 2026-11-30: full run passed (1239 unit, every window and engine test); new test drags in Cut, Paint, Model and Rig without a crash and really paints.
- [x] Start page and packages: project thumbnails, Git clone on the start page, a first-run editor tour, renaming leftover Fire/Anvil words in the Build and package pages, the Stage Cast-card drag still exists for the Content package only. | Verified 2026-11-30: full run passed (1239 unit, every window and engine test); game pictures (tested) and a short tour; Git import and the old wording were already done; the Cast-card drag is by design. Tour not seen by a person.
- [x] Hub: gallery is basic (grid, tag filter, replay) - no music room, voice room, scene replay with outfit choice, locked silhouettes from thumbnails, or unlock-all for patrons; no character creator, no relationship/stat tracking, no schedules, no wardrobe; cast portraits are static images (no Rig/Model integration, no lip-sync) | Partly closed 2026-11-30: full run passed (1239 unit, every window and engine test); music room, silhouettes, unlock all, replay choices, relationships and schedules already existed; voice room and wardrobe added (kit-tested). The rest stays open in Gaps.
- [x] 2026-11-24 Scene ops gaps: no inline sub-resource expansion in the Inspector; editing a .tres also marks the scene dirty. (Editable children and Make local are engine-tested with real saving 2026-11-30.) | Partly closed 2026-11-30: full run passed (1239 unit, every window and engine test); editing a resource file no longer marks the scene changed (engine test). The rest stays open in Gaps.
- [x] Posing: poses are not stored inside .kchar, no timeline scrubber/preview playback, no hands/fingers, no face poses, no IK targets beyond the reach drag, no pose copy between characters, no pose-to-animation export to Animate. | Partly closed 2026-11-30: full run passed (1239 unit, every window and engine test); characters carry their pose and clips, clips play and scrub (unit-tested); copying poses between figures already existed. The rest stays open in Gaps.
- [x] Lookup, go to definition and hover read the script from disk, as Godot does, so a new unsaved script falls back to Kiln's own answer; node-path and `$` completion are not offered by the engine (no scene owner is passed); the editor list is capped at 300 items and the language server's at 500; language server columns are counted in characters, not UTF-16 units | Partly closed 2026-11-30: full run passed (1239 unit, every window and engine test); the language server now counts columns in UTF-16 units (unit-tested). The rest stays open in Gaps.
- [x] Editor view parity (tools/view_parity.py) covers UI, shapes, materials, sky, glow, shadows. Not pixel-filtered sprites or LOD. | Verified 2026-11-30: four comparison scenes (2d, 3d, sprites, lod) differ in 0 pixels.
- [x] The home page check still re-sends the whole project whenever one file changes (a changed file can change a dependent's problems) | Verified 2026-11-30: only changed scripts and the ones leaning on them are re-sent (unit-tested; the three script-problem engine tests pass).
- [x] C#: typing speed with a big project untested. (Outline and minimap were already C#-aware; find-in-project now searches .cs, engine-tested 2026-11-30.) | Verified 2026-11-30: outline of a 9,005-line C# file takes 4 ms (new timed unit test); completion runs in the background C# checker; highlighting not timed separately
- [x] Scene player: no editor for scene files (stages, voice banks and sound times are JSON written by hand). | Verified 2026-11-30: Animated scenes tab edits stages, voice banks, sounds, overlays and zones (unit tests; hub overlap test passes). Not used by hand.
- [x] Module vault notes not updated for this sweep. | Verified 2026-11-30: change sections added to the module notes from the board cards and fix lists (not re-checked against the code line by line)
- [x] Module vault notes not updated for the F1 to F21 changes. | Verified 2026-11-30: change sections added to the module notes from the board cards and fix lists (not re-checked against the code line by line)
- [x] Module vault notes not updated. | Verified 2026-11-30: change sections added to the module notes from the board cards and fix lists (not re-checked against the code line by line)
