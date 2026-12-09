class_name KilnButton
extends KilnMover
## The player presses the "kiln_interact" action (E unless the game maps it) near it to activate its targets.

@export var targets: Array[NodePath] = []
## Sent as kiln_event(event) on the hub; empty sends nothing.
@export var event := ""
@export var once := false
## How close the player must be, in metres, beyond the model's own size.
@export var reach := 2.5

var _fired := false


func _ready() -> void:
	super()
	if not InputMap.has_action("kiln_interact"):
		InputMap.add_action("kiln_interact")
		var e := InputEventKey.new()
		e.physical_keycode = KEY_E
		InputMap.action_add_event("kiln_interact", e)


func _unhandled_input(ev: InputEvent) -> void:
	if _node == null or not ev.is_action_pressed("kiln_interact"):
		return
	var p := hub().player()
	if p == null or _node.global_position.distance_to(p.global_position) > reach + size.length() * 0.5:
		return
	if _fired and once:
		return
	_fired = true
	if event != "":
		hub().kiln_event.emit(event, self)
	hub().fire(targets, self)
	var tw := create_tween()
	tw.tween_property(_node, "position", _home - _node.basis.z * 0.04, 0.08)
	tw.tween_property(_node, "position", _home, 0.12)


func kiln_activate() -> void:
	hub().fire(targets, self)
