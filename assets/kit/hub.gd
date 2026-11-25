extends Node
## Kiln Kit: cast, moments (CGs, scenes, replays), the ledger of what is unlocked, and the build profile.
## Autoload name: KilnHub. Data lives in res://kiln/ (cast.json, moments.json, build.json) and is edited in Kiln (Hub).

signal unlocked(id: String)
signal track_unlocked(id: String)

const DIR := "res://kiln"

var cast := {}
var moments := {}
var tracks := {}
var build := {"profile": "dev", "exclude_tags": [], "censor": "none", "languages": ["en"], "tier": ""}


func _ready() -> void:
	load_all()


func _read(path: String) -> Variant:
	if not FileAccess.file_exists(path):
		return null
	return JSON.parse_string(FileAccess.get_file_as_string(path))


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
func character(id: String) -> Dictionary:
	return cast.get(id, {})


func tr_text(text: String) -> String:
	var i18n := get_node_or_null("/root/KilnI18n")
	return i18n.t(text) if i18n != null else text


func character_name(id: String) -> String:
	return tr_text(str(character(id).get("name", id)))


func portrait(id: String, expression: String = "default") -> Texture2D:
	var ports: Dictionary = character(id).get("portraits", {})
	var path := str(ports.get(expression, ports.get("default", "")))
	if path != "" and ResourceLoader.exists(path):
		return load(path) as Texture2D
	return null


# ---- visibility (build profile + the player's own content filters) --------------
func hidden_tags() -> Array:
	var tags: Array = (build.get("exclude_tags", []) as Array).duplicate()
	var s := _save()
	if s != null:
		for t in s.get_setting("filters", []):
			if not tags.has(t):
				tags.append(t)
	return tags


func tier_rank(t: String) -> int:
	var ladder: Array = build.get("tiers", [])
	return maxi(0, ladder.find(t)) if t != "" else 0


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


func visible_ids() -> Array:
	var ids := []
	for id in moments:
		if is_visible(id):
			ids.append(id)
	ids.sort_custom(func(a, b) -> bool: return moments[a]["order"] < moments[b]["order"])
	return ids


# ---- ledger ------------------------------------------------------------------
func unlock(id: String) -> void:
	if not moments.has(id):
		push_warning("KilnHub: unknown moment '%s'" % id)
		return
	var s := _save()
	if s == null or s.data["unlocked"].has(id):
		return
	s.data["unlocked"][id] = Time.get_unix_time_from_system()
	unlocked.emit(id)


func unlock_all_enabled() -> bool:
	var s := _save()
	return s != null and bool(s.get_setting("gallery_unlock_all", false))


func set_unlock_all(on: bool) -> void:
	var s := _save()
	if s != null:
		s.set_setting("gallery_unlock_all", on)


func is_unlocked(id: String) -> bool:
	if unlock_all_enabled() and (moments.has(id) or tracks.has(id)):
		return true
	var s := _save()
	return s != null and s.data["unlocked"].has(id)


func lock_all() -> void:
	var s := _save()
	if s != null:
		s.data["unlocked"].clear()


func unlock_everything() -> void:
	for id in moments:
		unlock(id)
	for id in tracks:
		unlock_track(id)


func unlock_track(id: String) -> void:
	if not tracks.has(id):
		push_warning("KilnHub: unknown track '%s'" % id)
		return
	var s := _save()
	if s == null or s.data["unlocked"].has("track:" + id):
		return
	s.data["unlocked"]["track:" + id] = Time.get_unix_time_from_system()
	track_unlocked.emit(id)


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


func track_ids() -> Array:
	var ids: Array = tracks.keys()
	ids.sort_custom(func(a: String, b: String) -> bool: return tracks[a]["order"] < tracks[b]["order"])
	return ids


func unlocked_ids() -> Array:
	var out := []
	for id in visible_ids():
		if is_unlocked(id):
			out.append(id)
	return out


func completion() -> float:
	var total := visible_ids().size()
	return float(unlocked_ids().size()) / float(total) if total > 0 else 0.0


# ---- moments -----------------------------------------------------------------
func variant_path(id: String) -> String:
	var m: Dictionary = moments.get(id, {})
	var censor := str(build.get("censor", "none"))
	var v: Dictionary = m.get("variants", {})
	if censor != "none" and v.has(censor):
		return str(v[censor])
	return str(m.get("path", ""))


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


func play_moment(id: String, option: int = -1) -> void:
	var m: Dictionary = moments.get(id, {})
	if m.is_empty() or not is_visible(id):
		return
	apply_option(id, option)
	var path := variant_path(id)
	match str(m.get("kind", "scene")):
		"scene":
			get_tree().change_scene_to_file(path)
		"events":
			var ev := get_node_or_null("/root/KilnEvents")
			if ev != null:
				await ev.run_file(path)
		"dialogue":
			var ev2 := get_node_or_null("/root/KilnEvents")
			if ev2 != null:
				await ev2._dialogue({"file": path, "graph": str(m.get("graph", ""))})
