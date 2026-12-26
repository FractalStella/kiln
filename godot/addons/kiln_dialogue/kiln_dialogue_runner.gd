class_name KilnDialogue
extends Node
## Plays a dialogue exported from KILN: an Ink story, compiled (.inkjson). KilnInk, in Kiln's engine, does the playing.
##
##   var d := KilnDialogue.new()
##   add_child(d)
##   d.load_dialogue("res://dialogue/story.inkjson")
##   d.register_function("give_item", func(item): inventory.add(item))
##   d.line_shown.connect(func(speaker, text, expression, portrait, tags): ...)
##   d.start("Sample: The Gatekeeper")
##   # on click: d.advance()      on choice button: d.choose(index)

signal dialogue_started(graph_name: String)
signal line_shown(speaker: Dictionary, text: String, expression: String, portrait: Texture2D, tags: Dictionary)
signal choices_shown(options: Array)
signal function_called(function_name: String, args: Array)
signal variable_changed(variable_name: String, value: Variant)
signal wait_started(seconds: float)
signal dialogue_finished()
## Emitted for every line, choice and wait the conversation comes to (for coverage).
signal node_entered(graph_id: String, node_id: String)

enum State { IDLE, LINE, CHOICE, WAIT }

# KilnInk.Restored, which the script cannot name in an engine without KilnInk.
const RESTORED_NOTHING := 0
const RESTORED_EXACT := 1
const RESTORED_VARIABLES := 4
## What Kiln writes for a line without words.
const BLANK := "[blank]"
const KNOWN_BBCODE: Array[String] = ["b", "i", "u", "s", "code", "color", "bgcolor", "fgcolor", "font_size", "outline_size", "outline_color", "br", "center", "left", "right", "fill", "url", "img", "wave", "shake", "tornado", "rainbow", "fade", "pulse", "table", "cell", "ul", "ol", "lb", "rb", "indent", "font", "hint", "p"]

## The .inkjson file to play: from Kiln's Story, or any Ink story compiled to JSON.
@export_file("*.inkjson") var dialogue_file: String = ""
## Wait nodes continue by themselves after their delay. Turn off to call advance() yourself.
@export var auto_advance_waits: bool = true

## The story's variables as they are now. Change one with set_variable().
var variables: Dictionary:
	get:
		return _ink.get_variables() if _ink != null else {}
var state: State = State.IDLE

# A KilnInk. Untyped, so that this script also loads in an engine without it and can say so.
var _ink: Object = null
var _json: String = ""
# Kiln's own data in the file: characters, conversations and their knots. Empty for ink from another program.
var _story: Dictionary = {}
var _base_dir: String = ""
# The conversation (by id) of each node.
var _graph_of: Dictionary = {}
# The line on screen or waiting, as KilnInk gave it.
var _line: Dictionary = {}
# The line that led to the choice on screen.
var _question: Dictionary = {}
var _functions: Dictionary = {}
var _known_values: Dictionary = {}
var _tex_cache: Dictionary = {}
var _wait_token: int = 0
# From dialogue_started to dialogue_finished, also while no line or choice is on screen yet.
var _open: bool = false


func _ready() -> void:
	if dialogue_file != "" and not is_loaded():
		load_dialogue(dialogue_file)


## Loads an .inkjson file. Returns true on success.
func load_dialogue(path: String) -> bool:
	# Games made before Ink name the .kdlg that this file took the place of.
	if path.get_extension() == "kdlg":
		path = path.get_basename() + ".inkjson"
	if not FileAccess.file_exists(path):
		push_error("KilnDialogue: %s is not there. Save the story in Kiln again to make it." % path)
		return false
	return load_story(FileAccess.get_file_as_string(path), path.get_base_dir())


## Loads a story from the text of an .inkjson file. Portraits are looked for in base_dir.
func load_story(json: String, base_dir: String = "") -> bool:
	if not ClassDB.class_exists(&"KilnInk"):
		push_error("KilnDialogue: this engine cannot play Ink. Run the game with Kiln's engine, and export it with Kiln's export templates.")
		return false
	stop()
	var ink: Object = ClassDB.instantiate(&"KilnInk")
	var parsed: Variant = JSON.parse_string(json)
	_story = parsed.get("story", {}) if parsed is Dictionary else {}
	_ink = null
	for ink_name: String in _story.get("ink_functions", {}):
		ink.bind_function(ink_name, _call_function.bind(str(_story["ink_functions"][ink_name])))
	if _story.is_empty():
		for function_name: String in _functions:
			ink.bind_function(function_name, _call_function.bind(function_name))
	if ink.open(json) != OK:
		push_error("KilnDialogue: could not read the story. " + ink.get_error())
		return false
	_ink = ink
	_json = json
	_base_dir = base_dir
	_tex_cache.clear()
	_graph_of.clear()
	for g: Dictionary in _story.get("graphs", []):
		for id: String in g.get("nodes", {}):
			_graph_of[id] = str(g.get("id", ""))
	_known_values = variables
	return true


func is_loaded() -> bool:
	return _ink != null


## The conversations of the story: their names in Kiln, or the knots of other ink.
func get_graph_names() -> PackedStringArray:
	var out := PackedStringArray()
	for g: Dictionary in _story.get("graphs", []):
		out.append(str(g.get("name", "")))
	if _story.is_empty() and _ink != null:
		for knot: String in _ink.get_knots():
			if not knot.contains("."):
				out.append(knot)
	return out


## Starts the story afresh: variables get their first values and options taken once come back.
func reset_variables() -> void:
	if _ink != null:
		stop()
		_ink.open(_json)
		_known_values = variables


func set_variable(variable_name: String, value: Variant) -> void:
	if _ink == null:
		return
	match typeof(_ink.get_variable(variable_name)):
		TYPE_BOOL:
			value = _truthy(value)
		TYPE_STRING:
			value = str(value) if value != null else ""
	if not _ink.set_variable(variable_name, value):
		push_warning("KilnDialogue: " + _ink.get_error())
		return
	_tell_changes()


func get_variable(variable_name: String, default_value: Variant = null) -> Variant:
	return variables.get(variable_name, default_value)


## Bind a game function that dialogue "Call" nodes can invoke by name. What it returns goes to the story.
## function_called is emitted either way, so you may also just listen to the signal.
func register_function(function_name: String, callable: Callable) -> void:
	_functions[function_name] = callable
	# Ink from another program does not say which functions it wants.
	if _ink != null and _story.is_empty():
		_ink.bind_function(function_name, _call_function.bind(function_name))


func unregister_function(function_name: String) -> void:
	_functions.erase(function_name)


## Begin a conversation by its name or id, or at a place in the ink ("knot" or "knot.stitch").
func start(graph_name: String) -> void:
	var graph := _find_graph(graph_name)
	if _ink == null or not _ink.jump(str(graph.get("knot", graph_name))):
		push_warning("KilnDialogue: unknown conversation '%s'" % graph_name)
		return
	_wait_token += 1
	_question = {}
	_open = true
	dialogue_started.emit(str(graph.get("name", graph_name)))
	_run()


## Continue after a line (or a wait).
func advance() -> void:
	if state == State.WAIT:
		_wait_token += 1
		_present()
	elif state == State.LINE:
		_run()


## Pick one of the options from the last choices_shown (index into that array).
func choose(index: int) -> void:
	if state != State.CHOICE or not _ink.choose(index):
		return
	_question = {}
	_run()


func is_running() -> bool:
	return state != State.IDLE


func stop() -> void:
	_finish()


## What to keep in a save. It still loads after the story was changed: it then goes on from the last choice.
func save_state() -> Dictionary:
	var line := _question if state == State.CHOICE else _line
	return {"ink": _ink.save_state() if _ink != null else "", "state": int(state), "line": line.duplicate(true)}


func load_state(saved: Dictionary) -> void:
	_wait_token += 1
	if _ink == null:
		return
	if not saved.has("ink"):
		_load_old_state(saved)
		return
	var restored: int = _ink.restore_state(str(saved["ink"]))
	_known_values = variables
	if restored == RESTORED_NOTHING:
		push_warning("KilnDialogue: " + _ink.get_error())
	var was := int(saved.get("state", State.IDLE))
	# With only the variables back, the conversation of the save is gone or has another name: the story stands at its
	# first conversation, which is not where the player was.
	if restored == RESTORED_NOTHING or restored == RESTORED_VARIABLES or was == State.IDLE:
		_finish()
		return
	_open = true
	_question = {}
	var line: Dictionary = saved.get("line", {})
	# In the very same story the line of the save is past already. A choice comes back with its question first.
	if restored == RESTORED_EXACT and not line.is_empty():
		_line = line
		if was == State.WAIT:
			_enter()
		else:
			_present()
	else:
		_run()


## Evaluate a Godot expression (e.g. "gold >= 5 and not has_pass") against the current variables.
func evaluate(expression: String) -> Variant:
	var e := Expression.new()
	var now := variables
	if e.parse(expression, PackedStringArray(now.keys())) != OK:
		push_warning("KilnDialogue: cannot parse '%s': %s" % [expression, e.get_error_text()])
		return null
	var result: Variant = e.execute(now.values(), self, false)
	if e.has_execute_failed():
		push_warning("KilnDialogue: failed to evaluate '%s'" % expression)
		return null
	return result


# ----------------------------------------------------------------- internals

# A save from before Ink: its variables, and the conversation from its start.
func _load_old_state(saved: Dictionary) -> void:
	reset_variables()
	var old: Dictionary = saved.get("variables", {})
	for key: String in old:
		if variables.has(key):
			set_variable(key, old[key])
	if int(saved.get("state", State.IDLE)) != State.IDLE:
		start(str(saved.get("graph", "")))


func _find_graph(key: String) -> Dictionary:
	for g: Dictionary in _story.get("graphs", []):
		if str(g.get("id", "")) == key or str(g.get("name", "")) == key:
			return g
	return {}


# Not bool(value), which only takes numbers: a text or a list counts as true when there is something in it.
func _truthy(value: Variant) -> bool:
	return true if value else false


func _finish() -> void:
	state = State.IDLE
	_wait_token += 1
	_line = {}
	_question = {}
	if _open:
		_open = false
		dialogue_finished.emit()


func _run() -> void:
	_line = _ink.next()
	_tell_changes()
	if not _line.is_empty():
		_enter()
		return
	if _ink.can_continue():
		push_error("KilnDialogue: the story stopped. " + _ink.get_error())
		_finish()
		return
	var options: Array = _ink.get_choices()
	if options.is_empty():
		_finish()
		return
	_note(_tags_of(options[0]))
	var shown: Array = []
	for option: Dictionary in options:
		shown.append({"text": str(option["text"]), "index": shown.size()})
	state = State.CHOICE
	choices_shown.emit(shown)


# A new line: its wait comes first.
func _enter() -> void:
	var tags := _tags_of(_line)
	_note(tags)
	var seconds := float(tags.get("wait", 0))
	if seconds <= 0.0:
		_present()
		return
	state = State.WAIT
	_wait_token += 1
	var token := _wait_token
	wait_started.emit(seconds)
	if auto_advance_waits and is_inside_tree() and token == _wait_token:
		get_tree().create_timer(seconds).timeout.connect(func() -> void:
			if token == _wait_token and state == State.WAIT:
				advance())


func _present() -> void:
	var tags := _tags_of(_line)
	var text := str(_line.get("text", "")).replace("[br]", "\n")
	if text == BLANK and tags.has("wait"):
		_run()
		return
	var speaker := {}
	if tags.has("speaker"):
		speaker = get_character(str(tags["speaker"]))
	elif not tags.has("node"):
		# Ink from another program says who speaks as "Name: text".
		var who := _name_pattern().search(text)
		if who != null:
			speaker = get_character(who.get_string(1))
			if speaker.is_empty():
				speaker = {"id": who.get_string(1), "name": who.get_string(1)}
			text = text.substr(who.get_end())
	var expression := str(tags.get("expression", "neutral"))
	tags["side"] = str(tags.get("side", "left"))
	for own: String in ["node", "speaker", "expression", "wait"]:
		tags.erase(own)
	state = State.LINE
	_question = _line
	line_shown.emit(speaker, _take_tags(text, tags), expression, _portrait(speaker, expression), tags)


# The tags of a line or an option: "mood: odd" is mood = "odd", "loud" is loud = true.
func _tags_of(line: Dictionary) -> Dictionary:
	var out := {}
	for tag: String in line.get("tags", []):
		var parts := tag.split(":", true, 1)
		out[parts[0].strip_edges()] = parts[1].strip_edges() if parts.size() > 1 else true
	return out


func _note(tags: Dictionary) -> void:
	var node := str(tags.get("node", ""))
	if _graph_of.has(node):
		node_entered.emit(_graph_of[node], node)


func _tell_changes() -> void:
	var before := _known_values
	_known_values = variables
	for key: String in _known_values:
		if not before.has(key) or before[key] != _known_values[key]:
			variable_changed.emit(key, _known_values[key])


# KilnInk calls it with what the story gives, then the function's name in Kiln.
func _call_function(...args: Array) -> Variant:
	var function_name: String = args.pop_back()
	function_called.emit(function_name, args)
	if not _functions.has(function_name):
		return null
	return (_functions[function_name] as Callable).callv(args)


func _name_pattern() -> RegEx:
	return RegEx.create_from_string("^([\\p{L}\\p{N}_.'-]+(?: [\\p{L}\\p{N}_.'-]+){0,2}): ")


func get_character(id: String) -> Dictionary:
	for c: Dictionary in _story.get("characters", []):
		if id != "" and (str(c.get("id", "")) == id or str(c.get("name", "")) == id):
			return c
	return {}


func _portrait(speaker: Dictionary, expression: String) -> Texture2D:
	var ports: Dictionary = speaker.get("portraits", {})
	if ports.is_empty():
		return null
	var path := str(ports.get(expression, ports.get("neutral", "")))
	if path == "":
		path = str(ports.values()[0])
	if _tex_cache.has(path):
		return _tex_cache[path]
	var full := _base_dir.path_join(path)
	var tex: Texture2D = null
	if ResourceLoader.exists(full):
		tex = load(full) as Texture2D
	else:
		push_warning("KilnDialogue: portrait not found: %s" % full)
	_tex_cache[path] = tex
	return tex


# Takes the [tags] that are not BBCode out of the text and into `tags`.
func _take_tags(text: String, tags: Dictionary) -> String:
	var out := text
	var matches := RegEx.create_from_string("\\[(/?)([A-Za-z_][A-Za-z0-9_]*)(?:=([^\\]]*))?\\]").search_all(text)
	for i in range(matches.size() - 1, -1, -1):
		var m: RegExMatch = matches[i]
		var tag_name := m.get_string(2)
		if KNOWN_BBCODE.has(tag_name):
			if m.get_string(1) == "":
				tags[tag_name] = m.get_string(3) if m.get_string(3) != "" else true
			continue
		if m.get_string(1) == "" and m.get_string() != BLANK:
			tags[tag_name] = m.get_string(3) if m.get_string(3) != "" else true
		out = out.substr(0, m.get_start()) + out.substr(m.get_end())
	return out
