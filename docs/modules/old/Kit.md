# Kiln Kit (R5): game systems for the Engine
- Source: godot/addons/kiln_<id>/ (one package per folder, with kiln_plugin.json; plain GDScript), src/modules/engine/core/hub.rs (the project and content pages), tests: tools/kit_test.sh + tests/kit_fixture (runs the 362 `ok` checks of tests/kit_fixture/tests/runner.gd inside the real engine, no window).
- See [[Modules/Engine]] · [[GDScript]]

## What gets installed (Forge > Project > Packages)
Each package goes to `res://addons/kiln_<id>/`, autoloads (from its kiln_plugin.json) are written into game.kgame (restart the engine afterwards). Projects stay normal Godot projects.
- **KilnSave** (save.gd): slots + thumbnails, autosave (slot 0), versioned payload + migrations, collectors/restorers for extra data, settings (user://kiln_settings.json: text speed, auto delay, volumes, fullscreen, content filters...), shared state: switches, variables, items, seen lines, unlocked moments, flags.
- **KilnNarration** (narration.gd): text box (typewriter, name, portrait, bbcode), choices (keyboard/gamepad focus), backlog, Auto/Skip (skip-read-only unless the setting says otherwise), fade, shake, toast, `test_mode` for automated tests.
- **KilnEvents** (events.gd) + **KilnEvent** node (event_node.gd): RPG-Maker-style command lists in JSON: text, choice, if/else with conditions (switch/var/item/moment/flag, all/any/not), loop/break, label/jump, set/toggle switch, set var (= += -= *= /=, rand), items, wait, warp, fade, shake, sounds/music, set property, call, Story dialogue (.inkjson via the Story add-on), unlock/play moment, save, common event, emit, end. Event pages with triggers action/touch/auto/parallel and `once`.
- **KilnMaps** (maps.gd) + KilnPlayer, KilnWarp, KilnSpawn: map change with fade, spawn markers, camera limits from TileMapLayer bounds. Collisions: walls on layer 1 (TileSet physics from the Tiles module's "solid" tiles), player layer 2, events/warps layer 4.
- **KilnGallery** (kiln_gallery: gallery.gd, KilnGalleryView, KilnPictureViewer, KilnMusicRoom): moments, unlocks kept for the player, gallery with tag filter and completion %, the build's censor mode. Characters are KilnCharacter resources in res://kiln/cast.tres, run by KilnNarration.cast (kiln_narration/cast.gd).

## Data edited in Kiln (Forge pages: Packages, Cast, Moments, Ledger, Build, Events, Text boxes, Areas, Animated, Gacha, Text, Project, Achievements, Data, Templates, Cutscenes, Installed, Packages)
- Cast `res://kiln/cast.tres` (KilnCharacters), Moments `kiln/moments.json` (kind scene/events/dialogue/image, path, pages (an image moment: all its pictures, path = the first), tags, rarity, thumb, censor variants), Fire profiles `kiln/fire.json`, events `res://events/*.json` (`events/common/` = common events).
- Ledger tab: scans every event for Unlock commands, lists moments with their sources, warns about moments never unlocked and unknown ids.
- Build page ("Build profiles", code name `HTab::Fire`, data `kiln/fire.json`): per profile (export preset, left-out tags, censor mode, languages): stages a copy of the project in data_dir/engine/stage/<profile>, deletes files of left-out moments (and the uncensored file when a censor variant exists), writes kiln/build.json, exports with Godot (needs godot on PATH + export templates, like the Projects Release tab).

## The workflow words
Cast = characters (cast.tres) · Moments = content pieces (moments.json) · Flow = event files + Story (.inkjson) dialogues · Ledger = generated unlock registry (+ gallery) · Fire = build profiles (the Build page in the Hub). Anvil (live reload while you edit) is not built.

## Play now runs the game as the real current scene
Host Play adds the scene to the root window and captures the root viewport, so change_scene, get_tree().current_scene, autoload state (reloaded each Play) behave like a real run.

## R7 add-ons
- VN (`KilnVN`): sprites/backgrounds/voice commands run from events, rollback, read marks, skip-read. The stage is saved with every slot.
- Loading a slot (`KilnSave.loading`): events, the line or choice on screen, conversations, cutscenes and battles stop, so nothing of the old game touches the loaded one. `KilnEvents.run` returns false when that happened.
- Checks: `tests/kit_fixture/tests/runner.gd`, and `faults.gd` with one check for each fault the audit of 25 December 2026 found (`tools/kit_test.sh`).
- Hub tabs Gacha/Text live in src/modules/engine/core/studio.rs; Fire ships via `ship()` in hub.rs (zip, patch_from, steam_app, itch, notes → CHANGELOG.txt, per_language, kiln/builds.json).
- Tests: tools/kit_test.sh runs the kit fixture (all 362 checks of runner.gd).
- **KilnInventory** (inventory.gd, kit `inventory`; shops and crafting are the `shops` and `crafting` kits): item list in kiln/items.json, money, buy/sell with price and stack rules, equipment with stats, usable items, shop and bag windows, `shop` and `inventory` event commands. Tested in tests/kit_fixture (24 checks).
- **KilnBattle** (battle.gd), **KilnTime** (time.gd), **KilnQuests** (quests.gd), **KilnRelations** (relations.gd), **KilnCutscene** (cutscene.gd): data in kiln/*.json, each mirrors its state into KilnSave variables or flags so event conditions work; event commands battle, quest, relation, advance_time, set_time, cutscene. **KilnJiggle** (jiggle.gd) and **KilnLipSync** (lipsync.gd) are classes, not autoloads. KilnGallery gained silhouettes/options/image viewer/unlock-all and KilnMusicRoom (music_room.gd). Details and data shapes: godot/kit/README.md. Tests: 130+ checks in tests/kit_fixture/tests/runner.gd.
- **Plugins, not built in (owner rule 2026-11-25):** the engine stays blank; every kit is an opt-in plugin, a new project has none, exports carry only what is switched on. Event commands are registered by the plugin that owns them (`KilnEvents.register_command`), not written into events.gd. Own plugins: `addons/<id>/kiln_plugin.json` (src/modules/engine/assets/plugins.rs; Hub tab "Plugins", + New plugin scaffolds a starter). Exports: src/modules/engine/project/lean.rs adds an exclude filter for editor-only files and switched-off plugin folders to every export preset before a build and shows the numbers in the presets window.


## Changes from the 2026-11-29 sweeps

- Card 238: Shows which modules a project uses.
- Card 240: Larger Add a module window.
- Card 246: No repeated asking where to save or whether to use Git.
- Card 257: Moving and reordering modules on the wall.
- Card 269: Tabs can be reordered and grouped.
- Card 270: Recent files only from the current project.
- Card 282: Clearer colour use.
- Card 283: Better next steps after importing.
- Card 284: Left-aligned text in the beginner guide.
- Card 285: Project overview on Home.
- Card 288: Forge loads for projects that can use it.
- Card 290: Home widgets per module.
- F5: rename a saved file from the File menu.
- F7: sign-in waits for a click.
- F11 (partly): shared key map in the main lists.
- F12: Ctrl+Z works while a control has focus.
- F13: popup lists keep a usable height.
- F14: app-wide volume and mute.
- F15: Home counts say when they stop early.
- F19: module groups can be reordered.
- F20: GitHub key kept in the system password store where there is one.
- F21: Home re-reads only changed boards.
- G1: top bar no longer overlaps.
- G3: a new project no longer lists built-ins as yours.
- G9: no second File menu.
- G10: one Export button and window.
- G11: on-screen instructions trimmed.
- G13: settings in one place.
- G14 (partly): Undo and Redo placement.
- G21 (partly): greyed buttons say why.
- Source: the owner's board cards of 2026-11-30. These are app-wide (home, shell, menus), not the R5 game kit. Searched 2026-12-05: code found for each (238 = Home's IN THIS PROJECT cards, `home.rs` `project_card`); behaviour was not run.
- **KilnMods** (mods.gd): see godot/addons/kiln_mods/README.md (reviewed 2026-12-11; keeps its own off-list in user://mods.cfg, needs only kiln_base).
- **kiln_base**: what several packages share (`KilnWindow`, `KilnKept`, `KilnHandler`; see its README). It has no autoload: it comes along with the packages that name it in `requires`.
