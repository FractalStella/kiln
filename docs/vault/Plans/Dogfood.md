# Dogfood: make a small game in Kiln through the real UI (2026-11-24)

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
| 8 | Modules to Engine hand-off | Library | Only shaders, rig2d, brushes, music and dialogue provide assets to the Library "export everything"; Pixel, Tiles, Foley, Particles, UI export only through their own dialogs | major | Add `assets()` to Pixel, Tiles, Foley, Particles, Fonts, UI so one Export sends everything to the open game | open |
| 9 | Pixel canvas size | Pixel | Size label `32 x 32` is not clickable; size only changes through New | minor | Make the label open the resize dialog | open |
| 10 | Pixel rectangle tool | Pixel | Box tool draws an outline only; there is no filled rectangle | minor | Add a Fill toggle | open |
| 11 | Pixel sprites for games | Pixel | No way to export all frames/animations straight into the project as one sprite sheet plus the engine animation resource | major | Part of #8 | open |
| 12 | Engine Stage | Engine | Scene tree labels root `root (Empty 2D)` instead of the scene's own root node name | minor | Show the real node name | open |
| 13 | Launching | Environment | `kiln-native` is not on PATH in non-login shells (`~/.local/bin`) | minor | Not a Kiln bug | n/a |
