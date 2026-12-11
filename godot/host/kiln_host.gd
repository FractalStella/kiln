extends "2d.gd"

var frame_ms: float = 8.0
var lines_at: int = 0
var env_tick: int = 0
var kiln_lint := KilnLint.new()

func _initialize():
	view = SubViewport.new()
	view.name = "KilnView"
	view.size = size
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	view.handle_input_locally = true
	view.process_mode = Node.PROCESS_MODE_DISABLED
	_apply_project_render_settings()
	if OS.get_environment("KILN_GAME") == "" and OS.get_environment("KILN_NO_TOOL") == "":
		tool_mode = true
		# Engine code now believes the full editor exists: calls to EditorNode, EditorSettings, EditorHelp or EditorUndoRedoManager crash. editor_guard.patch guards the known ones; after an engine update search the engine for new ones.
		kiln_tools.set_editor_hint(true)
	if OS.get_environment("KILN_GAME") == "":
		# The text saver opens the .tscn for writing, then reads it for its uid: save-and-swap keeps the old file there.
		OS.set_use_file_access_save_and_swap(true)
	# Without the editor, ResourceSaver has no uid callback and scenes were saved without uid= (27 of 28 scenes changed on open + save): KilnTools binds this.
	kiln_tools.load_uid_cache()
	# With the editor flag on, saving a scene with an unknown class deletes its data unless missing classes are kept. Never call Object.property_can_revert on scene nodes from here: it crashed the engine.
	kiln_tools.keep_missing_classes()
	view.scaling_3d_mode = Viewport.SCALING_3D_MODE_BILINEAR
	root.add_child(view)
	_strip_autoloads()
	RenderingServer.set_debug_generate_wireframes(true)
	debug_collisions_hint = false
	node_added.connect(_hide_editor_layer_from_game)
	debug_navigation_hint = false
	debug_paths_hint = false

func api(method: String, json: String) -> String:
	var a = null
	if json != "":
		a = JSON.parse_string(json)
	var name := "_api_" + method
	if not has_method(name):
		return JSON.stringify({"ok": false, "err": "unknown call " + method})
	if method != "cam3" and method != "stats" and method != "lint" and method != "complete" and method != "lookup" and method != "hint":
		lines_dirty = true
	return JSON.stringify(call(name, a))

func _api_particles(a):
	var n = _node(a[0])
	if n == null or not (n is GPUParticles3D or n is GPUParticles2D or n is CPUParticles3D or n is CPUParticles2D):
		return _err("Pick a particles node")
	var action: String = a[1]
	if action == "restart":
		n.restart()
		return _ok()
	if action == "bounds":
		if n is GPUParticles2D:
			var old_rect: Rect2 = n.visibility_rect
			var r: Rect2 = n.capture_rect()
			if r.size == Vector2.ZERO:
				return _err("No particles alive yet: let it play a moment, then try again")
			n.visibility_rect = r.grow(maxf(r.size.x, r.size.y) * 0.1)
			_record({"k": "prop", "obj": n, "name": "visibility_rect", "old": old_rect, "new": n.visibility_rect, "nomerge": true})
		elif n is GPUParticles3D:
			var old_box: AABB = n.visibility_aabb
			var b: AABB = n.capture_aabb()
			if b.size == Vector3.ZERO:
				return _err("No particles alive yet: let it play a moment, then try again")
			n.visibility_aabb = b.grow(b.get_longest_axis_size() * 0.1)
			_record({"k": "prop", "obj": n, "name": "visibility_aabb", "old": old_box, "new": n.visibility_aabb, "nomerge": true})
		else:
			return _err("Processor particles have no visibility box")
		dirty = true
		return _ok()
	if action == "to_cpu":
		if n == scene or not (n is GPUParticles3D or n is GPUParticles2D):
			return _err("Pick a graphics card particles node below the root")
		var made: Node = CPUParticles3D.new() if n is GPUParticles3D else CPUParticles2D.new()
		for p in made.get_property_list():
			if not (p.usage & PROPERTY_USAGE_STORAGE) or p.name in ["name", "owner", "scene_file_path", "script"]:
				continue
			if p.name in n and typeof(n.get(p.name)) == p.type:
				made.set(p.name, n.get(p.name))
		made.convert_from_particles(n)
		for group in n.get_groups():
			if not str(group).begins_with("_"):
				made.add_to_group(group, true)
		_ct_swap(n, made)
		_record({"k": "call", "obj": self, "old_method": "_ct_swap", "old_args": [made, n], "new_method": "_ct_swap", "new_args": [n, made]})
		return _ok({"path": _path(made)})
	var source = _node(a[2])
	if source == null or not (source is MeshInstance3D) or source.mesh == null or not (n is Node3D):
		return _err("Pick a mesh node with a mesh")
	var points: PackedVector3Array = _surface_points(source.mesh, n.global_transform.affine_inverse() * source.global_transform, int(a[3]))
	if points.is_empty():
		return _err("That mesh has no faces")
	if n is CPUParticles3D:
		var old_shape = n.emission_shape
		var old_points = n.emission_points
		n.emission_shape = CPUParticles3D.EMISSION_SHAPE_POINTS
		n.emission_points = points
		_record({"k": "multi", "entries": [{"k": "prop", "obj": n, "name": "emission_shape", "old": old_shape, "new": n.emission_shape, "nomerge": true}, {"k": "prop", "obj": n, "name": "emission_points", "old": old_points, "new": points, "nomerge": true}]})
		return _ok()
	var before = n.process_material
	if before != null and not (before is ParticleProcessMaterial):
		return _err("This effect uses its own particle shader")
	var material: ParticleProcessMaterial = before.duplicate() if before != null else ParticleProcessMaterial.new()
	var width: int = mini(points.size(), 2048)
	var image := Image.create(width, int(ceil(points.size() / float(width))), false, Image.FORMAT_RGBF)
	for i in points.size():
		image.set_pixel(i % width, i / width, Color(points[i].x, points[i].y, points[i].z))
	material.emission_shape = ParticleProcessMaterial.EMISSION_SHAPE_POINTS
	material.emission_point_texture = ImageTexture.create_from_image(image)
	material.emission_point_count = points.size()
	n.process_material = material
	_record({"k": "prop", "obj": n, "name": "process_material", "old": before, "new": material, "nomerge": true})
	return _ok()

func _surface_points(mesh: Mesh, into: Transform3D, count: int) -> PackedVector3Array:
	var faces: PackedVector3Array = mesh.get_faces()
	var totals := PackedFloat32Array()
	var total := 0.0
	for i in range(0, faces.size() - 2, 3):
		total += (faces[i + 1] - faces[i]).cross(faces[i + 2] - faces[i]).length() * 0.5
		totals.append(total)
	var out := PackedVector3Array()
	if total <= 0.0:
		return out
	var random := RandomNumberGenerator.new()
	random.seed = 1
	for _i in clampi(count, 1, 65536):
		var face: int = mini(totals.bsearch(random.randf() * total), totals.size() - 1)
		var u := sqrt(random.randf())
		var v := random.randf()
		var point: Vector3 = faces[face * 3] * (1.0 - u) + faces[face * 3 + 1] * (u * (1.0 - v)) + faces[face * 3 + 2] * (u * v)
		out.append(into * point)
	return out

func _api_editor_script(a):
	if scene == null:
		return _err("Open a scene first")
	var script := GDScript.new()
	script.source_code = str(a[0])
	if script.reload() != OK:
		return _err("The script does not compile here. Only get_scene() and the edited scene root are available.")
	var runner = script.new()
	if not runner.has_method("_run"):
		return _err("An editor script needs a _run() function")
	runner.set("_kiln_scene", scene)
	runner.call("_run")
	_own_new_nodes(scene)
	dirty = true
	return _ok({"msg": "Editor script ran. Its changes cannot be undone: reload the saved scene to go back."})

func _api_evaluate(a):
	var expression := Expression.new()
	if expression.parse(str(a[0])) != OK:
		return _err(expression.get_error_text())
	var result = expression.execute([], null, false, true)
	if expression.has_execute_failed():
		return _err(expression.get_error_text())
	return _ok({"result": var_to_str(result)})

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

func _api_mesh_collision(a):
	var n = _node(a[0])
	if not (n is MeshInstance3D) or n.mesh == null:
		return _err("Pick a mesh with a shape first")
	var mode: String = str(a[1])
	var shape: Shape3D
	if mode == "convex":
		shape = n.mesh.create_convex_shape(true, false)
	elif mode == "convex_simple":
		shape = n.mesh.create_convex_shape(true, true)
	else:
		shape = n.mesh.create_trimesh_shape()
	if shape == null:
		return _err("This mesh has no faces to build a shape from")
	var cs := CollisionShape3D.new()
	cs.shape = shape
	var made: Node3D
	var parent: Node
	if mode == "static":
		var body := StaticBody3D.new()
		body.name = "StaticBody3D"
		body.add_child(cs, true)
		parent = n
		made = body
	else:
		if n == scene:
			return _err("The scene root has no parent to put a sibling in")
		cs.transform = n.transform
		parent = n.get_parent()
		made = cs
	cs.name = "CollisionShape3D"
	parent.add_child(made, true)
	made.owner = scene
	cs.owner = scene
	_record({"k": "tree", "node": made, "parent": parent, "idx": made.get_index(), "present": true, "owned": [cs] if made != cs else []})
	dirty = true
	return _ok({"path": _path(made)})

func _api_mesh_outline(a):
	var n = _node(a[0])
	if not (n is MeshInstance3D) or n.mesh == null:
		return _err("Pick a mesh with a shape first")
	if n == scene:
		return _err("The scene root has no parent to put a sibling in")
	var outline: Mesh = n.mesh.create_outline(float(a[1]))
	if outline == null:
		return _err("This mesh has no faces to outline")
	var made := MeshInstance3D.new()
	made.name = "OutlineMesh"
	made.mesh = outline
	made.transform = n.transform
	var parent: Node = n.get_parent()
	parent.add_child(made, true)
	made.owner = scene
	_record({"k": "tree", "node": made, "parent": parent, "idx": made.get_index(), "present": true, "owned": []})
	dirty = true
	return _ok({"path": _path(made)})

func _api_hot_reload(a):
	var done := []
	for pth in a[0]:
		if not FileAccess.file_exists(pth):
			continue
		if not ResourceLoader.has_cached(pth):
			continue
		var sc = load(pth)
		if sc is GDScript:
			var src := FileAccess.get_file_as_string(pth)
			if sc.source_code == src and not export_renames.has(pth):
				continue
			sc.source_code = src
			var e: int = sc.reload(true)
			done.append({"path": pth, "ok": e == OK})
			if e == OK and export_renames.has(pth):
				var r: Array = export_renames[pth]
				export_renames.erase(pth)
				for pair in r[1]:
					var n = pair[0]
					if is_instance_valid(n) and r[0] in n:
						n.set(r[0], pair[1])
						dirty = true
	return _ok({"reloaded": done})

func _api_node_methods(a):
	var out := []
	if scene_packed != null:
		var st := scene_packed.get_state()
		for i in st.get_node_count():
			var np := str(st.get_node_path(i))
			if np != str(a[0]) and not (i == 0 and str(a[0]) == "."):
				continue
			for j in st.get_node_property_count(i):
				if st.get_node_property_name(i, j) == "script":
					var sc = st.get_node_property_value(i, j)
					if sc is Script:
						for m in sc.get_script_method_list():
							var nm := str(m.name)
							if not nm.begins_with("_") or nm.begins_with("_on_"):
								out.append(nm)
			break
	return {"methods": out}

func _player(path: String) -> AnimationPlayer:
	var n = _node(path)
	return n if n is AnimationPlayer else null

func _api_anims(a):
	var p := _player(a[0])
	if p == null:
		return _err("Not an AnimationPlayer")
	var out := []
	for nm in p.get_animation_list():
		var an: Animation = p.get_animation(nm)
		var tracks := []
		for i in an.get_track_count():
			var keys := []
			var vals := []
			var trs := []
			for k in an.track_get_key_count(i):
				keys.append(an.track_get_key_time(i, k))
				var kind: int = an.track_get_type(i)
				var kv = null if kind == Animation.TYPE_AUDIO else an.track_get_key_value(i, k)
				vals.append(float(kv) if typeof(kv) == TYPE_FLOAT or typeof(kv) == TYPE_INT else null)
				trs.append(an.track_get_key_transition(i, k))
			var texts := []
			var handles := []
			for k in an.track_get_key_count(i):
				texts.append(_key_text(an, i, k))
				if an.track_get_type(i) == Animation.TYPE_BEZIER:
					vals[k] = an.bezier_track_get_key_value(i, k)
					var left: Vector2 = an.bezier_track_get_key_in_handle(i, k)
					var right: Vector2 = an.bezier_track_get_key_out_handle(i, k)
					handles.append([left.x, left.y, right.x, right.y])
			var kind_now: int = an.track_get_type(i)
			var track := {"p": str(an.track_get_path(i)), "t": kind_now, "k": keys, "kv": vals, "kt": trs, "s": texts, "h": handles, "on": an.track_is_enabled(i), "interp": an.track_get_interpolation_type(i)}
			if kind_now == Animation.TYPE_VALUE:
				track["update"] = an.value_track_get_update_mode(i)
			tracks.append(track)
		out.append({"n": str(nm), "len": an.length, "loop": an.loop_mode != Animation.LOOP_NONE, "loop_mode": an.loop_mode, "step": an.step, "tracks": tracks})
	var libraries := []
	for library_name in p.get_animation_library_list():
		var library: AnimationLibrary = p.get_animation_library(library_name)
		var names := []
		for item in library.get_animation_list():
			names.append(str(item))
		libraries.append({"name": str(library_name), "path": library.resource_path, "anims": names})
	return _ok({"anims": out, "libraries": libraries, "autoplay": p.autoplay, "root_motion": str(p.root_motion_track)})

func _key_text(an: Animation, track: int, key: int) -> String:
	match an.track_get_type(track):
		Animation.TYPE_METHOD:
			return str(an.method_track_get_name(track, key)) + " " + var_to_str(an.method_track_get_params(track, key)).replace("\n", " ")
		Animation.TYPE_BEZIER:
			return str(an.bezier_track_get_key_value(track, key))
		Animation.TYPE_AUDIO:
			var stream = an.audio_track_get_key_stream(track, key)
			return stream.resource_path if stream != null else ""
		Animation.TYPE_ANIMATION:
			return str(an.animation_track_get_key_animation(track, key))
	return var_to_str(an.track_get_key_value(track, key)).replace("\n", " ")

func _anim_of(a: Array) -> Animation:
	var p := _player(a[0])
	return p.get_animation(a[1]) if p != null and p.has_animation(a[1]) else null

func _api_anim_add_track(a):
	var an := _anim_of(a)
	var p := _player(a[0])
	var target = _node(a[3])
	if an == null or target == null:
		return _err("Pick an animation and a node")
	var kind: int = int(a[2])
	var base: String = str(p.get_node(p.root_node).get_path_to(target))
	var extra: String = str(a[4]).strip_edges()
	var path: String = base
	if kind == Animation.TYPE_VALUE or kind == Animation.TYPE_BEZIER or kind == Animation.TYPE_BLEND_SHAPE:
		if extra == "":
			return _err("Type the property or blend shape name")
		path = base + ":" + extra
	elif extra != "" and (kind == Animation.TYPE_POSITION_3D or kind == Animation.TYPE_ROTATION_3D or kind == Animation.TYPE_SCALE_3D):
		path = base + ":" + extra
	if kind in [Animation.TYPE_POSITION_3D, Animation.TYPE_ROTATION_3D, Animation.TYPE_SCALE_3D] and not (target is Node3D):
		return _err("That track type needs a 3D node")
	if kind == Animation.TYPE_BLEND_SHAPE and not (target is MeshInstance3D):
		return _err("Blend shape tracks need a mesh node")
	if kind == Animation.TYPE_AUDIO and not (target is AudioStreamPlayer or target is AudioStreamPlayer2D or target is AudioStreamPlayer3D):
		return _err("Audio tracks need a sound player node")
	if kind == Animation.TYPE_ANIMATION and not (target is AnimationPlayer):
		return _err("Animation tracks need another animator node")
	if an.find_track(NodePath(path), kind) >= 0:
		return _err("That track is already there")
	var index: int = an.add_track(kind)
	an.track_set_path(index, NodePath(path))
	_record({"k": "call", "obj": self, "label": "track", "old_method": "_anim_drop_track", "old_args": [an, path, kind], "new_method": "_anim_add_back", "new_args": [an, path, kind]})
	return _ok()

func _anim_drop_track(an: Animation, path: String, kind: int):
	var index: int = an.find_track(NodePath(path), kind)
	if index >= 0:
		an.remove_track(index)

func _anim_add_back(an: Animation, path: String, kind: int):
	an.track_set_path(an.add_track(kind), NodePath(path))

func _api_anim_track(a):
	var an := _anim_of(a)
	var index: int = int(a[2])
	if an == null or index < 0 or index >= an.get_track_count():
		return _err("No such track")
	var action: String = a[3]
	var before: Animation = an.duplicate(true)
	if action == "remove":
		an.remove_track(index)
	elif action == "enabled":
		an.track_set_enabled(index, bool(a[4]))
	elif action == "interp":
		an.track_set_interpolation_type(index, int(a[4]))
	elif action == "update":
		an.value_track_set_update_mode(index, int(a[4]))
	elif action == "up" and index > 0:
		an.track_move_up(index)
	elif action == "down" and index + 1 < an.get_track_count():
		an.track_move_down(index)
	_record_anim(an, before)
	return _ok()

func _api_anim_insert(a):
	var existing := _anim_of(a)
	var before: Animation = existing.duplicate(true) if existing != null else null
	var reply = _anim_insert_raw(a)
	if before != null and not (reply is Dictionary and reply.get("ok") == false):
		_record_anim(existing, before)
	return reply

func _anim_insert_raw(a):
	var an := _anim_of(a)
	var p := _player(a[0])
	var index: int = int(a[2])
	if an == null or index < 0 or index >= an.get_track_count():
		return _err("No such track")
	var time: float = float(a[3])
	var text: String = str(a[4]).strip_edges()
	var path: NodePath = an.track_get_path(index)
	var target = p.get_node(p.root_node).get_node_or_null(NodePath(str(path.get_concatenated_names())))
	var property: String = str(path.get_concatenated_subnames())
	var kind: int = an.track_get_type(index)
	if kind != Animation.TYPE_AUDIO and kind != Animation.TYPE_METHOD and kind != Animation.TYPE_ANIMATION and target == null:
		return _err("The node of this track is gone")
	match kind:
		Animation.TYPE_VALUE:
			an.track_insert_key(index, time, str_to_var(text) if text != "" else target.get_indexed(NodePath(property)))
		Animation.TYPE_BEZIER:
			var number: float = float(text) if text != "" else float(target.get_indexed(NodePath(property)))
			an.bezier_track_insert_key(index, time, number, Vector2(-0.15, 0), Vector2(0.15, 0))
		Animation.TYPE_POSITION_3D:
			an.position_track_insert_key(index, time, str_to_var(text) if text != "" else (target.get_bone_pose_position(target.find_bone(property)) if property != "" and target is Skeleton3D else target.position))
		Animation.TYPE_ROTATION_3D:
			an.rotation_track_insert_key(index, time, str_to_var(text) if text != "" else (target.get_bone_pose_rotation(target.find_bone(property)) if property != "" and target is Skeleton3D else target.quaternion))
		Animation.TYPE_SCALE_3D:
			an.scale_track_insert_key(index, time, str_to_var(text) if text != "" else (target.get_bone_pose_scale(target.find_bone(property)) if property != "" and target is Skeleton3D else target.scale))
		Animation.TYPE_BLEND_SHAPE:
			an.blend_shape_track_insert_key(index, time, float(text) if text != "" else float(target.get("blend_shapes/" + property)))
		Animation.TYPE_METHOD:
			if text == "":
				return _err("Type the method name, with any values after it")
			var name: String = text.get_slice(" ", 0)
			var rest: String = text.substr(name.length()).strip_edges()
			var args = str_to_var(rest) if rest.begins_with("[") else []
			an.track_insert_key(index, time, {"method": StringName(name), "args": args if args is Array else []})
		Animation.TYPE_AUDIO:
			var stream = load(text) if text.begins_with("res://") else null
			if not (stream is AudioStream):
				return _err("Pick a sound file")
			an.audio_track_insert_key(index, time, stream)
		Animation.TYPE_ANIMATION:
			if text == "":
				return _err("Type the name of the animation to play")
			an.animation_track_insert_key(index, time, StringName(text))
	dirty = true
	return _ok()

func _api_anim_key_value(a):
	var an := _anim_of(a)
	var index: int = int(a[2])
	var key: int = int(a[3])
	if an == null or index >= an.get_track_count() or key >= an.track_get_key_count(index):
		return _err("No such key")
	var time: float = an.track_get_key_time(index, key)
	var transition: float = an.track_get_key_transition(index, key)
	var kind: int = an.track_get_type(index)
	if kind == Animation.TYPE_BEZIER:
		var kept: Animation = an.duplicate(true)
		an.bezier_track_set_key_value(index, key, float(a[4]))
		_record_anim(an, kept)
		return _ok()
	if kind == Animation.TYPE_METHOD or kind == Animation.TYPE_AUDIO or kind == Animation.TYPE_ANIMATION:
		var whole: Animation = an.duplicate(true)
		an.track_remove_key(index, key)
		var reply = _anim_insert_raw([a[0], a[1], index, time, a[4]])
		if reply is Dictionary and reply.get("ok") == false:
			_anim_restore(an, whole)
		else:
			_record_anim(an, whole)
		return reply
	var value = str_to_var(str(a[4]))
	if value == null:
		return _err("Could not read that value")
	var old = an.track_get_key_value(index, key)
	an.track_set_key_value(index, key, value)
	an.track_set_key_transition(index, key, transition)
	_record({"k": "call", "obj": an, "label": "keys", "old_method": "track_set_key_value", "old_args": [index, key, old], "new_method": "track_set_key_value", "new_args": [index, key, value]})
	return _ok()

func _api_anim_handle(a):
	var an := _anim_of(a)
	var index: int = int(a[2])
	var key: int = int(a[3])
	if an == null or index >= an.get_track_count() or an.track_get_type(index) != Animation.TYPE_BEZIER:
		return _err("Not a bezier track")
	var handle := Vector2(a[5], a[6])
	var before: Animation = an.duplicate(true)
	if str(a[4]) == "in":
		an.bezier_track_set_key_in_handle(index, key, Vector2(minf(handle.x, 0.0), handle.y))
	else:
		an.bezier_track_set_key_out_handle(index, key, Vector2(maxf(handle.x, 0.0), handle.y))
	_record_anim(an, before)
	return _ok()

func _api_anim_settings(a):
	var p := _player(a[0])
	if p == null:
		return _err("Not an AnimationPlayer")
	var key: String = a[2]
	if key == "autoplay":
		p.autoplay = str(a[3])
	elif key == "root_motion":
		p.root_motion_track = NodePath(str(a[3]))
	else:
		var an := _anim_of(a)
		if an == null:
			return _err("No animation")
		var before: Animation = an.duplicate(true)
		if key == "loop":
			an.loop_mode = int(a[3])
		elif key == "step":
			an.step = float(a[3])
		_record_anim(an, before)
	dirty = true
	return _ok()

func _own_library(library: AnimationLibrary):
	if library.resource_path != "" and not library.resource_path.contains("::"):
		ResourceSaver.save(library, library.resource_path)

func _api_anim_library(a):
	var p := _player(a[0])
	if p == null:
		return _err("Not an AnimationPlayer")
	var action: String = a[1]
	var library_name := StringName(str(a[2]))
	var item := StringName(str(a[3]))
	var value: String = str(a[4])
	if action == "add":
		if p.has_animation_library(library_name):
			return _err("A library with that name is already here")
		p.add_animation_library(library_name, AnimationLibrary.new())
	elif action == "load":
		var found = load(value)
		if not (found is AnimationLibrary):
			return _err("That file is not an animation library")
		if p.has_animation_library(library_name):
			return _err("A library with that name is already here")
		p.add_animation_library(library_name, found)
	else:
		if not p.has_animation_library(library_name):
			return _err("No such library")
		var library: AnimationLibrary = p.get_animation_library(library_name)
		if action == "remove":
			p.remove_animation_library(library_name)
		elif action == "save":
			var error: int = ResourceSaver.save(library, value)
			if error != OK:
				return _err("Could not save: " + error_string(error))
			library.take_over_path(value)
		elif action == "rename_library":
			p.rename_animation_library(library_name, StringName(value))
		elif action == "delete" and library.has_animation(item):
			library.remove_animation(item)
			_own_library(library)
		elif action == "rename" and library.has_animation(item) and value != "" and not library.has_animation(value):
			library.rename_animation(item, StringName(value))
			_own_library(library)
		elif action == "duplicate" and library.has_animation(item):
			var copy := str(item) + "_copy"
			while library.has_animation(copy):
				copy += "_copy"
			library.add_animation(StringName(copy), library.get_animation(item).duplicate(true))
			_own_library(library)
		elif action == "move" and library.has_animation(item) and p.has_animation_library(StringName(value)):
			var target: AnimationLibrary = p.get_animation_library(StringName(value))
			if target.has_animation(item):
				return _err("That library already has an animation with this name")
			target.add_animation(item, library.get_animation(item))
			library.remove_animation(item)
			_own_library(library)
			_own_library(target)
		else:
			return _err("Could not do that")
	dirty = true
	return _ok()

var ghost_rects := []
var ghost_job := {}

func _clear_ghosts():
	for rect in ghost_rects:
		if is_instance_valid(rect):
			rect.queue_free()
	ghost_rects = []
	ghost_job = {}
	if onion_on:
		onion_on = false
		_set_composite()

func _api_onion(a):
	var p := _player(a[0])
	_clear_ghosts()
	if p == null or not bool(a[2]) or not p.has_animation(a[1]) or DisplayServer.get_name() == "headless":
		return _ok()
	onion_on = true
	_set_composite()
	var now: float = float(a[3])
	var step: float = maxf(float(a[4]), 0.01)
	var count: int = clampi(int(a[5]), 1, 4)
	var times := []
	for i in range(count, 0, -1):
		if now - step * i >= 0.0:
			times.append([now - step * i, Color(1.0, 0.45, 0.35, 0.34 / float(i))])
		if now + step * i <= p.get_animation(a[1]).length:
			times.append([now + step * i, Color(0.35, 0.65, 1.0, 0.28 / float(i))])
	ghost_job = {"player": a[0], "anim": a[1], "now": now, "times": times, "wait": 0, "pending": null, "pictures": []}
	return _ok()

func _tick_ghosts():
	if ghost_job.is_empty():
		return
	if ghost_job["wait"] > 0:
		ghost_job["wait"] -= 1
		return
	var p := _player(ghost_job["player"])
	if p == null:
		ghost_job = {}
		return
	if ghost_job["pending"] != null:
		var image: Image = view.get_texture().get_image()
		if image != null and not image.is_empty():
			ghost_job["pictures"].append([image, ghost_job["pending"]])
		ghost_job["pending"] = null
	if not ghost_job["times"].is_empty():
		var next: Array = ghost_job["times"].pop_front()
		p.seek(next[0], true)
		ghost_job["pending"] = next[1]
		ghost_job["wait"] = 2
		lines_dirty = true
		return
	p.seek(ghost_job["now"], true)
	for entry in ghost_job["pictures"]:
		var rect := TextureRect.new()
		rect.texture = ImageTexture.create_from_image(entry[0])
		rect.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		rect.stretch_mode = TextureRect.STRETCH_SCALE
		rect.modulate = entry[1]
		rect.size = Vector2(view.size)
		rect.set_meta("kiln_ghost", true)
		quadv.add_child(rect)
		ghost_rects.append(rect)
	ghost_job = {}

func _api_anim_new(a):
	var p := _player(a[0])
	if p == null:
		return _err("Not an AnimationPlayer")
	var lib: AnimationLibrary = null
	if p.has_animation_library(""):
		lib = p.get_animation_library("")
	if lib == null:
		lib = AnimationLibrary.new()
		p.add_animation_library("", lib)
	var an := Animation.new()
	an.length = float(a[2])
	lib.add_animation(a[1], an)
	dirty = true
	return _ok()

func _api_anim_seek(a):
	var p := _player(a[0])
	if p == null:
		return _err("Not an AnimationPlayer")
	if p.has_animation(a[1]):
		p.assigned_animation = a[1]
		p.seek(float(a[2]), true)
	return _ok()

func _api_anim_key(a):
	var p := _player(a[0])
	var tgt = _node(a[2])
	if p == null or tgt == null or not p.has_animation(a[1]):
		return _err("Pick an animation and a node")
	var an: Animation = p.get_animation(a[1])
	var np := NodePath(str(p.get_node(p.root_node).get_path_to(tgt)) + ":" + a[3])
	var before: Animation = an.duplicate(true)
	var ti := an.find_track(np, Animation.TYPE_VALUE)
	if ti < 0:
		ti = an.add_track(Animation.TYPE_VALUE)
		an.track_set_path(ti, np)
	an.track_insert_key(ti, float(a[4]), tgt.get(a[3]))
	_record_anim(an, before)
	return _ok()

func _api_anim_len(a):
	var p := _player(a[0])
	if p == null or not p.has_animation(a[1]):
		return _err("No animation")
	var an: Animation = p.get_animation(a[1])
	var before: Animation = an.duplicate(true)
	an.length = float(a[2])
	_record_anim(an, before)
	return _ok()
var autoload_nodes := []
var edit_groups := []

func _stash_edit_groups():
	edit_groups.clear()
	if scene == null:
		return
	var stack := [scene]
	while not stack.is_empty():
		var n: Node = stack.pop_back()
		var gs := []
		for g in n.get_groups():
			if not str(g).begins_with("_"):
				gs.append(g)
		if not gs.is_empty():
			edit_groups.append([n, gs])
			for g in gs:
				n.remove_from_group(g)
		for c in n.get_children():
			stack.append(c)

func _restore_edit_groups():
	for e in edit_groups:
		if is_instance_valid(e[0]):
			for g in e[1]:
				e[0].add_to_group(g, true)
	edit_groups.clear()

func _strip_autoloads():
	for p in ProjectSettings.get_property_list():
		var pn: String = p.name
		if pn.begins_with("autoload/"):
			var old := root.get_node_or_null(pn.substr(9))
			if old != null:
				root.remove_child(old)
				old.queue_free()

func _free_autoloads():
	for a in autoload_nodes:
		if is_instance_valid(a):
			if a.get_parent() != null:
				a.get_parent().remove_child(a)
			a.free()
	autoload_nodes.clear()

func _reload_autoloads():
	for p in ProjectSettings.get_property_list():
		var pn: String = p.name
		if not pn.begins_with("autoload/"):
			continue
		var aname := pn.substr(9)
		var path := str(ProjectSettings.get_setting(pn))
		path = path.trim_prefix("*")
		var old := root.get_node_or_null(aname)
		if old != null:
			root.remove_child(old)
			old.queue_free()
		var res = ResourceLoader.load(path, "", ResourceLoader.CACHE_MODE_REPLACE_DEEP)
		if res == null:
			continue
		var node: Node = res.instantiate() if res is PackedScene else res.new()
		node.name = aname
		root.add_child(node)
		autoload_nodes.append(node)

func _script_files(dir: String, out: Array) -> void:
	var d := DirAccess.open(dir)
	if d == null:
		return
	d.list_dir_begin()
	var n := d.get_next()
	while n != "":
		if not n.begins_with("."):
			if d.current_is_dir():
				_script_files(dir.path_join(n), out)
			elif n.get_extension() == "gd":
				out.append(dir.path_join(n))
		n = d.get_next()
	d.list_dir_end()

func _refresh_scripts() -> void:
	var files: Array = []
	_script_files("res://", files)
	for p in files:
		if ResourceLoader.has_cached(p):
			var sc = ResourceLoader.load(p, "", ResourceLoader.CACHE_MODE_REUSE)
			if sc is Script:
				var src := FileAccess.get_file_as_string(p)
				if sc.source_code != src:
					sc.source_code = src
					sc.reload()

var graphics_before := {}

## Shows a graphics preset in the Stage view: anti-aliasing, 3D scale and the scene's environment effects. Null restores.
func _api_graphics_preview(a):
	var settings = a[0] if a.size() > 0 else null
	if view == null:
		return _err("No view")
	var env_nodes: Array = view.find_children("*", "WorldEnvironment", true, false)
	if settings == null or not (settings is Dictionary):
		if not graphics_before.is_empty():
			view.msaa_3d = graphics_before["msaa_3d"]
			view.screen_space_aa = graphics_before["screen_space_aa"]
			view.use_taa = graphics_before["use_taa"]
			view.scaling_3d_scale = graphics_before["scale"]
			for entry in graphics_before.get("env", []):
				if is_instance_valid(entry[0]) and entry[0].environment != null:
					entry[0].environment.set(entry[1], entry[2])
			graphics_before = {}
		return _ok()
	if graphics_before.is_empty():
		graphics_before = {"msaa_3d": view.msaa_3d, "screen_space_aa": view.screen_space_aa, "use_taa": view.use_taa, "scale": view.scaling_3d_scale, "env": []}
	var aa := "rendering/anti_aliasing/quality/"
	view.msaa_3d = int(float(settings.get(aa + "msaa_3d", 0))) as Viewport.MSAA
	view.screen_space_aa = int(float(settings.get(aa + "screen_space_aa", 0))) as Viewport.ScreenSpaceAA
	view.use_taa = str(settings.get(aa + "use_taa", "false")) == "true"
	view.scaling_3d_scale = clampf(float(settings.get("rendering/scaling_3d/scale", 1.0)), 0.25, 2.0)
	for holder in env_nodes:
		var env: Environment = holder.environment
		if env == null:
			continue
		for key in ["ssao", "glow", "ssr", "ssil", "sdfgi", "volumetric_fog"]:
			if settings.has("kiln/env/" + key) and str(settings["kiln/env/" + key]) == "false" and env.get(key + "_enabled") == true:
				graphics_before["env"].append([holder, key + "_enabled", true])
				env.set(key + "_enabled", false)
	return _ok()

var run_opts: Dictionary = {}

func _api_run_opts(a):
	run_opts = a[0]
	return _ok()

func _apply_run_opts() -> void:
	debug_collisions_hint = bool(run_opts.get("collisions", false))
	debug_paths_hint = bool(run_opts.get("paths", false))
	debug_navigation_hint = bool(run_opts.get("navigation", false))
var load_path := ""

func _api_play(a):
	paused = false
	_apply_run_opts()
	_api_stop(null)
	_refresh_scripts()
	load_path = str(a[0])
	var e := ResourceLoader.load_threaded_request(load_path, "PackedScene", true, ResourceLoader.CACHE_MODE_REPLACE_DEEP)
	if e != OK:
		return _err("Could not load " + load_path + ". Open the Output tab for the error.")
	loading = true
	capture = "root"
	return _ok({"loading": true})

func _poll_load() -> void:
	var progress := []
	var st := ResourceLoader.load_threaded_get_status(load_path, progress)
	if st == ResourceLoader.THREAD_LOAD_IN_PROGRESS:
		return
	loading = false
	var ps = null
	if st == ResourceLoader.THREAD_LOAD_LOADED:
		ps = ResourceLoader.load_threaded_get(load_path)
	if ps == null or not (ps is PackedScene):
		printerr("ERROR: Could not load " + load_path + " (a script or asset in this scene has a problem).")
		capture = "KilnQuad" if _composite() else "KilnView"
		print("\u0001KILN GAMEQUIT")
		return
	_free_autoloads()
	_stash_edit_groups()
	_reload_autoloads()
	root.size = game_px if (dual and game_px.x > 0) else size
	var inst: Node = ps.instantiate()
	root.add_child(inst)
	current_scene = inst
	capture = "root"
	playing = true

# Input state (pressed keys, actions, mouse mode) lives in this process and survives Stop/Play, so Stop releases everything here. Key releases sent after Stop go to the Stage viewport, not to Input.
func _release_pressed() -> void:
	for c in range(32, 127) + range(4194304, 4194304 + 256):
		if Input.is_key_pressed(c) or Input.is_physical_key_pressed(c):
			var ev := InputEventKey.new()
			ev.keycode = c
			ev.physical_keycode = c
			ev.pressed = false
			Input.parse_input_event(ev)
	for b in range(1, 10):
		if Input.is_mouse_button_pressed(b):
			var mb := InputEventMouseButton.new()
			mb.button_index = b
			mb.pressed = false
			mb.position = Vector2.ZERO
			Input.parse_input_event(mb)
	Input.flush_buffered_events()
	for act in InputMap.get_actions():
		Input.action_release(act)

func _api_stop(_a):
	paused = false
	loading = false
	if playing:
		_release_pressed()
		Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
		var cs: Node = current_scene
		if cs != null:
			if cs.get_parent() != null:
				cs.get_parent().remove_child(cs)
			cs.free()
			current_scene = null
			playing = false
		_free_autoloads()
		_restore_edit_groups()
	capture = "KilnQuad" if _composite() else "KilnView"
	return _ok()

func _api_play_tree(_a):
	if not playing or current_scene == null:
		return {"tree": null}
	return {"tree": _rtree(current_scene, current_scene)}

func _rtree(n: Node, r: Node) -> Dictionary:
	var d := {"n": str(n.name), "c": n.get_class(), "p": str(r.get_path_to(n)), "k": []}
	for c in n.get_children():
		d["k"].append(_rtree(c, r))
	return d

func _api_play_props(a):
	if not playing or current_scene == null:
		return _err("Not playing")
	var r := current_scene
	var n = r if a[0] == "." else r.get_node_or_null(a[0])
	if n == null:
		return _err("Gone")
	var out := []
	for p in n.get_property_list():
		if (p.usage & PROPERTY_USAGE_EDITOR) and not (p.usage & PROPERTY_USAGE_CATEGORY) and not (p.usage & PROPERTY_USAGE_GROUP):
			out.append({"n": p.name, "t": p.type, "s": _show(n.get(p.name), p.type)})
	return _ok({"props": out})

func _api_lint(a):
	return _ok({"diags": kiln_lint.validate(str(a[0]), str(a[1]))})

func _api_complete(a):
	return _ok({"result": kiln_lint.complete(str(a[0]), str(a[1]), int(a[2]), int(a[3]))})

func _api_hint(a):
	return _ok({"hint": str(kiln_lint.hint(str(a[0]), str(a[1]), int(a[2]), int(a[3])))})

func _api_lookup(a):
	return _ok({"result": kiln_lint.lookup(str(a[0]), str(a[1]), int(a[2]), int(a[3]), str(a[4]))})

func _api_warning_settings(a):
	var prefix := "debug/gdscript/warnings/"
	var levels: Dictionary = a.get("levels", {})
	for entry in ProjectSettings.get_property_list():
		var setting := str(entry.name)
		if not setting.begins_with(prefix) or setting == prefix + "enable" or setting == prefix + "directory_rules":
			continue
		var key := setting.trim_prefix(prefix)
		if levels.has(key):
			ProjectSettings.set_setting(setting, int(levels[key]))
		else:
			ProjectSettings.set_setting(setting, ProjectSettings.property_get_revert(setting))
	ProjectSettings.set_setting(prefix + "enable", bool(a.get("enable", true)))
	var rules: Variant = a.get("rules", null)
	if rules is Dictionary:
		ProjectSettings.set_setting(prefix + "directory_rules", rules)
	else:
		ProjectSettings.set_setting(prefix + "directory_rules", ProjectSettings.property_get_revert(prefix + "directory_rules"))
	ProjectSettings.emit_signal("settings_changed")
	return _ok()

func _process(_delta: float) -> bool:
	_tick_ghosts()
	_tick_thumbs()
	if loading:
		_poll_load()
	_run_tool_scripts(_delta)
	env_tick += 1
	if env_tick % 20 == 0:
		_refresh_env()
	if view != null:
		frame_ms = frame_ms * 0.9 + _delta * 1000.0 * 0.1
		var lowered: float = 1.0
		if (Time.get_ticks_msec() - cam_tick) < 220:
			if move_mode == 0:
				lowered = 0.6
			elif move_mode == 1 and frame_ms > 18.0:
				lowered = 0.75
		var want_scale: float = lowered
		if absf(view.scaling_3d_scale - want_scale) > 0.01:
			view.scaling_3d_scale = want_scale
	if pause_after:
		if step_armed:
			paused = true
			pause_after = false
			step_armed = false
		else:
			step_armed = true
	if scene == null or view == null:
		return false
	_tick_cameras()
	var now: int = Time.get_ticks_msec()
	var moving: bool = (now - cam_tick) < 300
	if lines_dirty or (not moving and now - lines_at > 700):
		lines_dirty = false
		lines_at = now
		_tick_gizmo2()
		if cam3 != null and scene is Node3D:
			_tick_lines3()
	return false

var pause_after: bool = false
var step_armed: bool = false

func _api_pause(a):
	paused = bool(a[0])
	pause_after = false
	step_armed = false
	return _ok({"paused": paused})

func _api_step(_a):
	paused = false
	pause_after = true
	step_armed = false
	return _ok()

func _api_export_meshlib(a):
	if scene == null:
		return _err("Open a scene first")
	var lib := MeshLibrary.new()
	var id: int = 0
	for c in scene.get_children():
		if c is MeshInstance3D and c.mesh != null:
			lib.create_item(id)
			lib.set_item_name(id, str(c.name))
			lib.set_item_mesh(id, c.mesh)
			lib.set_item_mesh_transform(id, c.transform)
			var shapes: Array = []
			for body in c.get_children():
				if body is StaticBody3D:
					for cs in body.get_children():
						if cs is CollisionShape3D and cs.shape != null:
							shapes.append(cs.shape)
							shapes.append(cs.transform)
			if shapes.size() > 0:
				lib.set_item_shapes(id, shapes)
			id += 1
	if id == 0:
		return _err("This scene has no MeshInstance3D children to turn into tiles")
	var err: int = ResourceSaver.save(lib, str(a[0]))
	if err != OK:
		return _err("Could not save the MeshLibrary (error " + str(err) + ")")
	return _ok({"msg": "Wrote " + str(a[0]) + " with " + str(id) + " tile" + ("" if id == 1 else "s")})

func _api_gm_info(a):
	var n = _node(str(a[0]))
	if not (n is GridMap):
		return _err("Not a GridMap")
	var items: Array = []
	if n.mesh_library != null:
		for id in n.mesh_library.get_item_list():
			items.append({"id": id, "name": n.mesh_library.get_item_name(id)})
	return _ok({"items": items, "used": n.get_used_cells().size(), "cell": [n.cell_size.x, n.cell_size.y, n.cell_size.z]})

func _api_gm_paint(a):
	# [path, screen x, screen y, item, erase, floor]
	var n = _node(str(a[0]))
	if not (n is GridMap) or cam3 == null:
		return _err("Not a GridMap")
	var sx: float = float(a[1])
	var sy: float = float(a[2])
	var ro: Vector3 = cam3.project_ray_origin(Vector2(sx, sy))
	var rd: Vector3 = cam3.project_ray_normal(Vector2(sx, sy))
	var plane_y: float = n.global_position.y + float(a[5]) * n.cell_size.y
	if absf(rd.y) < 0.0001:
		return _ok({"hit": false})
	var t: float = (plane_y - ro.y) / rd.y
	if t < 0.0:
		return _ok({"hit": false})
	var p: Vector3 = ro + rd * t
	var cell: Vector3i = n.local_to_map(n.to_local(Vector3(p.x, plane_y + n.cell_size.y * 0.5, p.z)))
	var old_item: int = n.get_cell_item(cell)
	var old_orient: int = n.get_cell_item_orientation(cell)
	var new_item: int = -1 if bool(a[4]) else int(a[3])
	var turns: int = int(a[6]) if a.size() > 6 else 0
	var orient: int = n.get_orthogonal_index_from_basis(Basis(Vector3.UP, PI * 0.5 * turns))
	if old_item == new_item and (new_item < 0 or old_orient == orient):
		return _ok({"hit": true, "same": true, "cell": [cell.x, cell.y, cell.z]})
	n.set_cell_item(cell, new_item, orient)
	_record({"k": "call", "obj": n, "label": "gridmap", "old_method": "set_cell_item", "old_args": [cell, old_item, old_orient], "new_method": "set_cell_item", "new_args": [cell, new_item, orient]})
	return _ok({"hit": true, "cell": [cell.x, cell.y, cell.z]})

func _gm_cell(n: GridMap, at: Vector2, floor_level: int) -> Variant:
	var ro: Vector3 = cam3.project_ray_origin(at)
	var rd: Vector3 = cam3.project_ray_normal(at)
	var plane_y: float = n.global_position.y + float(floor_level) * n.cell_size.y
	if absf(rd.y) < 0.0001 or (plane_y - ro.y) / rd.y < 0.0:
		return null
	var p: Vector3 = ro + rd * ((plane_y - ro.y) / rd.y)
	return n.local_to_map(n.to_local(Vector3(p.x, plane_y + n.cell_size.y * 0.5, p.z)))

func _api_gm_box(a):
	var n = _node(str(a[0]))
	if not (n is GridMap) or cam3 == null:
		return _err("Not a GridMap")
	var from = _gm_cell(n, Vector2(a[1], a[2]), int(a[6]))
	var to = _gm_cell(n, Vector2(a[3], a[4]), int(a[6]))
	if from == null or to == null:
		return _err("That is above the floor level")
	var item: int = -1 if bool(a[5]) else int(a[7])
	var orient: int = n.get_orthogonal_index_from_basis(Basis(Vector3.UP, PI * 0.5 * int(a[8])))
	var entries := []
	var count := 0
	for x in range(mini(from.x, to.x), maxi(from.x, to.x) + 1):
		for z in range(mini(from.z, to.z), maxi(from.z, to.z) + 1):
			var cell := Vector3i(x, from.y, z)
			count += 1
			if count > 20000:
				break
			var old_item: int = n.get_cell_item(cell)
			var old_orient: int = n.get_cell_item_orientation(cell)
			n.set_cell_item(cell, item, orient)
			entries.append({"k": "call", "obj": n, "label": "gridmap", "old_method": "set_cell_item", "old_args": [cell, old_item, old_orient], "new_method": "set_cell_item", "new_args": [cell, item, orient]})
	_record({"k": "multi", "entries": entries})
	return _ok()

func _api_bake(a):
	var n = _node(a[0])
	if n == null or scene_path == "":
		return _err("Save the scene first")
	var stem: String = scene_path.get_basename() + "_" + str(n.name).to_snake_case()
	if n is OccluderInstance3D:
		var result: int = kiln_tools.bake_occluder(n, scene, stem + ".occluder.tres")
		if result != 0:
			return _err(["", "No scene root", "No meshes to bake from", "Could not save the occluder", "No meshes to bake from", "Occlusion needs a scene saved in the project", "The bake mask hides every mesh"][clampi(result, 0, 6)])
		dirty = true
		return _ok({"msg": "Occluder baked"})
	if n is LightmapGI:
		# ResourceLoader::import is only set by the editor, so lightmap.patch saves the baked layers as a .atlas.res Texture2DArray instead of importing them.
		var outcome: int = kiln_tools.bake_lightmap(n, scene, stem + ".lmbake")
		if outcome != 0:
			return _err("The lightmap bake stopped with code " + str(outcome) + ". Meshes need a second UV set (import with static lightmaps) and Light baking set to Static.")
		dirty = true
		return _ok({"msg": "Lightmap baked"})
	if n is VoxelGI:
		n.bake(scene)
		dirty = true
		return _ok({"msg": "Voxel lighting baked"})
	if n is CSGShape3D:
		if not n.is_root_shape():
			return _err("Pick the top node of the CSG shape")
		var mesh: ArrayMesh = n.bake_static_mesh()
		if mesh == null or mesh.get_surface_count() == 0:
			return _err("That CSG shape is empty")
		var made := MeshInstance3D.new()
		made.name = str(n.name) + "Mesh"
		made.mesh = mesh
		var parent: Node = n.get_parent() if n != scene else n
		parent.add_child(made, true)
		made.owner = scene
		made.transform = n.transform if n != scene else Transform3D.IDENTITY
		_record({"k": "tree", "node": made, "parent": parent, "idx": made.get_index(), "present": true, "owned": []})
		return _ok({"msg": "Made " + str(made.name) + " from the CSG shape"})
	return _err("Nothing to bake on this node")

func _api_play_eval(a):
	var n: Node = _pnode(str(a[0]))
	if n == null:
		return {"ok": false, "s": "pick a running part first"}
	var e: Expression = Expression.new()
	if e.parse(str(a[1])) != OK:
		return {"ok": false, "s": e.get_error_text()}
	var r = e.execute([], n, false)
	if e.has_execute_failed():
		return {"ok": false, "s": e.get_error_text()}
	return {"ok": true, "s": _show(r, typeof(r))}
var play_undo: Array = []
var play_start: Dictionary = {}

func _api_dual(a):
	dual = bool(a[0])
	return _ok({"dual": dual})

func _pnode(path: String) -> Node:
	if not playing or current_scene == null:
		return null
	if path == "." or path == "":
		return current_scene
	return current_scene.get_node_or_null(path)

func _api_play_set(a):
	var o: Node = _pnode(str(a[0]))
	if o == null:
		return _err("Gone")
	var old = o.get(str(a[1]))
	var nv = _parse(o, str(a[1]), str(a[2]))
	if typeof(nv) == TYPE_NIL and str(a[2]) != "" and typeof(old) != TYPE_OBJECT:
		return _err("Could not read that value")
	o.set(str(a[1]), nv)
	play_undo.append({"obj": o, "name": str(a[1]), "old": old})
	return {"s": _show(o.get(str(a[1])), typeof(o.get(str(a[1]))))}

func _play_canvas_point(n: CanvasItem, shown: Vector2) -> Vector2:
	var shown_by: Transform2D = n.get_viewport().get_final_transform() * n.get_viewport().get_canvas_transform()
	return shown_by.affine_inverse() * shown

func _api_play_pick(a):
	if not playing or current_scene == null:
		return {"path": ""}
	var p: Vector2 = Vector2(float(a[0]), float(a[1]))
	var found: String = ""
	var all: Array = []
	_desc(current_scene, all)
	all.append(current_scene)
	for n in all:
		if not (n is CanvasItem) or not n.is_visible_in_tree():
			continue
		var hit: bool = false
		if n is Control:
			hit = n.get_global_rect().has_point(_play_canvas_point(n, p))
		elif n is Node2D and n.has_method("get_rect"):
			var local: Vector2 = n.get_global_transform().affine_inverse() * _play_canvas_point(n, p)
			hit = n.get_rect().has_point(local)
		if hit:
			found = str(current_scene.get_path_to(n))
	return {"path": found}

func _api_play_xbegin(a):
	var n: Node = _pnode(str(a[0]))
	play_start = {}
	if n is Control or n is Node2D:
		play_start = {"obj": n, "position": n.position, "rotation": n.rotation, "scale": n.scale}
	return {"ok": not play_start.is_empty()}

func _api_play_xdrag(a):
	if play_start.is_empty():
		return {"ok": false}
	var n = play_start["obj"]
	var mode: String = str(a[0])
	if mode == "move":
		var d: Vector2 = Vector2(float(a[1]), float(a[2]))
		var par = n.get_parent()
		var canvas: Transform2D = n.get_viewport().get_final_transform() * n.get_viewport().get_canvas_transform()
		d = canvas.affine_inverse().basis_xform(d)
		if par is CanvasItem:
			d = par.get_global_transform().affine_inverse().basis_xform(d)
		n.position = play_start["position"] + d
	elif mode == "rotate":
		n.rotation = float(play_start["rotation"]) + float(a[1]) * 0.01
	elif mode == "scale":
		var f: float = maxf(1.0 + float(a[1]) * 0.005, 0.01)
		n.scale = play_start["scale"] * f
	return {"ok": true}

func _api_play_xend(_a):
	if play_start.is_empty():
		return {"ok": false}
	var n = play_start["obj"]
	for k in ["position", "rotation", "scale"]:
		if n.get(k) != play_start[k]:
			play_undo.append({"obj": n, "name": k, "old": play_start[k]})
	play_start = {}
	return {"ok": true}

func _api_play_undo(_a):
	if play_undo.is_empty():
		return {"ok": false}
	var e: Dictionary = play_undo.pop_back()
	if is_instance_valid(e["obj"]):
		e["obj"].set(e["name"], e["old"])
	return {"ok": true, "left": play_undo.size()}

func _sm(path: String):
	var n = _node(path)
	if n is AnimationTree and n.tree_root is AnimationNodeStateMachine:
		return n.tree_root
	return null

func _api_sm(a):
	var sm = _sm(str(a[0]))
	if sm == null:
		return _ok({"has": false})
	var states: Array = []
	for nm in sm.get_node_list():
		var pos: Vector2 = sm.get_node_position(nm)
		var node = sm.get_node(nm)
		states.append({"n": str(nm), "x": pos.x, "y": pos.y, "a": str(node.animation) if node is AnimationNodeAnimation else ""})
	var trans: Array = []
	for i in sm.get_transition_count():
		var link: AnimationNodeStateMachineTransition = sm.get_transition(i)
		var rule: String = str(link.advance_condition)
		if rule == "":
			rule = link.advance_expression
		if rule == "" and link.switch_mode == AnimationNodeStateMachineTransition.SWITCH_MODE_AT_END:
			rule = "at the end"
		trans.append([str(sm.get_transition_from(i)), str(sm.get_transition_to(i)), rule])
	var anims: Array = []
	var tree: AnimationTree = _node(str(a[0]))
	var pl = tree.get_node_or_null(tree.anim_player)
	if pl is AnimationPlayer:
		for an in pl.get_animation_list():
			anims.append(str(an))
	var now := ""
	if tree.active:
		var playback = tree.get("parameters/playback")
		if playback is AnimationNodeStateMachinePlayback and playback.is_playing():
			now = str(playback.get_current_node())
	return _ok({"has": true, "states": states, "trans": trans, "anims": anims, "now": now})

func _api_sm_add(a):
	var sm = _sm(str(a[0]))
	if sm == null:
		return _err("No state machine")
	var node: AnimationNodeAnimation = AnimationNodeAnimation.new()
	node.animation = str(a[2])
	var pos: Vector2 = Vector2(float(a[3]), float(a[4]))
	sm.add_node(str(a[1]), node, pos)
	_record({"k": "call", "obj": sm, "label": "states", "old_method": "remove_node", "old_args": [str(a[1])], "new_method": "add_node", "new_args": [str(a[1]), node, pos]})
	return _ok()

func _api_sm_remove(a):
	var sm = _sm(str(a[0]))
	if sm == null or not sm.has_node(str(a[1])):
		return _err("No such state")
	var nm: String = str(a[1])
	var node = sm.get_node(nm)
	var pos: Vector2 = sm.get_node_position(nm)
	sm.remove_node(nm)
	_record({"k": "call", "obj": sm, "label": "states", "old_method": "add_node", "old_args": [nm, node, pos], "new_method": "remove_node", "new_args": [nm]})
	return _ok()

func _api_sm_connect(a):
	var sm = _sm(str(a[0]))
	if sm == null or sm.has_transition(str(a[1]), str(a[2])):
		return _err("Already connected")
	var link := AnimationNodeStateMachineTransition.new()
	sm.add_transition(str(a[1]), str(a[2]), link)
	_record_call("states", sm, "remove_transition", [str(a[1]), str(a[2])], "add_transition", [str(a[1]), str(a[2]), link])
	return _ok()

func _api_sm_disconnect(a):
	var sm = _sm(str(a[0]))
	if sm == null:
		return _err("No state machine")
	for i in sm.get_transition_count():
		if str(sm.get_transition_from(i)) == str(a[1]) and str(sm.get_transition_to(i)) == str(a[2]):
			var link = sm.get_transition(i)
			sm.remove_transition_by_index(i)
			_record_call("states", sm, "add_transition", [str(a[1]), str(a[2]), link], "remove_transition", [str(a[1]), str(a[2])])
			return _ok()
	return _err("No such link")

func _tree_anims(path: String) -> Array:
	var out := []
	var tree = _node(path)
	if tree is AnimationTree:
		var player = tree.get_node_or_null(tree.anim_player)
		if player is AnimationPlayer:
			for name in player.get_animation_list():
				out.append(str(name))
	return out

func _api_tree_info(a):
	var tree = _node(str(a[0]))
	if not (tree is AnimationTree):
		return _ok({"kind": ""})
	var root_node: AnimationNode = tree.tree_root
	var base := {"kind": root_node.get_class() if root_node != null else "none", "anims": _tree_anims(str(a[0])), "root_motion": str(tree.root_motion_track), "active": tree.active}
	if root_node is AnimationNodeBlendSpace1D or root_node is AnimationNodeBlendSpace2D:
		var flat: bool = root_node is AnimationNodeBlendSpace2D
		var points := []
		for i in root_node.get_blend_point_count():
			var at = root_node.get_blend_point_position(i)
			var inner = root_node.get_blend_point_node(i)
			points.append({"x": at.x if flat else at, "y": at.y if flat else 0.0, "anim": str(inner.animation) if inner is AnimationNodeAnimation else inner.get_class()})
		var low = root_node.min_space
		var high = root_node.max_space
		var now = tree.get("parameters/blend_position")
		base["points"] = points
		base["min"] = [low.x, low.y] if flat else [low, 0.0]
		base["max"] = [high.x, high.y] if flat else [high, 0.0]
		base["blend"] = [now.x, now.y] if flat and now != null else [now if now != null else 0.0, 0.0]
	elif root_node is AnimationNodeBlendTree:
		var nodes := []
		var links := []
		for name in root_node.get_node_list():
			var inner = root_node.get_node(name)
			var at: Vector2 = root_node.get_node_position(name)
			var inputs := []
			for i in inner.get_input_count():
				inputs.append(inner.get_input_name(i))
			var entry := {"name": str(name), "class": inner.get_class(), "x": at.x, "y": at.y, "inputs": inputs}
			if inner is AnimationNodeAnimation:
				entry["anim"] = str(inner.animation)
			var amounts := []
			for p in tree.get_property_list():
				if str(p.name).begins_with("parameters/" + str(name) + "/") and p.type == TYPE_FLOAT:
					amounts.append({"key": str(p.name), "value": float(tree.get(p.name))})
			entry["amounts"] = amounts
			nodes.append(entry)
		if root_node.has_method("get_node_connections"):
			for link in root_node.call("get_node_connections"):
				links.append(link)
		else:
			var stored = root_node.get("node_connections")
			if stored is Array:
				for i in range(0, stored.size() - 2, 3):
					links.append({"input_node": str(stored[i]), "input_index": int(stored[i + 1]), "output_node": str(stored[i + 2])})
		base["nodes"] = nodes
		base["links"] = links
	return _ok(base)

func _api_tree_edit(a):
	var tree = _node(str(a[0]))
	if not (tree is AnimationTree):
		return _err("Pick an animation tree")
	var action: String = a[1]
	if action == "root":
		var made = ClassDB.instantiate(str(a[2]))
		if not (made is AnimationRootNode):
			return _err("Cannot make that")
		var before = tree.tree_root
		tree.tree_root = made
		_record({"k": "prop", "obj": tree, "name": "tree_root", "old": before, "new": made, "nomerge": true})
		return _ok()
	var original: AnimationNode = tree.tree_root
	var root_node: AnimationNode = original
	var structural: bool = action != "blend" and action != "amount" and original != null and (original.resource_path == "" or original.resource_path.contains("::"))
	if structural:
		root_node = original.duplicate(true)
	if root_node is AnimationNodeBlendSpace1D or root_node is AnimationNodeBlendSpace2D:
		var flat: bool = root_node is AnimationNodeBlendSpace2D
		match action:
			"point_add":
				var clip := AnimationNodeAnimation.new()
				clip.animation = StringName(str(a[2]))
				if flat:
					root_node.add_blend_point(clip, Vector2(a[3], a[4]))
				else:
					root_node.add_blend_point(clip, float(a[3]))
			"point_move":
				root_node.set_blend_point_position(int(a[2]), Vector2(a[3], a[4]) if flat else float(a[3]))
			"point_remove":
				root_node.remove_blend_point(int(a[2]))
			"blend":
				tree.set("parameters/blend_position", Vector2(a[2], a[3]) if flat else float(a[2]))
			"limits":
				root_node.min_space = Vector2(a[2], a[3]) if flat else float(a[2])
				root_node.max_space = Vector2(a[4], a[5]) if flat else float(a[4])
			_:
				return _err("Unknown change")
	elif root_node is AnimationNodeBlendTree:
		match action:
			"node_add":
				var inner = ClassDB.instantiate(str(a[2]))
				if not (inner is AnimationNode):
					return _err("Cannot make that node")
				var title: String = str(a[2]).trim_prefix("AnimationNode")
				var count := 1
				var unique: String = title
				while root_node.has_node(unique):
					count += 1
					unique = title + str(count)
				root_node.add_node(unique, inner, Vector2(a[3], a[4]))
			"node_remove":
				if str(a[2]) == "output":
					return _err("The output stays")
				root_node.remove_node(StringName(str(a[2])))
			"node_move":
				root_node.set_node_position(StringName(str(a[2])), Vector2(a[3], a[4]))
			"node_anim":
				var picked = root_node.get_node(StringName(str(a[2])))
				if picked is AnimationNodeAnimation:
					picked.animation = StringName(str(a[3]))
			"connect":
				root_node.disconnect_node(StringName(str(a[2])), int(a[3]))
				root_node.connect_node(StringName(str(a[2])), int(a[3]), StringName(str(a[4])))
			"disconnect":
				root_node.disconnect_node(StringName(str(a[2])), int(a[3]))
			"amount":
				tree.set(str(a[2]), float(a[3]))
			_:
				return _err("Unknown change")
	else:
		return _err("This tree has no editable root")
	if structural:
		tree.tree_root = root_node
		_record({"k": "prop", "obj": tree, "name": "tree_root", "old": original, "new": root_node, "nomerge": true})
	dirty = true
	return _ok()

func _api_sm_transition(a):
	var sm = _sm(str(a[0]))
	if sm == null:
		return _err("No state machine")
	for i in sm.get_transition_count():
		if str(sm.get_transition_from(i)) == str(a[1]) and str(sm.get_transition_to(i)) == str(a[2]):
			var link: AnimationNodeStateMachineTransition = sm.get_transition(i)
			if a.size() > 3:
				var key: String = a[3]
				link.set(key, StringName(str(a[4])) if key == "advance_condition" else a[4])
				dirty = true
			return _ok({"xfade_time": link.xfade_time, "switch_mode": link.switch_mode, "advance_mode": link.advance_mode, "advance_condition": str(link.advance_condition), "advance_expression": link.advance_expression, "priority": link.priority})
	return _err("No such link")

func _api_sm_move(a):
	var sm = _sm(str(a[0]))
	if sm == null or not sm.has_node(str(a[1])):
		return _err("No such state")
	var before: Vector2 = sm.get_node_position(str(a[1]))
	var after := Vector2(float(a[2]), float(a[3]))
	sm.set_node_position(str(a[1]), after)
	_record_call("states", sm, "set_node_position", [str(a[1]), before], "set_node_position", [str(a[1]), after])
	return _ok()

func _api_bones(a):
	var n = _node(a[0])
	if not (n is Skeleton3D):
		return _ok({"has": false})
	var out: Array = []
	for i in n.get_bone_count():
		var e: Vector3 = n.get_bone_pose_rotation(i).get_euler() * 180.0 / PI
		var t: Vector3 = n.get_bone_pose_position(i)
		out.append({"n": n.get_bone_name(i), "p": n.get_bone_parent(i), "r": [e.x, e.y, e.z], "t": [t.x, t.y, t.z]})
	return _ok({"has": true, "bones": out})

func _api_bone_set(a):
	var n = _node(a[0])
	if not (n is Skeleton3D):
		return _err("Pick a skeleton")
	var idx: int = int(a[1])
	var old: Quaternion = n.get_bone_pose_rotation(idx)
	var nq: Quaternion = Quaternion.from_euler(Vector3(deg_to_rad(float(a[2])), deg_to_rad(float(a[3])), deg_to_rad(float(a[4]))))
	n.set_bone_pose_rotation(idx, nq)
	_record({"k": "call", "obj": n, "label": "bone pose", "old_method": "set_bone_pose_rotation", "old_args": [idx, old], "new_method": "set_bone_pose_rotation", "new_args": [idx, nq]})
	return _ok()

func _api_bone_move(a):
	var n = _node(a[0])
	if not (n is Skeleton3D):
		return _err("Pick a skeleton")
	var idx: int = int(a[1])
	var old: Vector3 = n.get_bone_pose_position(idx)
	var nv := Vector3(float(a[2]), float(a[3]), float(a[4]))
	n.set_bone_pose_position(idx, nv)
	_record({"k": "call", "obj": n, "label": "bone place", "old_method": "set_bone_pose_position", "old_args": [idx, old], "new_method": "set_bone_pose_position", "new_args": [idx, nv]})
	return _ok()

func _api_nav_bake(a):
	var n = _node(a[0])
	if n is NavigationRegion3D and n.navigation_mesh != null:
		n.bake_navigation_mesh(false)
		return _ok()
	if n is NavigationRegion2D and n.navigation_polygon != null:
		n.bake_navigation_polygon(false)
		return _ok()
	return _err("Pick a navigation region")

func _api_anim_key_move(a):
	var p := _player(a[0])
	if p == null or not p.has_animation(a[1]):
		return _err("No animation")
	var an: Animation = p.get_animation(a[1])
	var ti: int = int(a[2])
	var ki: int = int(a[3])
	var old_t: float = an.track_get_key_time(ti, ki)
	var new_t: float = maxf(float(a[4]), 0.0)
	an.track_set_key_time(ti, ki, new_t)
	_record({"k": "call", "obj": an, "label": "keys", "old_method": "track_set_key_time", "old_args": [ti, ki, old_t], "new_method": "track_set_key_time", "new_args": [ti, ki, new_t]})
	return _ok()

func _api_anim_key_del(a):
	var p := _player(a[0])
	if p == null or not p.has_animation(a[1]):
		return _err("No animation")
	var an: Animation = p.get_animation(a[1])
	var ti: int = int(a[2])
	var ki: int = int(a[3])
	var t: float = an.track_get_key_time(ti, ki)
	var v = an.track_get_key_value(ti, ki)
	var tr: float = an.track_get_key_transition(ti, ki)
	an.track_remove_key(ti, ki)
	_record({"k": "call", "obj": an, "label": "keys", "old_method": "track_insert_key", "old_args": [ti, t, v, tr], "new_method": "track_remove_key", "new_args": [ti, ki]})
	return _ok()

func _api_anim_key_ease(a):
	var p := _player(a[0])
	if p == null or not p.has_animation(a[1]):
		return _err("No animation")
	var an: Animation = p.get_animation(a[1])
	var ti: int = int(a[2])
	var ki: int = int(a[3])
	var old_tr: float = an.track_get_key_transition(ti, ki)
	var new_tr: float = float(a[4])
	an.track_set_key_transition(ti, ki, new_tr)
	_record({"k": "call", "obj": an, "label": "keys", "old_method": "track_set_key_transition", "old_args": [ti, ki, old_tr], "new_method": "track_set_key_transition", "new_args": [ti, ki, new_tr]})
	return _ok()
