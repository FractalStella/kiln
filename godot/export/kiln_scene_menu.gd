extends Control
## The title screen: one button per scene (made by Kiln Scenes).

func _ready() -> void:
	var d := KilnScenes.load_data()
	var bg := ColorRect.new(); bg.color = KilnScenes.col(d["menu_col"]); bg.set_anchors_preset(Control.PRESET_FULL_RECT); add_child(bg)
	if d["menu_bg"] != "":
		var tr := TextureRect.new(); tr.texture = load(d["menu_bg"]); tr.expand_mode = TextureRect.EXPAND_IGNORE_SIZE; tr.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_COVERED; tr.set_anchors_preset(Control.PRESET_FULL_RECT); add_child(tr)
	var center := CenterContainer.new(); center.set_anchors_preset(Control.PRESET_FULL_RECT); add_child(center)
	var col := VBoxContainer.new(); col.add_theme_constant_override("separation", 16); center.add_child(col)
	var title := Label.new(); title.text = d["title"]; title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	title.add_theme_font_size_override("font_size", 84); title.add_theme_color_override("font_color", KilnScenes.col(d["accent"])); col.add_child(title)
	var scenes: Array = d["scenes"]
	for i in scenes.size():
		var row := HBoxContainer.new(); row.add_theme_constant_override("separation", 12); row.alignment = BoxContainer.ALIGNMENT_CENTER; col.add_child(row)
		if scenes[i]["thumb"] != "":
			var t := TextureRect.new(); t.texture = load(scenes[i]["thumb"]); t.custom_minimum_size = Vector2(72, 72); t.expand_mode = TextureRect.EXPAND_IGNORE_SIZE; t.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED; row.add_child(t)
		var b := KilnScenes.button(scenes[i]["name"], Vector2(520, 72), 30); row.add_child(b)
		b.pressed.connect(_open.bind(i))
		if i == 0: b.grab_focus.call_deferred()
	var q := KilnScenes.button("Quit", Vector2(520, 72), 30); col.add_child(q); q.pressed.connect(func(): get_tree().quit())
	if d["menu_music"] != "": KilnScenes.play_music(get_tree(), d["menu_music"])

func _open(i: int) -> void:
	KilnScenes.start_scene = i
	get_tree().change_scene_to_file(KilnScenes.load_data()["viewer_scene"])
