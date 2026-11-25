# Kiln Kit

Game systems made by Kiln, written in plain GDScript. They live in your project, so it still opens in Godot.

| Autoload | What it does |
|---|---|
| KilnSave | save slots with thumbnails, autosave, migrations, settings, and the shared game state (switches, variables, items) |
| KilnUI | text box with typewriter, name and portrait, choices, backlog, auto/skip, fades, shake, toasts |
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
