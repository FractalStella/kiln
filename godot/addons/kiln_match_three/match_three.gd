extends Node
## Kiln Kit: match-three boards as a minigame. Autoload name: KilnMatchThree. Boards: res://kiln/match_three.tres
## (a KilnMatchThreeLevels resource). await run("gems") shows the board and returns "win", "lose" or "quit".
## Best scores are this package's own state; Project Settings > kiln/match_three/scope keeps them for the player
## ("player", default, in user://match_three.json) or per save slot ("save", through the Save package).

signal started(id: String)
signal moved(result: Dictionary)
## Sent when a board ends, with "win", "lose" or "quit" and the score.
signal finished(id: String, result: String, score: int)

const FILE := "res://kiln/match_three.tres"
const PLAYER_FILE := "user://match_three.json"

## {id: settings Dictionary}
var levels := {}
var board: KilnMatchThreeBoard = null
var current_id := ""
## Plays boards by itself (for tests and demos).
var auto := false
## The screen that shows boards. Set it to your own KilnMatchThreeView; when empty one is made over the game.
var view: KilnMatchThreeView = null
## "player" or "save", from Project Settings > kiln/match_three/scope.
var scope := "player"
## Best score per board.
var best_scores := {}
var _layer: CanvasLayer = null


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	add_to_group("kiln_mod_readers")
	reload()
	scope = str(ProjectSettings.get_setting("kiln/match_three/scope", "player"))
	if scope == "save":
		_register.call_deferred()
	elif FileAccess.file_exists(PLAYER_FILE):
		var kept: Variant = JSON.parse_string(FileAccess.get_file_as_string(PLAYER_FILE))
		if kept is Dictionary:
			set_state(kept)
	_register_command.call_deferred()


func _register() -> void:
	var save := get_node_or_null("/root/KilnSave")
	if save != null:
		save.register("match_three", get_state, set_state)


func _register_command() -> void:
	var events := get_node_or_null("/root/KilnEvents")
	if events != null:
		events.register_command("match_three", func(c: Dictionary) -> void: await run(str(c.get("id", ""))))


## Re-reads the boards (and mods' match_three.json).
func reload() -> void:
	levels = {}
	if ResourceLoader.exists(FILE):
		var book: Variant = load(FILE)
		if book is KilnMatchThreeLevels:
			for level in book.levels:
				if level != null:
					levels[level.id] = level.to_config()
	var mods := get_node_or_null("/root/KilnMods")
	if mods != null:
		var extra: Variant = mods.merged("match_three", {}, _levels_data)
		if extra is Dictionary:
			levels.merge(extra, true)


func get_state() -> Dictionary:
	return {"best": best_scores.duplicate()}


func set_state(state: Dictionary) -> void:
	best_scores = state.get("best", {}).duplicate()


func _changed() -> void:
	if scope == "save":
		return
	# Written to a spare file first so a crash mid-write cannot wipe the best scores.
	var f := FileAccess.open(PLAYER_FILE + ".tmp", FileAccess.WRITE)
	if f == null:
		return
	f.store_string(JSON.stringify(get_state()))
	f.close()
	DirAccess.rename_absolute(PLAYER_FILE + ".tmp", PLAYER_FILE)


## Starts board [param id] without a screen; [param overrides] change its settings. Returns the board.
func start(id: String, overrides: Dictionary = {}, seed_value: int = 0) -> KilnMatchThreeBoard:
	var config: Dictionary = (levels.get(id, {}) as Dictionary).duplicate(true)
	config.merge(overrides, true)
	current_id = id
	board = KilnMatchThreeBoard.new()
	board.setup(config, seed_value)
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


## The best score kept for board [param id].
func best(id: String) -> int:
	return int(best_scores.get(id, 0))


## Ends the board with "win", "lose" or "quit".
func end(result: String) -> void:
	var score := board.score if board != null else 0
	if result != "quit" and score > best(current_id):
		best_scores[current_id] = score
		_changed()
	_close_view()
	finished.emit(current_id, result, score)


## Starts board [param id] on screen and waits for the result: "win", "lose" or "quit".
func run(id: String) -> String:
	if not levels.has(id):
		push_warning("KilnMatchThree: no board called '%s' in %s" % [id, FILE])
		return "quit"
	start(id)
	if auto:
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
	_open_view()
	var reply: Array = await finished
	return str(reply[1])


func _open_view() -> void:
	if view == null or not is_instance_valid(view):
		_layer = CanvasLayer.new()
		_layer.layer = 61
		add_child(_layer)
		view = KilnMatchThreeView.new()
		_layer.add_child(view)
	view.show()
	view.build(board)


func _close_view() -> void:
	if view == null or not is_instance_valid(view):
		return
	if _layer != null:
		_layer.queue_free()
		_layer = null
		view = null
	else:
		view.hide()


## Called by KilnMods after it loads mods: reads the data again with theirs merged in.
func mods_changed() -> void:
	reload()


func _levels_data(r: Resource) -> Variant:
	if not (r is KilnMatchThreeLevels):
		return null
	var out := {}
	for level in r.levels:
		if level != null:
			out[level.id] = level.to_config()
	return out
