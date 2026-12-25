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
signal region_touched(region: String, gesture: String)

const BONES := ["Hips", "Spine", "Chest", "Neck", "Head", "LeftUpperArm", "LeftLowerArm", "LeftHand", "RightUpperArm", "RightLowerArm", "RightHand", "LeftUpperLeg", "LeftLowerLeg", "LeftFoot", "RightUpperLeg", "RightLowerLeg", "RightFoot"]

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
var _speed_now := 1.0
var _pose_keys: Array = []
var _pose_skeleton: Skeleton3D = null
var _pose_loop := true
var _voice_player: AudioStreamPlayer = null
var _lip: KilnLipSync = null
var _clock := 0.0
var _touch := {}
var _cooled := {}
# True once the last stage is over (see finished).
var _over := false
# What load_def connected to the clickable zones: [area, handler].
var _zone_links: Array = []
# The camera in use before a variant switched to its own.
var _own_camera: Node = null


func _ready() -> void:
	process_priority = 100
	if definition_file != "" and FileAccess.file_exists(definition_file):
		load_def(JSON.parse_string(FileAccess.get_file_as_string(definition_file)))


## Loads a scene definition (Dictionary or parsed JSON): finds the AnimationPlayer and connects the clickable zones.
func load_def(d: Variant) -> void:
	def = d if d is Dictionary else {}
	player = get_node_or_null(str(def.get("player", "AnimationPlayer"))) as AnimationPlayer
	if player == null:
		player = get_parent().get_node_or_null(str(def.get("player", "AnimationPlayer"))) as AnimationPlayer
	for link in _zone_links:
		if is_instance_valid(link[0]):
			link[0].input_event.disconnect(link[1])
	_zone_links.clear()
	for z in def.get("zones", []):
		var a := get_node_or_null(str(z.get("area", ""))) as Area2D
		if a == null:
			a = get_parent().get_node_or_null(str(z.get("area", ""))) as Area2D
		if a != null:
			var on_click := func(_vp: Node, ev: InputEvent, _i: int) -> void:
				if ev is InputEventMouseButton and ev.pressed and ev.button_index == MOUSE_BUTTON_LEFT:
					zone_action(str(z.get("action", "")))
			a.input_event.connect(on_click)
			_zone_links.append([a, on_click])
	_touch = {}
	_cooled = {}
	_setup_mouth()
	_setup_censor()


func _near(path: String) -> Node:
	if path == "":
		return null
	var found := get_node_or_null(path)
	if found == null and get_parent() != null:
		found = get_parent().get_node_or_null(path)
	return found


func _setup_mouth() -> void:
	if _lip != null:
		_lip.queue_free()
		_lip = null
	var spec: Dictionary = def.get("mouth", {})
	var target := _near(str(spec.get("node", "")))
	if target == null:
		return
	_lip = KilnLipSync.new()
	_lip.target = target
	_lip.blend_shape = str(spec.get("blend_shape", ""))
	var pictures: Array[Texture2D] = []
	for path in spec.get("textures", []):
		if ResourceLoader.exists(str(path)):
			pictures.append(load(str(path)))
	_lip.textures = pictures
	add_child(_lip)
	_voice_player = _ensure_voice()
	_lip.player = _voice_player


## The KilnLipSync driving the mouth, or null.
func mouth() -> KilnLipSync:
	return _lip


func _ensure_voice() -> AudioStreamPlayer:
	if _voice_player == null:
		_voice_player = AudioStreamPlayer.new()
		_voice_player.bus = "Voice" if AudioServer.get_bus_index("Voice") >= 0 else "Master"
		add_child(_voice_player)
	return _voice_player


## The file for a voice line: voice_dir plus the name, in the current language.
func voice_path(line: String) -> String:
	var path := line
	if not (line == "" or line.begins_with("res://") or line.begins_with("user://")):
		var folder := str(def.get("voice_dir", ""))
		path = line if folder == "" else folder.path_join(line)
	# Voices per language come from Godot's translation remaps (Project Settings > Localization > Remaps).
	return path


## Plays a voice line and moves the mouth.
func speak(line: String) -> void:
	var path := voice_path(line)
	var heard := ResourceLoader.exists(path)
	if _lip != null:
		_lip.stop_text()
		if heard:
			_lip.player = _ensure_voice()
		else:
			_lip.player = null
			var words := str((def.get("voice_text", {}) as Dictionary).get(line, ""))
			if words != "":
				_lip.start_text(words)
	if heard and (_lip != null or bool(def.get("play_voice", false))):
		var player_node := _ensure_voice()
		player_node.stream = load(path)
		player_node.play()


func _setup_censor() -> void:
	var spec: Dictionary = def.get("censor", {})
	var surface := _near(str(spec.get("surface", def.get("surface", "")))) as Control
	if surface != null:
		KilnCensorRegion.apply_regions(surface, str(spec.get("key", def.get("picture", ""))), spec.get("regions", []))


## The touch regions of the current stage.
func regions() -> Array:
	var own: Array = current().get("regions", [])
	return own if not own.is_empty() else def.get("regions", [])


## True when a point lies inside a region.
static func region_hit(region: Dictionary, point: Vector2) -> bool:
	var points: Array = region.get("points", [])
	if points.size() >= 3:
		var shape := PackedVector2Array()
		for p in points:
			shape.append(Vector2(float(p[0]), float(p[1])))
		return Geometry2D.is_point_in_polygon(point, shape)
	var r: Array = region.get("rect", [0.0, 0.0, 0.0, 0.0])
	var box := Rect2(float(r[0]), float(r[1]), float(r[2]), float(r[3]))
	if not box.has_point(point):
		return false
	if str(region.get("shape", "rect")) == "ellipse":
		var half := box.size * 0.5
		if half.x <= 0.0 or half.y <= 0.0:
			return false
		return ((point - box.get_center()) / half).length_squared() <= 1.0
	return true


## The region under a point, or an empty Dictionary.
func region_at(point: Vector2) -> Dictionary:
	var list := regions()
	for i in range(list.size() - 1, -1, -1):
		if region_hit(list[i], point):
			return list[i]
	return {}


## Feeds a pointer event (press, move, release) into the regions.
func pointer(phase: String, point: Vector2) -> void:
	if phase == "down":
		var region := region_at(point)
		_touch = {} if region.is_empty() else {"region": region, "last": point, "travel": 0.0, "bank": 0.0, "held": 0.0}
		return
	if _touch.is_empty():
		return
	var active: Dictionary = _touch["region"]
	var gesture := str(active.get("gesture", "tap"))
	if phase == "move":
		var moved: float = point.distance_to(_touch["last"])
		_touch["last"] = point
		_touch["travel"] = float(_touch["travel"]) + moved
		if gesture == "rub" and region_hit(active, point):
			_touch["bank"] = float(_touch["bank"]) + moved
			var need := maxf(float(active.get("amount", 0.15)), 0.01)
			if float(_touch["bank"]) >= need:
				_touch["bank"] = 0.0
				_fire_region(active, gesture)
	elif phase == "up":
		if gesture == "tap" and region_hit(active, point) and float(_touch["travel"]) < 0.04:
			_fire_region(active, gesture)
		_touch = {}


func _fire_region(region: Dictionary, gesture: String) -> void:
	var label := str(region.get("name", ""))
	var wait := float(region.get("cooldown", 0.2))
	var key := label + str(region.get("action", ""))
	if _cooled.has(key) and _clock - float(_cooled[key]) < wait:
		return
	_cooled[key] = _clock
	for part in str(region.get("action", "")).split(";", false):
		zone_action(part.strip_edges())
	region_touched.emit(label, gesture)


## The rectangle the scene draws into.
func surface_rect() -> Rect2:
	var surface := _near(str(def.get("surface", "")))
	if surface is Control:
		var area := KilnCensorRegion.area_of(surface)
		return Rect2(surface.global_position + area.position, area.size)
	if surface is Sprite2D and surface.texture != null:
		var local: Rect2 = surface.get_rect()
		return surface.get_global_transform() * local
	return get_viewport().get_visible_rect()


func _unhandled_input(event: InputEvent) -> void:
	if stage < 0 or regions().is_empty():
		return
	var phase := ""
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		phase = "down" if event.pressed else "up"
	elif event is InputEventMouseMotion and not _touch.is_empty():
		phase = "move"
	if phase == "":
		return
	var area := surface_rect()
	if area.size.x <= 0.0 or area.size.y <= 0.0:
		return
	pointer(phase, (event.position - area.position) / area.size)


func _setup_pose(st: Dictionary) -> void:
	_pose_keys = []
	_pose_skeleton = null
	var spec: Dictionary = st.get("pose", def.get("pose", {}))
	if spec.is_empty():
		return
	_pose_skeleton = _near(str(spec.get("skeleton", ""))) as Skeleton3D
	_pose_loop = bool(spec.get("loop", true))
	var keys: Array = spec.get("keys", [])
	var file := str(spec.get("clip", ""))
	if keys.is_empty() and file != "" and FileAccess.file_exists(file):
		var parsed: Variant = JSON.parse_string(FileAccess.get_file_as_string(file))
		if parsed is Dictionary:
			keys = parsed.get("keys", [])
		elif parsed is Array:
			keys = parsed
	_pose_keys = keys


## A rotation from euler degrees.
static func joint_rotation(degrees: Array) -> Quaternion:
	var turn := Vector3(deg_to_rad(float(degrees[0])), deg_to_rad(float(degrees[1])), deg_to_rad(float(degrees[2])))
	return Basis.from_euler(turn, EULER_ORDER_YXZ).get_rotation_quaternion()


## The blended pose of keys at a time.
static func pose_at(keys: Array, at: float, loop: bool = true) -> Array:
	if keys.is_empty():
		return []
	var end := float(keys[-1][0])
	var t := fposmod(at, end) if loop and end > 0.0 else minf(at, end)
	var a: Array = keys[0]
	var b: Array = keys[0]
	for i in range(keys.size()):
		if float(keys[i][0]) <= t:
			a = keys[i]
			b = keys[mini(i + 1, keys.size() - 1)]
	var span := float(b[0]) - float(a[0])
	var f := 0.0 if span <= 0.0 else clampf((t - float(a[0])) / span, 0.0, 1.0)
	var out := []
	for j in range(mini((a[1] as Array).size(), (b[1] as Array).size())):
		out.append(joint_rotation(a[1][j]).slerp(joint_rotation(b[1][j]), f))
	return out


## Poses the figure at a time of the current animation.
func apply_pose(at: float) -> void:
	if _pose_skeleton == null or not is_instance_valid(_pose_skeleton):
		return
	var turns := pose_at(_pose_keys, at, _pose_loop)
	for j in range(mini(turns.size(), BONES.size())):
		var bone := _pose_skeleton.find_bone(BONES[j])
		if bone >= 0:
			_pose_skeleton.set_bone_pose_rotation(bone, turns[j])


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
		_over = true
		finished.emit()
		return
	stage = i
	_over = false
	_sfx_done.clear()
	_stage_time = 0.0
	_auto_t = 0.0
	_show_stage()


# Shows the current stage in the current variant, at the time its clock is at.
func _show_stage() -> void:
	var st := current()
	if player != null:
		var an := _anim_name(st)
		if player.has_animation(an):
			var a := player.get_animation(an)
			a.loop_mode = Animation.LOOP_LINEAR if st.get("loop", true) else Animation.LOOP_NONE
			player.play(an)
	_setup_pose(st)
	_apply_speed()
	_apply_camera(st)
	apply_pose(_stage_time)
	stage_started.emit(stage)


func _apply_camera(st: Dictionary) -> void:
	var v: Dictionary = st.get("variants", {})
	var cam: Node = null
	if variant != "default" and v.has(variant):
		cam = _near(str(v[variant].get("camera", "")))
	if cam is Camera2D or cam is Camera3D:
		if _own_camera == null:
			_own_camera = get_viewport().get_camera_2d() if cam is Camera2D else get_viewport().get_camera_3d()
		cam.make_current()
	elif is_instance_valid(_own_camera):
		_own_camera.make_current()
		_own_camera = null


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
	_speed_now = lerpf(float(sp[0]), float(sp[1]), intensity) if sp.size() >= 2 else 1.0
	if player != null and sp.size() >= 2:
		player.speed_scale = _speed_now


## Switches the stage to a variant (another animation and camera; "default" goes back to the stage's own) and keeps the playing position.
func set_variant(v: String) -> void:
	variant = v
	if stage >= 0:
		var pos := player.current_animation_position if player != null else 0.0
		_show_stage()
		if player != null and player.is_playing():
			player.seek(pos, true)


## Shows or hides one of the named overlay nodes.
func set_overlay(key: String, on: bool) -> void:
	var path := str((def.get("overlays", {}) as Dictionary).get(key, ""))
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
		speak(p)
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


## Advances the scene by [param delta] seconds.
func tick(delta: float) -> void:
	_clock += delta
	if _touch.is_empty():
		return
	var active: Dictionary = _touch["region"]
	if str(active.get("gesture", "tap")) == "hold":
		_touch["held"] = float(_touch["held"]) + delta
		if float(_touch["held"]) >= maxf(float(active.get("amount", 0.6)), 0.05):
			_touch["held"] = 0.0
			_fire_region(active, "hold")


func _process(delta: float) -> void:
	tick(delta)
	if stage < 0:
		return
	_stage_time += delta * _speed_now
	apply_pose(_stage_time)
	var st := current()
	var len := player.current_animation_length if player != null and player.current_animation != "" else 0.0
	var t := fposmod(_stage_time, len) if len > 0.0 else _stage_time
	var round_no := int(_stage_time / len) if len > 0.0 else 0
	for i in range((st.get("sfx", []) as Array).size()):
		var e: Dictionary = st["sfx"][i]
		# The loop in which it was last heard; -1 before the first time.
		var this_round := round_no if e.get("every_loop", true) else 0
		if t >= float(e.get("t", 0.0)) and int(_sfx_done.get(i, -1)) < this_round:
			_sfx_done[i] = this_round
			sfx_requested.emit(str(e.get("path", "")))
	var br := str(def.get("idle_breath", ""))
	if br != "" and (player == null or not player.is_playing()):
		var n := get_node_or_null(br) as Node2D
		if n == null:
			n = get_parent().get_node_or_null(br) as Node2D
		if n != null:
			_breath_t += delta
			n.scale = Vector2.ONE * (1.0 + sin(_breath_t * 1.8) * 0.006)
	if auto_advance_seconds > 0.0 and not _over:
		_auto_t += delta
		if _auto_t >= auto_advance_seconds:
			next_stage()
