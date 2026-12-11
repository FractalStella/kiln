extends Node
## Kiln Kit: relationship points with named levels, gifts and once-a-day talking. Autoload name: KilnRelations.
## The characters are a KilnPeople resource (res://kiln/relations.tres, made in Kiln's Forge or in the inspector).
## Points and talk days stay in KilnRelations (get_state / set_state) and are saved with KilnSave slots when it is there.
## A gift's item is taken by a KilnGiftHandler (default: from the Inventory package); point Project Settings >
## kiln/relations/gifts at your own script to use your own inventory.
## Event command: {"c": "relation", "who": "mira", "add": 5} or {"set": 30} or {"talk": true} or {"gift": "flower"};
##                {"c": "relations"} opens the relationship window.

## Emitted when a character's points change.
signal changed(id: String, points: int)
## Emitted when points cross into another level.
signal level_changed(id: String, level: String)
## Emitted when the relationship window closes.
signal window_closed

const DATA_PATH := "res://kiln/relations.tres"

## The characters by id, as dictionaries (KilnPerson.to_dict(), with mods merged on top).
var people := {}
## Points per character id; characters without an entry have their start points.
var points_of := {}
## The day each character was last talked to.
var talked := {}
## Takes the item of a gift (see KilnGiftHandler). Loaded from Project Settings > kiln/relations/gifts, or the default.
var gifts: KilnGiftHandler = null
var window_open := false
var _layer: CanvasLayer = null


func _ready() -> void:
	add_to_group("kiln_mod_readers")
	reload()
	_register_commands.call_deferred()


func _register_commands() -> void:
	var path := str(ProjectSettings.get_setting("kiln/relations/gifts", ""))
	if path != "" and ResourceLoader.exists(path):
		var loaded: Variant = load(path)
		if loaded is Script:
			loaded = loaded.new()
		if loaded is KilnGiftHandler:
			gifts = loaded
	if gifts == null:
		gifts = KilnGiftHandler.new()
	var save := get_node_or_null("/root/KilnSave")
	if save != null:
		save.register("relations", get_state, set_state)
	var events := get_node_or_null("/root/KilnEvents")
	if events == null:
		return
	events.register_command("relation", func(c: Dictionary) -> void: run_command(c))
	events.register_command("relations", func(_c: Dictionary) -> void: await open_window())


## What KilnRelations keeps between sessions: points and talk days. For a game's own save system.
func get_state() -> Dictionary:
	return {"points": points_of.duplicate(), "talked": talked.duplicate()}


## Puts back what [method get_state] returned ({} empties it, as for a new game).
func set_state(state: Dictionary) -> void:
	points_of = state.get("points", {}).duplicate()
	talked = state.get("talked", {}).duplicate()


## Re-reads res://kiln/relations.tres (and mods).
func reload() -> void:
	people.clear()
	var parsed: Variant = {}
	var book: Resource = load(DATA_PATH) if ResourceLoader.exists(DATA_PATH) else null
	if book is KilnPeople:
		for person in book.people:
			if person != null and person.id != "":
				parsed[person.id] = person.to_dict()
	var mods := get_node_or_null("/root/KilnMods")
	if mods != null:
		parsed = mods.merged("relations", parsed, _people_data)
	if parsed is Dictionary:
		for key in parsed:
			people[str(key)] = parsed[key]


## A character's relationship points.
func points(id: String) -> int:
	return int(points_of.get(id, int(people.get(id, {}).get("start", 0))))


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
	return tr(level(id))


## The character's display name, translated.
func person_name(id: String) -> String:
	return tr(str(people.get(id, {}).get("name", id)))


## Points needed for the next level, or -1 at the top.
func next_level_at(id: String) -> int:
	var levels: Array = people.get(id, {}).get("levels", [])
	var index := level_index(id)
	return int(levels[index + 1]["at"]) if index + 1 < levels.size() else -1


## Sets points, clamped between 0 and the maximum.
func set_points(id: String, value: int) -> void:
	var before_level := level(id)
	var clamped := clampi(value, 0, max_points(id))
	points_of[id] = clamped
	var now := level(id)
	changed.emit(id, clamped)
	if now != before_level:
		level_changed.emit(id, now)


## Adds points and returns how many were really added.
func add(id: String, amount: int) -> int:
	var before := points(id)
	set_points(id, before + amount)
	return points(id) - before


## True after [method talk] was used today.
func talked_today(id: String) -> bool:
	return int(talked.get(id, -1)) == _today()


# The game's day from the Clock package, or the real date without it.
func _today() -> int:
	var clock := get_node_or_null("/root/KilnTime")
	return clock.day() if clock != null else int(Time.get_unix_time_from_system() / 86400.0)


## Gives the character's [code]talk[/code] points once per day. Returns the points gained.
func talk(id: String) -> int:
	if not people.has(id) or talked_today(id):
		return 0
	talked[id] = _today()
	return add(id, int(people[id].get("talk", 1)))


## Gives the character an item: liked items give double, disliked ones subtract. The item is taken by [member gifts].
## Returns [code]{ok, taste, points}[/code]; reasons are unknown (no such character) and missing (the item could not be taken).
func gift(id: String, item_id: String) -> Dictionary:
	if not people.has(id):
		return {"ok": false, "reason": "unknown"}
	if gifts == null or not gifts.take(item_id, self):
		return {"ok": false, "reason": "missing"}
	var data: Dictionary = people[id]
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


## Opens a simple relationship window holding a KilnRelationsPanel. Await it.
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
	var box := PanelContainer.new()
	box.custom_minimum_size = Vector2(520, 360)
	centre.add_child(box)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 8)
	box.add_child(column)
	var title := Label.new()
	title.text = tr("Relationships")
	title.add_theme_font_size_override("font_size", 22)
	column.add_child(title)
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	column.add_child(scroll)
	var list := KilnRelationsPanel.new()
	list.name = "People"
	list.everyone = everyone
	list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(list)
	var close := Button.new()
	close.name = "Close"
	close.text = tr("Close")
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


## Called by KilnMods after it loads mods: reads the data again with theirs merged in.
func mods_changed() -> void:
	reload()


func _people_data(r: Resource) -> Variant:
	if not (r is KilnPeople):
		return null
	var out := {}
	for person in r.people:
		if person != null and person.id != "":
			out[person.id] = person.to_dict()
	return out
