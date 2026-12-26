class_name KilnSceneView
# Not KilnScenePlayer: that name belongs to the scene_player package, and a game can install both.
extends Control
## Plays one scene of a KilnSceneBook: the character plays a clip per step, with the line,
## the speaker and the step's sounds. Next / Back buttons, Right / Enter / Space for next,
## Left for back, Esc for the menu; clicking the picture also goes on.

## The user asked for the menu, or the last scene ended.
signal left
signal step_changed(scene_index: int, step_index: int)

@export var book: KilnSceneBook
@export var scene_index := 0

var _step := 0
var _token := 0
var _actor: AnimatedSprite2D
var _bg_color: ColorRect
var _bg: TextureRect
var _art: Sprite2D
var _box: PanelContainer
var _speaker: Label
var _line: Label
var _next: Button
var _back: Button
var _tween: Tween


func _ready() -> void:
	# One that was not given a size (added from code) fills the screen.
	set_anchors_preset(Control.PRESET_FULL_RECT, size == Vector2.ZERO)
	if book == null or book.scenes.is_empty():
		push_warning("KilnSceneView: no book, or a book without scenes")
		return
	scene_index = clampi(scene_index, 0, book.scenes.size() - 1)
	_bg_color = ColorRect.new()
	_bg_color.set_anchors_preset(Control.PRESET_FULL_RECT)
	_bg_color.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_bg_color)
	_bg = KilnScenesUI.cover(null)
	add_child(_bg)
	_actor = AnimatedSprite2D.new()
	add_child(_actor)
	_art = Sprite2D.new()
	add_child(_art)
	_actor.animation_finished.connect(_clip_done)
	_box = PanelContainer.new()
	var sb := StyleBoxFlat.new()
	sb.bg_color = book.box_color
	sb.set_corner_radius_all(14)
	sb.set_content_margin_all(24)
	_box.add_theme_stylebox_override("panel", sb)
	_box.anchor_left = 0
	_box.anchor_right = 1
	_box.anchor_top = 1
	_box.anchor_bottom = 1
	_box.offset_left = 60
	_box.offset_right = -60
	_box.offset_top = -270
	_box.offset_bottom = -120
	add_child(_box)
	var v := VBoxContainer.new()
	_box.add_child(v)
	_speaker = Label.new()
	_speaker.add_theme_font_size_override("font_size", int(book.font_size * 0.9))
	_speaker.add_theme_color_override("font_color", book.accent)
	v.add_child(_speaker)
	_line = Label.new()
	_line.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_line.add_theme_font_size_override("font_size", book.font_size)
	_line.add_theme_color_override("font_color", book.text_color)
	v.add_child(_line)
	_back = KilnScenesUI.button(book, book.back_label, Vector2(200, 64), 26)
	_back.anchor_top = 1
	_back.anchor_bottom = 1
	_back.offset_left = 60
	_back.offset_top = -100
	_back.offset_right = 260
	_back.offset_bottom = -36
	add_child(_back)
	_next = KilnScenesUI.button(book, book.next_label, Vector2(200, 64), 26)
	_next.anchor_left = 1
	_next.anchor_right = 1
	_next.anchor_top = 1
	_next.anchor_bottom = 1
	_next.offset_left = -260
	_next.offset_top = -100
	_next.offset_right = -60
	_next.offset_bottom = -36
	add_child(_next)
	var m := KilnScenesUI.button(book, book.menu_label, Vector2(140, 54), 22)
	m.position = Vector2(30, 30)
	add_child(m)
	_next.pressed.connect(next)
	_back.pressed.connect(back)
	m.pressed.connect(func() -> void: left.emit())
	get_viewport().size_changed.connect(_place)
	_load_scene()


func _scene() -> KilnScene:
	return book.scenes[scene_index]


func _load_scene() -> void:
	var s := _scene()
	_bg_color.color = s.background_color
	_actor.sprite_frames = s.character
	_actor.flip_h = s.flip
	_actor.scale = Vector2.ONE * s.character_scale
	_place()
	KilnScenesUI.play_music(get_tree(), s.music)
	_step = 0
	_show()


func _place() -> void:
	var s := _scene()
	var r := get_viewport_rect().size
	_actor.position = Vector2(r.x * s.character_position.x, r.y * s.character_position.y)
	_art.position = _actor.position
	_art.scale = Vector2.ONE * s.character_scale


func _show() -> void:
	_token += 1
	var steps := _scene().steps
	if steps.is_empty():
		return
	var st := steps[_step]
	# The clip: this step's, or the last one set before it.
	var clip := ""
	for k in range(_step, -1, -1):
		if steps[k].clip != "":
			clip = steps[k].clip
			break
	if _actor.sprite_frames != null and clip != "" and _actor.sprite_frames.has_animation(clip):
		_actor.sprite_frames.set_animation_loop(clip, st.looping)
		if st.clip != "" or _actor.animation != clip:
			_actor.play(clip)
	# Background and picture: the latest set up to this step.
	var ground := _scene().background
	var pic: Texture2D = null
	for k in range(0, _step + 1):
		if steps[k].background != null:
			ground = steps[k].background
		if steps[k].picture != null:
			pic = steps[k].picture
	_bg.texture = ground
	_art.texture = pic
	_box.visible = st.text != ""
	_speaker.text = st.speaker
	_speaker.visible = st.speaker != ""
	_line.text = st.text
	if _tween:
		_tween.kill()
	if book.typewriter > 0 and st.text != "":
		_line.visible_ratio = 0.0
		_tween = create_tween()
		_tween.tween_property(_line, "visible_ratio", 1.0, st.text.length() / book.typewriter)
	else:
		_line.visible_ratio = 1.0
	for snd in st.sounds:
		_sound_later(snd, _token)
	var last := _step >= steps.size() - 1
	if not last:
		_next.text = book.next_label
	elif _scene().then_next and scene_index + 1 < book.scenes.size():
		_next.text = book.next_scene_label
	else:
		_next.text = book.finish_label
	step_changed.emit(scene_index, _step)


func _sound_later(snd: KilnSceneSound, token: int) -> void:
	if snd == null or snd.stream == null:
		return
	if snd.at > 0.0:
		await get_tree().create_timer(snd.at).timeout
	if token != _token or not is_inside_tree():
		return
	var p := AudioStreamPlayer.new()
	p.stream = snd.stream
	p.volume_db = snd.volume_db
	add_child(p)
	p.play()
	p.finished.connect(p.queue_free)


func next() -> void:
	if _tween and _tween.is_running():
		_tween.kill()
		_line.visible_ratio = 1.0
		return
	if _step < _scene().steps.size() - 1:
		_step += 1
		_show()
	elif _scene().then_next and scene_index + 1 < book.scenes.size():
		scene_index += 1
		_load_scene()
	else:
		left.emit()


func back() -> void:
	if _step > 0:
		_step -= 1
		_show()
	elif scene_index > 0 and book.scenes[scene_index - 1].then_next:
		scene_index -= 1
		_load_scene()
		_step = maxi(0, _scene().steps.size() - 1)
		_show()
	else:
		left.emit()


func _clip_done() -> void:
	var steps := _scene().steps
	if _step < steps.size() and steps[_step].auto and not steps[_step].looping:
		next()


func _unhandled_input(e: InputEvent) -> void:
	if book == null or book.scenes.is_empty():
		return
	if e.is_action_pressed("ui_right") or e.is_action_pressed("ui_accept"):
		next()
	elif e.is_action_pressed("ui_left"):
		back()
	elif e.is_action_pressed("ui_cancel"):
		left.emit()
	elif e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT:
		next()
	else:
		return
	get_viewport().set_input_as_handled()
