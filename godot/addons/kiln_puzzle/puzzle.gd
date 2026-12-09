extends CanvasLayer

signal started(id: String)
signal moved(result: Dictionary)
signal finished(id: String, result: String)

const DATA_PATH := "res://kiln/puzzles.json"
const BOARD := preload("res://addons/kiln_puzzle/puzzle_board.gd")
const MARKS := ["●", "▲", "■", "◆", "★", "✚", "♥", "♣"]
const TINTS := ["#e8553d", "#4fa3e3", "#6fbf5a", "#f2c14e", "#b57edc", "#f08a3c", "#e86fa0", "#59c7bd"]

var puzzles := {}
var board: BOARD = null
var current_id := ""
var auto := false
var step_delay := 0.18
var _root: Control = null
var _grid: GridContainer = null
var _status: Label = null
var _picked := -1
var _animating := false
var _open := false


func _ready() -> void:
	layer = 61
	process_mode = Node.PROCESS_MODE_ALWAYS
	reload()
	_register_commands.call_deferred()


func _register_commands() -> void:
	var events := get_node_or_null("/root/KilnEvents")
	if events != null:
		events.register_command("puzzle", func(c: Dictionary) -> void: await run_command(c))


## Re-reads the puzzle data.
func reload() -> void:
	puzzles = {}
	var parsed: Variant = null
	if FileAccess.file_exists(DATA_PATH):
		parsed = JSON.parse_string(FileAccess.get_file_as_string(DATA_PATH))
	var mods := get_node_or_null("/root/KilnMods")
	if mods != null:
		parsed = mods.merged("puzzles", parsed)
	if parsed is Dictionary:
		puzzles = parsed


func _save() -> Node:
	return get_node_or_null("/root/KilnSave")


func _headless() -> bool:
	var ui := get_node_or_null("/root/KilnNarration")
	return ui != null and ui.test_mode


## Starts the puzzle [param id]; [param overrides] change its settings.
func start(id: String, overrides: Dictionary = {}, seed_value: int = 0) -> BOARD:
	var config: Dictionary = (puzzles.get(id, {}) as Dictionary).duplicate(true)
	config.merge(overrides, true)
	current_id = id
	board = BOARD.new()
	board.setup(config, seed_value)
	_picked = -1
	started.emit(id)
	return board


## Swaps two cells as the player's move.
func play(a: int, b: int) -> Dictionary:
	if board == null:
		return {"ok": false, "steps": [], "points": 0}
	var result := board.swap(a, b)
	if result["ok"]:
		moved.emit(result)
	return result


## The best score kept for the puzzle.
func best(id: String) -> int:
	var s := _save()
	return int(s.get_flag("puzzle_best:" + id, 0)) if s != null else 0


func _record(result: String) -> void:
	var s := _save()
	if s == null or board == null:
		return
	s.set_var("puzzle_result", result)
	s.set_var("puzzle_score", board.score)
	if board.score > best(current_id):
		s.set_flag("puzzle_best:" + current_id, board.score)


## Ends the puzzle with "win", "lose" or "quit".
func end(result: String) -> void:
	_record(result)
	_open = false
	_close()
	finished.emit(current_id, result)


## Starts the puzzle in its window and waits for the result.
func run(id: String) -> String:
	if not puzzles.has(id):
		push_warning("KilnPuzzle: no puzzle called '%s' in kiln/puzzles.json" % id)
		return "quit"
	start(id)
	if auto or _headless():
		var guard := 0
		while not board.finished() and guard < 10000:
			guard += 1
			var move := board.hint()
			if move.is_empty():
				break
			play(move[0], move[1])
		var outcome := "win" if board.state() == "won" else "lose"
		end(outcome)
		return outcome
	_open = true
	_build()
	_draw_board(board.cells)
	var reply: Array = await finished
	return str(reply[1])


## Runs the puzzle event command.
func run_command(c: Dictionary) -> void:
	var id := str(c.get("id", ""))
	var outcome := await run(id)
	var config: Dictionary = puzzles.get(id, {})
	var key := "on_" + outcome
	var list: Array = c.get(key, config.get(outcome, []))
	var events := get_node_or_null("/root/KilnEvents")
	if events != null and not list.is_empty():
		await events.run(list, "puzzle")


func _close() -> void:
	if _root != null:
		_root.queue_free()
		_root = null


func _build() -> void:
	_close()
	_root = ColorRect.new()
	_root.color = Color(0.05, 0.04, 0.04, 0.96)
	_root.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(_root)
	var column := VBoxContainer.new()
	column.set_anchors_preset(Control.PRESET_FULL_RECT)
	column.offset_left = 20
	column.offset_top = 16
	column.offset_right = -20
	column.offset_bottom = -16
	column.add_theme_constant_override("separation", 10)
	_root.add_child(column)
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
			end("quit"))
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
		cell.add_theme_font_size_override("font_size", int(side * 0.5))
		var at := i
		cell.pressed.connect(func() -> void: press(at))
		_grid.add_child(cell)


func _draw_board(cells: Array) -> void:
	if _grid == null or board == null:
		return
	for i in range(mini(cells.size(), _grid.get_child_count())):
		var cell: Button = _grid.get_child(i)
		var v := int(cells[i])
		cell.disabled = v == BOARD.WALL
		cell.tooltip_text = "Blocked square" if v == BOARD.WALL else ""
		cell.text = MARKS[v] if v >= 0 else ""
		var tint := Color.html(TINTS[v]) if v >= 0 else Color.WHITE
		for state_name in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color"]:
			cell.add_theme_color_override(state_name, tint)
		cell.modulate = Color(1.6, 1.6, 1.6) if i == _picked else Color.WHITE
	_status.text = "Score %d / %d    Moves %d" % [board.score, board.target, board.moves_left] if board.target > 0 else "Score %d    Moves %d" % [board.score, board.moves_left]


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
	var result := play(from, index)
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
	if _open and (board.finished() or board.state() == "stuck"):
		end("win" if board.state() == "won" else "lose")
