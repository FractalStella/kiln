class_name KilnGallery
extends Control
## Kiln Kit: the gallery / replay room, generated from the ledger. Add it to any scene; it fills itself.
## Locked moments show a dark card, unlocked ones replay when clicked.

signal replay_requested(id: String)
signal closed

@export var columns := 4
@export var title_text := "Gallery"


func _hub_t(text: String) -> String:
	var i18n := get_node_or_null("/root/KilnI18n")
	return i18n.t(text) if i18n != null else text


var _grid: GridContainer
var _filter: OptionButton
var _count: Label


func _ready() -> void:
	set_anchors_preset(Control.PRESET_FULL_RECT)
	var col := VBoxContainer.new()
	col.set_anchors_preset(Control.PRESET_FULL_RECT)
	col.offset_left = 24
	col.offset_top = 24
	col.offset_right = -24
	col.offset_bottom = -24
	add_child(col)
	var head := HBoxContainer.new()
	col.add_child(head)
	var title := Label.new()
	title.text = _hub_t(title_text)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(title)
	_count = Label.new()
	head.add_child(_count)
	_filter = OptionButton.new()
	_filter.item_selected.connect(func(_i: int) -> void: refresh())
	head.add_child(_filter)
	var back := Button.new()
	back.text = "Back"
	back.pressed.connect(func() -> void: closed.emit())
	head.add_child(back)
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	col.add_child(scroll)
	_grid = GridContainer.new()
	_grid.columns = columns
	_grid.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(_grid)
	_filter.add_item("All")
	var tags := {}
	var hub := get_node_or_null("/root/KilnHub")
	if hub != null:
		for id in hub.visible_ids():
			for t in hub.moments[id].get("tags", []):
				tags[t] = true
	for t in tags:
		_filter.add_item(str(t))
	refresh()


func refresh() -> void:
	for c in _grid.get_children():
		c.queue_free()
	var hub := get_node_or_null("/root/KilnHub")
	if hub == null:
		return
	var tag := "" if _filter.selected <= 0 else _filter.get_item_text(_filter.selected)
	var shown := 0
	for id in hub.visible_ids():
		var m: Dictionary = hub.moments[id]
		if tag != "" and not (m.get("tags", []) as Array).has(tag):
			continue
		shown += 1
		var open: bool = hub.is_unlocked(id)
		var b := Button.new()
		b.custom_minimum_size = Vector2(200, 130)
		b.text = _hub_t(str(m.get("title", id))) if open else "???"
		b.disabled = not open
		var thumb := str(m.get("thumb", ""))
		if open and thumb != "" and ResourceLoader.exists(thumb):
			b.icon = load(thumb)
			b.expand_icon = true
			b.icon_alignment = HORIZONTAL_ALIGNMENT_CENTER
			b.vertical_icon_alignment = VERTICAL_ALIGNMENT_TOP
		b.pressed.connect(func() -> void:
			replay_requested.emit(id)
			hub.play_moment(id))
		_grid.add_child(b)
	_count.text = "%d%% unlocked   " % int(round(hub.completion() * 100.0))
