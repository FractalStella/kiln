extends Node3D

const SPEED := 7.0
const GRAVITY := 24.0
var player: CharacterBody3D
var cam: Camera3D
var hud: Label
var gems: Array = []
var left := 0
var slag: CharacterBody3D
var won := false
var dlg: KilnDialogue
var sfx := {}

func _ready() -> void:
	for n in ["ember_pickup", "slag_hit", "furnace_win_jingle"]:
		var p := AudioStreamPlayer.new()
		p.stream = load("res://assets/audio/%s.wav" % n)
		add_child(p)
		sfx[n] = p
	var arena: Node = load("res://assets/arena/ember_arena.tscn").instantiate()
	add_child(arena)
	var spawn := Vector3(0, 1.5, 0)
	for n in arena.find_children("*", "Node3D", true, false):
		if n.name.begins_with("PlayerSpawn"):
			spawn = n.global_position + Vector3(0, 1.0, 0)
		elif n.name.begins_with("Gem"):
			gems.append(n)
	left = gems.size()
	player = _capsule(spawn, Color(1.0, 0.64, 0.0))
	slag = _capsule(spawn + Vector3(18, 0, 18), Color(0.37, 0.34, 0.31))
	cam = Camera3D.new()
	cam.position = spawn + Vector3(0, 10, 8)
	cam.rotation_degrees = Vector3(-52, 0, 0)
	add_child(cam)
	var layer := CanvasLayer.new()
	hud = Label.new()
	hud.position = Vector2(16, 8)
	layer.add_child(hud)
	add_child(layer)
	dlg = KilnDialogue.new()
	add_child(dlg)
	dlg.load_dialogue("res://dialogue/ember_run.kdlg")
	dlg.line_shown.connect(func(s, t, _e, _p, _tags): hud.text = "%s: %s   [Space]" % [s.get("name", ""), t])
	dlg.dialogue_finished.connect(func(): _update())
	dlg.start("intro")

func _capsule(at: Vector3, col: Color) -> CharacterBody3D:
	var b := CharacterBody3D.new()
	var m := MeshInstance3D.new()
	var cm := CapsuleMesh.new()
	cm.radius = 0.4
	cm.height = 1.6
	var mat := StandardMaterial3D.new()
	mat.albedo_color = col
	cm.material = mat
	m.mesh = cm
	b.add_child(m)
	var c := CollisionShape3D.new()
	var cs := CapsuleShape3D.new()
	cs.radius = 0.4
	cs.height = 1.6
	c.shape = cs
	b.add_child(c)
	b.position = at
	add_child(b)
	return b

func _update() -> void:
	hud.text = "Gems left: %d   (WASD move)" % left

func _unhandled_input(ev: InputEvent) -> void:
	if ev is InputEventKey and ev.pressed:
		if ev.keycode == KEY_SPACE and dlg.is_running():
			dlg.advance()
		elif ev.keycode == KEY_R:
			get_tree().reload_current_scene()

func _physics_process(delta: float) -> void:
	if won or dlg.is_running():
		return
	var d := Vector3(int(Input.is_physical_key_pressed(KEY_D)) - int(Input.is_physical_key_pressed(KEY_A)), 0, int(Input.is_physical_key_pressed(KEY_S)) - int(Input.is_physical_key_pressed(KEY_W)))
	var v := d.normalized() * SPEED
	player.velocity.x = v.x
	player.velocity.z = v.z
	player.velocity.y -= GRAVITY * delta
	player.move_and_slide()
	var to := (player.position - slag.position)
	to.y = 0
	slag.velocity = to.normalized() * 3.0
	slag.velocity.y -= GRAVITY * delta
	slag.move_and_slide()
	cam.position = player.position + Vector3(0, 10, 8)
	for g in gems.duplicate():
		if is_instance_valid(g) and g.global_position.distance_to(player.position) < 1.3:
			g.queue_free()
			gems.erase(g)
			left -= 1
			sfx["ember_pickup"].play()
	if slag.position.distance_to(player.position) < 1.1:
		sfx["slag_hit"].play()
		get_tree().reload_current_scene()
	if left <= 0:
		won = true
		sfx["furnace_win_jingle"].play()
		hud.text = "All gems collected. You win!  [R] to play again"
	elif hud.text.begins_with("Gems"):
		_update()
