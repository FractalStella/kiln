# Character creator (KilnCharacterCreator)

The player stacks and tints parts (hair, clothes...) to make a portrait.

## Set up
- Add `created_portraits.gd` as an autoload named **KilnCreatedPortraits** (Kiln's Forge does it when you install the package).
- List the parts in `res://kiln/creator.json`: `{"size": [512, 768], "parts": [{"id": "hair", "name": "Hair", "tint": true, "optional": true, "choices": [{"name": "Short", "path": "res://art/hair_short.png"}]}]}`. Parts are drawn in the order listed.
- Add a **KilnCharacterCreator** node to a scene (or call `build()`), connect `finished`, and call `apply_to("hero")`.

## Saving
KilnCreatedPortraits keeps each character's choices (`get_state()` / `set_state(data)`; with KilnSave in the game they are saved with every slot). After a load it makes the pictures again and gives them to the characters (`KilnNarration.cast`, Narration package), or sends `portrait_ready(character_id, picture)` for your own use.

## In a game
The start of a new game, where the player makes the hero:
```gdscript
# new_game.gd
func _ready() -> void:
	var maker := KilnCharacterCreator.new()
	add_child(maker)
	maker.finished.connect(func(_choices: Dictionary) -> void:
		maker.apply_to("hero")   # the hero's portrait in every text box from now on
		get_tree().change_scene_to_file("res://maps/village.tscn"))
```
