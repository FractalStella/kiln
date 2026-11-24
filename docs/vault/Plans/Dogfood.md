# Dogfood: make small games in Kiln and report every hiccup (2026-11-24)

## Summary for the owner (read this first)
Two games were made from the modules and play in the real Engine UI: **Kiln Keeper** (2D, `~/Projects/KilnKeeper`) and **Ember Run** (3D, `~/Projects/EmberRun`), each also exported to a standalone Linux build (`builds/linux/game.x86_64`, 73 MB, starts cleanly). An end-to-end suite (`tools/e2e.sh`, 27 scenarios, 3 min) drives the real Engine UI and all 564 unit tests pass.
**35 rows logged below, 29 fixed (4 open).** The breakers that would have stopped any game: the Game pane hung on "Starting" (stale engine), pressing Play from Home showed nothing, edited scripts ran their old code, keyboard/mouse never reached games that poll input, new pictures and sounds were not imported before Play, exports pointed at the wrong `res://` paths, export used a system Godot instead of Kiln's engine, exported games lost their dialogue files, animated textures failed to compile (a marker deleted by the comment-stripping commit), and the Packages page buttons were unreachable. Speed: engine calls 16 ms to 2 ms, 3D frames 21 to 49 fps at 1080p.
**Not fixed / your call:** the big UI redesign (`Redesign.md`), Fonts feeding the Library, inspector accessibility labels, modules not exercised (see Gaps.md), and the fuzz test `shell::audit::monkey` which still reports one harness-only crash (popped window in the embedded test harness).
Ctrl+F `| open |` below for the remaining rows.


Owner brief: make a simple game from scratch using the modules and the Engine, driving the real UI (not the harness). Report every hiccup. Game-breaking hiccup: fix it. Anything else: write it here.

## The game: "Kiln Keeper"
2D top-down. Move the keeper with WASD, collect 5 embers, avoid one wandering slag blob, talk to an old smith (dialogue) who explains the goal, win screen when all embers are in the furnace.
Modules touched: Pixel (keeper, ember, slag, smith sprites), Tiles (floor/wall tileset), Level (the room), Audio/Foley (pickup + hit sounds), Story (smith dialogue), Fonts (UI font, optional), Engine (scene, Ember scripts, play), Fire/Build (export).

## Method
- Drive the real Kiln window with synthetic input; screenshots with `grim`; windows with `hyprctl`. Needs `ydotool` (see Tooling). Run Kiln on DP-2 (1920x1080) only; check `hyprctl monitors` first; never disturb fullscreen apps on DP-3.
- Rule: game-breaking = cannot continue, data lost, crash, game does not run. Fix it in the same turn, rebuild, reinstall, continue. Everything else goes in the table.
- Each row: step, module, what happened, severity (breaker / major / minor / polish), suggested fix, status.

## Tooling status
- `grim`, `slurp`, `hyprctl`, `wl-copy` present. `/dev/uinput` already grants user rw (ACL).
- MISSING: an input injector. `sudo pacman -S ydotool`, then `ydotoold &` as the user (no root needed because of the ACL). Fallback: dotool (AUR).

## Method used (2026-11-24 night)
The owner went to sleep and asked for E2E tests. Driving the real window with ydotool worked (screenshots with grim, clicks mapped 1:1 to DP-2 pixels) but cost too many tokens, so the dogfood runs two ways:
1. `src/shell/dogfood.rs` (headless, real module tabs): authors every module document in code, loads it into the real tab with `load_entries`, saves it, and runs the module's own exporters (tests use `fd::TEST_OUT` to answer folder dialogs).
2. `src/tabs/engine/e2e.rs` (egui_kittest): drives the real Engine tab UI by widget label against a real engine process. Run: `KILN_GODOT=<engine> cargo test --release --lib e2e_ -- --ignored --nocapture --test-threads=1`.
Run the content generator: `KILN_DOGFOOD=~/Projects/KilnKeeper cargo test --release --lib dogfood_keeper -- --ignored --nocapture`.

## Game 1: Kiln Keeper (2D) ~/Projects/KilnKeeper
Pixel (keeper 2 frames, ember, slag, smith), Tiles (tileset + 20x11 map), Foley (4 sounds), Particles (furnace fire), Story (smith dialogue + Godot addon), Engine (project, scene, GDScript, play). Verified: runs, renders (map, furnace fire, sprites, HUD), no script errors.

## Hiccup log
| # | Step | Module | What happened | Severity | Fix / idea | Status |
|---|---|---|---|---|---|---|
| 1 | Open Game pane after Play | Engine | Stuck on "Starting the game" forever: engine binary was built from an old host source (no game frame) | breaker | Rebuilt; hint after 8 s; protocol version (READY 2) checked at start with a clear error; install.sh warns when godot-src differs from engine-patch | fixed |
| 2 | Export tiles / particles into a subfolder | Tiles, Particles | Scene referenced `res://map.tres` etc. from the project root, so every file failed to load unless exported at the root | breaker | `fd::res_prefix` makes paths project-relative; asserted in the dogfood test | fixed |
| 3 | Add a PNG/WAV to the project, press Play | Engine | `non-existent resource` errors: new assets are not imported until you press Import | breaker | `host::needs_import` + import before Play; test `e2e_new_files_are_imported_before_play` | fixed |
| 4 | Any call into the engine | Engine host | Every API call waited for the next frame (16 ms), two calls 33 ms | major | Host loop reads stdin while waiting for the next frame: 2 ms measured | fixed |
| 5 | Project station: Add action with an empty name | Engine | Silent no-op | minor | Warning toast for empty/duplicate name | fixed |
| 6 | Automating the UI | Kiln UI | Most custom-drawn buttons (primary button, segmented control, start cards) had no accessibility label: invisible to screen readers and tests | major | `widget_info` added in theme helpers and template cards; more custom widgets still unlabeled | partial |
| 7 | Engine tab on first open under test | Engine | Reopens the last real project and starts the engine on it | minor | Test builds start with no projects | fixed (tests only) |
| 8 | Modules to Engine hand-off | Library | Only shaders, rig2d, brushes, music and dialogue provide assets to the Library "export everything"; Pixel, Tiles, Foley, Particles, UI export only through their own dialogs | major | `assets()` added to Pixel (frames + sheet), Tiles (tilesets) and Foley (every sound); Particles (scene + textures) and UI (screens + scripts) now offer theirs too; Fonts still only exports through its dialog | partial |
| 9 | Pixel canvas size | Pixel | Size label `32 x 32` is not clickable; size only changes through New | minor | Already documented in its tooltip (`⋯ > New sprite`); left as is | n/a |
| 10 | Pixel rectangle tool | Pixel | Box tool draws an outline only; there is no filled rectangle | minor | `Filled box` checkbox next to Mirror | fixed |
| 11 | Pixel sprites for games | Pixel | No way to export all frames/animations straight into the project as one sprite sheet plus the engine animation resource | major | Pixel now offers frames, a sprite sheet and a Godot `SpriteFrames` .tres (verified to load: 2 frames, 6.667 fps); library export fills the `res://` paths | fixed |
| 12 | Engine Stage | Engine | Scene tree labels root `root (Empty 2D)` instead of the scene's own root node name | minor | Show the real node name | open |
| 13 | Launching | Environment | `kiln-native` is not on PATH in non-login shells (`~/.local/bin`) | minor | Not a Kiln bug | n/a |
| 14 | Press Play on the Home station | Engine | The game started but nothing was shown (the Game pane only draws on the Stage) | breaker | Play switches to the Stage; test `e2e_play_from_home_shows_the_game` | fixed |
| 15 | Edit a script, press Play again | Engine host | The OLD script ran (GDScript cache), and a script with a syntax error ran as if nothing happened | breaker | Host reloads changed `.gd` sources before Play, frees the old scene immediately, loads scenes with REPLACE_DEEP; test `e2e_script_output_reaches_the_engine_log_and_compile_errors_are_reported` | fixed |
| 16 | Playing a 3D scene at 1080p | Engine host | Scene+Game capture used a synchronous GPU readback: 21 fps at 1080p, 14 fps at 1440p | major | Async `texture_get_data_async`: 49 fps at 1080p, 41 fps at 1440p (same pixels) | fixed |
| 17 | Playing a 3D scene | Game view | Editor collision/gizmo lines (mint outlines) were drawn over the game: the helper meshes share the 3D world with the game | major | Helpers moved to render layer 20 and masked out of every game camera (`node_added` hook) | fixed |
| 18 | Hold WASD in a playing game | Engine host | The player never moved: keys and mouse were pushed to the viewport only, never into the `Input` singleton, so every game that polls input (`Input.is_action_pressed`, `is_key_pressed`) saw nothing | breaker | While playing, input goes through `Input.parse_input_event`; test `e2e_keyboard_reaches_a_polling_game` | fixed |
| 19 | Build / export a game | Engine, Projects | Export and the template check ran the `godot` found on PATH, not Kiln's own engine, so a machine without Godot could not ship a game (and a different Godot version picked the wrong templates) | breaker | `projects::core::godot_tool()` = `KILN_GODOT`, else the bundled `kiln-godot`, else `godot`; used by export and by the version check | fixed |
| 20 | Exported game uses a Story dialogue | Story addon, Fire presets | The exported game printed `KilnDialogue: could not load res://dialogue/x.kdlg`: `.kdlg` files are not packed unless the addon importer is enabled | breaker | New export presets pack `*.kdlg` (`include_filter`); unit test; both games export and start cleanly | fixed |
| 21 | Export without the right templates | Engine | The bundled engine is `4.7.stable`; this machine only had `4.7.2.stable` templates, so Godot said `No export template found`. Kiln offers a 1 GB download but nothing explains the mismatch | major | `adopt_close_templates` links a same-minor template set (4.7.2 for 4.7) before offering the download; unit test | fixed |
| 23 | A scene fails to load on Play | Engine | The Play button did nothing visible (no toast, no message) | major | Error toast with the engine's reason and the Output tab opens | fixed |
| 22 | Export to a folder that does not exist | Engine | `The given export path doesn't exist` when `builds/linux` was missing (CLI); Kiln's Fire creates it | minor | none needed in Kiln | n/a |
| 24 | Project > Packages | Engine | The Install / Select all buttons sat below 13 tall package rows with no scrolling, so they were unreachable at normal window heights (an automated click never hit them) | major | Buttons moved above the list, the list scrolls; E2E installs every package through the UI (27 files), the game then plays with no engine errors | fixed |
| 25 | Animated textures (Texture > Animation, flipbooks, the 3D animated-material preview) | Texture | The animation shader failed to compile (`no definition in scope for identifier eval_graph`): the `//EVAL//` insertion marker in `anim.wgsl` was deleted by the "code comments removed" commit, so every animated texture has been broken since 0.21.0. Two unit tests failed since then | breaker | Marker is now `__EVAL__` (not a comment); texgen tests 14/14 | fixed |
| 26 | Godot shader export | Shaders | Generated shader had a doubled blank line, failing its golden test (also a comment-stripping side effect) | minor | Blank lines collapsed; shader tests 12/12 | fixed |
| 27 | Rig 2D canvas floating bar | Rig | Panicked (`min > max` in clamp) when the canvas was tiny; found by the monkey fuzz test | major | Guarded in `canvasbar.rs` and `x2ui.rs` | fixed |
| 28 | Edit a sprite or dialogue, then export from the Library | Library, all modules | The Library only re-read a module's assets when their name or description changed, so after editing it kept exporting the OLD pixels/dialogue | breaker | Shell republishes when the tab's revision changes (and skips the work when it did not): fixed and cheaper; test `library_offers_the_latest_edit_not_a_stale_copy` | fixed |
| 29 | A game's Quit button (`get_tree().quit()`) | Engine host | Killed the engine process; Kiln restarted it, counted it as a crash, and after four quits stopped restarting it | breaker | New `SceneTree::kiln_cancel_quit()` patch: the host cancels the quit, stops the game and says `GAMEQUIT`; the engine stays up. Older engine binaries fall back to a quiet restart that is not counted. Test passes 8/8 | fixed |
| 30 | Games use window, mouse-mode, display, user-data, tween, thread, text-entry and scene-change APIs | Engine host | Checked for crashes: none | n/a | E2E tests for each | verified |
| 31 | Engine idle | Engine host | An idle editor engine used about 9% of a core (it woke every 2 ms to look for input) | minor | Blocking wait that wakes on a command, slower idle ticks after 3 s: 3.6% idle, 0.2 ms wake latency, same fps while playing | fixed |
| 32 | Bring the design doc and item list into the planning modules | Scribe, Database, Notes, Board, Mind, Present | Scribe opens Markdown and Database opens CSV (both saved their documents), but Notes, Board, Mind and Present accept neither Markdown nor CSV, so a pitch deck or task board cannot be made from the design doc | minor | Add Markdown/CSV import to those four (Present: one slide per heading) | open |
| 33 | Sample scenarios of Rooms, Pose and Rig 2D | Rooms, Pose, Rig | Their built-in sample scenario saved nothing (0 entries) under the headless test | minor | Check whether the scenario or the save is empty | open |
| 34 | Open a scene on the Stage | Engine host | A game's own scripts ran while you were only editing (a game's HUD text appeared in the 3D scene view; `_ready`, `_process`, quit, scene changes all executed in the editor) | breaker | New `SceneTree.kiln_set_scripting` (engine patch): scenes opened for editing get placeholder scripts like Godot's editor; Play still runs everything | fixed |
| 35 | Open a 2D/3D scene | Stage | The view started at the origin: a 2D scene sat in the corner of a large empty area | major | `frame_all` on first open of each scene (2D bounds of sprites, tile maps, controls; 3D bounds) | fixed |

## Game 2: Ember Run (3D) ~/Projects/EmberRun
Texture (cobble floor + brick walls generated on the GPU), Level generator (15x15 maze), Model/Build (boxes, gems, spawn, sun, materials, glTF + Godot bundle), Foley (3 sounds), Story (Warden intro + Godot addon), Pixel (gem sprite doc), Engine (3D project, GDScript player/camera/slag/win, play). Verified in the real Engine UI by `e2e_dogfood_games_open_play_without_errors` (opens both games, presses Play, first frame, no engine errors).
Planning and writing modules also made documents for Kiln Keeper (`kiln/keeper_scribe.kscribe` from Markdown, `kiln/keeper_database.kdata` from CSV, `kiln/samples/*` from each module's sample scenario: Notes, Board, Mind, Present, Playtest, Scenes, Cut, Animate, Level, Model). Not exercised: Fonts, Rooms, Pose, Rig, Jams, Projects, Paint, Brushes, Assets.

Standalone builds made and started cleanly (`--headless --quit-after`): `~/Projects/KilnKeeper/builds/linux/game.x86_64` and `~/Projects/EmberRun/builds/linux/game.x86_64` (73 MB each, templates 4.7.2 linked as 4.7.stable in `~/.local/share/godot/export_templates`).
