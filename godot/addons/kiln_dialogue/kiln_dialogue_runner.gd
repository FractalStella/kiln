class_name KilnDialogue
extends Node
## Plays a dialogue exported from KILN.
##
##   var d := KilnDialogue.new()
##   add_child(d)
##   d.load_dialogue("res://dialogue/story.kdlg")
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
## Emitted for every node the conversation passes through (for coverage).
signal node_entered(graph_id: String, node_id: String)

enum State { IDLE, LINE, CHOICE, WAIT }

const ResourceScript := preload("kiln_dialogue_resource.gd")
const KNOWN_BBCODE: Array[String] = ["b", "i", "u", "s", "code", "color", "bgcolor", "fgcolor", "font_size", "outline_size", "outline_color", "center", "left", "right", "fill", "url", "img", "wave", "shake", "tornado", "rainbow", "fade", "pulse", "table", "cell", "ul", "ol", "lb", "rb", "indent", "font", "hint", "p"]

## Optional: assign a KilnDialogueResource (an imported .kdlg) in the inspector.
@export var dialogue: Resource
## Or a path to a .kdlg file.
@export_file("*.kdlg") var dialogue_file: String = ""
## Wait nodes continue by themselves after their delay. Turn off to call advance() yourself.
@export var auto_advance_waits: bool = true

var variables: Dictionary = {}
var state: State = State.IDLE
var rng := RandomNumberGenerator.new()

var _data: Dictionary = {}
var _base_dir: String = ""
var _graph: Dictionary = {}
var _node_id: String = ""
var _visible_options: Array = []
var _taken: Dictionary = {}
var _functions: Dictionary = {}
var _var_types: Dictionary = {}
var _tex_cache: Dictionary = {}
var _wait_token: int = 0
# From dialogue_started to dialogue_finished, also while no line or choice is on screen yet.
var _open: bool = false


func _ready() -> void:
	rng.randomize()
	if dialogue != null:
		load_dialogue(dialogue)
	elif dialogue_file != "":
		load_dialogue(dialogue_file)


## Load an imported KilnDialogueResource or a path to a .kdlg. Returns true on success.
func load_dialogue(source: Variant) -> bool:
	var res: Resource = null
	var path := ""
	if source is Resource:
		res = source
	elif source is String:
		path = source
		if ResourceLoader.exists(path):
			res = load(path)
	if res != null and res is ResourceScript:
		_setup((res as Resource).get("data"), str((res as Resource).get("source_path")))
		return true
	if path != "" and FileAccess.file_exists(path):
		var file := FileAccess.open(path, FileAccess.READ)
		var parsed: Variant = JSON.parse_string(file.get_as_text())
		if typeof(parsed) == TYPE_DICTIONARY:
			_setup(parsed, path)
			return true
	push_error("KilnDialogue: could not load %s" % str(source))
	return false


func _setup(data: Dictionary, source_path: String) -> void:
	_data = data
	_base_dir = source_path.get_base_dir()
	_tex_cache.clear()
	reset_variables()


func is_loaded() -> bool:
	return not _data.is_empty()


func get_graph_names() -> PackedStringArray:
	var out := PackedStringArray()
	for g in _data.get("graphs", []):
		out.append(str((g as Dictionary).get("name", "")))
	return out


## Reset variables to the defaults stored in the file.
func reset_variables() -> void:
	_taken.clear()
	variables.clear()
	_var_types.clear()
	for v in _data.get("variables", []):
		var vd: Dictionary = v
		var vname := str(vd.get("name", ""))
		_var_types[vname] = str(vd.get("type", "string"))
		variables[vname] = _coerce(vname, vd.get("default"))


func set_variable(variable_name: String, value: Variant) -> void:
	variables[variable_name] = _coerce(variable_name, value)
	variable_changed.emit(variable_name, variables[variable_name])


func get_variable(variable_name: String, default_value: Variant = null) -> Variant:
	return variables.get(variable_name, default_value)


## Bind a game function that dialogue "Call" nodes can invoke by name.
## function_called is emitted either way, so you may also just listen to the signal.
func register_function(function_name: String, callable: Callable) -> void:
	_functions[function_name] = callable


func unregister_function(function_name: String) -> void:
	_functions.erase(function_name)


## Begin a conversation by name or id, optionally from a specific node id.
func start(graph_name: String, node_id: String = "") -> void:
	var g := _find_graph(graph_name)
	if g.is_empty():
		push_warning("KilnDialogue: unknown conversation '%s'" % graph_name)
		return
	_graph = g
	_node_id = node_id if node_id != "" else str(g.get("start", ""))
	_open = true
	dialogue_started.emit(str(g.get("name", "")))
	_run()


## Continue after a line (or a wait).
func advance() -> void:
	if state != State.LINE and state != State.WAIT:
		return
	_wait_token += 1
	_node_id = str(_current().get("next", ""))
	_run()


## Pick one of the options from the last choices_shown (index into that array).
func choose(index: int) -> void:
	if state != State.CHOICE or index < 0 or index >= _visible_options.size():
		return
	var option: Dictionary = _visible_options[index]
	if bool(option.get("once", false)):
		_taken[str(option.get("_key", ""))] = true
	_node_id = str(option.get("next", ""))
	_run()


func is_running() -> bool:
	return state != State.IDLE


func stop() -> void:
	_finish()


func save_state() -> Dictionary:
	return {"variables": variables.duplicate(true), "taken": _taken.duplicate(), "graph": str(_graph.get("id", "")), "node": _node_id, "state": int(state)}


func load_state(saved: Dictionary) -> void:
	variables = (saved.get("variables", {}) as Dictionary).duplicate(true)
	_taken = (saved.get("taken", {}) as Dictionary).duplicate()
	var g := _find_graph(str(saved.get("graph", "")))
	if g.is_empty() or int(saved.get("state", 0)) == int(State.IDLE):
		_finish()
		return
	_wait_token += 1
	_open = true
	_graph = g
	_node_id = str(saved.get("node", ""))
	_run()


## Evaluate a KILN expression (e.g. "gold >= 5 and not has_pass") against the current variables.
func evaluate(expression: String) -> Variant:
	var e := Expression.new()
	var names := PackedStringArray()
	var values: Array = []
	for k in variables.keys():
		names.append(str(k))
		values.append(variables[k])
	if e.parse(expression, names) != OK:
		push_warning("KilnDialogue: cannot parse '%s': %s" % [expression, e.get_error_text()])
		return null
	var result: Variant = e.execute(values, self, false)
	if e.has_execute_failed():
		push_warning("KilnDialogue: failed to evaluate '%s'" % expression)
		return null
	return result


# ----------------------------------------------------------------- internals

func _find_graph(key: String) -> Dictionary:
	for g in _data.get("graphs", []):
		var gd: Dictionary = g
		if str(gd.get("id", "")) == key or str(gd.get("name", "")) == key:
			return gd
	return {}


func _current() -> Dictionary:
	var nodes: Dictionary = _graph.get("nodes", {})
	return nodes.get(_node_id, {})


func _coerce(variable_name: String, value: Variant) -> Variant:
	match str(_var_types.get(variable_name, "")):
		"int":
			return int(value) if value != null else 0
		"float":
			return float(value) if value != null else 0.0
		"bool":
			return _truthy(value)
		"string":
			return str(value) if value != null else ""
	return value


# Not bool(value), which only takes numbers: a text or a list counts as true when there is something in it.
func _truthy(value: Variant) -> bool:
	return true if value else false


func _finish() -> void:
	state = State.IDLE
	_wait_token += 1
	_node_id = ""
	if _open:
		_open = false
		dialogue_finished.emit()


func _run() -> void:
	for _step in 10000:
		var nodes: Dictionary = _graph.get("nodes", {})
		if _node_id == "" or not nodes.has(_node_id):
			_finish()
			return
		var n: Dictionary = nodes[_node_id]
		node_entered.emit(str(_graph.get("id", "")), _node_id)
		match str(n.get("type", "")):
			"start":
				_node_id = str(n.get("next", ""))
			"line":
				_show_line(n)
				return
			"choice":
				_show_choices(n)
				return
			"condition":
				_node_id = str(n.get("t", "")) if _truthy(evaluate(str(n.get("expr", "")))) else str(n.get("f", ""))
			"set":
				_apply_set(n)
				_node_id = str(n.get("next", ""))
			"call":
				_do_call(n)
				_node_id = str(n.get("next", ""))
			"jump":
				var g := _find_graph(str(n.get("graph", "")))
				if g.is_empty():
					push_warning("KilnDialogue: jump target missing")
					_finish()
					return
				_graph = g
				var target := str(n.get("node", ""))
				_node_id = target if target != "" else str(g.get("start", ""))
			"random":
				_node_id = _pick_random(n)
			"wait":
				_start_wait(n)
				return
			_:
				_finish()
				return
	push_warning("KilnDialogue: stopped after too many steps (a loop without any line?)")
	_finish()


func _show_line(n: Dictionary) -> void:
	var speaker := get_character(str(n.get("speaker", "")))
	var expression := str(n.get("expression", "neutral"))
	var parsed := _parse_tags(_interpolate(str(n.get("text", ""))), str(n.get("tags", "")))
	var tags: Dictionary = parsed["tags"]
	tags["side"] = str(n.get("side", "left"))
	state = State.LINE
	line_shown.emit(speaker, str(parsed["text"]), expression, _portrait(speaker, expression), tags)


func _show_choices(n: Dictionary) -> void:
	_visible_options.clear()
	var shown: Array = []
	var at := -1
	for o in n.get("options", []):
		at += 1
		var od: Dictionary = o
		od["_key"] = "%s#%d" % [str(n.get("id", "")), at]
		if bool(od.get("once", false)) and _taken.has(od["_key"]):
			continue
		var cond := str(od.get("cond", ""))
		if cond != "" and not _truthy(evaluate(cond)):
			continue
		_visible_options.append(od)
		shown.append({"text": _interpolate(str(od.get("text", ""))), "index": shown.size()})
	if shown.is_empty():
		_finish()
		return
	state = State.CHOICE
	choices_shown.emit(shown)


func _apply_set(n: Dictionary) -> void:
	var vname := str(n.get("variable", ""))
	var value: Variant = evaluate(str(n.get("value", "")))
	var current: Variant = variables.get(vname, 0)
	var op := str(n.get("op", "="))
	if op == "+=" or op == "-=":
		var nums := (typeof(current) == TYPE_INT or typeof(current) == TYPE_FLOAT) and (typeof(value) == TYPE_INT or typeof(value) == TYPE_FLOAT)
		var texts := op == "+=" and typeof(current) == TYPE_STRING and typeof(value) == TYPE_STRING
		if not nums and not texts:
			push_warning("KilnDialogue: cannot do %s %s %s (%s and %s), skipped" % [vname, op, str(value), type_string(typeof(current)), type_string(typeof(value))])
			return
		value = current + value if op == "+=" else current - value
	set_variable(vname, value)


func _do_call(n: Dictionary) -> void:
	var args: Array = []
	for a in n.get("args", []):
		args.append(evaluate(str(a)))
	var fname := str(n.get("fn", ""))
	function_called.emit(fname, args)
	if _functions.has(fname):
		(_functions[fname] as Callable).callv(args)


func _pick_random(n: Dictionary) -> String:
	var outs: Array = n.get("outs", [])
	if outs.is_empty():
		return ""
	var total := 0.0
	for o in outs:
		total += maxf(0.0, float((o as Dictionary).get("weight", 1)))
	var r := rng.randf() * total
	for o in outs:
		r -= maxf(0.0, float((o as Dictionary).get("weight", 1)))
		if r <= 0.0:
			return str((o as Dictionary).get("next", ""))
	return str((outs[0] as Dictionary).get("next", ""))


func _start_wait(n: Dictionary) -> void:
	var seconds := float(n.get("seconds", 0))
	state = State.WAIT
	wait_started.emit(seconds)
	if auto_advance_waits and is_inside_tree():
		_wait_token += 1
		var token := _wait_token
		get_tree().create_timer(seconds).timeout.connect(func() -> void:
			if token == _wait_token and state == State.WAIT:
				advance())


func get_character(id: String) -> Dictionary:
	if id == "":
		return {}
	for c in _data.get("characters", []):
		var cd: Dictionary = c
		if str(cd.get("id", "")) == id or str(cd.get("name", "")) == id:
			return cd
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


func _interpolate(text: String) -> String:
	var re := RegEx.new()
	re.compile("\\{([A-Za-z_][A-Za-z0-9_]*)\\}")
	var out := text
	var matches := re.search_all(text)
	for i in range(matches.size() - 1, -1, -1):
		var m: RegExMatch = matches[i]
		out = out.substr(0, m.get_start()) + str(variables.get(m.get_string(1), "")) + out.substr(m.get_end())
	return out


## Unknown [tags] are removed from the text and returned in "tags"; BBCode tags stay for RichTextLabel.
func _parse_tags(text: String, extra: String) -> Dictionary:
	var tags := {}
	for part in extra.split(",", false):
		var kv := part.split("=", false, 1)
		if kv.size() > 0 and kv[0].strip_edges() != "":
			tags[kv[0].strip_edges()] = kv[1].strip_edges() if kv.size() > 1 else true
	var re := RegEx.new()
	re.compile("\\[(/?)([A-Za-z_][A-Za-z0-9_]*)(?:=([^\\]]*))?\\]")
	var out := text
	var matches := re.search_all(text)
	for i in range(matches.size() - 1, -1, -1):
		var m: RegExMatch = matches[i]
		var tag_name := m.get_string(2)
		if m.get_string(1) == "":
			tags[tag_name] = m.get_string(3) if m.get_string(3) != "" else true
		if not KNOWN_BBCODE.has(tag_name):
			out = out.substr(0, m.get_start()) + out.substr(m.get_end())
	return {"text": out, "tags": tags}
