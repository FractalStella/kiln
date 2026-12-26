class_name KilnMatchThreeView
extends Control
## Kiln Kit: the match-three screen: the board, score and moves, Hint and Give up. KilnMatchThree shows its own over
## the game; to use yours, put a KilnMatchThreeView in a scene (restyle or extend it) and set KilnMatchThree.view to it.

const MARKS := ["disc", "triangle", "square", "diamond", "star", "cross", "heart", "club"]
const TINTS := ["#e8553d", "#4fa3e3", "#6fbf5a", "#f2c14e", "#b57edc", "#f08a3c", "#e86fa0", "#59c7bd"]

## Seconds between the steps of a cascade.
@export var step_delay := 0.18

var board: KilnMatchThreeBoard = null
var _grid: GridContainer = null
var _status: Label = null
var _picked := -1
var _animating := false


func _game() -> Node:
	return get_node_or_null("/root/KilnMatchThree")


func _ready() -> void:
	# One that was not given a size (added from code) fills the screen.
	set_anchors_preset(Control.PRESET_FULL_RECT, size == Vector2.ZERO)


## Makes the screen for [param shown] (KilnMatchThree calls it when a board starts).
func build(shown: KilnMatchThreeBoard) -> void:
	board = shown
	_picked = -1
	for child in get_children():
		remove_child(child)
		child.queue_free()
	var back := ColorRect.new()
	back.color = Color(0.05, 0.04, 0.04, 0.96)
	back.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(back)
	var column := VBoxContainer.new()
	column.set_anchors_preset(Control.PRESET_FULL_RECT)
	column.offset_left = 20
	column.offset_top = 16
	column.offset_right = -20
	column.offset_bottom = -16
	column.add_theme_constant_override("separation", 10)
	add_child(column)
	var head := HBoxContainer.new()
	column.add_child(head)
	_status = Label.new()
	_status.name = "Status"
	_status.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_status.clip_text = true
	head.add_child(_status)
	var tip := Button.new()
	tip.name = "Hint"
	tip.text = "Hint"
	tip.pressed.connect(_show_hint)
	head.add_child(tip)
	var leave := Button.new()
	leave.name = "GiveUp"
	leave.text = "Give up"
	leave.pressed.connect(func() -> void:
		if not _animating:
			_game().end("quit"))
	head.add_child(leave)
	var middle := CenterContainer.new()
	middle.size_flags_vertical = Control.SIZE_EXPAND_FILL
	column.add_child(middle)
	_grid = GridContainer.new()
	_grid.columns = board.width
	middle.add_child(_grid)
	var room: Vector2 = get_viewport().get_visible_rect().size
	var side := clampf(minf((room.x - 60.0) / board.width, (room.y - 120.0) / board.height) - 4.0, 24.0, 72.0)
	for i in range(board.cells.size()):
		var cell := Button.new()
		cell.name = "Cell%d" % i
		cell.custom_minimum_size = Vector2(side, side)
		cell.icon_alignment = HORIZONTAL_ALIGNMENT_CENTER
		var at := i
		cell.pressed.connect(func() -> void: press(at))
		_grid.add_child(cell)
	_draw_board(board.cells)


func _draw_board(cells: Array) -> void:
	if _grid == null or board == null:
		return
	for i in range(mini(cells.size(), _grid.get_child_count())):
		var cell: Button = _grid.get_child(i)
		var v := int(cells[i])
		cell.disabled = v == KilnMatchThreeBoard.WALL
		cell.tooltip_text = "Blocked square" if v == KilnMatchThreeBoard.WALL else ""
		cell.icon = KilnSign.picture(MARKS[v], int(cell.custom_minimum_size.x * 0.5)) if v >= 0 else null
		var tint := Color.html(TINTS[v]) if v >= 0 else Color.WHITE
		for state_name in ["icon_normal_color", "icon_hover_color", "icon_pressed_color", "icon_focus_color"]:
			cell.add_theme_color_override(state_name, tint)
		cell.modulate = Color(1.6, 1.6, 1.6) if i == _picked else Color.WHITE
	_status.text = tr("Score %d / %d    Moves %d") % [board.score, board.target, board.moves_left] if board.target > 0 else tr("Score %d    Moves %d") % [board.score, board.moves_left]


func _show_hint() -> void:
	if _animating or board == null:
		return
	var move := board.hint()
	if move.is_empty():
		return
	_picked = move[0]
	_draw_board(board.cells)
	(_grid.get_child(move[1]) as Button).grab_focus()


## Presses a cell (selects it, or swaps with the selected one).
func press(index: int) -> void:
	if _animating or board == null:
		return
	if _picked < 0 or not board.adjacent(_picked, index):
		_picked = index if _picked != index else -1
		_draw_board(board.cells)
		return
	var from := _picked
	_picked = -1
	var result: Dictionary = _game().play(from, index)
	if not result["ok"]:
		_draw_board(board.cells)
		return
	_animating = true
	for step in result["steps"]:
		_draw_board(step["holes"])
		await get_tree().create_timer(step_delay).timeout
		_draw_board(step["cells"])
		await get_tree().create_timer(step_delay).timeout
	_animating = false
	_draw_board(board.cells)
	if board.finished() or board.state() == "stuck":
		_game().end("win" if board.state() == "won" else "lose")
