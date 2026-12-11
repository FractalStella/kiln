extends "anim.gd"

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
