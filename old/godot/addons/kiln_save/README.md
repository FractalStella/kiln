# Saves and settings (KilnSave)

Save slots with pictures, autosave, version upgrades, player settings, and a place for the game's own switches, variables and flags. Other packages keep their own state and save it here when KilnSave is in the game.

## Set up
- Add `save.gd` as an autoload named **KilnSave** (Kiln's Forge does it when you install the package).
- Optional `res://kiln/save.json`: `{"thumbnails": true, "reopen_scene": false, "autosave": {"every_minutes": 5, "on_scene_change": true, "on_quit": true}}`.

## Use
```gdscript
KilnSave.save_game(1, {"chapter": "Chapter 2"})   # false when it failed
KilnSave.about = {"chapter": "Chapter 2"}          # marks every save from now on, also the player's own; shown in the slot list
KilnSave.load_game(1)                              # emits loading(slot): stop what still runs; then loaded(slot)
KilnSave.list_slots()                              # [{slot, meta, time, thumb}]
KilnSave.reset_data()                              # a new game: every package empties itself
KilnSave.set_switch("door_open") ; KilnSave.get_var("gold", 0) ; KilnSave.set_flag("met_mira")
KilnSave.get_setting("text_speed") ; KilnSave.set_setting("music", 0.5)
```

## Your own package's state
Keep the state in your node and hand KilnSave two functions; `set_state({})` is called on a new game.
```gdscript
func _ready() -> void:
	var save := get_node_or_null("/root/KilnSave")
	if save != null:
		save.register("fishing", get_state, set_state)

func get_state() -> Dictionary:
	return {"caught": caught.duplicate()}

func set_state(state: Dictionary) -> void:
	caught = state.get("caught", {}).duplicate()
```

## In a game
A title screen with New game and Continue:
```gdscript
# title.gd
func _ready() -> void:
	$Continue.disabled = not KilnSave.has_slot(0)

func _on_new_game_pressed() -> void:
	KilnSave.reset_data()
	get_tree().change_scene_to_file("res://maps/village.tscn")

func _on_continue_pressed() -> void:
	if KilnSave.load_game(0):   # slot 0 is the autosave
		get_tree().change_scene_to_file(KilnSave.get_var("scene", "res://maps/village.tscn"))
```

A slot opens the scene it was saved in. When that scene is the one running, it stays as it is and hears `loaded`; with `KilnSave.reopen_scene = true` it is opened anew, so what is in it starts from the save.

## Upgrading old saves
Raise `KilnSave.game_version` when what you save changes, and upgrade older files:
```gdscript
KilnSave.register_migration(1, func(old: Dictionary) -> Dictionary:
	old["data"]["vars"]["gold"] = old["data"]["vars"].get("coins", 0)
	return old)
```

## Saves from other players
Players share save files. A save can hold values, files of the game and the game's own objects; one that carries a script of its own or points outside the game is not read (`corrupt` is emitted).
