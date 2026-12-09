class_name KilnClockLabel
extends Label
## Shows KilnTime's clock line (weekday, time, part of the day, holiday) and keeps it current. Place and style it anywhere.


func _ready() -> void:
	var clock := get_node_or_null("/root/KilnTime")
	if clock == null:
		return
	clock.minute_changed.connect(func(_m: int) -> void: text = clock.clock_line())
	text = clock.clock_line()


func _notification(what: int) -> void:
	var clock := get_node_or_null("/root/KilnTime") if is_inside_tree() else null
	if what == NOTIFICATION_TRANSLATION_CHANGED and clock != null:
		text = clock.clock_line()
