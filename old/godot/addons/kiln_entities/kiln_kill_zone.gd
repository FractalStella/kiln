class_name KilnKillZone
extends KilnZone
## The player who enters goes back to the last checkpoint, or to the start.


func _player_entered(b: Node3D) -> void:
	hub().respawn(b)
