# Kiln Kit

Game systems made by Kiln, written in plain GDScript. Every one is an optional plugin: a new project has none, a game ships only the ones you switched on, and they live in your project so it still opens in Godot.

## Writing your own plugin
In Kiln: Engine > Kits & Hub > Plugins > "+ New plugin" makes `addons/<id>/` with a `kiln_plugin.json` (`id`, `name`, `description`, `version`, `requires` (built-in plugin ids), `autoload` {Name: file}) and a starter script. Switch it on to register the autoload; a plugin that is off is left out of exports.
- Add an event command: `KilnEvents.register_command("my_command", func(c: Dictionary) -> void: ...)` (the handler may `await`). Built-in plugins add their commands this way too (shop, battle, quest, cutscene, ...), so the events core carries none of their code.
- Keep your plugin's state yourself, give it `get_state()` / `set_state(data)` and, when KilnSave is in the game, `KilnSave.register("my_plugin", get_state, set_state)` so it saves with every slot (docs/architecture.md). Read data from `res://kiln/*.json`.
- Mods (KilnMods) merge data on top of a plugin's data when the plugin calls `KilnMods.merged("kind", base)`.
- Exports leave out editor-only files (`kiln/stage.json`, notes, `.kn` sources, translator files, `*_optimised/` copies) and the folders of switched-off plugins; the Export presets window shows what goes in.

| Autoload | What it does |
|---|---|
| KilnSave | save slots with thumbnails, autosave, migrations, settings, the game's switches, variables and flags, and `register()` for packages that save their own state |
| KilnNarration | text box with typewriter, name and portrait, choices, backlog, auto/skip, fades, shake, toasts; the characters (`KilnNarration.cast`) |
| KilnEvents | runs command lists (text, choices, switches, variables, conditions, loops, warps, sounds...) |
| KilnMaps | map changes with fade, spawn points, camera limits |
| KilnGallery | CGs, scene replays and music, what the player unlocked, the build's censor mode |
| KilnCreatedPortraits | keeps portraits made in a KilnCharacterCreator |
| KilnBuildLanguage | a one-language build plays in that language |

Nodes: `KilnEvent` (Area2D), `KilnPlayer`, `KilnWarp`, `KilnSpawn`, `KilnGalleryView`, `KilnMusicRoom`, `KilnCharacterCreator`.
Edit characters, moments, events and build profiles in Kiln (Engine > Kits & Hub). Characters are a Godot resource (`res://kiln/cast.tres`); the rest is JSON in `res://kiln/` and `res://events/`.

## KilnInventory (items, money, equipment) · KilnShops · KilnCrafting
Items live in `res://kiln/items.json`, a list of `{"id", "name", "desc", "price", "max", "kind", "sell", "slot", "stats", "use", "consume"}`. Inventory keeps what is carried (`carried`), the money (`money`, shown as `currency_name`) and what is worn (`worn`) itself; `get_state()` / `set_state()`, saved with KilnSave slots when KilnSave is there.
- `give(id, n)` stops at the item's `max` (default 99) and returns how many fit. `take`, `count`, `gold`, `add_gold`, `spend`.
- Equipment: an item with a `slot` can be `equip`ped for an owner (default `player`); `stat("attack", owner)` adds the owner's base variable `<owner>.<stat>` to the `stats` of everything worn. Equipping keeps the item in the bag; one copy is worn by one owner at a time, and a worn item comes off when its last copy leaves the bag.
- `use(id)` runs the item's `use` event commands and consumes it unless `"consume": false`.
- `open_inventory(owner)` shows the bag. Shops and crafting use the same window (`open_list_window`, `add_row`, `say`, `refresh_window`). Esc or the Close button leaves. Event command `{"c": "inventory"}`.
- **KilnShops** (package Shops, needs Inventory): `buy(id, n, price)` / `sell(id, n)` return `{ok, reason}`; reasons are `gold`, `full`, `unknown`, `unsellable`, `missing`. Selling pays `sell_ratio` (half) of the price; keys and `"sell": false` items cannot be sold. `open_shop({"title", "stock": ["potion", {"item": "sword", "price": 40, "stock": 1}], "id": "smithy", "sell": true})`; give a shop an `id` to keep limited stock across saves. Event command `{"c": "shop", ...}`.
- **KilnCrafting** (package Crafting, needs Inventory): an item's `craft` recipe `{"ingredients": {"herb": 2}, "yields": 1, "station": "camp"}`; `can_craft(id)` (room for the whole yield too), `craft(id)`, signal `crafted`, `open_crafting(station, title)`. Event command `{"c": "craft", "station": "camp"}`.
## KilnBattle (turn-based battles)
Data lives in `res://kiln/battle.json` with `actors`, `enemies`, `skills`, `states` and `troops` (the header of `battle.gd` shows every field).
- Actors have `hp`, `mp`, `stats` (attack, defense, magic, speed, luck), `skills`, `growth` per level and `exp_base`. Their level, exp, hp and mp are kept in the save (`actor:<id>` flag), so health carries from fight to fight; `heal_party()` resets it. Equipment from KilnInventory adds its `stats` when that kit is installed.
- Enemies have `hp`, `stats`, `exp`, `gold`, `drops` (`{"item", "chance"}`), weighted `actions` (`hp_below`, `turn_min`, `state_missing` conditions), `weak` / `resist` element factors, `immune` states and `resist_states`.
- Skills: `type` damage, heal, revive or states; `target` one_foe, all_foes, one_ally, all_allies, self; `mp`, `stat`, `base`, `scale`, `element`, `hit`, `states` to inflict (`state`, `chance`, `turns`), `cures`. Attack and Guard exist without being declared.
- States: `turns`, `dot` (fraction of max hp per turn, negative heals), `mods` (stat multipliers), `skip`, `no_skills`, `wake_on_hit`, `confuse`.
- Troops: `enemies`, `can_escape`, `win` / `lose` / `escape` event lists. Items with a `skill` field are usable in battle.
- Event command `{"c": "battle", "troop": "slimes", "party": ["hero"], "can_lose": false, "on_win": [], "on_lose": [], "on_escape": []}`: runs the fight, stores `win`, `lose` or `escape` in the variable `battle_result`, runs the matching list (the command's, else the troop's). A loss with no list and no `can_lose` sets the switch `game_over`. Defeat scenes are just event lists.
- From code: `await KilnBattle.run("slimes", ["hero"])`. Set `auto = true` for a battle that plays itself, `show_ui = false` for no window, `step_delay` for the pace.

## KilnTime (clock, calendar, schedules)
The calendar is a `KilnCalendar` resource, `res://kiln/time.tres` (see `kiln_time/README.md`). KilnTime keeps the day and minute itself (`get_state()` / `set_state()`, saved with KilnSave slots when it is there). Place `KilnDayLight`, `KilnClockLabel` and `KilnCalendarView` nodes where you want them.
- `advance(minutes)`, `advance_to("18:00")` (next time it is 18:00), `advance_days(n, "07:00")`, `set_time(day, minute)`; signals `minute_changed`, `hour_changed`, `phase_changed`, `day_changed`.
- `weekday()`, `month_name()`, `day_of_month()`, `year()`, `phase()`, `holiday()`, `clock_text()`; each takes an optional day to look at another one.
- Schedules: a `KilnSchedule` set on each `KilnNPC`; `where(schedule)` returns the entry that applies now (first matching `days` / `from` / `to`, overnight ranges wrap, an entry with no days and no hours is the fallback).
- Event commands: `{"c": "advance_time", "minutes": 30}` / `{"to": "18:00"}` / `{"days": 1, "at": "07:00"}` and `{"c": "set_time", "day": 3, "time": "07:00"}`.

## KilnQuests (quests and journal)
`res://kiln/quests.json`: `{"find_cat": {"title", "desc", "steps": [{"id", "text"}], "reward": {"gold", "items": {"potion": 2}, "commands": []}}}`. KilnQuests keeps every started quest itself (`records`, `get_state()` / `set_state()`, saved with KilnSave slots when it is there). Rewards are paid by a `KilnQuestRewards`: the default gives gold and items through Inventory when it is installed (and warns when items do not fit) and runs the reward commands through KilnEvents; extend it and point Project Settings > `kiln/quests/rewards` at your script to pay with your own systems.
- `start`, `finish_step(id, step_id)` (the next step when none is given; the last step completes the quest and pays), `complete`, `fail`, `state_of`, `current_step`, `list(state)`; signals `started`, `updated`, `completed`, `failed`.
- `await KilnQuests.open_journal()` shows Active / Done / Failed tabs with each quest's steps ticked.
- Event command: `{"c": "quest", "id": "find_cat", "op": "start" | "step" | "advance" | "complete" | "fail", "step": "ask"}`.

## KilnRelations (relationship points)
Characters are a `KilnPeople` resource, `res://kiln/relations.tres` (see `kiln_relations/README.md`). KilnRelations keeps points and talk days itself (`get_state()` / `set_state()`, saved with KilnSave slots when it is there); gifts take their item through a replaceable `KilnGiftHandler`. A `KilnRelationsPanel` node lists everyone met.
- `points`, `level`, `next_level_at`, `add`, `set_points` (clamped to `max`), `talk` (once per KilnTime day), `gift(id, item)` (liked doubles, disliked subtracts; takes the item). Signals `changed`, `level_changed`.
- Event command: `{"c": "relation", "who": "mira", "add": 5}` or `"set"`, `"talk": true`, `"gift": "flower"`.

## KilnAchievements (achievements)
Goals are a `KilnGoals` resource, `res://kiln/achievements.tres` (see `kiln_achievements/README.md`). The game earns them with `grant(id)`, `progress(id, value)` or `add_progress(id)`; a goal with `needs` is earned once every goal it lists is. Project Settings `kiln/achievements/scope` keeps earned goals for the player (`user://achievements.json`, default) or per save slot (KilnSave, or `get_state()` / `set_state()`). New goals are shown through a replaceable `KilnAchievementNotifier` (default: Narration's toast). Signals `achieved`, `progressed`.

## KilnGallery (gallery, replays, music room)
See `kiln_gallery/README.md`. Unlocks are kept for the player (`user://gallery.json`) or per save slot (Project Settings `kiln/gallery/scope`).
- A `KilnGalleryView` lists the moments: locked cards show their `thumb` as a black silhouette (`silhouettes = false` for plain `???`), `show_unlock_all = true` adds an Unlock all switch.
- A moment with `"options": [{"label": "Swimsuit", ...}]` asks which version to replay; `replay_starting(id, option)` tells the game which, so it can set its own state.
- A moment of `"kind": "image"` opens a full-screen viewer (`"pages"` for a set), `"scene"` changes scene, `"dialogue"` plays a .kdlg through KilnDialogueBox.
- `res://kiln/music.json`: `[{"id", "title", "artist", "path", "unlock": "always" | a moment id}]`. `KilnMusicRoom` lists open tracks, `???` for locked ones; `voices = true` lists the cast's voice clips instead.

## KilnPuzzle (match-three boards)
Boards live in `res://kiln/puzzles.json`: `{"gems": {"width": 8, "height": 8, "colors": 5, "moves": 20, "target": 1000, "layout": ["...#"]}}` (`#` is a blocked square). `await KilnPuzzle.run("gems")` shows the board and returns `win`, `lose` or `quit`. Events can use `{"c": "puzzle", "id": "gems", "on_win": [...], "on_lose": [...]}`. `KilnPuzzle.best(id)` is the best score; `puzzle_result` and `puzzle_score` are shared variables.

## KilnMods (mod loading)
Players drop `.zip` packs (or a `.pck` with a same-named `.json` manifest beside it) in a `mods` folder next to the game or in the user folder. Inside a pack, everything lives under `res://kiln_mods/<id>/`: `mod.json` (`id`, `name`, `version`, `author`, `requires`, `order`, `script`), and optional `items.json`, `battle.json`, `quests.json`, `relations.json`, `music.json`, `moments.json`, `cast.json`, `i18n/<lang>.json` (`{"original line": "translation"}`, added to Godot's translations).
- Mod data is merged on top of the game's own: same `id` (or key) replaces, new ones are added. Files in the pack that use the game's own paths replace those files. `KilnInventory`, `KilnBattle`, `KilnQuests`, `KilnRelations`, `KilnGallery` and the characters (`KilnNarration.cast`) pick it up by themselves, and the language tables join Godot's translations.
- Load order is `order` then id; `requires` waits for the listed mods and a missing one keeps the mod out (reported in `KilnMods.errors`). A `script` is instanced and gets `mod_ready(mods)`.
- New mods start enabled; `set_enabled(id, false)` keeps a mod out from the next start (setting `mods_disabled`). `await`-free `open_manager()` shows a window with a checkbox per mod. Mods can run code: only install packs you trust.
- Your own tools: `KilnMods.merged("items", base)` and `extra(kind)` give a kit of your own the same merge.

## Story variables are shared
A Story (.kdlg) dialogue played by `KilnDialogueBox` (or the `dialogue` event command) keeps its variables to itself unless Share Variables is on (`"share_vars": true` in the command): then it reads the KilnSave variables with the same names at the start and writes every change back.

## KilnJiggle (secondary motion)
- Add a `KilnJiggle` node as a child of a Node2D or Node3D part (hair tuft, ear, tail, charm). When whatever it hangs from moves, the part lags, overshoots and settles. `preset` is `hair`, `tail`, `ear`, `chest`, `skirt`, `cloth` or `jelly`; `wobble`, `damping`, `strength`, `limit` and `squash` (2D stretch) override it. `impulse(direction, amount)` kicks it, `push(drive, delta)` drives it yourself, `is_settled()` says it has stopped.
- `KilnJiggle.chain(skeleton, "Hair1", "Hair4", "hair", {"stiffness": 0.5})` sets up Godot's own spring bones on a skeleton (one simulator, one chain per call); `KilnJiggle.apply(skeleton, [{"root", "end", "preset", ...}])` does a list. `KilnJiggle.available()` is false on an engine without spring bones.

## KilnLipSync (mouths that follow the voice)
- A `KilnLipSync` node moves a `TextureRect`, `Sprite2D` or `Sprite3D` through `textures` (closed, half, open) or a `MeshInstance3D` blend shape named by `blend_shape`, following the loudness of the voice bus (or `player`). `start_text("line")` drives it from the written text when there is no voice. `feed(level)` drives it from your own source.
- Helpers: `KilnLipSync.level_from_db`, `quantize`, `text_timeline`, `envelope_from_wav(stream, fps)`.
- The visual novel kit uses it by itself: while a character's voice plays, their sprite switches to the cast portraits `<face>_half` and `<face>_open` when those exist (`KilnVN.lip_sync = false` turns it off).

## KilnCutscene (timeline)
`res://kiln/cutscenes/<id>.json` has `length`, `skippable` and `tracks`: `property` (camera and anything else, with keys, ease and values as numbers, [x, y], [x, y, z], [r, g, b, a] or "#rrggbb"), `animation` (AnimationPlayer name and blend), `line` (subtitle with `who`, `text`, `voice`, `hold`; text goes through Godot's `tr()`), `audio`, `event` (event commands) and `call` (a method). Node paths are relative to the current scene.
- `await KilnCutscene.play("intro")` returns true when it was skipped. Escape skips to the end state: properties jump to their last value and the event, call and animation keys that had not fired still do.
- `seek(t)` and `step(dt)` with `test_mode = true` let a test drive it. Event command: `{"c": "cutscene", "id": "intro"}`.

## Graphics quality (built into Kiln's engine, no package)
Project > Graphics in Kiln writes a preset (Low, Medium, High, Ultra, Mobile, Web, Pixel art) into project.godot and every preset into `res://kiln/graphics.tres` (a `KilnGraphicsPresets`; another file can be set in Project Settings > kiln/graphics/presets). Every game has the `KilnQuality` singleton: `KilnQuality.apply("Low")` changes anti-aliasing, 3D scale, shadows, ambient occlusion, reflections, fog, global illumination, texture sharpness and level of detail at once, remembers the choice in `user://kiln_graphics.cfg` and applies it on the next start (`current()`, `names()`, signal `applied`). Scene effects a lower preset turned off come back with a higher one. The renderer itself changes on the next start.
