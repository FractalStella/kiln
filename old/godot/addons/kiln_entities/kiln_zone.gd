class_name KilnZone
extends Area3D
## Base of the Kiln zones: a box (or a sphere when `radius` > 0) that reacts when the player enters.

@export var size := Vector3(2, 2, 2)
## Used instead of the box when above 0.
@export var radius := 0.0


func _ready() -> void:
	if not get_children().any(func(c: Node) -> bool: return c is CollisionShape3D):
		var s := CollisionShape3D.new()
		if radius > 0.0:
			var sp := SphereShape3D.new()
			sp.radius = radius
			s.shape = sp
		else:
			var b := BoxShape3D.new()
			b.size = size
			s.shape = b
		add_child(s)
	body_entered.connect(func(b: Node3D) -> void:
		if KilnEntities.is_player(b):
			_player_entered(b))
	body_exited.connect(func(b: Node3D) -> void:
		if KilnEntities.is_player(b):
			_player_exited(b))


func hub() -> KilnEntities:
	return KilnEntities.of(self)


## Override: the player walked in.
func _player_entered(_b: Node3D) -> void:
	pass


## Override: the player walked out.
func _player_exited(_b: Node3D) -> void:
	pass
