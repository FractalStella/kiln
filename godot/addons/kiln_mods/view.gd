class_name KilnModsView
extends Control
## Kiln Kit: the mods window: one switch per mod (name, version, author, signed), the problems found, Reload and
## Close (or Esc). KilnMods.open_manager() shows one over the game; to use yours, put a KilnModsView in a scene (restyle or
## extend it) and set KilnMods.view to it.

## The player presses Close, or Esc.
signal closed

const WARNING := Color("#f0b840")
const SIGNED := Color("#6fbf5a")

var _list: VBoxContainer = null
var _restart: Label = null


func _mods() -> Node:
	return get_node_or_null("/root/KilnMods")


func _ready() -> void:
	# One that was not given a size (added from code) fills the screen.
	set_anchors_preset(Control.PRESET_FULL_RECT, size == Vector2.ZERO)
	_build()
	var mods := _mods()
	if mods != null:
		mods.loaded.connect(func(_ids: Array) -> void: refresh())
	refresh()


func _build() -> void:
	var window := KilnWindow.new("Mods", Vector2(600, 420), KilnWindow.look())
	window.closed.connect(func() -> void: closed.emit())
	add_child(window)
	var column := window.column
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
	_list = VBoxContainer.new()
	_list.name = "List"
	window.add_scroll(_list, 240)
	var buttons := HBoxContainer.new()
	buttons.alignment = BoxContainer.ALIGNMENT_END
	column.add_child(buttons)
	var reload := Button.new()
	reload.name = "Reload"
	reload.text = "Reload"
	reload.pressed.connect(func() -> void:
		var mods := _mods()
		if mods != null:
			mods.apply_now())
	buttons.add_child(reload)
	window.add_close(buttons)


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
			var tick := TextureRect.new()
			tick.texture = KilnSign.picture("tick", 14)
			tick.stretch_mode = TextureRect.STRETCH_KEEP_CENTERED
			tick.modulate = SIGNED
			line.add_child(tick)
			var signed := Label.new()
			signed.text = tr("signed")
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
