extends Node
## Kiln Kit: cast, moments (CGs, scenes, replays), the ledger of what is unlocked, and the build profile.
## Autoload name: KilnHub. Data lives in res://kiln/ (cast.json, moments.json, build.json) and is edited in Kiln (Hub).

signal unlocked(id: String)
signal track_unlocked(id: String)

const DIR := "res://kiln"

var cast := {}
var moments := {}
var tracks := {}
var build := {"profile": "dev", "exclude_tags": [], "censor": "none", "languages": [], "tier": ""}


func _ready() -> void:
	load_all()
	# A build made for one language plays in it, whatever the player's system uses.
	var langs: Array = build.get("languages", [])
	if langs.size() == 1:
		TranslationServer.set_locale(str(langs[0]))


func _read(path: String) -> Variant:
	if not FileAccess.file_exists(path):
		return null
	return JSON.parse_string(FileAccess.get_file_as_string(path))


## Reads cast.json, moments.json, music.json and build.json again (mods merged in). Called on start; call it after changing the files.
func load_all() -> void:
	cast = {}
	moments = {}
	tracks = {}
	var mods := get_node_or_null("/root/KilnMods")
	var c = _read(DIR + "/cast.json")
	if mods != null:
		c = mods.merged("cast", c)
	if c is Array:
		for e in c:
			cast[str(e.get("id", ""))] = e
	var m = _read(DIR + "/moments.json")
	if mods != null:
		m = mods.merged("moments", m)
	if m is Array:
		var order := 0
		for e in m:
			e["order"] = order
			order += 1
			moments[str(e.get("id", ""))] = e
	var t = _read(DIR + "/music.json")
	if mods != null:
		t = mods.merged("music", t)
	if t is Array:
		var track_order := 0
		for e in t:
			e["order"] = track_order
			track_order += 1
			tracks[str(e.get("id", ""))] = e
	var b = _read(DIR + "/build.json")
	if b is Dictionary:
		build.merge(b, true)


func _save() -> Node:
	return get_node_or_null("/root/KilnSave")


# ---- cast --------------------------------------------------------------------
## The cast entry for a character id, or an empty Dictionary.
func character(id: String) -> Dictionary:
	return cast.get(id, {})


## Translates a line with Godot's translations (tr).
func tr_text(text: String) -> String:
	return tr(text)


## The translated display name of a character.
func character_name(id: String) -> String:
	return tr_text(str(character(id).get("name", id)))


## The portrait texture of a character for an expression ("default" when the expression is missing), or null.
func portrait(id: String, expression: String = "default") -> Texture2D:
	var ports: Dictionary = character(id).get("portraits", {})
	var worn: Dictionary = outfits(id).get(outfit(id), {})
	if not (worn.get("portraits", {}) as Dictionary).is_empty():
		ports = worn["portraits"]
	if not _made.get(id, {}).is_empty() and _made[id].has("picture"):
		return _made[id]["picture"]
	var path := str(ports.get(expression, ports.get("default", "")))
	if path != "" and (path.ends_with(".tscn") or path.ends_with(".scn")) and ResourceLoader.exists(path):
		return animated_portrait(path, expression)
	if path != "" and ResourceLoader.exists(path):
		return load(path) as Texture2D
	return null


# ---- animated and player-made portraits ------------------------------------------
const STAGE := Vector2i(512, 512)

var _stages := {}
var _made := {}


## A portrait drawn live from a scene (a rigged character from Kiln's Rig or Model). Its "idle" animation plays, "talk" while a line types, and an animation named after the expression wins over idle.
func animated_portrait(path: String, expression: String = "default") -> Texture2D:
	var stage: SubViewport = _stages.get(path)
	if stage == null:
		var scene := load(path) as PackedScene
		if scene == null:
			return null
		stage = SubViewport.new()
		stage.size = STAGE
		stage.transparent_bg = true
		stage.own_world_3d = true
		stage.render_target_update_mode = SubViewport.UPDATE_ALWAYS
		add_child(stage)
		var actor := scene.instantiate()
		stage.add_child(actor)
		_frame_actor(stage, actor)
		_stages[path] = stage
	stage.set_meta("mood", expression)
	_play_on(stage, false)
	return stage.get_texture()


func _frame_actor(stage: SubViewport, actor: Node) -> void:
	if actor is Node3D:
		var box := AABB()
		var first := true
		for mesh in actor.find_children("*", "MeshInstance3D", true, false):
			var part: AABB = (actor as Node3D).global_transform.affine_inverse() * mesh.global_transform * mesh.get_aabb()
			box = part if first else box.merge(part)
			first = false
		if first:
			box = AABB(Vector3(-0.5, 0.0, -0.5), Vector3(1.0, 1.7, 1.0))
		var camera := Camera3D.new()
		camera.projection = Camera3D.PROJECTION_ORTHOGONAL
		camera.size = maxf(box.size.y, box.size.x) * 1.08
		stage.add_child(camera)
		camera.position = box.get_center() + Vector3(0.0, 0.0, box.size.length() * 2.0)
		camera.look_at(box.get_center())
		var light := DirectionalLight3D.new()
		light.rotation_degrees = Vector3(-35.0, 30.0, 0.0)
		stage.add_child(light)
		return
	var area := Rect2()
	var empty := true
	for item in [actor] + actor.find_children("*", "CanvasItem", true, false):
		var local := Rect2()
		if item is Sprite2D and item.texture != null:
			local = item.get_rect()
		elif item is Polygon2D and not item.polygon.is_empty():
			local = Rect2(item.polygon[0], Vector2.ZERO)
			for point in item.polygon:
				local = local.expand(point)
		else:
			continue
		var placed: Rect2 = item.get_global_transform() * local
		area = placed if empty else area.merge(placed)
		empty = false
	if not empty and actor is Node2D:
		var fit := minf(STAGE.x / maxf(area.size.x, 1.0), STAGE.y / maxf(area.size.y, 1.0))
		stage.canvas_transform = Transform2D(0.0, Vector2(fit, fit), 0.0, Vector2(STAGE) * 0.5 - area.get_center() * fit)


func _play_on(stage: SubViewport, talking: bool) -> void:
	var players := stage.find_children("*", "AnimationPlayer", true, false)
	if players.is_empty():
		return
	var player: AnimationPlayer = players[0]
	var mood := str(stage.get_meta("mood", "default"))
	var wanted: Array = ["talk_" + mood, "talk"] if talking else [mood, "idle"]
	for name in wanted:
		if player.has_animation(name):
			if player.current_animation != name:
				player.play(name)
			return
	if player.has_animation("idle"):
		player.play("idle")


## Starts or stops the talking animation of an animated portrait. The text box calls this while a line types.
func portrait_talking(picture: Texture2D, talking: bool) -> void:
	for stage in _stages.values():
		if stage.get_texture() == picture:
			_play_on(stage, talking)
			for mouth in stage.find_children("*", "Node", true, false):
				if mouth.has_method("start_text"):
					if talking:
						mouth.start_text("la la la la la la la la la la la la la la la la")
					else:
						mouth.stop_text()


## Gives a character a picture made while the game runs (see KilnCharacterCreator). Pass null to go back to the cast file.
func set_custom_portrait(id: String, picture: Texture2D) -> void:
	if picture == null:
		_made.erase(id)
	else:
		_made[id] = {"picture": picture}


# ---- wardrobe and voice clips ----------------------------------------------------
## A character's outfits from the cast file: {"name": {"unlock": "moment id or empty", "portraits": {...}}}.
func outfits(id: String) -> Dictionary:
	return character(id).get("outfits", {})


## True when the outfit is free or has been unlocked.
func is_outfit_unlocked(id: String, outfit_name: String) -> bool:
	if not outfits(id).has(outfit_name):
		return false
	return _open_by(str(outfits(id)[outfit_name].get("unlock", "")))


## The outfit the character wears now.
func outfit(id: String) -> String:
	var s := _save()
	if s == null:
		return ""
	return str((s.get_setting("wardrobe", {}) as Dictionary).get(id, ""))


## Dresses a character. An empty name goes back to the usual portraits.
func set_outfit(id: String, outfit_name: String) -> bool:
	var s := _save()
	if s == null or (outfit_name != "" and not is_outfit_unlocked(id, outfit_name)):
		return false
	var worn: Dictionary = (s.get_setting("wardrobe", {}) as Dictionary).duplicate()
	worn[id] = outfit_name
	s.set_setting("wardrobe", worn)
	return true


## Every voice clip of the cast as "character/clip". Clips are cast entries: "voice_clips": [{"id", "title", "path", "unlock"}].
func voice_ids() -> Array:
	var out := []
	for who in cast:
		for clip in cast[who].get("voice_clips", []):
			out.append("%s/%s" % [who, str(clip.get("id", ""))])
	return out


## A voice clip by its key (who/clip id), with the character's name as artist.
func voice_clip(key: String) -> Dictionary:
	var parts := key.split("/", true, 1)
	if parts.size() != 2:
		return {}
	for clip in character(parts[0]).get("voice_clips", []):
		if str(clip.get("id", "")) == parts[1]:
			var found: Dictionary = (clip as Dictionary).duplicate()
			found["artist"] = str(character(parts[0]).get("name", parts[0]))
			return found
	return {}


## True when the voice clip may be played in the voice room.
func is_voice_unlocked(key: String) -> bool:
	return not voice_clip(key).is_empty() and _open_by(str(voice_clip(key).get("unlock", "")))


func _open_by(rule: String) -> bool:
	return rule == "" or rule == "always" or unlock_all_enabled() or is_unlocked(rule)


# ---- visibility (build profile + the player's own content filters) --------------
## Tags that are hidden right now: the build profile's exclude_tags plus the player's own content filters.
func hidden_tags() -> Array:
	var tags: Array = (build.get("exclude_tags", []) as Array).duplicate()
	var s := _save()
	if s != null:
		for t in s.get_setting("filters", []):
			if not tags.has(t):
				tags.append(t)
	return tags


## Position of a tier on the build's tier ladder (0 for none).
func tier_rank(t: String) -> int:
	var ladder: Array = build.get("tiers", [])
	return maxi(0, ladder.find(t)) if t != "" else 0


## True when a moment exists and its tier and tags pass the build profile and the player's filters.
func is_visible(id: String) -> bool:
	if not moments.has(id):
		return false
	var mt := str(moments[id].get("tier", ""))
	if mt != "" and tier_rank(mt) > tier_rank(str(build.get("tier", ""))):
		return false
	var hidden := hidden_tags()
	for t in moments[id].get("tags", []):
		if hidden.has(t):
			return false
	return true


## Ids of every visible moment, in the order of moments.json.
func visible_ids() -> Array:
	var ids := []
	for id in moments:
		if is_visible(id):
			ids.append(id)
	ids.sort_custom(func(a, b) -> bool: return moments[a]["order"] < moments[b]["order"])
	return ids


# ---- ledger ------------------------------------------------------------------
## Marks a moment as unlocked (with the time) and emits [signal unlocked] the first time.
func unlock(id: String) -> void:
	if not moments.has(id):
		push_warning("KilnHub: unknown moment '%s'" % id)
		return
	var s := _save()
	if s == null or s.data["unlocked"].has(id):
		return
	s.data["unlocked"][id] = Time.get_unix_time_from_system()
	unlocked.emit(id)


## True when the player switched on "unlock everything" in the gallery settings.
func unlock_all_enabled() -> bool:
	var s := _save()
	return s != null and bool(s.get_setting("gallery_unlock_all", false))


## Turns the player's "unlock everything" setting on or off.
func set_unlock_all(on: bool) -> void:
	var s := _save()
	if s != null:
		s.set_setting("gallery_unlock_all", on)


## True when a moment or track is unlocked, or when "unlock everything" is on.
func is_unlocked(id: String) -> bool:
	if unlock_all_enabled() and (moments.has(id) or tracks.has(id)):
		return true
	var s := _save()
	return s != null and s.data["unlocked"].has(id)


## Forgets every unlock.
func lock_all() -> void:
	var s := _save()
	if s != null:
		s.data["unlocked"].clear()


## Unlocks every moment and every track.
func unlock_everything() -> void:
	for id in moments:
		unlock(id)
	for id in tracks:
		unlock_track(id)


## Unlocks a music track and emits [signal track_unlocked] the first time.
func unlock_track(id: String) -> void:
	if not tracks.has(id):
		push_warning("KilnHub: unknown track '%s'" % id)
		return
	var s := _save()
	if s == null or s.data["unlocked"].has("track:" + id):
		return
	s.data["unlocked"]["track:" + id] = Time.get_unix_time_from_system()
	track_unlocked.emit(id)


## True when a track is unlocked: its rule is "always", the moment it names is unlocked, or it was unlocked directly.
func is_track_unlocked(id: String) -> bool:
	if unlock_all_enabled():
		return tracks.has(id)
	var track: Dictionary = tracks.get(id, {})
	if track.is_empty():
		return false
	var rule := str(track.get("unlock", ""))
	if rule == "always":
		return true
	if rule != "" and moments.has(rule):
		return is_unlocked(rule)
	var s := _save()
	return s != null and s.data["unlocked"].has("track:" + id)


## Ids of every music track in the order of music.json.
func track_ids() -> Array:
	var ids: Array = tracks.keys()
	ids.sort_custom(func(a: String, b: String) -> bool: return tracks[a]["order"] < tracks[b]["order"])
	return ids


## Ids of the visible moments that are unlocked.
func unlocked_ids() -> Array:
	var out := []
	for id in visible_ids():
		if is_unlocked(id):
			out.append(id)
	return out


## Share of visible moments that are unlocked, from 0.0 to 1.0.
func completion() -> float:
	var total := visible_ids().size()
	return float(unlocked_ids().size()) / float(total) if total > 0 else 0.0


# ---- moments -----------------------------------------------------------------
## The file a moment plays: the censored variant when the build's censor mode has one, otherwise its normal path.
func variant_path(id: String) -> String:
	var m: Dictionary = moments.get(id, {})
	var censor := str(build.get("censor", "none"))
	var v: Dictionary = m.get("variants", {})
	if censor != "none" and v.has(censor):
		return str(v[censor])
	return str(m.get("path", ""))


## Applies the variables and switches of one of a moment's replay options to the save.
func apply_option(id: String, option: int) -> void:
	var options: Array = moments.get(id, {}).get("options", [])
	var s := _save()
	if s == null or option < 0 or option >= options.size():
		return
	var chosen: Dictionary = options[option]
	for key in chosen.get("vars", {}):
		s.set_var(str(key), chosen["vars"][key])
	for key in chosen.get("switches", {}):
		s.set_switch(str(key), bool(chosen["switches"][key]))


## Plays a moment (scene, event file or dialogue) if it is visible, after applying the chosen replay option.
func play_moment(id: String, option: int = -1) -> void:
	var m: Dictionary = moments.get(id, {})
	if m.is_empty() or not is_visible(id):
		return
	apply_option(id, option)
	var path := variant_path(id)
	match str(m.get("kind", "scene")):
		"scene":
			get_tree().change_scene_to_file(path)
			if bool(m.get("free_look", false)):
				await get_tree().process_frame
				await get_tree().process_frame
				add_free_look(get_tree().current_scene)
		"events":
			var ev := get_node_or_null("/root/KilnEvents")
			if ev != null:
				await ev.run_file(path)
		"dialogue":
			var ev2 := get_node_or_null("/root/KilnEvents")
			if ev2 != null:
				await ev2._dialogue({"file": path, "graph": str(m.get("graph", ""))})


## Adds a free camera to a replayed scene: drag or arrow keys to look around, wheel or +/- to zoom (2D and 3D).
func add_free_look(scene: Node) -> Node:
	if scene == null:
		return null
	var look := KilnFreeLook.new()
	look.name = "KilnFreeLook"
	scene.add_child(look)
	return look


class KilnFreeLook extends Node:
	var cam2d: Camera2D = null
	var cam3d: Camera3D = null
	var yaw := 0.0
	var pitch := 0.0

	func _ready() -> void:
		var scene := get_parent()
		if scene is Node3D:
			cam3d = Camera3D.new()
			scene.add_child.call_deferred(cam3d)
			var old := get_viewport().get_camera_3d()
			if old != null:
				cam3d.global_transform = old.global_transform
			cam3d.make_current.call_deferred()
		else:
			cam2d = Camera2D.new()
			var old2 := get_viewport().get_camera_2d()
			cam2d.position = old2.global_position if old2 != null else get_viewport().get_visible_rect().size / 2.0
			scene.add_child.call_deferred(cam2d)
			cam2d.make_current.call_deferred()

	func _process(delta: float) -> void:
		var move := Input.get_vector("ui_left", "ui_right", "ui_up", "ui_down")
		if cam2d != null:
			cam2d.position += move * 400.0 * delta / cam2d.zoom.x
		elif cam3d != null:
			cam3d.translate(Vector3(move.x, 0, move.y) * 4.0 * delta)

	func _unhandled_input(event: InputEvent) -> void:
		if event is InputEventMouseMotion and event.button_mask & MOUSE_BUTTON_MASK_LEFT:
			if cam2d != null:
				cam2d.position -= event.relative / cam2d.zoom.x
			elif cam3d != null:
				yaw -= event.relative.x * 0.005
				pitch = clampf(pitch - event.relative.y * 0.005, -1.4, 1.4)
				cam3d.rotation = Vector3(pitch, yaw, 0)
		elif event is InputEventMouseButton and event.pressed:
			if event.button_index == MOUSE_BUTTON_WHEEL_UP:
				_zoom(1.1)
			elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
				_zoom(1.0 / 1.1)
		elif event is InputEventKey and event.pressed:
			if event.keycode == KEY_EQUAL or event.keycode == KEY_KP_ADD:
				_zoom(1.1)
			elif event.keycode == KEY_MINUS or event.keycode == KEY_KP_SUBTRACT:
				_zoom(1.0 / 1.1)

	func _zoom(factor: float) -> void:
		if cam2d != null:
			cam2d.zoom = (cam2d.zoom * factor).clamp(Vector2(0.2, 0.2), Vector2(8, 8))
		elif cam3d != null:
			cam3d.fov = clampf(cam3d.fov / factor, 10.0, 120.0)
