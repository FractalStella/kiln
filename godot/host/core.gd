extends SceneTree

var view: SubViewport
# The engine is told which scene is being edited, as Godot's editor does: its nodes then only show themselves (a Timer or a sound set to start by itself would start, and a Timer forgets that setting once it did), and @tool scripts can ask for it.
var scene: Node:
	set(value):
		scene = value
		edited_scene_root = value
var scene_packed: PackedScene = null
var undo_stack := []
var redo_stack := []
# Whether the scene has something to save. It is worked out from the undo steps, so undoing back to what was saved counts as saved.
# Setting it to true is for a change that has no undo step: only a save clears that.
var dirty: bool:
	get:
		return changed_without_step or _step_now() != saved_step
	set(on):
		changed_without_step = on
		loose_changes += int(on)
		if not on:
			saved_step = _step_now()
var changed_without_step := false
# Changes `steps_made` does not count: those without a step, and each undo and redo.
var loose_changes := 0
var steps_made := 0
var saved_step := 0
# The last step that fell off the start of the undo list: where undoing everything ends.
var dropped_step := 0

# The number of the last undo step that changed the scene.
func _step_now() -> int:
	for i in range(undo_stack.size() - 1, -1, -1):
		if not undo_stack[i].get("res_only", false):
			return undo_stack[i]["step"]
	return dropped_step

var size := Vector2i(1280, 720)
var kiln_tools := KilnTools.new()

# Kiln's palette for the scene views, the same values as src/ui/theme/colours.rs (a unit test compares them).
const KILN_BACKGROUND := Color("#2b2622")
const KILN_BAR := Color("#39312c")
const KILN_GRID := Color("#cec0b4")
const KILN_ACCENT := Color("#ff7a2e")
const KILN_AXIS_X := Color("#eb4e42")
const KILN_AXIS_Y := Color("#6ecd50")
const KILN_AXIS_Z := Color("#508cf5")
# One colour per kind of thing (theme::Thing).
const KILN_LIGHT := Color("#afb151")
const KILN_FILM := Color("#ed8b8b")
const KILN_ZONE := Color("#6fc082")
const KILN_SOUND := Color("#a3a0f3")
const KILN_EFFECT := Color("#25c2c2")
const KILN_NEUTRAL := Color("#e0d3c8")
const CLEAR_SETTING := "rendering/environment/defaults/default_clear_color"
const GODOT_GREY := Color(0.3, 0.3, 0.3)

# Behind a 2D scene: Kiln's ground in place of Godot's grey. A project that chose its own colour keeps it, and so does a running game.
func _backdrop(editing: bool) -> void:
	var chosen: Color = ProjectSettings.get_setting_with_override(CLEAR_SETTING)
	RenderingServer.set_default_clear_color(KILN_BACKGROUND if editing and OS.get_environment("KILN_GAME") == "" and chosen.is_equal_approx(GODOT_GREY) else chosen)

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

func _ok(extra := {}) -> Dictionary:
	var d := {"ok": true, "dirty": dirty, "can_undo": undo_stack.size() > 0, "can_redo": redo_stack.size() > 0, "undo_n": undo_stack.size(), "redo_n": redo_stack.size(), "edits": steps_made + loose_changes}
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

var mode2d := false
var force3d := false

func _view3() -> bool:
	return (scene is Node3D or force3d) and not mode2d

func _desc(n: Node, out: Array):
	for c in n.get_children():
		out.append(c)
		_desc(c, out)

func _is_node_array(v) -> bool:
	if not (v is Array):
		return false
	if v.is_typed() and v.get_typed_builtin() == TYPE_OBJECT:
		return ClassDB.is_parent_class(str(v.get_typed_class_name()), "Node")
	for e in v:
		if e is Node:
			return true
	return false

# Why nothing can be added: the node it goes under was not found.
func _no_parent() -> String:
	return "Open a scene first" if scene == null else "The node to add it to is gone. Select another one in the scene tree"

func _not_loaded(path: String) -> String:
	return "Could not load " + path.get_file() + ". Select it in Assets and press Reimport, or check that the file is not damaged"

# Why the text typed or picked for a property gave no value, or "" when it did: `value` is what _parse made of it.
func _unread(value, old, text: String) -> String:
	if value != null or text == "":
		return ""
	if text.begins_with("res://"):
		return _not_loaded(text)
	return "" if typeof(old) == TYPE_OBJECT else "Could not read that value"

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

# The INSTANCE state tells the saver what the placed scene says itself. Without it every value of its top node is
# written into the scene that uses it, and later changes to the placed scene never arrive there.
func _edit_instantiate(ps: PackedScene, state: int = PackedScene.GEN_EDIT_STATE_INSTANCE) -> Node:
	kiln_tools.set_scripting(false)
	var n: Node = ps.instantiate(state)
	kiln_tools.set_scripting(true)
	return n

# Node.DUPLICATE_FROM_EDITOR, which the engine does not name for scripts.
const DUPLICATE_FROM_EDITOR := 32

# A copy for the edited scene: placed scenes in it stay linked to their file, as with _edit_instantiate.
func _edit_duplicate(n: Node) -> Node:
	return n.duplicate(Node.DUPLICATE_DEFAULT | DUPLICATE_FROM_EDITOR)

# The paths of what is in `n` and belongs to the scene that `n` is in, also under placed scenes. A copy has no owners, and
# what has none is not saved: _own_copy gives them back.
func _own_paths(n: Node) -> Array:
	return _own_inside(n).map(func(d): return n.get_path_to(d))

func _own_inside(n: Node) -> Array:
	var all := []
	_desc(n, all)
	return all.filter(func(d): return d.owner != null and d.owner != n and not n.is_ancestor_of(d.owner))

func _own_copy(copy: Node, paths: Array, by: Node):
	for path in paths:
		copy.get_node(path).owner = by

# The placed scene or the base of an inherited scene that brings a node, or "". Only its values can change here: a scene
# does not save that such a node is gone or elsewhere.
func _brought_by(n: Node) -> String:
	var from := ""
	if n.owner != null and n.owner != scene:
		from = n.owner.scene_file_path
	elif n != scene and scene_packed != null:
		var at := NodePath("./" + _path(n))
		var base: SceneState = scene_packed.get_state().get_base_scene_state()
		while base != null and from == "":
			for i in base.get_node_count():
				if base.get_node_path(i) == at:
					from = base.get_path()
			base = base.get_base_scene_state()
	return from.get_file()

# Why a node cannot be taken out, moved, renamed or replaced, or "" when it can.
func _fixed(n: Node) -> String:
	var from := _brought_by(n)
	return "" if from == "" else str(n.name) + " comes from " + from + ": change it there" + (", or hide it here" if "visible" in n else "")

# The first reason of several nodes.
func _fixed_any(nodes: Array) -> String:
	for n in nodes:
		var why := _fixed(n) if n != null else ""
		if why != "":
			return why
	return ""

func _place_copy(n: Node, paths: Array, parent: Node) -> Node:
	var copy := _edit_duplicate(n)
	parent.add_child(copy, true)
	copy.owner = scene
	_own_copy(copy, paths, scene)
	return copy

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

func _all_nodes() -> Array:
	var out := []
	if scene != null:
		out.append(scene)
		_desc(scene, out)
	return out

var xsnap := {"on": false, "move": 8.0, "rot": 15.0, "scale": 0.1, "local": false}

func _square(ts: TileSet) -> PackedVector2Array:
	var half: Vector2 = Vector2(ts.tile_size) * 0.5
	return PackedVector2Array([Vector2(-half.x, -half.y), Vector2(half.x, -half.y), Vector2(half.x, half.y), Vector2(-half.x, half.y)])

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

var playing := false

func _tname(t: int) -> String:
	return type_string(t) if t != TYPE_NIL else "Variant"
var tool_mode: bool = false
var tool_nodes: Array = []
var tool_tick: int = 0

func _set_tool_mode(on: bool):
	if on == tool_mode:
		return
	tool_mode = on
	kiln_tools.set_editor_hint(on)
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

func _col_arr(c: Color) -> Array:
	return [c.r, c.g, c.b, c.a]

func _local_rect(n: CanvasItem) -> Rect2:
	if n is Control:
		return Rect2(Vector2.ZERO, n.size)
	if n.has_method("get_rect"):
		var r = n.get_rect()
		if r is Rect2:
			return r
	return Rect2()

# Where a 2D node is in the scene, also under a canvas layer, and where the view shows it.
func _in_scene(n: CanvasItem) -> Transform2D:
	return n.get_global_transform_with_canvas()

func _in_view(n: CanvasItem) -> Transform2D:
	return view.global_canvas_transform * _in_scene(n)

func _hit2d(n: CanvasItem, p: Vector2, near: float) -> bool:
	if not (n is Control or n is Node2D):
		return false
	if _local_rect(n).has_point(_in_scene(n).affine_inverse() * p):
		return true
	return n is Node2D and near > 0.0 and _in_scene(n).origin.distance_to(p) < near

func _is_locked(n: Node) -> bool:
	var cur: Node = n
	while cur != null and cur != scene.get_parent():
		if cur.has_meta("_edit_lock_"):
			return true
		cur = cur.get_parent()
	return false
