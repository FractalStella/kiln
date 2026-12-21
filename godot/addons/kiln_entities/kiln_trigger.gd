class_name KilnTrigger
extends KilnZone
## When the player walks in: sends `event` and activates its targets. Activating it does the same.

@export var targets: Array[NodePath] = []
## Sent as kiln_event(event) on the hub; empty sends nothing.
@export var event := ""
@export var once := true
## Seconds to wait before it goes off.
@export var delay := 0.0

var _fired := false


func _player_entered(_b: Node3D) -> void:
	if _fired and once:
		return
	_fired = true
	if delay > 0.0:
		await get_tree().create_timer(delay).timeout
	if event != "":
		hub().kiln_event.emit(event, self)
	hub().fire(targets, self)


func kiln_activate() -> void:
	hub().fire(targets, self)
