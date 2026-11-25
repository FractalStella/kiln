extends Node

# Relationship points with named levels, gifts, and once-a-day talking.
# Data in res://kiln/relations.json:
#   {"mira": {"name": "Mira", "max": 100, "levels": [{"name": "Stranger", "at": 0}, {"name": "Friend", "at": 20}, {"name": "Close", "at": 50}],
#             "likes": ["flower"], "dislikes": ["junk"], "gift": 5, "talk": 2}}
# Points are stored in the save as the variable rel.<id> and the level name as rel.<id>.level, so conditions on variables work.
# Event command: {"c": "relation", "who": "mira", "add": 5} or {"set": 30} or {"talk": true} or {"gift": "flower"}

signal changed(id: String, points: int)
signal level_changed(id: String, level: String)

const DATA_PATH := "res://kiln/relations.json"

var people := {}


func _ready() -> void:
	reload()
	_register_commands.call_deferred()


func _register_commands() -> void:
	var events := get_node_or_null("/root/KilnEvents")
	if events == null:
		return
	events.register_command("relation", func(c: Dictionary) -> void: run_command(c))


func reload() -> void:
	people.clear()
	var parsed: Variant = null
	if FileAccess.file_exists(DATA_PATH):
		parsed = JSON.parse_string(FileAccess.get_file_as_string(DATA_PATH))
	var mods := get_node_or_null("/root/KilnMods")
	if mods != null:
		parsed = mods.merged("relations", parsed)
	if parsed is Dictionary:
		for key in parsed:
			people[str(key)] = parsed[key]


func _save() -> Node:
	return get_node_or_null("/root/KilnSave")


func points(id: String) -> int:
	var s := _save()
	return int(s.get_var("rel." + id, int(people.get(id, {}).get("start", 0)))) if s != null else 0


func max_points(id: String) -> int:
	return int(people.get(id, {}).get("max", 100))


func level_index(id: String, at_points: int = -1) -> int:
	var value := points(id) if at_points < 0 else at_points
	var index := 0
	var levels: Array = people.get(id, {}).get("levels", [])
	for i in levels.size():
		if value >= int(levels[i]["at"]):
			index = i
	return index


func level(id: String) -> String:
	var levels: Array = people.get(id, {}).get("levels", [])
	return str(levels[level_index(id)]["name"]) if not levels.is_empty() else ""


func level_label(id: String) -> String:
	var i18n := get_node_or_null("/root/KilnI18n")
	return i18n.t(level(id)) if i18n != null else level(id)


func person_name(id: String) -> String:
	var i18n := get_node_or_null("/root/KilnI18n")
	var raw := str(people.get(id, {}).get("name", id))
	return i18n.t(raw) if i18n != null else raw


func next_level_at(id: String) -> int:
	var levels: Array = people.get(id, {}).get("levels", [])
	var index := level_index(id)
	return int(levels[index + 1]["at"]) if index + 1 < levels.size() else -1


func set_points(id: String, value: int) -> void:
	var s := _save()
	if s == null:
		return
	var before_level := level(id) if s.data["vars"].has("rel." + id) else ""
	var clamped := clampi(value, 0, max_points(id))
	s.set_var("rel." + id, clamped)
	var now := level(id)
	s.set_var("rel." + id + ".level", now)
	changed.emit(id, clamped)
	if before_level != "" and now != before_level:
		level_changed.emit(id, now)


func add(id: String, amount: int) -> int:
	var before := points(id)
	set_points(id, before + amount)
	return points(id) - before


func talked_today(id: String) -> bool:
	var s := _save()
	return s != null and int(s.get_var("rel." + id + ".talked", -1)) == _today()


func _today() -> int:
	var clock := get_node_or_null("/root/KilnTime")
	return clock.day() if clock != null else 0


func talk(id: String) -> int:
	if talked_today(id):
		return 0
	var s := _save()
	s.set_var("rel." + id + ".talked", _today())
	return add(id, int(people.get(id, {}).get("talk", 1)))


func gift(id: String, item_id: String) -> Dictionary:
	var data: Dictionary = people.get(id, {})
	var items := get_node_or_null("/root/KilnItems")
	if items != null:
		if not items.take(item_id, 1):
			return {"ok": false, "reason": "missing"}
	elif _save() == null or not _save().take_item(item_id, 1):
		return {"ok": false, "reason": "missing"}
	var base := int(data.get("gift", 3))
	var delta := base
	var taste := "neutral"
	if data.get("likes", []).has(item_id):
		delta = base * 2
		taste = "likes"
	elif data.get("dislikes", []).has(item_id):
		delta = -base
		taste = "dislikes"
	var gained := add(id, delta)
	return {"ok": true, "taste": taste, "points": gained}


func run_command(c: Dictionary) -> void:
	var id := str(c.get("who", ""))
	if c.has("set"):
		set_points(id, int(c["set"]))
	if c.has("add"):
		add(id, int(c["add"]))
	if bool(c.get("talk", false)):
		talk(id)
	if c.has("gift"):
		gift(id, str(c["gift"]))
