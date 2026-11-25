# Todo (2026-11-25): windowless fixes while the owner is away; hand verification later

Rules: no GUI, no multi-agent, no code comments, one line in Brain/Log/2026-11.md per change, keep [[Gaps]] true, push `engine` after each block. `[ ]` open · `[x]` done · `[-]` dropped (reason).

## A. Housekeeping
- [x] A1 Input-audit commit 712c0c9 is already in engine as 15de99c (duplicate, not merged); engine-patch and godot-src are identical, binary newer: no stale warning
- [x] A2 Baseline: release build ok, 626 unit tests pass, 0 fail (121 ignored)
- [x] A3 Stale Gaps lines fixed (Stage feedback item; W1 leftovers now list only guide move/delete and the corner camera preview)

## B. Viewport leftovers (W1)
- [x] B1 Saved views stored in the project (kiln/stage.json), not just in memory (found already built: stage.json saves bookmarks and guides, host has _guide_snap/_vertex_snap, T is bound to the rect tool; Gaps was stale)
- [x] B2 Guide snapping + moving + saving in the 2D view (found already built: stage.json saves bookmarks and guides, host has _guide_snap/_vertex_snap, T is bound to the rect tool; Gaps was stale)
- [x] B3 Vertex snap (found already built: stage.json saves bookmarks and guides, host has _guide_snap/_vertex_snap, T is bound to the rect tool; Gaps was stale)
- [x] B4 T rect tool (found already built: stage.json saves bookmarks and guides, host has _guide_snap/_vertex_snap, T is bound to the rect tool; Gaps was stale)

- [x] B5 Grab a guide near its line to move it; drop on a ruler or outside the view to delete (grid2d::guide_hit + test; never hand-tested)
- [-] B6 Corner camera preview: needs a second viewport in the engine host; do with a hand-test session

## C. Game view in process mode
- [x] C1 Move/Rotate/Scale in the Game view through the Godot debugger (runtime_xform.rs + engine.rs remote_call, 6 unit tests, e2e_move_tool_* passes against a real game; limits in Gaps)
- [x] C2 Profiler watches on running parts without a pause (properties and components only; arbitrary expressions stay open in Gaps)

## D. Editor
- [x] D1 Bracket match highlight in the script editor (brackets.rs + 5 tests; shell editor tests pass)
- [-] D2 Code folding: egui TextEdit cannot hide a range without a custom text widget and breaks cursor mapping; untestable without a window, left in Gaps
- [x] D3 Accessibility names: audit reports 0 unnamed widgets across every tab (already clean)

## E. Left from Now.md
- [x] E1 Fonts to Library (already built: font.rs assets(), dogfood asserts it)
- [x] E2 Import for Notes/Board/Mind/Present (already built: Dogfood row 32, test dogfood_planning_modules)

## E2. Deferred, with reasons
- [-] ClunkAudit P1-9 request ids: needs a kiln_host.cpp protocol change and a godot-src scons rebuild; do it in a session where the engine can be rebuilt and re-verified
- [-] ClunkAudit P1-5b/c, P1-6, P1-7: engine render pipeline changes, need hand timing on real hardware

## F. Close out
- [x] F1 Gaps, Now, Handtest updated; pushed

## G. Owner feedback 2026-11-25 (after the first pass)
- [x] G1 Gizmos lagged and flickered while moving the camera (WASD, middle mouse) in the scene view: the 3D gizmo position came from the engine's last answer (1 to 2 frames old) and was hidden for 0.5 s after the camera stopped. Now the host sends world data (`w`, `bs`, `gw`) once and Kiln projects with its own live camera every frame (gizmo_live.rs, 7 unit tests, e2e_gizmo_projected_by_kiln_matches_the_engines_own_projection)
- [x] G2 Start screen rebuilt as approved (start.rs): project list with search, side panel (Open, Play the main scene, Show in file manager, Pull/Push, Remove from the list), one New project dialog with template tiles, first-run tiles, Ctrl+N, arrows + Enter. Hidden projects are kept in hidden_games.txt in the data folder
- [x] G4 Project Home redesign built as in the mockup (src/tabs/engine/home.rs): header with chips and Play/Export/Switch, Continue card, scenes and scripts lists with + New, Project cards (unbuilt changes, history, window, packages, content), Getting started checklist (markers kiln/played and kiln/hide_start). Home now shows while the engine warms up (Play disabled until ready) instead of a blank screen
- [x] G5 Windowless screenshots of the start screen, dialog, first run and Home: `KILN_SHOTS=dir cargo test --release --lib start_and_home_screenshots -- --ignored` (src/tabs/engine/shots.rs)
- [x] G6 Genre study of ten popular adult games against Kiln: Plans/GenreStudy.md, 18 gaps added to Gaps.md
- [x] G3 Rule: run tests once at the end, not per feature (saved to memory)
- [x] G7 Text engine kit (genre study gap G8): KilnText, registered as a kit, events use it, 20 engine checks pass
- [x] G8 Items and shops kit (genre study gap G6): KilnItems, registered as a kit, shop/inventory commands, 24 engine checks pass

## H. Built-in gaps from the genre study (owner: "do all the ones that are built in for other engines, dont do plugins yet but note them")
- [x] H1 G5 battle kit (KilnBattle)
- [x] H2 G7 clock and schedules, quests and journal, relationships (KilnTime, KilnQuests, KilnRelations)
- [x] H3 G11 gallery silhouettes, scene options, image viewer, unlock-all, music room
- [x] H4 G17 PO/POT, kit and Story text extraction, coverage; kits translate at run time
- [x] H5 G9 variables and search panel; Story variables shared with the save; new commands in the event editor
- [x] H6 G12 mod loader (KilnMods)
- [x] H7 G2 secondary motion (KilnJiggle), G4 lip sync (KilnLipSync), G16 cutscene timeline (KilnCutscene)
- [x] H8 G18 pictures tool (optimise a copy, thumbnails, atlas, batch import setting)
- [-] H9 G1, G3, G10, G13, G14: plugin territory in other engines, saved as future ideas in [[GenreStudy]]
- [-] H10 G15 mobile: needs a real phone; unchanged

## I. Owner rule: everything is a plugin, the engine is blank, exports are lean (2026-11-25)
- [x] I1 Event commands of the kits moved out of events.gd into `KilnEvents.register_command`, registered by each plugin; add-command menu only offers a plugin's commands when it is installed
- [x] I2 Plugins tab (was Kits) lists built-in plugins and your own (`addons/<id>/kiln_plugin.json`), switch on/off, + New plugin scaffold
- [x] I3 Lean export: editor-only files and switched-off plugin folders are excluded by every preset before a build; the presets window shows what goes in
- [ ] I4 Slim engine export templates (disable 3D/physics/modules a game does not use): needs a godot-src scons build per profile, not done; this is where the rest of an empty game's size comes from
- [ ] I5 Per-plugin "used or not" scan (warn when a switched-on plugin has no data and no commands used)

## J. Web export (owner 2026-11-25: Godot's web export scales badly and needs custom CSS)
- [x] J1 Own page shell with correct scaling in any window, iframe and fullscreen; loading, play and error screens
- [x] J2 Site templates (landing, framed), embed snippet, hosting files, zip, preview server
- [x] J3 One clear panel (Fire tab) with intents instead of Godot's option list; recommended settings per intent
- [ ] J4 Hand test on real phones and on a real host (Handtest)

## K. Reusable assets (owner 2026-11-25: save a controller as an asset, choose what is generic, drag into other games, update both ways)
- [x] K1 Save a scene or script as an asset with node and file ticks, placeholders and warnings
- [x] K2 Library > Saved, drag and drop into the scene, Add to this game
- [x] K3 Update the saved asset from a game; update a game's copy from the library; version history
- [x] K5 Three-way merge of scenes (node by node) and scripts (line by line) when updating a game's copy
- [ ] K4 Branch of a scene, restore an old version, share between machines, hand test

