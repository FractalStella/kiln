extends Node2D

const SPEED := 120.0
var embers_left := 5
var player: CharacterBody2D
var hud: Label
var dlg: KilnDialogue
var talked := false
var won := false
var slag: CharacterBody2D
var sfx := {}

func _ready() -> void:
	for n in ["ember_pickup", "slag_hit", "furnace_win_jingle", "step"]:
		var p := AudioStreamPlayer.new()
		p.stream = load("res://assets/audio/%s.wav" % n)
		add_child(p)
		sfx[n] = p
	player = _body("res://assets/sprites/keeper_0.png", Vector2(64, 64), Vector2(14, 22))
	slag = _body("res://assets/sprites/slag_0.png", Vector2(500, 260), Vector2(20, 16))
	var smith := Sprite2D.new()
	smith.texture = load("res://assets/sprites/smith_0.png")
	smith.position = Vector2(80, 270)
	add_child(smith)
	var pos := [Vector2(160, 100), Vector2(300, 200), Vector2(440, 90), Vector2(540, 250), Vector2(220, 280)]
	for i in 5:
		var e := Sprite2D.new()
		e.texture = load("res://assets/sprites/ember_%d.png" % (i % 2))
		e.position = pos[i]
		e.add_to_group("ember")
		add_child(e)
	var fire: Node = load("res://assets/fx/furnacefire.tscn").instantiate()
	fire.position = Vector2(320, 40)
	add_child(fire)
	var layer := CanvasLayer.new()
	hud = Label.new()
	hud.position = Vector2(16, 8)
	layer.add_child(hud)
	add_child(layer)
	dlg = KilnDialogue.new()
	add_child(dlg)
	dlg.load_dialogue("res://dialogue/kiln_keeper.inkjson")
	dlg.line_shown.connect(func(s, t, _e, _p, _tags): hud.text = "%s: %s   [Space]" % [s.get("name", ""), t])
	dlg.choices_shown.connect(func(o): hud.text = "1) %s   2) %s" % [o[0].text, o[1].text] if o.size() > 1 else o[0].text)
	dlg.dialogue_finished.connect(func(): talked = true; _update_hud())

func _body(tex_path: String, at: Vector2, size: Vector2) -> CharacterBody2D:
	var b := CharacterBody2D.new()
	b.position = at
	var s := Sprite2D.new()
	s.texture = load(tex_path)
	b.add_child(s)
	var c := CollisionShape2D.new()
	var r := RectangleShape2D.new()
	r.size = size
	c.shape = r
	b.add_child(c)
	add_child(b)
	return b

func _update_hud() -> void:
	hud.text = "Embers left: %d   (WASD move, E talk to the smith)" % embers_left

func _unhandled_input(ev: InputEvent) -> void:
	if ev is InputEventKey and ev.pressed:
		if ev.keycode == KEY_E and player.position.distance_to(Vector2(80, 270)) < 50 and not dlg.is_running():
			dlg.start("smith_intro")
		elif ev.keycode == KEY_SPACE:
			dlg.advance()
		elif ev.keycode == KEY_1:
			dlg.choose(0)
		elif ev.keycode == KEY_2:
			dlg.choose(1)
		elif ev.keycode == KEY_R:
			get_tree().reload_current_scene()

func _physics_process(delta: float) -> void:
	if won or dlg.is_running():
		return
	var d := Vector2(int(Input.is_physical_key_pressed(KEY_D)) - int(Input.is_physical_key_pressed(KEY_A)), int(Input.is_physical_key_pressed(KEY_S)) - int(Input.is_physical_key_pressed(KEY_W)))
	player.velocity = d.normalized() * SPEED
	player.move_and_slide()
	var to := (player.position - slag.position).normalized()
	slag.velocity = to * 45.0
	slag.move_and_slide()
	for e in get_tree().get_nodes_in_group("ember"):
		if e.position.distance_to(player.position) < 18:
			e.queue_free()
			embers_left -= 1
			sfx["ember_pickup"].play()
	if slag.position.distance_to(player.position) < 20:
		sfx["slag_hit"].play()
		get_tree().reload_current_scene()
	if embers_left <= 0 and player.position.distance_to(Vector2(320, 40)) < 40:
		won = true
		sfx["furnace_win_jingle"].play()
		hud.text = "The furnace is fed. You win!  [R] to play again"
	elif not dlg.is_running() and hud.text.begins_with("Embers"):
		_update_hud()
	elif hud.text == "":
		_update_hud()
