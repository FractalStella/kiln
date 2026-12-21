class_name KilnLadder
extends KilnZone
## While inside, the player carries the meta "kiln_ladder" (climb speed in m/s); the player script climbs when it is set.

@export var speed := 3.0


func _player_entered(b: Node3D) -> void:
	b.set_meta("kiln_ladder", speed)


func _player_exited(b: Node3D) -> void:
	if b.has_meta("kiln_ladder"):
		b.remove_meta("kiln_ladder")
