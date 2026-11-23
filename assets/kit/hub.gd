extends Node
## Kiln Kit: cast, moments (CGs, scenes, replays), the ledger of what is unlocked, and the build profile.
## Autoload name: KilnHub. Data lives in res://kiln/ (cast.json, moments.json, build.json) and is edited in Kiln (Hub).

signal unlocked(id: String)

const DIR := "res://kiln"

var cast := {}
var moments := {}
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
	var c = _read(DIR + "/cast.json")
	if c is Array:
		for e in c:
			cast[str(e.get("id", ""))] = e
	var m = _read(DIR + "/moments.json")
	if m is Array:
		var order := 0
		for e in m:
			e["order"] = order
			order += 1
			moments[str(e.get("id", ""))] = e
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


func is_unlocked(id: String) -> bool:
	var s := _save()
	return s != null and s.data["unlocked"].has(id)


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


func play_moment(id: String) -> void:
	var m: Dictionary = moments.get(id, {})
	if m.is_empty() or not is_visible(id):
		return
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
