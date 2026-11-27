extends SceneTree

var capture := "KilnView"
var quad: bool = false
var quad_view: int = 0
var quad_persp: Array = [0.6, 0.5, 8.0, 0.0, 0.0, 0.0]
var quadv: SubViewport
var quad_views: Array = []
var quad_cams: Array = []
var view: SubViewport
var scene: Node
var scene_path := ""
var undo_stack := []
var redo_stack := []
var dirty := false
var cam3: Camera3D
var sun3: DirectionalLight3D
var cam2 := {"zoom": 1.0, "ox": 0.0, "oy": 0.0}
var cam3s := {"yaw": 0.6, "pitch": 0.5, "dist": 8.0, "tx": 0.0, "ty": 0.0, "tz": 0.0}
var xold = null
var xnode = null
var size := Vector2i(1280, 720)
var game_px := Vector2i(0, 0)
var show_grid: bool = true
var show_gizmos: bool = true
var move_mode: int = 1
var frame_ms: float = 8.0
var lines_dirty: bool = true
var lines_at: int = 0
var ortho: bool = false
var shade: int = 0
var scene_env: bool = false
var env_tick: int = 0
var look_path: String = ""
var sel_paths: Array = []
var grid3: MeshInstance3D
var outline3: MeshInstance3D
var helpers3: MeshInstance3D
var outline_mesh: ArrayMesh
var helpers_mesh: ArrayMesh
var gizmo2: Node2D
var env_default: Environment

func _initialize():
	view = SubViewport.new()
	view.name = "KilnView"
	view.size = size
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	view.handle_input_locally = true
	view.process_mode = Node.PROCESS_MODE_DISABLED
	_apply_project_render_settings()
	if OS.get_environment("KILN_GAME") == "" and OS.get_environment("KILN_NO_TOOL") == "" and has_method("kiln_set_editor_hint"):
		tool_mode = true
		kiln_set_editor_hint(true)
	if has_method("kiln_load_uid_cache"):
		kiln_load_uid_cache()
	view.scaling_3d_mode = Viewport.SCALING_3D_MODE_BILINEAR
	root.add_child(view)
	_strip_autoloads()
	RenderingServer.set_debug_generate_wireframes(true)
	debug_collisions_hint = false
	node_added.connect(_hide_editor_layer_from_game)
	debug_navigation_hint = false
	debug_paths_hint = false

func _apply_project_render_settings():
	var msaa_modes := [Viewport.MSAA_DISABLED, Viewport.MSAA_2X, Viewport.MSAA_4X, Viewport.MSAA_8X]
	view.msaa_3d = msaa_modes[clampi(int(ProjectSettings.get_setting("rendering/anti_aliasing/quality/msaa_3d", 0)), 0, 3)]
	view.msaa_2d = msaa_modes[clampi(int(ProjectSettings.get_setting("rendering/anti_aliasing/quality/msaa_2d", 0)), 0, 3)]
	view.screen_space_aa = Viewport.SCREEN_SPACE_AA_FXAA if int(ProjectSettings.get_setting("rendering/anti_aliasing/quality/screen_space_aa", 0)) == 1 else Viewport.SCREEN_SPACE_AA_DISABLED
	view.use_taa = bool(ProjectSettings.get_setting("rendering/anti_aliasing/quality/use_taa", false))
	view.use_debanding = bool(ProjectSettings.get_setting("rendering/anti_aliasing/quality/use_debanding", false))
	view.mesh_lod_threshold = float(ProjectSettings.get_setting("rendering/mesh_lod/lod_change/threshold_pixels", 1.0))
	view.positional_shadow_atlas_size = int(ProjectSettings.get_setting("rendering/lights_and_shadows/positional_shadow/atlas_size", 4096))
	view.canvas_item_default_texture_filter = clampi(int(ProjectSettings.get_setting("rendering/textures/canvas_textures/default_texture_filter", 1)), 0, 3) as Viewport.DefaultCanvasItemTextureFilter
	view.canvas_item_default_texture_repeat = clampi(int(ProjectSettings.get_setting("rendering/textures/canvas_textures/default_texture_repeat", 0)), 0, 2) as Viewport.DefaultCanvasItemTextureRepeat
	view.snap_2d_transforms_to_pixel = bool(ProjectSettings.get_setting("rendering/2d/snap/snap_2d_transforms_to_pixel", false))
	view.snap_2d_vertices_to_pixel = bool(ProjectSettings.get_setting("rendering/2d/snap/snap_2d_vertices_to_pixel", false))
	view.use_hdr_2d = bool(ProjectSettings.get_setting("rendering/viewport/hdr_2d", false))

func api(method: String, json: String) -> String:
	var a = null
	if json != "":
		a = JSON.parse_string(json)
	var name := "_api_" + method
	if not has_method(name):
		return JSON.stringify({"ok": false, "err": "unknown call " + method})
	if method != "cam3" and method != "stats" and method != "frame" and method != "lint" and method != "complete" and method != "lookup" and method != "hint":
		lines_dirty = true
	return JSON.stringify(call(name, a))

func _ok(extra := {}) -> Dictionary:
	var d := {"ok": true, "dirty": dirty, "can_undo": undo_stack.size() > 0, "can_redo": redo_stack.size() > 0, "undo_n": undo_stack.size(), "redo_n": redo_stack.size()}
	d.merge(extra)
	return d

func _err(msg: String) -> Dictionary:
	return {"ok": false, "err": msg}

func _node(path: String) -> Node:
	if scene == null:
		return null
	if path == "." or path == "":
		return scene
	return scene.get_node_or_null(path)

func _path(n: Node) -> String:
	return str(scene.get_path_to(n))

func _own_tree(n: Node):
	if n != scene:
		n.owner = scene
	if n.scene_file_path == "" or n == scene:
		for c in n.get_children():
			_own_tree(c)

func _clear_scene():
	if scene != null:
		view.remove_child(scene)
		scene.queue_free()
		scene = null
	undo_stack.clear()
	redo_stack.clear()
	dirty = false

func _setup_cam():
	mode2d = false
	view.disable_3d = false
	var is3 := scene is Node3D
	if is3 and cam3 == null:
		cam3 = Camera3D.new()
		cam3.name = "KilnCam"
		var env := Environment.new()
		env.background_mode = Environment.BG_COLOR
		env.background_color = Color(0.125, 0.112, 0.106)
		env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
		env.ambient_light_color = Color(0.58, 0.55, 0.53)
		env_default = env
		cam3.environment = null if scene_env else env
		_make_helpers()
		view.add_child(cam3)
		sun3 = DirectionalLight3D.new()
		sun3.name = "KilnSun"
		sun3.rotation = Vector3(-0.9, 0.6, 0)
		view.add_child(sun3)
	if cam3 != null:
		cam3.current = is3
		sun3.visible = is3
		_apply_cam3()
	_apply_cam2()
	_apply_canvas_cull()

var mode2d := false

func _apply_canvas_cull():
	view.canvas_cull_mask = 0 if (scene is Node3D and not mode2d) else 0xFFFFFFFF

func _api_view_mode(a):
	mode2d = str(a[0]) == "2d"
	view.disable_3d = mode2d and scene is Node3D
	_apply_canvas_cull()
	return _ok({"mode": "2d" if mode2d else "3d"})

func _apply_cam2():
	var z: float = cam2["zoom"]
	view.canvas_transform = Transform2D(Vector2(z, 0), Vector2(0, z), Vector2(cam2["ox"], cam2["oy"]))

var cam_tick := 0

func _apply_view_size():
	if quad and quadv != null:
		var third := Vector2i(maxi(size.x / 3, 64), maxi(size.y / 3, 64))
		view.size = Vector2i(size.x - third.x, size.y)
		quadv.size = size
		for i in quad_views.size():
			quad_views[i].size = third
		var rects: Array = quadv.get_children().filter(func(n): return n is TextureRect)
		if rects.size() == 4:
			rects[0].position = Vector2.ZERO
			rects[0].size = Vector2(view.size)
			for i in 3:
				rects[i + 1].position = Vector2(view.size.x, third.y * i)
				rects[i + 1].size = Vector2(third)
	else:
		view.size = size

func _ensure_quad():
	if quadv != null:
		return
	quadv = SubViewport.new()
	quadv.name = "KilnQuad"
	quadv.disable_3d = true
	quadv.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	quadv.size = size
	root.add_child(quadv)
	var main := TextureRect.new()
	main.texture = view.get_texture()
	main.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	main.stretch_mode = TextureRect.STRETCH_SCALE
	quadv.add_child(main)
	for i in 3:
		var sv := SubViewport.new()
		sv.name = "KilnQuad" + str(i)
		sv.render_target_update_mode = SubViewport.UPDATE_ALWAYS
		sv.msaa_3d = view.msaa_3d
		sv.process_mode = Node.PROCESS_MODE_DISABLED
		root.add_child(sv)
		var cam := Camera3D.new()
		cam.projection = Camera3D.PROJECTION_ORTHOGONAL
		cam.current = true
		sv.add_child(cam)
		quad_views.append(sv)
		quad_cams.append(cam)
		var tr := TextureRect.new()
		tr.texture = sv.get_texture()
		tr.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		tr.stretch_mode = TextureRect.STRETCH_SCALE
		quadv.add_child(tr)

func _set_quad(on: bool):
	if on == quad:
		return
	quad = on
	if on:
		_ensure_quad()
	if quadv != null:
		quadv.render_target_update_mode = SubViewport.UPDATE_ALWAYS if on else SubViewport.UPDATE_DISABLED
		for sv in quad_views:
			sv.render_target_update_mode = SubViewport.UPDATE_ALWAYS if on else SubViewport.UPDATE_DISABLED
	capture = "KilnQuad" if on else "KilnView"
	_apply_view_size()
	if cam3 != null:
		_apply_cam3()

func _update_quad_cams(t: Vector3, d: float):
	if not quad or quad_cams.size() < 3:
		return
	var sides: Array = []
	for v in 4:
		if v != quad_view:
			sides.append(v)
	var dirs: Array = [Vector3.UP, Vector3.BACK, Vector3.RIGHT]
	var ups: Array = [Vector3(0, 0, -1), Vector3.UP, Vector3.UP]
	for slot in 3:
		var c: Camera3D = quad_cams[slot]
		var v: int = sides[slot]
		c.environment = cam3.environment
		if v == 0:
			var yaw: float = float(quad_persp[0])
			var pitch: float = float(quad_persp[1])
			var pd: float = float(quad_persp[2])
			var pt := Vector3(float(quad_persp[3]), float(quad_persp[4]), float(quad_persp[5]))
			var pdir := Vector3(sin(yaw) * cos(pitch), sin(pitch), cos(yaw) * cos(pitch))
			c.projection = Camera3D.PROJECTION_PERSPECTIVE
			c.far = 4000.0
			c.position = pt + pdir * pd
			c.look_at(pt, Vector3.UP)
		else:
			c.projection = Camera3D.PROJECTION_ORTHOGONAL
			c.size = maxf(d, 0.5) * 0.6
			c.far = 6000.0
			c.position = t + dirs[v - 1] * 2000.0
			c.look_at(t, ups[v - 1])

func _apply_cam3():
	cam_tick = Time.get_ticks_msec()
	if cam3 == null:
		return
	var yaw: float = cam3s["yaw"]
	var pitch: float = cam3s["pitch"]
	var t: Vector3 = Vector3(cam3s["tx"], cam3s["ty"], cam3s["tz"])
	var dir: Vector3 = Vector3(sin(yaw) * cos(pitch), sin(pitch), cos(yaw) * cos(pitch))
	var d: float = float(cam3s["dist"])
	if ortho:
		cam3.projection = Camera3D.PROJECTION_ORTHOGONAL
		cam3.size = d * 1.53
		cam3.far = 6000.0
		cam3.position = t + dir * 2000.0
	else:
		cam3.projection = Camera3D.PROJECTION_PERSPECTIVE
		cam3.far = 4000.0
		cam3.position = t + dir * d
	cam3.look_at(t, Vector3.UP)
	_update_quad_cams(t, d)
	_update_grid(t, d)

var scene_packed: PackedScene = null

func _apply_2d_override():
	if scene is Node3D:
		view.size_2d_override = Vector2i.ZERO
		return
	var pw: int = int(ProjectSettings.get_setting("display/window/size/viewport_width", 1152))
	var ph: int = int(ProjectSettings.get_setting("display/window/size/viewport_height", 648))
	view.size_2d_override = Vector2i(maxi(pw, 1), maxi(ph, 1))
	view.size_2d_override_stretch = false


func _api_open(a):
	_clear_scene()
	var ps = load(a[0])
	if ps == null or not (ps is PackedScene):
		return _err("Could not load " + str(a[0]))
	var inherited: bool = ps.get_state().get_base_scene_state() != null
	if inherited:
		scene = _edit_instantiate(ps, PackedScene.GEN_EDIT_STATE_MAIN_INHERITED)
	else:
		scene = _edit_instantiate(ps, PackedScene.GEN_EDIT_STATE_MAIN)
	scene_path = a[0]
	scene_packed = ps
	_apply_2d_override()
	view.add_child(scene)
	capture = "KilnQuad" if quad else "KilnView"
	_setup_cam()
	return _ok({"root": str(scene.name), "is3d": scene is Node3D, "isui": scene is Control, "inherited": inherited})

func _api_new(a):
	if not ClassDB.class_exists(a[1]) or not ClassDB.can_instantiate(a[1]):
		return _err("Unknown node type " + str(a[1]))
	var n: Node = ClassDB.instantiate(a[1])
	n.name = a[2]
	var ps := PackedScene.new()
	ps.pack(n)
	var e := ResourceSaver.save(ps, a[0])
	n.free()
	if e != OK:
		return _err("Could not save: " + error_string(e))
	return _api_open([a[0]])

func _desc(n: Node, out: Array):
	for c in n.get_children():
		out.append(c)
		_desc(c, out)

func _tree(n: Node) -> Dictionary:
	var d := {"n": str(n.name), "c": n.get_class(), "p": _path(n), "s": n.get_script() != null, "i": n != scene and n.scene_file_path != "", "k": []}
	if n is CanvasItem or n is Node3D:
		d["v"] = n.visible
	if n.has_meta("_edit_lock_"):
		d["l"] = true
	if n != scene and n.scene_file_path != "":
		d["f"] = n.scene_file_path
	if n.unique_name_in_owner:
		d["u"] = true
	if has_method("kiln_configuration_warnings"):
		var warns: PackedStringArray = kiln_configuration_warnings(n)
		if warns.size() > 0:
			d["w"] = Array(warns)
	var editable: bool = n != scene and n.scene_file_path != "" and scene.is_editable_instance(n)
	if editable:
		d["e"] = true
	elif n != scene and n.scene_file_path != "":
		d["e"] = false
	if n == scene or n.scene_file_path == "" or editable:
		for c in n.get_children():
			if c.owner == scene or (editable and c.owner == n):
				d["k"].append(_tree(c))
	return d

func _api_tree(_a):
	if scene == null:
		return _ok({"tree": null})
	return _ok({"tree": _tree(scene), "path": scene_path})

func _node_label(n: Node) -> String:
	if scene == null:
		return str(n.name)
	if n == scene:
		return "."
	if scene.is_ancestor_of(n):
		return str(scene.get_path_to(n))
	return "[" + n.get_class() + "]"

func _is_node_array(v) -> bool:
	if not (v is Array):
		return false
	if v.is_typed() and v.get_typed_builtin() == TYPE_OBJECT:
		return ClassDB.is_parent_class(str(v.get_typed_class_name()), "Node")
	for e in v:
		if e is Node:
			return true
	return false

func _show(v, t: int) -> String:
	if v == null:
		return ""
	if v is Node:
		return _node_label(v)
	if t == TYPE_ARRAY and _is_node_array(v):
		var parts := []
		for e in v:
			parts.append(_node_label(e) if e is Node else "")
		return "[" + ", ".join(parts) + "]"
	if t == TYPE_OBJECT:
		if v is Resource:
			if v.resource_path != "":
				return v.resource_path
			return "[" + v.get_class() + "]"
		return "[" + v.get_class() + "]"
	if t == TYPE_STRING or t == TYPE_STRING_NAME or t == TYPE_NODE_PATH:
		return str(v)
	var s := var_to_str(v)
	if s.length() > 400:
		s = s.substr(0, 400) + "..."
	return s

func _target(a) -> Object:
	var o: Object
	if str(a[0]).begins_with("@res:"):
		o = edit_res
		if o == null:
			return null
	else:
		var n = _node(a[0])
		if n == null:
			return null
		o = n
	for pn in a[1]:
		var v = o.get(pn)
		if v is Object:
			o = v
		else:
			return null
	return o

func _api_props(a):
	var o := _target(a)
	if o == null:
		return _err("Nothing selected")
	var out := []
	for p in o.get_property_list():
		var u: int = p.usage
		if u & PROPERTY_USAGE_CATEGORY:
			out.append({"cat": p.name})
			continue
		if u & PROPERTY_USAGE_GROUP or u & PROPERTY_USAGE_SUBGROUP:
			out.append({"group": p.name, "sub": bool(u & PROPERTY_USAGE_SUBGROUP)})
			continue
		if not (u & PROPERTY_USAGE_EDITOR):
			continue
		var v = o.get(p.name)
		var item := {"n": p.name, "t": p.type, "h": p.hint, "hs": p.hint_string, "s": _show(v, p.type)}
		if p.type == TYPE_OBJECT and v is Resource:
			item["res"] = v.get_class()
			item["rp"] = v.resource_path
		elif p.type != TYPE_OBJECT:
			var dflt = ClassDB.class_get_property_default_value(o.get_class(), p.name)
			if dflt != null:
				item["d"] = _show(dflt, p.type)
		out.append(item)
	return _ok({"props": out, "cls": o.get_class()})

func _parse(o: Object, name: String, text: String):
	var t := TYPE_NIL
	for p in o.get_property_list():
		if p.name == name:
			t = p.type
			break
	match t:
		TYPE_STRING:
			return text
		TYPE_STRING_NAME:
			return StringName(text)
		TYPE_NODE_PATH:
			return NodePath(text)
		TYPE_OBJECT:
			if text == "":
				return null
			if text.begins_with("res://"):
				return load(text)
			if scene != null:
				var picked = scene if text == "." else scene.get_node_or_null(text)
				if picked != null:
					return picked
			return o.get(name)
		TYPE_ARRAY:
			var cur = o.get(name)
			if _is_node_array(cur) and scene != null:
				var arr = cur.duplicate()
				arr.clear()
				for part in text.strip_edges().trim_prefix("[").trim_suffix("]").split(","):
					var path := part.strip_edges()
					if path == "":
						continue
					var node = scene if path == "." else scene.get_node_or_null(path)
					if node != null:
						arr.append(node)
				return arr
			return str_to_var(text)
		_:
			return str_to_var(text)

func _record(entry: Dictionary):
	var now := Time.get_ticks_msec()
	if entry["k"] == "prop" and undo_stack.size() > 0 and not entry.get("nomerge", false):
		var last: Dictionary = undo_stack[-1]
		if last["k"] == "prop" and last["obj"] == entry["obj"] and last["name"] == entry["name"] and now - int(last.get("t", 0)) < 500:
			last["new"] = entry["new"]
			last["t"] = now
			redo_stack.clear()
			dirty = true
			return
	entry["t"] = now
	undo_stack.append(entry)
	if undo_stack.size() > 200:
		undo_stack.pop_front()
	redo_stack.clear()
	dirty = true

func _api_set(a):
	var o := _target([a[0], a[1]])
	if o == null:
		return _err("Nothing selected")
	var name: String = a[2]
	var old = o.get(name)
	var nv = _parse(o, name, a[3])
	if typeof(nv) == TYPE_NIL and a[3] != "" and typeof(old) != TYPE_OBJECT:
		return _err("Could not read that value")
	o.set(name, nv)
	if name == "name" and o is Node:
		pass
	_record({"k": "prop", "obj": o, "name": name, "old": old, "new": o.get(name)})
	return _ok({"s": _show(o.get(name), typeof(o.get(name)))})

func _api_newres(a):
	var o := _target([a[0], a[1]])
	if o == null:
		return _err("Nothing selected")
	if not ClassDB.class_exists(a[3]) or not ClassDB.can_instantiate(a[3]):
		return _err("Cannot make " + str(a[3]))
	var old = o.get(a[2])
	var r = ClassDB.instantiate(a[3])
	o.set(a[2], r)
	_record({"k": "prop", "obj": o, "name": a[2], "old": old, "new": r})
	return _ok()

func _api_resclasses(a):
	var out := []
	for c in ClassDB.get_inheriters_from_class(a[0]):
		if ClassDB.can_instantiate(c):
			out.append(c)
	if ClassDB.can_instantiate(a[0]):
		out.append(a[0])
	out.sort()
	return {"classes": out}

func _api_classes(_a):
	var out := []
	for c in ClassDB.get_inheriters_from_class("Node"):
		if not ClassDB.can_instantiate(c):
			continue
		var k := 0
		if ClassDB.is_parent_class(c, "Node2D"):
			k = 2
		elif ClassDB.is_parent_class(c, "Node3D"):
			k = 3
		elif ClassDB.is_parent_class(c, "Control"):
			k = 1
		out.append({"c": c, "k": k})
	out.append({"c": "Node", "k": 0})
	var tree := [{"c": "Node", "p": "", "i": true}]
	for c in ClassDB.get_inheriters_from_class("Node"):
		tree.append({"c": str(c), "p": str(ClassDB.get_parent_class(c)), "i": ClassDB.can_instantiate(c)})
	return {"classes": out, "tree": tree}

func _rm(n: Node) -> Dictionary:
	var parent := n.get_parent()
	var owned := []
	var all := []
	_desc(n, all)
	for d in all:
		if d.owner == scene:
			owned.append(d)
	var e := {"k": "tree", "node": n, "parent": parent, "idx": n.get_index(), "present": true, "owned": owned}
	parent.remove_child(n)
	e["present"] = false
	return e

func _toggle(e: Dictionary):
	var n: Node = e["node"]
	if e["present"]:
		var p: Node = n.get_parent()
		e["parent"] = p
		e["idx"] = n.get_index()
		var owned := []
		var all := []
		_desc(n, all)
		for d in all:
			if d.owner == scene:
				owned.append(d)
		e["owned"] = owned
		p.remove_child(n)
		e["present"] = false
	else:
		var p: Node = e["parent"]
		p.add_child(n, true)
		p.move_child(n, min(int(e["idx"]), p.get_child_count() - 1))
		n.owner = scene
		for d in e["owned"]:
			d.owner = scene
		e["present"] = true

func _api_add(a):
	var parent = _node(a[0])
	if parent == null:
		return _err("No parent")
	if not ClassDB.class_exists(a[1]) or not ClassDB.can_instantiate(a[1]):
		return _err("Unknown node type " + str(a[1]))
	var n: Node = ClassDB.instantiate(a[1])
	n.name = a[2] if a[2] != "" else a[1]
	_default_resources(n)
	parent.add_child(n, true)
	n.owner = scene
	_record({"k": "tree", "node": n, "parent": parent, "idx": n.get_index(), "present": true, "owned": []})
	return _ok({"path": _path(n)})

func _edit_instantiate(ps: PackedScene, state: int = -1) -> Node:
	var off: bool = has_method("kiln_set_scripting")
	if off:
		call("kiln_set_scripting", false)
	var n: Node = ps.instantiate(state) if state >= 0 else ps.instantiate()
	if off:
		call("kiln_set_scripting", true)
	return n

func _api_instance(a):
	var parent = _node(a[0])
	var ps = load(a[1])
	if parent == null or ps == null or not (ps is PackedScene):
		return _err("Could not instance " + str(a[1]))
	var n: Node = _edit_instantiate(ps)
	parent.add_child(n, true)
	n.owner = scene
	_record({"k": "tree", "node": n, "parent": parent, "idx": n.get_index(), "present": true, "owned": []})
	return _ok({"path": _path(n)})

func _api_delete(a):
	var n = _node(a[0])
	if n == null or n == scene:
		return _err("Cannot delete the scene root")
	var e := _rm(n)
	_record(e)
	return _ok()

func _api_rename(a):
	var n = _node(a[0])
	if n == null:
		return _err("No node")
	var old := str(n.name)
	n.name = a[1]
	_record({"k": "prop", "obj": n, "name": "name", "old": old, "new": str(n.name)})
	return _ok({"path": _path(n)})

func _api_dup(a):
	var n = _node(a[0])
	if n == null or n == scene:
		return _err("Cannot duplicate this")
	var d := n.duplicate()
	n.get_parent().add_child(d, true)
	_own_tree(d)
	_record({"k": "tree", "node": d, "parent": n.get_parent(), "idx": d.get_index(), "present": true, "owned": []})
	return _ok({"path": _path(d)})

func _api_reparent(a):
	var n = _node(a[0])
	var np = _node(a[1])
	if n == null or np == null or n == scene or np == n or n.is_ancestor_of(np):
		return _err("Cannot move it there")
	var e1 := _rm(n)
	np.add_child(n, true)
	_own_tree(n)
	if a.size() > 2 and int(a[2]) >= 0:
		np.move_child(n, min(int(a[2]), np.get_child_count() - 1))
	_record({"k": "reparent", "node": n, "old_parent": e1["parent"], "old_idx": e1["idx"], "new_parent": np, "new_idx": n.get_index()})
	return _ok({"path": _path(n)})

func _api_move(a):
	var n = _node(a[0])
	if n == null or n == scene:
		return _err("No node")
	var p := n.get_parent()
	var old := n.get_index()
	p.move_child(n, clampi(int(a[1]), 0, p.get_child_count() - 1))
	_record({"k": "reparent", "node": n, "old_parent": p, "old_idx": old, "new_parent": p, "new_idx": n.get_index()})
	return _ok({"path": _path(n)})

func _api_undo(_a):
	if undo_stack.is_empty():
		return _ok()
	var e: Dictionary = undo_stack.pop_back()
	_apply(e, true)
	redo_stack.append(e)
	dirty = true
	return _ok()

func _api_clear_redo(_a):
	redo_stack.clear()
	return _ok()

func _api_redo(_a):
	if redo_stack.is_empty():
		return _ok()
	var e: Dictionary = redo_stack.pop_back()
	_apply(e, false)
	undo_stack.append(e)
	dirty = true
	return _ok()

func _apply(e: Dictionary, backwards: bool):
	match e["k"]:
		"prop":
			e["obj"].set(e["name"], e["old"] if backwards else e["new"])
		"tree":
			_toggle(e)
		"reparent":
			var n: Node = e["node"]
			var p: Node = e["old_parent"] if backwards else e["new_parent"]
			var i: int = e["old_idx"] if backwards else e["new_idx"]
			n.get_parent().remove_child(n)
			p.add_child(n, true)
			_own_tree(n)
			p.move_child(n, min(i, p.get_child_count() - 1))
		"multi":
			var list: Array = e["entries"]
			if backwards:
				for i in range(list.size() - 1, -1, -1):
					_apply(list[i], true)
			else:
				for sub in list:
					_apply(sub, false)
		"call":
			var method: String = e["old_method"] if backwards else e["new_method"]
			var args: Array = e["old_args"] if backwards else e["new_args"]
			e["obj"].callv(method, args)

func _api_save(a):
	if scene == null:
		return _err("No scene open")
	var path := scene_path
	if a != null and a.size() > 0:
		path = a[0]
	var ps := PackedScene.new()
	var e := ps.pack(scene)
	if e != OK:
		return _err("Could not pack the scene: " + error_string(e))
	e = ResourceSaver.save(ps, path)
	if e != OK:
		return _err("Could not save: " + error_string(e))
	scene_path = path
	dirty = false
	return _ok()

func _api_select(a):
	sel_paths = a[0] if a[0] is Array else [a[0]]
	return _ok()

func _api_size(a):
	size = Vector2i(int(a[0]), int(a[1]))
	_apply_view_size()
	if playing and not dual:
		root.size = size
	return _ok()

func _api_cam2(a):
	cam2 = {"zoom": clampf(float(a[0]), 0.02, 64.0), "ox": float(a[1]), "oy": float(a[2])}
	_apply_cam2()
	return _ok()

func _api_cam3(a):
	cam3s = {"yaw": float(a[0]), "pitch": clampf(float(a[1]), -1.55, 1.55), "dist": clampf(float(a[2]), 0.2, 2000.0), "tx": float(a[3]), "ty": float(a[4]), "tz": float(a[5])}
	_apply_cam3()
	return _ok()

func _frame_bounds2() -> Rect2:
	var have := false
	var out := Rect2()
	for n in _all_nodes():
		var local := Rect2()
		var ok := false
		if n is Sprite2D and n.texture != null:
			local = n.get_rect()
			ok = true
		elif n is AnimatedSprite2D and n.sprite_frames != null:
			var tex = n.sprite_frames.get_frame_texture(n.animation, 0)
			if tex != null:
				local = Rect2(-tex.get_size() * 0.5 if n.centered else Vector2.ZERO, tex.get_size())
				ok = true
		elif n is TileMapLayer and n.tile_set != null:
			var ur: Rect2i = n.get_used_rect()
			if ur.size != Vector2i.ZERO:
				var ts := Vector2(n.tile_set.tile_size)
				local = Rect2(Vector2(ur.position) * ts, Vector2(ur.size) * ts)
				ok = true
		elif n is Control:
			local = Rect2(Vector2.ZERO, n.size)
			ok = true
		if ok:
			var t: Transform2D = n.get_global_transform()
			var pts := [t * local.position, t * Vector2(local.end.x, local.position.y), t * local.end, t * Vector2(local.position.x, local.end.y)]
			for p in pts:
				if not have:
					out = Rect2(p, Vector2.ZERO)
					have = true
				else:
					out = out.expand(p)
	return out if have else Rect2()

func _api_frame_all(_a):
	if scene == null:
		return _ok()
	if scene is Node3D:
		return _api_focus(["."])
	var r: Rect2 = _frame_bounds2()
	if r.size.x < 1.0 or r.size.y < 1.0:
		return _ok()
	var z: float = clampf(minf(size.x / r.size.x, size.y / r.size.y) * 0.85, 0.05, 8.0)
	var c: Vector2 = r.get_center()
	cam2["zoom"] = z
	cam2["ox"] = size.x * 0.5 - c.x * z
	cam2["oy"] = size.y * 0.5 - c.y * z
	_apply_cam2()
	return _ok({"cam2": cam2})

func _api_focus(a):
	var n = _node(a[0])
	if n is Node3D and cam3 != null:
		var g: Vector3 = n.global_position
		var bb: AABB = _world_aabb(n)
		if bb.size != Vector3.ZERO:
			g = bb.get_center()
			cam3s["dist"] = clampf(bb.size.length() * 1.3, 1.5, 2000.0)
		cam3s["tx"] = g.x
		cam3s["ty"] = g.y
		cam3s["tz"] = g.z
		_apply_cam3()
		return _ok({"cam3": cam3s})
	if n is CanvasItem:
		var p: Vector2 = n.get_global_transform().origin
		var z: float = cam2["zoom"]
		cam2["ox"] = size.x * 0.5 - p.x * z
		cam2["oy"] = size.y * 0.5 - p.y * z
		_apply_cam2()
		return _ok({"cam2": cam2})
	return _ok()

func _api_info(a):
	var n = _node(a[0])
	if n == null:
		return _ok({"k": ""})
	if n is CanvasItem:
		var t: Transform2D = n.get_global_transform_with_canvas()
		var r := Rect2()
		if n is Control:
			r = Rect2(Vector2.ZERO, n.size)
		elif n.has_method("get_rect"):
			r = n.get_rect()
		var wt: Transform2D = view.canvas_transform.affine_inverse() * t
		return _ok({"k": "2d", "gt": [t.x.x, t.x.y, t.y.x, t.y.y, t.origin.x, t.origin.y], "gw": [wt.x.x, wt.x.y, wt.y.x, wt.y.y, wt.origin.x, wt.origin.y], "r": [r.position.x, r.position.y, r.size.x, r.size.y], "ctl": n is Control})
	if n is Node3D and cam3 != null:
		var o: Vector3 = n.global_position
		if cam3.is_position_behind(o):
			return _ok({"k": "3d", "behind": true})
		var so := cam3.unproject_position(o)
		var axes := []
		var units := []
		var bas: Basis = n.global_transform.basis.orthonormalized() if bool(xsnap["local"]) else Basis.IDENTITY
		for i in 3:
			var d: Vector3 = _col(bas, i)
			var sp := cam3.unproject_position(o + d)
			axes.append([sp.x, sp.y])
			units.append((sp - so).length())
		var avg: float = maxf((units[0] + units[1] + units[2]) / 3.0, 0.001)
		var rad := 70.0 / avg
		var rings := []
		for i in 3:
			var u: Vector3 = _col(bas, (i + 1) % 3)
			var w: Vector3 = _col(bas, (i + 2) % 3)
			var pts := []
			for k in 49:
				var th := TAU * float(k) / 48.0
				var wp: Vector3 = o + (u * cos(th) + w * sin(th)) * rad
				if cam3.is_position_behind(wp):
					pts.append(null)
				else:
					var q := cam3.unproject_position(wp)
					pts.append([q.x, q.y])
			rings.append(pts)
		var bs := []
		for i in 3:
			var bc: Vector3 = _col(bas, i)
			bs.append([bc.x, bc.y, bc.z])
		return _ok({"k": "3d", "o": [so.x, so.y], "ax": axes, "u": units, "rg": rings, "w": [o.x, o.y, o.z], "bs": bs})
	return _ok({"k": ""})

func _all_nodes() -> Array:
	var out := []
	if scene != null:
		out.append(scene)
		_desc(scene, out)
	return out

func _api_pick(a):
	if scene == null:
		return {"path": ""}
	var sx: float = a[0]
	var sy: float = a[1]
	var nodes := _all_nodes()
	if scene is Node3D and cam3 != null and not mode2d:
		var ro := cam3.project_ray_origin(Vector2(sx, sy))
		var rd := cam3.project_ray_normal(Vector2(sx, sy))
		var best := ""
		var pt_best := ""
		var bd := 1e20
		for n in nodes:
			if not (n is Node3D) or (n != scene and n.owner != scene) or not n.visible or _is_locked(n):
				continue
			if n is VisualInstance3D and not (n is Light3D):
				var inv: Transform3D = n.global_transform.affine_inverse()
				var hit = n.get_aabb().intersects_ray(inv * ro, inv.basis * rd)
				if hit != null:
					var wp: Vector3 = n.global_transform * hit
					var d := ro.distance_to(wp)
					if d < bd:
						bd = d
						best = _path(n)
			elif n != scene:
				if not cam3.is_position_behind(n.global_position):
					if cam3.unproject_position(n.global_position).distance_to(Vector2(sx, sy)) < 14.0:
						pt_best = _path(n)
		return {"path": best if best != "" else pt_best}
	var inv2: Transform2D = view.canvas_transform.affine_inverse()
	var p: Vector2 = inv2 * Vector2(sx, sy)
	var zoom: float = cam2["zoom"]
	var found := ""
	for n in nodes:
		if not (n is CanvasItem) or (n != scene and n.owner != scene) or _is_locked(n):
			continue
		if not n.is_visible_in_tree():
			continue
		if n is Control:
			if n.get_global_rect().has_point(p):
				found = _path(n)
		elif n is Node2D:
			var hit2 := false
			if n.has_method("get_rect"):
				var local: Vector2 = n.get_global_transform().affine_inverse() * p
				hit2 = n.get_rect().has_point(local)
			if not hit2 and n.global_position.distance_to(p) < 14.0 / zoom:
				hit2 = true
			if hit2:
				found = _path(n)
	return {"path": found}

var xsnap := {"on": false, "move": 8.0, "rot": 15.0, "scale": 0.1, "local": false}

func _api_snap(a):
	var d: Dictionary = a[0]
	for k in d:
		xsnap[k] = d[k]
	return _ok()

var xlist := []

func _api_xbegin(a):
	xlist = []
	var paths = a[0] if a[0] is Array else [a[0]]
	for pth in paths:
		var n = _node(pth)
		if n == null:
			continue
		var st := {}
		if n is Node3D:
			st = {"t": n.transform, "g": n.global_transform}
		elif n is Node2D or n is Control:
			st = {"position": n.position, "rotation": n.rotation, "scale": n.scale}
			if n is Control:
				st["size"] = n.size
		if not st.is_empty():
			xlist.append({"node": n, "state": st})
	xnode = xlist[0]["node"] if xlist.size() > 0 else null
	return _ok()

func _api_xend(_a):
	var group := xlist.size() > 1
	for e in xlist:
		var n = e["node"]
		var st: Dictionary = e["state"]
		if n is Node3D:
			if n.transform != st["t"]:
				_record({"k": "prop", "obj": n, "name": "transform", "old": st["t"], "new": n.transform})
		else:
			for k in ["position", "rotation", "scale", "size"]:
				if st.has(k) and n.get(k) != st[k]:
					_record({"k": "prop", "obj": n, "name": k, "old": st[k], "new": n.get(k)})
	xlist = []
	xnode = null
	return _ok()

func _api_xdrag(a):
	if xlist.is_empty():
		return _err("No drag")
	for e in xlist:
		_xdrag_one(e["node"], e["state"], a)
	return _ok()

func _xdrag_one(n, xstate: Dictionary, a):
	var mode := str(a[0])
	if n is Node3D:
		var axis := Vector3.ZERO
		axis[int(a[1])] = 1.0
		var g: Transform3D = xstate["g"]
		var dir: Vector3 = g.basis * axis if bool(xsnap["local"]) else axis
		dir = dir.normalized()
		if mode == "move":
			var amt := _snapf(float(a[2]), float(xsnap["move"]))
			n.global_position = g.origin + dir * amt
			if bool(xsnap.get("vertex", false)):
				_vertex_snap(n)
		elif mode == "rotate":
			var ang := deg_to_rad(_snapf(rad_to_deg(float(a[2])), float(xsnap["rot"])))
			var b := Basis(dir, ang) * g.basis
			n.global_transform = Transform3D(b, g.origin)
		elif mode == "scale":
			var f := maxf(_snapf(float(a[2]), float(xsnap["scale"])), 0.001)
			var t: Transform3D = xstate["t"]
			var v := Vector3.ONE
			v[int(a[1])] = f
			n.transform = Transform3D(t.basis * Basis.from_scale(v), t.origin)
		return
	var z: float = cam2["zoom"]
	if mode == "move":
		var d := Vector2(a[1], a[2]) / z
		var par = n.get_parent()
		if par is CanvasItem:
			d = par.get_global_transform().affine_inverse().basis_xform(d)
		var p: Vector2 = xstate["position"] + d
		var st := float(xsnap["move"])
		n.position = Vector2(_snapf(p.x, st), _snapf(p.y, st))
		_guide_snap(n, z)
	elif mode == "rect":
		_rect_drag(n, xstate, int(a[1]), Vector2(a[2], a[3]) / z)
	elif mode == "rotate":
		n.rotation = deg_to_rad(_snapf(rad_to_deg(float(xstate["rotation"]) + float(a[1])), float(xsnap["rot"])))
	elif mode == "scale":
		var sc: Vector2 = xstate["scale"]
		var r := sc * Vector2(float(a[1]), float(a[2]))
		var ss := float(xsnap["scale"])
		n.scale = Vector2(_snapf(r.x, ss), _snapf(r.y, ss))

var clip := []

func _api_copy(a):
	for c in clip:
		c.free()
	clip = []
	for pth in a[0]:
		var n = _node(pth)
		if n != null and n != scene:
			clip.append(n.duplicate())
	return _ok({"count": clip.size()})

func _api_paste(a):
	var parent = _node(a[0])
	if parent == null:
		return _err("No parent")
	if clip.is_empty():
		return _err("Nothing copied")
	var out := []
	for c in clip:
		var d: Node = c.duplicate()
		parent.add_child(d, true)
		_own_tree(d)
		_record({"k": "tree", "node": d, "parent": parent, "idx": d.get_index(), "present": true, "owned": []})
		out.append(_path(d))
	return _ok({"paths": out})

func _api_group(a):
	var first = _node(a[0][0])
	if first == null or first == scene:
		return _err("Pick nodes first")
	var par: Node = first.get_parent()
	var cls := "Node3D" if first is Node3D else ("Node2D" if first is Node2D else ("Control" if first is Control else "Node"))
	var g: Node = ClassDB.instantiate(cls)
	g.name = "Group"
	par.add_child(g, true)
	g.owner = scene
	_record({"k": "tree", "node": g, "parent": par, "idx": g.get_index(), "present": true, "owned": []})
	for pth in a[0]:
		var n = _node(pth)
		if n == null or n == scene or n == g or n.is_ancestor_of(g):
			continue
		var e1 := _rm(n)
		g.add_child(n, true)
		_own_tree(n)
		_record({"k": "reparent", "node": n, "old_parent": e1["parent"], "old_idx": e1["idx"], "new_parent": g, "new_idx": n.get_index()})
	return _ok({"path": _path(g)})

func _api_ungroup(a):
	var g = _node(a[0])
	if g == null or g == scene:
		return _err("Pick a group inside the scene")
	var par: Node = g.get_parent()
	var idx := g.get_index()
	var kids := g.get_children()
	for k in kids:
		var e1 := _rm(k)
		par.add_child(k, true)
		_own_tree(k)
		par.move_child(k, min(idx, par.get_child_count() - 1))
		idx += 1
		_record({"k": "reparent", "node": k, "old_parent": e1["parent"], "old_idx": e1["idx"], "new_parent": par, "new_idx": k.get_index()})
	_record(_rm(g))
	return _ok()

var tile_old = null

func _api_tile_info(a):
	var n = _node(a[0])
	if n == null or not (n is TileMapLayer):
		return _ok({"kind": ""})
	var ts: TileSet = n.tile_set
	if ts == null:
		return _ok({"kind": "tilemap", "has_set": false})
	var src: TileSetAtlasSource = ts.get_source(ts.get_source_id(0)) if ts.get_source_count() > 0 else null
	if src == null or src.texture == null:
		return _ok({"kind": "tilemap", "has_set": false})
	var sz := src.get_atlas_grid_size()
	return _ok({"kind": "tilemap", "has_set": true, "texture": src.texture.resource_path, "tile": [ts.tile_size.x, ts.tile_size.y], "grid": [sz.x, sz.y], "cells": n.get_used_cells().size()})

func _api_tileset_make(a):
	var n = _node(a[0])
	if n == null or not (n is TileMapLayer):
		return _err("Pick a TileMapLayer node")
	var tex = load(a[1])
	if tex == null or not (tex is Texture2D):
		return _err("Could not load the picture")
	var tw := int(a[2])
	var th := int(a[3])
	if tw < 1 or th < 1:
		return _err("Tile size must be at least 1")
	var ts := TileSet.new()
	ts.tile_size = Vector2i(tw, th)
	var src := TileSetAtlasSource.new()
	src.texture = tex
	src.texture_region_size = Vector2i(tw, th)
	var gx: int = int(tex.get_width()) / tw
	var gy: int = int(tex.get_height()) / th
	for y in gy:
		for x in gx:
			src.create_tile(Vector2i(x, y))
	ts.add_source(src)
	var old = n.tile_set
	n.tile_set = ts
	_record({"k": "prop", "obj": n, "name": "tile_set", "old": old, "new": ts})
	return _ok({"grid": [gx, gy]})

func _cell_at(n: TileMapLayer, sx: float, sy: float) -> Vector2i:
	var p: Vector2 = view.canvas_transform.affine_inverse() * Vector2(sx, sy)
	return n.local_to_map(n.to_local(p))

func _api_tile_begin(a):
	var n = _node(a[0])
	tile_old = n.tile_map_data if n is TileMapLayer else null
	return _ok()

func _api_tile_paint(a):
	var n = _node(a[0])
	if not (n is TileMapLayer) or n.tile_set == null:
		return _err("No tile set")
	var c := _cell_at(n, float(a[1]), float(a[2]))
	var auto: bool = a.size() > 6 and bool(a[6])
	var src: int = n.tile_set.get_source_id(0)
	if bool(a[5]):
		n.erase_cell(c)
	else:
		n.set_cell(c, src, Vector2i(int(a[3]), int(a[4])), 0)
	if auto:
		for off in [Vector2i(0, 0), Vector2i(0, -1), Vector2i(1, 0), Vector2i(0, 1), Vector2i(-1, 0)]:
			_auto_refresh(n, c + off, int(a[4]))
	return _ok({"cell": [c.x, c.y]})

func _api_tile_end(a):
	var n = _node(a[0])
	if n is TileMapLayer and tile_old != null and n.tile_map_data != tile_old:
		_record({"k": "prop", "obj": n, "name": "tile_map_data", "old": tile_old, "new": n.tile_map_data, "nomerge": true})
	tile_old = null
	return _ok()

func _api_frames_info(a):
	var n = _node(a[0])
	if n == null or not (n is AnimatedSprite2D):
		return _ok({"kind": ""})
	var sf: SpriteFrames = n.sprite_frames
	if sf == null:
		return _ok({"kind": "frames", "has": false})
	var anims := []
	for an in sf.get_animation_names():
		anims.append({"n": str(an), "frames": sf.get_frame_count(an), "fps": sf.get_animation_speed(an), "loop": sf.get_animation_loop(an)})
	return _ok({"kind": "frames", "has": true, "anims": anims, "current": str(n.animation)})

func _api_frames_make(a):
	var n = _node(a[0])
	if n == null or not (n is AnimatedSprite2D):
		return _err("Pick an AnimatedSprite2D node")
	var tex = load(a[1])
	if tex == null or not (tex is Texture2D):
		return _err("Could not load the picture")
	var cols := maxi(1, int(a[2]))
	var rows := maxi(1, int(a[3]))
	var name := str(a[4])
	var sf: SpriteFrames = n.sprite_frames
	var old = sf
	if sf == null:
		sf = SpriteFrames.new()
		if sf.has_animation("default"):
			sf.remove_animation("default")
	if sf.has_animation(name):
		sf.remove_animation(name)
	sf.add_animation(name)
	sf.set_animation_speed(name, float(a[5]))
	sf.set_animation_loop(name, true)
	var fw: int = int(tex.get_width()) / cols
	var fh: int = int(tex.get_height()) / rows
	for y in rows:
		for x in cols:
			var at := AtlasTexture.new()
			at.atlas = tex
			at.region = Rect2(x * fw, y * fh, fw, fh)
			sf.add_frame(name, at)
	n.sprite_frames = sf
	n.animation = name
	_record({"k": "prop", "obj": n, "name": "sprite_frames", "old": old, "new": sf})
	return _ok({"frames": cols * rows})

func _api_frames_set(a):
	var n = _node(a[0])
	if n == null or not (n is AnimatedSprite2D) or n.sprite_frames == null:
		return _err("No frames")
	var sf: SpriteFrames = n.sprite_frames
	var name := str(a[1])
	if not sf.has_animation(name):
		return _err("No such animation")
	match str(a[2]):
		"fps":
			sf.set_animation_speed(name, float(a[3]))
		"loop":
			sf.set_animation_loop(name, bool(a[3]))
		"delete":
			sf.remove_animation(name)
		"use":
			n.animation = name
		"play":
			n.play(name)
		"stop":
			n.stop()
	dirty = true
	return _ok()

func _api_bus_list(_a):
	var out := []
	for i in AudioServer.bus_count:
		var fx := []
		for k in AudioServer.get_bus_effect_count(i):
			fx.append(AudioServer.get_bus_effect(i, k).get_class())
		out.append({"n": AudioServer.get_bus_name(i), "db": AudioServer.get_bus_volume_db(i), "mute": AudioServer.is_bus_mute(i), "solo": AudioServer.is_bus_solo(i), "send": str(AudioServer.get_bus_send(i)), "fx": fx})
	return _ok({"buses": out})

func _api_bus_set(a):
	var i := int(a[0])
	if i < 0 or i >= AudioServer.bus_count:
		return _err("No such bus")
	match str(a[1]):
		"db":
			AudioServer.set_bus_volume_db(i, float(a[2]))
		"mute":
			AudioServer.set_bus_mute(i, bool(a[2]))
		"solo":
			AudioServer.set_bus_solo(i, bool(a[2]))
		"name":
			AudioServer.set_bus_name(i, str(a[2]))
		"send":
			AudioServer.set_bus_send(i, str(a[2]))
		"remove":
			if i == 0:
				return _err("The Master bus cannot be removed")
			AudioServer.remove_bus(i)
		"fx_add":
			if not ClassDB.class_exists(str(a[2])) or not ClassDB.is_parent_class(str(a[2]), "AudioEffect"):
				return _err("Not an audio effect")
			AudioServer.add_bus_effect(i, ClassDB.instantiate(str(a[2])))
		"fx_remove":
			AudioServer.remove_bus_effect(i, int(a[2]))
	return _ok()

func _api_bus_add(a):
	AudioServer.add_bus()
	var i := AudioServer.bus_count - 1
	AudioServer.set_bus_name(i, str(a[0]))
	AudioServer.set_bus_send(i, "Master")
	return _ok()

func _api_bus_save(_a):
	var layout := AudioServer.generate_bus_layout()
	var e := ResourceSaver.save(layout, "res://default_bus_layout.tres")
	if e != OK:
		return _err(error_string(e))
	ProjectSettings.set_setting("audio/buses/default_bus_layout", "res://default_bus_layout.tres")
	ProjectSettings.save()
	return _ok()

func _api_bus_load(_a):
	if ResourceLoader.exists("res://default_bus_layout.tres"):
		var l = load("res://default_bus_layout.tres")
		if l is AudioBusLayout:
			AudioServer.set_bus_layout(l)
	return _ok()

func _api_joy(a):
	var ev: InputEvent
	if str(a[0]) == "btn":
		var b := InputEventJoypadButton.new()
		b.device = int(a[1])
		b.button_index = int(a[2])
		b.pressed = bool(a[3])
		ev = b
	else:
		var m := InputEventJoypadMotion.new()
		m.device = int(a[1])
		m.axis = int(a[2])
		m.axis_value = float(a[3])
		ev = m
	Input.parse_input_event(ev)
	return _ok()

func _api_hot_reload(a):
	var done := []
	for pth in a[0]:
		if not FileAccess.file_exists(pth):
			continue
		var sc = load(pth)
		if sc is GDScript:
			sc.source_code = FileAccess.get_file_as_string(pth)
			var e: int = sc.reload(true)
			done.append({"path": pth, "ok": e == OK})
	return _ok({"reloaded": done})

func _api_pick_rect(a):
	if scene == null:
		return _ok({"paths": []})
	var x0 := minf(float(a[0]), float(a[2]))
	var y0 := minf(float(a[1]), float(a[3]))
	var x1 := maxf(float(a[0]), float(a[2]))
	var y1 := maxf(float(a[1]), float(a[3]))
	var r := Rect2(x0, y0, x1 - x0, y1 - y0)
	var out := []
	for n in _all_nodes():
		if n == scene or n.owner != scene or _is_locked(n):
			continue
		if n is Node3D and cam3 != null:
			if not cam3.is_position_behind(n.global_position) and r.has_point(cam3.unproject_position(n.global_position)):
				out.append(_path(n))
		elif n is CanvasItem and n.is_visible_in_tree():
			var inv: Transform2D = view.canvas_transform
			var sp: Vector2 = inv * n.get_global_transform().origin if not (n is Control) else inv * n.get_global_rect().get_center()
			if r.has_point(sp):
				out.append(_path(n))
	return _ok({"paths": out})

func _col(b: Basis, i: int) -> Vector3:
	match i:
		0:
			return b.x
		1:
			return b.y
		_:
			return b.z

func _snapf(v: float, step: float) -> float:
	if bool(xsnap["on"]) and step > 0.0:
		return snappedf(v, step)
	return v

func _api_move2d(a):
	var n = _node(a[0])
	if n == null:
		return _err("No node")
	var z: float = cam2["zoom"]
	if n is Node2D or n is Control:
		var d := Vector2(a[1], a[2]) / z
		var par = n.get_parent()
		if par is CanvasItem:
			d = par.get_global_transform().affine_inverse().basis_xform(d)
		n.position += d
	return _ok()

func _api_move3d(a):
	var n = _node(a[0])
	if n is Node3D:
		var d := Vector3.ZERO
		d[int(a[1])] = float(a[2])
		n.global_position += d
	return _ok()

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

func _api_groups(a):
	var n = _node(a[0])
	if n == null:
		return {"groups": [], "signals": []}
	var g := []
	for x in n.get_groups():
		if not str(x).begins_with("_"):
			g.append(str(x))
	var sigs := []
	for s in n.get_signal_list():
		var conns := []
		for c in n.get_signal_connection_list(s.name):
			if c.flags & CONNECT_PERSIST:
				var t = c.callable.get_object()
				conns.append({"to": _path(t) if t is Node and scene.is_ancestor_of(t) or t == scene else "?", "m": str(c.callable.get_method())})
		sigs.append({"n": s.name, "c": conns})
	return {"groups": g, "signals": sigs}

func _api_group_set(a):
	var n = _node(a[0])
	if n == null:
		return _err("No node")
	if a[2]:
		n.add_to_group(a[1], true)
	else:
		n.remove_from_group(a[1])
	dirty = true
	return _ok()

func _api_connect(a):
	var n = _node(a[0])
	var t = _node(a[2])
	if n == null or t == null:
		return _err("Pick two nodes")
	var c := Callable(t, a[3])
	if a[4]:
		if not n.is_connected(a[1], c):
			n.connect(a[1], c, CONNECT_PERSIST)
	elif n.is_connected(a[1], c):
		n.disconnect(a[1], c)
	dirty = true
	return _ok()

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
				var kv = an.track_get_key_value(i, k)
				vals.append(float(kv) if typeof(kv) == TYPE_FLOAT or typeof(kv) == TYPE_INT else null)
				trs.append(an.track_get_key_transition(i, k))
			tracks.append({"p": str(an.track_get_path(i)), "t": an.track_get_type(i), "k": keys, "kv": vals, "kt": trs})
		out.append({"n": str(nm), "len": an.length, "loop": an.loop_mode != Animation.LOOP_NONE, "tracks": tracks})
	return _ok({"anims": out})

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
	var ti := an.find_track(np, Animation.TYPE_VALUE)
	if ti < 0:
		ti = an.add_track(Animation.TYPE_VALUE)
		an.track_set_path(ti, np)
	an.track_insert_key(ti, float(a[4]), tgt.get(a[3]))
	dirty = true
	return _ok()

func _api_anim_len(a):
	var p := _player(a[0])
	if p == null or not p.has_animation(a[1]):
		return _err("No animation")
	var an: Animation = p.get_animation(a[1])
	an.length = float(a[2])
	dirty = true
	return _ok()

var playing := false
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

var run_opts: Dictionary = {}

func _api_run_opts(a):
	run_opts = a[0]
	return _ok()

func _apply_run_opts() -> void:
	debug_collisions_hint = bool(run_opts.get("collisions", false))
	debug_paths_hint = bool(run_opts.get("paths", false))
	debug_navigation_hint = bool(run_opts.get("navigation", false))

var loading := false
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
		capture = "KilnView"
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
	capture = "KilnView"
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

func _api_ping(_a):
	return _ok({"scene": scene_path, "dirty": dirty})

func _api_setting_get(a):
	var out := {}
	for k in a[0]:
		out[k] = _show(ProjectSettings.get_setting(k, ""), typeof(ProjectSettings.get_setting(k, "")))
	return {"values": out}

func _api_setting_set(a):
	var cur = ProjectSettings.get_setting(a[0], "")
	var v = a[1]
	if typeof(cur) != TYPE_STRING and typeof(cur) != TYPE_NIL:
		v = str_to_var(a[1])
	ProjectSettings.set_setting(a[0], v)
	var e := ProjectSettings.save()
	return _ok() if e == OK else _err(error_string(e))

func _setting_kind(h: int) -> String:
	match h:
		PROPERTY_HINT_RANGE: return "range"
		PROPERTY_HINT_ENUM: return "enum"
		PROPERTY_HINT_ENUM_SUGGESTION: return "enum_sugg"
		PROPERTY_HINT_FLAGS: return "flags"
		PROPERTY_HINT_FILE: return "file"
		PROPERTY_HINT_GLOBAL_FILE: return "file"
		PROPERTY_HINT_DIR: return "dir"
		PROPERTY_HINT_GLOBAL_DIR: return "dir"
		PROPERTY_HINT_MULTILINE_TEXT: return "multiline"
		PROPERTY_HINT_COLOR_NO_ALPHA: return "color_noalpha"
		PROPERTY_HINT_LAYERS_2D_RENDER, PROPERTY_HINT_LAYERS_2D_PHYSICS, PROPERTY_HINT_LAYERS_2D_NAVIGATION, PROPERTY_HINT_LAYERS_3D_RENDER, PROPERTY_HINT_LAYERS_3D_PHYSICS, PROPERTY_HINT_LAYERS_3D_NAVIGATION: return "layers"
	return ""

func _api_settings_list(_a):
	var out := []
	for p in ProjectSettings.get_property_list():
		var n: String = p.name
		if not (p.usage & PROPERTY_USAGE_EDITOR) or n.find("/") < 0:
			continue
		if n.begins_with("input/") or n.begins_with("autoload/") or n.begins_with("layer_names/") or n.begins_with("global_group/"):
			continue
		var cur = ProjectSettings.get_setting(n)
		var d = ProjectSettings.property_get_revert(n)
		var cs := var_to_str(cur)
		var ds := var_to_str(d) if d != null else ""
		out.append({"n": n, "t": p.type, "k": _setting_kind(p.hint), "hs": p.hint_string, "v": cs, "d": ds, "c": d != null and cs != ds})
	return _ok({"settings": out})

func _api_settings_set(a):
	ProjectSettings.set_setting(a[0], str_to_var(a[1]))
	var e := ProjectSettings.save()
	return _ok() if e == OK else _err(error_string(e))

func _api_settings_reset(a):
	ProjectSettings.set_setting(a[0], null)
	var e := ProjectSettings.save()
	return _ok() if e == OK else _err(error_string(e))

func _api_add_image(a):
	var parent = _node(a[0])
	var tex = load(a[1])
	if parent == null or tex == null or not (tex is Texture2D):
		return _err("Could not load " + str(a[1]) + " (use Import in Files first for new pictures)")
	var n: Node
	if scene is Node3D:
		n = Sprite3D.new()
		n.texture = tex
	elif scene is Control:
		n = TextureRect.new()
		n.texture = tex
	else:
		n = Sprite2D.new()
		n.texture = tex
	n.name = str(a[1]).get_file().get_basename()
	parent.add_child(n, true)
	n.owner = scene
	_record({"k": "tree", "node": n, "parent": parent, "idx": n.get_index(), "present": true, "owned": []})
	return _ok({"path": _path(n)})

func _tname(t: int) -> String:
	return type_string(t) if t != TYPE_NIL else "Variant"

func _api_class_list(_a):
	var out := []
	for c in ClassDB.get_class_list():
		out.append(str(c) + ":" + str(ClassDB.get_parent_class(c)))
	out.sort()
	return {"classes": out}

func _api_class_info(a):
	var c: String = a[0]
	if not ClassDB.class_exists(c):
		return _err("no class " + c)
	var methods := []
	for m in ClassDB.class_get_method_list(c, true):
		if str(m.name).begins_with("_") and not (m.flags & METHOD_FLAG_VIRTUAL):
			continue
		var args := []
		for ar in m.args:
			args.append(str(ar.name) + ":" + (ar.class_name if ar.class_name != "" else _tname(ar.type)))
		var r := ""
		if m.return.type != TYPE_NIL or m.return.class_name != "":
			r = m.return.class_name if m.return.class_name != "" else _tname(m.return.type)
		methods.append({"n": m.name, "a": args, "r": r, "s": bool(m.flags & METHOD_FLAG_STATIC), "v": bool(m.flags & METHOD_FLAG_VIRTUAL)})
	var props := []
	for p in ClassDB.class_get_property_list(c, true):
		if (p.usage & (PROPERTY_USAGE_GROUP | PROPERTY_USAGE_CATEGORY | PROPERTY_USAGE_SUBGROUP)) == 0 and str(p.name) != "" and not str(p.name).begins_with("_"):
			props.append({"n": p.name, "t": p.class_name if p.class_name != "" else _tname(p.type)})
	var sigs := []
	for s in ClassDB.class_get_signal_list(c, true):
		var args := []
		for ar in s.args:
			args.append(str(ar.name) + ":" + (ar.class_name if ar.class_name != "" else _tname(ar.type)))
		sigs.append({"n": s.name, "a": args})
	var consts := []
	for k in ClassDB.class_get_integer_constant_list(c, true):
		consts.append(k)
	return {"parent": ClassDB.get_parent_class(c), "methods": methods, "props": props, "signals": sigs, "consts": consts}

func _api_class_doc(a):
	var c: String = a[0]
	if not ClassDB.class_exists(c):
		return _err("no class " + c)
	var info = _api_class_info([c])
	var chain := []
	var up: String = ClassDB.get_parent_class(c)
	while up != "":
		chain.append(up)
		up = ClassDB.get_parent_class(up)
	var props := []
	for p in ClassDB.class_get_property_list(c, true):
		if p.usage & PROPERTY_USAGE_EDITOR or p.usage & PROPERTY_USAGE_SCRIPT_VARIABLE:
			var d = ClassDB.class_get_property_default_value(c, p.name)
			props.append({"n": p.name, "t": p.class_name if p.class_name != "" else _tname(p.type), "d": str(d)})
	var consts := []
	for k in ClassDB.class_get_integer_constant_list(c, true):
		consts.append({"n": k, "v": ClassDB.class_get_integer_constant(c, k), "e": ClassDB.class_get_integer_constant_enum(c, k, true)})
	var inheriters := []
	for k in ClassDB.get_inheriters_from_class(c):
		inheriters.append(str(k))
	inheriters.sort()
	info["props"] = props
	info["consts"] = consts
	info["chain"] = chain
	info["children"] = inheriters
	info["instance"] = ClassDB.can_instantiate(c)
	info["enums"] = Array(ClassDB.class_get_enum_list(c, true)).map(func(e): return str(e))
	return info

var _kiln_lint: Object = null

func _lint_tool() -> Object:
	if _kiln_lint == null and ClassDB.class_exists("KilnLint"):
		_kiln_lint = ClassDB.instantiate("KilnLint")
	return _kiln_lint

func _api_lint(a):
	var tool := _lint_tool()
	if tool != null:
		return _ok({"diags": tool.call("validate", str(a[0]), str(a[1]))})
	if has_method("kiln_validate_script"):
		return _ok({"diags": kiln_validate_script(str(a[0]), str(a[1]))})
	return _err("This engine build cannot check scripts. Run the installer again.")

func _api_complete(a):
	var tool := _lint_tool()
	if tool == null:
		return _err("This engine build cannot complete code. Run the installer again.")
	return _ok({"result": tool.call("complete", str(a[0]), str(a[1]), int(a[2]), int(a[3]))})

func _api_hint(a):
	var tool := _lint_tool()
	if tool == null:
		return _err("This engine build cannot show call hints. Run the installer again.")
	return _ok({"hint": str(tool.call("hint", str(a[0]), str(a[1]), int(a[2]), int(a[3])))})

func _api_lookup(a):
	var tool := _lint_tool()
	if tool == null:
		return _err("This engine build cannot look up symbols. Run the installer again.")
	return _ok({"result": tool.call("lookup", str(a[0]), str(a[1]), int(a[2]), int(a[3]), str(a[4]))})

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

func _api_check_script(a):
	var gd := GDScript.new()
	gd.source_code = a[0]
	var e := gd.reload()
	return _ok({"code": e, "msg": error_string(e)})

const GRID_SHADER: String = """
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, cull_disabled, shadows_disabled;
uniform float spacing = 1.0;
uniform float fade_far = 200.0;
varying vec3 wpos;
void vertex() {
	wpos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}
float lines(vec2 p, float s) {
	vec2 c = p / s;
	vec2 w = max(fwidth(c), vec2(0.00001));
	vec2 d = abs(fract(c - 0.5) - 0.5) / w;
	return 1.0 - clamp(min(d.x, d.y), 0.0, 1.0);
}
void fragment() {
	float minor = lines(wpos.xz, spacing);
	float major = lines(wpos.xz, spacing * 10.0);
	vec2 w = max(fwidth(wpos.xz), vec2(0.00001));
	float axis_x = 1.0 - clamp(abs(wpos.z) / w.y, 0.0, 1.0);
	float axis_z = 1.0 - clamp(abs(wpos.x) / w.x, 0.0, 1.0);
	float dist = length(wpos.xz - CAMERA_POSITION_WORLD.xz);
	float fade = 1.0 - smoothstep(fade_far * 0.35, fade_far, dist);
	vec3 col = vec3(0.62, 0.55, 0.5);
	float alpha = max(minor * 0.16, major * 0.42);
	col = mix(col, vec3(0.9, 0.25, 0.2), axis_x);
	col = mix(col, vec3(0.25, 0.45, 0.95), axis_z);
	alpha = max(alpha, max(axis_x, axis_z) * 0.85);
	ALBEDO = col;
	ALPHA = alpha * fade;
}
"""

const OUTLINE_COLOR: Color = Color(1.0, 0.55, 0.18, 1.0)

func _line_material(no_depth: bool) -> StandardMaterial3D:
	var m: StandardMaterial3D = StandardMaterial3D.new()
	m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	m.vertex_color_use_as_albedo = true
	m.no_depth_test = no_depth
	m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	return m

func _line_node(node_name: String, mesh: ArrayMesh, no_depth: bool) -> MeshInstance3D:
	var mi: MeshInstance3D = MeshInstance3D.new()
	mi.name = node_name
	mi.mesh = mesh
	mi.material_override = _line_material(no_depth)
	mi.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	mi.extra_cull_margin = 16384.0
	mi.layers = 1 << 19
	view.add_child(mi)
	return mi

func _hide_editor_layer_from_game(n: Node) -> void:
	if n is Camera3D and view != null and not view.is_ancestor_of(n):
		n.cull_mask &= ~(1 << 19)

func _make_helpers():
	var sh: Shader = Shader.new()
	sh.code = GRID_SHADER
	var gm: ShaderMaterial = ShaderMaterial.new()
	gm.shader = sh
	var plane: PlaneMesh = PlaneMesh.new()
	plane.size = Vector2(4000.0, 4000.0)
	grid3 = MeshInstance3D.new()
	grid3.name = "KilnGrid"
	grid3.mesh = plane
	grid3.material_override = gm
	grid3.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	grid3.layers = 1 << 19
	view.add_child(grid3)
	outline_mesh = ArrayMesh.new()
	helpers_mesh = ArrayMesh.new()
	outline3 = _line_node("KilnOutline", outline_mesh, true)
	helpers3 = _line_node("KilnHelpers", helpers_mesh, false)

func _update_grid(t: Vector3, d: float):
	if grid3 == null:
		return
	grid3.visible = show_grid and scene is Node3D and not mode2d
	var spacing: float = maxf(pow(10.0, floor(log(maxf(d, 0.5) / 8.0) / log(10.0))), 0.01)
	var gm: ShaderMaterial = grid3.material_override
	gm.set_shader_parameter("spacing", spacing)
	gm.set_shader_parameter("fade_far", 10000000.0 if ortho else spacing * 150.0)
	var big: float = spacing * 10.0
	grid3.position = Vector3(snappedf(t.x, big), 0.0, snappedf(t.z, big))
	grid3.scale = Vector3(maxf(spacing, 1.0), 1.0, maxf(spacing, 1.0))

func _apply_shade():
	var modes: Array = [Viewport.DEBUG_DRAW_DISABLED, Viewport.DEBUG_DRAW_UNSHADED, Viewport.DEBUG_DRAW_WIREFRAME, Viewport.DEBUG_DRAW_NORMAL_BUFFER, Viewport.DEBUG_DRAW_OVERDRAW,
		Viewport.DEBUG_DRAW_LIGHTING, Viewport.DEBUG_DRAW_SHADOW_ATLAS, Viewport.DEBUG_DRAW_DIRECTIONAL_SHADOW_ATLAS, Viewport.DEBUG_DRAW_PSSM_SPLITS, Viewport.DEBUG_DRAW_SSAO, Viewport.DEBUG_DRAW_SSIL,
		Viewport.DEBUG_DRAW_SCENE_LUMINANCE, Viewport.DEBUG_DRAW_DECAL_ATLAS, Viewport.DEBUG_DRAW_SDFGI, Viewport.DEBUG_DRAW_SDFGI_PROBES, Viewport.DEBUG_DRAW_GI_BUFFER, Viewport.DEBUG_DRAW_MOTION_VECTORS,
		Viewport.DEBUG_DRAW_INTERNAL_BUFFER, Viewport.DEBUG_DRAW_DISABLE_LOD, Viewport.DEBUG_DRAW_CLUSTER_OMNI_LIGHTS, Viewport.DEBUG_DRAW_CLUSTER_SPOT_LIGHTS, Viewport.DEBUG_DRAW_OCCLUDERS]
	view.debug_draw = modes[clampi(shade, 0, modes.size() - 1)]

func _refresh_env():
	if cam3 == null or scene == null or not (scene is Node3D):
		return
	var use_scene: bool = scene_env
	if not use_scene:
		for w in scene.find_children("*", "WorldEnvironment", true, false):
			if w.environment != null:
				use_scene = true
				break
	var has_sun: bool = scene.find_children("*", "DirectionalLight3D", true, false).size() > 0
	var want: Environment = null if use_scene else env_default
	if cam3.environment != want:
		cam3.environment = want
	sun3.visible = look_path == "" and not (use_scene and has_sun)

func _look_through(path: String):
	look_path = path
	if cam3 == null:
		return
	var n: Node = _node(path) if path != "" else null
	if n is Camera3D:
		n.current = true
		sun3.visible = false
	else:
		look_path = ""
		cam3.current = true
		sun3.visible = true

func _api_view3(a):
	var d: Dictionary = a[0]
	if d.has("ortho"):
		ortho = bool(d["ortho"])
	if d.has("shade"):
		shade = int(d["shade"])
		_apply_shade()
	if d.has("grid"):
		show_grid = bool(d["grid"])
	if d.has("gizmos"):
		show_gizmos = bool(d["gizmos"])
	if d.has("move_mode"):
		move_mode = int(d["move_mode"])
	if d.has("env") and cam3 != null:
		scene_env = bool(d["env"])
		cam3.environment = null if scene_env else env_default
	if d.has("tool"):
		_set_tool_mode(bool(d["tool"]))
	if d.has("quad_persp"):
		quad_persp = d["quad_persp"]
	if d.has("quad_view"):
		quad_view = int(d["quad_view"])
	if d.has("quad"):
		_set_quad(bool(d["quad"]))
	if d.has("sun") and sun3 != null:
		var sv: Array = d["sun"]
		sun3.rotation = Vector3(float(sv[0]), float(sv[1]), 0.0)
		sun3.light_energy = float(sv[2])
	if d.has("look"):
		_look_through(str(d["look"]))
	if cam3 != null:
		_apply_cam3()
	return _ok()

func _set_lines(mesh: ArrayMesh, verts: PackedVector3Array, cols: PackedColorArray):
	mesh.clear_surfaces()
	if verts.size() < 2:
		return
	var arrays: Array = []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = verts
	arrays[Mesh.ARRAY_COLOR] = cols
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_LINES, arrays)

func _line(vs: PackedVector3Array, cs: PackedColorArray, a: Vector3, b: Vector3, col: Color):
	vs.append(a)
	vs.append(b)
	cs.append(col)
	cs.append(col)

func _circle(vs: PackedVector3Array, cs: PackedColorArray, c: Vector3, ax: Vector3, ay: Vector3, r: float, col: Color, seg: int):
	var prev: Vector3 = c + ax * r
	for i in range(1, seg + 1):
		var ang: float = TAU * float(i) / float(seg)
		var p: Vector3 = c + (ax * cos(ang) + ay * sin(ang)) * r
		_line(vs, cs, prev, p, col)
		prev = p

func _box_lines(vs: PackedVector3Array, cs: PackedColorArray, xf: Transform3D, bb: AABB, col: Color):
	var c: Array = []
	for i in 8:
		var o: Vector3 = Vector3(bb.size.x * float(i & 1), bb.size.y * float((i >> 1) & 1), bb.size.z * float((i >> 2) & 1))
		c.append(xf * (bb.position + o))
	var edges: Array = [[0, 1], [2, 3], [4, 5], [6, 7], [0, 2], [1, 3], [4, 6], [5, 7], [0, 4], [1, 5], [2, 6], [3, 7]]
	for e in edges:
		_line(vs, cs, c[e[0]], c[e[1]], col)

func _visuals(n: Node, out: Array):
	if n is VisualInstance3D and not (n is Light3D):
		out.append(n)
	for c in n.get_children():
		_visuals(c, out)

func _outline_node(n: Node3D, vs: PackedVector3Array, cs: PackedColorArray):
	var list: Array = []
	_visuals(n, list)
	for v in list:
		_box_lines(vs, cs, v.global_transform, v.get_aabb(), OUTLINE_COLOR)

func _world_aabb(n: Node) -> AABB:
	var list: Array = []
	_visuals(n, list)
	var out: AABB = AABB()
	var first: bool = true
	for v in list:
		var wb: AABB = v.global_transform * v.get_aabb()
		if first:
			out = wb
			first = false
		else:
			out = out.merge(wb)
	return out

func _gizmo_node(n: Node3D, is_sel: bool, vs: PackedVector3Array, cs: PackedColorArray):
	var xf: Transform3D = n.global_transform
	var pos: Vector3 = xf.origin
	var fwd: Vector3 = -xf.basis.z.normalized()
	var right: Vector3 = xf.basis.x.normalized()
	var up: Vector3 = xf.basis.y.normalized()
	if n is DirectionalLight3D:
		var col: Color = Color(1.0, 0.85, 0.35, 0.95)
		_circle(vs, cs, pos, right, up, 0.5, col, 24)
		for i in 4:
			var ang: float = TAU * float(i) / 4.0
			var off: Vector3 = (right * cos(ang) + up * sin(ang)) * 0.5
			_line(vs, cs, pos + off, pos + off + fwd * 2.5, col)
		_line(vs, cs, pos, pos + fwd * 2.5, col)
	elif n is OmniLight3D:
		var col: Color = Color(1.0, 0.85, 0.35, 0.95)
		var r: float = n.omni_range if is_sel else 0.35
		_circle(vs, cs, pos, right, up, r, col, 32)
		_circle(vs, cs, pos, right, fwd, r, col, 32)
		_circle(vs, cs, pos, up, fwd, r, col, 32)
	elif n is SpotLight3D:
		var col: Color = Color(1.0, 0.85, 0.35, 0.95)
		var length: float = n.spot_range if is_sel else 2.0
		var rad: float = tan(deg_to_rad(n.spot_angle)) * length
		var tip: Vector3 = pos + fwd * length
		_circle(vs, cs, tip, right, up, rad, col, 32)
		for i in 4:
			var ang: float = TAU * float(i) / 4.0
			_line(vs, cs, pos, tip + (right * cos(ang) + up * sin(ang)) * rad, col)
	elif n is Camera3D:
		var col: Color = Color(0.85, 0.85, 0.9, 0.9)
		var length: float = 1.6
		var h: float = tan(deg_to_rad(n.fov) * 0.5) * length
		var w: float = h * 16.0 / 9.0
		var corners: Array = []
		for sx in [-1.0, 1.0]:
			for sy in [-1.0, 1.0]:
				corners.append(pos + fwd * length + right * w * sx + up * h * sy)
		for c in corners:
			_line(vs, cs, pos, c, col)
		_line(vs, cs, corners[0], corners[1], col)
		_line(vs, cs, corners[1], corners[3], col)
		_line(vs, cs, corners[3], corners[2], col)
		_line(vs, cs, corners[2], corners[0], col)
	elif n is CollisionShape3D:
		_shape_lines(n, vs, cs)
	elif n is AudioStreamPlayer3D:
		var col: Color = Color(0.45, 0.7, 1.0, 0.9)
		_circle(vs, cs, pos, right, up, 0.4, col, 20)
		_circle(vs, cs, pos, right, fwd, 0.4, col, 20)
		_circle(vs, cs, pos, up, fwd, 0.4, col, 20)
	elif n is Marker3D:
		_line(vs, cs, pos, pos + right * 0.5, Color(0.9, 0.25, 0.2, 1.0))
		_line(vs, cs, pos, pos + up * 0.5, Color(0.35, 0.85, 0.35, 1.0))
		_line(vs, cs, pos, pos - xf.basis.z.normalized() * 0.5, Color(0.25, 0.45, 0.95, 1.0))
	elif n is Path3D and n.curve != null:
		var pts: PackedVector3Array = n.curve.get_baked_points()
		for i in range(1, pts.size()):
			_line(vs, cs, xf * pts[i - 1], xf * pts[i], Color(0.95, 0.65, 0.25, 0.95))
	elif n is RayCast3D:
		_line(vs, cs, pos, xf * n.target_position, Color(0.95, 0.4, 0.4, 0.95))

func _shape_lines(n: CollisionShape3D, vs: PackedVector3Array, cs: PackedColorArray):
	if n.shape == null:
		return
	var dm: ArrayMesh = n.shape.get_debug_mesh()
	if dm == null or dm.get_surface_count() == 0:
		return
	var arr: Array = dm.surface_get_arrays(0)
	var pts: PackedVector3Array = arr[Mesh.ARRAY_VERTEX]
	var col: Color = Color(0.35, 0.9, 0.55, 0.9)
	var xf: Transform3D = n.global_transform
	for i in range(0, pts.size() - 1, 2):
		_line(vs, cs, xf * pts[i], xf * pts[i + 1], col)

func _tick_lines3():
	var ov: PackedVector3Array = PackedVector3Array()
	var oc: PackedColorArray = PackedColorArray()
	var hv: PackedVector3Array = PackedVector3Array()
	var hc: PackedColorArray = PackedColorArray()
	var selected: Dictionary = {}
	for p in sel_paths:
		var sn: Node = _node(str(p))
		if sn != null:
			selected[sn] = true
	for sn in selected:
		if sn is Node3D and sn != scene:
			_outline_node(sn, ov, oc)
	if show_gizmos:
		for n in _all_nodes():
			if n is Node3D and n.is_visible_in_tree():
				_gizmo_node(n, selected.has(n), hv, hc)
	_set_lines(outline_mesh, ov, oc)
	_set_lines(helpers_mesh, hv, hc)

class Gizmo2D extends Node2D:
	var host

	func _init():
		z_index = 4096
		z_as_relative = false

	func _draw():
		if host == null or host.scene == null or not host.show_gizmos:
			return
		if host.scene is Node3D and not host.mode2d:
			return
		var zoom: float = host.cam2["zoom"]
		var lw: float = 1.5 / maxf(zoom, 0.02)
		var fill: Color = Color(0.35, 0.9, 0.55, 0.18)
		var edge: Color = Color(0.35, 0.9, 0.55, 0.95)
		for n in host._all_nodes():
			if not (n is CanvasItem) or not n.is_visible_in_tree():
				continue
			if n is CollisionShape2D and n.shape != null:
				draw_set_transform_matrix(n.get_global_transform())
				var s: Shape2D = n.shape
				if s is RectangleShape2D:
					var r: Rect2 = Rect2(-s.size * 0.5, s.size)
					draw_rect(r, fill, true)
					draw_rect(r, edge, false, lw)
				elif s is CircleShape2D:
					draw_circle(Vector2.ZERO, s.radius, fill)
					draw_arc(Vector2.ZERO, s.radius, 0.0, TAU, 48, edge, lw)
				elif s is CapsuleShape2D:
					var half: float = maxf(s.height * 0.5 - s.radius, 0.0)
					var r2: Rect2 = Rect2(Vector2(-s.radius, -half), Vector2(s.radius * 2.0, half * 2.0))
					draw_rect(r2, fill, true)
					draw_circle(Vector2(0.0, -half), s.radius, fill)
					draw_circle(Vector2(0.0, half), s.radius, fill)
					draw_arc(Vector2(0.0, -half), s.radius, PI, TAU, 24, edge, lw)
					draw_arc(Vector2(0.0, half), s.radius, 0.0, PI, 24, edge, lw)
					draw_line(Vector2(-s.radius, -half), Vector2(-s.radius, half), edge, lw)
					draw_line(Vector2(s.radius, -half), Vector2(s.radius, half), edge, lw)
			elif n is CollisionPolygon2D and n.polygon.size() > 2:
				draw_set_transform_matrix(n.get_global_transform())
				var pts: PackedVector2Array = n.polygon
				draw_colored_polygon(pts, fill)
				var closed: PackedVector2Array = pts.duplicate()
				closed.append(pts[0])
				draw_polyline(closed, edge, lw)
			elif n is Marker2D:
				draw_set_transform_matrix(n.get_global_transform())
				var arm: float = 12.0 / maxf(zoom, 0.02)
				draw_line(Vector2(-arm, 0.0), Vector2(arm, 0.0), Color(0.9, 0.3, 0.25, 1.0), lw)
				draw_line(Vector2(0.0, -arm), Vector2(0.0, arm), Color(0.35, 0.85, 0.35, 1.0), lw)
			elif n is PointLight2D and n.texture != null:
				draw_set_transform_matrix(n.get_global_transform())
				var rr: float = maxf(n.texture.get_width(), n.texture.get_height()) * 0.5 * n.texture_scale
				draw_arc(n.offset, rr, 0.0, TAU, 48, Color(1.0, 0.85, 0.35, 0.8), lw)
				draw_circle(n.offset, 4.0 / maxf(zoom, 0.02), Color(1.0, 0.85, 0.35, 0.9))
			elif n is RayCast2D:
				draw_set_transform_matrix(n.get_global_transform())
				draw_line(Vector2.ZERO, n.target_position, Color(0.95, 0.5, 0.2, 0.95), lw)
				draw_circle(n.target_position, 3.5 / maxf(zoom, 0.02), Color(0.95, 0.5, 0.2, 0.95))
			elif n is Path2D and n.curve != null and n.curve.point_count > 1:
				draw_set_transform_matrix(n.get_global_transform())
				draw_polyline(n.curve.tessellate(), Color(0.45, 0.7, 1.0, 0.95), lw)
				for i in n.curve.point_count:
					draw_circle(n.curve.get_point_position(i), 4.0 / maxf(zoom, 0.02), Color(0.45, 0.7, 1.0, 1.0))
			elif n is VisibleOnScreenNotifier2D:
				draw_set_transform_matrix(n.get_global_transform())
				draw_rect(n.rect, Color(0.8, 0.8, 0.3, 0.9), false, lw)
			elif n is Camera2D:
				draw_set_transform_matrix(Transform2D.IDENTITY)
				var vw: float = float(ProjectSettings.get_setting("display/window/size/viewport_width", 1152))
				var vh: float = float(ProjectSettings.get_setting("display/window/size/viewport_height", 648))
				var half_size: Vector2 = Vector2(vw, vh) * 0.5 / n.zoom
				var c: Vector2 = n.get_screen_center_position()
				draw_rect(Rect2(c - half_size, half_size * 2.0), Color(0.85, 0.85, 0.9, 0.9), false, lw)
		draw_set_transform_matrix(Transform2D.IDENTITY)

func _tick_gizmo2():
	if gizmo2 == null:
		var g: Gizmo2D = Gizmo2D.new()
		g.host = self
		g.name = "KilnGizmo2D"
		view.add_child(g)
		gizmo2 = g
	gizmo2.queue_redraw()

func _process(_delta: float) -> bool:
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
	var now: int = Time.get_ticks_msec()
	var moving: bool = (now - cam_tick) < 300
	if lines_dirty or (not moving and now - lines_at > 700):
		lines_dirty = false
		lines_at = now
		_tick_gizmo2()
		if cam3 != null and scene is Node3D:
			_tick_lines3()
	return false

func _api_drop(a):
	var paths: Array = a[0]
	var moved: int = 0
	for p in paths:
		var n: Node = _node(str(p))
		if not (n is Node3D) or n == scene:
			continue
		var bb: AABB = _world_aabb(n)
		if bb.size == Vector3.ZERO:
			continue
		var cx: float = bb.position.x + bb.size.x * 0.5
		var cz: float = bb.position.z + bb.size.z * 0.5
		var surface_y: float = 0.0
		var best: float = -1.0e20
		for o in _all_nodes():
			if o is VisualInstance3D and not (o is Light3D) and o != n and not n.is_ancestor_of(o):
				var wb: AABB = o.global_transform * o.get_aabb()
				var inside: bool = cx >= wb.position.x and cx <= wb.end.x and cz >= wb.position.z and cz <= wb.end.z
				if inside and wb.end.y <= bb.position.y + 0.001 and wb.end.y > best:
					best = wb.end.y
		if best > -1.0e19:
			surface_y = best
		var old: Transform3D = n.transform
		var gt: Transform3D = n.global_transform
		gt.origin.y += surface_y - bb.position.y
		n.global_transform = gt
		_record({"k": "prop", "obj": n, "name": "transform", "old": old, "new": n.transform})
		moved += 1
	return _ok({"moved": moved})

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

var render_measure: bool = false
var tool_mode: bool = false
var tool_nodes: Array = []
var tool_tick: int = 0

func _set_tool_mode(on: bool):
	if on == tool_mode or not has_method("kiln_set_editor_hint"):
		return
	tool_mode = on
	kiln_set_editor_hint(on)
	tool_nodes.clear()

func _scan_tool_nodes():
	tool_nodes.clear()
	if scene == null or not tool_mode:
		return
	var stack: Array = [scene]
	while stack.size() > 0:
		var n: Node = stack.pop_back()
		var sc = n.get_script()
		if sc != null and sc.has_method("is_tool") and sc.is_tool():
			tool_nodes.append(n)
		for c in n.get_children():
			stack.append(c)

func _run_tool_scripts(delta: float):
	if not tool_mode or scene == null or playing:
		return
	tool_tick += 1
	if tool_tick % 30 == 1:
		_scan_tool_nodes()
	for n in tool_nodes:
		if is_instance_valid(n) and n.is_inside_tree():
			if n.has_method("_process") and n.is_processing():
				n._process(delta)
			if n.has_method("_physics_process") and n.is_physics_processing():
				n._physics_process(delta)


func _api_stats(_a):
	var rvp: RID = root.get_viewport_rid()
	if not render_measure:
		RenderingServer.viewport_set_measure_render_time(rvp, true)
		render_measure = true
	var draws: int = int(RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_DRAW_CALLS_IN_FRAME))
	var objects: int = int(RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_OBJECTS_IN_FRAME))
	var nodes: int = int(Performance.get_monitor(Performance.OBJECT_NODE_COUNT))
	return {
		"fps": int(Engine.get_frames_per_second()),
		"render_cpu": float(RenderingServer.viewport_get_measured_render_time_cpu(rvp)) + float(RenderingServer.get_frame_setup_time_cpu()),
		"render_gpu": float(RenderingServer.viewport_get_measured_render_time_gpu(rvp)),
		"draw": draws,
		"objects": objects,
		"mem": int(OS.get_static_memory_usage()),
		"nodes": nodes,
		"time_process": float(Performance.get_monitor(Performance.TIME_PROCESS)) * 1000.0,
		"time_physics": float(Performance.get_monitor(Performance.TIME_PHYSICS_PROCESS)) * 1000.0,
		"orphans": int(Performance.get_monitor(Performance.OBJECT_ORPHAN_NODE_COUNT)),
		"vram": int(Performance.get_monitor(Performance.RENDER_VIDEO_MEM_USED)),
		"pipes": [int(Performance.get_monitor(Performance.PIPELINE_COMPILATIONS_CANVAS)), int(Performance.get_monitor(Performance.PIPELINE_COMPILATIONS_MESH)), int(Performance.get_monitor(Performance.PIPELINE_COMPILATIONS_SURFACE)), int(Performance.get_monitor(Performance.PIPELINE_COMPILATIONS_DRAW)), int(Performance.get_monitor(Performance.PIPELINE_COMPILATIONS_SPECIALIZATION))],
		"active2d": int(Performance.get_monitor(Performance.PHYSICS_2D_ACTIVE_OBJECTS)),
		"active3d": int(Performance.get_monitor(Performance.PHYSICS_3D_ACTIVE_OBJECTS)),
	}

var theme_cache: Dictionary = {}

func _theme_open(path: String) -> Theme:
	if theme_cache.has(path):
		return theme_cache[path]
	var res = ResourceLoader.load(path, "Theme", ResourceLoader.CACHE_MODE_IGNORE)
	if res is Theme:
		theme_cache[path] = res
		return res
	return null

func _col_arr(c: Color) -> Array:
	return [c.r, c.g, c.b, c.a]

func _theme_box(b: StyleBox) -> Dictionary:
	var d := {"class": b.get_class()}
	if b is StyleBoxFlat:
		d["bg"] = _col_arr(b.bg_color)
		d["border_color"] = _col_arr(b.border_color)
		d["border"] = [b.border_width_left, b.border_width_top, b.border_width_right, b.border_width_bottom]
		d["radius"] = [b.corner_radius_top_left, b.corner_radius_top_right, b.corner_radius_bottom_right, b.corner_radius_bottom_left]
		d["margin"] = [b.content_margin_left, b.content_margin_top, b.content_margin_right, b.content_margin_bottom]
	return d

func _api_theme_load(a):
	var t: Theme = _theme_open(str(a[0]))
	if t == null:
		return _err("That file is not a Theme")
	var types := {}
	for ty in t.get_type_list():
		var e := {"colors": {}, "constants": {}, "font_sizes": {}, "styleboxes": {}, "fonts": []}
		for n in t.get_color_list(ty):
			e["colors"][n] = _col_arr(t.get_color(n, ty))
		for n in t.get_constant_list(ty):
			e["constants"][n] = t.get_constant(n, ty)
		for n in t.get_font_size_list(ty):
			e["font_sizes"][n] = t.get_font_size(n, ty)
		for n in t.get_stylebox_list(ty):
			e["styleboxes"][n] = _theme_box(t.get_stylebox(n, ty))
		for n in t.get_font_list(ty):
			e["fonts"].append(n)
		types[ty] = e
	return _ok({"types": types, "default_font_size": t.default_font_size})

func _theme_save(path: String, t: Theme):
	var err: int = ResourceSaver.save(t, path)
	if err != OK:
		return _err("Could not save the theme (error " + str(err) + ")")
	return _api_theme_load([path])

func _api_theme_set(a):
	# [path, type, kind, name, value]
	var path: String = str(a[0])
	var t: Theme = _theme_open(path)
	if t == null:
		return _err("That file is not a Theme")
	var ty: String = str(a[1])
	var kind: String = str(a[2])
	var nm: String = str(a[3])
	var v = a[4]
	match kind:
		"color":
			t.set_color(nm, ty, Color(float(v[0]), float(v[1]), float(v[2]), float(v[3])))
		"constant":
			t.set_constant(nm, ty, int(v))
		"font_size":
			t.set_font_size(nm, ty, int(v))
		"stylebox":
			var b: StyleBox = t.get_stylebox(nm, ty) if t.has_stylebox(nm, ty) else StyleBoxFlat.new()
			if b is StyleBoxFlat:
				var d: Dictionary = v
				if d.has("bg"):
					b.bg_color = Color(float(d["bg"][0]), float(d["bg"][1]), float(d["bg"][2]), float(d["bg"][3]))
				if d.has("border_color"):
					b.border_color = Color(float(d["border_color"][0]), float(d["border_color"][1]), float(d["border_color"][2]), float(d["border_color"][3]))
				if d.has("border"):
					b.border_width_left = int(d["border"][0])
					b.border_width_top = int(d["border"][1])
					b.border_width_right = int(d["border"][2])
					b.border_width_bottom = int(d["border"][3])
				if d.has("radius"):
					b.corner_radius_top_left = int(d["radius"][0])
					b.corner_radius_top_right = int(d["radius"][1])
					b.corner_radius_bottom_right = int(d["radius"][2])
					b.corner_radius_bottom_left = int(d["radius"][3])
				if d.has("margin"):
					b.content_margin_left = float(d["margin"][0])
					b.content_margin_top = float(d["margin"][1])
					b.content_margin_right = float(d["margin"][2])
					b.content_margin_bottom = float(d["margin"][3])
			t.set_stylebox(nm, ty, b)
		_:
			return _err("Unknown kind")
	return _theme_save(path, t)

func _api_theme_add(a):
	# [path, type, kind, name]
	var path: String = str(a[0])
	var t: Theme = _theme_open(path)
	if t == null:
		return _err("That file is not a Theme")
	var ty: String = str(a[1])
	var nm: String = str(a[3])
	if nm.strip_edges() == "" or ty.strip_edges() == "":
		return _err("Type a type and a name")
	match str(a[2]):
		"color":
			t.set_color(nm, ty, Color(1, 1, 1, 1))
		"constant":
			t.set_constant(nm, ty, 0)
		"font_size":
			t.set_font_size(nm, ty, 16)
		"stylebox":
			t.set_stylebox(nm, ty, StyleBoxFlat.new())
		_:
			return _err("Unknown kind")
	return _theme_save(path, t)

func _api_theme_remove(a):
	var path: String = str(a[0])
	var t: Theme = _theme_open(path)
	if t == null:
		return _err("That file is not a Theme")
	var ty: String = str(a[1])
	var nm: String = str(a[3])
	match str(a[2]):
		"color":
			t.clear_color(nm, ty)
		"constant":
			t.clear_constant(nm, ty)
		"font_size":
			t.clear_font_size(nm, ty)
		"stylebox":
			t.clear_stylebox(nm, ty)
		_:
			return _err("Unknown kind")
	return _theme_save(path, t)

func _api_theme_new(a):
	var path: String = str(a[0])
	var t := Theme.new()
	for ty in ["Button", "Label", "Panel", "LineEdit"]:
		t.set_color("font_color", ty, Color(0.9, 0.9, 0.9, 1)) if ty != "Panel" else null
	t.set_stylebox("normal", "Button", StyleBoxFlat.new())
	theme_cache[path] = t
	return _theme_save(path, t)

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
	if old_item == new_item:
		return _ok({"hit": true, "same": true})
	n.set_cell_item(cell, new_item, 0)
	_record({"k": "call", "obj": n, "label": "gridmap", "old_method": "set_cell_item", "old_args": [cell, old_item, old_orient], "new_method": "set_cell_item", "new_args": [cell, new_item, 0]})
	return _ok({"hit": true, "cell": [cell.x, cell.y, cell.z]})

func _api_curve(a):
	# [sel, sub, op, idx, x, y]
	var o = _target([a[0], a[1]])
	if not (o is Curve):
		return _err("Not a Curve")
	var op: String = str(a[2])
	if op == "set":
		var i: int = o.set_point_offset(int(a[3]), float(a[4]))
		o.set_point_value(i, float(a[5]))
		dirty = true
	elif op == "add":
		o.add_point(Vector2(float(a[4]), float(a[5])))
		dirty = true
	elif op == "del":
		o.remove_point(int(a[3]))
		dirty = true
	var pts: Array = []
	for i in o.point_count:
		var p: Vector2 = o.get_point_position(i)
		pts.append([p.x, p.y])
	var line: Array = []
	for i in 65:
		line.append(o.sample_baked(o.min_domain + (o.max_domain - o.min_domain) * float(i) / 64.0))
	return _ok({"pts": pts, "line": line, "min": o.min_value, "max": o.max_value, "min_x": o.min_domain, "max_x": o.max_domain})

func _api_gradient(a):
	# [sel, sub, op, idx, offset, colour]
	var o = _target([a[0], a[1]])
	if not (o is Gradient):
		return _err("Not a Gradient")
	var op: String = str(a[2])
	if op == "move":
		var cur: Color = o.get_color(int(a[3]))
		o.set_offset(int(a[3]), clampf(float(a[4]), 0.0, 1.0))
		dirty = true
	elif op == "add":
		var off: float = float(a[4])
		o.add_point(off, o.sample(off))
		dirty = true
	elif op == "del":
		if o.get_point_count() > 1:
			o.remove_point(int(a[3]))
			dirty = true
	elif op == "color":
		var c: Array = a[5]
		o.set_color(int(a[3]), Color(float(c[0]), float(c[1]), float(c[2]), float(c[3])))
		dirty = true
	var stops: Array = []
	for i in o.get_point_count():
		var col: Color = o.get_color(i)
		stops.append({"o": o.get_offset(i), "c": [col.r, col.g, col.b, col.a]})
	var line: Array = []
	for i in 48:
		var s: Color = o.sample(float(i) / 47.0)
		line.append([s.r, s.g, s.b, s.a])
	return _ok({"stops": stops, "line": line})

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

func _place_new(n: Node):
	if n is Node3D and cam3 != null and scene is Node3D:
		n.global_position = Vector3(snappedf(cam3s["tx"], 0.5), snappedf(cam3s["ty"], 0.5), snappedf(cam3s["tz"], 0.5))
	elif n is Node2D:
		var centre: Vector2 = view.canvas_transform.affine_inverse() * (Vector2(size) * 0.5)
		n.global_position = centre.snapped(Vector2(8, 8))

func _api_add_kind(a):
	var parent = _node(a[0])
	if parent == null:
		return _err("No parent")
	var cls: String = str(a[1])
	if not ClassDB.class_exists(cls) or not ClassDB.can_instantiate(cls):
		return _err("Unknown kind " + cls)
	var n: Node = ClassDB.instantiate(cls)
	n.name = str(a[2]) if str(a[2]) != "" else cls
	var preset: Dictionary = {}
	if a.size() > 3 and a[3] is Dictionary:
		preset = a[3]
	for prop in preset:
		var v = preset[prop]
		if v is String and v.begins_with("new:"):
			var rc: String = v.substr(4)
			if ClassDB.class_exists(rc) and ClassDB.can_instantiate(rc):
				n.set(prop, ClassDB.instantiate(rc))
		else:
			n.set(prop, v)
	parent.add_child(n, true)
	n.owner = scene
	_place_new(n)
	_record({"k": "tree", "node": n, "parent": parent, "idx": n.get_index(), "present": true, "owned": []})
	return _ok({"path": _path(n)})

var dual: bool = false
var play_undo: Array = []
var play_start: Dictionary = {}

func _api_dual(a):
	dual = bool(a[0])
	return _ok({"dual": dual})

func _api_game_size(a):
	game_px = Vector2i(maxi(int(a[0]), 64), maxi(int(a[1]), 64))
	if playing:
		root.size = game_px
	return _ok()

func _entry_label(e: Dictionary) -> String:
	var k: String = str(e.get("k", ""))
	if k == "prop":
		var o = e["obj"]
		if not is_instance_valid(o):
			return "Change"
		var who: String = str(o.name) if o is Node else str(o.get_class())
		return "Set " + str(e["name"]).replace("_", " ") + " of " + who
	if k == "tree":
		var n = e["node"]
		var nm: String = str(n.name) if is_instance_valid(n) else "part"
		return ("Add " if e["present"] else "Delete ") + nm
	if k == "reparent":
		return "Move " + (str(e["node"].name) if is_instance_valid(e["node"]) else "part")
	if k == "multi":
		return "Layout change"
	if k == "call":
		return "Edit " + str(e.get("label", "settings"))
	return k

func _api_history(_a):
	var out: Array = []
	for e in undo_stack:
		out.append(_entry_label(e))
	return {"undo": out, "redo": redo_stack.size()}

func _is_locked(n: Node) -> bool:
	var cur: Node = n
	while cur != null and cur != scene.get_parent():
		if cur.has_meta("_edit_lock_"):
			return true
		cur = cur.get_parent()
	return false

func _api_lock(a):
	var n = _node(a[0])
	if n == null or n == scene:
		return _err("Pick a part")
	if bool(a[1]):
		n.set_meta("_edit_lock_", true)
	else:
		n.remove_meta("_edit_lock_")
	dirty = true
	return _ok()

func _aabb_points(bb: AABB) -> Array:
	var pts: Array = [bb.get_center()]
	for i in 8:
		pts.append(bb.position + Vector3(bb.size.x * float(i & 1), bb.size.y * float((i >> 1) & 1), bb.size.z * float((i >> 2) & 1)))
	return pts

func _vertex_snap(n: Node3D):
	var mine: AABB = _world_aabb(n)
	if mine.size == Vector3.ZERO:
		return
	var best: float = maxf(0.05, float(cam3s["dist"]) * 0.03)
	var shift: Vector3 = Vector3.ZERO
	var found: bool = false
	var my_pts: Array = _aabb_points(mine)
	for o in _all_nodes():
		if o is VisualInstance3D and not (o is Light3D) and o != n and not n.is_ancestor_of(o) and not o.is_ancestor_of(n):
			var wb: AABB = o.global_transform * o.get_aabb()
			for tp in _aabb_points(wb):
				for mp in my_pts:
					var d: float = tp.distance_to(mp)
					if d < best:
						best = d
						shift = tp - mp
						found = true
	if found:
		n.global_position += shift

func _guide_snap(n, zoom: float):
	var gx: Array = xsnap.get("gx", [])
	var gy: Array = xsnap.get("gy", [])
	if gx.is_empty() and gy.is_empty():
		return
	var gp: Vector2 = n.get_global_transform().origin
	var th: float = 6.0 / maxf(zoom, 0.02)
	var moved: bool = false
	for gv in gx:
		if absf(gp.x - float(gv)) < th:
			gp.x = float(gv)
			moved = true
	for gv in gy:
		if absf(gp.y - float(gv)) < th:
			gp.y = float(gv)
			moved = true
	if moved:
		n.global_position = gp

func _rect_drag(n, xstate: Dictionary, handle: int, d: Vector2):
	var hx: int = [-1, 0, 1, 1, 1, 0, -1, -1][handle]
	var hy: int = [-1, -1, -1, 0, 1, 1, 1, 0][handle]
	if n is Control:
		var pos: Vector2 = xstate["position"]
		var sz: Vector2 = xstate["size"]
		var np: Vector2 = pos
		var ns: Vector2 = sz
		if hx < 0:
			np.x = pos.x + d.x
			ns.x = sz.x - d.x
		elif hx > 0:
			ns.x = sz.x + d.x
		if hy < 0:
			np.y = pos.y + d.y
			ns.y = sz.y - d.y
		elif hy > 0:
			ns.y = sz.y + d.y
		ns = ns.max(n.get_combined_minimum_size())
		n.position = np
		n.size = ns
	elif n is Node2D and n.has_method("get_rect"):
		var r: Rect2 = n.get_rect()
		var sc: Vector2 = xstate["scale"]
		var base: Vector2 = Vector2(maxf(absf(r.size.x * sc.x), 1.0), maxf(absf(r.size.y * sc.y), 1.0))
		var f: Vector2 = Vector2(1.0 + float(hx) * d.x / base.x, 1.0 + float(hy) * d.y / base.y)
		n.scale = Vector2(sc.x * maxf(f.x, 0.01), sc.y * maxf(f.y, 0.01))

func _auto_mask(n: TileMapLayer, c: Vector2i) -> int:
	var m: int = 0
	if n.get_cell_source_id(c + Vector2i(0, -1)) != -1:
		m |= 1
	if n.get_cell_source_id(c + Vector2i(1, 0)) != -1:
		m |= 2
	if n.get_cell_source_id(c + Vector2i(0, 1)) != -1:
		m |= 4
	if n.get_cell_source_id(c + Vector2i(-1, 0)) != -1:
		m |= 8
	return m

func _auto_refresh(n: TileMapLayer, c: Vector2i, row: int):
	var src: int = n.get_cell_source_id(c)
	if src == -1:
		return
	n.set_cell(c, src, Vector2i(_auto_mask(n, c), row), 0)

const DEFAULT_RES: Dictionary = {
	"MeshInstance3D": {"mesh": "BoxMesh"},
	"CollisionShape3D": {"shape": "BoxShape3D"},
	"CollisionShape2D": {"shape": "RectangleShape2D"},
	"Path3D": {"curve": "Curve3D"},
	"Path2D": {"curve": "Curve2D"},
	"WorldEnvironment": {"environment": "Environment"},
	"Sprite2D": {"texture": "PlaceholderTexture2D"},
	"Sprite3D": {"texture": "PlaceholderTexture2D"},
	"AnimatedSprite2D": {"sprite_frames": "SpriteFrames"},
	"NavigationRegion3D": {"navigation_mesh": "NavigationMesh"},
	"NavigationRegion2D": {"navigation_polygon": "NavigationPolygon"},
	"GPUParticles2D": {"process_material": "ParticleProcessMaterial"},
	"GPUParticles3D": {"process_material": "ParticleProcessMaterial"},
}

func _default_resources(n: Node):
	var cls: String = n.get_class()
	if not DEFAULT_RES.has(cls):
		return
	var want: Dictionary = DEFAULT_RES[cls]
	for prop in want:
		var rc: String = want[prop]
		if n.get(prop) == null and ClassDB.class_exists(rc) and ClassDB.can_instantiate(rc):
			n.set(prop, ClassDB.instantiate(rc))

func _api_pseudoloc(a):
	TranslationServer.pseudolocalization_enabled = bool(a[0])
	return _ok()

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
			hit = n.get_global_rect().has_point(n.get_viewport().get_canvas_transform().affine_inverse() * p)
		elif n is Node2D and n.has_method("get_rect"):
			var local: Vector2 = n.get_global_transform().affine_inverse() * (n.get_viewport().get_canvas_transform().affine_inverse() * p)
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
		var canvas: Transform2D = n.get_viewport().get_canvas_transform()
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

const MAT_PROPS: Array = ["albedo_color", "albedo_texture", "metallic", "roughness", "emission_enabled", "emission", "emission_energy_multiplier", "transparency", "cull_mode", "shading_mode"]

func _mat_target(n: Node):
	if n is GeometryInstance3D:
		if n.material_override != null:
			return n.material_override
		if n is MeshInstance3D and n.mesh != null and n.mesh.get_surface_count() > 0:
			var over = n.get_surface_override_material(0)
			if over != null:
				return over
			return n.mesh.surface_get_material(0)
	return null

func _api_material(a):
	var n = _node(a[0])
	if not (n is GeometryInstance3D):
		return _ok({"has": false, "std": false, "props": []})
	var m = _mat_target(n)
	var out: Array = []
	if m is BaseMaterial3D:
		for pn in MAT_PROPS:
			out.append({"n": pn, "s": _show(m.get(pn), typeof(m.get(pn)))})
	return _ok({"has": m != null, "std": m is BaseMaterial3D, "kind": m.get_class() if m != null else "", "props": out})

func _api_material_set(a):
	var n = _node(a[0])
	if not (n is GeometryInstance3D):
		return _err("Pick a 3D part with a surface")
	var m = _mat_target(n)
	if not (m is BaseMaterial3D):
		var fresh: StandardMaterial3D = StandardMaterial3D.new()
		_record({"k": "prop", "obj": n, "name": "material_override", "old": n.material_override, "new": fresh, "nomerge": true})
		n.material_override = fresh
		m = fresh
	var name: String = str(a[1])
	var old = m.get(name)
	var nv = _parse(m, name, str(a[2]))
	if typeof(nv) == TYPE_NIL and str(a[2]) != "" and typeof(old) != TYPE_OBJECT:
		return _err("Could not read that value")
	m.set(name, nv)
	_record({"k": "prop", "obj": m, "name": name, "old": old, "new": m.get(name)})
	return _ok()

const ANCHOR_PROPS: Array = ["anchor_left", "anchor_top", "anchor_right", "anchor_bottom", "offset_left", "offset_top", "offset_right", "offset_bottom"]

func _api_anchors(a):
	var n = _node(a[0])
	if not (n is Control):
		return _err("Not a screen part")
	var old: Dictionary = {}
	for pn in ANCHOR_PROPS:
		old[pn] = n.get(pn)
	n.set_anchors_and_offsets_preset(int(a[1]), Control.PRESET_MODE_MINSIZE, 0)
	var entries: Array = []
	for pn in ANCHOR_PROPS:
		if n.get(pn) != old[pn]:
			entries.append({"k": "prop", "obj": n, "name": pn, "old": old[pn], "new": n.get(pn), "nomerge": true})
	if entries.size() > 0:
		_record({"k": "multi", "entries": entries})
	return _ok()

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
		trans.append([str(sm.get_transition_from(i)), str(sm.get_transition_to(i))])
	var anims: Array = []
	var tree: AnimationTree = _node(str(a[0]))
	var pl = tree.get_node_or_null(tree.anim_player)
	if pl is AnimationPlayer:
		for an in pl.get_animation_list():
			anims.append(str(an))
	return _ok({"has": true, "states": states, "trans": trans, "anims": anims})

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
	sm.add_transition(str(a[1]), str(a[2]), AnimationNodeStateMachineTransition.new())
	return _ok()

func _api_sm_disconnect(a):
	var sm = _sm(str(a[0]))
	if sm == null:
		return _err("No state machine")
	for i in sm.get_transition_count():
		if str(sm.get_transition_from(i)) == str(a[1]) and str(sm.get_transition_to(i)) == str(a[2]):
			sm.remove_transition_by_index(i)
			return _ok()
	return _err("No such link")

func _api_sm_move(a):
	var sm = _sm(str(a[0]))
	if sm == null or not sm.has_node(str(a[1])):
		return _err("No such state")
	sm.set_node_position(str(a[1]), Vector2(float(a[2]), float(a[3])))
	return _ok()

func _api_bones(a):
	var n = _node(a[0])
	if not (n is Skeleton3D):
		return _ok({"has": false})
	var out: Array = []
	for i in n.get_bone_count():
		var e: Vector3 = n.get_bone_pose_rotation(i).get_euler() * 180.0 / PI
		out.append({"n": n.get_bone_name(i), "p": n.get_bone_parent(i), "r": [e.x, e.y, e.z]})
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

const ENV_PRESETS: Dictionary = {
	"Noon": {"background_mode": 1, "background_color": Color(0.55, 0.72, 0.95), "ambient_light_source": 2, "ambient_light_color": Color(0.82, 0.86, 0.92), "ambient_light_energy": 1.0, "fog_enabled": false, "glow_enabled": true},
	"Dusk": {"background_mode": 1, "background_color": Color(0.85, 0.45, 0.3), "ambient_light_source": 2, "ambient_light_color": Color(0.9, 0.55, 0.45), "ambient_light_energy": 0.7, "fog_enabled": true, "fog_light_color": Color(0.9, 0.5, 0.35), "fog_density": 0.01, "glow_enabled": true},
	"Night": {"background_mode": 1, "background_color": Color(0.03, 0.04, 0.09), "ambient_light_source": 2, "ambient_light_color": Color(0.2, 0.25, 0.45), "ambient_light_energy": 0.4, "fog_enabled": false, "glow_enabled": true},
	"Fog": {"background_mode": 1, "background_color": Color(0.6, 0.62, 0.66), "ambient_light_source": 2, "ambient_light_color": Color(0.7, 0.72, 0.76), "ambient_light_energy": 0.9, "fog_enabled": true, "fog_light_color": Color(0.65, 0.67, 0.7), "fog_density": 0.05, "glow_enabled": false},
	"Clear": {"background_mode": 1, "background_color": Color(0.2, 0.21, 0.24), "ambient_light_source": 2, "ambient_light_color": Color(0.6, 0.6, 0.65), "ambient_light_energy": 1.0, "fog_enabled": false, "glow_enabled": false},
}

func _api_env_preset(a):
	var n = _node(a[0])
	if not (n is WorldEnvironment) or n.environment == null or not ENV_PRESETS.has(str(a[1])):
		return _err("Pick a Sky and fog part")
	var env: Environment = n.environment
	var entries: Array = []
	var want: Dictionary = ENV_PRESETS[str(a[1])]
	for prop in want:
		var old = env.get(prop)
		env.set(prop, want[prop])
		entries.append({"k": "prop", "obj": env, "name": prop, "old": old, "new": env.get(prop), "nomerge": true})
	_record({"k": "multi", "entries": entries})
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

func _api_poly_get(a):
	var n = _node(a[0])
	var pts: PackedVector2Array = PackedVector2Array()
	var kind: String = ""
	if n is Polygon2D or n is CollisionPolygon2D:
		pts = n.polygon
		kind = "polygon"
	elif n is Line2D:
		pts = n.points
		kind = "line"
	if kind == "":
		return _ok({"kind": ""})
	var t: Transform2D = n.get_global_transform_with_canvas()
	var out: Array = []
	for p in pts:
		out.append([p.x, p.y])
	return _ok({"kind": kind, "pts": out, "gt": [t.x.x, t.x.y, t.y.x, t.y.y, t.origin.x, t.origin.y]})

func _api_poly_set(a):
	var n = _node(a[0])
	var pts: PackedVector2Array = PackedVector2Array()
	for p in a[1]:
		pts.append(Vector2(float(p[0]), float(p[1])))
	var prop: String = "polygon" if (n is Polygon2D or n is CollisionPolygon2D) else "points"
	if not (n is Polygon2D or n is CollisionPolygon2D or n is Line2D):
		return _err("Pick a polygon or line")
	var old = n.get(prop)
	n.set(prop, pts)
	_record({"k": "prop", "obj": n, "name": prop, "old": old, "new": pts, "nomerge": true})
	return _ok()

func _api_shape2d(a):
	var n = _node(a[0])
	if not (n is CollisionShape2D) or n.shape == null:
		return _ok({"kind": ""})
	var t: Transform2D = n.get_global_transform_with_canvas()
	var gt: Array = [t.x.x, t.x.y, t.y.x, t.y.y, t.origin.x, t.origin.y]
	var sh: Shape2D = n.shape
	if sh is RectangleShape2D:
		return _ok({"kind": "rect", "w": sh.size.x, "h": sh.size.y, "gt": gt})
	if sh is CircleShape2D:
		return _ok({"kind": "circle", "r": sh.radius, "gt": gt})
	if sh is CapsuleShape2D:
		return _ok({"kind": "capsule", "r": sh.radius, "h": sh.height, "gt": gt})
	return _ok({"kind": ""})

func _api_shape2d_set(a):
	var n = _node(a[0])
	if not (n is CollisionShape2D) or n.shape == null:
		return _err("Pick a collision shape")
	var sh: Shape2D = n.shape
	if sh is RectangleShape2D:
		var old: Vector2 = sh.size
		sh.size = Vector2(maxf(float(a[1]), 1.0), maxf(float(a[2]), 1.0))
		_record({"k": "prop", "obj": sh, "name": "size", "old": old, "new": sh.size})
	elif sh is CircleShape2D:
		var oldr: float = sh.radius
		sh.radius = maxf(float(a[1]), 1.0)
		_record({"k": "prop", "obj": sh, "name": "radius", "old": oldr, "new": sh.radius})
	elif sh is CapsuleShape2D:
		var oldh: float = sh.height
		sh.radius = maxf(float(a[1]), 1.0)
		sh.height = maxf(float(a[2]), sh.radius * 2.0)
		_record({"k": "prop", "obj": sh, "name": "height", "old": oldh, "new": sh.height})
	return _ok()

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

func _api_meta(a):
	var n = _node(a[0])
	if n == null:
		return _err("Gone")
	n.set_meta(str(a[1]), a[2])
	dirty = true
	return _ok()


var res_clip: Resource
var edit_res: Resource

func _api_close(_a):
	_clear_scene()
	scene_path = ""
	return _ok()

func _ct_swap(from: Node, to: Node):
	var parent: Node = from.get_parent()
	var idx: int = from.get_index()
	var owned := []
	var all := []
	_desc(from, all)
	for d in all:
		if d.owner == scene:
			owned.append(d)
	var nm: StringName = from.name
	for c in from.get_children():
		from.remove_child(c)
		to.add_child(c)
	parent.remove_child(from)
	to.name = nm
	parent.add_child(to, true)
	parent.move_child(to, idx)
	to.owner = scene
	for d in owned:
		d.owner = scene

func _api_change_type(a):
	var n = _node(a[0])
	if n == null or n == scene:
		return _err("The scene root cannot change type here")
	var cls: String = a[1]
	if not ClassDB.class_exists(cls) or not ClassDB.can_instantiate(cls) or not ClassDB.is_parent_class(cls, "Node"):
		return _err("Not a node type: " + cls)
	var nn: Node = ClassDB.instantiate(cls)
	var scr = n.get_script()
	if scr != null and ClassDB.is_parent_class(cls, scr.get_instance_base_type()):
		nn.set_script(scr)
	for p in nn.get_property_list():
		if not (p.usage & PROPERTY_USAGE_STORAGE) or p.name in ["name", "owner", "scene_file_path", "script"]:
			continue
		if p.name in n and typeof(n.get(p.name)) == p.type:
			nn.set(p.name, n.get(p.name))
	for g in n.get_groups():
		if not str(g).begins_with("_"):
			nn.add_to_group(g, true)
	for m in n.get_meta_list():
		nn.set_meta(m, n.get_meta(m))
	_ct_swap(n, nn)
	_record({"k": "call", "obj": self, "old_method": "_ct_swap", "old_args": [nn, n], "new_method": "_ct_swap", "new_args": [n, nn]})
	return _ok({"path": _path(nn)})

func _own_branch(n: Node, root: Node):
	for c in n.get_children():
		c.owner = root
		if c.scene_file_path == "":
			_own_branch(c, root)

func _api_save_branch(a):
	var n = _node(a[0])
	if n == null:
		return _err("No node")
	var d: Node = n.duplicate()
	d.scene_file_path = ""
	_own_branch(d, d)
	var ps := PackedScene.new()
	var e: int = ps.pack(d)
	if e == OK:
		e = ResourceSaver.save(ps, a[1])
	d.free()
	if e != OK:
		return _err("Could not save: " + error_string(e))
	return _ok()

func _api_merge(a):
	var parent = _node(a[0])
	var ps = load(a[1])
	if parent == null or ps == null or not (ps is PackedScene):
		return _err("Could not merge " + str(a[1]))
	var inst: Node = _edit_instantiate(ps)
	var out := []
	var entries := []
	for c in inst.get_children():
		var d: Node = c.duplicate()
		parent.add_child(d, true)
		_own_tree(d)
		entries.append({"k": "tree", "node": d, "parent": parent, "idx": d.get_index(), "present": true, "owned": []})
		out.append(_path(d))
	inst.free()
	if entries.size() > 0:
		_record({"k": "multi", "entries": entries})
	return _ok({"paths": out})

func _api_editable(a):
	var n = _node(a[0])
	if n == null or n == scene or n.scene_file_path == "":
		return _err("Not an instanced scene")
	var v: bool = a[1]
	scene.set_editable_instance(n, v)
	_record({"k": "call", "obj": scene, "old_method": "set_editable_instance", "old_args": [n, not v], "new_method": "set_editable_instance", "new_args": [n, v]})
	return _ok()

func _ml_do(n: Node, list: Array):
	n.scene_file_path = ""
	for d in list:
		d.owner = scene

func _ml_undo(n: Node, f: String, list: Array):
	for d in list:
		d.owner = n
	n.scene_file_path = f

func _api_make_local(a):
	var n = _node(a[0])
	if n == null or n == scene or n.scene_file_path == "":
		return _err("Not an instanced scene")
	var f: String = n.scene_file_path
	var all := []
	_desc(n, all)
	var list := []
	for d in all:
		if d.owner == n:
			list.append(d)
	scene.set_editable_instance(n, false)
	_ml_do(n, list)
	_record({"k": "call", "obj": self, "old_method": "_ml_undo", "old_args": [n, f, list], "new_method": "_ml_do", "new_args": [n, list]})
	return _ok()

func _slot(a) -> Object:
	var o := _target([a[0], a[1]])
	if o == null:
		return null
	if not (o.get(a[2]) is Resource):
		return null
	return o

func _api_res_copy(a):
	var o := _slot(a)
	if o == null:
		return _err("Nothing in that slot")
	res_clip = o.get(a[2])
	return _ok()

func _api_res_paste(a):
	var o := _target([a[0], a[1]])
	if o == null or res_clip == null:
		return _err("Nothing copied")
	var old = o.get(a[2])
	var r: Resource = res_clip if res_clip.resource_path != "" else res_clip.duplicate()
	o.set(a[2], r)
	if o.get(a[2]) != r:
		return _err("That resource does not fit this slot")
	_record({"k": "prop", "obj": o, "name": a[2], "old": old, "new": r, "nomerge": true})
	return _ok()

func _api_res_unique(a):
	var o := _slot(a)
	if o == null:
		return _err("Nothing in that slot")
	var old: Resource = o.get(a[2])
	var r: Resource = old.duplicate()
	o.set(a[2], r)
	_record({"k": "prop", "obj": o, "name": a[2], "old": old, "new": r, "nomerge": true})
	return _ok()

func _api_res_save(a):
	var o := _slot(a)
	if o == null:
		return _err("Nothing in that slot")
	var e: int = ResourceSaver.save(o.get(a[2]), a[3], 4)
	if e != OK:
		return _err("Could not save: " + error_string(e))
	return _ok()

func _api_res_edit(a):
	var r = load(a[0])
	if r == null or not (r is Resource) or r is PackedScene:
		return _err("Could not open " + str(a[0]))
	edit_res = r
	return _ok({"cls": r.get_class()})

func _api_res_save_edit(_a):
	if edit_res == null or edit_res.resource_path == "":
		return _err("No resource open")
	var e: int = ResourceSaver.save(edit_res, edit_res.resource_path)
	if e != OK:
		return _err("Could not save: " + error_string(e))
	return _ok()

func _api_res_close(_a):
	edit_res = null
	return _ok()
