extends Control
## A scene: the character plays one clip per step; Next / Back step through, dialogue and sounds per step (made by Kiln Scenes).
## Keys: Right / Enter / Space = next, Left = back, Esc = menu. Clicking the picture also goes on.

var d: Dictionary
var si := 0
var step := 0
var token := 0
var actor: AnimatedSprite2D
var bg_col: ColorRect
var bg: TextureRect
var art: Sprite2D
var box: PanelContainer
var speaker: Label
var line: Label
var next_b: Button
var back_b: Button
var tween: Tween

func _ready() -> void:
	d = KilnScenes.load_data()
	si = clampi(KilnScenes.start_scene, 0, d["scenes"].size() - 1)
	bg_col = ColorRect.new(); bg_col.set_anchors_preset(Control.PRESET_FULL_RECT); bg_col.mouse_filter = Control.MOUSE_FILTER_IGNORE; add_child(bg_col)
	bg = TextureRect.new(); bg.expand_mode = TextureRect.EXPAND_IGNORE_SIZE; bg.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_COVERED; bg.set_anchors_preset(Control.PRESET_FULL_RECT); bg.mouse_filter = Control.MOUSE_FILTER_IGNORE; add_child(bg)
	actor = AnimatedSprite2D.new(); add_child(actor)
	art = Sprite2D.new(); add_child(art)
	actor.animation_finished.connect(_clip_done)
	box = PanelContainer.new(); var sb := StyleBoxFlat.new(); sb.bg_color = KilnScenes.col(d["box_col"]); sb.set_corner_radius_all(14); sb.set_content_margin_all(24); box.add_theme_stylebox_override("panel", sb)
	box.anchor_left = 0; box.anchor_right = 1; box.anchor_top = 1; box.anchor_bottom = 1; box.offset_left = 60; box.offset_right = -60; box.offset_top = -270; box.offset_bottom = -120; add_child(box)
	var v := VBoxContainer.new(); box.add_child(v)
	speaker = Label.new(); speaker.add_theme_font_size_override("font_size", int(d["font"] * 0.9)); speaker.add_theme_color_override("font_color", KilnScenes.col(d["accent"])); v.add_child(speaker)
	line = Label.new(); line.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART; line.add_theme_font_size_override("font_size", int(d["font"])); line.add_theme_color_override("font_color", KilnScenes.col(d["text_col"])); v.add_child(line)
	back_b = KilnScenes.button(d["back"], Vector2(200, 64), 26); back_b.anchor_top = 1; back_b.anchor_bottom = 1; back_b.offset_left = 60; back_b.offset_top = -100; back_b.offset_right = 260; back_b.offset_bottom = -36; add_child(back_b)
	next_b = KilnScenes.button(d["next"], Vector2(200, 64), 26); next_b.anchor_left = 1; next_b.anchor_right = 1; next_b.anchor_top = 1; next_b.anchor_bottom = 1; next_b.offset_left = -260; next_b.offset_top = -100; next_b.offset_right = -60; next_b.offset_bottom = -36; add_child(next_b)
	var m := KilnScenes.button(d["menu"], Vector2(140, 54), 22); m.position = Vector2(30, 30); add_child(m)
	next_b.pressed.connect(next); back_b.pressed.connect(back); m.pressed.connect(to_menu)
	get_viewport().size_changed.connect(_place)
	_load_scene()

func _scene() -> Dictionary: return d["scenes"][si]

func _load_scene() -> void:
	var s := _scene()
	bg_col.color = KilnScenes.col(s["bg_col"])
	bg.texture = load(s["bg"]) if s["bg"] != "" else null
	actor.sprite_frames = load(s["frames"]) if s["frames"] != "" else null
	actor.flip_h = s["flip"]
	actor.scale = Vector2.ONE * float(s["scale"])
	_place()
	if s["music"] != "": KilnScenes.play_music(get_tree(), s["music"])
	step = 0
	_show()

func _place() -> void:
	var s := _scene(); var r := get_viewport_rect().size
	actor.position = Vector2(r.x * float(s["x"]), r.y * float(s["y"]))
	art.position = actor.position
	art.scale = Vector2.ONE * float(s["scale"])

func _show() -> void:
	token += 1
	var steps: Array = _scene()["steps"]
	if steps.is_empty(): return
	var st: Dictionary = steps[step]
	# the clip: this step's, or the last one set before it
	var clip := ""
	for k in range(step, -1, -1):
		if steps[k]["clip"] != "": clip = steps[k]["clip"]; break
	if actor.sprite_frames and clip != "" and actor.sprite_frames.has_animation(clip):
		actor.sprite_frames.set_animation_loop(clip, st["loop"])
		if st["clip"] != "" or actor.animation != clip: actor.play(clip)
	var ground: String = _scene()["bg"]
	var pic := ""
	for k in range(0, step + 1):
		if steps[k].get("bg", "") != "": ground = steps[k]["bg"]
		if steps[k].get("art", "") != "": pic = steps[k]["art"]
	bg.texture = load(ground) if ground != "" else null
	art.texture = load(pic) if pic != "" else null
	box.visible = st["text"] != ""
	speaker.text = st["speaker"]; speaker.visible = st["speaker"] != ""
	line.text = st["text"]
	if tween: tween.kill()
	var cps: float = d["typewriter"]
	if cps > 0 and st["text"] != "":
		line.visible_ratio = 0.0
		tween = create_tween(); tween.tween_property(line, "visible_ratio", 1.0, st["text"].length() / cps)
	else:
		line.visible_ratio = 1.0
	for snd in st["sounds"]:
		_sound_later(snd, token)
	var last := step >= steps.size() - 1
	next_b.text = d["next"] if not last else ("Next scene" if _scene()["end"] == "next" and si + 1 < d["scenes"].size() else "Finish")

func _sound_later(snd: Dictionary, t: int) -> void:
	if float(snd["at"]) > 0.0: await get_tree().create_timer(float(snd["at"])).timeout
	if t != token or not is_inside_tree(): return
	var p := AudioStreamPlayer.new(); p.stream = load(snd["file"]); p.volume_db = float(snd["volume_db"]); add_child(p); p.play()
	p.finished.connect(p.queue_free)

func next() -> void:
	if tween and tween.is_running(): tween.kill(); line.visible_ratio = 1.0; return
	var steps: Array = _scene()["steps"]
	if step < steps.size() - 1:
		step += 1; _show()
	elif _scene()["end"] == "next" and si + 1 < d["scenes"].size():
		si += 1; _load_scene()
	else:
		to_menu()

func back() -> void:
	if step > 0:
		step -= 1; _show()
	elif si > 0 and d["scenes"][si - 1]["end"] == "next":
		si -= 1; _load_scene(); step = maxi(0, _scene()["steps"].size() - 1); _show()
	else:
		to_menu()

func to_menu() -> void:
	get_tree().change_scene_to_file(d["menu_scene"])

func _clip_done() -> void:
	var st: Dictionary = _scene()["steps"][step]
	if st["auto"] and not st["loop"]: next()

func _unhandled_input(e: InputEvent) -> void:
	if e.is_action_pressed("ui_right") or e.is_action_pressed("ui_accept"): next()
	elif e.is_action_pressed("ui_left"): back()
	elif e.is_action_pressed("ui_cancel"): to_menu()
	elif e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT: next()
