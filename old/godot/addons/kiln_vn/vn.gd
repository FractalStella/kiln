extends Node
## Kiln Kit: visual-novel stage (background, character sprites), voice, rollback and a script runner.
## Autoload name: KilnVN. Commands are added to KilnEvents: bg, show, hide, move, expression, voice, clear_stage.
## `play(commands)` runs a top-level script with rollback (Ctrl+Z / mouse wheel up in your game: call KilnVN.rollback()).

signal stage_changed
signal rolled_back

const POS := {"far_left": 0.1, "left": 0.25, "center": 0.5, "right": 0.75, "far_right": 0.9}

var bg_path := ""
var chars := {}
var history: Array = []
var running := false
var voice_path := ""

var _layer: CanvasLayer
var _bg: TextureRect
var _bg_video: VideoStreamPlayer
var _stage: Control
var _nodes := {}
var _voice: AudioStreamPlayer
var _pending_voice := ""
var _rollback_req := false
var _snaps: Array = []
var _test_once := true
const _Lip := preload("res://addons/kiln_vn/lipsync.gd")
var speaker := ""
var lip_sync := true
var _lip_level := 0.0
var _lip_step := 0
var _lip_vowel := ""


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	_layer = CanvasLayer.new()
	_layer.layer = 10
	add_child(_layer)
	_stage = Control.new()
	_stage.set_anchors_preset(Control.PRESET_FULL_RECT)
	_stage.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_layer.add_child(_stage)
	_bg = TextureRect.new()
	_bg.set_anchors_preset(Control.PRESET_FULL_RECT)
	_bg.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_bg.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_COVERED
	_bg.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_stage.add_child(_bg)
	_voice = AudioStreamPlayer.new()
	_voice.bus = "Voice" if AudioServer.get_bus_index("Voice") >= 0 else "Master"
	add_child(_voice)
	_register.call_deferred()


func _register() -> void:
	var save := _save()
	if save != null:
		save.register("vn", state, restore_state)


func _save() -> Node:
	return get_node_or_null("/root/KilnSave")


func _process(delta: float) -> void:
	if not lip_sync or speaker == "" or not chars.has(speaker) or _voice == null:
		return
	var wanted := 0.0
	if _voice.playing:
		var index := AudioServer.get_bus_index(_voice.bus)
		wanted = _Lip.level_from_db(AudioServer.get_bus_peak_volume_left_db(index, 0)) if index >= 0 else 1.0
	_set_mouth(wanted, delta)


func _set_mouth(wanted: float, delta: float) -> void:
	_lip_level = move_toward(_lip_level, wanted, (18.0 if wanted > _lip_level else 10.0) * delta)
	var step := _Lip.quantize(_lip_level, 3)
	var vowel_now := _Lip.bus_viseme(_voice.bus) if step > 0 and _voice.playing else ""
	if step == _lip_step and vowel_now == _lip_vowel:
		return
	_lip_step = step
	_lip_vowel = vowel_now
	var hub := _hub()
	var node: TextureRect = _nodes.get(speaker)
	if hub == null or node == null or not is_instance_valid(node):
		return
	var face := str(chars[speaker].get("face", "default"))
	var tex: Texture2D = null
	var who: KilnCharacter = hub.character(speaker)
	var mouths: Dictionary = who.mouths.get(face, {}) if who != null else {}
	if step > 0 and not mouths.is_empty():
		var pick := str(mouths.get(vowel_now, "")) if vowel_now != "" else ""
		if pick == "":
			pick = str(mouths.get("half" if step == 1 else "open", ""))
		if pick != "" and ResourceLoader.exists(pick):
			tex = load(pick)
	if tex == null and step == 1:
		tex = hub.portrait(speaker, face + "_half")
	elif tex == null and step == 2:
		tex = hub.portrait(speaker, face + "_open")
	if tex == null:
		tex = hub.portrait(speaker, face)
	if tex != null:
		node.texture = tex


func _events() -> Node:
	return get_node_or_null("/root/KilnEvents")


# The characters, kept by the Narration package (KilnNarration.cast).
func _hub() -> KilnCast:
	var narration := get_node_or_null("/root/KilnNarration")
	return narration.cast if narration != null else null


func _fast() -> bool:
	var u := get_node_or_null("/root/KilnNarration")
	return u != null and u.test_mode


# ---- stage state -----------------------------------------------------------
## A copy of the stage: the background path and every character with its face and position. Saved with KilnSave slots when it is there.
func state() -> Dictionary:
	return {"bg": bg_path, "chars": chars.duplicate(true)}


## Rebuilds the stage from a state() copy, with no fades ({} empties it, as for a new game).
func restore_state(st: Dictionary) -> void:
	clear_stage()
	bg_path = ""
	set_background(str(st.get("bg", "")), 0.0)
	for id in st.get("chars", {}):
		var c: Dictionary = st["chars"][id]
		show_character(str(id), str(c.get("face", "default")), str(c.get("pos", "center")), 0.0)


## Removes every character from the stage.
func clear_stage() -> void:
	for id in _nodes.keys():
		if is_instance_valid(_nodes[id]):
			_nodes[id].queue_free()
	_nodes.clear()
	chars.clear()
	stage_changed.emit()


## Changes the background picture (or an .ogv / .webm video) with a fade.
func set_background(path: String, fade_time: float = 0.4) -> void:
	bg_path = path
	if _bg == null:
		return
	if path.get_extension().to_lower() in ["ogv", "webm"]:
		_play_bg_video(path)
		stage_changed.emit()
		return
	if _bg_video != null:
		_bg_video.stop()
		_bg_video.visible = false
	var tex: Texture2D = load(path) if path != "" and ResourceLoader.exists(path) else null
	if fade_time > 0.0 and not _fast() and tex != null:
		var tw := create_tween()
		tw.tween_property(_bg, "modulate:a", 0.0, fade_time * 0.5)
		await tw.finished
		_bg.texture = tex
		_censor(_bg, path)
		var tw2 := create_tween()
		tw2.tween_property(_bg, "modulate:a", 1.0, fade_time * 0.5)
		await tw2.finished
	else:
		_bg.texture = tex
		_censor(_bg, path)
		_bg.modulate.a = 1.0
	stage_changed.emit()


func _censor(node: Control, key: String) -> void:
	var script_path := "res://addons/kiln_censor/censor.gd"
	if ResourceLoader.exists(script_path):
		load(script_path).apply_regions(node, key)


func _play_bg_video(path: String) -> void:
	if _bg_video == null:
		_bg_video = VideoStreamPlayer.new()
		_bg_video.name = "BgVideo"
		_bg_video.expand = true
		_bg_video.loop = true
		_bg_video.set_anchors_preset(Control.PRESET_FULL_RECT)
		_bg_video.mouse_filter = Control.MOUSE_FILTER_IGNORE
		_bg.get_parent().add_child(_bg_video)
		_bg.get_parent().move_child(_bg_video, _bg.get_index() + 1)
	var vs = load(path)
	if vs is VideoStream:
		_bg_video.stream = vs
		_bg_video.visible = true
		_bg.modulate.a = 0.0
		_bg_video.play()


func _slot_x(pos: String) -> float:
	return float(POS.get(pos, 0.5))


## Puts a character from the cast on the stage with a face and a position (left, center, right...), fading in.
func show_character(id: String, face: String = "default", pos: String = "center", fade_time: float = 0.25) -> void:
	chars[id] = {"face": face, "pos": pos}
	if _stage == null:
		return
	var tex: Texture2D = null
	var hub := _hub()
	if hub != null:
		tex = hub.portrait(id, face)
	var n: TextureRect = _nodes.get(id)
	if n == null or not is_instance_valid(n):
		n = TextureRect.new()
		n.name = "char_" + id
		n.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		n.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		n.mouse_filter = Control.MOUSE_FILTER_IGNORE
		_stage.add_child(n)
		_nodes[id] = n
		n.modulate.a = 0.0 if fade_time > 0.0 and not _fast() else 1.0
	n.texture = tex
	var vs := _stage.size if _stage.size.x > 1.0 else Vector2(1280, 720)
	var h := vs.y * 0.92
	var w := h * 0.62
	n.size = Vector2(w, h)
	n.position = Vector2(vs.x * _slot_x(pos) - w * 0.5, vs.y - h)
	if fade_time > 0.0 and not _fast():
		var tw := create_tween()
		tw.tween_property(n, "modulate:a", 1.0, fade_time)
	stage_changed.emit()


## Fades a character off the stage.
func hide_character(id: String, fade_time: float = 0.25) -> void:
	chars.erase(id)
	var n: TextureRect = _nodes.get(id)
	_nodes.erase(id)
	if n != null and is_instance_valid(n):
		if fade_time > 0.0 and not _fast():
			var tw := create_tween()
			tw.tween_property(n, "modulate:a", 0.0, fade_time)
			tw.finished.connect(n.queue_free)
		else:
			n.queue_free()
	stage_changed.emit()


## Slides a character to another position.
func move_character(id: String, pos: String, time: float = 0.3) -> void:
	if not chars.has(id):
		return
	chars[id]["pos"] = pos
	var n: TextureRect = _nodes.get(id)
	if n != null and is_instance_valid(n):
		var vs := _stage.size if _stage.size.x > 1.0 else Vector2(1280, 720)
		var x := vs.x * _slot_x(pos) - n.size.x * 0.5
		if time > 0.0 and not _fast():
			create_tween().tween_property(n, "position:x", x, time)
		else:
			n.position.x = x
	stage_changed.emit()


const ANIMS := ["hop", "bounce", "nod", "shake_no", "tremble", "sway", "breathe", "zoom_in", "zoom_out", "flash", "spin", "slide_in_left", "slide_in_right", "drop_in", "shrink_out"]


## Plays a sprite animation on a shown character: hop, bounce, nod, shake_no, tremble, sway, breathe, zoom_in,
## zoom_out, flash, spin, slide_in_left, slide_in_right, drop_in, shrink_out. Await it to wait until it ends.
func animate_character(id: String, preset: String, time: float = 0.4, times: int = 1) -> void:
	var n: TextureRect = _nodes.get(id)
	if n == null or not is_instance_valid(n) or _fast():
		return
	n.pivot_offset = n.size * Vector2(0.5, 1.0)
	var home := n.position
	var t := maxf(time, 0.05)
	var tween := create_tween()
	for _i in maxi(times, 1):
		match preset:
			"hop":
				tween.tween_property(n, "position:y", home.y - 40.0, t * 0.4).set_trans(Tween.TRANS_QUAD).set_ease(Tween.EASE_OUT)
				tween.tween_property(n, "position:y", home.y, t * 0.6).set_trans(Tween.TRANS_BOUNCE).set_ease(Tween.EASE_OUT)
			"bounce":
				tween.tween_property(n, "scale", Vector2(1.06, 0.94), t * 0.3)
				tween.tween_property(n, "scale", Vector2(0.97, 1.04), t * 0.3)
				tween.tween_property(n, "scale", Vector2.ONE, t * 0.4)
			"nod":
				tween.tween_property(n, "position:y", home.y + 14.0, t * 0.5)
				tween.tween_property(n, "position:y", home.y, t * 0.5)
			"shake_no":
				for k in 4:
					tween.tween_property(n, "position:x", home.x + (14.0 if k % 2 == 0 else -14.0), t / 5.0)
				tween.tween_property(n, "position:x", home.x, t / 5.0)
			"tremble":
				for k in 10:
					tween.tween_property(n, "position", home + Vector2(randf_range(-3, 3), randf_range(-2, 2)), t / 11.0)
				tween.tween_property(n, "position", home, t / 11.0)
			"sway":
				tween.tween_property(n, "rotation", deg_to_rad(4.0), t * 0.25)
				tween.tween_property(n, "rotation", deg_to_rad(-4.0), t * 0.5)
				tween.tween_property(n, "rotation", 0.0, t * 0.25)
			"breathe":
				tween.tween_property(n, "scale", Vector2(1.0, 1.025), t * 0.5).set_trans(Tween.TRANS_SINE)
				tween.tween_property(n, "scale", Vector2.ONE, t * 0.5).set_trans(Tween.TRANS_SINE)
			"zoom_in":
				tween.tween_property(n, "scale", Vector2(1.25, 1.25), t).set_trans(Tween.TRANS_CUBIC).set_ease(Tween.EASE_OUT)
			"zoom_out":
				tween.tween_property(n, "scale", Vector2.ONE, t).set_trans(Tween.TRANS_CUBIC).set_ease(Tween.EASE_OUT)
			"flash":
				tween.tween_property(n, "modulate", Color(2.0, 2.0, 2.0, 1.0), t * 0.3)
				tween.tween_property(n, "modulate", Color.WHITE, t * 0.7)
			"spin":
				tween.tween_property(n, "rotation", TAU, t)
				tween.tween_callback(func() -> void: n.rotation = 0.0)
			"slide_in_left", "slide_in_right":
				var from := -n.size.x if preset == "slide_in_left" else (_stage.size.x if _stage.size.x > 1.0 else 1280.0)
				n.position.x = from
				tween.tween_property(n, "position:x", home.x, t).set_trans(Tween.TRANS_CUBIC).set_ease(Tween.EASE_OUT)
			"drop_in":
				n.position.y = home.y - 300.0
				tween.tween_property(n, "position:y", home.y, t).set_trans(Tween.TRANS_BOUNCE).set_ease(Tween.EASE_OUT)
			"shrink_out":
				tween.tween_property(n, "scale", Vector2(0.01, 0.01), t)
				tween.parallel().tween_property(n, "modulate:a", 0.0, t)
	await tween.finished


# ---- voice ---------------------------------------------------------------------
## Plays a voice file and keeps it for the next line, which saves it in the backlog.
func set_voice(path: String) -> void:
	_pending_voice = path
	voice_path = path
	if path != "" and not _fast() and ResourceLoader.exists(path):
		var s = load(path)
		if s != null:
			_voice.stream = s
			_voice.play()


## True while a voice line is playing. KilnNarration's auto mode waits for it.
func voice_playing() -> bool:
	return _voice != null and _voice.playing


## Returns the voice file waiting for the next line and forgets it.
func consume_voice() -> String:
	var v := _pending_voice
	_pending_voice = ""
	return v


## Plays a voice file once, for example when replaying from the backlog.
func play_voice(path: String) -> void:
	if path != "" and ResourceLoader.exists(path) and _voice != null:
		_voice.stream = load(path)
		_voice.play()


# ---- command hook for KilnEvents ------------------------------------------------
## Handles the stage commands of an event script (bg, show, hide, move, expression, voice, clear_stage, nvl). Returns false for any other command.
func run_command(c: Dictionary) -> bool:
	match str(c.get("c", "")):
		"bg":
			await set_background(str(c.get("path", "")), float(c.get("time", 0.4)))
		"show":
			show_character(str(c.get("who", "")), str(c.get("face", "default")), str(c.get("pos", "center")), float(c.get("time", 0.25)))
		"hide":
			hide_character(str(c.get("who", "")), float(c.get("time", 0.25)))
		"move":
			move_character(str(c.get("who", "")), str(c.get("pos", "center")), float(c.get("time", 0.3)))
		"anim":
			await animate_character(str(c.get("who", "")), str(c.get("name", "hop")), float(c.get("time", 0.4)), int(c.get("times", 1)))
		"expression":
			var id := str(c.get("who", ""))
			if chars.has(id):
				show_character(id, str(c.get("face", "default")), str(chars[id].get("pos", "center")), 0.0)
		"voice":
			set_voice(str(c.get("path", "")))
		"clear_stage":
			clear_stage()
		"nvl":
			var ui := get_node_or_null("/root/KilnNarration")
			if ui != null:
				ui.set_nvl(bool(c.get("on", true)))
		"nvl_clear":
			var ui2 := get_node_or_null("/root/KilnNarration")
			if ui2 != null:
				ui2.nvl_clear()
		_:
			return false
	return true


# ---- rollback runner -------------------------------------------------------------
## Steps back to the previous line of the running script, restoring variables, switches and the stage.
func rollback() -> void:
	if running:
		_rollback_req = true
		var ui := get_node_or_null("/root/KilnNarration")
		if ui != null:
			ui.advanced.emit()
			ui.choice_made.emit(-1)


## Test helper: rolls back once, the first time it is called.
func rollback_once() -> void:
	if _test_once:
		_test_once = false
		_rollback_req = true


## Runs an event command list with rollback: every line keeps a snapshot so the player can go back.
func play(commands: Array) -> void:
	var ev := _events()
	var s := _save()
	if ev == null or s == null:
		return
	var game: int = ev._game
	running = true
	_snaps.clear()
	var i := 0
	var guard := 0
	ev.running = true
	while i < commands.size() and guard < 1000000:
		guard += 1
		var c = commands[i]
		var kind := str(c.get("c", "")) if c is Dictionary else ""
		_snaps.append({"i": i, "kind": kind, "data": s.data.duplicate(true), "stage": state(), "hist": history.size()})
		if _snaps.size() > 300:
			_snaps.pop_front()
		var code: int = await ev._exec([c], game)
		if _rollback_req:
			_rollback_req = false
			var target := -1
			for k in range(_snaps.size() - 2, -1, -1):
				if str(_snaps[k]["kind"]) in ["text", "choice", "dialogue"]:
					target = k
					break
			if target >= 0:
				var snap: Dictionary = _snaps[target]
				s.data = snap["data"].duplicate(true)
				restore_state(snap["stage"])
				history.resize(int(snap["hist"]))
				i = int(snap["i"])
				_snaps.resize(target)
				rolled_back.emit()
				continue
		if game != ev._game or code == ev.END:
			break
		if code == ev.JUMP:
			var label: int = ev.find_label(commands)
			if label >= 0:
				i = label + 1
				continue
			ev.warn_no_label("the script")
			break
		i += 1
	running = false
	if game == ev._game:
		ev.running = false
