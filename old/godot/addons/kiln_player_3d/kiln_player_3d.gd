class_name KilnPlayer3D
extends CharacterBody3D
## A simple first-person player: mouse look, walk, run, jump, and climbing inside a KilnLadder.
## Needs a CollisionShape3D child and a Camera3D child named "Camera".
## Moves with the actions kiln_forward, kiln_back, kiln_left, kiln_right, kiln_jump and kiln_run;
## when the game has not defined them, they are made with W, S, A, D, Space and Shift.

@export var speed := 4.8
@export var run_speed := 9.0
@export var jump := 6.2
@export var mouse_sensitivity := 0.0024
## Below this height the scene starts again.
@export var fall_limit := -200.0

var gravity: float = ProjectSettings.get_setting("physics/3d/default_gravity", 9.8) * 2.2
@onready var cam: Camera3D = $Camera

const KEYS := {
	"kiln_forward": KEY_W, "kiln_back": KEY_S, "kiln_left": KEY_A, "kiln_right": KEY_D,
	"kiln_jump": KEY_SPACE, "kiln_run": KEY_SHIFT,
}


func _ready() -> void:
	add_to_group("player")
	for action in KEYS:
		if not InputMap.has_action(action):
			InputMap.add_action(action)
			var e := InputEventKey.new()
			e.physical_keycode = KEYS[action]
			InputMap.action_add_event(action, e)
	Input.mouse_mode = Input.MOUSE_MODE_CAPTURED
	floor_snap_length = 0.45
	floor_max_angle = deg_to_rad(50.0)


func _unhandled_input(e: InputEvent) -> void:
	if e is InputEventMouseMotion and Input.mouse_mode == Input.MOUSE_MODE_CAPTURED:
		rotate_y(-e.relative.x * mouse_sensitivity)
		cam.rotation.x = clamp(cam.rotation.x - e.relative.y * mouse_sensitivity, -1.5, 1.5)
	elif e is InputEventKey and e.pressed and e.keycode == KEY_ESCAPE:
		Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
	elif e is InputEventMouseButton and e.pressed:
		Input.mouse_mode = Input.MOUSE_MODE_CAPTURED


func _physics_process(delta: float) -> void:
	var move := Input.get_vector("kiln_left", "kiln_right", "kiln_forward", "kiln_back")
	if has_meta("kiln_ladder"):
		velocity.y = -move.y * float(get_meta("kiln_ladder"))
	elif not is_on_floor():
		velocity.y -= gravity * delta
	elif Input.is_action_pressed("kiln_jump"):
		velocity.y = jump
	var dir := (transform.basis * Vector3(move.x, 0, move.y)).normalized()
	var s := run_speed if Input.is_action_pressed("kiln_run") else speed
	velocity.x = dir.x * s
	velocity.z = dir.z * s
	move_and_slide()
	if global_position.y < fall_limit:
		get_tree().reload_current_scene()
