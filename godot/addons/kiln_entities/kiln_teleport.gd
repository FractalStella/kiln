class_name KilnTeleport
extends KilnZone
## Moves the player to `target` (usually a KilnTeleportTarget), facing the way it faces.

@export var target: NodePath


func _player_entered(b: Node3D) -> void:
	var t := get_node_or_null(target) as Node3D
	if t == null:
		push_warning("Kiln: %s has no destination" % name)
		return
	b.global_transform = Transform3D(t.global_transform.basis, t.global_position)
	if "velocity" in b:
		b.set("velocity", Vector3.ZERO)
