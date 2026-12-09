extends CanvasLayer

const FLAG := "kiln_screen"
const KINDS := ["none", "rain", "snow", "leaves", "fog"]

var weather_kind := "none"
var pictures := {}
var _tint: ColorRect
var _holder: Control
var _weather: Node = null


func _init() -> void:
	layer = 20
	_holder = Control.new()
	_holder.name = "Pictures"
	_holder.set_anchors_preset(Control.PRESET_FULL_RECT)
	_holder.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_holder)
	_tint = ColorRect.new()
	_tint.name = "Tint"
	_tint.set_anchors_preset(Control.PRESET_FULL_RECT)
	_tint.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_tint.color = Color(0, 0, 0, 0)
	add_child(_tint)


func _fast() -> bool:
	var u := get_node_or_null("/root/KilnNarration")
	return u != null and u.test_mode


func _state() -> Dictionary:
	var s := get_node_or_null("/root/KilnSave")
	if s == null:
		return {"tint": "", "weather": {}, "pictures": {}}
	var flags: Dictionary = s.data["flags"]
	if not flags.has(FLAG):
		flags[FLAG] = {"tint": "", "weather": {}, "pictures": {}}
	return flags[FLAG]


func _screen_size() -> Vector2:
	var vp := get_viewport()
	var size: Vector2 = vp.get_visible_rect().size if vp != null else Vector2.ZERO
	return size if size.x > 1.0 else Vector2(1280, 720)


## Handles the screen commands (tint, weather, picture, screen_clear). Returns false for others.
func run_command(c: Dictionary) -> void:
	match str(c.get("c", "")):
		"tint":
			await tint(str(c.get("color", "")), float(c.get("time", 0.5)))
		"weather":
			set_weather(str(c.get("kind", "none")), float(c.get("amount", 1.0)))
		"picture":
			match str(c.get("op", "show")):
				"hide":
					await hide_picture(str(c.get("id", "1")), float(c.get("time", 0.3)))
				"move":
					await move_picture(str(c.get("id", "1")), c, float(c.get("time", 0.3)))
				_:
					await show_picture(str(c.get("id", "1")), str(c.get("path", "")), c, float(c.get("time", 0.3)))
		"screen_clear":
			clear()


## Tints the screen to a colour over [param time] seconds.
func tint(hex: String, time: float = 0.5) -> void:
	var target := Color(0, 0, 0, 0)
	if hex != "" and hex != "clear" and Color.html_is_valid(hex):
		target = Color.html(hex)
	_state()["tint"] = "" if target.a <= 0.0 else hex
	if target.a <= 0.0:
		target = Color(_tint.color, 0.0)
	if time <= 0.0 or _fast():
		_tint.color = target
		return
	if _tint.color.a <= 0.0:
		_tint.color = Color(target, 0.0)
	var tw := create_tween()
	tw.tween_property(_tint, "color", target, time)
	await tw.finished


## The current tint.
func tint_color() -> Color:
	return _tint.color


## Starts rain, snow, fog or none at an amount.
func set_weather(kind: String, amount: float = 1.0) -> void:
	if _weather != null and is_instance_valid(_weather):
		_weather.queue_free()
	_weather = null
	weather_kind = kind if KINDS.has(kind) else "none"
	_state()["weather"] = {} if weather_kind == "none" else {"kind": weather_kind, "amount": amount}
	if weather_kind == "none":
		return
	var size := _screen_size()
	if weather_kind == "fog":
		var fog := ColorRect.new()
		fog.set_anchors_preset(Control.PRESET_FULL_RECT)
		fog.mouse_filter = Control.MOUSE_FILTER_IGNORE
		fog.color = Color(0.78, 0.8, 0.84, clampf(0.28 * amount, 0.0, 0.85))
		_weather = fog
	else:
		var drops := CPUParticles2D.new()
		var rain := weather_kind == "rain"
		var leaves := weather_kind == "leaves"
		drops.position = Vector2(size.x * 0.5, -24.0)
		drops.emission_shape = CPUParticles2D.EMISSION_SHAPE_RECTANGLE
		drops.emission_rect_extents = Vector2(size.x * 0.65, 4.0)
		drops.amount = maxi(1, int((420.0 if rain else (60.0 if leaves else 220.0)) * clampf(amount, 0.05, 4.0)))
		var speed := 900.0 if rain else (90.0 if leaves else 70.0)
		drops.direction = Vector2(0.12 if rain else 0.35, 1.0)
		drops.spread = 3.0 if rain else 22.0
		drops.gravity = Vector2.ZERO
		drops.initial_velocity_min = speed * 0.8
		drops.initial_velocity_max = speed * 1.2
		drops.lifetime = (size.y + 80.0) / (speed * 0.8)
		drops.preprocess = drops.lifetime
		drops.scale_amount_min = 1.0 if rain else 2.0
		drops.scale_amount_max = 2.0 if rain else (7.0 if leaves else 4.0)
		if rain:
			var streak := Image.create(1, 12, false, Image.FORMAT_RGBA8)
			streak.fill(Color(0.72, 0.8, 1.0, 0.55))
			drops.texture = ImageTexture.create_from_image(streak)
		else:
			drops.color = Color(0.82, 0.48, 0.2, 0.9) if leaves else Color(1, 1, 1, 0.85)
			if leaves:
				drops.angular_velocity_min = -180.0
				drops.angular_velocity_max = 180.0
		_weather = drops
	_weather.name = "Weather"
	add_child(_weather)


func _place(node: TextureRect, spec: Dictionary) -> Dictionary:
	var size := _screen_size()
	var tex_size: Vector2 = node.texture.get_size() if node.texture != null else Vector2(64, 64)
	var scale_by := float(spec.get("scale", 1.0))
	var box := tex_size * scale_by
	var centre := Vector2(size.x * float(spec.get("x", 0.5)), size.y * float(spec.get("y", 0.5)))
	return {"size": box, "position": centre - box * 0.5, "alpha": float(spec.get("opacity", 1.0))}


## Shows a picture [param id] with position, size and fade settings.
func show_picture(id: String, path: String, spec: Dictionary = {}, time: float = 0.3) -> void:
	var node: TextureRect = pictures.get(id)
	if node == null or not is_instance_valid(node):
		node = TextureRect.new()
		node.name = "Picture_" + id.validate_node_name()
		node.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		node.stretch_mode = TextureRect.STRETCH_SCALE
		node.mouse_filter = Control.MOUSE_FILTER_IGNORE
		_holder.add_child(node)
		pictures[id] = node
	node.texture = load(path) as Texture2D if path != "" and ResourceLoader.exists(path) else null
	var placed := _place(node, spec)
	node.size = placed["size"]
	node.position = placed["position"]
	_censor(node, path)
	_state()["pictures"][id] = {"path": path, "x": float(spec.get("x", 0.5)), "y": float(spec.get("y", 0.5)), "scale": float(spec.get("scale", 1.0)), "opacity": float(spec.get("opacity", 1.0))}
	if time <= 0.0 or _fast():
		node.modulate.a = placed["alpha"]
		return
	node.modulate.a = 0.0
	var tw := create_tween()
	tw.tween_property(node, "modulate:a", placed["alpha"], time)
	await tw.finished


## Moves or fades a shown picture.
func move_picture(id: String, spec: Dictionary, time: float = 0.3) -> void:
	var node: TextureRect = pictures.get(id)
	var saved: Dictionary = _state()["pictures"].get(id, {})
	if node == null or not is_instance_valid(node):
		return
	for key in ["x", "y", "scale", "opacity"]:
		if spec.has(key):
			saved[key] = float(spec[key])
	var placed := _place(node, saved)
	if time <= 0.0 or _fast():
		node.size = placed["size"]
		node.position = placed["position"]
		node.modulate.a = placed["alpha"]
		return
	var tw := create_tween().set_parallel(true)
	tw.tween_property(node, "size", placed["size"], time)
	tw.tween_property(node, "position", placed["position"], time)
	tw.tween_property(node, "modulate:a", placed["alpha"], time)
	await tw.finished


## Fades out and removes a picture.
func hide_picture(id: String, time: float = 0.3) -> void:
	var node: TextureRect = pictures.get(id)
	pictures.erase(id)
	_state()["pictures"].erase(id)
	if node == null or not is_instance_valid(node):
		return
	if time > 0.0 and not _fast():
		var tw := create_tween()
		tw.tween_property(node, "modulate:a", 0.0, time)
		await tw.finished
	node.queue_free()


func _censor(node: Control, path: String) -> void:
	var script_path := "res://addons/kiln_censor/censor.gd"
	if ResourceLoader.exists(script_path):
		load(script_path).apply_regions(node, path)


func _drop_pictures() -> void:
	for id in pictures:
		if is_instance_valid(pictures[id]):
			pictures[id].queue_free()
	pictures.clear()


## Removes the tint, weather and pictures.
func clear() -> void:
	tint("", 0.0)
	set_weather("none")
	_drop_pictures()
	_state()["pictures"].clear()


## Puts the tint, weather and pictures back after loading a save.
func restore() -> void:
	var state: Dictionary = _state().duplicate(true)
	_drop_pictures()
	tint(str(state.get("tint", "")), 0.0)
	var weather: Dictionary = state.get("weather", {})
	set_weather(str(weather.get("kind", "none")), float(weather.get("amount", 1.0)))
	var shown: Dictionary = state.get("pictures", {})
	for id in shown:
		show_picture(str(id), str(shown[id].get("path", "")), shown[id], 0.0)
