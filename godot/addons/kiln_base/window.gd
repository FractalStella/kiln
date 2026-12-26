class_name KilnWindow
extends Control
## Kiln Kit: a window over the game: a dimmed screen, a panel in the middle, a title and Close. Put yours in [member
## column] and finish with [method add_close]. It only says that the player wants to leave ([signal closed], also for
## Esc and the gamepad's back button): whoever opened it takes it away. It never grows past the game's window, and gives
## the keyboard back to what had it.

signal closed

## The window's rows, from top to bottom.
var column := VBoxContainer.new()
## The row of the title, for what stands beside it.
var head := HBoxContainer.new()
var heading := Label.new()

## The part of the game's window it may take.
const ROOM := 0.94
var _least: Vector2
var _panel := PanelContainer.new()
var _scroll: ScrollContainer = null
var _content: Control = null
var _least_scroll := 0.0
var _whole := false
var _had_focus: Control = null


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
	_least = least_size
	_panel.custom_minimum_size = least_size
	if style != null:
		_panel.add_theme_stylebox_override("panel", style)
	centre.add_child(_panel)
	column.add_theme_constant_override("separation", 8)
	_panel.add_child(column)
	column.add_child(head)
	heading.name = "Title"
	heading.add_theme_font_size_override("font_size", 22)
	heading.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(heading)
	set_title(title)
	resized.connect(_fit)


func _enter_tree() -> void:
	if _had_focus == null:
		_had_focus = get_viewport().gui_get_focus_owner()


## Stands in for [param before], the same window opened earlier: that one goes, and this one gives the keyboard back to
## what had it before both.
func take_over(before: KilnWindow) -> void:
	_had_focus = before._had_focus if is_instance_valid(before._had_focus) else null
	before._had_focus = null
	before.queue_free()


func _exit_tree() -> void:
	if is_instance_valid(_had_focus) and _had_focus.is_inside_tree() and _had_focus.is_visible_in_tree():
		_had_focus.grab_focus.call_deferred()


# Smaller than asked for on a game window that has no room for it.
func _fit() -> void:
	var room := size * ROOM
	_panel.custom_minimum_size = _least.min(room)
	if _scroll == null:
		return
	var around := _panel.get_combined_minimum_size().y - _scroll.get_combined_minimum_size().y if _whole else 0.0
	var wanted := _content.get_combined_minimum_size()
	if _whole:
		var bar := _scroll.get_v_scroll_bar().get_combined_minimum_size().x
		_scroll.custom_minimum_size = Vector2(minf(wanted.x + bar, room.x - 2.0 * bar), clampf(wanted.y, 0.0, maxf(room.y - around, 0.0)))
	else:
		_scroll.custom_minimum_size.y = minf(_least_scroll, room.y * 0.5)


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


## Adds [param content] in a part that scrolls and takes the room that is left. With [param whole] the window is as tall
## as the content, and it scrolls only when the game's window is too low.
func add_scroll(content: Control, least_height: float = 0.0, whole: bool = false) -> void:
	_scroll = ScrollContainer.new()
	_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_scroll.follow_focus = true
	_scroll.custom_minimum_size = Vector2(0, least_height)
	_content = content
	_least_scroll = least_height
	_whole = whole
	content.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_scroll.add_child(content)
	column.add_child(_scroll)
	content.minimum_size_changed.connect(_fit)


## Shows the end of what [method add_scroll] was given, once its rows have their heights.
func scroll_to_end() -> void:
	await get_tree().process_frame
	await get_tree().process_frame
	if _scroll != null:
		_scroll.scroll_vertical = int(_scroll.get_v_scroll_bar().max_value)


## Adds the Close button, under the rest or in [param row].
func add_close(row: Container = null) -> Button:
	var close := Button.new()
	close.name = "Close"
	close.text = "Close"
	close.pressed.connect(func() -> void: closed.emit())
	(row if row != null else column).add_child(close)
	return close


## Makes [param button] also hear Esc and the gamepad's back button, and gives it the keyboard. For the way out of a full
## screen that is not a KilnWindow.
static func make_way_out(button: Button) -> void:
	var cancel := InputEventAction.new()
	cancel.action = "ui_cancel"
	cancel.pressed = true
	button.shortcut = Shortcut.new()
	button.shortcut.events = [cancel]
	button.shortcut_in_tooltip = false
	button.grab_focus.call_deferred()


# Not _unhandled_input, which the game's own scene hears first: Esc would open its pause menu under this window.
func _input(event: InputEvent) -> void:
	if is_visible_in_tree() and event.is_action_pressed("ui_cancel"):
		get_viewport().set_input_as_handled()
		closed.emit()
