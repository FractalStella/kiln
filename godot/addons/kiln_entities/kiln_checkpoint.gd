class_name KilnCheckpoint
extends KilnZone
## Touching it makes this the place the player comes back to after a kill zone.


func _player_entered(_b: Node3D) -> void:
	hub().set_checkpoint(global_position, self)
