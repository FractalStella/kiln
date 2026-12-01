class_name KilnWarp
extends Area2D
## Kiln Kit: door/stairs/map edge. Walk in (or press ui_accept when "require_action" is on) to go to another map.

@export_file("*.tscn") var target_scene := ""
@export var target_spawn := "start"
@export var require_action := false
@export var fade_time := 0.3

var _inside := false


func _ready() -> void:
	collision_layer = 4
	collision_mask = 2
	body_entered.connect(_on_enter)
	body_exited.connect(func(b: Node) -> void: if b.is_in_group("kiln_player"): _inside = false)


func _on_enter(body: Node) -> void:
	if not body.is_in_group("kiln_player"):
		return
	_inside = true
	if not require_action:
		go()


func _process(_delta: float) -> void:
	if require_action and _inside and Input.is_action_just_pressed("ui_accept"):
		go()


## Moves the player to the target map and spawn point.
func go() -> void:
	var maps := get_node_or_null("/root/KilnMaps")
	if maps != null and target_scene != "":
		maps.go(target_scene, target_spawn, fade_time)
