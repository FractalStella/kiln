extends "play.gd"

var frame_ms: float = 8.0
var lines_at: int = 0
var env_tick: int = 0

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
	_backdrop(true)
	if OS.get_environment("KILN_GAME") == "":
		# The text saver opens the .tscn for writing, then reads it for its uid: save-and-swap keeps the old file there.
		OS.set_use_file_access_save_and_swap(true)
	# Without the editor, ResourceSaver has no uid callback and scenes were saved without uid= (27 of 28 scenes changed on open + save): KilnTools binds this.
	kiln_tools.load_uid_cache()
	# With the editor flag on, saving a scene with an unknown class deletes its data unless missing classes are kept. Never call Object.property_can_revert on scene nodes from here: it crashed the engine.
	kiln_tools.keep_missing_classes()
	view.scaling_3d_mode = Viewport.SCALING_3D_MODE_BILINEAR
	root.add_child(view)
	_add_still_cam2()
	_strip_autoloads()
	RenderingServer.set_debug_generate_wireframes(true)
	debug_collisions_hint = false
	node_added.connect(_hide_editor_layer_from_game)
	node_added.connect(_keep_view_camera3)
	debug_navigation_hint = false
	debug_paths_hint = false

# Calls that change nothing drawn by the gizmo lines, so they do not rebuild them.
const QUIET := {"can_delete": true, "cam3": true, "stats": true, "lint": true, "complete": true, "lookup": true, "hint": true, "info": true, "handles": true, "pick": true, "pick_all": true, "pick_rect": true, "tree": true, "props": true}

# QUIET (above) is a different list: calls that need no gizmo redraw.
# Calls that change nothing in the scene (reads, camera, view, input): they never count as an edit, or Forge would re-read panels on every camera move.
const READS := {"can_delete": true, "frame_all": true, "cam2": true, "cam3": true, "view3": true, "view_mode": true, "size": true, "game_size": true, "dual": true, "focus": true, "joy": true, "frame_rate": true, "make_thumbs": true, "anim_seek": true, "preview_locale": true, "pseudoloc": true, "play_pick": true, "pause": true, "step": true, "stats": true, "lint": true, "complete": true, "lookup": true, "hint": true, "info": true, "handles": true, "pick": true, "pick_all": true, "pick_rect": true, "tree": true, "props": true, "tile_info": true, "frames_info": true, "bus_list": true, "history": true, "play_tree": true, "play_props": true, "play_eval": true, "sm": true, "tree_info": true, "groups": true, "material": true, "bones": true, "poly_get": true, "shape2d": true, "anims": true, "anim_len": true, "resclasses": true, "classes": true, "class_info": true, "node_methods": true, "locales": true, "gm_info": true, "gm_pick": true, "uv": true, "listen": true, "sprite_play": true, "scene_groups": true, "overrides": true, "vs_classes": true, "noop": true}
var edits: int = 0
var edits_told: int = 0

func api(method: String, json: String) -> String:
	var a = null
	if json != "":
		a = JSON.parse_string(json)
	var name := "_api_" + method
	if not has_method(name):
		return JSON.stringify({"ok": false, "err": "unknown call " + method})
	if not QUIET.has(method):
		lines_dirty = true
	if not READS.has(method):
		edits += 1
	var reply: Dictionary = call(name, a)
	_drop_old_steps(reply)
	return JSON.stringify(reply)

func _process(_delta: float) -> bool:
	# Forge re-reads selection info, panels and history when told, instead of polling them.
	if edits != edits_told:
		edits_told = edits
		print("\u0001KILN CHANGED %d" % edits)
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
		var want_scale: float = lowered * preview_scale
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
	_keep_view_camera()
	var now: int = Time.get_ticks_msec()
	var moving: bool = (now - cam_tick) < 300
	if lines_dirty or (not moving and now - lines_at > 700):
		lines_dirty = false
		lines_at = now
		_tick_gizmo2()
		if cam3 != null and scene is Node3D:
			_tick_lines3()
	return false
