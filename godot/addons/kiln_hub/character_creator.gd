class_name KilnCharacterCreator
extends Control

# Lets the player build a character out of stacked pictures.
#   res://kiln/creator.json: {"size": [512, 768], "parts": [{"id": "hair", "name": "Hair", "tint": true, "optional": true,
#   "choices": [{"name": "Short", "path": "res://art/hair_short.png"}]}]}. Parts are drawn in the order listed.
#   Add the node (or call build()), connect `finished`, and call apply_to("hero") to use the result as a cast portrait.

signal changed
signal finished(choices: Dictionary)

@export_file("*.json") var parts_file := "res://kiln/creator.json"
@export var save_key := "kiln_creator"
@export var build_ui := true

var size_px := Vector2i(512, 768)
var parts: Array = []
var choices := {}
var _preview: TextureRect
var _labels := {}


func _ready() -> void:
	if parts.is_empty():
		load_parts()
	var save := get_node_or_null("/root/KilnSave")
	if save != null and save.has_method("get_var"):
		var kept = save.get_var(save_key, {})
		if kept is Dictionary and not (kept as Dictionary).is_empty():
			set_choices(kept)
	if build_ui:
		build()


## Reads the parts list. Returns false when the file is missing or has no parts.
func load_parts(data: Variant = null) -> bool:
	if data == null and FileAccess.file_exists(parts_file):
		data = JSON.parse_string(FileAccess.get_file_as_string(parts_file))
	if not (data is Dictionary):
		return false
	var wanted: Array = data.get("size", [512, 768])
	size_px = Vector2i(int(wanted[0]), int(wanted[1]))
	parts = data.get("parts", [])
	choices = {}
	for part in parts:
		choices[str(part.get("id", ""))] = {"pick": -1 if bool(part.get("optional", false)) else 0, "tint": "ffffff"}
	return not parts.is_empty()


func _part(id: String) -> Dictionary:
	for part in parts:
		if str(part.get("id", "")) == id:
			return part
	return {}


## Moves a part to another choice, wrapping around. Optional parts have an empty choice.
func step_choice(id: String, by: int) -> void:
	var part := _part(id)
	if part.is_empty():
		return
	var count: int = (part.get("choices", []) as Array).size()
	var lowest := -1 if bool(part.get("optional", false)) else 0
	var span := count - lowest
	if span <= 0:
		return
	choices[id]["pick"] = lowest + posmod(int(choices[id]["pick"]) - lowest + by, span)
	_refresh()


## Colours a part.
func set_tint(id: String, colour: Color) -> void:
	if choices.has(id):
		choices[id]["tint"] = colour.to_html(false)
		_refresh()


## Restores choices saved earlier. Unknown parts and out of range picks are ignored.
func set_choices(wanted: Dictionary) -> void:
	for id in wanted:
		var part := _part(str(id))
		if part.is_empty() or not (wanted[id] is Dictionary):
			continue
		var pick := int(wanted[id].get("pick", 0))
		if pick >= -1 and pick < (part.get("choices", []) as Array).size():
			choices[id] = {"pick": pick, "tint": str(wanted[id].get("tint", "ffffff"))}
	_refresh()


## Picks every part and tint at random.
func randomize_choices(seed_value: int = 0) -> void:
	var dice := RandomNumberGenerator.new()
	if seed_value != 0:
		dice.seed = seed_value
	else:
		dice.randomize()
	for part in parts:
		var id := str(part.get("id", ""))
		var lowest := -1 if bool(part.get("optional", false)) else 0
		var count: int = (part.get("choices", []) as Array).size()
		if count > 0:
			choices[id]["pick"] = dice.randi_range(lowest, count - 1)
		if bool(part.get("tint", false)):
			choices[id]["tint"] = Color.from_hsv(dice.randf(), dice.randf_range(0.2, 0.7), dice.randf_range(0.4, 1.0)).to_html(false)
	_refresh()


## The finished picture: every chosen layer, tinted and stacked.
func compose_image() -> Image:
	var out := Image.create(size_px.x, size_px.y, false, Image.FORMAT_RGBA8)
	for part in parts:
		var chosen: Dictionary = choices.get(str(part.get("id", "")), {})
		var pick := int(chosen.get("pick", -1))
		var list: Array = part.get("choices", [])
		if pick < 0 or pick >= list.size():
			continue
		var path := str(list[pick].get("path", ""))
		if not ResourceLoader.exists(path):
			continue
		var texture := load(path) as Texture2D
		if texture == null:
			continue
		var layer := texture.get_image()
		if layer.is_compressed():
			layer.decompress()
		layer.convert(Image.FORMAT_RGBA8)
		if layer.get_size() != size_px:
			layer.resize(size_px.x, size_px.y)
		var tint := Color.html(str(chosen.get("tint", "ffffff")))
		if tint != Color.WHITE:
			for y in layer.get_height():
				for x in layer.get_width():
					var c := layer.get_pixel(x, y)
					if c.a > 0.0:
						layer.set_pixel(x, y, Color(c.r * tint.r, c.g * tint.g, c.b * tint.b, c.a))
		out.blend_rect(layer, Rect2i(Vector2i.ZERO, size_px), Vector2i.ZERO)
	return out


## Uses the finished picture as a cast member's portrait and remembers the choices.
func apply_to(character_id: String) -> Texture2D:
	var picture := ImageTexture.create_from_image(compose_image())
	var hub := get_node_or_null("/root/KilnHub")
	if hub != null:
		hub.set_custom_portrait(character_id, picture)
	var save := get_node_or_null("/root/KilnSave")
	if save != null and save.has_method("set_var"):
		save.set_var(save_key, choices.duplicate(true))
	finished.emit(choices.duplicate(true))
	return picture


## Builds the screen: a preview beside one row per part.
func build() -> void:
	for child in get_children():
		child.queue_free()
	_labels = {}
	var row := HBoxContainer.new()
	row.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(row)
	_preview = TextureRect.new()
	_preview.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_preview.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	_preview.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(_preview)
	var column := VBoxContainer.new()
	column.custom_minimum_size = Vector2(300, 0)
	row.add_child(column)
	for part in parts:
		var id := str(part.get("id", ""))
		var line := HBoxContainer.new()
		column.add_child(line)
		var back := Button.new()
		back.text = "<"
		back.pressed.connect(step_choice.bind(id, -1))
		line.add_child(back)
		var label := Label.new()
		label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		label.clip_text = true
		line.add_child(label)
		_labels[id] = label
		var next := Button.new()
		next.text = ">"
		next.pressed.connect(step_choice.bind(id, 1))
		line.add_child(next)
		if bool(part.get("tint", false)):
			var colour := ColorPickerButton.new()
			colour.custom_minimum_size = Vector2(36, 28)
			colour.color = Color.html(str(choices[id]["tint"]))
			colour.color_changed.connect(func(c: Color) -> void: set_tint(id, c))
			line.add_child(colour)
	var random := Button.new()
	random.text = "Random"
	random.pressed.connect(func() -> void: randomize_choices())
	column.add_child(random)
	var done := Button.new()
	done.text = "Done"
	done.pressed.connect(func() -> void: apply_to(str(get_meta("character", "player"))))
	column.add_child(done)
	_refresh()


func _refresh() -> void:
	changed.emit()
	if _preview == null or not is_instance_valid(_preview):
		return
	_preview.texture = ImageTexture.create_from_image(compose_image())
	for part in parts:
		var id := str(part.get("id", ""))
		var pick := int(choices[id]["pick"])
		var list: Array = part.get("choices", [])
		var name := "None" if pick < 0 or pick >= list.size() else str(list[pick].get("name", pick + 1))
		if _labels.has(id) and is_instance_valid(_labels[id]):
			_labels[id].text = "%s: %s" % [str(part.get("name", id)), name]
