class_name KilnPickup
extends KilnZone
## An item the player collects by touching it. Shows a small sphere when it has no model of its own.

@export var item := "coin"
@export var amount := 1.0
## Seconds before it comes back; 0 never.
@export var respawn := 0.0


func _ready() -> void:
	if radius <= 0.0 and size == Vector3(2, 2, 2):
		radius = 0.6
	super()
	if not get_children().any(func(c: Node) -> bool: return c is VisualInstance3D):
		var mi := MeshInstance3D.new()
		var sm := SphereMesh.new()
		sm.radius = 0.25
		sm.height = 0.5
		mi.mesh = sm
		add_child(mi)


func _player_entered(_b: Node3D) -> void:
	if not visible:
		return
	hub().picked_up.emit(item, amount)
	hub().kiln_event.emit("pickup:" + item, self)
	_show(false)
	if respawn > 0.0:
		await get_tree().create_timer(respawn).timeout
		_show(true)


## Activating a pickup brings it back.
func kiln_activate() -> void:
	_show(true)


func _show(on: bool) -> void:
	visible = on
	set_deferred("monitoring", on)
