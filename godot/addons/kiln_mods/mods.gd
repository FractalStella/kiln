extends CanvasLayer
## Kiln Kit: mods. Players drop packs into a folder to add items, quests, characters, music, text and scripts.
## Autoload name: KilnMods. A mod is a .zip (or, with kiln/mods/check_scripts off, a .pck with a same-named .json
## manifest beside it) in user://mods or in mods/ next to the game. Inside, everything lives under
##   kiln_mods/<id>/mod.json   {"id": "winter", "name": "Winter pack", "version": "1.0", "author": "...",
##                              "requires": ["base"], "order": 10, "script": "res://kiln_mods/winter/mod.gd"}
##   kiln_mods/<id>/<kind>.json for items, quests, battle, relations, music, moments, cast, match_three;
##   <kind>.tres (the game's own resource type) for battle, relations, cast, match_three
##   kiln_mods/<id>/i18n/<lang>.json   {"original line": "translated line"}, added to Godot's translations
## A mod's data is merged on top of the game's own (the same id replaces). Files at the game's own paths
## (res://scenes/...) replace those files. An optional script is instanced and gets mod_ready(mods).
## Packages that read mod data join the group "kiln_mod_readers" and are called (mods_changed()) after every load.
## Mods start enabled; the ones the player switches off are kept in user://mods.cfg.
## Project Settings: kiln/mods/require_signed refuses packs without a valid signature (needs res://kiln/mods_key.pub,
## made in Forge's Build > Mods); kiln/mods/check_scripts (on by default) refuses packs whose scripts touch files,
## the network, the OS or threads. That is a check of the source text, not a sandbox: mods can run code.
## The window is a KilnModsView: open_manager() shows one, or set `view` to your own.

## Emitted after mods were loaded, with the ids that are active.
signal loaded(ids: Array)

const FOLDERS := ["user://mods"]
const SETTINGS_FILE := "user://mods.cfg"
const KEY_PATH := "res://kiln/mods_key.pub"
const READERS := "kiln_mod_readers"
const BANNED := ["OS.", "FileAccess", "DirAccess", "HTTPRequest", "HTTPClient", "StreamPeer", "PacketPeer", "TCPServer",
	"UDPServer", "WebSocket", "ENet", "IP.", "ProjectSettings", "ClassDB", "Engine.get_singleton", "Expression",
	"JavaScriptBridge", "ResourceLoader", "set_script", "Thread", "Mutex", "Semaphore", "GDExtension", "load(\"user://",
	"Crypto", "quit(", "str_to_var", "bytes_to_var"]

## Mods found by scan(), by id: their manifest plus path, folder, signed and replaces_files.
var found := {}
## Ids of the mods loaded now, in load order.
var active: Array = []
## Why mods were refused or failed, as sentences.
var errors: Array = []
## From Project Settings > kiln/mods/require_signed.
var require_signed := false
## From Project Settings > kiln/mods/check_scripts.
var check_scripts := true
## True once a mod that replaces game files was switched off: that only goes away after a restart.
var needs_restart := false
## The mods window; null until open_manager() makes one, or set it to your own KilnModsView.
var view: KilnModsView = null
var window_open := false
var _mounted := {}
var _extra := {}
var _translations: Array[Translation] = []


func _ready() -> void:
	layer = 63
	process_mode = Node.PROCESS_MODE_ALWAYS
	require_signed = bool(ProjectSettings.get_setting("kiln/mods/require_signed", false))
	check_scripts = bool(ProjectSettings.get_setting("kiln/mods/check_scripts", true))
	load_all()


## The folders searched for mods.
func folders() -> Array:
	var out: Array = FOLDERS.duplicate()
	var beside := OS.get_executable_path().get_base_dir() + "/mods"
	if not OS.has_feature("editor") and not out.has(beside):
		out.append(beside)
	return out


## Finds the mods in those folders, reads their manifests and checks signatures and scripts.
func scan() -> Dictionary:
	found.clear()
	errors.clear()
	var folders_used := {}
	for folder in folders():
		var dir := DirAccess.open(folder)
		if dir == null:
			continue
		for file_name in dir.get_files():
			var ext := file_name.get_extension().to_lower()
			if ext != "pck" and ext != "zip":
				continue
			var path: String = folder.path_join(file_name)
			if ext == "pck" and check_scripts:
				errors.append(tr("%s is a .pck, whose scripts cannot be checked, so it was not loaded") % file_name)
				continue
			var info := _peek(path)
			if info.is_empty():
				errors.append(tr("%s has no mod.json under kiln_mods") % file_name)
				continue
			info["path"] = path
			info["signed"] = verify(path, str(info["folder"])) if ext == "zip" else false
			if require_signed and not info["signed"]:
				errors.append(tr("%s is not signed by this game's maker, so it was not loaded") % file_name)
				continue
			if found.has(info["id"]):
				errors.append(tr("%s uses the id %s that %s already has") % [file_name, info["id"], found[info["id"]]["path"].get_file()])
				continue
			if folders_used.has(info["folder"]):
				errors.append(tr("%s uses the folder kiln_mods/%s that %s already has") % [file_name, info["folder"], folders_used[info["folder"]]])
				continue
			if check_scripts:
				var problems := pack_problems(path)
				if not problems.is_empty():
					errors.append(tr("%s was not loaded: %s") % [file_name, "; ".join(problems)])
					continue
			folders_used[info["folder"]] = file_name
			found[info["id"]] = info
	return found


func _peek(path: String) -> Dictionary:
	if path.get_extension().to_lower() == "zip":
		var zip := ZIPReader.new()
		if zip.open(path) != OK:
			return {}
		var replaces := Array(zip.get_files()).any(func(n: String) -> bool: return not n.begins_with("kiln_mods/"))
		for entry in zip.get_files():
			if entry.begins_with("kiln_mods/") and entry.ends_with("/mod.json") and entry.count("/") == 2:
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
	var info := _clean(JSON.parse_string(FileAccess.get_file_as_string(sidecar)), path.get_file().get_basename())
	if not info.is_empty():
		# A .pck's file list cannot be read before it is mounted, so assume it replaces game files.
		info["replaces_files"] = true
	return info


func _clean(parsed: Variant, folder: String) -> Dictionary:
	if not (parsed is Dictionary):
		return {}
	var info: Dictionary = parsed.duplicate()
	info["id"] = str(info.get("id", folder))
	info["folder"] = str(info.get("folder", folder))
	info["name"] = str(info.get("name", info["id"]))
	info["version"] = str(info.get("version", "1"))
	info["order"] = int(info.get("order", 100))
	var requires: Variant = info.get("requires", [])
	info["requires"] = Array(requires).map(func(r: Variant) -> String: return str(r)) if requires is Array else []
	return info


# ---- enabled list ----------------------------------------------------------------------
## Mods the player switched off (kept in user://mods.cfg).
func disabled_ids() -> Array:
	var cfg := ConfigFile.new()
	if cfg.load(SETTINGS_FILE) != OK:
		return []
	var stored: Variant = cfg.get_value("mods", "disabled", [])
	return stored if stored is Array else []


## True unless the player switched the mod off.
func is_enabled(id: String) -> bool:
	return not disabled_ids().has(id)


## Switches a mod on or off; with [param live] it applies at once, otherwise from the next start.
func set_enabled(id: String, on: bool, live: bool = false) -> void:
	var ids: Array = disabled_ids().duplicate()
	if on:
		ids.erase(id)
	elif not ids.has(id):
		ids.append(id)
	var cfg := ConfigFile.new()
	cfg.load(SETTINGS_FILE)
	cfg.set_value("mods", "disabled", ids)
	cfg.save(SETTINGS_FILE + ".tmp")
	DirAccess.rename_absolute(SETTINGS_FILE + ".tmp", SETTINGS_FILE)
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


# ---- loading ---------------------------------------------------------------------------
## Mounts the enabled mods in order, checks [code]requires[/code], starts their scripts and tells the packages.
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
			var requires: Array = found[id]["requires"]
			var missing := requires.filter(func(r: String) -> bool: return not found.has(r))
			var off := requires.filter(func(r: String) -> bool: return found.has(r) and not is_enabled(r))
			var waiting := requires.filter(func(r: String) -> bool: return found.has(r) and is_enabled(r) and not ready_ids.has(r))
			if not missing.is_empty():
				errors.append(tr("%s needs %s, which is not installed") % [id, ", ".join(missing)])
			elif not off.is_empty():
				errors.append(tr("%s needs %s, which is switched off") % [id, ", ".join(off)])
			elif waiting.is_empty():
				if _mount(id):
					ready_ids.append(id)
			else:
				continue
			wanted.erase(id)
			progress = true
	for id in wanted:
		errors.append(tr("%s cannot load: its requirements need each other, or one of them failed") % id)
	active = ready_ids
	install_translations()
	get_tree().call_group(READERS, "mods_changed")
	for id in active:
		_start_script(id)
	loaded.emit(active)


func _mount(id: String) -> bool:
	var info: Dictionary = found[id]
	if not _mounted.has(info["path"]):
		if not ProjectSettings.load_resource_pack(info["path"], true):
			errors.append(tr("%s could not be opened") % info["path"].get_file())
			return false
		_mounted[info["path"]] = true
	return true


## Applies the enabled/disabled list now: stops scripts of mods turned off and loads every mod's data again.
func apply_now() -> void:
	for id in active.duplicate():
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
	if check_scripts and not path.begins_with("res://"):
		# Only the pack's own files were checked; the game's res:// files are the game's own code.
		errors.append(tr("%s: script %s is outside the game and the pack, so it was not run") % [id, path])
		return
	if not ResourceLoader.exists(path):
		errors.append(tr("%s: script %s is missing") % [id, path])
		return
	var script: Variant = load(path)
	if script == null or not (script is GDScript):
		errors.append(tr("%s: script %s does not load") % [id, path])
		return
	var node: Node = script.new()
	node.name = "Script_" + id
	add_child(node)
	if node.has_method("mod_ready"):
		node.mod_ready(self)


# ---- checks ----------------------------------------------------------------------------
## The banned names a script source uses (empty when it passes the check). Spaces and line breaks are taken out and
## single quotes read as double ones first, so "OS .execute" and load('user://...') are caught too.
static func script_problems(source: String) -> Array:
	var squeezed := source.replace(" ", "").replace("\t", "").replace("\n", "").replace("\r", "").replace("\\", "").replace("'", "\"")
	var out: Array = []
	for word in BANNED:
		if squeezed.contains(word):
			out.append(word)
	return out


## What stops a zip pack from loading with check_scripts on: every script in it (.gd files and scripts inside
## scenes and resources) is checked, and code that cannot be read (compiled scripts, native libraries) is refused.
static func pack_problems(path: String) -> Array:
	var out: Array = []
	var zip := ZIPReader.new()
	if zip.open(path) != OK:
		return [TranslationServer.translate("it cannot be opened")]
	for n in zip.get_files():
		var ext := n.get_extension().to_lower()
		if ext in ["gdc", "gde", "gdextension", "so", "dll", "dylib", "cs"]:
			out.append(TranslationServer.translate("%s cannot be checked") % n)
			continue
		var text := ""
		if ext == "gd":
			text = zip.read_file(n).get_string_from_utf8()
		elif ext in ["tscn", "tres", "scn", "res"]:
			if ext in ["scn", "res"]:
				out.append(TranslationServer.translate("%s is a binary scene or resource, which cannot be checked") % n)
				continue
			text = zip.read_file(n).get_string_from_utf8()
			if not text.contains("GDScript") and not text.contains("[ext_resource"):
				continue
		else:
			continue
		var words := script_problems(text)
		if not words.is_empty():
			out.append(TranslationServer.translate("%s uses %s") % [n, ", ".join(words)])
		if ext in ["tscn", "tres"]:
			for line in text.split("\n"):
				if line.begins_with("[ext_resource") and line.contains("path=\"") and not line.contains("path=\"res://"):
					out.append(TranslationServer.translate("%s points at a file outside the game and the pack") % n)
					break
	zip.close()
	return out


## The bytes a signature covers: every file but mod.sig, sorted by name, each as the name's length, the name,
## the content's length and the content (lengths as 8 bytes, little-endian), so file boundaries cannot be moved.
static func signed_bytes(path: String, folder: String) -> PackedByteArray:
	var zip := ZIPReader.new()
	var out := PackedByteArray()
	if zip.open(path) != OK:
		return out
	var names: Array = Array(zip.get_files()).filter(func(n: String) -> bool: return n != "kiln_mods/%s/mod.sig" % folder and not n.ends_with("/"))
	names.sort()
	for n in names:
		var name_bytes: PackedByteArray = n.to_utf8_buffer()
		var content := zip.read_file(n)
		out.append_array(_length(name_bytes.size()))
		out.append_array(name_bytes)
		out.append_array(_length(content.size()))
		out.append_array(content)
	zip.close()
	return out


static func _length(n: int) -> PackedByteArray:
	var b := PackedByteArray()
	b.resize(8)
	b.encode_u64(0, n)
	return b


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


# ---- merged data ------------------------------------------------------------------------
## Each active mod's [param kind] data, in load order: per mod, its <kind>.tres (as {"resource": res}) and then its
## <kind>.json (as {"data": parsed}).
func layers(kind: String) -> Array:
	if _extra.has(kind):
		return _extra[kind]
	var out: Array = []
	for id in active:
		var base := "res://kiln_mods/%s/%s" % [found[id]["folder"], kind]
		if ResourceLoader.exists(base + ".tres"):
			var res: Resource = load(base + ".tres")
			if res != null:
				out.append({"resource": res})
		if FileAccess.file_exists(base + ".json"):
			var parsed: Variant = JSON.parse_string(FileAccess.get_file_as_string(base + ".json"))
			if parsed != null:
				out.append({"data": parsed})
	_extra[kind] = out
	return out


## The data files named [param kind] (<kind>.json) from every active mod, in load order.
func extra(kind: String) -> Array:
	return layers(kind).filter(func(l: Dictionary) -> bool: return l.has("data")).map(func(l: Dictionary) -> Variant: return l["data"])


## The resources named [param kind] (<kind>.tres) from every active mod, in load order.
func resources(kind: String) -> Array:
	return layers(kind).filter(func(l: Dictionary) -> bool: return l.has("resource")).map(func(l: Dictionary) -> Variant: return l["resource"])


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


## The active mods' language tables, {lang: {original: translation}}.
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


## Merges a mod's list or dictionary onto yours: in a list, an entry with the same [code]id[/code] replaces yours;
## in a dictionary, the same key is merged key by key (nested dictionaries too, lists are replaced). New ones are added.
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


## Your data with every active mod's [param kind] data merged on top, mod by mod in load order: its <kind>.tres,
## turned into data by [param from_resource] (skipped when it is not given), then its <kind>.json.
func merged(kind: String, base: Variant, from_resource: Callable = Callable()) -> Variant:
	var out: Variant = base
	for layer in layers(kind):
		var add: Variant = layer.get("data")
		if layer.has("resource"):
			add = from_resource.call(layer["resource"]) if from_resource.is_valid() else null
		if add != null:
			out = merge_entries(out, add) if out != null else add
	return out


# ---- window -------------------------------------------------------------------------------
## Shows the mods window (a KilnModsView: yours when [code]view[/code] is set).
func open_manager() -> void:
	if window_open:
		return
	window_open = true
	if view == null or not is_instance_valid(view):
		view = KilnModsView.new()
		view.name = "KilnModManager"
		add_child(view)
	view.closed.connect(close_manager, CONNECT_ONE_SHOT)
	view.show()
	view.refresh()


## Closes the mods window.
func close_manager() -> void:
	if not window_open:
		return
	window_open = false
	if view == null or not is_instance_valid(view):
		return
	if view.closed.is_connected(close_manager):
		view.closed.disconnect(close_manager)
	if view.get_parent() == self:
		view.queue_free()
		view = null
	else:
		view.hide()
