extends CharacterBody3D
## Kiln's test player (Run in Godot). Replace it with your own; Kiln rewrites this file on every Run.
@export var speed := 4.8
@export var run_speed := 9.0
@export var jump := 6.2
@export var sensitivity := 0.0024
var gravity: float = ProjectSettings.get_setting("physics/3d/default_gravity", 9.8) * 2.2
@onready var cam: Camera3D = $Camera

func _ready() -> void:
	add_to_group("player")
	Input.mouse_mode = Input.MOUSE_MODE_CAPTURED
	floor_snap_length = 0.45
	floor_max_angle = deg_to_rad(50.0)

func _unhandled_input(e: InputEvent) -> void:
	if e is InputEventMouseMotion and Input.mouse_mode == Input.MOUSE_MODE_CAPTURED:
		rotate_y(-e.relative.x * sensitivity)
		cam.rotation.x = clamp(cam.rotation.x - e.relative.y * sensitivity, -1.5, 1.5)
	elif e is InputEventKey and e.pressed and e.keycode == KEY_ESCAPE:
		Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
	elif e is InputEventMouseButton and e.pressed:
		Input.mouse_mode = Input.MOUSE_MODE_CAPTURED

func _physics_process(delta: float) -> void:
	if has_meta("kiln_ladder"):
		var climb: float = get_meta("kiln_ladder")
		velocity.y = (float(Input.is_key_pressed(KEY_W)) - float(Input.is_key_pressed(KEY_S))) * climb
	elif not is_on_floor():
		velocity.y -= gravity * delta
	elif Input.is_key_pressed(KEY_SPACE):
		velocity.y = jump
	var x := float(Input.is_key_pressed(KEY_D)) - float(Input.is_key_pressed(KEY_A))
	var z := float(Input.is_key_pressed(KEY_S)) - float(Input.is_key_pressed(KEY_W))
	var dir := (transform.basis * Vector3(x, 0, z)).normalized()
	var s := run_speed if Input.is_key_pressed(KEY_SHIFT) else speed
	velocity.x = dir.x * s
	velocity.z = dir.z * s
	move_and_slide()
	if global_position.y < -200.0:
		get_tree().reload_current_scene()
