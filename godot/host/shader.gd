extends "anim.gd"

var vs_res: VisualShader = null
var vs_path := ""
var vs_undo := []

func _vs_types(mode: int) -> Array:
	match mode:
		Shader.MODE_PARTICLES:
			return [VisualShader.TYPE_START, VisualShader.TYPE_PROCESS, VisualShader.TYPE_COLLIDE]
		Shader.MODE_SKY:
			return [VisualShader.TYPE_SKY]
		Shader.MODE_FOG:
			return [VisualShader.TYPE_FOG]
	return [VisualShader.TYPE_VERTEX, VisualShader.TYPE_FRAGMENT, VisualShader.TYPE_LIGHT]

func _vs_graph(kind: int) -> Dictionary:
	if vs_res == null:
		return _err("No visual shader open")
	var types: Array = _vs_types(vs_res.get_mode())
	if not types.has(kind):
		kind = types[1] if types.size() > 1 and types[1] == VisualShader.TYPE_FRAGMENT else types[0]
	var nodes := []
	for id in vs_res.get_node_list(kind):
		var node = vs_res.get_node(kind, id)
		var at: Vector2 = vs_res.get_node_position(kind, id)
		var info: Dictionary = kiln_tools.shader_node_info(node)
		var inputs := []
		var number := 0
		for port in info.get("inputs", []):
			var value = node.get_input_port_default_value(number)
			inputs.append({"name": port["name"], "type": port["type"], "value": var_to_str(value) if value != null else ""})
			number += 1
		var props := []
		for key in info.get("props", []):
			for p in node.get_property_list():
				if str(p.name) == str(key):
					props.append({"n": key, "t": p.type, "h": p.hint, "hs": p.hint_string, "s": _show(node.get(key), p.type)})
		var entry := {"id": id, "x": at.x, "y": at.y, "class": node.get_class(), "caption": info.get("caption", node.get_class()), "inputs": inputs, "outputs": info.get("outputs", []), "props": props}
		if node is VisualShaderNodeFrame:
			entry["frame"] = {"title": node.title, "w": node.size.x, "h": node.size.y, "tint": var_to_str(node.tint_color) if node.tint_color_enabled else ""}
		entry["in_frame"] = int(node.linked_parent_graph_frame) if "linked_parent_graph_frame" in node else -1
		nodes.append(entry)
	vs_res.call("_update_shader")
	return _ok({"path": vs_path, "mode": vs_res.get_mode(), "type": kind, "types": types, "nodes": nodes, "links": vs_res.get_node_connections(kind), "code": vs_res.code, "can_undo": vs_undo.size() > 0})

func _vs_keep():
	vs_undo.append(vs_res.duplicate(true))
	if vs_undo.size() > 60:
		vs_undo.pop_front()

func _api_vs_open(a):
	var path: String = a[0]
	if ResourceLoader.exists(path):
		var found = ResourceLoader.load(path, "", ResourceLoader.CACHE_MODE_REPLACE)
		if not (found is VisualShader):
			return _err("That file is not a visual shader")
		vs_res = found
	else:
		vs_res = VisualShader.new()
		var error: int = ResourceSaver.save(vs_res, path)
		if error != OK:
			return _err("Could not save: " + error_string(error))
		vs_res = ResourceLoader.load(path, "", ResourceLoader.CACHE_MODE_REPLACE)
	vs_path = path
	vs_undo = []
	return _vs_graph(VisualShader.TYPE_FRAGMENT)

func _api_vs_classes(_a):
	var out := []
	for name in ClassDB.get_inheriters_from_class("VisualShaderNode"):
		if ClassDB.can_instantiate(name) and not str(name).contains("Comment") and name != "VisualShaderNodeOutput":
			out.append(name)
	out.sort()
	return _ok({"classes": out})

func _api_vs_edit(a):
	if vs_res == null:
		return _err("No visual shader open")
	var action: String = a[0]
	var kind: int = a[1]
	match action:
		"show":
			pass
		"undo":
			if vs_undo.is_empty():
				return _err("Nothing to undo")
			var back: VisualShader = vs_undo.pop_back()
			back.take_over_path(vs_path)
			vs_res = back
		"mode":
			_vs_keep()
			vs_res.set_mode(int(a[2]))
		"add":
			var made = ClassDB.instantiate(str(a[2]))
			if made == null:
				return _err("Cannot make " + str(a[2]))
			_vs_keep()
			vs_res.add_node(kind, made, Vector2(a[3], a[4]), vs_res.get_valid_node_id(kind))
		"frame_add":
			var frame := VisualShaderNodeFrame.new()
			frame.title = str(a[2])
			frame.size = Vector2(float(a[5]), float(a[6]))
			_vs_keep()
			vs_res.add_node(kind, frame, Vector2(a[3], a[4]), vs_res.get_valid_node_id(kind))
		"frame_set":
			var f = vs_res.get_node(kind, int(a[2]))
			if not (f is VisualShaderNodeFrame):
				return _err("Not a group")
			_vs_keep()
			f.title = str(a[3])
			f.size = Vector2(float(a[4]), float(a[5]))
			if str(a[6]) != "":
				f.tint_color_enabled = true
				f.tint_color = Color.from_string(str(a[6]), Color(0.3, 0.3, 0.3, 0.75))
		"attach":
			_vs_keep()
			vs_res.attach_node_to_frame(kind, int(a[2]), int(a[3]))
		"detach":
			_vs_keep()
			vs_res.detach_node_from_frame(kind, int(a[2]))
		"remove":
			if int(a[2]) < 2:
				return _err("The output node stays")
			_vs_keep()
			vs_res.remove_node(kind, int(a[2]))
		"move":
			vs_res.set_node_position(kind, int(a[2]), Vector2(a[3], a[4]))
		"connect":
			var from := int(a[2])
			var from_port := int(a[3])
			var to := int(a[4])
			var to_port := int(a[5])
			_vs_keep()
			for link in vs_res.get_node_connections(kind):
				if int(link["to_node"]) == to and int(link["to_port"]) == to_port:
					vs_res.disconnect_nodes(kind, int(link["from_node"]), int(link["from_port"]), to, to_port)
			if not vs_res.can_connect_nodes(kind, from, from_port, to, to_port):
				vs_res = vs_undo.pop_back()
				vs_res.take_over_path(vs_path)
				return _err("Those two sockets cannot be joined")
			vs_res.connect_nodes(kind, from, from_port, to, to_port)
		"disconnect":
			_vs_keep()
			vs_res.disconnect_nodes(kind, int(a[2]), int(a[3]), int(a[4]), int(a[5]))
		"reroute":
			var src = vs_res.get_node(kind, int(a[2]))
			if src == null:
				return _err("No such node")
			var bend := VisualShaderNodeReroute.new()
			bend.set("port_type", src.get_output_port_type(int(a[3])))
			var rid := vs_res.get_valid_node_id(kind)
			_vs_keep()
			vs_res.add_node(kind, bend, Vector2(a[6], a[7]), rid)
			vs_res.disconnect_nodes(kind, int(a[2]), int(a[3]), int(a[4]), int(a[5]))
			vs_res.connect_nodes_forced(kind, int(a[2]), int(a[3]), rid, 0)
			vs_res.connect_nodes_forced(kind, rid, 0, int(a[4]), int(a[5]))
		"default":
			var node = vs_res.get_node(kind, int(a[2]))
			var value = str_to_var(str(a[4]))
			if node == null or value == null:
				return _err("Could not read that value")
			_vs_keep()
			node.set_input_port_default_value(int(a[3]), value)
		"prop":
			var target = vs_res.get_node(kind, int(a[2]))
			if target == null:
				return _err("No such node")
			var parsed = _parse(target, str(a[3]), str(a[4]))
			_vs_keep()
			target.set(str(a[3]), parsed)
		"save":
			var error: int = ResourceSaver.save(vs_res, vs_path)
			if error != OK:
				return _err("Could not save: " + error_string(error))
	return _vs_graph(kind)

func _api_shader_preview(a):
	var made: Shader = null
	if str(a[0]) == "" and vs_res != null:
		vs_res.call("_update_shader")
		made = Shader.new()
		made.code = vs_res.code
	else:
		made = Shader.new()
		made.code = str(a[0])
	if made.code.strip_edges() == "" or DisplayServer.get_name() == "headless":
		return _err("Nothing to preview")
	if not thumb_job.is_empty():
		return _ok({"busy": true})
	var surface := ShaderMaterial.new()
	surface.shader = made
	var stage := SubViewport.new()
	stage.size = Vector2i(256, 256)
	stage.own_world_3d = true
	stage.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	root.add_child(stage)
	var mode: int = made.get_mode()
	if mode == Shader.MODE_CANVAS_ITEM:
		var picture := TextureRect.new()
		var checker := Image.create(8, 8, false, Image.FORMAT_RGB8)
		for x in 8:
			for y in 8:
				checker.set_pixel(x, y, Color(0.8, 0.8, 0.8) if (x + y) % 2 == 0 else Color(0.35, 0.35, 0.35))
		picture.texture = ImageTexture.create_from_image(checker)
		picture.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
		picture.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		picture.size = Vector2(256, 256)
		picture.material = surface
		stage.add_child(picture)
	else:
		var camera := Camera3D.new()
		var look := Environment.new()
		look.background_mode = Environment.BG_COLOR
		look.background_color = Color(0.125, 0.112, 0.106)
		look.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
		look.ambient_light_color = Color(0.5, 0.48, 0.46)
		if mode == Shader.MODE_SKY:
			var sky := Sky.new()
			sky.sky_material = surface
			look.background_mode = Environment.BG_SKY
			look.sky = sky
		camera.environment = look
		camera.position = Vector3(0.0, 0.0, 1.9)
		camera.current = true
		stage.add_child(camera)
		if mode == Shader.MODE_SPATIAL:
			var ball := MeshInstance3D.new()
			var sphere := SphereMesh.new()
			sphere.radius = 0.62
			sphere.height = 1.24
			ball.mesh = sphere
			ball.material_override = surface
			stage.add_child(ball)
		var light := DirectionalLight3D.new()
		light.rotation = Vector3(-0.8, 0.6, 0.0)
		stage.add_child(light)
	thumb_job = {"path": "res://__shader_preview", "stage": stage, "wait": 3}
	return _ok({"file": _thumb_file("res://__shader_preview")})
