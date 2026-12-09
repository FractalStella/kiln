class_name KilnScenesUI
## Shared helpers for KilnSceneMenu and KilnScenePlayer: music that carries across scenes, and buttons.

static var _music: AudioStreamPlayer


## Loops `stream` across scenes; the same stream keeps playing, null keeps the current one.
static func play_music(tree: SceneTree, stream: AudioStream) -> void:
	if stream == null:
		return
	if _music == null or not is_instance_valid(_music):
		_music = AudioStreamPlayer.new()
		tree.root.add_child.call_deferred(_music)
	if _music.stream == stream:
		return
	if stream is AudioStreamWAV:
		var w := stream as AudioStreamWAV
		w.loop_mode = AudioStreamWAV.LOOP_FORWARD
		w.loop_end = int(w.get_length() * w.mix_rate)
	elif "loop" in stream:
		stream.set("loop", true)
	_music.stream = stream
	_music.play.call_deferred()


static func button(book: KilnSceneBook, text: String, size: Vector2, font: int) -> Button:
	var b := Button.new()
	b.text = text
	b.custom_minimum_size = size
	b.add_theme_font_size_override("font_size", font)
	for st in ["normal", "hover", "pressed", "focus"]:
		var sb := StyleBoxFlat.new()
		sb.bg_color = book.accent if st != "normal" else Color(0, 0, 0, 0.6)
		sb.set_corner_radius_all(10)
		sb.content_margin_left = 16
		sb.content_margin_right = 16
		b.add_theme_stylebox_override(st, sb)
	b.add_theme_color_override("font_color", book.text_color)
	b.add_theme_color_override("font_hover_color", book.text_color)
	return b


static func cover(texture: Texture2D) -> TextureRect:
	var tr := TextureRect.new()
	tr.texture = texture
	tr.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	tr.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_COVERED
	tr.set_anchors_preset(Control.PRESET_FULL_RECT)
	tr.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return tr
