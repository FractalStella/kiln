extends "select.gd"

func _api_tree(_a):
	if scene == null:
		return _ok({"tree": null})
	return _ok({"tree": kiln_tools.tree(scene), "path": scene_path})

func _node_label(n: Node) -> String:
	if scene == null:
		return str(n.name)
	if n == scene:
		return "."
	if scene.is_ancestor_of(n):
		return str(scene.get_path_to(n))
	return "[" + n.get_class() + "]"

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
	return _adopt(parent, made)

func _api_add(a):
	var parent = _node(a[0])
	if parent == null:
		return _err(_no_parent())
	if not ClassDB.class_exists(a[1]) or not ClassDB.can_instantiate(a[1]):
		return _err("Unknown node type " + str(a[1]))
	var n: Node = ClassDB.instantiate(a[1])
	n.name = a[2] if a[2] != "" else a[1]
	_default_resources(n)
	_least_size(n)
	var reply := _adopt(parent, n)
	reply["live"] = ["add", [_path(parent), a[1], str(n.name)]]
	return reply

# a = [parent, file, position ("" or none: where it comes in)]
func _api_instance(a):
	var parent = _node(a[0])
	if parent == null:
		return _err(_no_parent())
	var ps = load(a[1])
	var at: String = str(a[2]) if a.size() > 2 else ""
	# An .obj is only a mesh to the engine.
	if ps is Mesh:
		var part := MeshInstance3D.new()
		part.mesh = ps
		part.name = str(a[1]).get_file().get_basename()
		var placed := _adopt_at(parent, part, at)
		placed["live"] = [["add", [_path(parent), "MeshInstance3D", str(part.name)]], ["set", [_path(part), [], "mesh", a[1]]]] + _live_place(part, at)
		return placed
	if not (ps is PackedScene):
		return _err(_not_loaded(str(a[1])))
	if scene_path != "" and (str(a[1]) == scene_path or _scene_uses(str(a[1]), scene_path, 0)):
		return _err(str(a[1]).get_file() + " already contains this scene, so it cannot go inside it (that would loop forever)")
	var n: Node = _edit_instantiate(ps)
	var reply := _adopt_at(parent, n, at)
	reply["live"] = [["instance", [_path(parent), a[1], str(n.name)]]] + _live_place(n, at)
	return reply

# The place a new node was put in, for `live`.
func _live_place(n: Node, at: String) -> Array:
	return [["set", [_path(n), [], "position", at]]] if at != "" and "position" in n else []

# "" when a node can be deleted, else why not.
func _stays(n) -> String:
	return "Cannot delete the scene root" if n == scene else _fixed(n)

func _api_can_delete(a):
	var n = _node(a[0])
	var why := _stays(n) if n != null else "No node"
	return _ok() if why == "" else _err(why)

# `live` in a reply: what a running game does too (host/live_sync.rs), once it happened here. One change, or a list of them.
func _api_delete(a):
	var n = _node(a[0])
	# The key pressed twice: the first press did it.
	if n == null:
		return _ok()
	var why := _stays(n)
	if why != "":
		return _err(why)
	var path := _path(n)
	_record(_rm(n))
	return _ok({"live": ["delete", [path]]})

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
	var why := _fixed(n)
	if why != "":
		return _err(why)
	if n != scene and n.get_parent().get_node_or_null(NodePath(wanted)) != null:
		return _err("Another node here is already called " + wanted)
	a[1] = wanted
	var path := _path(n)
	var snap := _path_snapshot()
	var made := records_made
	n.name = a[1]
	_record_prop(n, "name", old, str(n.name), true)
	_paths_follow(made, snap)
	return _ok({"path": _path(n)} if n == scene else _moved(n, path))

func _api_dup(a):
	var n = _node(a[0])
	if n == null or n == scene:
		return _err("Cannot duplicate this")
	var d := _place_copy(n, _own_paths(n), n.get_parent())
	# The order decides what is drawn on top, and the place in a row or column.
	n.get_parent().move_child(d, n.get_index() + 1)
	_unshare_resources(d)
	_record(_added(d))
	return _ok({"path": _path(d), "live": ["dup", [_path(n), str(d.name), d.get_index()]]})

func _api_reparent(a):
	var n = _node(a[0])
	var np = _node(a[1])
	if n == null or np == null or n == scene or np == n or n.is_ancestor_of(np):
		return _err("Cannot move it there")
	var why := _fixed(n)
	if why != "":
		return _err(why)
	return _reparent(n, np, int(a[2]) if a.size() > 2 else -1)

# The reply of a node that is elsewhere now, or has another name.
func _moved(n: Node, from: String) -> Dictionary:
	return {"path": _path(n), "live": ["reparent", [from, _path(n.get_parent()), n.get_index(), str(n.name)]]}

func _reparent(n: Node, to: Node, at := -1, stay := false) -> Dictionary:
	var from := _path(n)
	var snap := _path_snapshot()
	var made := records_made
	_put_under(n, to, at, stay)
	_paths_follow(made, snap)
	_one_step(made, "Move " + str(n.name))
	return _ok(_moved(n, from))

func _api_drop_into(a):
	var n = _node(a[0])
	if n == null or n == scene:
		return _err("Pick a node below the root")
	var why := _fixed(n)
	if why != "":
		return _err(why)
	var hit: String = _api_pick([a[1], a[2], a[0]])["path"]
	var target = _node(hit) if hit != "" else scene
	if target == null or target == n.get_parent():
		return _ok({"path": _path(n), "same": true})
	return _reparent(n, target, -1, true)

func _api_nudge(a):
	var n = _node(a[0])
	if n == null or n == scene:
		return _err("No node")
	var why := _fixed(n)
	if why != "":
		return _err(why)
	var p := n.get_parent()
	var old := n.get_index()
	var to := clampi(old + int(a[1]), 0, p.get_child_count() - 1)
	if to == old:
		return _ok({"path": _path(n)})
	p.move_child(n, to)
	_record({"k": "reparent", "node": n, "old_parent": p, "old_idx": old, "new_parent": p, "new_idx": n.get_index()})
	return _ok({"path": _path(n)})

func _api_move(a):
	var n = _node(a[0])
	if n == null or n == scene:
		return _err("No node")
	var why := _fixed(n)
	if why != "":
		return _err(why)
	var p := n.get_parent()
	var old := n.get_index()
	p.move_child(n, clampi(int(a[1]), 0, p.get_child_count() - 1))
	_record({"k": "reparent", "node": n, "old_parent": p, "old_idx": old, "new_parent": p, "new_idx": n.get_index()})
	return _ok({"path": _path(n)})

var clip := []

func _api_copy(a):
	var nodes: Array = a[0].map(_node).filter(func(n): return n != null and n != scene)
	if nodes.is_empty():
		return _ok({"count": 0})
	for c in clip:
		c["node"].free()
	clip = nodes.map(func(n): return {"node": _edit_duplicate(n), "own": _own_paths(n)})
	return _ok({"count": clip.size()})

func _api_paste(a):
	var parent = _node(a[0])
	if parent == null:
		return _err(_no_parent())
	if clip.is_empty():
		return _err("Nothing copied")
	var out := []
	var made := records_made
	for c in clip:
		var d := _place_copy(c["node"], c["own"], parent)
		_unshare_resources(d)
		_record(_added(d))
		out.append(_path(d))
	_one_step(made, "Paste (" + str(clip.size()) + " nodes)")
	return _ok({"paths": out})

func _api_group(a):
	var first = _node(a[0][0])
	if first == null or first == scene:
		return _err("Pick nodes first")
	var why := _fixed_any(a[0].map(_node))
	if why != "":
		return _err(why)
	var snap := _path_snapshot()
	var made := records_made
	var par: Node = first.get_parent()
	var cls := "Node3D" if first is Node3D else ("Node2D" if first is Node2D else ("Control" if first is Control else "Node"))
	var g: Node = ClassDB.instantiate(cls)
	g.name = "Group"
	par.add_child(g, true)
	par.move_child(g, first.get_index())
	g.owner = scene
	_record(_added(g))
	for pth in a[0]:
		var n = _node(pth)
		if n == null or n == scene or n == g or n.is_ancestor_of(g):
			continue
		_put_under(n, g)
	_paths_follow(made, snap)
	_one_step(made, "Group")
	return _ok({"path": _path(g)})

func _api_ungroup(a):
	var g = _node(a[0])
	if g == null or g == scene:
		return _err("Pick a group inside the scene")
	var why := _fixed(g)
	if why != "":
		return _err(why)
	var snap := _path_snapshot()
	var made := records_made
	var par: Node = g.get_parent()
	var idx := g.get_index()
	var kids := g.get_children()
	for k in kids:
		var same_kind: bool = (g is Node2D and par is Node2D) or (g is Node3D and par is Node3D)
		_put_under(k, par, idx, same_kind)
		idx += 1
	_record(_rm(g))
	_paths_follow(made, snap)
	_one_step(made, "Ungroup")
	return _ok()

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
	return _ok({"scene_groups": _scene_members()})

func _api_add_image(a):
	var parent = _node(a[0])
	if parent == null:
		return _err(_no_parent())
	var tex = load(a[1])
	if not (tex is Texture2D):
		return _err(_not_loaded(str(a[1])))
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
	return _adopt_at(parent, n, str(a[2]) if a.size() > 2 else "")

func _api_add_sound(a):
	var parent = _node(a[0])
	if parent == null:
		return _err(_no_parent())
	var stream = load(a[1])
	if not (stream is AudioStream):
		return _err(_not_loaded(str(a[1])))
	var n := AudioStreamPlayer.new()
	n.stream = stream
	n.name = str(a[1]).get_file().get_basename()
	return _adopt(parent, n)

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
		_record_prop(n, "transform", old, n.transform)
		moved += 1
	return _ok({"moved": moved})

# Tiles and backgrounds that scroll count from the corner of the level; anywhere else they line up with nothing.
func _starts_at_zero(n: Node) -> bool:
	return n is TileMapLayer or n is Parallax2D

func _place_new(n: Node):
	if _starts_at_zero(n):
		return
	if n is Node3D and cam3 != null and scene is Node3D:
		n.global_position = Vector3(snappedf(cam3s["tx"], 0.5), snappedf(cam3s["ty"], 0.5), snappedf(cam3s["tz"], 0.5))
	elif n is Node2D:
		var centre: Vector2 = view.global_canvas_transform.affine_inverse() * (Vector2(size) * 0.5)
		n.global_position = centre.snapped(Vector2(8, 8))

# A screen node that needs no room of its own (a colour block, a panel) would come in at 0x0: nothing to see or drag.
const NEW_CONTROL_SIZE := 40.0
const TOO_SMALL := 4.0

func _least_size(n: Node):
	if not n is Control:
		return
	var least: Vector2 = n.get_combined_minimum_size().max(n.size)
	n.size = Vector2(NEW_CONTROL_SIZE if least.x < TOO_SMALL else least.x, NEW_CONTROL_SIZE if least.y < TOO_SMALL else least.y)

func _api_add_kind(a):
	var parent = _node(a[0])
	if parent == null:
		return _err(_no_parent())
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
	_least_size(n)
	parent.add_child(n, true)
	n.owner = scene
	if a.size() > 4 and str(a[4]) != "" and "position" in n and not _starts_at_zero(n):
		n.set("position", str_to_var(str(a[4])))
	else:
		_place_new(n)
	_record(_added(n))
	return _ok({"path": _path(n)})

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

func _api_meta(a):
	var n = _node(a[0])
	if n == null:
		return _err("Gone")
	n.set_meta(str(a[1]), a[2])
	dirty = true
	return _ok()
