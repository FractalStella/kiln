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
@export var schedule_id := ""
@export var schedule_map := ""

var path: Array[Vector2] = []
var _wait := 0.0
var _index := 0
var _home := Vector2.ZERO
var _rng := RandomNumberGenerator.new()


func _ready() -> void:
	_home = global_position
	_rng.randomize()
	if schedule_id != "":
		var clock := get_node_or_null("/root/KilnTime")
		if clock != null:
			clock.minute_changed.connect(func(_m: int) -> void: apply_schedule())
			apply_schedule()


## Shows the character only while KilnTime puts them on this map, and moves them to the spawn the entry names.
func apply_schedule() -> void:
	var clock := get_node_or_null("/root/KilnTime")
	if clock == null or schedule_id == "":
		return
	var entry: Dictionary = clock.where(schedule_id)
	var here: bool = str(entry.get("map", "")) == schedule_map
	visible = here
	set_physics_process(here)
	if here and str(entry.get("spawn", "")) != "":
		for m in get_tree().get_nodes_in_group("kiln_spawn"):
			if str(m.get("spawn_name")) == str(entry["spawn"]) or m.name == str(entry["spawn"]):
				global_position = m.global_position
				_home = global_position
				break


func _physics_process(delta: float) -> void:
	if _wait > 0.0:
		_wait -= delta
		return
	match mode:
		Mode.ROUTE:
			if route.is_empty():
				return
			if _step_to(route[_index], delta):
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
			if _step_to(path[0], delta):
				path.pop_front()
				_wait = wait_time
		Mode.FOLLOW_PATH:
			if path.is_empty():
				mode = Mode.STAND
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
		return true
	velocity = to / dist * speed
	move_and_slide()
	return false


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
