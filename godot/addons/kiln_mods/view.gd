class_name KilnModsView
extends Control
## Kiln Kit: the mods window: one switch per mod (name, version, author, signed), the problems found, Reload and
## Close (or Esc). KilnMods.open_manager() shows one over the game; to use yours, put a KilnModsView in a scene (restyle or
## extend it) and set KilnMods.view to it.

## Emitted when the player presses Close.
signal closed

const WARNING := Color("#f0b840")
const SIGNED := Color("#6fbf5a")

var _list: VBoxContainer = null
var _restart: Label = null


func _mods() -> Node:
	return get_node_or_null("/root/KilnMods")


func _ready() -> void:
	set_anchors_preset(Control.PRESET_FULL_RECT)
	_build()
	var mods := _mods()
	if mods != null:
		mods.loaded.connect(func(_ids: Array) -> void: refresh())
	refresh()


func _build() -> void:
	var dim := ColorRect.new()
	dim.color = Color(0, 0, 0, 0.55)
	dim.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(dim)
	var centre := CenterContainer.new()
	centre.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(centre)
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
	note.text = "Put .zip mods in the mods folder, then press Reload."
	note.tooltip_text = "Mods can run code: only keep ones you trust."
	note.mouse_filter = Control.MOUSE_FILTER_PASS
	column.add_child(note)
	_restart = Label.new()
	_restart.name = "Restart"
	_restart.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_restart.text = "A mod you switched off replaced game files: restart the game to remove them."
	_restart.modulate = WARNING
	column.add_child(_restart)
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.custom_minimum_size = Vector2(0, 240)
	column.add_child(scroll)
	_list = VBoxContainer.new()
	_list.name = "List"
	_list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(_list)
	var buttons := HBoxContainer.new()
	buttons.alignment = BoxContainer.ALIGNMENT_END
	column.add_child(buttons)
	var reload := Button.new()
	reload.name = "Reload"
	reload.text = "↻ Reload"
	reload.pressed.connect(func() -> void:
		var mods := _mods()
		if mods != null:
			mods.apply_now())
	buttons.add_child(reload)
	var close := Button.new()
	close.name = "Close"
	close.text = "Close"
	close.pressed.connect(func() -> void: closed.emit())
	buttons.add_child(close)


## Lists the mods KilnMods found again.
func refresh() -> void:
	var mods := _mods()
	if _list == null or mods == null:
		return
	_restart.visible = mods.needs_restart
	for child in _list.get_children():
		_list.remove_child(child)
		child.queue_free()
	for id in mods.found:
		var info: Dictionary = mods.found[id]
		var line := HBoxContainer.new()
		_list.add_child(line)
		var row := CheckButton.new()
		row.name = "Mod_" + id
		var text := "%s  v%s" % [info["name"], info["version"]]
		if info.has("author") and str(info["author"]) != "":
			text += "  " + tr("by %s") % str(info["author"])
		row.text = text
		row.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.button_pressed = mods.is_enabled(id)
		row.toggled.connect(func(on: bool) -> void: mods.set_enabled(id, on, true))
		line.add_child(row)
		if info.get("signed", false):
			var signed := Label.new()
			signed.text = "✔ " + tr("signed")
			signed.modulate = SIGNED
			line.add_child(signed)
	if mods.found.is_empty():
		var none := Label.new()
		none.text = "No mods found."
		_list.add_child(none)
	for problem in mods.errors:
		var bad := Label.new()
		bad.text = str(problem)
		bad.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		bad.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		bad.modulate = WARNING
		_list.add_child(bad)


func _unhandled_input(event: InputEvent) -> void:
	if is_visible_in_tree() and event.is_action_pressed("ui_cancel"):
		get_viewport().set_input_as_handled()
		closed.emit()
