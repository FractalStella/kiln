# Mods (KilnMods)

Players drop mod packs into a folder to add items, quests, characters, music, match-three boards, translations and scripts to your game. Mod data is merged on top of yours; a window lets the player switch mods on and off.

## Set up
- Add `mods.gd` as an autoload named **KilnMods** (Kiln's Forge does it when you install the package). It needs the Base package, which comes along.
- Project Settings:
  - `kiln/mods/check_scripts` (on by default): refuses a pack when any script in it (`.gd` files and scripts inside `.tscn` / `.tres`) uses files, the network, the OS, threads, `ProjectSettings`, `ResourceLoader` and the like, or points a scene or resource at a file outside `res://`, or holds code that cannot be read (compiled scripts, native libraries, binary `.scn` / `.res`). With it on, `.pck` packs are refused, since their files cannot be read before they are loaded. **This reads the source text; it is not a sandbox.** A determined mod can get around it, so tell players to install only packs they trust.
  - `kiln/mods/require_signed` (off by default): refuses packs without a valid signature. Make a key in Kiln's Forge ("Mods: template and signing"); it puts `res://kiln/mods_key.pub` in the game and keeps the private key in Kiln's data folder. Sign packs there too.

## Where mods go
`user://mods/`, and `mods/` next to the game's executable (not when running from the editor).

## What is in a pack
A `.zip` with everything under `kiln_mods/<id>/`:
- `mod.json`: `{"id": "winter", "name": "Winter pack", "version": "1.0", "author": "Ana", "requires": ["base"], "order": 10, "script": "res://kiln_mods/winter/mod.gd"}`. Lower `order` loads first; `requires` names other mods that must be on and load first.
- Data, as `<kind>.json`: `items`, `quests`, `battle`, `relations`, `music`, `moments`, `cast`, `match_three`. Four can also be `<kind>.tres`, the resource type the game uses: `battle` (`KilnBattleSetup`), `relations` (`KilnPeople`), `cast` (`KilnCharacters`), `match_three` (`KilnMatchThreeLevels`). Each mod's `.tres` is applied before its `.json`, mod by mod in load order. The same id replaces yours; new ones are added. In a dictionary, an entry is merged key by key. A mod cannot remove your entries.
- `i18n/<lang>.json`: `{"original line": "translated line"}`, added to Godot's translations.
- An optional script (a `res://` path): instanced as a child of KilnMods, gets `mod_ready(mods)`.
- Files at your game's own paths (for example `scenes/town.tscn`) replace those files.
Forge's "Make a mod template" writes a starter pack.

## Use
```gdscript
KilnMods.open_manager()                         # the mods window (a KilnModsView)
KilnMods.loaded.connect(func(ids): print(ids))  # after every load
KilnMods.active                                 # ids loaded now
KilnMods.errors                                 # why packs were refused, as sentences
KilnMods.set_enabled("winter", false, true)     # off now (true) or from the next start
```
Switching a mod off applies at once, except files it replaced: `needs_restart` turns true and the window says to restart. The player's off-list is kept in `user://mods.cfg`.

For your own window, put a **KilnModsView** in a scene (restyle or extend it) and set `KilnMods.view` to it.

## Your own data
A package of yours reads mod data the same way:
```gdscript
func _ready() -> void:
	add_to_group("kiln_mod_readers")   # KilnMods calls mods_changed() after every load
	reload()

func mods_changed() -> void:
	reload()

func reload() -> void:
	var data: Variant = my_own_data()
	var mods := get_node_or_null("/root/KilnMods")
	if mods != null:
		data = mods.merged("spells", data, func(r: Resource) -> Variant: return r.to_data() if r is MySpells else null)
```

## Signatures
`kiln_mods/<id>/mod.sig` is an RSA-SHA256 signature (base64) of every other file in the pack, sorted by name, each as the name's length, the name, the content's length and the content (lengths as 8 bytes, little-endian). Packs signed before 2026-12-11 (without lengths) must be signed again.
