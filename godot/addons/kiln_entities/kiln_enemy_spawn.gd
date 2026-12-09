class_name KilnEnemySpawn
extends Marker3D
## Where an enemy appears. When activated, the hub sends kiln_event("spawn", this marker); your code makes the enemy.

## The name your game uses for the enemy.
@export var enemy := "enemy"
@export var count := 1


func kiln_activate() -> void:
	KilnEntities.of(self).kiln_event.emit("spawn", self)
