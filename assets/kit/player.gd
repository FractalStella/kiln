class_name KilnPlayer
extends CharacterBody2D
## Kiln Kit: top-down player. Collides with layer 1 (walls), is seen by events/warps on layer 2.
## Move with the arrow keys or a gamepad (ui_left/right/up/down), hold ui_cancel to run.

@export var speed := 110.0
@export var run_speed := 190.0
@export var camera_follow := true
@export var camera_zoom := 2.0

var facing := "down"
var camera: Camera2D


func _ready() -> void:
	add_to_group("kiln_player")
	collision_layer = 2
	collision_mask = 1
	if camera_follow:
		camera = get_node_or_null("Camera2D") as Camera2D
		if camera == null:
			camera = Camera2D.new()
			camera.zoom = Vector2(camera_zoom, camera_zoom)
			add_child(camera)
		camera.make_current()
		fit_camera.call_deferred()


## Turns the player to look up, down, left or right.
func face(dir: String) -> void:
	facing = dir


## Sets the camera limits to the map's tiles.
func fit_camera() -> void:
	var maps := get_node_or_null("/root/KilnMaps")
	if camera == null or maps == null or get_tree().current_scene == null:
		return
	var r: Rect2 = maps.map_rect(get_tree().current_scene)
	if r.size == Vector2.ZERO:
		return
	camera.limit_left = int(r.position.x)
	camera.limit_top = int(r.position.y)
	camera.limit_right = int(r.end.x)
	camera.limit_bottom = int(r.end.y)


func _physics_process(_delta: float) -> void:
	var ev := get_node_or_null("/root/KilnEvents")
	var maps := get_node_or_null("/root/KilnMaps")
	if (ev != null and ev.running) or (maps != null and maps.busy):
		velocity = Vector2.ZERO
		return
	var dir := Input.get_vector("ui_left", "ui_right", "ui_up", "ui_down")
	velocity = dir * (run_speed if Input.is_action_pressed("ui_cancel") else speed)
	if dir != Vector2.ZERO:
		facing = ("right" if dir.x > 0 else "left") if absf(dir.x) > absf(dir.y) else ("down" if dir.y > 0 else "up")
	move_and_slide()
