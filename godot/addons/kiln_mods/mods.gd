extends CanvasLayer

# Mods: packs a player drops into a folder add items, quests, characters, text, events and scripts to the game.
# A mod is a .zip (or a .pck with a same-named .json manifest beside it) in `mods/` next to the game or in the user folder
# (user://mods). Inside, everything lives under
#   res://kiln_mods/<id>/mod.json      {"id": "winter", "name": "Winter pack", "version": "1.0", "author": "...",
#                                       "requires": ["base"], "order": 10, "script": "res://kiln_mods/winter/mod.gd"}
#   res://kiln_mods/<id>/items.json, battle.json, quests.json, relations.json, music.json, moments.json, cast.json
#   res://kiln_mods/<id>/i18n/<lang>.json  {"original line": "translated line"}, added to Godot's translations
# Data from a mod is merged on top of the game's own (same id replaces). Files in the pack that use the game's own paths
# (res://events/..., res://scenes/...) replace those files. An optional script is instanced and gets `mod_ready(mods)`.
# New mods start enabled; the ones a player switches off are kept in the KilnSave setting mods_disabled.
# Mods can run code: only install packs from people you trust.
# Signing: a zip may carry kiln_mods/<id>/mod.sig, an RSA-SHA256 signature (base64) of every other file in the pack
#   (sorted by name, name + bytes). With res://kiln/mods_key.pub in the game, `signed` is checked; `require_signed`
#   refuses unsigned or tampered packs. Kiln signs packs in Build > Mods.
# Script check: with `check_scripts` on, a mod script that touches files, the network, the OS, threads or loads other
#   code is refused. GDScript has no real sandbox; this is a source check that stops the obvious cases.
# Hot enabling: set_enabled(id, on, true) applies at once; packs that replace game files need a restart to turn off.

## Emitted after mods were loaded, with the ids that are active.
signal loaded(ids: Array)

const FOLDERS := ["user://mods"]

var found := {}
var active: Array = []
var errors: Array = []
var window_open := false
var _root: Control = null
var _list: VBoxContainer = null
var _mounted := {}
var _extra := {}
var require_signed := false
var check_scripts := true
var needs_restart := false
const KEY_PATH := "res://kiln/mods_key.pub"
const BANNED := ["OS.", "FileAccess", "DirAccess", "HTTPRequest", "HTTPClient", "StreamPeer", "PacketPeer", "TCPServer",
	"UDPServer", "WebSocket", "ENet", "ProjectSettings", "ClassDB", "Engine.get_singleton", "Expression", "JavaScriptBridge",
	"ResourceLoader", "set_script", "Thread", "Mutex", "Semaphore", "GDExtension", "load(\"user://", "Crypto", "quit("]


func _ready() -> void:
	layer = 63
	process_mode = Node.PROCESS_MODE_ALWAYS
	load_all()


func _save() -> Node:
	return get_node_or_null("/root/KilnSave")


## The folders searched for mods.
func folders() -> Array:
	var out: Array = FOLDERS.duplicate()
	var beside := OS.get_executable_path().get_base_dir() + "/mods"
	if not OS.has_feature("editor") and not out.has(beside):
		out.append(beside)
	return out


## Finds the mods in those folders and reads their manifests.
func scan() -> Dictionary:
	found.clear()
	errors.clear()
	for folder in folders():
		var dir := DirAccess.open(folder)
		if dir == null:
			continue
		for file_name in dir.get_files():
			var ext := file_name.get_extension().to_lower()
			if ext != "pck" and ext != "zip":
				continue
			var path: String = folder.path_join(file_name)
			var info := _peek(path)
			if info.is_empty():
				errors.append("%s has no mod.json under kiln_mods" % file_name)
				continue
			info["path"] = path
			info["signed"] = verify(path, str(info["folder"])) if ext == "zip" else false
			if require_signed and not info["signed"]:
				errors.append("%s is not signed by this game's maker, so it was not loaded" % file_name)
				continue
			if found.has(info["id"]):
				errors.append("%s uses the id %s that %s already has" % [file_name, info["id"], found[info["id"]]["path"].get_file()])
				continue
			found[info["id"]] = info
	return found


func _peek(path: String) -> Dictionary:
	if path.get_extension().to_lower() == "zip":
		var zip := ZIPReader.new()
		if zip.open(path) != OK:
			return {}
		var replaces := Array(zip.get_files()).any(func(n: String) -> bool: return not n.begins_with("kiln_mods/"))
		for entry in zip.get_files():
			if entry.begins_with("kiln_mods/") and entry.ends_with("/mod.json"):
				var parsed: Variant = JSON.parse_string(zip.read_file(entry).get_string_from_utf8())
				zip.close()
				var info := _clean(parsed, entry.split("/")[1])
				if not info.is_empty():
					info["replaces_files"] = replaces
				return info
		zip.close()
		return {}
	var sidecar := path.get_basename() + ".json"
	if not FileAccess.file_exists(sidecar):
		return {}
	return _clean(JSON.parse_string(FileAccess.get_file_as_string(sidecar)), path.get_file().get_basename())


func _clean(parsed: Variant, folder: String) -> Dictionary:
	if not (parsed is Dictionary):
		return {}
	var info: Dictionary = parsed.duplicate()
	info["id"] = str(info.get("id", folder))
	info["folder"] = str(info.get("folder", folder))
	info["name"] = str(info.get("name", info["id"]))
	info["version"] = str(info.get("version", "1"))
	info["order"] = int(info.get("order", 100))
	info["requires"] = info.get("requires", [])
	return info


## Mods the player switched off.
func disabled_ids() -> Array:
	var s := _save()
	var stored: Variant = s.get_setting("mods_disabled", []) if s != null else []
	return stored if stored is Array else []


## True unless the player switched the mod off.
func is_enabled(id: String) -> bool:
	return not disabled_ids().has(id)


## Switches a mod on or off from the next start.
func set_enabled(id: String, on: bool, live: bool = false) -> void:
	var ids: Array = disabled_ids().duplicate()
	if on:
		ids.erase(id)
	elif not ids.has(id):
		ids.append(id)
	var s := _save()
	if s != null:
		s.set_setting("mods_disabled", ids)
	if live:
		apply_now()


## Enabled mods sorted by [code]order[/code] then id.
func load_order() -> Array:
	var ids: Array = []
	for id in found:
		if is_enabled(id):
			ids.append(id)
	ids.sort_custom(func(a: String, b: String) -> bool:
		if found[a]["order"] != found[b]["order"]:
			return found[a]["order"] < found[b]["order"]
		return a < b)
	return ids


## Mounts the enabled mods in order, checks [code]requires[/code], starts their scripts and reloads the plugins.
func load_all() -> void:
	scan()
	active.clear()
	_extra.clear()
	var wanted := load_order()
	var ready_ids: Array = []
	var progress := true
	while progress and not wanted.is_empty():
		progress = false
		for id in wanted.duplicate():
			var missing: Array = found[id]["requires"].filter(func(r: String) -> bool: return not ready_ids.has(r) and not found.has(r))
			var waiting: Array = found[id]["requires"].filter(func(r: String) -> bool: return found.has(r) and not ready_ids.has(r))
			if not missing.is_empty():
				errors.append("%s needs %s which is not installed" % [id, ", ".join(missing)])
				wanted.erase(id)
				progress = true
			elif waiting.is_empty():
				if _mount(id):
					ready_ids.append(id)
				wanted.erase(id)
				progress = true
	for id in wanted:
		errors.append("%s cannot load: its requirements depend on each other or on a mod that failed" % id)
	active = ready_ids
	reload_kits()
	for id in active:
		_start_script(id)
	loaded.emit(active)


func _mount(id: String) -> bool:
	var info: Dictionary = found[id]
	if not _mounted.has(info["path"]):
		if not ProjectSettings.load_resource_pack(info["path"], true):
			errors.append("%s could not be opened" % info["path"].get_file())
			return false
		_mounted[info["path"]] = true
	return true


## The banned names a script source uses (empty when it passes the check).
static func script_problems(source: String) -> Array:
	var out: Array = []
	for word in BANNED:
		if source.contains(word):
			out.append(word)
	return out


## The bytes a signature covers: every file but mod.sig, sorted, each as name then content.
static func signed_bytes(path: String, folder: String) -> PackedByteArray:
	var zip := ZIPReader.new()
	var out := PackedByteArray()
	if zip.open(path) != OK:
		return out
	var names: Array = Array(zip.get_files()).filter(func(n: String) -> bool: return n != "kiln_mods/%s/mod.sig" % folder and not n.ends_with("/"))
	names.sort()
	for n in names:
		out.append_array(n.to_utf8_buffer())
		out.append_array(zip.read_file(n))
	zip.close()
	return out


## True when the pack's mod.sig matches this game's public key.
func verify(path: String, folder: String) -> bool:
	if not FileAccess.file_exists(KEY_PATH):
		return false
	var zip := ZIPReader.new()
	if zip.open(path) != OK:
		return false
	var sig_name := "kiln_mods/%s/mod.sig" % folder
	if not zip.file_exists(sig_name):
		zip.close()
		return false
	var signature := Marshalls.base64_to_raw(zip.read_file(sig_name).get_string_from_utf8().strip_edges())
	zip.close()
	var key := CryptoKey.new()
	if key.load(KEY_PATH, true) != OK:
		return false
	var hashing := HashingContext.new()
	hashing.start(HashingContext.HASH_SHA256)
	hashing.update(signed_bytes(path, folder))
	return Crypto.new().verify(HashingContext.HASH_SHA256, hashing.finish(), signature, key)


## Applies the enabled/disabled list now: stops scripts of mods turned off and reloads every mod's data.
func apply_now() -> void:
	var before: Array = active.duplicate()
	for id in before:
		if not is_enabled(id):
			var node := get_node_or_null("Script_" + id)
			if node != null:
				node.queue_free()
			if bool(found.get(id, {}).get("replaces_files", false)):
				needs_restart = true
	load_all()


func _start_script(id: String) -> void:
	var path := str(found[id].get("script", ""))
	if path == "" or has_node("Script_" + id):
		return
	if not ResourceLoader.exists(path):
		errors.append("%s: script %s is missing" % [id, path])
		return
	if check_scripts:
		var problems := script_problems(FileAccess.get_file_as_string(path))
		if not problems.is_empty():
			errors.append("%s: the script uses %s, which mods may not use" % [id, ", ".join(problems)])
			return
	var script: Variant = load(path)
	if script == null or not (script is GDScript):
		errors.append("%s: script %s does not load" % [id, path])
		return
	var node: Node = script.new()
	node.name = "Script_" + id
	add_child(node)
	if node.has_method("mod_ready"):
		node.mod_ready(self)


# ---- merged data ------------------------------------------------------------------------
## The data files named [param kind] from every active mod.
func extra(kind: String) -> Array:
	if _extra.has(kind):
		return _extra[kind]
	var out: Array = []
	for id in active:
		var path := "res://kiln_mods/%s/%s.json" % [found[id]["folder"], kind]
		if FileAccess.file_exists(path):
			var parsed: Variant = JSON.parse_string(FileAccess.get_file_as_string(path))
			if parsed != null:
				out.append(parsed)
	_extra[kind] = out
	return out


## The language tables mods add.
var _translations: Array[Translation] = []


## Adds the active mods' language tables to Godot's translations (replacing the ones added before).
func install_translations() -> void:
	for old in _translations:
		TranslationServer.remove_translation(old)
	_translations.clear()
	var tables := i18n_tables()
	for lang in tables:
		var t := Translation.new()
		t.locale = str(lang)
		for original in tables[lang]:
			t.add_message(str(original), str(tables[lang][original]))
		TranslationServer.add_translation(t)
		_translations.append(t)


func i18n_tables() -> Dictionary:
	var out := {}
	for id in active:
		var dir := DirAccess.open("res://kiln_mods/%s/i18n" % found[id]["folder"])
		if dir == null:
			continue
		for file_name in dir.get_files():
			if file_name.ends_with(".json"):
				var parsed: Variant = JSON.parse_string(FileAccess.get_file_as_string("res://kiln_mods/%s/i18n/%s" % [found[id]["folder"], file_name]))
				if parsed is Dictionary:
					var lang := file_name.get_basename()
					if not out.has(lang):
						out[lang] = {}
					out[lang].merge(parsed, true)
	return out


## Asks the plugins to re-read their data so they see the mods.
func reload_kits() -> void:
	for kit_name in ["KilnInventory", "KilnBattle", "KilnQuests", "KilnRelations"]:
		var node := get_node_or_null("/root/" + kit_name)
		if node != null and node.has_method("reload"):
			node.reload()
	install_translations()
	var gallery := get_node_or_null("/root/KilnGallery")
	if gallery != null:
		gallery.load_all()
	var narration := get_node_or_null("/root/KilnNarration")
	if narration != null:
		narration.cast.load_all()


# Merges a mod's list or dictionary onto a kit's own: entries with the same "id" (or key) are replaced.
## Merges a mod's list or dictionary onto yours: the same [code]id[/code] (or key) replaces, new ones are added.
static func merge_entries(base: Variant, over: Variant) -> Variant:
	if base is Array and over is Array:
		var out: Array = base.duplicate()
		for entry in over:
			var replaced := false
			if entry is Dictionary and entry.has("id"):
				for i in out.size():
					if out[i] is Dictionary and out[i].get("id") == entry["id"]:
						out[i] = entry
						replaced = true
						break
			if not replaced:
				out.append(entry)
		return out
	if base is Dictionary and over is Dictionary:
		var out: Dictionary = base.duplicate(true)
		for key in over:
			out[key] = merge_entries(out[key], over[key]) if out.has(key) and out[key] is Dictionary and over[key] is Dictionary else over[key]
		return out
	return over


## Your data with every active mod's [param kind] data merged on top.
func merged(kind: String, base: Variant) -> Variant:
	var out: Variant = base
	for add in extra(kind):
		out = merge_entries(out, add) if out != null else add
	return out


# ---- window -------------------------------------------------------------------------------
## Opens the mods window with a checkbox per mod.
func open_manager() -> void:
	if window_open:
		return
	window_open = true
	_root = Control.new()
	_root.name = "KilnModManager"
	_root.set_anchors_preset(Control.PRESET_FULL_RECT)
	var dim := ColorRect.new()
	dim.color = Color(0, 0, 0, 0.55)
	dim.set_anchors_preset(Control.PRESET_FULL_RECT)
	_root.add_child(dim)
	var centre := CenterContainer.new()
	centre.set_anchors_preset(Control.PRESET_FULL_RECT)
	_root.add_child(centre)
	var panel := PanelContainer.new()
	panel.custom_minimum_size = Vector2(600, 420)
	var box := StyleBoxFlat.new()
	box.bg_color = Color(0.12, 0.094, 0.086, 0.97)
	box.border_color = Color(1.0, 0.48, 0.18)
	box.set_border_width_all(2)
	box.set_corner_radius_all(10)
	box.content_margin_left = 20
	box.content_margin_right = 20
	box.content_margin_top = 16
	box.content_margin_bottom = 16
	panel.add_theme_stylebox_override("panel", box)
	centre.add_child(panel)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 8)
	panel.add_child(column)
	var heading := Label.new()
	heading.text = "Mods"
	heading.add_theme_font_size_override("font_size", 22)
	column.add_child(heading)
	var note := Label.new()
	note.name = "Note"
	note.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	note.text = "Put .pck or .zip mods in the mods folder. Changes apply the next time the game starts. Mods can run code: only keep ones you trust."
	column.add_child(note)
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.custom_minimum_size = Vector2(0, 240)
	column.add_child(scroll)
	_list = VBoxContainer.new()
	_list.name = "List"
	_list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(_list)
	var close := Button.new()
	close.name = "Close"
	close.text = "Close"
	close.pressed.connect(close_manager)
	column.add_child(close)
	add_child(_root)
	_refresh_window()


## Closes the mods window.
func close_manager() -> void:
	if not window_open:
		return
	window_open = false
	if _root != null:
		_root.queue_free()
		_root = null
	_list = null


func _refresh_window() -> void:
	if _list == null:
		return
	for child in _list.get_children():
		_list.remove_child(child)
		child.queue_free()
	for id in found:
		var info: Dictionary = found[id]
		var row := CheckBox.new()
		row.name = "Mod_" + id
		row.text = "%s  v%s%s" % [info["name"], info["version"], ("  by " + str(info["author"])) if info.has("author") else ""]
		row.button_pressed = is_enabled(id)
		row.toggled.connect(func(on: bool) -> void: set_enabled(id, on, true))
		_list.add_child(row)
	if found.is_empty():
		var none := Label.new()
		none.text = "No mods found."
		_list.add_child(none)
	for problem in errors:
		var bad := Label.new()
		bad.text = str(problem)
		bad.modulate = Color(1.0, 0.7, 0.4)
		_list.add_child(bad)
