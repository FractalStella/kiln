class_name KilnWindow
extends Control
## Kiln Kit: a window over the game: a dimmed screen, a panel in the middle, a title and Close. Put yours in [member
## column] and finish with [method add_close]. It only says that the player wants to leave ([signal closed], also for
## Esc and the gamepad's back button): whoever opened it takes it away.

signal closed

## The window's rows, from top to bottom.
var column := VBoxContainer.new()
## The row of the title, for what stands beside it.
var head := HBoxContainer.new()
var heading := Label.new()


## Without [param style] the panel looks as the game's theme says.
func _init(title: String = "", least_size: Vector2 = Vector2.ZERO, style: StyleBox = null) -> void:
	set_anchors_preset(Control.PRESET_FULL_RECT)
	var dim := ColorRect.new()
	dim.color = Color(0, 0, 0, 0.55)
	dim.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(dim)
	var centre := CenterContainer.new()
	centre.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(centre)
	var panel := PanelContainer.new()
	panel.custom_minimum_size = least_size
	if style != null:
		panel.add_theme_stylebox_override("panel", style)
	centre.add_child(panel)
	column.add_theme_constant_override("separation", 8)
	panel.add_child(column)
	column.add_child(head)
	heading.name = "Title"
	heading.add_theme_font_size_override("font_size", 22)
	heading.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(heading)
	set_title(title)


## An empty title takes no room.
func set_title(title: String) -> void:
	heading.text = title
	head.visible = title != ""


## The look of Kiln's own windows.
static func look(border: Color = Color(1.0, 0.48, 0.18)) -> StyleBoxFlat:
	var box := StyleBoxFlat.new()
	box.bg_color = Color(0.12, 0.094, 0.086, 0.97)
	box.border_color = border
	box.set_border_width_all(2)
	box.set_corner_radius_all(10)
	box.content_margin_left = 20
	box.content_margin_right = 20
	box.content_margin_top = 16
	box.content_margin_bottom = 16
	return box


## Adds [param content] in a part that scrolls and takes the room that is left.
func add_scroll(content: Control, least_height: float = 0.0) -> void:
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.custom_minimum_size = Vector2(0, least_height)
	content.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(content)
	column.add_child(scroll)


## Adds the Close button, under the rest or in [param row].
func add_close(row: Container = null) -> Button:
	var close := Button.new()
	close.name = "Close"
	close.text = "Close"
	close.pressed.connect(func() -> void: closed.emit())
	(row if row != null else column).add_child(close)
	return close


func _unhandled_input(event: InputEvent) -> void:
	if is_visible_in_tree() and event.is_action_pressed("ui_cancel"):
		get_viewport().set_input_as_handled()
		closed.emit()
