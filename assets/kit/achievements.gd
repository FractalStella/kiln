extends Node
## Kiln Kit: achievements driven by data. Autoload name: KilnAchievements. Data: res://kiln/achievements.json
## [{"id": "rich", "name": "Rich", "desc": "Hold 100 gold", "hidden": false, "cond": {"var": ["gold", ">=", 100]}}]
## A condition can also be {"unlocked_count": [">=", 5]}, {"completion": [">=", 0.5]}, {"all": [cond, ...]} or {"any": [cond, ...]}.

signal achieved(id: String)

const FILE := "res://kiln/achievements.json"

var list: Array = []
var interval := 1.0
var _t := 0.0


func _ready() -> void:
	load_data()


## Reads the achievements file again.
func load_data() -> void:
	list = []
	if FileAccess.file_exists(FILE):
		var p = JSON.parse_string(FileAccess.get_file_as_string(FILE))
		if p is Array:
			list = p


func _save() -> Node:
	return get_node_or_null("/root/KilnSave")


func _process(delta: float) -> void:
	_t += delta
	if _t >= interval:
		_t = 0.0
		check_all()


## True when an achievement is already earned.
func is_done(id: String) -> bool:
	var s := _save()
	return s != null and bool(s.get_flag("ach_" + id, false))


## Ids of every earned achievement.
func done_ids() -> Array:
	var out := []
	for a in list:
		if is_done(str(a["id"])):
			out.append(a["id"])
	return out


## Share of achievements earned, from 0.0 to 1.0.
func percent() -> float:
	return float(done_ids().size()) / float(list.size()) if list.size() > 0 else 0.0


func _tr(text: String) -> String:
	var i18n := get_node_or_null("/root/KilnI18n")
	return i18n.t(text) if i18n != null else text


## Earns an achievement by hand (for example from an event), shows a toast and emits achieved. False when it was already earned.
func grant(id: String) -> bool:
	var s := _save()
	if s == null or is_done(id):
		return false
	s.set_flag("ach_" + id, true)
	achieved.emit(id)
	var ui := get_node_or_null("/root/KilnUI")
	if ui != null and not ui.test_mode:
		for a in list:
			if a["id"] == id:
				ui.toast("%s: %s" % [_tr("Achievement"), _tr(str(a.get("name", id)))], 3.0)
	return true


## Checks every unearned achievement's condition and grants the ones that hold. Runs on its own every few seconds. Returns the ids granted.
func check_all() -> Array:
	var got := []
	for a in list:
		var id := str(a["id"])
		if not is_done(id) and a.has("cond") and _eval(a["cond"]):
			if grant(id):
				got.append(id)
	return got


func _cmp(left: Variant, op: String, right: Variant) -> bool:
	match op:
		">=": return left >= right
		">": return left > right
		"<=": return left <= right
		"<": return left < right
		"!=": return left != right
		_: return left == right


func _eval(cond: Variant) -> bool:
	if not (cond is Dictionary):
		return false
	if cond.has("all"):
		for c in cond["all"]:
			if not _eval(c):
				return false
		return true
	if cond.has("any"):
		for c in cond["any"]:
			if _eval(c):
				return true
		return false
	var hub := get_node_or_null("/root/KilnHub")
	var s := _save()
	if cond.has("unlocked_count") and hub != null:
		return _cmp(hub.unlocked_ids().size(), str(cond["unlocked_count"][0]), cond["unlocked_count"][1])
	if cond.has("completion") and hub != null:
		return _cmp(hub.completion(), str(cond["completion"][0]), float(cond["completion"][1]))
	if cond.has("var") and s != null:
		var v = cond["var"]
		return _cmp(s.get_var(str(v[0]), 0), str(v[1]), v[2])
	if cond.has("switch") and s != null:
		return s.get_switch(str(cond["switch"]))
	if cond.has("item") and s != null:
		var it = cond["item"]
		return _cmp(s.item_count(str(it[0])), str(it[1]), int(it[2]))
	return false
