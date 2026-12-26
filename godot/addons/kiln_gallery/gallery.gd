extends Node
## Kiln Kit: the gallery's book. Autoload name: KilnGallery. Moments (CGs, scenes, picture pages) are listed in
## res://kiln/moments.json, music tracks in res://kiln/music.json; Kiln's Forge edits both (Hub > Moments, Data > Music).
## The game unlocks them with unlock(id) and unlock_track(id); a KilnGalleryView and a KilnMusicRoom show them.
## Where unlocks are kept is set by Project Settings > kiln/gallery/scope: "player" (default) keeps them for the
## player in user://gallery.json, whatever save slot is played, like most galleries; "save" keeps them in each save
## slot through the Save package (without it they last until the game closes).

signal unlocked(id: String)
signal track_unlocked(id: String)
## Sent just before a moment replays with the option the player picked (its Dictionary from moments.json, {} for none),
## so the game can set its own state for that version of the scene.
signal replay_starting(id: String, option: Dictionary)

const DIR := "res://kiln"
## Above the game, its menus and its dialogue.
const PICTURE_LAYER := 90

var moments := {}
var tracks := {}
## The build's censor mode (mosaic, bar, blur or none), from res://kiln/build.json, written by Forge's Build profiles.
var censor := "none"
## Unlock times, as {moment id or "track:<id>": unix time}.
var ledger := {}
## The player's "unlock everything" switch.
var unlock_all := false
var _kept := KilnKept.new(self, "gallery")


func _ready() -> void:
	add_to_group("kiln_mod_readers")
	load_all()
	_kept.start()


func _read(path: String) -> Variant:
	if not FileAccess.file_exists(path):
		return null
	return JSON.parse_string(FileAccess.get_file_as_string(path))


## Reads moments.json, music.json and build.json again (mods merged in). Called on start; call it after changing them.
func load_all() -> void:
	moments = {}
	tracks = {}
	var mods := get_node_or_null("/root/KilnMods")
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
		censor = str(b.get("censor", "none"))


# ---- state -------------------------------------------------------------------
func get_state() -> Dictionary:
	return {"ledger": ledger.duplicate(), "unlock_all": unlock_all}


func set_state(state: Dictionary) -> void:
	ledger = state.get("ledger", {}).duplicate()
	unlock_all = bool(state.get("unlock_all", false))


# ---- ledger ------------------------------------------------------------------
## Marks a moment as unlocked (with the time) and emits [signal unlocked] the first time.
func unlock(id: String) -> void:
	if not moments.has(id):
		push_warning("KilnGallery: unknown moment '%s'" % id)
		return
	if ledger.has(id):
		return
	ledger[id] = Time.get_unix_time_from_system()
	unlocked.emit(id)
	_kept.write()


## True when the player switched on "unlock everything".
func unlock_all_enabled() -> bool:
	return unlock_all


## Turns the player's "unlock everything" switch on or off.
func set_unlock_all(on: bool) -> void:
	unlock_all = on
	_kept.write()


## True when a moment or track is unlocked, or when "unlock everything" is on.
func is_unlocked(id: String) -> bool:
	if unlock_all and (moments.has(id) or tracks.has(id)):
		return true
	return ledger.has(id)


## True when [param rule] is empty, "always", or names something unlocked (used for outfits and voice clips too).
func is_open(rule: String) -> bool:
	return rule == "" or rule == "always" or unlock_all or ledger.has(rule)


## Forgets every unlock.
func lock_all() -> void:
	ledger.clear()
	_kept.write()


## Unlocks every moment and every track.
func unlock_everything() -> void:
	var now := Time.get_unix_time_from_system()
	for id in moments:
		if not ledger.has(id):
			ledger[id] = now
			unlocked.emit(id)
	for id in tracks:
		if not ledger.has("track:" + id):
			ledger["track:" + id] = now
			track_unlocked.emit(id)
	# One write for the whole batch, not one per moment.
	_kept.write()


## Unlocks a music track and emits [signal track_unlocked] the first time.
func unlock_track(id: String) -> void:
	if not tracks.has(id):
		push_warning("KilnGallery: unknown track '%s'" % id)
		return
	if ledger.has("track:" + id):
		return
	ledger["track:" + id] = Time.get_unix_time_from_system()
	track_unlocked.emit(id)
	_kept.write()


## True when a track is unlocked: its rule is "always", the moment it names is unlocked, or it was unlocked directly.
func is_track_unlocked(id: String) -> bool:
	if not tracks.has(id):
		return false
	if unlock_all:
		return true
	var rule := str(tracks[id].get("unlock", ""))
	if rule == "always":
		return true
	if rule != "" and moments.has(rule):
		return is_unlocked(rule)
	return ledger.has("track:" + id)


## Ids of every music track in the order of music.json.
func track_ids() -> Array:
	var ids: Array = tracks.keys()
	ids.sort_custom(func(a: String, b: String) -> bool: return tracks[a]["order"] < tracks[b]["order"])
	return ids


## Ids of every moment, in the order of moments.json.
func moment_ids() -> Array:
	var ids: Array = moments.keys()
	ids.sort_custom(func(a, b) -> bool: return moments[a]["order"] < moments[b]["order"])
	return ids


## Ids of the moments that are unlocked.
func unlocked_ids() -> Array:
	return moment_ids().filter(func(id: String) -> bool: return is_unlocked(id))


## Share of moments that are unlocked, from 0.0 to 1.0.
func completion() -> float:
	var total := moments.size()
	return float(unlocked_ids().size()) / float(total) if total > 0 else 0.0


# ---- replays -----------------------------------------------------------------
## The censor mode in use: the player's own choice (KilnSave setting "censor") wins over the build's.
func censor_mode() -> String:
	var save := get_node_or_null("/root/KilnSave")
	if save != null and str(save.get_setting("censor", "")) != "":
		return str(save.get_setting("censor", ""))
	return censor


## The file a moment plays: the censored variant when the censor mode has one, otherwise its normal path.
func variant_path(id: String) -> String:
	var m: Dictionary = moments.get(id, {})
	var mode := censor_mode()
	var v: Dictionary = m.get("variants", {})
	if mode != "none" and v.has(mode):
		return str(v[mode])
	return str(m.get("path", ""))


## The pictures of an image moment, in order. A censor mode with its own picture shows only that one.
func pictures_of(id: String) -> Array:
	var m: Dictionary = moments.get(id, {})
	var normal := str(m.get("path", ""))
	var path := variant_path(id)
	var pages: Array = m.get("pages", [])
	if path == normal and not pages.is_empty():
		return pages.duplicate()
	return [path] if path != "" else []


## Plays a moment: a scene (kind "scene"), events (kind "events", a file run by KilnEvents), a dialogue (kind
## "dialogue", a .inkjson played by KilnDialogueBox) or pictures (kind "image", shown over the whole screen).
## [param option] is the index of the replay option picked, -1 for none; [signal replay_starting] carries it.
func play_moment(id: String, option: int = -1) -> void:
	var m: Dictionary = moments.get(id, {})
	if m.is_empty():
		return
	var options: Array = m.get("options", [])
	replay_starting.emit(id, options[option] if option >= 0 and option < options.size() else {})
	var path := variant_path(id)
	match str(m.get("kind", "scene")):
		"scene":
			get_tree().change_scene_to_file(path)
			if bool(m.get("free_look", false)):
				await get_tree().process_frame
				await get_tree().process_frame
				add_free_look(get_tree().current_scene)
		"events":
			var events := get_node_or_null("/root/KilnEvents")
			if events == null:
				push_warning("KilnGallery: events replays need the Events package")
				return
			await events.run_file(path)
		"image":
			var layer := CanvasLayer.new()
			layer.layer = PICTURE_LAYER
			add_child(layer)
			await KilnPictureViewer.open(layer, pictures_of(id))
			layer.queue_free()
		"dialogue":
			var script_path := "res://addons/kiln_dialogue/kiln_dialogue_box.gd"
			if not ResourceLoader.exists(script_path):
				push_warning("KilnGallery: dialogue replays need the Dialogue package")
				return
			var box: Node = load(script_path).new()
			box.autostart = false
			add_child(box)
			box.play(path, str(m.get("graph", "")))
			if box.is_running:
				# A Dialogue package from before `stopped` has only `finished`.
				await (box.stopped if box.has_signal("stopped") else box.finished)
			box.queue_free()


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
				# From how the scene's own camera stood, also when that looks further up or down than a drag can.
				var turn := cam3d.rotation
				var pitch := clampf(turn.x - event.relative.y * 0.005, minf(turn.x, -1.4), maxf(turn.x, 1.4))
				cam3d.rotation = Vector3(pitch, turn.y - event.relative.x * 0.005, turn.z)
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


## Called by KilnMods after it loads mods: reads the data again with theirs merged in.
func mods_changed() -> void:
	load_all()
