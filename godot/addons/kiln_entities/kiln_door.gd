class_name KilnDoor
extends KilnMover
## Slides open by `move` when the player comes near (`auto`) or when something activates it.

## Seconds before it closes again; -1 stays open.
@export var wait := 3.0
@export var auto := true

var _open := false


func _ready() -> void:
	super()
	if _node == null or not auto:
		return
	var near := Area3D.new()
	var s := CollisionShape3D.new()
	var b := BoxShape3D.new()
	b.size = size + Vector3(3, 0.5, 3)
	s.shape = b
	near.add_child(s)
	add_child(near)
	near.body_entered.connect(func(body: Node3D) -> void:
		if KilnEntities.is_player(body):
			_set_open(true))


func kiln_activate() -> void:
	_set_open(not _open)


func _set_open(open: bool) -> void:
	if _node == null or _open == open:
		return
	_open = open
	var tw := _go(_away if open else _home)
	if open and wait >= 0.0:
		await tw.finished
		await get_tree().create_timer(wait).timeout
		_set_open(false)
