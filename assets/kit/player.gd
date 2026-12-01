class_name KilnPlayer
extends CharacterBody2D
## Kiln Kit: top-down player. Collides with layer 1 (walls), is seen by events/warps on layer 2.
## Move with the arrow keys or a gamepad (ui_left/right/up/down), hold ui_cancel to run.
## Animated sprite: an AnimatedSprite2D child (or `sprite`) plays walk_<dir> / idle_<dir> (or walk / idle, flipped for left).
## Side view: set `side_view` for a platformer: gravity, ui_accept jumps, left/right only.

@export var speed := 110.0
@export var run_speed := 190.0
@export var camera_follow := true
@export var camera_zoom := 2.0
@export var sprite: AnimatedSprite2D
@export var side_view := false
@export var gravity := 900.0
@export var jump_speed := 320.0
@export var run_anim_speed := 1.6

var facing := "down"
var camera: Camera2D


func _ready() -> void:
	add_to_group("kiln_player")
	if sprite == null:
		sprite = get_node_or_null("AnimatedSprite2D") as AnimatedSprite2D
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
	_animate(false, false)


## The animation name used for walking or standing in a direction, falling back to plain walk / idle.
func anim_for(moving: bool, dir: String) -> String:
	var base := "walk" if moving else "idle"
	if sprite == null or sprite.sprite_frames == null:
		return base + "_" + dir
	for name in [base + "_" + dir, base + "_" + ("side" if dir == "left" or dir == "right" else dir), base]:
		if sprite.sprite_frames.has_animation(name):
			return name
	return ""


func _animate(moving: bool, running: bool) -> void:
	if sprite == null or sprite.sprite_frames == null:
		return
	var name := anim_for(moving, facing)
	if name == "":
		return
	sprite.flip_h = facing == "left" and not sprite.sprite_frames.has_animation(("walk" if moving else "idle") + "_left")
	sprite.speed_scale = run_anim_speed if running else 1.0
	if sprite.animation != name or not sprite.is_playing():
		sprite.play(name)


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
		_animate(false, false)
		return
	var running := Input.is_action_pressed("ui_cancel")
	if side_view:
		var x := Input.get_axis("ui_left", "ui_right")
		velocity.x = x * (run_speed if running else speed)
		velocity.y += gravity * _delta
		if is_on_floor() and Input.is_action_just_pressed("ui_accept"):
			velocity.y = -jump_speed
		if x != 0.0:
			facing = "right" if x > 0 else "left"
		move_and_slide()
		_animate(x != 0.0, running)
		return
	var dir := Input.get_vector("ui_left", "ui_right", "ui_up", "ui_down")
	velocity = dir * (run_speed if running else speed)
	if dir != Vector2.ZERO:
		facing = ("right" if dir.x > 0 else "left") if absf(dir.x) > absf(dir.y) else ("down" if dir.y > 0 else "up")
	move_and_slide()
	_animate(dir != Vector2.ZERO, running)
