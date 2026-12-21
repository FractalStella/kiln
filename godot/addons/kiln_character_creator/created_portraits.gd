extends Node
## Kiln Kit: keeps what the player made in a KilnCharacterCreator. Autoload name: KilnCreatedPortraits.
## Each character's choices are this package's own state (get_state / set_state, saved with every slot when KilnSave
## is in the game). After a load the pictures are made again and handed to the characters (KilnNarration.cast), so a made
## portrait no longer disappears on restart. Without the Narration package, connect portrait_ready and use the picture.

signal portrait_ready(character_id: String, picture: Texture2D)

## {character id: {"choices": {...}, "parts_file": "res://kiln/creator.json"}}
var made := {}
var _last := ""


func _ready() -> void:
	_register.call_deferred()


func _register() -> void:
	var save := get_node_or_null("/root/KilnSave")
	if save != null:
		save.register("character_creator", get_state, set_state)


func get_state() -> Dictionary:
	return {"made": made.duplicate(true), "last": _last}


func set_state(state: Dictionary) -> void:
	for id in made:
		_hand_over(str(id), null)
	made = state.get("made", {}).duplicate(true)
	_last = str(state.get("last", ""))
	for id in made:
		_hand_over(str(id), _compose(made[id]))


## Called by KilnCharacterCreator.apply_to.
func remember(character_id: String, choices: Dictionary, parts_file: String, picture: Texture2D) -> void:
	made[character_id] = {"choices": choices, "parts_file": parts_file}
	_last = character_id
	_hand_over(character_id, picture)


## The choices of the last character made, to open the creator where the player left it.
func last_choices() -> Dictionary:
	return made.get(_last, {}).get("choices", {})


func _compose(entry: Dictionary) -> Texture2D:
	var maker := KilnCharacterCreator.new()
	maker.build_ui = false
	maker.parts_file = str(entry.get("parts_file", maker.parts_file))
	if not maker.load_parts():
		maker.free()
		return null
	maker.set_choices(entry.get("choices", {}))
	var picture := ImageTexture.create_from_image(maker.compose_image())
	maker.free()
	return picture


func _hand_over(character_id: String, picture: Texture2D) -> void:
	var narration := get_node_or_null("/root/KilnNarration")
	if narration != null:
		narration.cast.set_custom_portrait(character_id, picture)
	if picture != null:
		portrait_ready.emit(character_id, picture)
