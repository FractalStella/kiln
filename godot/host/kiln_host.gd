extends SceneTree

var capture := "KilnView"
var quad: bool = false
var quad_view: int = 0
var quad_persp: Array = [0.6, 0.5, 8.0, 0.0, 0.0, 0.0]
var quadv: SubViewport
var quad_views: Array = []
var quad_cams: Array = []
var two: bool = false
var two_view: int = 1
var side_shade: Array = [0, 0, 0, 0]
var side_helpers: Array = [true, true, true, true]
var cinematic: bool = false
var cinematic_saved: Array = []
var pip_path: String = ""
var pip_view: SubViewport
var pip_cam: Camera3D
var pip_rect: TextureRect
var pip_frame: ColorRect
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
	if OS.get_environment("KILN_GAME") == "" and OS.get_environment("KILN_NO_TOOL") == "" and _has_tool("set_editor_hint"):
		tool_mode = true
		# Engine code now believes the full editor exists: calls to EditorNode, EditorSettings, EditorHelp or EditorUndoRedoManager crash. editor_guard.patch guards the known ones; after an engine update search the engine for new ones.
		_tool("set_editor_hint", [true])
	if OS.get_environment("KILN_GAME") == "":
		# The text saver opens the .tscn for writing, then reads it for its uid: save-and-swap keeps the old file there.
		OS.set_use_file_access_save_and_swap(true)
	if _has_tool("load_uid_cache"):
		# Without the editor, ResourceSaver has no uid callback and scenes were saved without uid= (27 of 28 scenes changed on open + save): KilnTools binds this.
		_tool("load_uid_cache")
	# With the editor flag on, saving a scene with an unknown class deletes its data unless missing classes are kept. Never call Object.property_can_revert on scene nodes from here: it crashed the engine.
	if _has_tool("keep_missing_classes"):
		_tool("keep_missing_classes")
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

func _unshare_resources(n: Node):
	# A copy of a node must not share its built-in shapes, materials and curves with the original (or with another scene it was pasted from).
	for info in n.get_property_list():
		if info.type != TYPE_OBJECT or not (int(info.usage) & PROPERTY_USAGE_STORAGE) or info.name == "script":
			continue
		var v = n.get(info.name)
		if v is Resource and not (v is Script):
			var rp: String = v.resource_path
			var own: String = rp.get_slice("::", 0)
			if rp == "" or (rp.contains("::") and (own.ends_with(".tscn") or own.ends_with(".scn"))):
				n.set(info.name, v.duplicate())
	if n.scene_file_path == "" or n == scene:
		for c in n.get_children():
			_unshare_resources(c)

func _own_tree(n: Node):
	if n != scene:
		n.owner = scene
	if n.scene_file_path == "" or n == scene:
		for c in n.get_children():
			_own_tree(c)

var scene_stash := {}
var stash_order := []
const STASH_LIMIT := 12

func _drop_stash(path: String):
	if not scene_stash.has(path):
		return
	var kept: Dictionary = scene_stash[path]
	if is_instance_valid(kept["scene"]):
		kept["scene"].free()
	scene_stash.erase(path)
	stash_order.erase(path)

func _stash_current():
	if scene == null or scene_path == "" or dirty or (undo_stack.is_empty() and redo_stack.is_empty()):
		return
	_drop_stash(scene_path)
	view.remove_child(scene)
	scene_stash[scene_path] = {"scene": scene, "packed": scene_packed, "undo": undo_stack.duplicate(), "redo": redo_stack.duplicate(), "time": FileAccess.get_modified_time(scene_path), "deps": _instanced_times(scene)}
	stash_order.append(scene_path)
	scene = null
	while stash_order.size() > STASH_LIMIT:
		_drop_stash(stash_order[0])

func _instanced_times(root: Node) -> Dictionary:
	var out := {}
	var all := [root]
	_desc(root, all)
	for n in all:
		var file: String = n.scene_file_path
		if file != "" and not out.has(file):
			out[file] = FileAccess.get_modified_time(file)
		if n == root and file != "":
			var packed = ResourceLoader.load(file, "PackedScene", ResourceLoader.CACHE_MODE_REUSE)
			if packed is PackedScene:
				var base = packed.get_state().get_node_instance(0)
				if base is PackedScene and base.resource_path != "":
					out[base.resource_path] = FileAccess.get_modified_time(base.resource_path)
	return out

func _take_stash(path: String) -> bool:
	if not scene_stash.has(path):
		return false
	var kept: Dictionary = scene_stash[path]
	if FileAccess.get_modified_time(path) != kept["time"] or not is_instance_valid(kept["scene"]) or _instanced_times(kept["scene"]) != kept.get("deps", {}):
		_drop_stash(path)
		return false
	scene = kept["scene"]
	scene_packed = kept["packed"]
	undo_stack.assign(kept["undo"])
	redo_stack.assign(kept["redo"])
	scene_stash.erase(path)
	stash_order.erase(path)
	return true

func _record_call(label: String, target: Object, old_method: String, old_args: Array, new_method: String, new_args: Array):
	_record({"k": "call", "obj": target, "label": label, "old_method": old_method, "old_args": old_args, "new_method": new_method, "new_args": new_args})

func _anim_restore(an: Animation, snapshot: Animation):
	while an.get_track_count() > 0:
		an.remove_track(0)
	for i in snapshot.get_track_count():
		snapshot.copy_track(i, an)
	an.length = snapshot.length
	an.loop_mode = snapshot.loop_mode
	an.step = snapshot.step

func _record_anim(an: Animation, before: Animation):
	_record_call("animation", self, "_anim_restore", [an, before], "_anim_restore", [an, an.duplicate(true)])

func _clear_scene():
	_free_pristine()
	if scene != null:
		view.remove_child(scene)
		scene.queue_free()
		scene = null
	undo_stack.clear()
	redo_stack.clear()
	dirty = false

func _setup_cam():
	mode2d = false
	force3d = false
	view.disable_3d = false
	_build_cam(scene is Node3D)

func _build_cam(is3: bool):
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
var force3d := false

func _view3() -> bool:
	return (scene is Node3D or force3d) and not mode2d

func _apply_canvas_cull():
	view.canvas_cull_mask = 0 if _view3() else 0xFFFFFFFF

func _api_retexture(a):
	# A picture was imported again: give the open scene the new picture without reloading the scene, so nothing the user did is lost.
	var fresh := {}
	for p in a[0]:
		var path := str(p)
		if ResourceLoader.exists(path):
			var loaded = ResourceLoader.load(path, "", ResourceLoader.CACHE_MODE_REPLACE)
			if loaded != null:
				fresh[path] = loaded
	var changed := 0
	if scene != null and not fresh.is_empty():
		for n in _all_nodes():
			for info in n.get_property_list():
				if info.type != TYPE_OBJECT or not (int(info.usage) & PROPERTY_USAGE_STORAGE):
					continue
				var v = n.get(info.name)
				if v is Resource and fresh.has(v.resource_path) and v != fresh[v.resource_path]:
					n.set(info.name, fresh[v.resource_path])
					changed += 1
	return _ok({"n": changed})

func _api_view_mode(a):
	mode2d = str(a[0]) == "2d"
	var was_forced: bool = force3d
	force3d = (not mode2d) and not (scene is Node3D)
	view.disable_3d = mode2d and scene is Node3D
	if force3d or was_forced:
		_build_cam(force3d)
		_apply_2d_override()
	_apply_canvas_cull()
	return _ok({"mode": "2d" if mode2d else "3d"})

func _apply_cam2():
	var z: float = cam2["zoom"]
	view.canvas_transform = Transform2D(Vector2(z, 0), Vector2(0, z), Vector2(cam2["ox"], cam2["oy"]))

var cam_tick := 0

func _composite() -> bool:
	return quad or two or pip_path != "" or onion_on

func _apply_view_size():
	if not _composite() or quadv == null:
		view.size = size
		return
	var rects: Array = quadv.get_children().filter(func(n): return n is TextureRect and n != pip_rect and not n.has_meta("kiln_ghost"))
	if rects.size() != 4:
		view.size = size
		return
	quadv.size = size
	var third := Vector2i(maxi(size.x / 3, 64), maxi(size.y / 3, 64))
	if quad:
		view.size = Vector2i(size.x - third.x, size.y)
	elif two:
		view.size = Vector2i(maxi(size.x / 2, 64), size.y)
	else:
		view.size = size
	rects[0].position = Vector2.ZERO
	rects[0].size = Vector2(view.size)
	for i in 3:
		var used: bool = quad or (two and i == 0)
		rects[i + 1].visible = used
		quad_views[i].render_target_update_mode = SubViewport.UPDATE_ALWAYS if used else SubViewport.UPDATE_DISABLED
		if quad:
			quad_views[i].size = third
			rects[i + 1].position = Vector2(view.size.x, third.y * i)
			rects[i + 1].size = Vector2(third)
		elif used:
			quad_views[i].size = Vector2i(maxi(size.x - view.size.x, 64), size.y)
			rects[i + 1].position = Vector2(view.size.x, 0)
			rects[i + 1].size = Vector2(quad_views[i].size)
	_place_pip()

func _place_pip():
	if pip_rect == null:
		return
	var shown: bool = pip_path != "" and pip_view != null
	pip_rect.visible = shown
	pip_frame.visible = shown
	if not shown:
		return
	var wide: int = clampi(int(view.size.x * 0.26), 96, 520)
	var tall: int = maxi(wide * 9 / 16, 54)
	pip_view.size = Vector2i(wide, tall)
	var at := Vector2(view.size.x - wide - 14, view.size.y - tall - 14)
	pip_rect.position = at
	pip_rect.size = Vector2(wide, tall)
	pip_frame.position = at - Vector2(2, 2)
	pip_frame.size = Vector2(wide + 4, tall + 4)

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
	pip_frame = ColorRect.new()
	pip_frame.color = Color(0.91, 0.52, 0.28)
	pip_frame.visible = false
	quadv.add_child(pip_frame)
	pip_view = SubViewport.new()
	pip_view.name = "KilnPip"
	pip_view.msaa_3d = view.msaa_3d
	pip_view.process_mode = Node.PROCESS_MODE_DISABLED
	pip_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	root.add_child(pip_view)
	pip_cam = Camera3D.new()
	pip_cam.current = true
	pip_view.add_child(pip_cam)
	pip_rect = TextureRect.new()
	pip_rect.texture = pip_view.get_texture()
	pip_rect.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	pip_rect.stretch_mode = TextureRect.STRETCH_SCALE
	pip_rect.visible = false
	quadv.add_child(pip_rect)

func _set_composite():
	var on: bool = _composite()
	if on:
		_ensure_quad()
	if quadv != null:
		quadv.render_target_update_mode = SubViewport.UPDATE_ALWAYS if on else SubViewport.UPDATE_DISABLED
		pip_view.render_target_update_mode = SubViewport.UPDATE_ALWAYS if pip_path != "" else SubViewport.UPDATE_DISABLED
		if not on:
			for sv in quad_views:
				sv.render_target_update_mode = SubViewport.UPDATE_DISABLED
	capture = "KilnQuad" if on else "KilnView"
	_apply_view_size()
	if cam3 != null:
		_apply_cam3()

func _update_quad_cams(t: Vector3, d: float):
	if not (quad or two) or quad_cams.size() < 3:
		return
	var sides: Array = []
	if quad:
		for v in 4:
			if v != quad_view:
				sides.append(v)
	else:
		sides.append(two_view if two_view != quad_view else (quad_view + 1) % 4)
	var dirs: Array = [Vector3.UP, Vector3.BACK, Vector3.RIGHT]
	var ups: Array = [Vector3(0, 0, -1), Vector3.UP, Vector3.UP]
	for slot in sides.size():
		var c: Camera3D = quad_cams[slot]
		var v: int = sides[slot]
		c.environment = cam3.environment
		quad_views[slot].debug_draw = _debug_draw_for(int(side_shade[v]))
		c.cull_mask = 0xFFFFF if bool(side_helpers[v]) else 0xFFFFF & ~(1 << 19)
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

func _copy_camera(from: Camera3D, to: Camera3D, fallback: Environment):
	to.global_transform = from.global_transform
	to.projection = from.projection
	to.fov = from.fov
	to.size = from.size
	to.near = from.near
	to.far = from.far
	to.keep_aspect = from.keep_aspect
	to.h_offset = from.h_offset
	to.v_offset = from.v_offset
	to.frustum_offset = from.frustum_offset
	to.cull_mask = from.cull_mask & ~(1 << 19)
	to.environment = from.environment if from.environment != null else fallback
	to.attributes = from.attributes

func _game_camera() -> Camera3D:
	if scene == null or not (scene is Node3D):
		return null
	var first: Camera3D = null
	for n in _all_nodes():
		if n is Camera3D:
			if first == null:
				first = n
			if n.get("current") == true:
				return n
	return first

func _tick_cameras():
	if cam3 == null or scene == null:
		return
	if pip_path != "" and pip_cam != null:
		var chosen = _node(pip_path)
		if chosen is Camera3D:
			_copy_camera(chosen, pip_cam, cam3.environment)
	if not cinematic:
		return
	var shot: Camera3D = _game_camera()
	if shot == null:
		return
	if cinematic_saved.is_empty():
		cinematic_saved = [cam3.fov, cam3.near, cam3.keep_aspect, cam3.cull_mask, cam3.environment]
	_copy_camera(shot, cam3, cinematic_saved[4])
	for helper in [grid3, outline3, helpers3]:
		if helper != null:
			helper.visible = false

func _leave_cinematic():
	if cinematic_saved.is_empty() or cam3 == null:
		return
	cam3.fov = cinematic_saved[0]
	cam3.near = cinematic_saved[1]
	cam3.keep_aspect = cinematic_saved[2]
	cam3.cull_mask = cinematic_saved[3]
	cam3.environment = cinematic_saved[4]
	cam3.attributes = null
	cam3.h_offset = 0.0
	cam3.v_offset = 0.0
	cam3.frustum_offset = Vector2.ZERO
	cinematic_saved = []
	for helper in [outline3, helpers3]:
		if helper != null:
			helper.visible = true
	_apply_cam3()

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
	if scene is Node3D or force3d:
		view.size_2d_override = Vector2i.ZERO
		return
	var pw: int = int(ProjectSettings.get_setting("display/window/size/viewport_width", 1152))
	var ph: int = int(ProjectSettings.get_setting("display/window/size/viewport_height", 648))
	view.size_2d_override = Vector2i(maxi(pw, 1), maxi(ph, 1))
	view.size_2d_override_stretch = false


func _api_open(a):
	var fresh: bool = a.size() > 1 and str(a[1]) == "fresh"
	if scene != null and scene_path != str(a[0]):
		_stash_current()
	_clear_scene()
	if fresh:
		_drop_stash(str(a[0]))
	if _take_stash(str(a[0])):
		scene_path = a[0]
		_apply_2d_override()
		view.add_child(scene)
		capture = "KilnQuad" if _composite() else "KilnView"
		_setup_cam()
		return _ok({"root": str(scene.name), "is3d": scene is Node3D, "isui": scene is Control, "inherited": scene_packed.get_state().get_base_scene_state() != null})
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
	capture = "KilnQuad" if _composite() else "KilnView"
	_setup_cam()
	return _ok({"root": str(scene.name), "is3d": scene is Node3D, "isui": scene is Control, "inherited": inherited})

func _api_new(a):
	if not ClassDB.class_exists(a[1]) or not ClassDB.can_instantiate(a[1]):
		return _err("Unknown node type " + str(a[1]))
	var n: Node = ClassDB.instantiate(a[1])
	n.name = a[2]
	var ps := PackedScene.new()
	ps.pack(n)
	var printing := Engine.print_error_messages
	Engine.print_error_messages = false
	var e := ResourceSaver.save(ps, a[0])
	Engine.print_error_messages = printing
	n.free()
	if e != OK:
		return _err("Could not save: " + error_string(e))
	return _api_open([a[0]])

func _desc(n: Node, out: Array):
	for c in n.get_children():
		out.append(c)
		_desc(c, out)

func _tree(n: Node) -> Dictionary:
	var d := {"n": str(n.name), "c": n.get_class(), "p": _path(n), "s": n.get_script() != null, "sp": (n.get_script().resource_path if n.get_script() != null else ""), "i": n != scene and n.scene_file_path != "", "k": []}
	if n is CanvasItem or n is Node3D:
		d["v"] = n.visible
	if n.has_meta("_edit_lock_"):
		d["l"] = true
	if n.has_meta("_edit_group_"):
		d["g"] = true
	var wired: PackedStringArray = []
	for sig in n.get_signal_list():
		for link in n.get_signal_connection_list(sig.name):
			if int(link.flags) & CONNECT_PERSIST and not wired.has(str(sig.name)):
				wired.append(str(sig.name))
	if wired.size() > 0:
		d["sg"] = ", ".join(wired)
	var member := []
	for group in n.get_groups():
		if not str(group).begins_with("_"):
			member.append(str(group))
	if member.size() > 0:
		d["gr"] = ", ".join(PackedStringArray(member))
	if n != scene and n.scene_file_path != "" and n.get_scene_instance_load_placeholder():
		d["ph"] = true
	if n != scene and n.scene_file_path != "":
		d["f"] = n.scene_file_path
	if n.unique_name_in_owner:
		d["u"] = true
	var notes: Array = _renderer_notes(n)
	if _has_tool("configuration_warnings"):
		notes.append_array(Array(_tool("configuration_warnings", [n])))
	if notes.size() > 0:
		d["w"] = notes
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

var pristine := {}

func _free_pristine():
	for key in pristine:
		if is_instance_valid(pristine[key]):
			pristine[key].free()
	pristine.clear()

func _default_of(o: Object, name: String) -> Array:
	if o is Node and o != scene and o.scene_file_path != "":
		var key: String = o.scene_file_path + "|" + str(FileAccess.get_modified_time(o.scene_file_path))
		if not pristine.has(key):
			var ps = load(o.scene_file_path)
			if ps is PackedScene:
				pristine[key] = _edit_instantiate(ps)
		if pristine.has(key) and name in pristine[key]:
			return [true, pristine[key].get(name)]
	var sc = o.get_script()
	if sc != null:
		for p in sc.get_script_property_list():
			if p.name == name:
				return [true, sc.get_property_default_value(name)]
	for p in ClassDB.class_get_property_list(o.get_class()):
		if p.name == name:
			return [true, ClassDB.class_get_property_default_value(o.get_class(), name)]
	return [false, null]

func _differs(now, base) -> bool:
	if typeof(now) != typeof(base):
		var numbers := [TYPE_INT, TYPE_FLOAT]
		if typeof(now) in numbers and typeof(base) in numbers:
			return not is_equal_approx(float(now), float(base))
		if typeof(now) == TYPE_OBJECT and typeof(base) == TYPE_NIL:
			return now != null
		return true
	if typeof(now) == TYPE_FLOAT:
		return not is_equal_approx(now, base)
	return now != base

func _api_overrides(a):
	var n = _node(a[0])
	if n == null or n == scene or n.scene_file_path == "":
		return _err("Not an instanced scene")
	var ps = load(n.scene_file_path)
	if not (ps is PackedScene):
		return _err("The original scene could not be read")
	var base: Node = _edit_instantiate(ps)
	var found := []
	var all := [n]
	_desc(n, all)
	for node in all:
		if node != n and node.owner != n and not scene.is_editable_instance(n):
			continue
		var inside: NodePath = n.get_path_to(node)
		var original: Node = base.get_node_or_null(inside)
		if original == null:
			continue
		for property in node.get_property_list():
			var prop: String = property["name"]
			if not (int(property["usage"]) & PROPERTY_USAGE_STORAGE) or prop in ["name", "owner", "scene_file_path", "script", "unique_name_in_owner"]:
				continue
			if not (prop in original) or not _differs(node.get(prop), original.get(prop)):
				continue
			found.append({"node": _path(node), "inside": str(inside), "prop": prop, "was": var_to_str(original.get(prop)).left(120), "now": var_to_str(node.get(prop)).left(120)})
	base.free()
	return _ok({"file": n.scene_file_path, "list": found})

func _api_override_revert(a):
	var n = _node(a[0])
	if n == null or n == scene or n.scene_file_path == "":
		return _err("Not an instanced scene")
	var node: Node = n.get_node_or_null(str(a[1]))
	var ps = load(n.scene_file_path)
	if node == null or not (ps is PackedScene):
		return _err("That node is gone")
	var base: Node = _edit_instantiate(ps)
	var original: Node = base.get_node_or_null(str(a[1]))
	if original == null:
		base.free()
		return _err("The original has no such node")
	var value: Variant = original.get(str(a[2]))
	base.free()
	var old: Variant = node.get(str(a[2]))
	node.set(str(a[2]), value)
	_record({"k": "prop", "obj": node, "name": str(a[2]), "old": old, "new": value, "nomerge": true})
	return _api_overrides([a[0]])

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
			out.append({"group": p.name, "sub": bool(u & PROPERTY_USAGE_SUBGROUP), "hs": p.hint_string})
			continue
		if not (u & PROPERTY_USAGE_EDITOR):
			continue
		var v = o.get(p.name)
		var item := {"n": p.name, "t": p.type, "h": p.hint, "hs": p.hint_string, "s": _show(v, p.type)}
		if p.type == TYPE_OBJECT and v is Resource:
			item["res"] = v.get_class()
			item["rp"] = v.resource_path
		var back: Array = _default_of(o, p.name)
		if back[0] and p.name != "script" and _differs(v, back[1]):
			var shown: String = _show(back[1], p.type)
			if not shown.begins_with("[") or back[1] is Array:
				item["d"] = shown
				item["r"] = true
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

var records_made := 0

func _path_snapshot() -> Dictionary:
	var props := []
	var tracks := []
	if scene == null:
		return {"props": props, "tracks": tracks}
	var all := [scene]
	_desc(scene, all)
	for x in all:
		if x != scene and x.owner != scene:
			continue
		for p in x.get_property_list():
			if not (p.usage & PROPERTY_USAGE_STORAGE):
				continue
			if p.type == TYPE_NODE_PATH:
				var np: NodePath = x.get(p.name)
				var t = _path_target(x, np)
				if t != null:
					props.append([x, p.name, t, np.get_concatenated_subnames(), -1])
			elif p.type == TYPE_ARRAY:
				var arr = x.get(p.name)
				if arr is Array:
					for i in arr.size():
						if arr[i] is NodePath:
							var t2 = _path_target(x, arr[i])
							if t2 != null:
								props.append([x, p.name, t2, arr[i].get_concatenated_subnames(), i])
		if x is AnimationMixer:
			var root = x.get_node_or_null(x.root_node)
			if root == null:
				continue
			for lib_name in x.get_animation_library_list():
				var lib: AnimationLibrary = x.get_animation_library(lib_name)
				if lib == null or (lib.resource_path != "" and not lib.resource_path.contains("::")):
					continue
				for anim_name in lib.get_animation_list():
					var anim: Animation = lib.get_animation(anim_name)
					if anim == null or (anim.resource_path != "" and not anim.resource_path.contains("::")):
						continue
					for i in anim.get_track_count():
						var tp: NodePath = anim.track_get_path(i)
						var t3 = _path_target(root, tp)
						if t3 != null:
							tracks.append([anim, i, t3, tp.get_concatenated_subnames(), root])
	return {"props": props, "tracks": tracks}

func _path_target(from: Node, np: NodePath):
	if np.is_empty() or np.is_absolute() or np.get_name_count() == 0:
		return null
	var names := PackedStringArray()
	for i in np.get_name_count():
		names.append(str(np.get_name(i)))
	return from.get_node_or_null(NodePath("/".join(names)))

func _path_with(from: Node, to: Node, sub: String) -> NodePath:
	var text := str(from.get_path_to(to))
	if sub != "":
		text += ":" + sub
	return NodePath(text)

func _path_fix(snap: Dictionary) -> Array:
	var out := []
	for e in snap["props"]:
		var x = e[0]
		var t = e[2]
		if not is_instance_valid(x) or not is_instance_valid(t) or not x.is_inside_tree() or not t.is_inside_tree():
			continue
		var now := _path_with(x, t, e[3])
		if e[4] < 0:
			var old = x.get(e[1])
			if old != now:
				x.set(e[1], now)
				out.append({"k": "prop", "obj": x, "name": e[1], "old": old, "new": now, "nomerge": true})
		else:
			var old_arr: Array = x.get(e[1])
			if e[4] < old_arr.size() and old_arr[e[4]] != now:
				var arr: Array = old_arr.duplicate()
				arr[e[4]] = now
				x.set(e[1], arr)
				out.append({"k": "prop", "obj": x, "name": e[1], "old": old_arr, "new": arr, "nomerge": true})
	for e in snap["tracks"]:
		var anim: Animation = e[0]
		var t = e[2]
		var root = e[4]
		if not is_instance_valid(t) or not is_instance_valid(root) or not t.is_inside_tree() or not root.is_inside_tree():
			continue
		var before: NodePath = anim.track_get_path(e[1])
		var now := _path_with(root, t, e[3])
		if before != now:
			anim.track_set_path(e[1], now)
			out.append({"k": "call", "obj": anim, "old_method": "track_set_path", "old_args": [e[1], before], "new_method": "track_set_path", "new_args": [e[1], now]})
	return out

func _paths_follow(made_before: int, snap: Dictionary):
	var fixes := _path_fix(snap)
	if fixes.is_empty():
		return
	var done := []
	var count := mini(records_made - made_before, undo_stack.size())
	for i in count:
		done.push_front(undo_stack.pop_back())
	done.append_array(fixes)
	_record({"k": "multi", "entries": done})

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
	records_made += 1
	undo_stack.append(entry)
	if undo_stack.size() > 200:
		undo_stack.pop_front()
	redo_stack.clear()
	dirty = true

func _api_tool_button(a):
	var o := _target([a[0], a[1]])
	if o == null:
		return _err("Nothing selected")
	var c = o.get(str(a[2]))
	if not (c is Callable) or not c.is_valid():
		return _err("This button only works in a @tool script")
	c.call()
	dirty = true
	return _ok()

func _api_set(a):
	var o := _target([a[0], a[1]])
	if o == null:
		return _err("Nothing selected")
	var name: String = a[2]
	var old = o.get(name)
	var nv = _parse(o, name, a[3])
	if typeof(nv) == TYPE_NIL and a[3] != "" and typeof(old) != TYPE_OBJECT:
		return _err("Could not read that value")
	if nv is PackedScene and scene_path != "" and (nv.resource_path == scene_path or _scene_uses(nv.resource_path, scene_path, 0)):
		return _err("A scene cannot hold itself (it would never finish loading). To restart, call get_tree().reload_current_scene() instead")
	o.set(name, nv)
	var scene_was_dirty := dirty
	var in_a_resource_file := str(a[0]).begins_with("@res:")
	_record({"k": "prop", "obj": o, "name": name, "old": old, "new": o.get(name), "res_only": in_a_resource_file})
	if in_a_resource_file:
		dirty = scene_was_dirty
	return _ok({"s": _show(o.get(name), typeof(o.get(name)))})

func _api_newres(a):
	var o := _target([a[0], a[1]])
	if o == null:
		return _err("Nothing selected")
	var r = null
	if str(a[3]).begins_with("script:"):
		var sc = load(str(a[3]).substr(7))
		if not (sc is Script) or not sc.can_instantiate():
			return _err("Cannot make " + str(a[3]).substr(7).get_file())
		r = sc.new()
		if not (r is Resource):
			return _err(str(a[3]).substr(7).get_file() + " is not a Resource")
	elif not ClassDB.class_exists(a[3]) or not ClassDB.can_instantiate(a[3]):
		return _err("Cannot make " + str(a[3]))
	else:
		r = ClassDB.instantiate(a[3])
	var old = o.get(a[2])
	o.set(a[2], r)
	_record({"k": "prop", "obj": o, "name": a[2], "old": old, "new": r})
	return _ok()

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

func _renderer_notes(n: Node) -> Array:
	var method: String = str(ProjectSettings.get_setting_with_override("rendering/renderer/rendering_method"))
	var out := []
	if method == "forward_plus" or not (n is WorldEnvironment) or n.environment == null:
		return out
	var missing := ["ssr_enabled", "ssil_enabled", "sdfgi_enabled", "volumetric_fog_enabled"]
	if method == "mobile":
		missing.append("ssao_enabled")
	for key in missing:
		if key in n.environment and bool(n.environment.get(key)):
			out.append(key.trim_suffix("_enabled").to_upper().replace("_", " ") + " is not available with this project's renderer, so the game will not show it.")
	return out

func _api_add_custom(a):
	var parent = _node(a[0])
	var script = load(a[2])
	if parent == null or not (script is Script) or not ClassDB.class_exists(a[1]) or not ClassDB.can_instantiate(a[1]):
		return _err("Could not make that add-on node")
	var made = ClassDB.instantiate(a[1])
	if not (made is Node):
		return _err(str(a[1]) + " is not a node type")
	made.name = str(a[3])
	made.set_script(script)
	parent.add_child(made, true)
	made.owner = scene
	_record({"k": "tree", "node": made, "parent": parent, "idx": made.get_index(), "present": true, "owned": []})
	return _ok({"path": _path(made)})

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

func _own_new_nodes(n: Node):
	for child in n.get_children():
		if child.owner == null:
			child.owner = scene
		if child.scene_file_path == "":
			_own_new_nodes(child)

var audio_preview: AudioStreamPlayer

func _api_audio_preview(a):
	if audio_preview == null:
		audio_preview = AudioStreamPlayer.new()
		audio_preview.process_mode = Node.PROCESS_MODE_ALWAYS
		root.add_child(audio_preview)
	audio_preview.stop()
	if str(a[0]) == "":
		return _ok()
	var stream = load(str(a[0])) if str(a[0]).begins_with("res://") else null
	if not (stream is AudioStream):
		return _err("Save the sound as a file first, then it can be heard here")
	audio_preview.stream = stream
	audio_preview.play()
	return _ok({"length": stream.get_length()})

func _api_renderer(_a):
	return _ok({"method": RenderingServer.get_current_rendering_method(), "driver": RenderingServer.get_current_rendering_driver_name(), "asked": str(ProjectSettings.get_setting_with_override("rendering/renderer/rendering_method"))})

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
		var info: Dictionary = _tool("shader_node_info", [node])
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

func _api_new_res_file(a):
	if not ClassDB.class_exists(a[0]) or not ClassDB.can_instantiate(a[0]):
		return _err("Cannot make " + str(a[0]))
	var made = ClassDB.instantiate(a[0])
	if not (made is Resource):
		return _err(str(a[0]) + " is not a resource")
	var stem: String = "res://new_" + str(a[0]).to_snake_case()
	var path: String = stem + ".tres"
	var count := 2
	while FileAccess.file_exists(path):
		path = stem + str(count) + ".tres"
		count += 1
	var error: int = ResourceSaver.save(made, path)
	if error != OK:
		return _err("Could not save: " + error_string(error))
	return _ok({"path": path})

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

func _api_sprite_collision(a):
	var n = _node(a[0])
	if not (n is Sprite2D) or n.texture == null:
		return _err("Pick a sprite with a picture first")
	if n == scene:
		return _err("The scene root has no parent to put a sibling in")
	var image: Image = n.texture.get_image()
	if image == null:
		return _err("Could not read the picture")
	if image.is_compressed():
		image.decompress()
	var rect: Rect2 = n.get_rect()
	if n.region_enabled:
		image = image.get_region(Rect2i(n.region_rect))
	var bits := BitMap.new()
	bits.create_from_image_alpha(image, 0.1)
	var outlines: Array[PackedVector2Array] = bits.opaque_to_polygons(Rect2i(Vector2i.ZERO, image.get_size()), 2.0)
	if outlines.is_empty():
		return _err("The picture has no solid pixels")
	var outline: PackedVector2Array = outlines[0]
	for o in outlines:
		if o.size() > outline.size():
			outline = o
	var scale_to: Vector2 = rect.size / Vector2(image.get_size())
	var points := PackedVector2Array()
	for p in outline:
		points.append(rect.position + p * scale_to)
	var poly := CollisionPolygon2D.new()
	poly.name = "CollisionPolygon2D"
	poly.polygon = points
	poly.transform = n.transform
	var parent: Node = n.get_parent()
	parent.add_child(poly, true)
	poly.owner = scene
	_record({"k": "tree", "node": poly, "parent": parent, "idx": poly.get_index(), "present": true, "owned": []})
	dirty = true
	return _ok({"path": _path(poly)})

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
	var off: bool = _has_tool("set_scripting")
	if off:
		_tool("set_scripting", [false])
	var n: Node = ps.instantiate(state) if state >= 0 else ps.instantiate()
	if off:
		_tool("set_scripting", [true])
	return n

func _scene_uses(path: String, target: String, depth: int) -> bool:
	if depth > 12:
		return false
	for d in ResourceLoader.get_dependencies(path):
		var dep: String = d.get_slice("::", 2) if d.contains("::") else d
		if dep == "" or dep.begins_with("uid://"):
			dep = ResourceUID.get_id_path(ResourceUID.text_to_id(d.get_slice("::", 0))) if d.begins_with("uid://") else dep
		if dep == target:
			return true
		if (dep.ends_with(".tscn") or dep.ends_with(".scn")) and _scene_uses(dep, target, depth + 1):
			return true
	return false

func _api_instance(a):
	var parent = _node(a[0])
	var ps = load(a[1])
	if parent == null or ps == null or not (ps is PackedScene):
		return _err("Could not instance " + str(a[1]))
	if scene_path != "" and (str(a[1]) == scene_path or _scene_uses(str(a[1]), scene_path, 0)):
		return _err(str(a[1]).get_file() + " already contains this scene, so it cannot go inside it (that would loop forever)")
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
	var wanted := str(a[1]).strip_edges().validate_node_name()
	if wanted == "":
		return _err("A node needs a name")
	if wanted == old:
		return _ok({"path": _path(n)})
	if n != scene and n.get_parent().get_node_or_null(NodePath(wanted)) != null:
		return _err("Another node here is already called " + wanted)
	a[1] = wanted
	var snap := _path_snapshot()
	var made := records_made
	n.name = a[1]
	_record({"k": "prop", "obj": n, "name": "name", "old": old, "new": str(n.name), "nomerge": true})
	_paths_follow(made, snap)
	return _ok({"path": _path(n)})

func _api_dup(a):
	var n = _node(a[0])
	if n == null or n == scene:
		return _err("Cannot duplicate this")
	var d := n.duplicate()
	if a.size() > 1 and str(a[1]) != "" and n.get_parent().get_node_or_null(str(a[1])) == null:
		d.name = str(a[1])
	n.get_parent().add_child(d, true)
	_own_tree(d)
	_unshare_resources(d)
	_record({"k": "tree", "node": d, "parent": n.get_parent(), "idx": d.get_index(), "present": true, "owned": []})
	return _ok({"path": _path(d)})

func _api_reparent(a):
	var n = _node(a[0])
	var np = _node(a[1])
	if n == null or np == null or n == scene or np == n or n.is_ancestor_of(np):
		return _err("Cannot move it there")
	var snap := _path_snapshot()
	var made := records_made
	var e1 := _rm(n)
	np.add_child(n, true)
	_own_tree(n)
	if a.size() > 2 and int(a[2]) >= 0:
		np.move_child(n, min(int(a[2]), np.get_child_count() - 1))
	_record({"k": "reparent", "node": n, "old_parent": e1["parent"], "old_idx": e1["idx"], "new_parent": np, "new_idx": n.get_index()})
	_paths_follow(made, snap)
	return _ok({"path": _path(n)})

func _api_drop_into(a):
	var n = _node(a[0])
	if n == null or n == scene:
		return _err("Pick a node below the root")
	var hit: String = _api_pick([a[1], a[2], a[0]])["path"]
	var target = _node(hit) if hit != "" else scene
	if target == null or target == n.get_parent():
		return _ok({"path": _path(n), "same": true})
	var kept = n.global_transform if (n is Node3D or n is Node2D) else null
	var result = _api_reparent([a[0], _path(target)])
	if kept != null and result.get("ok", false):
		n.global_transform = kept
	return result

func _api_nudge(a):
	var n = _node(a[0])
	if n == null or n == scene:
		return _err("No node")
	var p := n.get_parent()
	var old := n.get_index()
	var to := clampi(old + int(a[1]), 0, p.get_child_count() - 1)
	if to == old:
		return _ok({"path": _path(n)})
	p.move_child(n, to)
	_record({"k": "reparent", "node": n, "old_parent": p, "old_idx": old, "new_parent": p, "new_idx": n.get_index()})
	dirty = true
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
	if not bool(e.get("res_only", false)):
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
	if not bool(e.get("res_only", false)):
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

func _api_recovery_save(a):
	if scene == null or not dirty:
		return _ok()
	var path := str(a[0])
	var folder := path.get_base_dir()
	DirAccess.make_dir_recursive_absolute(folder)
	if not FileAccess.file_exists(folder.path_join(".gdignore")):
		var mark := FileAccess.open(folder.path_join(".gdignore"), FileAccess.WRITE)
		if mark != null:
			mark.close()
	var ps := PackedScene.new()
	var e := ps.pack(scene)
	if e == OK:
		var printing := Engine.print_error_messages
		# Saving a text scene to a new path makes Godot print a false 'Parse Error'.
		Engine.print_error_messages = false
		e = ResourceSaver.save(ps, path)
		Engine.print_error_messages = printing
	if e != OK:
		return _err("Could not keep a recovery copy: " + error_string(e))
	return _ok()

func _api_recovery_open(a):
	var out = _api_open([str(a[1]), "fresh"])
	if scene == null or scene_path != str(a[1]):
		return out
	scene_path = str(a[0])
	dirty = true
	return _ok({"root": str(scene.name), "is3d": scene is Node3D, "isui": scene is Control, "inherited": scene_packed.get_state().get_base_scene_state() != null})

func _api_res_moved(a):
	var done := 0
	for pair in a[0]:
		var old := str(pair[0])
		if not ResourceLoader.has_cached(old):
			continue
		var r: Resource = ResourceLoader.get_cached_ref(old)
		if r != null:
			r.take_over_path(str(pair[1]))
			done += 1
	return _ok({"moved": done})

func _api_rename_connections(a):
	if scene == null:
		return _ok({"count": 0})
	var old := str(a[0])
	var new_name := str(a[1])
	var script_res := str(a[2])
	var count := 0
	var all := [scene]
	_desc(scene, all)
	for n in all:
		for sig in n.get_signal_list():
			for c in n.get_signal_connection_list(sig["name"]):
				var cb: Callable = c["callable"]
				var target = cb.get_object()
				if cb.get_method() != old or target == null or cb.get_bound_arguments_count() > 0:
					continue
				if script_res != "" and (target.get_script() == null or target.get_script().resource_path != script_res):
					continue
				var flags: int = c["flags"]
				n.disconnect(sig["name"], cb)
				n.connect(sig["name"], Callable(target, new_name), flags)
				count += 1
	if count > 0:
		dirty = true
	return _ok({"count": count})

func _api_set_scene_path(a):
	_drop_stash(str(a[0]))
	if scene_path == str(a[0]):
		scene_path = str(a[1])
	return _ok()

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
	_write_thumb(path)
	return _ok()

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
	var have := scene is Node2D
	var out := Rect2()
	if have:
		out = Rect2(0.0, 0.0, float(ProjectSettings.get_setting("display/window/size/viewport_width", 1152)), float(ProjectSettings.get_setting("display/window/size/viewport_height", 648)))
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
		if n.has_method("get_rect"):
			var local = n.get_rect()
			if local is Rect2 and local.size.x > 0.0 and local.size.y > 0.0:
				var gt: Transform2D = n.get_global_transform()
				var gs: Vector2 = gt.get_scale().abs()
				var w: float = local.size.x * gs.x
				var h: float = local.size.y * gs.y
				p = gt * local.get_center()
				z = clampf(minf(size.x / (w * 2.4), size.y / (h * 2.4)), 0.05, 6.0)
				cam2["zoom"] = z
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
	if a.size() > 2:
		var left_out = _node(str(a[2]))
		if left_out != null:
			nodes = nodes.filter(func(n): return n != left_out and not left_out.is_ancestor_of(n))
	if _view3() and cam3 != null:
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
		return {"path": _grouped(best if best != "" else pt_best)}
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
	return {"path": _grouped(found)}

func _grouped(path: String) -> String:
	if path == "":
		return path
	var cur: Node = _node(path)
	var out: String = path
	while cur != null and cur != scene:
		if cur.has_meta("_edit_group_"):
			out = _path(cur)
		cur = cur.get_parent()
	return out

func _api_pick_all(a):
	if scene == null:
		return _ok({"paths": []})
	var at := Vector2(a[0], a[1])
	var found := []
	var flat: bool = not (_view3() and cam3 != null)
	for n in _all_nodes():
		if n == scene or n.owner != scene:
			continue
		if not flat and n is Node3D and n.is_visible_in_tree():
			var hit := false
			if n is VisualInstance3D and not (n is Light3D):
				var inv: Transform3D = n.global_transform.affine_inverse()
				hit = n.get_aabb().intersects_ray(inv * cam3.project_ray_origin(at), inv.basis * cam3.project_ray_normal(at)) != null
			elif not cam3.is_position_behind(n.global_position):
				hit = cam3.unproject_position(n.global_position).distance_to(at) < 14.0
			if hit:
				found.append(_path(n))
		elif flat and n is CanvasItem and n.is_visible_in_tree():
			var p: Vector2 = view.canvas_transform.affine_inverse() * at
			var hit2 := false
			if n is Control:
				hit2 = n.get_global_rect().has_point(p)
			elif n is Node2D:
				if n.has_method("get_rect"):
					hit2 = n.get_rect().has_point(n.get_global_transform().affine_inverse() * p)
				if not hit2:
					hit2 = n.global_position.distance_to(p) < 14.0 / float(cam2["zoom"])
			if hit2:
				found.push_front(_path(n))
	return _ok({"paths": found})

func _api_edit_group(a):
	for path in a[0]:
		var n = _node(path)
		if n == null or n == scene:
			continue
		if bool(a[1]) == n.has_meta("_edit_group_"):
			continue
		if bool(a[1]):
			n.set_meta("_edit_group_", true)
			_record_call("grouping", n, "remove_meta", ["_edit_group_"], "set_meta", ["_edit_group_", true])
		else:
			n.remove_meta("_edit_group_")
			_record_call("grouping", n, "set_meta", ["_edit_group_", true], "remove_meta", ["_edit_group_"])
	return _ok()

func _api_floor(a):
	var entries := []
	var all := _all_nodes()
	for path in a[0]:
		var n = _node(path)
		if n == null or n == scene or not (n is Node3D):
			continue
		var box: AABB = _world_aabb(n)
		if box.size == Vector3.ZERO:
			box = AABB(n.global_position, Vector3.ZERO)
		var middle: Vector3 = box.get_center()
		var bottom: float = box.position.y
		var target := 0.0
		var found := false
		for other in all:
			if not (other is VisualInstance3D) or other is Light3D or other == n or n.is_ancestor_of(other) or other.is_ancestor_of(n):
				continue
			var under: AABB = other.global_transform * other.get_aabb()
			if middle.x < under.position.x or middle.x > under.end.x or middle.z < under.position.z or middle.z > under.end.z:
				continue
			if under.end.y <= bottom + 0.001 and (not found or under.end.y > target):
				target = under.end.y
				found = true
		var old: Transform3D = n.transform
		n.global_position.y += target - bottom
		entries.append({"k": "prop", "obj": n, "name": "transform", "old": old, "new": n.transform, "nomerge": true})
	if entries.is_empty():
		return _err("Pick a 3D node first")
	_record({"k": "multi", "entries": entries})
	return _ok()

func _api_transform_by(a):
	var entries := []
	var by := Vector3(a[1][0], a[1][1], a[1][2])
	var turn := Vector3(a[2][0], a[2][1], a[2][2])
	var size := Vector3(a[3][0], a[3][1], a[3][2])
	for path in a[0]:
		var n = _node(path)
		if n == null or n == scene:
			continue
		if n is Node3D:
			var old: Transform3D = n.transform
			n.position += by
			n.rotation_degrees += turn
			n.scale *= size
			entries.append({"k": "prop", "obj": n, "name": "transform", "old": old, "new": n.transform, "nomerge": true})
		elif n is Node2D or n is Control:
			var before := {"position": n.position, "rotation": n.rotation, "scale": n.scale}
			n.position += Vector2(by.x, by.y)
			n.rotation_degrees += turn.z
			n.scale *= Vector2(size.x, size.y)
			for key in before:
				if n.get(key) != before[key]:
					entries.append({"k": "prop", "obj": n, "name": key, "old": before[key], "new": n.get(key), "nomerge": true})
	if entries.is_empty():
		return _err("Nothing to move")
	_record({"k": "multi", "entries": entries})
	return _ok()

func _api_placeholder(a):
	var n = _node(a[0])
	if n == null or n == scene or n.scene_file_path == "":
		return _err("Not an instanced scene")
	var on: bool = a[1]
	n.set_scene_instance_load_placeholder(on)
	_record({"k": "call", "obj": n, "old_method": "set_scene_instance_load_placeholder", "old_args": [not on], "new_method": "set_scene_instance_load_placeholder", "new_args": [on]})
	return _ok()

var xsnap := {"on": false, "move": 8.0, "rot": 15.0, "scale": 0.1, "local": false}

func _api_snap(a):
	var d: Dictionary = a[0]
	for k in d:
		xsnap[k] = d[k]
	return _ok()

var xlist := []

func _inside_any(n: Node, paths: Array) -> bool:
	for other in paths:
		var holder = _node(other)
		if holder != null and holder != n and holder.is_ancestor_of(n):
			return true
	return false

func _around_shared_middle(mode: String):
	if xlist.size() < 2 or not (mode in ["rotate", "scale"]) or bool(xsnap.get("own", false)):
		return
	var flat := not (xlist[0]["node"] is Node3D)
	var total = Vector2.ZERO if flat else Vector3.ZERO
	var counted := 0
	for e in xlist:
		if (e["node"] is Node3D) != flat:
			total += e["state"]["at"]
			counted += 1
	var middle = total / float(counted)
	for e in xlist:
		var n = e["node"]
		if (n is Node3D) == flat:
			continue
		var offset = e["state"]["at"] - middle
		if flat:
			var turned: Transform2D = n.get_global_transform() * e["state"]["gt"].affine_inverse()
			n.global_position = middle + turned.basis_xform(offset)
		else:
			var changed: Basis = n.global_transform.basis * e["state"]["g"].basis.inverse()
			n.global_position = middle + changed * offset

func _api_xbegin(a):
	surface_faces.clear()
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
		if not st.is_empty() and not _inside_any(n, paths):
			if n is Node3D:
				st["at"] = n.global_position
			elif n is CanvasItem:
				st["at"] = n.get_global_transform().origin
				st["gt"] = n.get_global_transform()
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

var surface_faces := {}

func _surface_meshes(n: Node) -> Array:
	if n is MeshInstance3D and n.mesh != null:
		return [[Transform3D.IDENTITY, n.mesh]]
	if n is CSGShape3D and n.is_root_shape():
		var made: Array = n.get_meshes()
		return [[made[0], made[1]]] if made.size() > 1 and made[1] != null else []
	if n is GridMap:
		var cells: Array = n.get_meshes()
		var found := []
		for i in range(0, cells.size() - 1, 2):
			found.append([cells[i], cells[i + 1]])
		return found
	if n is MultiMeshInstance3D and n.multimesh != null and n.multimesh.mesh != null:
		var copies := []
		for i in n.multimesh.instance_count:
			copies.append([n.multimesh.get_instance_transform(i), n.multimesh.mesh])
		return copies
	return []

func _surface_hit(from: Vector3, dir: Vector3, moving: Array) -> Variant:
	var best: Variant = null
	var nearest := 1e20
	for n in _all_nodes():
		if not (n is Node3D) or not n.is_visible_in_tree():
			continue
		var part_of_drag := false
		for e in moving:
			if e["node"] == n or e["node"].is_ancestor_of(n):
				part_of_drag = true
		if part_of_drag:
			continue
		for part in _surface_meshes(n):
			var mesh: Mesh = part[1]
			var place: Transform3D = n.global_transform * part[0]
			var inv: Transform3D = place.affine_inverse()
			var local_from: Vector3 = inv * from
			var local_dir: Vector3 = inv.basis * dir
			if mesh.get_aabb().intersects_ray(local_from, local_dir) == null:
				continue
			if not surface_faces.has(mesh):
				surface_faces[mesh] = mesh.generate_triangle_mesh()
			var tree: TriangleMesh = surface_faces[mesh]
			if tree == null:
				continue
			var hit: Dictionary = tree.intersect_ray(local_from, local_dir)
			if hit.is_empty():
				continue
			var world: Vector3 = place * (hit["position"] as Vector3)
			var away: float = from.distance_to(world)
			if away < nearest:
				nearest = away
				best = world
	return best

func _api_xdrag(a):
	if xlist.is_empty():
		return _err("No drag")
	if str(a[0]) == "surface":
		if cam3 == null or not (xlist[0]["node"] is Node3D):
			return _err("Surface snap works on 3D nodes")
		var at := Vector2(a[1], a[2])
		var hit = _surface_hit(cam3.project_ray_origin(at), cam3.project_ray_normal(at), xlist)
		if hit == null:
			return _ok()
		var lead: Vector3 = xlist[0]["state"]["g"].origin
		for e in xlist:
			if e["node"] is Node3D:
				e["node"].global_position = hit + (e["state"]["g"].origin - lead)
		return _ok()
	for e in xlist:
		_xdrag_one(e["node"], e["state"], a)
	_around_shared_middle(str(a[0]))
	return _ok()

func _xdrag_one(n, xstate: Dictionary, a):
	var mode := str(a[0])
	if n is Node3D:
		var axis := Vector3.ZERO
		axis[int(a[1])] = 1.0
		var g: Transform3D = xstate["g"]
		var dir: Vector3 = g.basis * axis if bool(xsnap["local"]) else axis
		dir = dir.normalized()
		if mode == "plane":
			var first := Vector3.ZERO
			first[(int(a[1]) + 1) % 3] = 1.0
			var second := Vector3.ZERO
			second[(int(a[1]) + 2) % 3] = 1.0
			if bool(xsnap["local"]):
				first = g.basis * first
				second = g.basis * second
			n.global_position = g.origin + first.normalized() * _snapf(float(a[2]), float(xsnap["move"])) + second.normalized() * _snapf(float(a[3]), float(xsnap["move"]))
		elif mode == "move":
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
		if bool(xsnap.get("smart", false)):
			_smart_snap(n, z)
	elif mode == "rect":
		_rect_drag(n, xstate, int(a[1]), Vector2(a[2], a[3]) / z)
	elif mode == "rotate":
		n.rotation = deg_to_rad(_snapf(rad_to_deg(float(xstate["rotation"]) + float(a[1])), float(xsnap["rot"])))
	elif mode == "scale":
		var sc: Vector2 = xstate["scale"]
		var r := sc * Vector2(float(a[1]), float(a[2]))
		var ss := float(xsnap["scale"])
		n.scale = Vector2(_snapf(r.x, ss), _snapf(r.y, ss))

func _snap_rect(n: CanvasItem) -> Rect2:
	var local := Rect2()
	if n is Control:
		local = Rect2(Vector2.ZERO, n.size)
	elif n.has_method("get_rect"):
		local = n.get_rect()
	return n.get_global_transform() * local

func _smart_lines(box: Rect2) -> Array:
	return [[box.position.x, box.get_center().x, box.end.x], [box.position.y, box.get_center().y, box.end.y]]

func _smart_snap(n, zoom: float):
	if not (n is CanvasItem):
		return
	var reach: float = 8.0 / maxf(zoom, 0.02)
	var mine: Array = _smart_lines(_snap_rect(n))
	var best := [reach, reach]
	var shift := Vector2.ZERO
	var targets := []
	var wide: float = float(ProjectSettings.get_setting("display/window/size/viewport_width", 1152))
	var tall: float = float(ProjectSettings.get_setting("display/window/size/viewport_height", 648))
	targets.append(_smart_lines(Rect2(0.0, 0.0, wide, tall)))
	for other in _all_nodes():
		if other == scene or not (other is Node2D or other is Control) or not other.is_visible_in_tree() or n.is_ancestor_of(other):
			continue
		var moving := false
		for e in xlist:
			if e["node"] == other:
				moving = true
		if not moving and other != n:
			targets.append(_smart_lines(_snap_rect(other)))
	for lines in targets:
		for axis in 2:
			for have in mine[axis]:
				for want in lines[axis]:
					var gap: float = want - have
					if absf(gap) < best[axis]:
						best[axis] = absf(gap)
						shift[axis] = gap
	if shift != Vector2.ZERO:
		n.global_position += shift

func _api_set_pivot(a):
	var n = _node(a[0])
	if n == null or n == scene or not (n is Node2D or n is Control):
		return _err("Pick a 2D node first")
	var at: Vector2 = view.canvas_transform.affine_inverse() * Vector2(a[1], a[2])
	var entries := []
	var change := func(target: Object, key: String, value):
		var old = target.get(key)
		if old != value:
			target.set(key, value)
			entries.append({"k": "prop", "obj": target, "name": key, "old": old, "new": value, "nomerge": true})
	if n is Control:
		var corner: Vector2 = n.get_global_transform() * Vector2.ZERO
		var inside: Vector2 = n.get_global_transform().affine_inverse() * at
		change.call(n, "pivot_offset", inside)
		if n.get_global_transform() * Vector2.ZERO != corner:
			change.call(n, "global_position", n.global_position + corner - n.get_global_transform() * Vector2.ZERO)
	else:
		var local: Vector2 = n.get_global_transform().affine_inverse() * at
		var children := []
		for child in n.get_children():
			if child is Node2D and child.owner == scene:
				children.append([child, child.global_position])
		change.call(n, "global_position", at)
		if "offset" in n:
			change.call(n, "offset", n.offset - local)
		for pair in children:
			change.call(pair[0], "global_position", pair[1])
	if entries.is_empty():
		return _ok()
	_record({"k": "multi", "entries": entries})
	return _ok()

func _api_make_bones(a):
	var chosen := []
	for path in a[0]:
		var n = _node(path)
		if n != null and n != scene and n is Node2D and not (n is Bone2D) and not (n is Skeleton2D):
			chosen.append(n)
	if chosen.is_empty():
		return _err("Select one or more 2D nodes first, from the start of the limb to the end")
	var first: Node2D = chosen[0]
	var holder: Node = first.get_parent()
	var skeleton: Node = holder
	while skeleton != null and not (skeleton is Skeleton2D) and not (skeleton is Bone2D):
		skeleton = skeleton.get_parent()
	if skeleton == null:
		skeleton = Skeleton2D.new()
		skeleton.name = "Skeleton2D"
		holder.add_child(skeleton, true)
		skeleton.owner = scene
		_record({"k": "tree", "node": skeleton, "parent": holder, "idx": skeleton.get_index(), "present": true, "owned": []})
	else:
		skeleton = holder if holder is Bone2D or holder is Skeleton2D else skeleton
	var under: Node = skeleton
	var made := []
	for n in chosen:
		var bone := Bone2D.new()
		bone.name = str(n.name) + "Bone"
		under.add_child(bone, true)
		bone.owner = scene
		bone.global_position = n.global_position
		bone.rest = bone.transform
		_record({"k": "tree", "node": bone, "parent": under, "idx": bone.get_index(), "present": true, "owned": []})
		var keep: Transform2D = n.global_transform
		var removed := _rm(n)
		bone.add_child(n, true)
		_own_tree(n)
		n.global_transform = keep
		_record({"k": "reparent", "node": n, "old_parent": removed["parent"], "old_idx": removed["idx"], "new_parent": bone, "new_idx": n.get_index()})
		under = bone
		made.append(_path(bone))
	return _ok({"paths": made})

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
		_unshare_resources(d)
		_record({"k": "tree", "node": d, "parent": parent, "idx": d.get_index(), "present": true, "owned": []})
		out.append(_path(d))
	return _ok({"paths": out})

func _api_group(a):
	var first = _node(a[0][0])
	if first == null or first == scene:
		return _err("Pick nodes first")
	var snap := _path_snapshot()
	var made := records_made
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
	_paths_follow(made, snap)
	return _ok({"path": _path(g)})

func _api_ungroup(a):
	var g = _node(a[0])
	if g == null or g == scene:
		return _err("Pick a group inside the scene")
	var snap := _path_snapshot()
	var made := records_made
	var par: Node = g.get_parent()
	var idx := g.get_index()
	var kids := g.get_children()
	for k in kids:
		var kept = k.global_transform if ((k is Node2D and g is Node2D and par is Node2D) or (k is Node3D and g is Node3D and par is Node3D)) else null
		var e1 := _rm(k)
		par.add_child(k, true)
		_own_tree(k)
		par.move_child(k, min(idx, par.get_child_count() - 1))
		idx += 1
		_record({"k": "reparent", "node": k, "old_parent": e1["parent"], "old_idx": e1["idx"], "new_parent": par, "new_idx": k.get_index()})
		if kept != null and k.global_transform != kept:
			var before = k.transform
			k.global_transform = kept
			_record({"k": "prop", "obj": k, "name": "transform", "old": before, "new": k.transform, "nomerge": true})
	_record(_rm(g))
	_paths_follow(made, snap)
	return _ok()

var tile_old = null

func _api_tile_info(a):
	var n = _node(a[0])
	if n == null or not (n is TileMapLayer):
		return _ok({"kind": ""})
	var ts: TileSet = n.tile_set
	if ts == null:
		return _ok({"kind": "tilemap", "has_set": false})
	var wanted: int = int(a[1]) if a.size() > 1 else -1
	var sources := []
	var chosen: TileSetAtlasSource = null
	var chosen_id := -1
	for i in ts.get_source_count():
		var id: int = ts.get_source_id(i)
		var found = ts.get_source(id)
		if found is TileSetAtlasSource and found.texture != null:
			sources.append({"id": id, "kind": "atlas", "name": found.texture.resource_path.get_file()})
			if chosen == null or id == wanted:
				chosen = found
				chosen_id = id
		elif found is TileSetScenesCollectionSource:
			var scenes := []
			for j in found.get_scene_tiles_count():
				var tile_id: int = found.get_scene_tile_id(j)
				var packed = found.get_scene_tile_scene(tile_id)
				scenes.append({"id": tile_id, "path": packed.resource_path if packed != null else ""})
			sources.append({"id": id, "kind": "scenes", "name": "Scenes " + str(id), "scenes": scenes})
	var sets := []
	for t in ts.get_terrain_sets_count():
		var terrains := []
		for k in ts.get_terrains_count(t):
			var color: Color = ts.get_terrain_color(t, k)
			terrains.append({"name": ts.get_terrain_name(t, k), "color": [color.r, color.g, color.b]})
		sets.append({"mode": ts.get_terrain_set_mode(t), "terrains": terrains})
	var base := {"kind": "tilemap", "has_set": chosen != null or sources.size() > 0, "sources": sources, "source": chosen_id, "tile": [ts.tile_size.x, ts.tile_size.y], "cells": n.get_used_cells().size(), "physics": ts.get_physics_layers_count(), "navigation": ts.get_navigation_layers_count(), "occlusion": ts.get_occlusion_layers_count(), "terrain_sets": sets, "patterns": ts.get_patterns_count(), "texture": "", "grid": [1, 1]}
	if chosen != null:
		var sz := chosen.get_atlas_grid_size()
		base["texture"] = chosen.texture.resource_path
		base["grid"] = [sz.x, sz.y]
		if a.size() > 2 and a[2] is Array:
			var coords := Vector2i(int(a[2][0]), int(a[2][1]))
			if chosen.has_tile(coords):
				base["data"] = _tile_data_info(ts, chosen.get_tile_data(coords, 0), coords)
	return _ok(base)

const PEERING := [11, 12, 15, 8, -1, 0, 7, 4, 3]

func _tile_data_info(ts: TileSet, data: TileData, coords: Vector2i) -> Dictionary:
	var shapes := []
	for layer in ts.get_physics_layers_count():
		for i in data.get_collision_polygons_count(layer):
			var points := []
			for p in data.get_collision_polygon_points(layer, i):
				points.append([p.x, p.y])
			shapes.append({"layer": layer, "points": points})
	var nav := []
	for layer in ts.get_navigation_layers_count():
		nav.append(data.get_navigation_polygon(layer) != null)
	var occ := []
	for layer in ts.get_occlusion_layers_count():
		occ.append(data.get_occluder_polygons_count(layer) > 0)
	var bits := []
	for neighbour in PEERING:
		if neighbour < 0:
			bits.append(data.terrain)
		elif data.terrain_set >= 0 and data.is_valid_terrain_peering_bit(neighbour):
			bits.append(data.get_terrain_peering_bit(neighbour))
		else:
			bits.append(-2)
	return {"coords": [coords.x, coords.y], "shapes": shapes, "navigation": nav, "occlusion": occ, "terrain_set": data.terrain_set, "terrain": data.terrain, "bits": bits, "probability": data.probability}

func _square(ts: TileSet) -> PackedVector2Array:
	var half: Vector2 = Vector2(ts.tile_size) * 0.5
	return PackedVector2Array([Vector2(-half.x, -half.y), Vector2(half.x, -half.y), Vector2(half.x, half.y), Vector2(-half.x, half.y)])

func _api_tileset_edit(a):
	var n = _node(a[0])
	if not (n is TileMapLayer) or n.tile_set == null:
		return _err("Pick a tile layer with a tile set")
	var before: TileSet = n.tile_set
	var own: bool = before.resource_path == "" or before.resource_path.contains("::")
	var ts: TileSet = before.duplicate(true) if own else before
	var kept: TileSet = null if own else before.duplicate(true)
	var action: String = a[1]
	var source_id: int = int(a[2])
	var source = ts.get_source(source_id) if ts.has_source(source_id) else null
	var coords := Vector2i(int(a[3][0]), int(a[3][1]))
	var data: TileData = null
	if source is TileSetAtlasSource and source.has_tile(coords):
		data = source.get_tile_data(coords, 0)
	var value = a[4]
	match action:
		"add_physics":
			ts.add_physics_layer()
		"add_navigation":
			ts.add_navigation_layer()
		"add_occlusion":
			ts.add_occlusion_layer()
		"add_terrain_set":
			ts.add_terrain_set()
			ts.add_terrain(ts.get_terrain_sets_count() - 1)
			ts.set_terrain_name(ts.get_terrain_sets_count() - 1, 0, "Ground")
		"add_terrain":
			ts.add_terrain(int(value))
			ts.set_terrain_name(int(value), ts.get_terrains_count(int(value)) - 1, "Terrain " + str(ts.get_terrains_count(int(value))))
		"terrain_name":
			ts.set_terrain_name(int(value[0]), int(value[1]), str(value[2]))
		"terrain_color":
			ts.set_terrain_color(int(value[0]), int(value[1]), Color(value[2], value[3], value[4]))
		"terrain_mode":
			ts.set_terrain_set_mode(int(value[0]), int(value[1]))
		"add_atlas":
			var texture = load(str(value))
			if not (texture is Texture2D):
				return _err("Could not load that picture")
			var atlas := TileSetAtlasSource.new()
			atlas.texture = texture
			atlas.texture_region_size = ts.tile_size
			ts.add_source(atlas)
			var grid: Vector2i = atlas.get_atlas_grid_size()
			for y in grid.y:
				for x in grid.x:
					atlas.create_tile(Vector2i(x, y))
		"add_scene":
			var packed = load(str(value))
			if not (packed is PackedScene):
				return _err("Pick a scene")
			var collection: TileSetScenesCollectionSource = null
			for i in ts.get_source_count():
				if ts.get_source(ts.get_source_id(i)) is TileSetScenesCollectionSource:
					collection = ts.get_source(ts.get_source_id(i))
			if collection == null:
				collection = TileSetScenesCollectionSource.new()
				ts.add_source(collection)
			collection.create_scene_tile(packed)
		"remove_source":
			if ts.has_source(source_id):
				ts.remove_source(source_id)
		_:
			if data == null:
				return _err("Pick a tile first")
			match action:
				"collision":
					var layer: int = int(value[0])
					var points := PackedVector2Array()
					if str(value[1]) == "full":
						points = _square(ts)
					elif str(value[1]) == "half":
						var half: Vector2 = Vector2(ts.tile_size) * 0.5
						points = PackedVector2Array([Vector2(-half.x, 0), Vector2(half.x, 0), Vector2(half.x, half.y), Vector2(-half.x, half.y)])
					elif str(value[1]) == "slope":
						var corner: Vector2 = Vector2(ts.tile_size) * 0.5
						points = PackedVector2Array([Vector2(-corner.x, corner.y), Vector2(corner.x, -corner.y), Vector2(corner.x, corner.y)])
					elif str(value[1]) == "points":
						for p in value[2]:
							points.append(Vector2(p[0], p[1]))
					data.set_collision_polygons_count(layer, 1 if points.size() > 2 else 0)
					if points.size() > 2:
						data.set_collision_polygon_points(layer, 0, points)
				"navigation":
					var polygon: NavigationPolygon = null
					if bool(value[1]):
						polygon = NavigationPolygon.new()
						polygon.vertices = _square(ts)
						polygon.add_polygon(PackedInt32Array([0, 1, 2, 3]))
					data.set_navigation_polygon(int(value[0]), polygon)
				"occlusion":
					data.set_occluder_polygons_count(int(value[0]), 1 if bool(value[1]) else 0)
					if bool(value[1]):
						var occluder := OccluderPolygon2D.new()
						occluder.polygon = _square(ts)
						data.set_occluder_polygon(int(value[0]), 0, occluder)
				"terrain":
					data.terrain_set = int(value[0])
					if int(value[0]) >= 0:
						data.terrain = int(value[1])
				"bit":
					var neighbour: int = PEERING[int(value[0])]
					if neighbour < 0:
						data.terrain = int(value[1])
					elif data.terrain_set >= 0 and data.is_valid_terrain_peering_bit(neighbour):
						data.set_terrain_peering_bit(neighbour, int(value[1]))
				"probability":
					data.probability = float(value)
				_:
					return _err("Unknown tile set change")
	if own:
		n.tile_set = ts
		_record({"k": "prop", "obj": n, "name": "tile_set", "old": before, "new": ts, "nomerge": true})
	else:
		ResourceSaver.save(ts, ts.resource_path)
		_record_call("tile set", self, "_tileset_restore", [ts, kept], "_tileset_restore", [ts, ts.duplicate(true)])
	return _ok()

func _tileset_restore(ts: TileSet, snapshot: TileSet):
	var copy: TileSet = snapshot.duplicate(true)
	var path := ts.resource_path
	ts.reset_state()
	for property in copy.get_property_list():
		var name: String = property["name"]
		if int(property["usage"]) & PROPERTY_USAGE_STORAGE and not ["script", "resource_path", "resource_name", "resource_local_to_scene"].has(name):
			ts.set(name, copy.get(name))
	ResourceSaver.save(ts, path)
	ts.emit_changed()

func _line_cells(from: Vector2i, to: Vector2i) -> Array:
	var out := []
	var steps: int = maxi(absi(to.x - from.x), absi(to.y - from.y))
	for i in steps + 1:
		var t: float = 0.0 if steps == 0 else float(i) / float(steps)
		out.append(Vector2i(roundi(lerpf(from.x, to.x, t)), roundi(lerpf(from.y, to.y, t))))
	return out

func _flood_cells(n: TileMapLayer, start: Vector2i) -> Array:
	var wanted := [n.get_cell_source_id(start), n.get_cell_atlas_coords(start)]
	var bounds: Rect2i = n.get_used_rect().grow(1)
	if not bounds.has_point(start):
		bounds = bounds.expand(start).grow(1)
	var seen := {start: true}
	var open := [start]
	var out := []
	while not open.is_empty() and out.size() < 20000:
		var cell: Vector2i = open.pop_back()
		out.append(cell)
		for step in [Vector2i(1, 0), Vector2i(-1, 0), Vector2i(0, 1), Vector2i(0, -1)]:
			var next: Vector2i = cell + step
			if not seen.has(next) and bounds.has_point(next) and n.get_cell_source_id(next) == wanted[0] and n.get_cell_atlas_coords(next) == wanted[1]:
				seen[next] = true
				open.append(next)
	return out

func _api_tile_shape(a):
	var n = _node(a[0])
	if not (n is TileMapLayer) or n.tile_set == null:
		return _err("No tile set")
	var tool: String = a[1]
	var from := _cell_at(n, float(a[2]), float(a[3]))
	var to := _cell_at(n, float(a[4]), float(a[5]))
	var atlas := Vector2i(int(a[6]), int(a[7]))
	var erase: bool = a[8]
	var source: int = int(a[9]) if int(a[9]) >= 0 else n.tile_set.get_source_id(0)
	var scene_tile: int = int(a[10])
	if tool == "pick":
		var found_source: int = n.get_cell_source_id(to)
		if found_source < 0:
			return _ok({"empty": true})
		var coords: Vector2i = n.get_cell_atlas_coords(to)
		return _ok({"source": found_source, "atlas": [coords.x, coords.y], "scene_tile": n.get_cell_alternative_tile(to)})
	var before: PackedByteArray = n.tile_map_data
	var low := Vector2i(mini(from.x, to.x), mini(from.y, to.y))
	var high := Vector2i(maxi(from.x, to.x), maxi(from.y, to.y))
	if tool == "copy":
		var cells: Array[Vector2i] = []
		for y in range(low.y, high.y + 1):
			for x in range(low.x, high.x + 1):
				cells.append(Vector2i(x, y))
		var pattern: TileMapPattern = n.get_pattern(cells)
		if pattern.is_empty():
			return _err("There are no tiles in that box")
		n.tile_set.add_pattern(pattern)
		dirty = true
		return _ok({"pattern": n.tile_set.get_patterns_count() - 1})
	if tool == "stamp":
		var index: int = int(a[11])
		if index < 0 or index >= n.tile_set.get_patterns_count():
			return _err("Pick a pattern")
		n.set_pattern(to, n.tile_set.get_pattern(index))
	else:
		var list := []
		if tool == "line":
			list = _line_cells(from, to)
		elif tool == "rect":
			for y in range(low.y, high.y + 1):
				for x in range(low.x, high.x + 1):
					list.append(Vector2i(x, y))
		elif tool == "fill":
			list = _flood_cells(n, to)
		elif tool == "terrain":
			list = _line_cells(from, to)
		if tool == "terrain":
			var typed: Array[Vector2i] = []
			typed.assign(list)
			n.set_cells_terrain_connect(typed, int(a[11]) >> 8, -1 if erase else int(a[11]) & 255)
		else:
			for cell in list:
				if erase:
					n.erase_cell(cell)
				elif scene_tile >= 0:
					n.set_cell(cell, source, Vector2i.ZERO, scene_tile)
				else:
					n.set_cell(cell, source, atlas, 0)
	if n.tile_map_data != before:
		_record({"k": "prop", "obj": n, "name": "tile_map_data", "old": before, "new": n.tile_map_data, "nomerge": true})
	return _ok()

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
	var src: int = int(a[7]) if a.size() > 7 and int(a[7]) >= 0 else n.tile_set.get_source_id(0)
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
		var cells := []
		for i in mini(sf.get_frame_count(an), 120):
			cells.append(_frame_cell(sf.get_frame_texture(an, i)))
		anims.append({"n": str(an), "frames": sf.get_frame_count(an), "fps": sf.get_animation_speed(an), "loop": sf.get_animation_loop(an), "cells": cells})
	return _ok({"kind": "frames", "has": true, "anims": anims, "current": str(n.animation)})

func _frame_cell(tex) -> Array:
	if tex is AtlasTexture and tex.atlas != null:
		var whole: Vector2 = tex.atlas.get_size()
		return [tex.atlas.resource_path, whole.x, whole.y, tex.region.position.x, tex.region.position.y, tex.region.size.x, tex.region.size.y]
	if tex is Texture2D:
		var size: Vector2 = tex.get_size()
		return [tex.resource_path, size.x, size.y, 0.0, 0.0, size.x, size.y]
	return []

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

func _frames_from(paths) -> Array:
	var out := []
	for path in paths:
		var picture = load(str(path)) if ResourceLoader.exists(str(path)) else null
		if picture is Texture2D:
			out.append(picture)
	return out

func _api_frames_from_pictures(a):
	var n = _node(a[0])
	if not (n is AnimatedSprite2D):
		return _err("Pick a Frames node")
	var pictures := _frames_from(a[1])
	if pictures.is_empty():
		return _err("None of those pictures could be read. Pick pictures inside the project")
	var name := str(a[2])
	var old = n.sprite_frames
	var sf: SpriteFrames = old.duplicate() if old != null else SpriteFrames.new()
	if old == null and sf.has_animation("default"):
		sf.remove_animation("default")
	if sf.has_animation(name):
		sf.remove_animation(name)
	sf.add_animation(name)
	sf.set_animation_speed(name, float(a[3]))
	sf.set_animation_loop(name, true)
	for picture in pictures:
		sf.add_frame(name, picture)
	n.sprite_frames = sf
	n.animation = name
	_record({"k": "prop", "obj": n, "name": "sprite_frames", "old": old, "new": sf, "nomerge": true})
	return _ok({"frames": pictures.size()})

func _api_frames_set(a):
	var n = _node(a[0])
	if n == null or not (n is AnimatedSprite2D) or n.sprite_frames == null:
		return _err("No frames")
	var sf: SpriteFrames = n.sprite_frames
	var name := str(a[1])
	if not sf.has_animation(name):
		return _err("No such animation")
	if str(a[2]) == "frame_move" or str(a[2]) == "add_pictures":
		var next: SpriteFrames = sf.duplicate()
		if str(a[2]) == "add_pictures":
			var pictures := _frames_from(a[3])
			if pictures.is_empty():
				return _err("None of those pictures could be read")
			for picture in pictures:
				next.add_frame(name, picture)
		else:
			var from: int = int(a[3][0])
			var to: int = clampi(int(a[3][1]), 0, sf.get_frame_count(name) - 1)
			if from < 0 or from >= sf.get_frame_count(name) or from == to:
				return _ok()
			var texture = sf.get_frame_texture(name, from)
			var length: float = sf.get_frame_duration(name, from)
			next.remove_frame(name, from)
			next.add_frame(name, texture, length, to)
		n.sprite_frames = next
		_record({"k": "prop", "obj": n, "name": "sprite_frames", "old": sf, "new": next, "nomerge": true})
		return _ok()
	if str(a[2]) == "frame_dup" or str(a[2]) == "frame_del":
		var at: int = int(a[3])
		if at < 0 or at >= sf.get_frame_count(name):
			return _err("No such frame")
		var next: SpriteFrames = sf.duplicate()
		if str(a[2]) == "frame_dup":
			next.add_frame(name, sf.get_frame_texture(name, at), sf.get_frame_duration(name, at), at + 1)
		else:
			next.remove_frame(name, at)
		n.sprite_frames = next
		_record({"k": "prop", "obj": n, "name": "sprite_frames", "old": sf, "new": next, "nomerge": true})
		return _ok()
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
			var effect := AudioServer.get_bus_effect(i, k)
			fx.append({"c": effect.get_class(), "on": AudioServer.is_bus_effect_enabled(i, k), "p": _effect_params(effect)})
		out.append({"n": AudioServer.get_bus_name(i), "db": AudioServer.get_bus_volume_db(i), "mute": AudioServer.is_bus_mute(i), "solo": AudioServer.is_bus_solo(i), "send": str(AudioServer.get_bus_send(i)), "fx": fx})
	return _ok({"buses": out})

func _effect_params(effect: AudioEffect) -> Array:
	var out := []
	for info in effect.get_property_list():
		if not (int(info.usage) & PROPERTY_USAGE_EDITOR) or str(info.name).begins_with("resource_") or str(info.name) == "script":
			continue
		var value = effect.get(info.name)
		var entry := {"n": str(info.name), "t": int(info.type), "v": value if int(info.type) != TYPE_OBJECT else null}
		if int(info.hint) == PROPERTY_HINT_RANGE:
			var parts := str(info.hint_string).split(",")
			if parts.size() >= 2:
				entry["min"] = float(parts[0])
				entry["max"] = float(parts[1])
		elif int(info.hint) == PROPERTY_HINT_ENUM:
			entry["names"] = Array(str(info.hint_string).split(","))
		if int(info.type) in [TYPE_BOOL, TYPE_INT, TYPE_FLOAT]:
			out.append(entry)
	return out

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
		"fx_on":
			AudioServer.set_bus_effect_enabled(i, int(a[2]), bool(a[3]))
		"fx_set":
			var k := int(a[2])
			if k < 0 or k >= AudioServer.get_bus_effect_count(i):
				return _err("No such effect")
			var effect := AudioServer.get_bus_effect(i, k)
			var now = effect.get(str(a[3]))
			if now == null:
				return _err("No such setting")
			effect.set(str(a[3]), type_convert(a[4], typeof(now)))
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
	# With letterbox stretch the captured frame excludes the bars, but parse_input_event wants window coordinates: the pane adds (sent size - frame size) / 2.
	Input.parse_input_event(ev)
	return _ok()

var export_renames := {}

func _api_rename_export(a):
	if scene == null:
		return _ok()
	var old := str(a[0])
	var new_name := str(a[1])
	var res := str(a[2])
	var kept := []
	var all := [scene]
	_desc(scene, all)
	for n in all:
		if n.get_script() != null and n.get_script().resource_path == res and old in n:
			kept.append([n, n.get(old)])
	if not kept.is_empty():
		export_renames[res] = [new_name, kept]
	return _ok()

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
				var sc = t.get_script() if t != null else null
				var bound := []
				for value in c.callable.get_bound_arguments():
					bound.append(var_to_str(value))
				conns.append({"to": _path(t) if t is Node and scene.is_ancestor_of(t) or t == scene else "?", "m": str(c.callable.get_method()), "f": int(c.flags), "b": ", ".join(PackedStringArray(bound)), "sc": sc.resource_path if sc != null else ""})
		sigs.append({"n": s.name, "c": conns})
	return {"groups": g, "signals": sigs}

func _api_group_set(a):
	var n = _node(a[0])
	if n == null:
		return _err("No node")
	var member: bool = n.is_in_group(a[1])
	if bool(a[2]) == member:
		return _ok()
	if a[2]:
		n.add_to_group(a[1], true)
		_record_call("groups", n, "remove_from_group", [a[1]], "add_to_group", [a[1], true])
	else:
		n.remove_from_group(a[1])
		_record_call("groups", n, "add_to_group", [a[1], true], "remove_from_group", [a[1]])
	return _ok()

func _find_link(source: Node, signal_name: String, target: Object, method: String):
	for link in source.get_signal_connection_list(signal_name):
		if link.callable.get_object() == target and str(link.callable.get_method()) == method:
			return link
	return null

func _api_connect(a):
	var n = _node(a[0])
	var t = _node(a[2])
	if n == null or t == null:
		return _err("Pick two nodes")
	var extra := 0
	if a[4]:
		var binds := []
		if a.size() > 6 and str(a[6]).strip_edges() != "":
			var parsed = str_to_var("[" + str(a[6]) + "]")
			if not (parsed is Array) or parsed.is_empty():
				return _err("Extra values must look like: 1, \"fire\", true")
			binds = parsed
		extra = binds.size()
		if _find_link(n, a[1], t, a[3]) == null:
			var c := Callable(t, a[3])
			if not binds.is_empty():
				c = c.bindv(binds)
			var flags: int = CONNECT_PERSIST | (int(a[5]) if a.size() > 5 else 0)
			n.connect(a[1], c, flags)
			_record_call("signals", n, "disconnect", [a[1], c], "connect", [a[1], c, flags])
	else:
		var link = _find_link(n, a[1], t, a[3])
		if link != null:
			n.disconnect(a[1], link.callable)
			_record_call("signals", n, "connect", [a[1], link.callable, int(link.flags)], "disconnect", [a[1], link.callable])
	var args := []
	for s in n.get_signal_list():
		if str(s.name) == str(a[1]):
			for arg in s.args:
				args.append(str(arg.name))
	for i in extra:
		args.append("extra%d" % (i + 1))
	var sc = t.get_script()
	return _ok({"sc": sc.resource_path if sc != null else "", "args": ", ".join(PackedStringArray(args))})

func _scene_members() -> Dictionary:
	var out := {}
	if scene == null:
		return out
	for n in _all_nodes():
		if n != scene and n.owner != scene:
			continue
		for g in n.get_groups():
			if str(g).begins_with("_"):
				continue
			if not out.has(str(g)):
				out[str(g)] = []
			out[str(g)].append(_path(n))
	return out

func _api_scene_groups(_a):
	return _ok({"scene_groups": _scene_members()})

func _api_scene_group_change(a):
	var from := str(a[0])
	var to := str(a[1]).strip_edges()
	var members: Array = _scene_members().get(from, [])
	if members.is_empty():
		return _err("No node is in that group")
	if to != "" and (to.begins_with("_") or to == from):
		return _err("Type another name that does not start with _")
	for path in members:
		var n: Node = _node(path)
		n.remove_from_group(from)
		_record_call("groups", n, "add_to_group", [from, true], "remove_from_group", [from])
		if to != "" and not n.is_in_group(to):
			n.add_to_group(to, true)
			_record_call("groups", n, "remove_from_group", [to], "add_to_group", [to, true])
	dirty = true
	return _ok({"scene_groups": _scene_members()})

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

var onion_on := false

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

func _api_frame_rate(a):
	Engine.max_fps = clampi(int(a[0]), 1, 1000)
	return _ok()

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

func _api_add_sound(a):
	var parent = _node(a[0])
	var stream = load(a[1])
	if parent == null or stream == null or not (stream is AudioStream):
		return _err("Could not load " + str(a[1]) + " (use Import in Files first for new sounds)")
	var n := AudioStreamPlayer.new()
	n.stream = stream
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

var _kiln_tools: Object = null

# Engine internals from Kiln's KilnTools class (godot/patches/kiln/kiln_tools.h). Engines built before
# it had the same calls on SceneTree as kiln_<name>: remove that fallback once those engines are gone.
func _has_tool(method: String) -> bool:
	if _kiln_tools == null and ClassDB.class_exists("KilnTools"):
		_kiln_tools = ClassDB.instantiate("KilnTools")
	return (_kiln_tools != null and _kiln_tools.has_method(method)) or has_method("kiln_" + method)

func _tool(method: String, args: Array = []):
	if not _has_tool(method):
		return null
	if _kiln_tools != null and _kiln_tools.has_method(method):
		return _kiln_tools.callv(method, args)
	return callv("kiln_" + method, args)

func _api_lint(a):
	var tool := _lint_tool()
	if tool != null:
		return _ok({"diags": tool.call("validate", str(a[0]), str(a[1]))})
	# Engines built before KilnLint only had this; remove with the other kiln_<name> fallbacks.
	if has_method("kiln_validate_script"):
		return _ok({"diags": call("kiln_validate_script", str(a[0]), str(a[1]))})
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
	grid3.visible = show_grid and _view3()
	var spacing: float = maxf(pow(10.0, floor(log(maxf(d, 0.5) / 8.0) / log(10.0))), 0.01)
	var gm: ShaderMaterial = grid3.material_override
	gm.set_shader_parameter("spacing", spacing)
	gm.set_shader_parameter("fade_far", 10000000.0 if ortho else spacing * 150.0)
	var big: float = spacing * 10.0
	grid3.position = Vector3(snappedf(t.x, big), 0.0, snappedf(t.z, big))
	grid3.scale = Vector3(maxf(spacing, 1.0), 1.0, maxf(spacing, 1.0))

func _apply_shade():
	view.debug_draw = _debug_draw_for(shade)

func _debug_draw_for(which: int) -> int:
	var modes: Array = [Viewport.DEBUG_DRAW_DISABLED, Viewport.DEBUG_DRAW_UNSHADED, Viewport.DEBUG_DRAW_WIREFRAME, Viewport.DEBUG_DRAW_NORMAL_BUFFER, Viewport.DEBUG_DRAW_OVERDRAW,
		Viewport.DEBUG_DRAW_LIGHTING, Viewport.DEBUG_DRAW_SHADOW_ATLAS, Viewport.DEBUG_DRAW_DIRECTIONAL_SHADOW_ATLAS, Viewport.DEBUG_DRAW_PSSM_SPLITS, Viewport.DEBUG_DRAW_SSAO, Viewport.DEBUG_DRAW_SSIL,
		Viewport.DEBUG_DRAW_SCENE_LUMINANCE, Viewport.DEBUG_DRAW_DECAL_ATLAS, Viewport.DEBUG_DRAW_SDFGI, Viewport.DEBUG_DRAW_SDFGI_PROBES, Viewport.DEBUG_DRAW_GI_BUFFER, Viewport.DEBUG_DRAW_MOTION_VECTORS,
		Viewport.DEBUG_DRAW_INTERNAL_BUFFER, Viewport.DEBUG_DRAW_DISABLE_LOD, Viewport.DEBUG_DRAW_CLUSTER_OMNI_LIGHTS, Viewport.DEBUG_DRAW_CLUSTER_SPOT_LIGHTS, Viewport.DEBUG_DRAW_OCCLUDERS]
	return modes[clampi(which, 0, modes.size() - 1)]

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
	if d.has("side_shade"):
		side_shade = d["side_shade"]
	if d.has("side_helpers"):
		side_helpers = d["side_helpers"]
	if d.has("two_view"):
		two_view = int(d["two_view"])
	if d.has("quad"):
		var was: Array = [quad, two, pip_path]
		quad = bool(d["quad"])
		two = bool(d.get("two", false)) and not quad
		pip_path = str(d.get("pip", ""))
		if was != [quad, two, pip_path]:
			_set_composite()
	if d.has("cinematic"):
		cinematic = bool(d["cinematic"])
		if not cinematic:
			_leave_cinematic()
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
	elif n is Joint3D:
		var joint_col := Color(0.95, 0.85, 0.3, 0.95)
		for side in [n.node_a, n.node_b]:
			var body = n.get_node_or_null(side) if str(side) != "" else null
			if body is Node3D:
				_line(vs, cs, pos, body.global_position, joint_col)
		_circle(vs, cs, pos, right, up, 0.12, joint_col, 12)
	elif n is NavigationRegion3D and n.navigation_mesh != null:
		_navmesh_lines(n, vs, cs)

func _navmesh_lines(n: NavigationRegion3D, vs: PackedVector3Array, cs: PackedColorArray):
	var mesh: NavigationMesh = n.navigation_mesh
	var points: PackedVector3Array = mesh.get_vertices()
	var xf: Transform3D = n.global_transform
	var col := Color(0.3, 0.85, 1.0, 0.8)
	for i in mesh.get_polygon_count():
		var poly: PackedInt32Array = mesh.get_polygon(i)
		for k in poly.size():
			_line(vs, cs, xf * points[poly[k]], xf * points[poly[(k + 1) % poly.size()]], col)

func _emission_lines(n: Node3D, vs: PackedVector3Array, cs: PackedColorArray):
	var source: Object = n.process_material if n is GPUParticles3D else n
	if not (source is ParticleProcessMaterial or source is CPUParticles3D):
		return
	var xf: Transform3D = n.global_transform
	var col := Color(1.0, 0.75, 0.3, 0.9)
	var shape: int = source.emission_shape
	if shape == ParticleProcessMaterial.EMISSION_SHAPE_BOX:
		var extents: Vector3 = source.emission_box_extents
		_box_lines(vs, cs, xf, AABB(-extents, extents * 2.0), col)
	elif shape == ParticleProcessMaterial.EMISSION_SHAPE_SPHERE or shape == ParticleProcessMaterial.EMISSION_SHAPE_SPHERE_SURFACE:
		var radius: float = source.emission_sphere_radius
		var pos: Vector3 = xf.origin
		_circle(vs, cs, pos, xf.basis.x.normalized(), xf.basis.y.normalized(), radius, col, 32)
		_circle(vs, cs, pos, xf.basis.x.normalized(), xf.basis.z.normalized(), radius, col, 32)
		_circle(vs, cs, pos, xf.basis.y.normalized(), xf.basis.z.normalized(), radius, col, 32)
	elif shape == ParticleProcessMaterial.EMISSION_SHAPE_RING:
		_circle(vs, cs, xf.origin, xf.basis.x.normalized(), xf.basis.z.normalized(), source.emission_ring_radius, col, 32)
		_circle(vs, cs, xf.origin, xf.basis.x.normalized(), xf.basis.z.normalized(), source.emission_ring_inner_radius, col, 32)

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

func _bone_lines(n: Skeleton3D, vs: PackedVector3Array, cs: PackedColorArray):
	var col := Color(1.0, 0.55, 0.15, 0.95)
	var base: Transform3D = n.global_transform
	for i in n.get_bone_count():
		var parent: int = n.get_bone_parent(i)
		if parent < 0:
			continue
		var tail: Vector3 = base * n.get_bone_global_pose(i).origin
		var head: Vector3 = base * n.get_bone_global_pose(parent).origin
		var along: Vector3 = tail - head
		var length: float = along.length()
		if length < 0.0001:
			continue
		var side: Vector3 = along.cross(Vector3.UP if absf(along.normalized().y) < 0.9 else Vector3.RIGHT).normalized() * length * 0.08
		var other: Vector3 = along.cross(side).normalized() * length * 0.08
		var waist: Vector3 = head + along * 0.18
		for edge in [side, -side, other, -other]:
			_line(vs, cs, head, waist + edge, col)
			_line(vs, cs, waist + edge, tail, col)

func _volume_lines(n: Node3D, vs: PackedVector3Array, cs: PackedColorArray):
	var xf: Transform3D = n.global_transform
	if n is ReflectionProbe or n is VoxelGI or n is Decal or n is FogVolume:
		var extent: Vector3 = n.size
		_box_lines(vs, cs, xf, AABB(-extent * 0.5, extent), Color(0.55, 0.8, 1.0, 0.9))
	elif n is GPUParticles3D or n is CPUParticles3D:
		var bounds: AABB = n.visibility_aabb if n is GPUParticles3D else n.get_aabb()
		_box_lines(vs, cs, xf, bounds, Color(0.8, 0.65, 1.0, 0.8))
		_emission_lines(n, vs, cs)
	elif n is VisibleOnScreenNotifier3D:
		_box_lines(vs, cs, xf, n.aabb, Color(0.8, 0.8, 0.3, 0.9))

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
				if n is Skeleton3D:
					_bone_lines(n, ov, oc)
				elif selected.has(n):
					_volume_lines(n, hv, hc)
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
		if host._view3():
			return
		var zoom: float = host.cam2["zoom"]
		var lw: float = 1.5 / maxf(zoom, 0.02)
		var fill: Color = Color(0.35, 0.9, 0.55, 0.18)
		var edge: Color = Color(0.35, 0.9, 0.55, 0.95)
		for n in host._all_nodes():
			if not (n is CanvasItem) or not n.is_visible_in_tree():
				continue
			if n is Bone2D:
				draw_set_transform_matrix(Transform2D.IDENTITY)
				var tips := []
				for child in n.get_children():
					if child is Bone2D:
						tips.append(child.global_position)
				if tips.is_empty():
					tips.append(n.global_position + Vector2.from_angle(n.global_rotation + n.get_bone_angle()) * n.get_length())
				for tip in tips:
					var along: Vector2 = tip - n.global_position
					if along.length() > 0.5:
						var side: Vector2 = along.orthogonal() * 0.12
						var waist: Vector2 = n.global_position + along * 0.18
						var shape := PackedVector2Array([n.global_position, waist + side, tip, waist - side])
						draw_colored_polygon(shape, Color(1.0, 0.55, 0.15, 0.35))
						shape.append(n.global_position)
						draw_polyline(shape, Color(1.0, 0.55, 0.15, 0.95), lw)
				draw_circle(n.global_position, 3.5 / maxf(zoom, 0.02), Color(1.0, 0.55, 0.15, 1.0))
			elif n is CollisionShape2D and n.shape != null:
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
			elif n is Joint2D:
				draw_set_transform_matrix(Transform2D.IDENTITY)
				for side in [n.node_a, n.node_b]:
					var body = n.get_node_or_null(side) if str(side) != "" else null
					if body is Node2D:
						draw_line(n.global_position, body.global_position, Color(0.95, 0.85, 0.3, 0.95), lw)
				draw_circle(n.global_position, 4.0 / maxf(zoom, 0.02), Color(0.95, 0.85, 0.3, 1.0))
			elif n is NavigationRegion2D and n.navigation_polygon != null:
				draw_set_transform_matrix(n.get_global_transform())
				var nav: NavigationPolygon = n.navigation_polygon
				var corners: PackedVector2Array = nav.get_vertices()
				for i in nav.get_polygon_count():
					var poly: PackedInt32Array = nav.get_polygon(i)
					var area := PackedVector2Array()
					for k in poly:
						area.append(corners[k])
					if area.size() > 2:
						draw_colored_polygon(area, Color(0.3, 0.85, 1.0, 0.12))
						area.append(area[0])
						draw_polyline(area, Color(0.3, 0.85, 1.0, 0.8), lw)
				for k in nav.get_outline_count():
					var outline: PackedVector2Array = nav.get_outline(k)
					if outline.size() > 1:
						outline.append(outline[0])
						draw_polyline(outline, Color(0.3, 0.85, 1.0, 0.95), lw)
			elif (n is GPUParticles2D or n is CPUParticles2D) and host.sel_paths.has(host._path(n)):
				draw_set_transform_matrix(n.get_global_transform())
				var source: Object = n.process_material if n is GPUParticles2D else n
				if source is ParticleProcessMaterial or source is CPUParticles2D:
					var shape: int = source.emission_shape
					var spark := Color(1.0, 0.75, 0.3, 0.9)
					if source is ParticleProcessMaterial and shape == ParticleProcessMaterial.EMISSION_SHAPE_BOX:
						var box: Vector3 = source.emission_box_extents
						draw_rect(Rect2(-box.x, -box.y, box.x * 2.0, box.y * 2.0), spark, false, lw)
					elif source is CPUParticles2D and shape == CPUParticles2D.EMISSION_SHAPE_RECTANGLE:
						var half: Vector2 = source.emission_rect_extents
						draw_rect(Rect2(-half, half * 2.0), spark, false, lw)
					elif shape == ParticleProcessMaterial.EMISSION_SHAPE_SPHERE or shape == ParticleProcessMaterial.EMISSION_SHAPE_SPHERE_SURFACE:
						draw_arc(Vector2.ZERO, source.emission_sphere_radius, 0.0, TAU, 48, spark, lw)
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
				var zoom_now := Vector2(maxf(absf(n.zoom.x), 0.01), maxf(absf(n.zoom.y), 0.01))
				var half_size: Vector2 = Vector2(vw, vh) * 0.5 / zoom_now
				var c: Vector2 = n.global_position + n.offset
				if n.anchor_mode == Camera2D.ANCHOR_MODE_FIXED_TOP_LEFT:
					c += half_size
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
	var stage := SubViewport.new()
	stage.size = Vector2i(256, 256)
	stage.own_world_3d = true
	stage.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	stage.process_mode = Node.PROCESS_MODE_DISABLED
	root.add_child(stage)
	stage.add_child(shown)
	var box: AABB = _world_aabb(shown)
	if box.size == Vector3.ZERO:
		stage.queue_free()
		return
	var camera := Camera3D.new()
	var look := Environment.new()
	look.background_mode = Environment.BG_COLOR
	look.background_color = Color(0.125, 0.112, 0.106)
	look.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	look.ambient_light_color = Color(0.55, 0.53, 0.5)
	camera.environment = look
	camera.fov = 40.0
	stage.add_child(camera)
	var reach: float = maxf(box.size.length() * 0.5, 0.05) / sin(deg_to_rad(20.0))
	camera.near = reach * 0.01
	camera.far = reach * 10.0
	camera.position = box.get_center() + Vector3(0.7, 0.55, 1.0).normalized() * reach
	camera.look_at(box.get_center(), Vector3.UP)
	camera.current = true
	var light := DirectionalLight3D.new()
	light.rotation = Vector3(-0.8, 0.6, 0.0)
	stage.add_child(light)
	thumb_job = {"path": path, "stage": stage, "wait": 3}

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
	if on == tool_mode or not _has_tool("set_editor_hint"):
		return
	tool_mode = on
	_tool("set_editor_hint", [on])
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
		var result: int = _tool("bake_occluder", [n, scene, stem + ".occluder.tres"])
		if result != 0:
			return _err(["", "No scene root", "No meshes to bake from", "Could not save the occluder", "No meshes to bake from", "Occlusion needs a scene saved in the project", "The bake mask hides every mesh"][clampi(result, 0, 6)])
		dirty = true
		return _ok({"msg": "Occluder baked"})
	if n is LightmapGI:
		# ResourceLoader::import is only set by the editor, so lightmap.patch saves the baked layers as a .atlas.res Texture2DArray instead of importing them.
		var outcome: int = _tool("bake_lightmap", [n, scene, stem + ".lmbake"])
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

var handle_old = null

func _handle_list(n: Node) -> Array:
	var out := []
	if n is Path3D and n.curve != null:
		for i in n.curve.point_count:
			out.append({"id": "point:" + str(i), "at": n.global_transform * n.curve.get_point_position(i), "tip": "Point " + str(i + 1)})
	var shape: Object = n
	if n is CollisionShape3D:
		shape = n.shape
	if shape == null or not (n is Node3D):
		return out
	var base: Transform3D = n.global_transform
	if shape is CSGBox3D or shape is BoxShape3D:
		for axis in 3:
			var local := Vector3.ZERO
			local[axis] = shape.size[axis] * 0.5
			out.append({"id": "size:" + str(axis), "at": base * local, "tip": ["Width", "Height", "Depth"][axis]})
	elif shape is CSGSphere3D or shape is SphereShape3D or shape is OmniLight3D:
		var reach: float = shape.omni_range if shape is OmniLight3D else shape.radius
		out.append({"id": "radius", "at": base * Vector3(reach, 0, 0), "tip": "Radius"})
	elif shape is CSGCylinder3D or shape is CylinderShape3D or shape is CapsuleShape3D:
		out.append({"id": "radius", "at": base * Vector3(shape.radius, 0, 0), "tip": "Radius"})
		out.append({"id": "height", "at": base * Vector3(0, shape.height * 0.5, 0), "tip": "Height"})
	elif shape is SpotLight3D:
		out.append({"id": "reach", "at": base * Vector3(0, 0, -shape.spot_range), "tip": "Range"})
	elif shape is Skeleton3D:
		for i in shape.get_bone_count():
			if shape.get_bone_parent(i) >= 0:
				out.append({"id": "bone:" + str(i), "at": base * shape.get_bone_global_pose(i).origin, "tip": "Drag to turn " + shape.get_bone_name(shape.get_bone_parent(i))})
	return out

func _api_handles(a):
	var n = _node(a[0])
	if n == null or cam3 == null or not (n is Node3D):
		return _ok({"handles": [], "path": a[0]})
	var out := []
	for handle in _handle_list(n):
		var world: Vector3 = handle["at"]
		if not cam3.is_position_behind(world):
			var screen: Vector2 = cam3.unproject_position(world)
			out.append({"id": handle["id"], "tip": handle["tip"], "x": screen.x, "y": screen.y, "w": [world.x, world.y, world.z]})
	return _ok({"handles": out, "path": a[0], "curve": n is Path3D})

func _handle_target(n: Node) -> Object:
	if n is Path3D:
		return n.curve
	if n is CollisionShape3D:
		return n.shape
	return n

func _along_axis(origin: Vector3, direction: Vector3, at: Vector2) -> float:
	var from: Vector3 = cam3.project_ray_origin(at)
	var ray: Vector3 = cam3.project_ray_normal(at)
	var between: Vector3 = origin - from
	var b: float = direction.dot(ray)
	var denom: float = 1.0 - b * b
	if absf(denom) < 0.00001:
		return 0.0
	return (b * ray.dot(between) - direction.dot(between)) / denom

func _api_handle_begin(a):
	var n = _node(a[0])
	var target: Object = _handle_target(n) if n != null else null
	handle_old = null
	if target == null:
		return _ok()
	var which: String = a[1]
	if target is Curve3D:
		handle_old = {"key": "point", "value": target.get_point_position(int(which.get_slice(":", 1)))}
	elif target is Skeleton3D and which.begins_with("bone:"):
		var turned: int = target.get_bone_parent(int(which.get_slice(":", 1)))
		handle_old = {"key": "bone", "bone": turned, "value": target.get_bone_pose_rotation(turned)}
	elif which.begins_with("size"):
		handle_old = {"key": "size", "value": target.size}
	elif which == "radius":
		var key: String = "omni_range" if target is OmniLight3D else "radius"
		handle_old = {"key": key, "value": target.get(key)}
	elif which == "height":
		handle_old = {"key": "height", "value": target.height}
	elif which == "reach":
		handle_old = {"key": "spot_range", "value": target.spot_range}
	return _ok()

func _api_handle_drag(a):
	var n = _node(a[0])
	var target: Object = _handle_target(n) if n != null else null
	if target == null or cam3 == null:
		return _err("No handle")
	var which: String = a[1]
	var at := Vector2(a[2], a[3])
	var base: Transform3D = n.global_transform
	if target is Skeleton3D and which.begins_with("bone:"):
		var tip_bone: int = int(which.get_slice(":", 1))
		var turned: int = target.get_bone_parent(tip_bone)
		if turned < 0:
			return _err("No bone to turn")
		var joint: Vector3 = base * target.get_bone_global_pose(turned).origin
		var tip: Vector3 = base * target.get_bone_global_pose(tip_bone).origin
		var plane := Plane(cam3.global_transform.basis.z.normalized(), tip)
		var hit = plane.intersects_ray(cam3.project_ray_origin(at), cam3.project_ray_normal(at))
		if hit != null and (hit - joint).length() > 0.0001 and (tip - joint).length() > 0.0001:
			var swing := Quaternion((tip - joint).normalized(), (hit - joint).normalized())
			var parent_global: Basis = base.basis * (target.get_bone_global_pose(target.get_bone_parent(turned)).basis if target.get_bone_parent(turned) >= 0 else Basis())
			var now_global: Basis = base.basis * target.get_bone_global_pose(turned).basis
			var wanted: Basis = Basis(swing) * now_global
			target.set_bone_pose_rotation(turned, (parent_global.inverse() * wanted).orthonormalized().get_rotation_quaternion())
	elif target is Curve3D:
		var index: int = int(which.get_slice(":", 1))
		var now: Vector3 = base * target.get_point_position(index)
		var plane := Plane(cam3.global_transform.basis.z.normalized(), now)
		var hit = plane.intersects_ray(cam3.project_ray_origin(at), cam3.project_ray_normal(at))
		if hit != null:
			target.set_point_position(index, base.affine_inverse() * hit)
	else:
		var axis := Vector3.RIGHT
		if which.begins_with("size"):
			axis = Vector3.ZERO
			axis[int(which.get_slice(":", 1))] = 1.0
		elif which == "height":
			axis = Vector3.UP
		elif which == "reach":
			axis = Vector3.FORWARD
		var direction: Vector3 = (base.basis * axis).normalized()
		var stretch: float = maxf((base.basis * axis).length(), 0.0001)
		var length: float = maxf(_snapf(_along_axis(base.origin, direction, at) / stretch, float(xsnap["move"]) if bool(xsnap["on"]) else 0.0), 0.01)
		if which.begins_with("size"):
			var size_now: Vector3 = target.size
			size_now[int(which.get_slice(":", 1))] = length * 2.0
			target.size = size_now
		elif which == "radius":
			target.set("omni_range" if target is OmniLight3D else "radius", length)
		elif which == "height":
			target.height = length * 2.0
		elif which == "reach":
			target.spot_range = length
	lines_dirty = true
	return _ok()

func _api_handle_end(a):
	var n = _node(a[0])
	var target: Object = _handle_target(n) if n != null else null
	if target == null or handle_old == null:
		return _ok()
	var which: String = a[1]
	if target is Skeleton3D and handle_old["key"] == "bone":
		var bone: int = handle_old["bone"]
		_record({"k": "call", "obj": target, "label": "bone pose", "old_method": "set_bone_pose_rotation", "old_args": [bone, handle_old["value"]], "new_method": "set_bone_pose_rotation", "new_args": [bone, target.get_bone_pose_rotation(bone)]})
	elif target is Curve3D:
		var index: int = int(which.get_slice(":", 1))
		_record({"k": "call", "obj": target, "label": "path point", "old_method": "set_point_position", "old_args": [index, handle_old["value"]], "new_method": "set_point_position", "new_args": [index, target.get_point_position(index)]})
	else:
		_record({"k": "prop", "obj": target, "name": handle_old["key"], "old": handle_old["value"], "new": target.get(handle_old["key"]), "nomerge": true})
	handle_old = null
	return _ok()

func _api_path_point(a):
	var n = _node(a[0])
	if not (n is Path3D) or cam3 == null:
		return _err("Pick a path")
	if n.curve == null:
		n.curve = Curve3D.new()
	var curve: Curve3D = n.curve
	if str(a[1]) == "remove":
		var index: int = int(a[2])
		if index < 0 or index >= curve.point_count:
			return _err("No such point")
		var kept := [curve.get_point_position(index), curve.get_point_in(index), curve.get_point_out(index)]
		curve.remove_point(index)
		_record({"k": "call", "obj": curve, "label": "path point", "old_method": "add_point", "old_args": [kept[0], kept[1], kept[2], index], "new_method": "remove_point", "new_args": [index]})
	else:
		var at := Vector2(a[2], a[3])
		var level: float = n.global_position.y if curve.point_count == 0 else (n.global_transform * curve.get_point_position(curve.point_count - 1)).y
		var hit = Plane(Vector3.UP, level).intersects_ray(cam3.project_ray_origin(at), cam3.project_ray_normal(at))
		if hit == null:
			return _err("Click on the floor of the path")
		var local: Vector3 = n.global_transform.affine_inverse() * hit
		var count: int = curve.point_count
		curve.add_point(local)
		_record({"k": "call", "obj": curve, "label": "path point", "old_method": "remove_point", "old_args": [count], "new_method": "add_point", "new_args": [local, Vector3.ZERO, Vector3.ZERO, count]})
	lines_dirty = true
	return _ok()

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
	if bool(a[1]) == n.has_meta("_edit_lock_"):
		return _ok()
	if bool(a[1]):
		n.set_meta("_edit_lock_", true)
		_record_call("lock", n, "remove_meta", ["_edit_lock_"], "set_meta", ["_edit_lock_", true])
	else:
		n.remove_meta("_edit_lock_")
		_record_call("lock", n, "set_meta", ["_edit_lock_", true], "remove_meta", ["_edit_lock_"])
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

func _load_translations():
	var listed = ProjectSettings.get_setting("internationalization/locale/translations", PackedStringArray())
	for path in listed:
		var found = load(path) if ResourceLoader.exists(path) else null
		if found is Translation:
			TranslationServer.remove_translation(found)
			TranslationServer.add_translation(found)

func _api_locales(_a):
	_load_translations()
	return _ok({"locales": Array(TranslationServer.get_loaded_locales()), "now": TranslationServer.get_locale()})

var preview_locale_before := ""

func _api_preview_locale(a):
	_load_translations()
	if preview_locale_before == "":
		preview_locale_before = TranslationServer.get_locale()
	var wanted: String = str(a[0])
	TranslationServer.set_locale(wanted if wanted != "" else preview_locale_before)
	if scene != null:
		scene.propagate_notification(MainLoop.NOTIFICATION_TRANSLATION_CHANGED)
	lines_dirty = true
	return _ok()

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
	for pn in ["layout_mode", "anchors_preset"] + ANCHOR_PROPS:
		old[pn] = n.get(pn)
	# Like Godot's editor: a preset switches the part to anchors layout (1), or Godot ignores and hides the anchors.
	if int(n.get("layout_mode")) != 1:
		n.set("layout_mode", 1)
	n.set("anchors_preset", int(a[1]))
	n.set_anchors_and_offsets_preset(int(a[1]), Control.PRESET_MODE_MINSIZE, 0)
	var entries: Array = []
	for pn in ["layout_mode", "anchors_preset"] + ANCHOR_PROPS:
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

func _tree_root(path: String) -> AnimationNode:
	var n = _node(path)
	return n.tree_root if n is AnimationTree else null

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

func _upgrade_walk(dir: String, out: Array) -> void:
	var d := DirAccess.open(dir)
	if d == null:
		return
	for f in d.get_files():
		if f.get_extension() in ["tscn", "tres", "scn", "res"]:
			out.append(dir.path_join(f))
	for sub in d.get_directories():
		if not sub.begins_with(".") and sub != "addons" and sub != "builds":
			_upgrade_walk(dir.path_join(sub), out)

## Loads and saves every scene and resource so they are written in this engine's format.
func _api_upgrade_project(_a):
	var files: Array = []
	_upgrade_walk("res://", files)
	var saved := 0
	var failed: Array = []
	for path in files:
		var res := ResourceLoader.load(path, "", ResourceLoader.CACHE_MODE_IGNORE)
		if res == null:
			failed.append(path)
			continue
		if ResourceSaver.save(res, path) == OK:
			saved += 1
		else:
			failed.append(path)
	var msg := "Upgraded %d file(s)" % saved
	if not failed.is_empty():
		msg += "; %d could not be read: %s" % [failed.size(), ", ".join(failed.slice(0, 3))]
	return _ok({"msg": msg})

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
	elif n is Path2D:
		if n.curve != null:
			for i in n.curve.point_count:
				pts.append(n.curve.get_point_position(i))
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
	if n is Path2D:
		var old_curve = n.curve
		var made: Curve2D = old_curve.duplicate() if old_curve != null else Curve2D.new()
		if made.point_count == pts.size():
			for i in pts.size():
				made.set_point_position(i, pts[i])
		else:
			made.clear_points()
			for i in pts.size():
				var keep_in := Vector2.ZERO
				var keep_out := Vector2.ZERO
				if old_curve != null:
					for k in old_curve.point_count:
						if old_curve.get_point_position(k).is_equal_approx(pts[i]):
							keep_in = old_curve.get_point_in(k)
							keep_out = old_curve.get_point_out(k)
				made.add_point(pts[i], keep_in, keep_out)
		n.curve = made
		_record({"k": "prop", "obj": n, "name": "curve", "old": old_curve, "new": made, "nomerge": true})
		return _ok()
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

func _move_refs(from: Node, to: Node):
	for sig in from.get_signal_list():
		for c in from.get_signal_connection_list(sig["name"]):
			if not (int(c["flags"]) & CONNECT_PERSIST) or not to.has_signal(sig["name"]):
				continue
			from.disconnect(sig["name"], c["callable"])
			if not to.is_connected(sig["name"], c["callable"]):
				to.connect(sig["name"], c["callable"], int(c["flags"]))
	var everyone := [scene]
	_desc(scene, everyone)
	for m in everyone:
		if m == from:
			continue
		for sig in m.get_signal_list():
			for c in m.get_signal_connection_list(sig["name"]):
				var cb: Callable = c["callable"]
				if cb.get_object() != from or not (int(c["flags"]) & CONNECT_PERSIST):
					continue
				var moved := Callable(to, cb.get_method())
				if cb.get_bound_arguments_count() > 0:
					moved = moved.bindv(cb.get_bound_arguments())
				m.disconnect(sig["name"], cb)
				m.connect(sig["name"], moved, int(c["flags"]))
		if m != scene and m.owner != scene:
			continue
		for p in m.get_property_list():
			if not (p.usage & PROPERTY_USAGE_STORAGE):
				continue
			if p.type == TYPE_OBJECT and m.get(p.name) == from:
				m.set(p.name, to)
			elif p.type == TYPE_ARRAY:
				var arr = m.get(p.name)
				if arr is Array and arr.has(from):
					var copy: Array = arr.duplicate()
					for i in copy.size():
						if copy[i] == from:
							copy[i] = to
					m.set(p.name, copy)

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
	_move_refs(from, to)
	parent.remove_child(from)
	to.name = nm
	parent.add_child(to, true)
	parent.move_child(to, idx)
	to.owner = scene
	for d in owned:
		d.owner = scene

func _owned_by(root_node: Node) -> Array:
	var all := []
	_desc(root_node, all)
	var owned := []
	for d in all:
		if d != root_node and d.owner == root_node:
			owned.append(d)
	return owned

func _swap_root(new_root: Node, old_root: Node, old_parent: Node, _index: int):
	var owned := _owned_by(old_root)
	old_parent.remove_child(new_root)
	view.remove_child(old_root)
	view.add_child(new_root)
	new_root.add_child(old_root)
	scene = new_root
	new_root.scene_file_path = old_root.scene_file_path
	old_root.scene_file_path = ""
	new_root.owner = null
	old_root.owner = new_root
	for d in owned:
		if d != new_root:
			d.owner = new_root

func _unswap_root(new_root: Node, old_root: Node, old_parent: Node, index: int):
	var owned := _owned_by(new_root)
	new_root.remove_child(old_root)
	view.remove_child(new_root)
	view.add_child(old_root)
	old_parent.add_child(new_root)
	old_parent.move_child(new_root, index)
	scene = old_root
	old_root.scene_file_path = new_root.scene_file_path
	new_root.scene_file_path = ""
	old_root.owner = null
	new_root.owner = old_root
	for d in owned:
		if d != old_root:
			d.owner = old_root

func _api_make_root(a):
	var n = _node(a[0])
	if n == null or n == scene:
		return _err("Pick a node below the root")
	if n.owner != scene or n.scene_file_path != "":
		return _err("A node from another scene cannot become the root. Use Make local first")
	if scene_packed != null and scene_packed.get_state().get_base_scene_state() != null:
		return _err("The root of an inherited scene cannot change")
	var old_root: Node = scene
	var old_parent: Node = n.get_parent()
	var index: int = n.get_index()
	var snap := _path_snapshot()
	var made := records_made
	_swap_root(n, old_root, old_parent, index)
	_record({"k": "call", "obj": self, "label": "make root", "old_method": "_unswap_root", "old_args": [n, old_root, old_parent, index], "new_method": "_swap_root", "new_args": [n, old_root, old_parent, index]})
	_paths_follow(made, snap)
	sel_paths = []
	return _ok()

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
	if a.size() > 2 and bool(a[2]) and n != scene and n.owner == scene:
		var ps2 = ResourceLoader.load(str(a[1]), "PackedScene", ResourceLoader.CACHE_MODE_REPLACE)
		if ps2 is PackedScene:
			var inst: Node = _edit_instantiate(ps2)
			var parent: Node = n.get_parent()
			var idx: int = n.get_index()
			var nm: StringName = n.name
			_move_refs(n, inst)
			var gone := _rm(n)
			inst.name = nm
			parent.add_child(inst, true)
			parent.move_child(inst, idx)
			inst.owner = scene
			var added := {"k": "tree", "node": inst, "parent": parent, "idx": inst.get_index(), "present": true, "owned": []}
			var refs := {"k": "call", "obj": self, "old_method": "_move_refs", "old_args": [inst, n], "new_method": "_move_refs", "new_args": [n, inst]}
			_record({"k": "multi", "entries": [refs, gone, added]})
			dirty = true
			return _ok({"path": _path(inst)})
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
