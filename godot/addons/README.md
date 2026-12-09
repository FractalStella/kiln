# Kiln Kit

Game systems made by Kiln, written in plain GDScript. Every one is an optional plugin: a new project has none, a game ships only the ones you switched on, and they live in your project so it still opens in Godot.

## Writing your own plugin
In Kiln: Engine > Kits & Hub > Plugins > "+ New plugin" makes `addons/<id>/` with a `kiln_plugin.json` (`id`, `name`, `description`, `version`, `requires` (built-in plugin ids), `autoload` {Name: file}) and a starter script. Switch it on to register the autoload; a plugin that is off is left out of exports.
- Add an event command: `KilnEvents.register_command("my_command", func(c: Dictionary) -> void: ...)` (the handler may `await`). Built-in plugins add their commands this way too (shop, battle, quest, cutscene, ...), so the events core carries none of their code.
- Keep state in KilnSave (variables, switches, flags) so it saves and conditions can read it; read data from `res://kiln/*.json`.
- Mods (KilnMods) merge data on top of a plugin's data when the plugin calls `KilnMods.merged("kind", base)`.
- Exports leave out editor-only files (`kiln/stage.json`, notes, `.kn` sources, translator files, `*_optimised/` copies) and the folders of switched-off plugins; the Export presets window shows what goes in.

| Autoload | What it does |
|---|---|
| KilnSave | save slots with thumbnails, autosave, migrations, settings, and the shared game state (switches, variables, items) |
| KilnNarration | text box with typewriter, name and portrait, choices, backlog, auto/skip, fades, shake, toasts |
| KilnEvents | runs command lists (text, choices, switches, variables, conditions, loops, warps, sounds...) |
| KilnMaps | map changes with fade, spawn points, camera limits |
| KilnHub | cast, moments, the unlock ledger, build profile (content filters, censor variants) |

Nodes: `KilnEvent` (Area2D), `KilnPlayer`, `KilnWarp`, `KilnSpawn`, `KilnGallery`.
Edit cast, moments, events and build profiles in Kiln (Engine > Kits & Hub). Data is stored as JSON in `res://kiln/` and `res://events/`.

## KilnText (text templates)
Lines that adapt to the game's state. Dialogue and choices fill them in by themselves; call `KilnText.render(text, ctx)` anywhere else.
- `{gold}` a value: the call's own `ctx` first, then KilnSave variables, flags and switches.
- `{they:hero}` `{them:hero}` `{their:hero}` `{theirs:hero}` `{themself:hero}` pronouns of whoever the variable `hero` holds (`she`, `he`, `they`, `it`); `{They:hero}` capitalises.
- `{is:hero}` `{are:hero}` `{was:hero}` `{has:hero}` `{does:hero}` verbs that agree; `{s:hero}` gives "s" for she/he/it and nothing for they: `run{s:hero}`.
- `{if gold >= 10}..{elif met}..{else}..{end}` blocks, nested as deep as needed. Conditions: `name`, `not name`, `==`, `!=`, `>`, `>=`, `<`, `<=`, `item:key >= 2`, joined with `and` / `or`.
- `{#coins:coin|coins}` plural by the number in a variable (uses KilnI18n.tn when installed).
- `{~red|green|blue}` one of the options at random. `\{` and `\}` are literal braces.
- `KilnText.lint(text, ctx)` lists unclosed blocks, stray `{end}` and unknown values. Unknown tags stay in the text as they were written.

## KilnItems (items, money, shops)
Items live in `res://kiln/items.json`, a list of `{"id", "name", "desc", "price", "max", "kind", "sell", "slot", "stats", "use", "consume"}`. Counts are KilnSave items, so `give_item`, `take_item` and item conditions keep working. Money is the KilnSave variable named by `currency_var` (default `gold`).
- `KilnItems.buy(id, n, price)` / `sell(id, n)` return `{ok, reason}`; reasons are `gold`, `full`, `unknown`, `unsellable`, `missing`. Selling pays `sell_ratio` (half) of the price; keys and `"sell": false` items cannot be sold.
- `give(id, n)` stops at the item's `max` (default 99) and returns how many fit. `take`, `count`, `gold`, `add_gold`, `spend`.
- Equipment: an item with a `slot` can be `equip`ped for an owner (default `player`); `stat("attack", owner)` adds the owner's base variable `<owner>.<stat>` to the `stats` of everything worn. Equipping keeps the item in the bag.
- `use(id)` runs the item's `use` event commands and consumes it unless `"consume": false`.
- Windows: `open_shop({"title", "stock": ["potion", {"item": "sword", "price": 40, "stock": 1}], "id": "smithy", "sell": true})` and `open_inventory(owner)`. Give a shop an `id` to keep limited stock across saves. Esc or the Close button leaves.
- Event commands: `{"c": "shop", ...the same fields...}` and `{"c": "inventory"}`.

## KilnBattle (turn-based battles)
Data lives in `res://kiln/battle.json` with `actors`, `enemies`, `skills`, `states` and `troops` (the header of `battle.gd` shows every field).
- Actors have `hp`, `mp`, `stats` (attack, defense, magic, speed, luck), `skills`, `growth` per level and `exp_base`. Their level, exp, hp and mp are kept in the save (`actor:<id>` flag), so health carries from fight to fight; `heal_party()` resets it. Equipment from KilnItems adds its `stats` when that kit is installed.
- Enemies have `hp`, `stats`, `exp`, `gold`, `drops` (`{"item", "chance"}`), weighted `actions` (`hp_below`, `turn_min`, `state_missing` conditions), `weak` / `resist` element factors, `immune` states and `resist_states`.
- Skills: `type` damage, heal, revive or states; `target` one_foe, all_foes, one_ally, all_allies, self; `mp`, `stat`, `base`, `scale`, `element`, `hit`, `states` to inflict (`state`, `chance`, `turns`), `cures`. Attack and Guard exist without being declared.
- States: `turns`, `dot` (fraction of max hp per turn, negative heals), `mods` (stat multipliers), `skip`, `no_skills`, `wake_on_hit`, `confuse`.
- Troops: `enemies`, `can_escape`, `win` / `lose` / `escape` event lists. Items with a `skill` field are usable in battle.
- Event command `{"c": "battle", "troop": "slimes", "party": ["hero"], "can_lose": false, "on_win": [], "on_lose": [], "on_escape": []}`: runs the fight, stores `win`, `lose` or `escape` in the variable `battle_result`, runs the matching list (the command's, else the troop's). A loss with no list and no `can_lose` sets the switch `game_over`. Defeat scenes are just event lists.
- From code: `await KilnBattle.run("slimes", ["hero"])`. Set `auto = true` for a battle that plays itself, `show_ui = false` for no window, `step_delay` for the pace.

## KilnTime (clock, calendar, schedules)
`res://kiln/time.json` (all optional) sets the start, weekday names, `months` (`name`, `days`), `phases` (`name`, `from`), `holidays` and `schedules`. The clock lives in the save and is mirrored into the variables `time.day`, `time.hour`, `time.minute`, `time.weekday`, `time.phase`, `time.month`, `time.holiday`, so an event condition like `{"var": ["time.phase", "==", "Night"]}` works.
- `advance(minutes)`, `advance_to("18:00")` (next time it is 18:00), `advance_days(n, "07:00")`, `set_time(day, minute)`; signals `minute_changed`, `hour_changed`, `phase_changed`, `day_changed`.
- `weekday()`, `month_name()`, `day_of_month()`, `year()`, `phase()`, `holiday()`, `clock_text()`; each takes an optional day to look at another one.
- Schedules: `where("mira")` returns the entry that applies now (first matching `days` / `from` / `to`, overnight ranges wrap, an entry with neither is the default); `npcs_in(map)`. A `KilnNPC` with `schedule_id` and `schedule_map` shows only while its schedule puts it on that map and moves to the entry's `spawn`.
- Event commands: `{"c": "advance_time", "minutes": 30}` / `{"to": "18:00"}` / `{"days": 1, "at": "07:00"}` and `{"c": "set_time", "day": 3, "time": "07:00"}`.

## KilnQuests (quests and journal)
`res://kiln/quests.json`: `{"find_cat": {"title", "desc", "steps": [{"id", "text"}], "reward": {"gold", "items": {"potion": 2}, "commands": []}}}`. State is saved and mirrored into `quest.<id>` (`active`, `done`, `failed`, empty before it starts) and `quest.<id>.step`.
- `start`, `finish_step(id, step_id)` (the next step when none is given; the last step completes the quest and pays), `complete`, `fail`, `state_of`, `current_step`, `list(state)`; signals `started`, `updated`, `completed`, `failed`.
- `await KilnQuests.open_journal()` shows Active / Done / Failed tabs with each quest's steps ticked.
- Event command: `{"c": "quest", "id": "find_cat", "op": "start" | "step" | "advance" | "complete" | "fail", "step": "ask"}`.

## KilnRelations (relationship points)
`res://kiln/relations.json`: `{"mira": {"name", "max", "levels": [{"name": "Friend", "at": 20}], "likes": [], "dislikes": [], "gift": 5, "talk": 2}}`. Points are the variable `rel.<id>` and the level name `rel.<id>.level`.
- `points`, `level`, `next_level_at`, `add`, `set_points` (clamped to `max`), `talk` (once per KilnTime day), `gift(id, item)` (liked doubles, disliked subtracts; takes the item). Signals `changed`, `level_changed`.
- Event command: `{"c": "relation", "who": "mira", "add": 5}` or `"set"`, `"talk": true`, `"gift": "flower"`.

## Gallery, scene options and music room (KilnHub)
- Locked cards in `KilnGallery` show their `thumb` as a black silhouette (`silhouettes = false` for plain `???`). `show_unlock_all = true` adds an Unlock all switch (stored as the setting `gallery_unlock_all`, also `KilnHub.set_unlock_all(on)`); `unlock_everything()` and `lock_all()` change the ledger itself.
- A moment with `"options": [{"label": "Swimsuit", "vars": {"outfit": "swim"}, "switches": {}}]` asks which version to replay and sets those variables first (`play_moment(id, option)`).
- A moment of `"kind": "image"` opens a full-screen viewer; `"pages": [paths]` makes it a set (click or arrow keys step, right click goes back, Escape closes).
- `res://kiln/music.json`: `[{"id", "title", "artist", "path", "unlock": "always" | a moment id}]`. `KilnMusicRoom` (add it to any scene) lists open tracks, `???` for locked ones, with Stop, Loop and auto-next. Unlock one with `KilnHub.unlock_track(id)` or `{"c": "unlock", "track": "id"}`.

## KilnPuzzle (match-three boards)
Boards live in `res://kiln/puzzles.json`: `{"gems": {"width": 8, "height": 8, "colors": 5, "moves": 20, "target": 1000, "layout": ["...#"]}}` (`#` is a blocked square). `await KilnPuzzle.run("gems")` shows the board and returns `win`, `lose` or `quit`. Events can use `{"c": "puzzle", "id": "gems", "on_win": [...], "on_lose": [...]}`. `KilnPuzzle.best(id)` is the best score; `puzzle_result` and `puzzle_score` are shared variables.

## KilnMods (mod loading)
Players drop `.zip` packs (or a `.pck` with a same-named `.json` manifest beside it) in a `mods` folder next to the game or in the user folder. Inside a pack, everything lives under `res://kiln_mods/<id>/`: `mod.json` (`id`, `name`, `version`, `author`, `requires`, `order`, `script`), and optional `items.json`, `battle.json`, `quests.json`, `relations.json`, `music.json`, `moments.json`, `cast.json`, `i18n/<lang>.json`.
- Mod data is merged on top of the game's own: same `id` (or key) replaces, new ones are added. Files in the pack that use the game's own paths replace those files. `KilnItems`, `KilnBattle`, `KilnQuests`, `KilnRelations`, `KilnHub` and `KilnI18n` pick it up by themselves.
- Load order is `order` then id; `requires` waits for the listed mods and a missing one keeps the mod out (reported in `KilnMods.errors`). A `script` is instanced and gets `mod_ready(mods)`.
- New mods start enabled; `set_enabled(id, false)` keeps a mod out from the next start (setting `mods_disabled`). `await`-free `open_manager()` shows a window with a checkbox per mod. Mods can run code: only install packs you trust.
- Your own tools: `KilnMods.merged("items", base)` and `extra(kind)` give a kit of your own the same merge.

## Story variables are shared
A Story (.kdlg) dialogue played by the `dialogue` event command reads the KilnSave variables that have the same name as its own variables at the start, and writes every change back, so the same `gold` or `mood` works in events, conditions and Story. Add `"share_vars": false` to the command to keep a dialogue's variables to itself.

## KilnJiggle (secondary motion)
- Add a `KilnJiggle` node as a child of a Node2D or Node3D part (hair tuft, ear, tail, charm). When whatever it hangs from moves, the part lags, overshoots and settles. `preset` is `hair`, `tail`, `ear`, `chest`, `skirt`, `cloth` or `jelly`; `wobble`, `damping`, `strength`, `limit` and `squash` (2D stretch) override it. `impulse(direction, amount)` kicks it, `push(drive, delta)` drives it yourself, `is_settled()` says it has stopped.
- `KilnJiggle.chain(skeleton, "Hair1", "Hair4", "hair", {"stiffness": 0.5})` sets up Godot's own spring bones on a skeleton (one simulator, one chain per call); `KilnJiggle.apply(skeleton, [{"root", "end", "preset", ...}])` does a list. `KilnJiggle.available()` is false on an engine without spring bones.

## KilnLipSync (mouths that follow the voice)
- A `KilnLipSync` node moves a `TextureRect`, `Sprite2D` or `Sprite3D` through `textures` (closed, half, open) or a `MeshInstance3D` blend shape named by `blend_shape`, following the loudness of the voice bus (or `player`). `start_text("line")` drives it from the written text when there is no voice. `feed(level)` drives it from your own source.
- Helpers: `KilnLipSync.level_from_db`, `quantize`, `text_timeline`, `envelope_from_wav(stream, fps)`.
- The visual novel kit uses it by itself: while a character's voice plays, their sprite switches to the cast portraits `<face>_half` and `<face>_open` when those exist (`KilnVN.lip_sync = false` turns it off).

## KilnCutscene (timeline)
`res://kiln/cutscenes/<id>.json` has `length`, `skippable` and `tracks`: `property` (camera and anything else, with keys, ease and values as numbers, [x, y], [x, y, z], [r, g, b, a] or "#rrggbb"), `animation` (AnimationPlayer name and blend), `line` (subtitle with `who`, `text`, `voice`, `hold`; text goes through KilnI18n and KilnText), `audio`, `event` (event commands) and `call` (a method). Node paths are relative to the current scene.
- `await KilnCutscene.play("intro")` returns true when it was skipped. Escape skips to the end state: properties jump to their last value and the event, call and animation keys that had not fired still do.
- `seek(t)` and `step(dt)` with `test_mode = true` let a test drive it. Event command: `{"c": "cutscene", "id": "intro"}`.

## KilnReport (crash and error reports)
Add the plugin and every script, engine and shader error is saved as `user://reports/report_<time>_<n>.json` with the message, script line, call stack, the last log lines, the OS, graphics card, memory, engine and game version. Nothing is sent by itself. `await KilnReport.send_pending("https://your.server/report")` posts the waiting files and deletes the accepted ones (the Kiln server stores them under its data folder in `reports/`). `report("message", {data})` writes one yourself; `enabled`, `max_per_session` (20), `include_warnings` and `log_lines` tune it; the same message is only written once per run.

## KilnGraphics (quality presets and shader warm-up)
Project > Graphics in Kiln writes a preset (Low, Medium, High, Ultra, Mobile, Web, Pixel art) into project.godot and every preset into `kiln/graphics.json`. With this plugin the player can choose one in the game: `KilnGraphics.apply("Low")` changes anti-aliasing, 3D scale and upscaling, shadows, ambient occlusion, reflections, fog, global illumination, texture sharpness and level of detail at once and remembers the choice (`current()`, `names()`, signal `applied`). The renderer itself changes on the next start.
`await KilnGraphics.warm_up([materials or paths])` or `await KilnGraphics.warm_up_scenes(["res://levels/a.tscn"])` draws materials once on a hidden quad during a loading screen so their shaders compile before the player sees them; the Profiler's "New shader pipelines" chart shows whether it worked.
