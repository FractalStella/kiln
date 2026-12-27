class_name KilnRelay
extends Node3D
## When activated, activates its targets after `delay` seconds (chains, timers).

@export var targets: Array[NodePath] = []
@export var delay := 1.0


func kiln_activate() -> void:
	if delay > 0.0:
		await get_tree().create_timer(delay).timeout
	KilnEntities.of(self).fire(targets, self)
