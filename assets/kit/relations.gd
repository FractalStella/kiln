extends Node

# Relationship points with named levels, gifts, and once-a-day talking.
# Data in res://kiln/relations.json:
#   {"mira": {"name": "Mira", "max": 100, "levels": [{"name": "Stranger", "at": 0}, {"name": "Friend", "at": 20}, {"name": "Close", "at": 50}],
#             "likes": ["flower"], "dislikes": ["junk"], "gift": 5, "talk": 2}}
# Points are stored in the save as the variable rel.<id> and the level name as rel.<id>.level, so conditions on variables work.
# Event command: {"c": "relation", "who": "mira", "add": 5} or {"set": 30} or {"talk": true} or {"gift": "flower"}
#                {"c": "relations"} opens the relationship window (everyone met, level, points to the next level).

## Emitted when a character's points change.
signal changed(id: String, points: int)
## Emitted when points cross into another level.
signal level_changed(id: String, level: String)

const DATA_PATH := "res://kiln/relations.json"

var people := {}
var window_open := false
var _layer: CanvasLayer = null

## Emitted when the relationship window closes.
signal window_closed


func _ready() -> void:
	reload()
	_register_commands.call_deferred()


func _register_commands() -> void:
	var events := get_node_or_null("/root/KilnEvents")
	if events == null:
		return
	events.register_command("relation", func(c: Dictionary) -> void: run_command(c))
	events.register_command("relations", func(_c: Dictionary) -> void: await open_window())


## Re-reads kiln/relations.json (and mods).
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


## A character's relationship points.
func points(id: String) -> int:
	var s := _save()
	return int(s.get_var("rel." + id, int(people.get(id, {}).get("start", 0)))) if s != null else 0


## The most points a character can have (default 100).
func max_points(id: String) -> int:
	return int(people.get(id, {}).get("max", 100))


## Which level the points fall in (0 is the first).
func level_index(id: String, at_points: int = -1) -> int:
	var value := points(id) if at_points < 0 else at_points
	var index := 0
	var levels: Array = people.get(id, {}).get("levels", [])
	for i in levels.size():
		if value >= int(levels[i]["at"]):
			index = i
	return index


## The current level's name, such as "Friend".
func level(id: String) -> String:
	var levels: Array = people.get(id, {}).get("levels", [])
	return str(levels[level_index(id)]["name"]) if not levels.is_empty() else ""


## The level name, translated.
func level_label(id: String) -> String:
	var i18n := get_node_or_null("/root/KilnI18n")
	return i18n.t(level(id)) if i18n != null else level(id)


## The character's display name, translated.
func person_name(id: String) -> String:
	var i18n := get_node_or_null("/root/KilnI18n")
	var raw := str(people.get(id, {}).get("name", id))
	return i18n.t(raw) if i18n != null else raw


## Points needed for the next level, or -1 at the top.
func next_level_at(id: String) -> int:
	var levels: Array = people.get(id, {}).get("levels", [])
	var index := level_index(id)
	return int(levels[index + 1]["at"]) if index + 1 < levels.size() else -1


## Sets points, clamped between 0 and the maximum.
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


## Adds points and returns how many were really added.
func add(id: String, amount: int) -> int:
	var before := points(id)
	set_points(id, before + amount)
	return points(id) - before


## True after [method talk] was used today (needs the Clock plugin for days).
func talked_today(id: String) -> bool:
	var s := _save()
	return s != null and int(s.get_var("rel." + id + ".talked", -1)) == _today()


func _today() -> int:
	var clock := get_node_or_null("/root/KilnTime")
	return clock.day() if clock != null else 0


## Gives the character's [code]talk[/code] points once per day. Returns the points gained.
func talk(id: String) -> int:
	if talked_today(id):
		return 0
	var s := _save()
	s.set_var("rel." + id + ".talked", _today())
	return add(id, int(people.get(id, {}).get("talk", 1)))


## Gives the character an item from the bag: liked items give double, disliked ones subtract. Returns [code]{ok, taste, points}[/code].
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


## Runs the [code]relation[/code] event command.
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


## People with any points, or every person when [param everyone] is true, sorted by points.
func met(everyone: bool = false) -> Array:
	var out: Array = []
	for id in people:
		if everyone or points(str(id)) > 0:
			out.append(str(id))
	out.sort_custom(func(a: String, b: String) -> bool: return points(a) > points(b))
	return out


## Opens the relationship window. Await it.
func open_window(everyone: bool = false) -> void:
	if window_open:
		return
	window_open = true
	_layer = CanvasLayer.new()
	_layer.name = "KilnRelationsWindow"
	_layer.layer = 60
	var dim := ColorRect.new()
	dim.color = Color(0, 0, 0, 0.55)
	dim.set_anchors_preset(Control.PRESET_FULL_RECT)
	_layer.add_child(dim)
	var centre := CenterContainer.new()
	centre.set_anchors_preset(Control.PRESET_FULL_RECT)
	_layer.add_child(centre)
	var panel := PanelContainer.new()
	panel.custom_minimum_size = Vector2(520, 360)
	centre.add_child(panel)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 8)
	panel.add_child(column)
	var title := Label.new()
	title.text = "Relationships"
	title.add_theme_font_size_override("font_size", 22)
	column.add_child(title)
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	column.add_child(scroll)
	var list := VBoxContainer.new()
	list.name = "People"
	list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(list)
	var ids := met(everyone)
	for id in ids:
		var row := HBoxContainer.new()
		row.name = "Person_" + id
		row.add_theme_constant_override("separation", 12)
		var who := Label.new()
		who.text = person_name(id)
		who.custom_minimum_size = Vector2(140, 0)
		row.add_child(who)
		var bar := ProgressBar.new()
		bar.max_value = maxi(max_points(id), 1)
		bar.value = points(id)
		bar.show_percentage = false
		bar.custom_minimum_size = Vector2(160, 16)
		bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.add_child(bar)
		var info := Label.new()
		var next := next_level_at(id)
		info.text = level_label(id) + ("" if next < 0 else "  (%d to go)" % (next - points(id)))
		row.add_child(info)
		list.add_child(row)
	if ids.is_empty():
		var none := Label.new()
		none.text = "Nobody yet."
		list.add_child(none)
	var close := Button.new()
	close.name = "Close"
	close.text = "Close"
	close.pressed.connect(close_window)
	column.add_child(close)
	add_child(_layer)
	close.grab_focus.call_deferred()
	await window_closed


## Closes the relationship window.
func close_window() -> void:
	if not window_open:
		return
	window_open = false
	if _layer != null:
		_layer.queue_free()
		_layer = null
	window_closed.emit()


func _unhandled_input(event: InputEvent) -> void:
	if window_open and event.is_action_pressed("ui_cancel"):
		get_viewport().set_input_as_handled()
		close_window()
