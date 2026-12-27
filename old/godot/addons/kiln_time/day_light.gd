class_name KilnDayLight
extends CanvasModulate
## Tints a 2D scene for the part of the day (the tints of KilnTime's calendar phases). Add it to a map scene.

## Seconds the colour takes to change when the part of the day changes.
@export var fade_time: float = 1.5


func _ready() -> void:
	var clock := get_node_or_null("/root/KilnTime")
	if clock == null:
		return
	color = clock.light_color()
	clock.phase_changed.connect(func(_p: String) -> void:
		if is_inside_tree():
			create_tween().tween_property(self, "color", clock.light_color(), fade_time))
