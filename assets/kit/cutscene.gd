extends CanvasLayer

# Cutscenes on a timeline: camera moves, property changes, animations and poses, voice, music, subtitles and event commands.
# Data in res://kiln/cutscenes/<id>.json:
#   {"length": 12.0, "skippable": true, "tracks": [
#     {"type": "property", "node": "Camera3D", "prop": "position", "ease": "in_out",
#      "keys": [{"t": 0, "value": [0, 1, 5]}, {"t": 4, "value": [2, 1, 3]}]},
#     {"type": "animation", "node": "Hero/AnimationPlayer", "keys": [{"t": 1.0, "name": "wave", "blend": 0.2}]},
#     {"type": "line", "keys": [{"t": 2.0, "who": "mira", "text": "Hello.", "voice": "res://voice/hi.ogg", "hold": 2.5}]},
#     {"type": "audio", "keys": [{"t": 0, "path": "res://music/theme.ogg", "bus": "Music"}]},
#     {"type": "event", "keys": [{"t": 6, "commands": [{"c": "set_switch", "name": "seen_intro"}]}]},
#     {"type": "call", "node": "Door", "keys": [{"t": 8, "method": "open", "args": []}]}]}
# Node paths are relative to the current scene (or absolute). Values: numbers, [x, y] / [x, y, z] / [r, g, b, a] arrays, "#rrggbb", booleans.
# Ease: linear, in, out, in_out, step. Subtitles take their text through KilnI18n and KilnText when they are installed.
# Event command: {"c": "cutscene", "id": "intro"} waits until it ends. Escape skips a skippable cutscene to its end state.

## Emitted when a cutscene begins.
signal started(id: String)
## Emitted when it ends; [param skipped] tells if the player skipped it.
signal finished(id: String, skipped: bool)

const DIR := "res://kiln/cutscenes"

var data := {}
var current_id := ""
var time := 0.0
var playing := false
var paused := false
var speed := 1.0
var test_mode := false
var _last_time := 0.0
var _label: Label = null
var _label_until := 0.0
var _voice: AudioStreamPlayer = null
var _music: AudioStreamPlayer = null
var _skipped := false
var _bars: Control = null


func _ready() -> void:
	layer = 55
	process_mode = Node.PROCESS_MODE_ALWAYS
	_register_commands.call_deferred()


func _register_commands() -> void:
	var events := get_node_or_null("/root/KilnEvents")
	if events == null:
		return
	events.register_command("cutscene", func(c: Dictionary) -> void: await run_command(c))


## Loads kiln/cutscenes/[param id].json.
func load_file(id: String) -> bool:
	var path := "%s/%s.json" % [DIR, id]
	if not FileAccess.file_exists(path):
		return false
	var parsed: Variant = JSON.parse_string(FileAccess.get_file_as_string(path))
	if not (parsed is Dictionary):
		return false
	data = parsed
	current_id = id
	return true


## The cutscene's length in seconds.
func length() -> float:
	var end := float(data.get("length", 0.0))
	for track in data.get("tracks", []):
		for key in track.get("keys", []):
			end = maxf(end, float(key.get("t", 0.0)) + float(key.get("hold", 0.0)))
	return end


func _node(path: String) -> Node:
	if path == "":
		return null
	if path.begins_with("/") or path.begins_with("group:"):
		if path.begins_with("group:"):
			return get_tree().get_first_node_in_group(path.substr(6))
		return get_node_or_null(path)
	var scene := get_tree().current_scene
	if scene == null:
		return null
	return scene.get_node_or_null(path) if path != "." else scene


func _value(raw: Variant, like: Variant) -> Variant:
	if raw is Array:
		match raw.size():
			2:
				return Vector2(raw[0], raw[1])
			3:
				return Color(raw[0], raw[1], raw[2]) if like is Color else Vector3(raw[0], raw[1], raw[2])
			4:
				return Color(raw[0], raw[1], raw[2], raw[3])
	if raw is String and raw.begins_with("#"):
		return Color.html(raw)
	return raw


func _ease(t: float, kind: String) -> float:
	match kind:
		"in":
			return t * t
		"out":
			return 1.0 - (1.0 - t) * (1.0 - t)
		"in_out":
			return t * t * (3.0 - 2.0 * t)
		"step":
			return 0.0
	return t


func _lerp_any(a: Variant, b: Variant, f: float) -> Variant:
	if (a is float or a is int) and (b is float or b is int):
		return lerpf(float(a), float(b), f)
	if a is Vector2 or a is Vector3 or a is Color:
		return a.lerp(b, f) if typeof(a) == typeof(b) else a
	return a if f < 1.0 else b


## The value a property track has at a time, blending keys with the chosen easing.
func value_at(keys: Array, at: float, like: Variant, kind: String) -> Variant:
	if keys.is_empty():
		return null
	if at <= float(keys[0]["t"]):
		return _value(keys[0]["value"], like)
	for i in range(1, keys.size()):
		var t1 := float(keys[i]["t"])
		if at <= t1:
			var t0 := float(keys[i - 1]["t"])
			var f := 0.0 if t1 <= t0 else (at - t0) / (t1 - t0)
			var a: Variant = _value(keys[i - 1]["value"], like)
			var b: Variant = _value(keys[i]["value"], like)
			return _lerp_any(a, b, _ease(f, str(keys[i].get("ease", kind))) if kind != "step" else 0.0)
	return _value(keys[-1]["value"], like)


# Sets every continuous track to its value at `at` (properties), without firing one-shot keys.
## Sets every property track to its value at a time.
func apply_properties(at: float) -> void:
	for track in data.get("tracks", []):
		if str(track.get("type", "")) != "property":
			continue
		var node := _node(str(track.get("node", "")))
		if node == null:
			continue
		var prop := str(track["prop"])
		var like: Variant = node.get(prop)
		var result: Variant = value_at(track.get("keys", []), at, like, str(track.get("ease", "linear")))
		if result != null:
			node.set(prop, result)


# Fires the one-shot keys whose time lies in (from, to].
## Runs the one-shot keys (lines, events, calls) between two times.
func fire_between(from: float, to: float) -> void:
	for track in data.get("tracks", []):
		var type := str(track.get("type", ""))
		if type == "property":
			continue
		for key in track.get("keys", []):
			var t := float(key.get("t", 0.0))
			if t > from and t <= to or (from == 0.0 and t == 0.0 and to >= 0.0 and _first_frame):
				_fire(type, track, key)


var _first_frame := true


func _fire(type: String, track: Dictionary, key: Dictionary) -> void:
	match type:
		"animation":
			var node := _node(str(track.get("node", "")))
			if node is AnimationPlayer and node.has_animation(str(key.get("name", ""))):
				node.play(str(key["name"]), float(key.get("blend", -1.0)))
		"audio":
			_play_audio(str(key.get("path", "")), str(key.get("bus", "Music")), bool(key.get("loop", false)))
		"line":
			_show_line(key)
		"event":
			var events := get_node_or_null("/root/KilnEvents")
			if events != null:
				events.run(key.get("commands", []), "cutscene:" + current_id)
		"call":
			var node2 := _node(str(track.get("node", "")))
			if node2 != null and node2.has_method(str(key.get("method", ""))):
				node2.callv(str(key["method"]), key.get("args", []))


func _localised(text: String) -> String:
	var i18n := get_node_or_null("/root/KilnI18n")
	var out: String = i18n.t(text) if i18n != null else text
	var templates := get_node_or_null("/root/KilnText")
	return templates.render(out) if templates != null else out


func _show_line(key: Dictionary) -> void:
	var who := str(key.get("who", ""))
	var hub := get_node_or_null("/root/KilnHub")
	if who != "" and hub != null and not hub.character(who).is_empty():
		who = hub.character_name(who)
	var text := _localised(str(key.get("text", "")))
	if _label == null and not test_mode:
		_build_label()
	subtitle = ("%s: %s" % [who, text]) if who != "" else text
	_label_until = time + float(key.get("hold", 3.0))
	if _label != null:
		_label.text = subtitle
		_label.visible = true
	var voice_path := str(key.get("voice", ""))
	if voice_path != "":
		_play_voice(voice_path)


var subtitle := ""


func _build_label() -> void:
	_bars = Control.new()
	_bars.set_anchors_preset(Control.PRESET_FULL_RECT)
	_bars.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_bars)
	_label = Label.new()
	_label.name = "Subtitle"
	_label.set_anchors_preset(Control.PRESET_BOTTOM_WIDE)
	_label.offset_top = -120
	_label.offset_bottom = -40
	_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_label.add_theme_font_size_override("font_size", 24)
	_label.add_theme_color_override("font_outline_color", Color.BLACK)
	_label.add_theme_constant_override("outline_size", 6)
	_bars.add_child(_label)


func _play_voice(path: String) -> void:
	if test_mode or not ResourceLoader.exists(path):
		return
	if _voice == null:
		_voice = AudioStreamPlayer.new()
		_voice.bus = "Voice" if AudioServer.get_bus_index("Voice") >= 0 else "Master"
		add_child(_voice)
	_voice.stream = load(path)
	_voice.play()


func _play_audio(path: String, bus: String, loop: bool) -> void:
	if test_mode or not ResourceLoader.exists(path):
		return
	if _music == null:
		_music = AudioStreamPlayer.new()
		add_child(_music)
	_music.bus = bus if AudioServer.get_bus_index(bus) >= 0 else "Master"
	var stream: AudioStream = load(path)
	if loop and stream is AudioStreamOggVorbis:
		stream.loop = true
	_music.stream = stream
	_music.play()


# Jumps to `at` seconds as if the cutscene had run up to there (one-shot keys before it do not fire again).
## Jumps to a time and applies the property tracks.
func seek(at: float) -> void:
	time = clampf(at, 0.0, length())
	apply_properties(time)
	_last_time = time


## Advances the cutscene by [param delta] seconds (it does this itself every frame unless [member test_mode]).
func step(delta: float) -> void:
	if not playing or paused:
		return
	var before := _last_time
	time = minf(time + delta * speed, length())
	apply_properties(time)
	fire_between(before, time)
	_first_frame = false
	_last_time = time
	if _label != null and _label.visible and time > _label_until:
		_label.visible = false
	if time >= length():
		_end(false)


func _process(delta: float) -> void:
	if playing and not test_mode:
		step(delta)


func _unhandled_input(event: InputEvent) -> void:
	if playing and bool(data.get("skippable", true)) and event.is_action_pressed("ui_cancel"):
		get_viewport().set_input_as_handled()
		skip()


## Jumps to the end state; events, calls and animations that had not run still run.
func skip() -> void:
	if not playing:
		return
	_skipped = true
	var before := _last_time
	time = length()
	apply_properties(time)
	for track in data.get("tracks", []):
		var type := str(track.get("type", ""))
		if type == "event" or type == "call" or type == "animation":
			for key in track.get("keys", []):
				if float(key.get("t", 0.0)) > before:
					_fire(type, track, key)
	_end(true)


func _end(skipped: bool) -> void:
	if not playing:
		return
	playing = false
	if _label != null:
		_label.visible = false
	if _voice != null:
		_voice.stop()
	if _music != null:
		_music.stop()
	finished.emit(current_id, skipped)


## Starts a cutscene. Returns false if one is playing or the file is missing.
func start(id: String) -> bool:
	if playing or not load_file(id):
		return false
	time = 0.0
	_last_time = 0.0
	_first_frame = true
	_skipped = false
	playing = true
	paused = false
	started.emit(id)
	apply_properties(0.0)
	fire_between(-1.0, 0.0)
	_first_frame = false
	return true


# Plays a cutscene and waits for it to end. Returns true when the player skipped it.
## Starts a cutscene and waits for it. Returns true when it was skipped. Await it.
func play(id: String) -> bool:
	if not start(id):
		return false
	var result: Array = await finished
	return bool(result[1])


## Runs the [code]cutscene[/code] event command.
func run_command(c: Dictionary) -> void:
	await play(str(c.get("id", "")))
