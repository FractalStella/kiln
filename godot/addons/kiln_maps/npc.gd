extends CharacterBody2D
class_name KilnNPC
## Kiln Kit: a map character that follows a route, wanders, or walks to a point around obstacles.
## Add a KilnNPC node, give it `route` (Array of Vector2 in map pixels), `mode` and `speed`.

signal arrived
signal route_finished

enum Mode { STAND, ROUTE, WANDER, FOLLOW_PATH }

@export var speed := 60.0
@export var mode: Mode = Mode.STAND
@export var loop_route := true
@export var wander_radius := 48.0
@export var wait_time := 0.6
@export var route: Array[Vector2] = []
## Where and when the character is (Clock package). Empty: always here.
@export var schedule: KilnSchedule
## This map's name as the schedule uses it (scene file name without extension).
@export var schedule_map := ""
## Optional KilnPath used when walking in or out for a schedule change (set it from code).
var walk_grid: KilnPath = null

var _entry := {}
var _scheduled := false
var _leaving := false
var _mode_before: Mode = Mode.STAND

var path: Array[Vector2] = []
var _wait := 0.0
var _index := 0
var _home := Vector2.ZERO
var _rng := RandomNumberGenerator.new()
# How long something has been in the way.
var _blocked := 0.0
# After this many seconds against a wall, a route goes on to its next point and a wanderer picks another one.
const GIVE_UP := 0.5


func _ready() -> void:
	_home = global_position
	_rng.randomize()
	if schedule != null:
		var clock := get_node_or_null("/root/KilnTime")
		if clock != null:
			clock.minute_changed.connect(func(_m: int) -> void: apply_schedule())
			apply_schedule()


## Shows the character only while KilnTime puts them on this map. A changed entry walks the character to its new spot,
## and the entry's "leave" / "enter" spawn points make them walk out of or into the map instead of popping.
func apply_schedule() -> void:
	var clock := get_node_or_null("/root/KilnTime")
	if clock == null or schedule == null:
		return
	var entry: Dictionary = clock.where(schedule)
	if _scheduled and entry == _entry:
		return
	var first := not _scheduled
	var old := _entry
	var here: bool = str(entry.get("map", "")) == schedule_map
	var was_here: bool = str(old.get("map", "")) == schedule_map
	_entry = entry
	_scheduled = true
	var goal := _spawn_point(str(entry.get("spawn", "")))
	if not first:
		if was_here and not here and visible:
			var exit := _spawn_point(str(old.get("leave", "")))
			if exit != null:
				_leaving = true
				_go(exit.global_position)
				return
		if here and not was_here:
			var door := _spawn_point(str(entry.get("enter", "")))
			if door != null:
				_leaving = false
				visible = true
				set_physics_process(true)
				global_position = door.global_position
				if goal != null:
					_home = goal.global_position
					_go(goal.global_position)
				return
		if here and was_here and goal != null and visible:
			_home = goal.global_position
			_go(goal.global_position)
			return
	_leaving = false
	_end_walk()
	visible = here
	set_physics_process(here)
	if here and goal != null:
		global_position = goal.global_position
		_home = global_position


func _spawn_point(spawn: String) -> Node2D:
	if spawn == "":
		return null
	for m in get_tree().get_nodes_in_group("kiln_spawn"):
		if str(m.get("spawn_name")) == spawn or m.name == spawn:
			return m
	return null


func _go(target: Vector2) -> void:
	if mode != Mode.FOLLOW_PATH:
		_mode_before = mode
	if walk_grid != null and walk_to(walk_grid, target):
		return
	var points: Array[Vector2] = [target]
	walk_path(points)


func _physics_process(delta: float) -> void:
	if _wait > 0.0:
		_wait -= delta
		return
	match mode:
		Mode.ROUTE:
			if route.is_empty():
				return
			if _step_to(route[_index], delta) or _gave_up():
				_index += 1
				if _index >= route.size():
					if loop_route:
						_index = 0
					else:
						mode = Mode.STAND
						route_finished.emit()
				_wait = wait_time
		Mode.WANDER:
			if path.is_empty():
				path = [_home + Vector2(_rng.randf_range(-wander_radius, wander_radius), _rng.randf_range(-wander_radius, wander_radius))]
			if _step_to(path[0], delta) or _gave_up():
				path.pop_front()
				_wait = wait_time
		Mode.FOLLOW_PATH:
			if path.is_empty():
				_end_walk()
				if _leaving:
					_leaving = false
					visible = false
					set_physics_process(false)
				arrived.emit()
				return
			if _step_to(path[0], delta):
				path.pop_front()


## Moves toward `target`; returns true when reached.
func _step_to(target: Vector2, delta: float) -> bool:
	var to := target - global_position
	var dist := to.length()
	var step := speed * delta
	if dist <= step:
		global_position = target
		velocity = Vector2.ZERO
		_blocked = 0.0
		return true
	velocity = to / dist * speed
	move_and_slide()
	# Sliding along a wall towards the target still counts as getting on.
	_blocked = _blocked + delta if dist - global_position.distance_to(target) < step * 0.1 else 0.0
	return false


func _gave_up() -> bool:
	if _blocked < GIVE_UP:
		return false
	_blocked = 0.0
	return true


# Forgets the path and goes back to what the character did before walking it.
func _end_walk() -> void:
	path.clear()
	if mode == Mode.FOLLOW_PATH:
		mode = _mode_before
		_mode_before = Mode.STAND


## Walks to `target` along a path made with KilnPath (or any list of points).
func walk_path(points: Array[Vector2]) -> void:
	path = points.duplicate()
	mode = Mode.FOLLOW_PATH


## Walks to `target` around blocked cells of `grid` (a KilnPath).
func walk_to(grid: KilnPath, target: Vector2) -> bool:
	var pts := grid.find(global_position, target)
	if pts.is_empty():
		return false
	walk_path(pts)
	return true
