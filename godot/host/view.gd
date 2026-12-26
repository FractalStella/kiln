extends "lines.gd"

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
var pip_name: Label
var pip_checked := 0
var cam3: Camera3D
var sun3: DirectionalLight3D
var cam3s := {"yaw": 0.6, "pitch": 0.5, "dist": 8.0, "tx": 0.0, "ty": 0.0, "tz": 0.0}
var game_px := Vector2i(0, 0)
var move_mode: int = 1
var shade: int = 0
var scene_env: bool = false
var look_path: String = ""
var env_default: Environment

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
		env.background_color = KILN_BACKGROUND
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
	# The global one moves the canvas layers too, such as a HUD: they ignore the other.
	# In the other one a camera of the scene leaves its own view, which would add to ours.
	view.canvas_transform = Transform2D()
	view.global_canvas_transform = Transform2D(Vector2(z, 0), Vector2(0, z), Vector2(cam2["ox"], cam2["oy"]))
	# A Camera2D of a scene leaves its own shift in this one, also for the scenes opened after it.
	view.canvas_transform = Transform2D.IDENTITY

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
	var chosen: Node = _node(pip_path) if pip_path != "" and pip_view != null and scene != null else null
	var shown: bool = chosen is Camera3D and _pip_has_picture(chosen)
	pip_rect.visible = shown
	pip_frame.visible = shown
	pip_name.visible = shown
	if not shown:
		return
	pip_name.text = chosen.name
	var wide: int = clampi(int(view.size.x * 0.26), 96, 520)
	var tall: int = maxi(wide * 9 / 16, 54)
	pip_view.size = Vector2i(wide, tall)
	var at := Vector2(view.size.x - wide - 14, view.size.y - tall - 14)
	pip_rect.position = at
	pip_rect.size = Vector2(wide, tall)
	pip_frame.position = at - Vector2(2, 2)
	pip_frame.size = Vector2(wide + 4, tall + 4)
	pip_name.position = at + Vector2(8, 4)

# An empty frame says nothing: the corner preview shows only with something to draw, a background or a visible thing.
func _pip_has_picture(camera: Camera3D) -> bool:
	var env: Environment = camera.environment
	for n in _all_nodes():
		if (n is GeometryInstance3D or n is GridMap) and n.is_visible_in_tree():
			return true
		if env == null and n is WorldEnvironment:
			env = n.environment
	# A flat colour (also the editor's own default) is not a picture; a sky is.
	if env != null and env.background_mode == Environment.BG_SKY:
		return true
	return false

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
	pip_frame.color = KILN_ACCENT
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
	pip_name = Label.new()
	pip_name.visible = false
	pip_name.add_theme_font_size_override("font_size", 14)
	pip_name.add_theme_constant_override("outline_size", 4)
	pip_name.add_theme_color_override("font_outline_color", Color.BLACK)
	quadv.add_child(pip_name)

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
		# What there is to show changes with the scene; looking a few times a second is enough.
		if Time.get_ticks_msec() - pip_checked > 250:
			pip_checked = Time.get_ticks_msec()
			_place_pip()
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

# The engine runs without an edited scene root, so a camera of the scene acts as in a game: a Camera2D makes itself
# current and rewrites the view's canvas transform whenever it or a parent moves, and a Camera3D that enters with
# current on takes the 3D view. The editor view keeps Kiln's camera while editing (QA-0068). During play the game runs
# in root, not in view, so view is left alone then.
func _keep_view_camera():
	if playing or view == null or scene == null:
		return
	var scene_cam2: Camera2D = view.get_camera_2d()
	if scene_cam2 != null and scene_cam2.has_method("_make_current"):
		# Bound but not documented: the only way to stop a Camera2D being current without changing its saved properties.
		scene_cam2.call("_make_current", null)
		_apply_cam2()

# Only when a Camera3D enters (load, add, paste, undo), not every frame: ticking current on a scene camera in the
# inspector must still stick, for saving and for cinematic's choice of camera.
func _keep_view_camera3(n: Node):
	if playing or view == null or cam3 == null or scene == null or not (scene is Node3D or force3d) or not (n is Camera3D):
		return
	if n == cam3 or not view.is_ancestor_of(n):
		return
	var wanted: Camera3D = cam3
	if look_path != "" and _node(look_path) is Camera3D:
		wanted = _node(look_path)
	if view.get_camera_3d() != wanted:
		wanted.current = true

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

func _apply_2d_override():
	if scene is Node3D or force3d:
		view.size_2d_override = Vector2i.ZERO
		return
	var pw: int = int(ProjectSettings.get_setting("display/window/size/viewport_width", 1152))
	var ph: int = int(ProjectSettings.get_setting("display/window/size/viewport_height", 648))
	view.size_2d_override = Vector2i(maxi(pw, 1), maxi(ph, 1))
	view.size_2d_override_stretch = false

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
	var game_screen := Rect2(0.0, 0.0, float(ProjectSettings.get_setting("display/window/size/viewport_width", 1152)), float(ProjectSettings.get_setting("display/window/size/viewport_height", 648)))
	if have:
		out = game_screen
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
			var t: Transform2D = _in_scene(n)
			var pts := [t * local.position, t * Vector2(local.end.x, local.position.y), t * local.end, t * Vector2(local.position.x, local.end.y)]
			for p in pts:
				if not have:
					out = Rect2(p, Vector2.ZERO)
					have = true
				else:
					out = out.expand(p)
	return out if have else game_screen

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
		var p: Vector2 = _in_scene(n).origin
		var z: float = cam2["zoom"]
		var local := _local_rect(n)
		if local.size.x > 0.0 and local.size.y > 0.0:
			var gt: Transform2D = _in_scene(n)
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

var onion_on := false

func _apply_shade():
	view.debug_draw = _debug_draw_for(shade)

func _debug_draw_for(which: int) -> int:
	var modes: Array = [Viewport.DEBUG_DRAW_DISABLED, Viewport.DEBUG_DRAW_UNSHADED, Viewport.DEBUG_DRAW_WIREFRAME, Viewport.DEBUG_DRAW_NORMAL_BUFFER, Viewport.DEBUG_DRAW_OVERDRAW,
		Viewport.DEBUG_DRAW_LIGHTING, Viewport.DEBUG_DRAW_SHADOW_ATLAS, Viewport.DEBUG_DRAW_DIRECTIONAL_SHADOW_ATLAS, Viewport.DEBUG_DRAW_PSSM_SPLITS, Viewport.DEBUG_DRAW_SSAO, Viewport.DEBUG_DRAW_SSIL,
		Viewport.DEBUG_DRAW_SCENE_LUMINANCE, Viewport.DEBUG_DRAW_DECAL_ATLAS, Viewport.DEBUG_DRAW_SDFGI, Viewport.DEBUG_DRAW_SDFGI_PROBES, Viewport.DEBUG_DRAW_GI_BUFFER, Viewport.DEBUG_DRAW_MOTION_VECTORS,
		Viewport.DEBUG_DRAW_INTERNAL_BUFFER, Viewport.DEBUG_DRAW_DISABLE_LOD, Viewport.DEBUG_DRAW_CLUSTER_OMNI_LIGHTS, Viewport.DEBUG_DRAW_CLUSTER_SPOT_LIGHTS, Viewport.DEBUG_DRAW_OCCLUDERS]
	return modes[clampi(which, 0, modes.size() - 1)]

# The effects the graphics preview switches off, as properties of an environment.
var preview_off := []
var preview_env: Environment
var preview_from: Environment

# The preview shows a copy of the scene's environment, so the scene keeps its own and saves it as it is.
func _show_env_preview():
	if view == null or (preview_off.is_empty() and preview_env == null):
		return
	var world := view.find_world_3d()
	var own: Environment = preview_from if preview_env != null and world.environment == preview_env else world.environment
	if own == null or preview_off.is_empty():
		world.environment = own
		preview_env = null
		preview_from = null
		return
	if own != preview_from:
		preview_from = own
		preview_env = own.duplicate()
	var state := _state(own)
	for prop in state:
		var shown = false if prop in preview_off else state[prop]
		if preview_env.get(prop) != shown:
			preview_env.set(prop, shown)
	if world.environment != preview_env:
		world.environment = preview_env

func _refresh_env():
	_show_env_preview()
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
		shown_colours = _colours_of(d["gizmos"])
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

var render_measure: bool = false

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

var dual: bool = false

func _api_game_size(a):
	game_px = Vector2i(maxi(int(a[0]), 64), maxi(int(a[1]), 64))
	if playing:
		root.size = game_px
	return _ok()

func _aabb_points(bb: AABB) -> Array:
	var pts: Array = [bb.get_center()]
	for i in 8:
		pts.append(bb.position + Vector3(bb.size.x * float(i & 1), bb.size.y * float((i >> 1) & 1), bb.size.z * float((i >> 2) & 1)))
	return pts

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
