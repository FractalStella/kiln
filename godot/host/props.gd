extends "tree.gd"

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

var class_props := {}

func _default_of(o: Object, name: String) -> Array:
	if o is Node and o != scene and o.scene_file_path != "":
		var key: String = o.scene_file_path + "|" + str(FileAccess.get_modified_time(o.scene_file_path))
		if not pristine.has(key):
			for old in pristine.keys():
				if str(old).begins_with(o.scene_file_path + "|"):
					if is_instance_valid(pristine[old]):
						pristine[old].free()
					pristine.erase(old)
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
	var cls: String = o.get_class()
	if not class_props.has(cls):
		var names := {}
		for p in ClassDB.class_get_property_list(cls):
			names[p.name] = true
		class_props[cls] = names
	if class_props[cls].has(name):
		return [true, ClassDB.class_get_property_default_value(cls, name)]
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
	_record_prop(node, str(a[2]), old, value, true)
	return _api_overrides([a[0]])

func _api_props(a):
	var o := _target(a)
	if o == null:
		return _err("Nothing selected")
	var out := []
	for p in o.get_property_list():
		var u: int = p.usage
		if u & PROPERTY_USAGE_CATEGORY:
			out.append({"cat": p.name, "hs": p.hint_string})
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
		if v == null:
			var used = _theme_value(o, p.name)
			if used != null:
				item["s"] = _show(used, p.type)
		out.append(item)
	return _ok({"props": out, "cls": o.get_class()})

# What a theme value of a screen node is while the node has none of its own: from the theme, not 0 or no colour.
func _theme_value(o: Object, name: String):
	match name.get_slice("/", 0):
		"theme_override_colors":
			return o.get_theme_color(name.get_slice("/", 1))
		"theme_override_constants":
			return o.get_theme_constant(name.get_slice("/", 1))
		"theme_override_font_sizes":
			return o.get_theme_font_size(name.get_slice("/", 1))
	return null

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

# Whether a call is about the resource file that is open, not about a node: the scene has nothing new to save then.
func _in_res_file(a) -> bool:
	return str(a[0]).begins_with("@res:")

func _api_set(a):
	var o := _target([a[0], a[1]])
	if o == null:
		return _err("Nothing selected")
	var name: String = a[2]
	var old = o.get(name)
	var nv = _parse(o, name, a[3])
	if nv == null and str(a[3]).begins_with("res://"):
		return _err("Could not load " + str(a[3]).get_file())
	if typeof(nv) == TYPE_NIL and a[3] != "" and typeof(old) != TYPE_OBJECT:
		return _err("Could not read that value")
	if nv is PackedScene and scene_path != "" and (nv.resource_path == scene_path or _scene_uses(nv.resource_path, scene_path, 0)):
		return _err("A scene cannot hold itself (it would never finish loading). To restart, call get_tree().reload_current_scene() instead")
	o.set(name, nv)
	_record_prop(o, name, old, o.get(name), false, _in_res_file(a))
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
	_record_prop(o, a[2], old, r, false, _in_res_file(a))
	return _ok()

var audio_preview: AudioStreamPlayer

func _hear(stream: AudioStream) -> Dictionary:
	if audio_preview == null:
		audio_preview = AudioStreamPlayer.new()
		audio_preview.process_mode = Node.PROCESS_MODE_ALWAYS
		root.add_child(audio_preview)
	audio_preview.stream = stream
	audio_preview.play()
	return _ok({"length": stream.get_length()})

func _api_audio_preview(a):
	if audio_preview != null:
		audio_preview.stop()
	if str(a[0]) == "":
		return _ok()
	var stream = load(str(a[0])) if str(a[0]).begins_with("res://") else null
	if not (stream is AudioStream):
		return _err("Save the sound as a file first, then it can be heard here")
	return _hear(stream)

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

# a[0] is a resource property's hint string: one class, or since Godot 4.8 often every class it takes ("BoxMesh,...,Mesh").
func _api_resclasses(a):
	var found := {}
	for base in str(a[0]).split(",", false):
		if not ClassDB.class_exists(base):
			continue
		if ClassDB.can_instantiate(base):
			found[base] = true
		for c in ClassDB.get_inheriters_from_class(base):
			if ClassDB.can_instantiate(c):
				found[c] = true
	var out := found.keys()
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

var loading := false

func _api_curve(a):
	# [sel, sub, op, idx, x, y]
	var o = _target([a[0], a[1]])
	if not (o is Curve):
		return _err("Not a Curve")
	var op: String = str(a[2])
	var before := _state(o)
	if op == "set":
		var i: int = o.set_point_offset(int(a[3]), float(a[4]))
		o.set_point_value(i, float(a[5]))
	elif op == "add":
		o.add_point(Vector2(float(a[4]), float(a[5])))
	elif op == "del":
		o.remove_point(int(a[3]))
	_record_state("curve", o, before, op != "set", _in_res_file(a))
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
	var before := _state(o)
	if op == "move":
		o.set_offset(int(a[3]), clampf(float(a[4]), 0.0, 1.0))
	elif op == "add":
		var off: float = float(a[4])
		o.add_point(off, o.sample(off))
	elif op == "del":
		if o.get_point_count() > 1:
			o.remove_point(int(a[3]))
	elif op == "flip":
		var offsets := PackedFloat32Array()
		var colors := PackedColorArray()
		for i in range(o.get_point_count() - 1, -1, -1):
			offsets.append(1.0 - o.get_offset(i))
			colors.append(o.get_color(i))
		o.offsets = offsets
		o.colors = colors
	elif op == "color":
		var c: Array = a[5]
		o.set_color(int(a[3]), Color(float(c[0]), float(c[1]), float(c[2]), float(c[3])))
	_record_state("gradient", o, before, not (op in ["move", "color"]), _in_res_file(a))
	var stops: Array = []
	for i in o.get_point_count():
		var col: Color = o.get_color(i)
		stops.append({"o": o.get_offset(i), "c": [col.r, col.g, col.b, col.a]})
	var line: Array = []
	for i in 48:
		var s: Color = o.sample(float(i) / 47.0)
		line.append([s.r, s.g, s.b, s.a])
	return _ok({"stops": stops, "line": line})

const MAT_PROPS: Array = ["albedo_color", "albedo_texture", "metallic", "roughness", "emission_enabled", "emission", "emission_energy_multiplier", "transparency", "cull_mode", "shading_mode", "normal_texture", "roughness_texture", "metallic_texture", "emission_texture", "ao_texture", "heightmap_texture"]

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
	var called: String = ""
	if m != null:
		called = m.resource_name if m.resource_name != "" else m.resource_path.get_file().get_basename() if not "::" in m.resource_path else ""
	return _ok({"has": m != null, "name": called, "std": m is BaseMaterial3D, "kind": m.get_class() if m != null else "", "props": out})

func _api_material_set(a):
	var n = _node(a[0])
	if not (n is GeometryInstance3D):
		return _err("Pick a 3D part with a surface")
	var m = _mat_target(n)
	if not (m is BaseMaterial3D):
		var fresh: StandardMaterial3D = StandardMaterial3D.new()
		_record_prop(n, "material_override", n.material_override, fresh, true)
		n.material_override = fresh
		m = fresh
	var name: String = str(a[1])
	var old = m.get(name)
	var nv = _parse(m, name, str(a[2]))
	if typeof(nv) == TYPE_NIL and str(a[2]) != "" and typeof(old) != TYPE_OBJECT:
		return _err("Could not read that value")
	m.set(name, nv)
	_record_prop(m, name, old, m.get(name))
	return _ok()

const ANCHOR_PROPS: Array = ["anchor_left", "anchor_top", "anchor_right", "anchor_bottom", "offset_left", "offset_top", "offset_right", "offset_bottom"]
# Setting a preset writes the anchors and offsets, so these come after it both on the way back and on the way forward.
# It also turns layout_mode to anchors, so an undo (last to first) puts the mode back after the preset.
const LAYOUT_PROPS: Array = ANCHOR_PROPS + ["layout_mode", "anchors_preset"] + ANCHOR_PROPS

# What an undo step keeps of where a screen part stands: `old` holds the values before.
func _layout_entries(n: Control, old: Dictionary) -> Array:
	return LAYOUT_PROPS.map(func(pn): return {"k": "prop", "obj": n, "name": pn, "old": old[pn], "new": n.get(pn), "nomerge": true})

# a = [path, preset, keep its size, distance from the edge]
func _api_anchors(a):
	var n = _node(a[0])
	if not (n is Control):
		return _err("Not a screen part")
	var old: Dictionary = {}
	for pn in LAYOUT_PROPS:
		old[pn] = n.get(pn)
	# Like Godot's editor: a preset switches the part to anchors layout (1), or Godot ignores and hides the anchors.
	if int(n.get("layout_mode")) != 1:
		n.set("layout_mode", 1)
	n.set("anchors_preset", int(a[1]))
	var keep: bool = a.size() > 2 and bool(a[2])
	n.set_anchors_and_offsets_preset(int(a[1]), Control.PRESET_MODE_KEEP_SIZE if keep else Control.PRESET_MODE_MINSIZE, int(a[3]) if a.size() > 3 else 0)
	_record({"k": "multi", "entries": _layout_entries(n, old)})
	return _ok()

var res_clip: Resource
var edit_res: Resource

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
	_record_prop(o, a[2], old, r, true, _in_res_file(a))
	return _ok()

func _api_res_unique(a):
	var o := _slot(a)
	if o == null:
		return _err("Nothing in that slot")
	var old: Resource = o.get(a[2])
	var r: Resource = old.duplicate()
	o.set(a[2], r)
	_record_prop(o, a[2], old, r, true, _in_res_file(a))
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
