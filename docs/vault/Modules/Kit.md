# Kiln Kit (R5): game systems for the Engine
- Source: assets/kit/*.gd (runtime, plain GDScript), src/modules/engine/hub.rs (the "Kits & Hub" window), tests: tools/kit_test.sh + tests/kit_fixture (runs 23 checks inside the real engine, no window).
- See [[Modules/Engine]] · [[Ember]] · [[Engine]] · [[Gaps]]

## What gets installed (Engine > Kits & Hub > Kits)
Files go to `res://addons/kiln_kit/`, autoloads are written into project.godot (restart the engine afterwards). Projects stay normal Godot projects.
- **KilnSave** (save.gd): slots + thumbnails, autosave (slot 0), versioned payload + migrations, collectors/restorers for extra data, settings (user://kiln_settings.json: text speed, auto delay, volumes, fullscreen, content filters...), shared state: switches, variables, items, seen lines, unlocked moments, flags.
- **KilnUI** (ui.gd): text box (typewriter, name, portrait, bbcode), choices (keyboard/gamepad focus), backlog, Auto/Skip (skip-read-only unless the setting says otherwise), fade, shake, toast, `test_mode` for automated tests.
- **KilnEvents** (events.gd) + **KilnEvent** node (event_node.gd): RPG-Maker-style command lists in JSON: text, choice, if/else with conditions (switch/var/item/moment/flag, all/any/not), loop/break, label/jump, set/toggle switch, set var (= += -= *= /=, rand), items, wait, warp, fade, shake, sounds/music, set property, call, Story dialogue (.kdlg via the Story add-on), unlock/play moment, save, common event, emit, end. Event pages with triggers action/touch/auto/parallel and `once`.
- **KilnMaps** (maps.gd) + KilnPlayer, KilnWarp, KilnSpawn: map change with fade, spawn markers, camera limits from TileMapLayer bounds. Collisions: walls on layer 1 (TileSet physics from the Tiles module's "solid" tiles), player layer 2, events/warps layer 4.
- **KilnHub** (hub.gd) + KilnGallery (gallery.gd): cast, moments, ledger of unlocks, gallery with tag filter and completion %, build profile (excluded tags, censor variant) and the player's own content filters.

## Data edited in Kiln (Hub window)
- Cast `res://kiln/cast.json`, Moments `kiln/moments.json` (kind scene/events/dialogue, path, tags, rarity, tier, thumb, censor variants), Fire profiles `kiln/fire.json`, events `res://events/*.json` (`events/common/` = common events).
- Ledger tab: scans every event for Unlock commands, lists moments with their sources, warns about moments never unlocked and unknown ids, writes `kiln/ledger.json`.
- Fire tab: per profile (export preset, left-out tags, censor mode, languages, tier): stages a copy of the project in data_dir/engine/stage/<profile>, deletes files of left-out moments (and the uncensored file when a censor variant exists), writes kiln/build.json, exports with Godot (needs godot on PATH + export templates, like the Projects Release tab).

## The workflow words
Cast = characters (cast.json) · Moments = content pieces (moments.json) · Flow = event files + Story (.kdlg) dialogues · Ledger = generated unlock registry (+ gallery) · Fire = build profiles. Anvil (live reload while you edit) is not built.

## Play now runs the game as the real current scene
Host Play adds the scene to the root window and captures the root viewport, so change_scene, get_tree().current_scene, autoload state (reloaded each Play) behave like a real run.

## R7 add-ons
- VN (`KilnVN`): sprites/backgrounds/voice commands run from events, rollback, read marks, skip-read. i18n (`KilnI18n`): key = `t_` + first 12 hex of md5(text) (Rust `studio::text_key` is tested to match). Censor + scene player: classes without autoloads. Gacha (`KilnGacha`): data in kiln/gacha.json. Online (`KilnOnline`): kiln/online.json; env `KILN_TEST_SERVER` overrides the address.
- Server: `kiln-rs --serve [--port --data --host]` (src/server/mod.rs): SQLite users/sessions/saves, argon2id, in-memory rooms, 4 MB body cap, 64 slots.
- Hub tabs Gacha/Online/Text live in src/modules/engine/studio.rs; Fire ships via `ship()` in hub.rs (zip, patch_from, steam_app, itch, notes → CHANGELOG.txt, per_language, kiln/builds.json).
- Tests: tools/kit_test.sh runs the kit fixture (53 checks) and the online test against a real server binary.
- **KilnText** (text.gd, kit `text`): text templates for dialogue and choices: variables, pronouns and agreeing verbs, nested if/elif/else, plurals, random picks, `lint`. Events fill them in after KilnI18n translates the line. Tested in tests/kit_fixture (20 checks).
- **KilnItems** (items.gd, kit `items`): item list in kiln/items.json, money, buy/sell with price and stack rules, equipment with stats, usable items, shop and bag windows, `shop` and `inventory` event commands. Tested in tests/kit_fixture (24 checks).
- **KilnBattle** (battle.gd), **KilnTime** (time.gd), **KilnQuests** (quests.gd), **KilnRelations** (relations.gd), **KilnCutscene** (cutscene.gd), **KilnMods** (mods.gd): data in kiln/*.json, each mirrors its state into KilnSave variables or flags so event conditions work; event commands battle, quest, relation, advance_time, set_time, cutscene. **KilnJiggle** (jiggle.gd) and **KilnLipSync** (lipsync.gd) are classes, not autoloads. KilnGallery gained silhouettes/options/image viewer/unlock-all and KilnMusicRoom (music_room.gd). Details and data shapes: assets/kit/README.md. Tests: 130+ checks in tests/kit_fixture/tests/runner.gd.
- **Plugins, not built in (owner rule 2026-11-25):** the engine stays blank; every kit is an opt-in plugin, a new project has none, exports carry only what is switched on. Event commands are registered by the plugin that owns them (`KilnEvents.register_command`), not written into events.gd. Own plugins: `addons/<id>/kiln_plugin.json` (src/modules/engine/plugins.rs; Hub tab "Plugins", + New plugin scaffolds a starter). Exports: src/modules/engine/lean.rs adds an exclude filter for editor-only files and switched-off plugin folders to every export preset before a build and shows the numbers in the presets window.

