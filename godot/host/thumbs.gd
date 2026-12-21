extends "view.gd"

func _write_thumb(path: String):
	if DisplayServer.get_name() == "headless" or view == null or not path.begins_with("res://"):
		return
	var image: Image = view.get_texture().get_image()
	if image == null or image.is_empty():
		return
	image.convert(Image.FORMAT_RGB8)
	var width := 256
	image.resize(width, maxi(1, image.get_height() * width / image.get_width()))
	DirAccess.make_dir_recursive_absolute("res://.kiln/thumbs")
	var mark := FileAccess.open("res://.kiln/.gdignore", FileAccess.WRITE)
	if mark != null:
		mark.close()
	image.save_png("res://.kiln/thumbs/" + path.trim_prefix("res://").replace("/", "__") + ".png")

var thumb_queue := []
var thumb_job := {}
var thumb_done := {}

func _thumb_file(path: String) -> String:
	return "res://.kiln/thumbs/" + path.trim_prefix("res://").replace("/", "__") + ".png"

func _api_make_thumbs(a):
	for path in a[0]:
		if not thumb_done.has(path) and not thumb_queue.has(path) and thumb_job.get("path", "") != path:
			thumb_queue.append(path)
	return _ok({"left": thumb_queue.size()})

func _save_thumb(path: String, image: Image):
	if image == null or image.is_empty():
		return
	if image.is_compressed() and image.decompress() != OK:
		return
	image.convert(Image.FORMAT_RGB8)
	if image.get_width() > 256:
		image.resize(256, maxi(1, image.get_height() * 256 / image.get_width()))
	DirAccess.make_dir_recursive_absolute("res://.kiln/thumbs")
	if not FileAccess.file_exists("res://.kiln/.gdignore"):
		var mark := FileAccess.open("res://.kiln/.gdignore", FileAccess.WRITE)
		if mark != null:
			mark.close()
	image.save_png(_thumb_file(path))

func _tick_thumbs():
	if not thumb_job.is_empty():
		thumb_job["wait"] -= 1
		if thumb_job["wait"] <= 0:
			var stage: SubViewport = thumb_job["stage"]
			_save_thumb(thumb_job["path"], stage.get_texture().get_image())
			stage.queue_free()
			thumb_job = {}
		return
	if thumb_queue.is_empty() or DisplayServer.get_name() == "headless":
		return
	var path: String = thumb_queue.pop_front()
	thumb_done[path] = true
	if not ResourceLoader.exists(path):
		return
	var found = load(path)
	if found is Texture2D:
		_save_thumb(path, found.get_image())
		return
	var shown: Node3D = null
	if found is Mesh:
		shown = MeshInstance3D.new()
		shown.mesh = found
	elif found is Material:
		shown = MeshInstance3D.new()
		var ball := SphereMesh.new()
		ball.radius = 0.5
		ball.height = 1.0
		shown.mesh = ball
		shown.material_override = found
	elif found is PackedScene:
		var made: Node = _edit_instantiate(found)
		if made is Node3D:
			shown = made
		elif made != null:
			made.free()
	if shown == null:
		return
	var stage := _preview_stage()
	stage.process_mode = Node.PROCESS_MODE_DISABLED
	stage.add_child(shown)
	var box: AABB = _world_aabb(shown)
	if box.size == Vector3.ZERO:
		stage.queue_free()
		return
	var camera := Camera3D.new()
	camera.environment = _preview_look(Color(0.55, 0.53, 0.5))
	camera.fov = 40.0
	stage.add_child(camera)
	var reach: float = maxf(box.size.length() * 0.5, 0.05) / sin(deg_to_rad(20.0))
	camera.near = reach * 0.01
	camera.far = reach * 10.0
	camera.position = box.get_center() + Vector3(0.7, 0.55, 1.0).normalized() * reach
	camera.look_at(box.get_center(), Vector3.UP)
	camera.current = true
	_preview_light(stage)
	thumb_job = {"path": path, "stage": stage, "wait": 3}

func _preview_stage() -> SubViewport:
	var stage := SubViewport.new()
	stage.size = Vector2i(256, 256)
	stage.own_world_3d = true
	stage.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	root.add_child(stage)
	return stage

func _preview_look(ambient: Color) -> Environment:
	var look := Environment.new()
	look.background_mode = Environment.BG_COLOR
	look.background_color = Color(0.125, 0.112, 0.106)
	look.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	look.ambient_light_color = ambient
	return look

func _preview_light(stage: SubViewport):
	var light := DirectionalLight3D.new()
	light.rotation = Vector3(-0.8, 0.6, 0.0)
	stage.add_child(light)
