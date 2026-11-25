class_name KilnScenePlayer
extends Node
## Kiln Kit: plays an animated scene made of stages (loops), with speed and intensity, voice banks that never repeat, sound effects on a timeline,
## clickable zones, overlays and variants. Works with any AnimationPlayer (Rig and Animate exports have one).
##
## Definition (JSON, or a Dictionary):
## {"player": "AnimationPlayer", "stages": [{"name": "Start", "animation": "loop1", "speed": [0.6, 1.8], "voice": "bank", "sfx": [{"t": 0.5, "path": "res://a.ogg"}],
##   "variants": {"closeup": {"animation": "loop1_cu", "camera": "CameraB"}}}],
##  "voice_banks": {"bank": [["tier0_a.ogg", "tier0_b.ogg"], ["tier1_a.ogg"]]}, "overlays": {"sweat": "Overlays/Sweat"}, "zones": [{"area": "Zones/A", "action": "intensity+0.15"}],
##  "idle_breath": "Body"}

signal stage_started(index: int)
signal voice_requested(path: String)
signal sfx_requested(path: String)
signal finished

@export_file("*.json") var definition_file := ""
@export var auto_advance_seconds := 0.0

var def := {}
var stage := -1
var intensity := 0.5
var variant := "default"
var player: AnimationPlayer

var _last_voice := {}
var _sfx_done := {}
var _stage_time := 0.0
var _breath_t := 0.0
var _auto_t := 0.0


func _ready() -> void:
	if definition_file != "" and FileAccess.file_exists(definition_file):
		load_def(JSON.parse_string(FileAccess.get_file_as_string(definition_file)))


## Loads a scene definition (Dictionary or parsed JSON): finds the AnimationPlayer and connects the clickable zones.
func load_def(d: Variant) -> void:
	def = d if d is Dictionary else {}
	player = get_node_or_null(str(def.get("player", "AnimationPlayer"))) as AnimationPlayer
	if player == null:
		player = get_parent().get_node_or_null(str(def.get("player", "AnimationPlayer"))) as AnimationPlayer
	for z in def.get("zones", []):
		var a := get_node_or_null(str(z.get("area", ""))) as Area2D
		if a == null:
			a = get_parent().get_node_or_null(str(z.get("area", ""))) as Area2D
		if a != null:
			a.input_event.connect(func(_vp: Node, ev: InputEvent, _i: int) -> void:
				if ev is InputEventMouseButton and ev.pressed and ev.button_index == MOUSE_BUTTON_LEFT:
					zone_action(str(z.get("action", ""))))


## How many stages the scene has.
func stage_count() -> int:
	return (def.get("stages", []) as Array).size()


## The Dictionary of the stage that is playing, or empty.
func current() -> Dictionary:
	var s: Array = def.get("stages", [])
	return s[stage] if stage >= 0 and stage < s.size() else {}


func _anim_name(st: Dictionary) -> String:
	var v: Dictionary = st.get("variants", {})
	if variant != "default" and v.has(variant) and v[variant].has("animation"):
		return str(v[variant]["animation"])
	return str(st.get("animation", ""))


## Starts a stage: its animation (looping unless the stage says otherwise), speed and camera. Emits stage_started, or finished when the index is past the end.
func play_stage(i: int) -> void:
	var stages: Array = def.get("stages", [])
	if i < 0 or i >= stages.size():
		finished.emit()
		return
	stage = i
	_sfx_done.clear()
	_stage_time = 0.0
	_auto_t = 0.0
	var st: Dictionary = stages[i]
	if player != null:
		var an := _anim_name(st)
		if player.has_animation(an):
			var a := player.get_animation(an)
			a.loop_mode = Animation.LOOP_LINEAR if st.get("loop", true) else Animation.LOOP_NONE
			player.play(an)
	_apply_speed()
	_apply_camera(st)
	stage_started.emit(i)


func _apply_camera(st: Dictionary) -> void:
	var v: Dictionary = st.get("variants", {})
	if variant != "default" and v.has(variant) and v[variant].has("camera"):
		var cam := get_node_or_null(str(v[variant]["camera"]))
		if cam == null:
			cam = get_parent().get_node_or_null(str(v[variant]["camera"]))
		if cam is Camera2D or cam is Camera3D:
			cam.make_current()


## Plays the next stage.
func next_stage() -> void:
	play_stage(stage + 1)


## Plays the previous stage.
func prev_stage() -> void:
	play_stage(maxi(stage - 1, 0))


## Sets how intense the scene is from 0.0 to 1.0. Animation speed moves between the stage's two speeds and voice lines follow the tier.
func set_intensity(x: float) -> void:
	intensity = clampf(x, 0.0, 1.0)
	_apply_speed()


func _apply_speed() -> void:
	var sp: Array = current().get("speed", [1.0, 1.0])
	if player != null and sp.size() >= 2:
		player.speed_scale = lerpf(float(sp[0]), float(sp[1]), intensity)


## Switches the stage to a variant (another animation and camera) and keeps the playing position.
func set_variant(v: String) -> void:
	variant = v
	if stage >= 0:
		var pos := player.current_animation_position if player != null else 0.0
		play_stage(stage)
		if player != null and player.is_playing():
			player.seek(pos, true)


## Shows or hides one of the named overlay nodes.
func set_overlay(name: String, on: bool) -> void:
	var path := str((def.get("overlays", {}) as Dictionary).get(name, ""))
	var n := get_node_or_null(path)
	if n == null:
		n = get_parent().get_node_or_null(path)
	if n != null:
		n.visible = on


## Picks a voice line for the current intensity from the stage's bank, never the same line twice in a row.
func pick_voice(bank: String = "") -> String:
	var b := bank if bank != "" else str(current().get("voice", ""))
	var tiers: Array = (def.get("voice_banks", {}) as Dictionary).get(b, [])
	if tiers.is_empty():
		return ""
	var t := clampi(int(intensity * float(tiers.size())), 0, tiers.size() - 1)
	var lines: Array = tiers[t]
	if lines.is_empty():
		return ""
	var pick := randi() % lines.size()
	var key := "%s:%d" % [b, t]
	if lines.size() > 1 and _last_voice.get(key, -1) == pick:
		pick = (pick + 1 + randi() % (lines.size() - 1)) % lines.size()
	_last_voice[key] = pick
	return str(lines[pick])


## Picks a voice line and emits voice_requested with its path.
func say_voice() -> void:
	var p := pick_voice()
	if p != "":
		voice_requested.emit(p)


## Runs a zone action: intensity+0.15, stage:2, next, voice, or overlay:name,on / off.
func zone_action(action: String) -> void:
	if action.begins_with("intensity"):
		var d := float(action.substr(9))
		set_intensity(intensity + d)
		say_voice()
	elif action.begins_with("stage:"):
		play_stage(int(action.substr(6)))
	elif action == "next":
		next_stage()
	elif action.begins_with("voice"):
		say_voice()
	elif action.begins_with("overlay:"):
		var parts := action.substr(8).split(",")
		set_overlay(parts[0], parts.size() < 2 or parts[1] != "off")


func _process(delta: float) -> void:
	if stage < 0:
		return
	_stage_time += delta * (player.speed_scale if player != null else 1.0)
	var st := current()
	var len := player.current_animation_length if player != null and player.current_animation != "" else 0.0
	var t := fposmod(_stage_time, len) if len > 0.0 else _stage_time
	var round_no := int(_stage_time / len) if len > 0.0 else 0
	for i in range((st.get("sfx", []) as Array).size()):
		var e: Dictionary = st["sfx"][i]
		var key := "%d:%d" % [i, round_no if e.get("every_loop", true) else 0]
		if t >= float(e.get("t", 0.0)) and not _sfx_done.has(key):
			_sfx_done[key] = true
			sfx_requested.emit(str(e.get("path", "")))
	var br := str(def.get("idle_breath", ""))
	if br != "" and (player == null or not player.is_playing()):
		var n := get_node_or_null(br) as Node2D
		if n == null:
			n = get_parent().get_node_or_null(br) as Node2D
		if n != null:
			_breath_t += delta
			n.scale = Vector2.ONE * (1.0 + sin(_breath_t * 1.8) * 0.006)
	if auto_advance_seconds > 0.0:
		_auto_t += delta
		if _auto_t >= auto_advance_seconds:
			next_stage()
