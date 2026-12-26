extends Node
## Kiln Kit: saves, settings and the game's shared state (switches, variables, flags). Packages save their own state through [method register].
## Autoload name: KilnSave

## Emitted after a slot was written. [param slot] is the slot number.
signal saved(slot: int)
## Emitted when a slot is about to replace the game state: what still runs (an event, a line, a cutscene) belongs to the old game and stops.
signal loading(slot: int)
## Emitted after a slot was loaded into the game state.
signal loaded(slot: int)
## Emitted when a setting changes. [param key] is the setting's name.
signal settings_changed(key: String)
## Emitted when a slot could not be read (damaged or wrong key).
signal corrupt(slot: int)
## Emitted by [method reset_data]: a new game starts, every registered package was emptied.
signal new_game

const FORMAT := 1
const HEADER := "KSAVE2 "
const AUTOSAVE_SLOT := 0
const SETTINGS_FILE := "user://kiln_settings.json"
# What a save is searched for before it is read: texts (skipped), notes, objects with their class, and files that are not
# plainly the game's own ("uid://...", "res://..." or both).
const SAVE_PARTS := r'(?s)"[^"\\]*(?:\\.[^"\\]*)*+"|;|Object[\x00-\x20]*+\([\x00-\x20]*+(\w*)|Resource[\x00-\x20]*+\((?!(?:"uid://[^"\\]*")?(?:,? ?"res://(?!(?:[^"]*/)?\.\.)[^"\\]*")?\))'

var dir := "user://kiln_saves"
## Set to turn on encrypted save files (leave empty for readable text).
var encrypt_key := ""
## Profiles keep separate save folders (player 1, player 2...). "" is the default profile.
var profile := ""
## Bump this when your saved data changes, and register a migration for the old number.
var game_version := 1
var play_time := 0.0
var data := {}
var settings := {}

## Saves to the autosave slot every so many minutes of play. 0 is off. Also read from res://kiln/save.json.
var autosave_every_minutes := 0.0
## Saves to the autosave slot after the running scene changes.
var autosave_on_scene_change := false
## Saves to the autosave slot when the player closes the game window.
var autosave_on_quit := false
## Keeps a small picture with each slot (a grab of the screen, or the one given). Also read from res://kiln/save.json.
var thumbnails := true
## What every save is marked with, also those the player makes on the save screen. A new game empties it, a loaded save
## brings its own back. "chapter" is shown in the slot list:
## [code]KilnSave.about = {"chapter": "Night 2"}[/code].
var about := {}
## Opens the scene of a loaded slot anew when it is the one that runs already, so what is in it starts from the save.
## Off by default: the scene hears [signal loaded] and puts itself right.
var reopen_scene := false
var _since_autosave := 0.0
var _last_scene := ""
var _next_picture: Image = null
# The game as it was when it was paused: what the pause menu covers.
var _paused_picture: Image = null

# Packages that keep their own state: key -> [get_state, set_state] (see [method register]).
var _parts := {}
var _collectors: Array[Callable] = []
var _restorers: Array[Callable] = []
var _migrations := {}
# Godot's own choice of language, kept while the player's is in force.
var _own_locale := ""
# {slot: what asked last} for the saves whose picture is still to be taken.
var _late_pictures := {}


func _init() -> void:
	reset_data()
	settings = _default_settings()


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	DirAccess.make_dir_recursive_absolute(dir)
	load_settings()
	load_autosave_rules()
	var watch := PauseWatch.new()
	watch.process_mode = Node.PROCESS_MODE_PAUSABLE
	watch.paused.connect(func() -> void: _paused_picture = _grab_thumbnail() if thumbnails else null)
	watch.unpaused.connect(func() -> void: _paused_picture = null)
	add_child(watch)


# Only a node that stops with the game is told of a pause, and at once: the screen still shows the frame before it, without
# the pause menu.
class PauseWatch extends Node:
	signal paused
	signal unpaused

	func _notification(what: int) -> void:
		if what == NOTIFICATION_PAUSED:
			paused.emit()
		elif what == NOTIFICATION_UNPAUSED:
			unpaused.emit()


## Reads {"thumbnails": true, "reopen_scene": false, "autosave": {"every_minutes": 5, "on_scene_change": true, "on_quit": true}} from res://kiln/save.json.
func load_autosave_rules(path: String = "res://kiln/save.json") -> void:
	if not FileAccess.file_exists(path):
		return
	var parsed = JSON.parse_string(FileAccess.get_file_as_string(path))
	if not (parsed is Dictionary):
		return
	thumbnails = bool(parsed.get("thumbnails", thumbnails))
	reopen_scene = bool(parsed.get("reopen_scene", reopen_scene))
	if not (parsed.get("autosave") is Dictionary):
		return
	var rules: Dictionary = parsed["autosave"]
	autosave_every_minutes = maxf(0.0, float(rules.get("every_minutes", 0)))
	autosave_on_scene_change = bool(rules.get("on_scene_change", false))
	autosave_on_quit = bool(rules.get("on_quit", false))


## The picture the next save keeps for its slot, instead of a grab of the screen. Takes an Image or a picture's path.
func set_next_picture(picture: Variant) -> bool:
	if picture is Image:
		_next_picture = picture
	elif picture is String and ResourceLoader.exists(picture):
		var loaded_picture = load(picture)
		_next_picture = loaded_picture.get_image() if loaded_picture is Texture2D else null
	else:
		_next_picture = null
	return _next_picture != null


## The picture a save made now would get: the one given with [method set_next_picture], else the game as it was before it
## was paused, else the screen. For a save screen that is about to cover the game; hand it to [method save_game].
func take_picture() -> Image:
	if _next_picture != null:
		return _next_picture
	return _paused_picture if _paused_picture != null else _grab_thumbnail()


func _notification(what: int) -> void:
	if what == NOTIFICATION_WM_CLOSE_REQUEST and autosave_on_quit:
		autosave({"why": "quit"})


func _autosave_rules(delta: float) -> void:
	if autosave_every_minutes > 0.0 and not get_tree().paused:
		_since_autosave += delta
		if _since_autosave >= autosave_every_minutes * 60.0:
			_since_autosave = 0.0
			autosave({"why": "timer"})
	var current := get_tree().current_scene
	var path := current.scene_file_path if current != null else ""
	if path != "" and path != _last_scene:
		if _last_scene != "" and autosave_on_scene_change:
			autosave({"why": "scene"})
		_last_scene = path


func _process(delta: float) -> void:
	play_time += delta
	_autosave_rules(delta)


func _default_settings() -> Dictionary:
	return {"text_speed": 40.0, "auto_delay": 1.5, "master": 1.0, "music": 1.0, "sfx": 1.0, "voice": 1.0, "fullscreen": false, "language": "", "skip_unseen": false, "autosave": true}


## Clears every switch, variable, flag and unlock, and empties every registered package: a new game.
func reset_data() -> void:
	data = {"switches": {}, "vars": {}, "unlocked": {}, "flags": {}}
	about = {}
	_late_pictures.clear()
	play_time = 0.0
	for key in _parts:
		_parts[key][1].call({})
	new_game.emit()


## Saves a package's own state with every slot. Packages keep their state themselves and call this when KilnSave is in
## the game; a game with its own save system calls their get_state() / set_state() instead. [param set_state] gets {}
## on a new game.
func register(key: String, get_state: Callable, set_state: Callable) -> void:
	_parts[key] = [get_state, set_state]


# ---- shared state ----------------------------------------------------------
## Returns true when the switch [param name] is on. Unknown switches are off.
func get_switch(key: String) -> bool:
	return bool(data["switches"].get(key, false))


## Turns the switch [param key] on or off (on by default).
func set_switch(key: String, value: bool = true) -> void:
	data["switches"][key] = value


## Returns the variable [param key], or [param default_value] when it was never set.
func get_var(key: String, default_value: Variant = 0) -> Variant:
	return data["vars"].get(key, default_value)


## Sets the variable [param key] to any value. Variables are saved with the game.
func set_var(key: String, value: Variant) -> void:
	data["vars"][key] = value


## Stores any value under [param name] that is saved with the game. For the game's own state; packages use [method register].
func set_flag(key: String, value: Variant = true) -> void:
	data["flags"][key] = value


## Reads a flag stored with [method set_flag], or [param default_value].
func get_flag(key: String, default_value: Variant = false) -> Variant:
	return data["flags"].get(key, default_value)


# ---- slots -------------------------------------------------------------------
func _root() -> String:
	return dir if profile == "" else "%s/profile_%s" % [dir, profile]


## The file path of save slot [param slot].
func slot_file(slot: int) -> String:
	return "%s/slot_%d.sav" % [_root(), slot]


## The file path of the thumbnail picture of slot [param slot].
func thumb_file(slot: int) -> String:
	return "%s/slot_%d.png" % [_root(), slot]


## Switches to another player profile; each profile has its own slots.
func set_profile(key: String) -> void:
	profile = key.validate_filename()
	DirAccess.make_dir_recursive_absolute(_root())


## The names of the profiles that have saves.
func list_profiles() -> Array:
	var out := [""]
	var d := DirAccess.open(dir)
	if d != null:
		for sub in d.get_directories():
			if sub.begins_with("profile_"):
				out.append(sub.trim_prefix("profile_"))
	return out


## Anything that must be saved besides `data`: return a Dictionary, it is stored and handed to restorers.
func add_collector(collector: Callable) -> void:
	_collectors.append(collector)


## Called after a load with the "extra" dictionary the collectors made.
func add_restorer(restorer: Callable) -> void:
	_restorers.append(restorer)


## `migrate` receives the old payload (Dictionary) and returns the upgraded one.
func register_migration(from_version: int, migrate: Callable) -> void:
	_migrations[from_version] = migrate


## True when slot [param slot] holds a save.
func has_slot(slot: int) -> bool:
	return FileAccess.file_exists(slot_file(slot))


## Deletes slot [param slot] and its thumbnail.
func delete_slot(slot: int) -> void:
	for p in [slot_file(slot), thumb_file(slot)]:
		if FileAccess.file_exists(p):
			DirAccess.remove_absolute(p)


## Writes the game state to [param slot]. [param meta] is kept with it, on top of [member about]. Returns false on failure.
func save_game(slot: int, meta: Dictionary = {}, thumbnail: Image = null) -> bool:
	var parts := {}
	for key in _parts:
		parts[key] = _parts[key][0].call()
	var extra := {}
	for c in _collectors:
		var part = c.call()
		if part is Dictionary:
			extra.merge(part, true)
	var scene_path := ""
	if get_tree() != null and get_tree().current_scene != null:
		scene_path = get_tree().current_scene.scene_file_path
	# Into plain dictionaries: a game may give typed ones, which refuse other values.
	var payload := {"format": FORMAT, "game_version": game_version, "time": Time.get_unix_time_from_system(), "play_time": play_time, "scene": scene_path, "data": data.duplicate(true), "parts": parts, "extra": extra, "about": about.duplicate(true), "meta": {}.merged(about).merged(meta, true)}
	DirAccess.make_dir_recursive_absolute(_root())
	var body := var_to_str(payload)
	# Written next to the slot, then renamed over it, so a crash mid-write leaves the old save whole.
	var tmp := slot_file(slot) + ".tmp"
	var f: FileAccess
	if encrypt_key != "":
		f = FileAccess.open_encrypted_with_pass(tmp, FileAccess.WRITE, encrypt_key)
	else:
		f = FileAccess.open(tmp, FileAccess.WRITE)
	if f == null:
		return false
	f.store_string("%s%s\n%s" % [HEADER, body.sha256_text(), body])
	var failed := f.get_error() != OK
	f.close()
	if failed or DirAccess.rename_absolute(tmp, slot_file(slot)) != OK:
		DirAccess.remove_absolute(tmp)
		return false
	_late_pictures.erase(slot)
	if not thumbnails:
		_keep_picture(slot, null)
	elif thumbnail != null:
		_keep_picture(slot, thumbnail)
	elif _next_picture == null and _paused_picture == null and _is_screen_covered():
		_keep_picture(slot, null)
		_picture_after_fade(slot)
	else:
		_keep_picture(slot, take_picture())
	_next_picture = null
	saved.emit(slot)
	return true


func _keep_picture(slot: int, img: Image) -> void:
	if img == null:
		if FileAccess.file_exists(thumb_file(slot)):
			DirAccess.remove_absolute(thumb_file(slot))
	elif img.save_png(thumb_file(slot) + ".tmp") == OK:
		DirAccess.rename_absolute(thumb_file(slot) + ".tmp", thumb_file(slot))


func _is_screen_covered() -> bool:
	var narration := get_node_or_null("/root/KilnNarration") if is_inside_tree() else null
	return narration != null and narration.has_method("is_faded") and narration.is_faded()


# A game often saves at the start of a scene, while the screen is still black: the picture waits until it can be seen.
func _picture_after_fade(slot: int) -> void:
	var turn := RefCounted.new()
	_late_pictures[slot] = turn
	while _is_screen_covered():
		await get_tree().process_frame
	await RenderingServer.frame_post_draw
	if _late_pictures.get(slot) == turn and has_slot(slot):
		_late_pictures.erase(slot)
		_keep_picture(slot, take_picture())


## Saves to the autosave slot (slot 0). Returns false on failure, or when the player turned the [code]autosave[/code] setting off.
func autosave(meta: Dictionary = {}) -> bool:
	if not bool(settings.get("autosave", true)):
		return false
	return save_game(AUTOSAVE_SLOT, {"auto": true}.merged(meta))


func _grab_thumbnail() -> Image:
	var vp := get_viewport()
	if vp == null or DisplayServer.get_name() == "headless":
		return null
	var tex := vp.get_texture()
	if tex == null:
		return null
	var img := tex.get_image()
	if img == null or img.is_empty():
		return null
	const LONGEST := 320.0
	var scale := LONGEST / maxf(img.get_width(), img.get_height())
	img.resize(maxi(1, roundi(img.get_width() * scale)), maxi(1, roundi(img.get_height() * scale)), Image.INTERPOLATE_BILINEAR)
	return img


## Reads and upgrades a slot without applying it. Returns {} when missing or broken.
func read_slot(slot: int) -> Dictionary:
	if not has_slot(slot):
		return {}
	var text := ""
	var head := FileAccess.open(slot_file(slot), FileAccess.READ)
	var encrypted := false
	if head != null:
		encrypted = head.get_buffer(4).get_string_from_ascii() == "GDEC"
		head.close()
	if encrypted:
		if encrypt_key == "":
			return {}
		var ef := FileAccess.open_encrypted_with_pass(slot_file(slot), FileAccess.READ, encrypt_key)
		if ef == null:
			corrupt.emit(slot)
			return {}
		text = ef.get_as_text()
		ef.close()
	else:
		text = FileAccess.get_file_as_string(slot_file(slot))
	if text.begins_with(HEADER):
		var nl := text.find("\n")
		var sum := text.substr(HEADER.length(), nl - HEADER.length())
		text = text.substr(nl + 1)
		if text.sha256_text() != sum:
			corrupt.emit(slot)
			return {}
	if not _is_only_data(text):
		corrupt.emit(slot)
		return {}
	var payload = str_to_var(text)
	if not (payload is Dictionary) or not payload.has("data"):
		return {}
	var guard := 0
	while int(payload.get("game_version", 1)) < game_version and guard < 100:
		var from := int(payload.get("game_version", 1))
		if not _migrations.has(from):
			break
		payload = _migrations[from].call(payload)
		payload["game_version"] = from + 1
		guard += 1
	return payload


## Players share save files, and Godot's reader makes any object a text asks for, a script with its own code included.
## Objects and files of the game itself are fine; code written in the save, and files outside the game, are not.
func _is_only_data(text: String) -> bool:
	var parts := RegEx.create_from_string(SAVE_PARTS)
	for found in parts.search_all(text):
		var part := found.get_string()
		if part.begins_with("\""):
			continue
		# A note hides text from this check; saves never have one.
		if part == ";" or part.begins_with("Resource"):
			return false
		if ClassDB.is_parent_class(found.get_string(1), "Script"):
			return false
	return true


## Loads slot [param slot] into the game state: emits [signal loading] first and [signal loaded] when it is done. Returns false if it is missing or damaged.
func load_game(slot: int) -> bool:
	var payload := read_slot(slot)
	if payload.is_empty():
		return false
	loading.emit(slot)
	data = payload["data"]
	for k in ["switches", "vars", "unlocked", "flags"]:
		if not data.has(k):
			data[k] = {}
	# A save from before there was an "about" says nothing about it.
	about = payload.get("about", about)
	_late_pictures.clear()
	play_time = float(payload.get("play_time", 0.0))
	var parts: Dictionary = payload.get("parts", {})
	for key in _parts:
		_parts[key][1].call(parts.get(key, {}))
	call_deferred("_finish_load", payload, slot)
	return true


func _finish_load(payload: Dictionary, slot: int) -> void:
	var scene_path: String = payload.get("scene", "")
	var tree := get_tree()
	if scene_path != "" and (reopen_scene or tree.current_scene == null or tree.current_scene.scene_file_path != scene_path):
		tree.change_scene_to_file(scene_path)
		# The pause belonged to the scene before, whose pause menu is gone.
		tree.paused = false
		await tree.process_frame
		await tree.process_frame
	for r in _restorers:
		r.call(payload.get("extra", {}))
	loaded.emit(slot)


## Lists the filled slots as Dictionaries with [code]slot[/code], [code]meta[/code], [code]time[/code] and the thumbnail path.
func list_slots(max_slots: int = 30) -> Array:
	var out := []
	for i in range(max_slots):
		if not has_slot(i):
			continue
		var p := read_slot(i)
		if p.is_empty():
			continue
		var thumb: Texture2D = null
		if FileAccess.file_exists(thumb_file(i)):
			var img := Image.load_from_file(thumb_file(i))
			if img != null:
				thumb = ImageTexture.create_from_image(img)
		out.append({"slot": i, "time": p.get("time", 0), "play_time": p.get("play_time", 0.0), "meta": p.get("meta", {}), "scene": p.get("scene", ""), "thumb": thumb})
	return out


# ---- settings ----------------------------------------------------------------
## Reads a player setting such as [code]text_speed[/code] or [code]language[/code].
func get_setting(key: String, default_value: Variant = null) -> Variant:
	return settings.get(key, default_value)


## Changes a setting and, by default, stores it on disk.
func set_setting(key: String, value: Variant, store: bool = true) -> void:
	settings[key] = value
	apply_settings()
	if store:
		save_settings()
	settings_changed.emit(key)


## Reads the settings file.
func load_settings() -> void:
	settings = _default_settings()
	if FileAccess.file_exists(SETTINGS_FILE):
		var parsed = JSON.parse_string(FileAccess.get_file_as_string(SETTINGS_FILE))
		if parsed is Dictionary:
			settings.merge(parsed, true)
	apply_settings()


## Writes the settings file.
func save_settings() -> void:
	var f := FileAccess.open(SETTINGS_FILE, FileAccess.WRITE)
	if f != null:
		f.store_string(JSON.stringify(settings, "\t"))
		f.close()


## Applies volume, fullscreen, language and other settings to the running game.
func apply_settings() -> void:
	# The player's language goes to Godot's translations; "" is Godot's own choice (the system language).
	var lang := str(settings.get("language", ""))
	if lang != "":
		if _own_locale == "":
			_own_locale = TranslationServer.get_locale()
		if TranslationServer.get_locale() != lang:
			TranslationServer.set_locale(lang)
	elif _own_locale != "":
		TranslationServer.set_locale(_own_locale)
		_own_locale = ""
	for pair in [["Master", "master"], ["Music", "music"], ["SFX", "sfx"], ["Voice", "voice"]]:
		var idx := AudioServer.get_bus_index(pair[0])
		if idx >= 0:
			AudioServer.set_bus_volume_db(idx, linear_to_db(maxf(0.0001, float(settings.get(pair[1], 1.0)))))
	if DisplayServer.get_name() != "headless" and DisplayServer.get_name() != "kiln":
		# Only when it changes: setting the mode again would make a maximised window small.
		var full := bool(settings.get("fullscreen", false))
		if full != (DisplayServer.window_get_mode() in [DisplayServer.WINDOW_MODE_FULLSCREEN, DisplayServer.WINDOW_MODE_EXCLUSIVE_FULLSCREEN]):
			DisplayServer.window_set_mode(DisplayServer.WINDOW_MODE_FULLSCREEN if full else DisplayServer.WINDOW_MODE_WINDOWED)
