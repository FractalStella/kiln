extends CanvasLayer

# Quests and a journal window.
# Quest markers: "map" and "marker" (a KilnSpawn name) on a quest or a step put a "!" there while it is the current step.
# Data in res://kiln/quests.json: {"find_cat": {"title": "Lost cat", "desc": "...", "steps": [{"id": "ask", "text": "Ask around"}, {"id": "find", "text": "Find the cat"}],
#   "reward": {"gold": 50, "items": {"potion": 2}, "commands": [event commands]}}}
# State stays in KilnQuests (records) and is saved with KilnSave slots when KilnSave is there (get_state / set_state for
# a game's own save system). Rewards are paid by a KilnQuestRewards (quest_rewards.gd): the default pays through the
# Inventory package; set Project Settings > kiln/quests/rewards to your own script to use your own systems.
# Event command: {"c": "quest", "id": "find_cat", "op": "start" | "step" | "advance" | "complete" | "fail", "step": "ask"}
#   "step" finishes the named step (or the next one), "advance" finishes the next step; finishing the last step completes the quest.

## Emitted when a quest begins.
signal started(id: String)
## Emitted when a quest's state or steps change.
signal updated(id: String)
## Emitted when a quest is completed and its reward paid.
signal completed(id: String)
## Emitted when a quest fails.
signal failed(id: String)
## Emitted when the journal window closes.
signal journal_closed

const DATA_PATH := "res://kiln/quests.json"

var quests := {}
## Every started quest: id -> {"state": "active" | "done" | "failed", "steps": [finished step ids]}.
var records := {}
## Pays rewards (see KilnQuestRewards). Loaded from Project Settings > kiln/quests/rewards, or the default.
var rewards: KilnQuestRewards = null
var journal_open := false
var _root: Control = null
var _list: VBoxContainer = null
var _filter := "active"


func _ready() -> void:
	layer = 62
	process_mode = Node.PROCESS_MODE_ALWAYS
	add_to_group("kiln_mod_readers")
	reload()
	_register_commands.call_deferred()


## What KilnQuests keeps between sessions: every started quest. For a game's own save system.
func get_state() -> Dictionary:
	return {"records": records.duplicate(true)}


## Puts back what [method get_state] returned ({} empties it, as for a new game).
func set_state(state: Dictionary) -> void:
	records = state.get("records", {}).duplicate(true)
	_refresh()


func _load_rewards() -> void:
	var path := str(ProjectSettings.get_setting("kiln/quests/rewards", ""))
	if path != "" and ResourceLoader.exists(path):
		var loaded: Variant = load(path)
		if loaded is Script:
			loaded = loaded.new()
		if loaded is KilnQuestRewards:
			rewards = loaded
	if rewards == null:
		rewards = KilnQuestRewards.new()


func _register_commands() -> void:
	_load_rewards()
	var save := _save()
	if save != null:
		save.register("quests", get_state, set_state)
	var events := get_node_or_null("/root/KilnEvents")
	if events == null:
		return
	events.register_command("quest", func(c: Dictionary) -> void: run_command(c))


## Re-reads kiln/quests.json (and mods).
func reload() -> void:
	quests.clear()
	var parsed: Variant = null
	if FileAccess.file_exists(DATA_PATH):
		parsed = JSON.parse_string(FileAccess.get_file_as_string(DATA_PATH))
	var mods := get_node_or_null("/root/KilnMods")
	if mods != null:
		parsed = mods.merged("quests", parsed)
	if parsed is Dictionary:
		for key in parsed:
			quests[str(key)] = parsed[key]


func _save() -> Node:
	return get_node_or_null("/root/KilnSave")


func _t(text: String) -> String:
	return tr(text)


func _all() -> Dictionary:
	return records


## The saved record of a quest ([code]state[/code], finished [code]steps[/code]).
func record(id: String) -> Dictionary:
	return _all().get(id, {})


## "active", "done", "failed", or an empty string before it starts.
func state_of(id: String) -> String:
	return str(record(id).get("state", ""))


## True while the quest is running.
func is_active(id: String) -> bool:
	return state_of(id) == "active"


## True once it was completed.
func is_done(id: String) -> bool:
	return state_of(id) == "done"


## The quest's steps from quests.json.
func steps_of(id: String) -> Array:
	return quests.get(id, {}).get("steps", [])


## The ids of the steps already finished.
func finished_steps(id: String) -> Array:
	return record(id).get("steps", [])


## The first unfinished step, or an empty Dictionary.
func current_step(id: String) -> Dictionary:
	var done := finished_steps(id)
	for step in steps_of(id):
		if not done.has(str(step["id"])):
			return step
	return {}


## Active quests that point at [param map] (a scene path or its file name without extension):
## [{"quest", "spawn", "text"}]. A step's own "map"/"marker" wins over the quest's.
func markers_for(map: String) -> Array:
	var out := []
	for id in list("active"):
		var step := current_step(id)
		var q: Dictionary = quests.get(id, {})
		var where := str(step.get("map", q.get("map", "")))
		if where == "" or (where != map and where != map.get_file().get_basename()):
			continue
		out.append({"quest": id, "spawn": str(step.get("marker", q.get("marker", ""))), "text": _t(str(step.get("text", q.get("title", id))))})
	return out


func _write(id: String, rec: Dictionary) -> void:
	records[id] = rec


## Quest ids in a state ("active", "done", "failed"), or every started quest when [param state] is empty.
func list(state: String = "") -> Array:
	var out: Array = []
	for id in quests:
		var st := state_of(id)
		if state == "" and st != "":
			out.append(id)
		elif state != "" and st == state:
			out.append(id)
	return out


## Begins a quest. Returns false if it is unknown or already started.
func start(id: String) -> bool:
	if not quests.has(id) or state_of(id) != "":
		return false
	_write(id, {"state": "active", "steps": []})
	started.emit(id)
	updated.emit(id)
	_refresh()
	return true


## Finishes a step (the next one when [param step_id] is empty). Finishing the last step completes the quest.
func finish_step(id: String, step_id: String = "") -> bool:
	if not is_active(id):
		return false
	var rec := record(id).duplicate(true)
	var steps: Array = rec.get("steps", [])
	var target := step_id
	if target == "":
		target = str(current_step(id).get("id", ""))
	if target == "" or steps.has(target):
		return false
	var known := false
	for step in steps_of(id):
		if str(step["id"]) == target:
			known = true
	if not known:
		return false
	steps.append(target)
	rec["steps"] = steps
	_write(id, rec)
	updated.emit(id)
	if current_step(id).is_empty():
		complete(id)
	_refresh()
	return true


## Completes the quest and pays its reward (gold, items, commands).
func complete(id: String) -> bool:
	if not is_active(id):
		return false
	var rec := record(id).duplicate(true)
	rec["state"] = "done"
	_write(id, rec)
	_pay(id)
	completed.emit(id)
	updated.emit(id)
	_refresh()
	return true


## Marks the quest as failed.
func fail(id: String) -> bool:
	if not is_active(id):
		return false
	var rec := record(id).duplicate(true)
	rec["state"] = "failed"
	_write(id, rec)
	failed.emit(id)
	updated.emit(id)
	_refresh()
	return true


func _pay(id: String) -> void:
	var reward: Dictionary = quests.get(id, {}).get("reward", {})
	if reward.is_empty():
		return
	if rewards == null:
		_load_rewards()
	rewards.pay(id, reward, self)


## Runs the [code]quest[/code] event command.
func run_command(c: Dictionary) -> void:
	var id := str(c.get("id", ""))
	match str(c.get("op", "start")):
		"start":
			start(id)
		"step":
			finish_step(id, str(c.get("step", "")))
		"advance":
			finish_step(id)
		"complete":
			complete(id)
		"fail":
			fail(id)


# ---- journal window ----------------------------------------------------------------------
func _style() -> StyleBoxFlat:
	var box := StyleBoxFlat.new()
	box.bg_color = Color(0.12, 0.094, 0.086, 0.97)
	box.border_color = Color(1.0, 0.48, 0.18)
	box.set_border_width_all(2)
	box.set_corner_radius_all(10)
	box.content_margin_left = 20
	box.content_margin_right = 20
	box.content_margin_top = 16
	box.content_margin_bottom = 16
	return box


## Opens the journal window with Active, Done and Failed tabs. Await it.
func open_journal() -> void:
	if journal_open:
		return
	journal_open = true
	_root = Control.new()
	_root.name = "KilnJournal"
	_root.set_anchors_preset(Control.PRESET_FULL_RECT)
	var dim := ColorRect.new()
	dim.color = Color(0, 0, 0, 0.55)
	dim.set_anchors_preset(Control.PRESET_FULL_RECT)
	_root.add_child(dim)
	var centre := CenterContainer.new()
	centre.set_anchors_preset(Control.PRESET_FULL_RECT)
	_root.add_child(centre)
	var panel := PanelContainer.new()
	panel.custom_minimum_size = Vector2(620, 460)
	panel.add_theme_stylebox_override("panel", _style())
	centre.add_child(panel)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 8)
	panel.add_child(column)
	var heading := Label.new()
	heading.text = _t("Journal")
	heading.add_theme_font_size_override("font_size", 22)
	column.add_child(heading)
	var tabs := HBoxContainer.new()
	column.add_child(tabs)
	for mode in ["active", "done", "failed"]:
		var tab := Button.new()
		tab.name = "Tab_" + mode
		tab.text = _t({"active": "Active", "done": "Done", "failed": "Failed"}[mode])
		tab.toggle_mode = true
		tab.button_pressed = _filter == mode
		tab.pressed.connect(func() -> void:
			_filter = mode
			for other in tabs.get_children():
				other.button_pressed = other.name == "Tab_" + mode
			_refresh())
		tabs.add_child(tab)
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.custom_minimum_size = Vector2(0, 300)
	column.add_child(scroll)
	_list = VBoxContainer.new()
	_list.name = "List"
	_list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_list.add_theme_constant_override("separation", 10)
	scroll.add_child(_list)
	var close := Button.new()
	close.name = "Close"
	close.text = _t("Close")
	close.pressed.connect(close_journal)
	column.add_child(close)
	add_child(_root)
	_refresh()
	await journal_closed


## Closes the journal window.
func close_journal() -> void:
	if not journal_open:
		return
	journal_open = false
	if _root != null:
		_root.queue_free()
		_root = null
	_list = null
	journal_closed.emit()


func _unhandled_input(event: InputEvent) -> void:
	if journal_open and event.is_action_pressed("ui_cancel"):
		get_viewport().set_input_as_handled()
		close_journal()


func _refresh() -> void:
	if _list == null:
		return
	for child in _list.get_children():
		_list.remove_child(child)
		child.queue_free()
	var shown := 0
	for id in list(_filter):
		shown += 1
		var card := VBoxContainer.new()
		card.name = "Quest_" + id
		var title := Label.new()
		title.text = _t(str(quests[id].get("title", id)))
		title.add_theme_font_size_override("font_size", 18)
		card.add_child(title)
		var desc := Label.new()
		desc.text = _t(str(quests[id].get("desc", "")))
		desc.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		card.add_child(desc)
		var done := finished_steps(id)
		for step in steps_of(id):
			var line := Label.new()
			var finished := done.has(str(step["id"]))
			line.text = ("[x] " if finished else "[ ] ") + _t(str(step.get("text", step["id"])))
			line.modulate = Color(1, 1, 1, 0.5) if finished else Color.WHITE
			card.add_child(line)
		_list.add_child(card)
	if shown == 0:
		var none := Label.new()
		none.text = _t("Nothing here yet.")
		_list.add_child(none)


## Called by KilnMods after it loads mods: reads the data again with theirs merged in.
func mods_changed() -> void:
	reload()
