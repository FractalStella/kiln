class_name KilnMover
extends Node3D
## Base of the Kiln movers: moves `model` (a node in the level) by `move`, a world offset in metres.

@export var model: NodePath
@export var move := Vector3.ZERO
## Metres per second.
@export var speed := 2.0
## Size of the model, used to know when the player is near.
@export var size := Vector3(1, 1, 1)

var _node: Node3D
var _home := Vector3.ZERO
var _away := Vector3.ZERO


func _ready() -> void:
	_node = get_node_or_null(model) as Node3D
	if _node == null:
		push_warning("Kiln: %s has no model to move" % name)
		return
	_home = _node.position
	var parent := _node.get_parent() as Node3D
	_away = _home + (parent.global_transform.basis.inverse() * move if parent != null else move)


func hub() -> KilnEntities:
	return KilnEntities.of(self)


## Moves the model to `to` (home or away); returns the tween to await.
func _go(to: Vector3, physics := false) -> Tween:
	var tw := create_tween()
	if physics:
		tw.set_process_mode(Tween.TWEEN_PROCESS_PHYSICS)
	tw.tween_property(_node, "position", to, _node.position.distance_to(to) / maxf(speed, 0.01))
	return tw
