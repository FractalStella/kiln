@tool
class_name KilnDialogueBox
extends Node
## Plays a Story conversation (.inkjson) on screen through KilnNarration (package kiln_narration):
## its text box, choices, backlog, auto and skip, and the player's settings.
## Add it to a scene, set Dialogue File in the inspector, run the scene.
##
## From code:
##   await $KilnDialogueBox.play("res://dialogue/story.inkjson", "Intro")   # returns when the conversation is over
##   $KilnDialogueBox.finished.connect(_on_dialogue_done)                  # or listen for the signal
## Call nodes and variables: use [member dialogue] (a KilnDialogue) like any runner.

## Emitted when the conversation has ended. One that a loaded save cuts off never does: what waited for it belongs to the
## game before, and would go on in the loaded one.
signal finished
## Emitted when nothing is being played any more, also when a loaded save cut the conversation off.
signal stopped
## Emitted when the player picks an answer (index in the list shown).
signal choice_made(index: int)

const Runner := preload("res://addons/kiln_dialogue/kiln_dialogue_runner.gd")
const NARRATION_SCRIPT := "res://addons/kiln_narration/narration.gd"

@export_file("*.inkjson") var dialogue_file: String = "":
	set(value):
		dialogue_file = value
		update_configuration_warnings()
## The conversation to start; empty starts the first one in the file.
@export var graph_name: String = ""
## Start the conversation as soon as the scene runs.
@export var autostart: bool = true
## Hide the text box when the conversation ends. Turn off to leave the last line on screen.
@export var hide_when_finished: bool = true
## Keep the dialogue's variables in KilnSave (when the game has it), so they are saved and other systems can read them.
@export var share_variables: bool = false

var dialogue: Runner
var is_running := false
var _narration: Node = null
# Counts the conversations and what they showed, so nothing goes on for one that a loaded save has replaced.
var _plays := 0
var _shows := 0
# The conversation that ended last.
var _over := 0
# The last conversation that a loaded save has replaced: it and those before it never end.
var _replaced := 0


func _get_configuration_warnings() -> PackedStringArray:
	var warnings := PackedStringArray()
	if dialogue_file == "":
		warnings.append("Dialogue File is empty. Pick a .inkjson file in the inspector or call play(path).")
	elif not FileAccess.file_exists(dialogue_file):
		warnings.append("Dialogue File does not exist: " + dialogue_file)
	if not ResourceLoader.exists(NARRATION_SCRIPT):
		warnings.append("The Narration package (addons/kiln_narration) is missing: it shows the lines. Export it from Kiln or copy it in.")
	return warnings


func _ready() -> void:
	if Engine.is_editor_hint():
		return
	dialogue = Runner.new()
	add_child(dialogue)
	dialogue.line_shown.connect(_on_line)
	dialogue.choices_shown.connect(_on_choices)
	dialogue.dialogue_finished.connect(_on_finished)
	var save := get_node_or_null("/root/KilnSave")
	if save != null and save.has_signal("loading"):
		save.loading.connect(func(_slot: int) -> void: _cut())
	if autostart and dialogue_file != "":
		_begin(dialogue_file, graph_name)
	elif autostart:
		push_warning("KilnDialogueBox: no Dialogue File set. Pick one in the inspector or call play(path).")


## Plays a conversation and returns when it is over. With [param place], what [code]dialogue.save_state()[/code] gave
## during that conversation, it goes on from there.
func play(file: String = "", graph: String = "", place: Dictionary = {}) -> void:
	var path := file if file != "" else dialogue_file
	if not _begin(path, graph if graph != "" else graph_name, place):
		return
	# A conversation without any line or choice is over already.
	var mine := _plays
	# One that was started over it ends it too.
	while _over < mine or mine <= _replaced:
		await finished


## The KilnNarration that shows the lines: the game's autoload, or one this box makes for itself.
func narration() -> Node:
	if _narration != null and is_instance_valid(_narration):
		return _narration
	_narration = get_node_or_null("/root/KilnNarration")
	# Without the autoload the box still works: it brings its own narration layer.
	if _narration == null and ResourceLoader.exists(NARRATION_SCRIPT):
		_narration = load(NARRATION_SCRIPT).new()
		_narration.name = "KilnNarration"
		add_child(_narration)
	return _narration


func _begin(path: String, graph: String, place: Dictionary = {}) -> bool:
	if narration() == null:
		push_error("KilnDialogueBox: the Narration package (addons/kiln_narration) is missing, nothing can show the lines.")
		return false
	if path == "":
		push_warning("KilnDialogueBox: no dialogue file was given")
		return false
	if not dialogue.load_dialogue(path):
		push_warning("KilnDialogueBox: the dialogue file could not be read: " + path)
		return false
	var names := dialogue.get_graph_names()
	if names.is_empty():
		push_warning("KilnDialogueBox: the dialogue file has no conversations in it: " + path)
		return false
	var start_name := graph if graph != "" else names[0]
	if not names.has(start_name):
		push_warning("KilnDialogueBox: no conversation called \"%s\" in %s. Found: %s" % [start_name, path, ", ".join(names)])
		return false
	_share_variables()
	is_running = true
	_plays += 1
	if place.is_empty():
		dialogue.start(start_name)
	else:
		dialogue.load_state(place)
		# The conversation of the save may be gone from the story, and then nothing says that it ended.
		if is_running and not dialogue.is_running():
			_on_finished()
	return true


# A loaded save ends what is being played.
func _cut() -> void:
	var was_running := is_running
	is_running = false
	_replaced = _plays
	dialogue.stop()
	if was_running:
		stopped.emit()


func _share_variables() -> void:
	var save := get_node_or_null("/root/KilnSave")
	if not share_variables or save == null:
		return
	for key: String in dialogue.variables:
		if save.data["vars"].has(key):
			dialogue.set_variable(key, save.get_var(key))
	if not dialogue.variable_changed.is_connected(_store_variable):
		dialogue.variable_changed.connect(_store_variable)


func _store_variable(variable_name: String, value: Variant) -> void:
	var save := get_node_or_null("/root/KilnSave")
	if save != null:
		save.set_var(variable_name, value)


func _shown(text: String) -> String:
	return tr(text)


func _on_line(speaker: Dictionary, text: String, expression: String, portrait: Texture2D, _tags: Dictionary) -> void:
	var who := str(speaker.get("name", ""))
	# A speaker without a portrait shows none, not the one of who spoke before. The line ends when this box is gone.
	var opts := {"id": str(speaker.get("id", who)) + "|" + text, "portrait": portrait, "teller": self}
	var color := str(speaker.get("color", ""))
	if Color.html_is_valid(color):
		opts["color"] = Color.html(color)
	# A game character with the same id (KilnCharacter in res://kiln/cast.tres) wins over the dialogue file's own copy:
	# one place for names, colours and portraits, with outfits, animated portraits and typing speed.
	var cast: KilnCast = narration().cast
	var known: KilnCharacter = cast.character(str(speaker.get("id", ""))) if cast != null else null
	if known != null:
		who = known.name if known.name != "" else who
		opts["color"] = known.color
		var face: Texture2D = cast.portrait(known.id, expression if expression != "" else "default")
		if face != null:
			opts["portrait"] = face
		if known.text_speed != 1.0:
			opts["speed"] = known.text_speed
		if known.blip != "":
			opts["blip"] = known.blip
			opts["blip_pitch"] = known.blip_pitch
	opts["retranslate"] = func() -> Array: return [_shown(who), _shown(text)]
	_shows += 1
	var show := _shows
	await narration().say(_shown(who), _shown(text), opts)
	if is_inside_tree() and show == _shows:
		dialogue.advance()


func _on_choices(options: Array) -> void:
	var labels := []
	for o in options:
		labels.append(_shown(str((o as Dictionary).get("text", (o as Dictionary).get("label", "")))))
	_shows += 1
	var show := _shows
	var index: int = await narration().choose(labels, "", 0.0, 0, Callable(), self)
	if not is_inside_tree() or show != _shows:
		return
	choice_made.emit(index)
	dialogue.choose(index)


func _on_finished() -> void:
	if not is_running:
		return
	is_running = false
	_over = _plays
	if hide_when_finished and narration() != null:
		narration().hide_box()
	stopped.emit()
	finished.emit()
