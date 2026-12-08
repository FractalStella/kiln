extends Node
## Kiln Scenes runtime helpers (made by Kiln, safe to edit).
class_name KilnScenes

static var data: Dictionary = {}
static var start_scene := 0
static var music: AudioStreamPlayer
static var music_path := ""

static func load_data() -> Dictionary:
	if data.is_empty():
		var t := FileAccess.get_file_as_string("@DATA@")
		var d = JSON.parse_string(t)
		data = d if d is Dictionary else {}
	return data

static func col(a: Array, alpha := 1.0) -> Color:
	return Color(a[0], a[1], a[2], a[3] if a.size() > 3 else alpha)

## Loop a music file across scenes; the same file keeps playing, "" keeps the current one.
static func play_music(tree: SceneTree, path: String) -> void:
	if path == "" or path == music_path:
		return
	if music == null or not is_instance_valid(music):
		music = AudioStreamPlayer.new()
		tree.root.add_child.call_deferred(music)
	music_path = path
	var s = load(path)
	if s is AudioStreamWAV: s.loop_mode = AudioStreamWAV.LOOP_FORWARD; s.loop_end = int(s.get_length() * s.mix_rate)
	elif "loop" in s: s.loop = true
	music.stream = s
	music.play.call_deferred()

static func button(text: String, size: Vector2, font: int) -> Button:
	var b := Button.new()
	b.text = text
	b.custom_minimum_size = size
	b.add_theme_font_size_override("font_size", font)
	var d := load_data()
	for st in ["normal", "hover", "pressed", "focus"]:
		var sb := StyleBoxFlat.new()
		sb.bg_color = col(d["accent"]) if st != "normal" else Color(0, 0, 0, 0.6)
		sb.set_corner_radius_all(10)
		sb.content_margin_left = 16; sb.content_margin_right = 16
		b.add_theme_stylebox_override(st, sb)
	b.add_theme_color_override("font_color", col(d["text_col"]))
	b.add_theme_color_override("font_hover_color", col(d["text_col"]))
	return b
