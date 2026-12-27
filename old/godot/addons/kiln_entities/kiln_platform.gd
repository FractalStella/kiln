class_name KilnPlatform
extends KilnMover
## Moves back and forth by `move`. Activating it pauses or resumes it.

## Seconds it waits at each end.
@export var wait := 1.0
@export var starts_moving := true

var _paused := false


func _ready() -> void:
	super()
	_paused = not starts_moving
	if _node != null:
		_run()


func kiln_activate() -> void:
	_paused = not _paused


func _run() -> void:
	while is_inside_tree():
		for to in [_away, _home]:
			while _paused:
				await get_tree().physics_frame
			await _go(to, true).finished
			if wait > 0.0:
				await get_tree().create_timer(wait).timeout
