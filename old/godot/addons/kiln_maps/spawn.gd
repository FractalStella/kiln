class_name KilnSpawn
extends Marker2D
## Kiln Kit: where the player appears when a warp (or a "warp" event command) names this spawn.

@export var spawn_name := "start"
@export_enum("down", "up", "left", "right") var facing := "down"


func _ready() -> void:
	add_to_group("kiln_spawn")
