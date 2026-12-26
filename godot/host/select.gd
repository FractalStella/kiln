extends "scene.gd"

var lines_dirty: bool = true

func _api_select(a):
	sel_paths = a[0] if a[0] is Array else [a[0]]
	return _ok()

# The corners, in the scene, of every selected 2D node but the main one: its box is drawn with the handles.
func _other_boxes(main: Node) -> Array:
	var out := []
	for path in sel_paths:
		var n = _node(str(path))
		if n == main or not (n is CanvasItem) or not n.is_visible_in_tree():
			continue
		var in_scene: Transform2D = view.canvas_transform.affine_inverse() * n.get_global_transform_with_canvas()
		var box := _local_rect(n)
		var corners := []
		for corner in [box.position, Vector2(box.end.x, box.position.y), box.end, Vector2(box.position.x, box.end.y)]:
			var at: Vector2 = in_scene * corner
			corners.append([at.x, at.y])
		out.append(corners)
	return out

func _api_info(a):
	var n = _node(a[0])
	if n == null:
		return _ok({"k": ""})
	if n is CanvasItem:
		var t: Transform2D = n.get_global_transform_with_canvas()
		var r := _local_rect(n)
		var wt: Transform2D = view.canvas_transform.affine_inverse() * t
		return _ok({"k": "2d", "gt": [t.x.x, t.x.y, t.y.x, t.y.y, t.origin.x, t.origin.y], "gw": [wt.x.x, wt.x.y, wt.y.x, wt.y.y, wt.origin.x, wt.origin.y], "r": [r.position.x, r.position.y, r.size.x, r.size.y], "ctl": n is Control, "others": _other_boxes(n)})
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
		var at := Vector2(sx, sy)
		var best := ""
		var pt_best := ""
		var bd := 1e20
		for n in nodes:
			if not (n is Node3D) or (n != scene and n.owner != scene) or not n.is_visible_in_tree() or _is_locked(n):
				continue
			if n is VisualInstance3D and not (n is Light3D):
				var d := _ray_dist(n, at)
				if d >= 0.0 and d < bd:
					bd = d
					best = _path(n)
			elif n != scene and _near_point(n, at):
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
		if _hit2d(n, p, 14.0 / zoom):
			found = _path(n)
	return {"path": _grouped(found)}

func _ray_dist(n: VisualInstance3D, at: Vector2) -> float:
	var ro := cam3.project_ray_origin(at)
	var inv: Transform3D = n.global_transform.affine_inverse()
	var hit = n.get_aabb().intersects_ray(inv * ro, inv.basis * cam3.project_ray_normal(at))
	return -1.0 if hit == null else ro.distance_to(n.global_transform * hit)

func _near_point(n: Node3D, at: Vector2) -> bool:
	return not cam3.is_position_behind(n.global_position) and cam3.unproject_position(n.global_position).distance_to(at) < 14.0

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
			var hit: bool = _ray_dist(n, at) >= 0.0 if n is VisualInstance3D and not (n is Light3D) else _near_point(n, at)
			if hit:
				found.append(_path(n))
		elif flat and n is CanvasItem and n.is_visible_in_tree():
			if _hit2d(n, view.canvas_transform.affine_inverse() * at, 14.0 / float(cam2["zoom"])):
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
	kiln_tools.forget_surfaces()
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
	return _ok()

func _api_xend(_a):
	var entries := []
	for e in xlist:
		var n = e["node"]
		var st: Dictionary = e["state"]
		if n is Node3D:
			if n.transform != st["t"]:
				entries.append({"k": "prop", "obj": n, "name": "transform", "old": st["t"], "new": n.transform, "nomerge": true})
		else:
			for k in ["position", "rotation", "scale", "size"]:
				if st.has(k) and n.get(k) != st[k]:
					entries.append({"k": "prop", "obj": n, "name": k, "old": st[k], "new": n.get(k), "nomerge": true})
	if entries.size() == 1:
		_record(entries[0])
	elif entries.size() > 1:
		_record({"k": "multi", "entries": entries, "label": "Move " + str(xlist.size()) + " parts"})
	xlist = []
	return _ok()

func _api_xdrag(a):
	if xlist.is_empty():
		return _err("No drag")
	if str(a[0]) == "surface":
		if cam3 == null or not (xlist[0]["node"] is Node3D):
			return _err("Surface snap works on 3D nodes")
		var at := Vector2(a[1], a[2])
		var moving := []
		for e in xlist:
			moving.append(e["node"])
		var hit = kiln_tools.surface_hit(scene, cam3.project_ray_origin(at), cam3.project_ray_normal(at), moving)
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

# A node with a scale of 0 cannot be scaled back, picked or drawn.
const LEAST_SCALE := 0.001

func _snap_scale(v: float, step: float) -> float:
	var out := _snapf(v, step)
	return out if absf(out) >= LEAST_SCALE else (-LEAST_SCALE if v < 0.0 else LEAST_SCALE)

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
			var f := maxf(_snapf(float(a[2]), float(xsnap["scale"])), LEAST_SCALE)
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
		n.scale = Vector2(_snap_scale(r.x, ss), _snap_scale(r.y, ss))

func _snap_rect(n: CanvasItem) -> Rect2:
	return n.get_global_transform() * _local_rect(n)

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
			if n.is_visible_in_tree() and not cam3.is_position_behind(n.global_position) and r.has_point(cam3.unproject_position(n.global_position)):
				out.append(_path(n))
		elif n is CanvasItem and n.is_visible_in_tree():
			var inv: Transform2D = view.canvas_transform
			var sp: Vector2 = inv * n.get_global_transform().origin if not (n is Control) else inv * n.get_global_rect().get_center()
			if r.has_point(sp):
				out.append(_path(n))
	return _ok({"paths": out})

var handle_old = null

# Which way a path runs at a point, in its own space.
func _curve_forward(curve: Curve3D, i: int) -> Vector3:
	var from: Vector3 = curve.get_point_position(maxi(i - 1, 0))
	var to: Vector3 = curve.get_point_position(mini(i + 1, curve.point_count - 1))
	return from.direction_to(to) if not from.is_equal_approx(to) else Vector3.FORWARD

# Where a curve handle stands: a handle that is not pulled out yet stands a quarter of the way to its neighbour.
func _curve_handle(curve: Curve3D, i: int, out_side: bool) -> Vector3:
	var pulled: Vector3 = curve.get_point_out(i) if out_side else curve.get_point_in(i)
	if not pulled.is_zero_approx():
		return pulled
	var other: int = clampi(i + (1 if out_side else -1), 0, curve.point_count - 1)
	return (curve.get_point_position(other) - curve.get_point_position(i)) * 0.25

func _tilt_up(forward: Vector3) -> Vector3:
	var up := Vector3.UP - forward * forward.dot(Vector3.UP)
	return up.normalized() if up.length() > 0.001 else Vector3.RIGHT

const TILT_REACH := 0.12

# `mode`: "curve" and "tilt" show those handles of a path instead of its points.
func _handle_list(n: Node, mode := "") -> Array:
	var out := []
	if n is Path3D and n.curve != null:
		for i in n.curve.point_count:
			var point: Vector3 = n.curve.get_point_position(i)
			if mode == "curve":
				if i > 0:
					out.append({"id": "in:" + str(i), "at": n.global_transform * (point + _curve_handle(n.curve, i, false)), "from": n.global_transform * point, "tip": "Curve before point " + str(i + 1)})
				if i < n.curve.point_count - 1:
					out.append({"id": "out:" + str(i), "at": n.global_transform * (point + _curve_handle(n.curve, i, true)), "from": n.global_transform * point, "tip": "Curve after point " + str(i + 1)})
			elif mode == "tilt":
				var forward := _curve_forward(n.curve, i)
				var arm: Vector3 = _tilt_up(forward).rotated(forward, n.curve.get_point_tilt(i))
				var here: Vector3 = n.global_transform * point
				var reach: float = cam3.global_position.distance_to(here) * TILT_REACH
				out.append({"id": "tilt:" + str(i), "at": here + (n.global_basis * arm).normalized() * reach, "from": here, "tip": "Tilt of point " + str(i + 1)})
			else:
				out.append({"id": "point:" + str(i), "at": n.global_transform * point, "tip": "Point " + str(i + 1)})
	if n is NavigationObstacle3D:
		for i in n.vertices.size():
			out.append({"id": "point:" + str(i), "at": n.global_transform * n.vertices[i], "tip": "Point " + str(i + 1)})
	if n is AudioStreamPlayer3D:
		var heard: float = n.max_distance if n.max_distance > 0.0 else n.unit_size
		out.append({"id": "heard", "at": n.global_transform * Vector3(heard, 0, 0), "tip": "How far it is heard"})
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
	for handle in _handle_list(n, str(a[1]) if a.size() > 1 else ""):
		var world: Vector3 = handle["at"]
		if not cam3.is_position_behind(world):
			var screen: Vector2 = cam3.unproject_position(world)
			var shown := {"id": handle["id"], "tip": handle["tip"], "x": screen.x, "y": screen.y, "w": [world.x, world.y, world.z]}
			if handle.has("from") and not cam3.is_position_behind(handle["from"]):
				var root_at: Vector2 = cam3.unproject_position(handle["from"])
				shown["fx"] = root_at.x
				shown["fy"] = root_at.y
			out.append(shown)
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
		var point: int = int(which.get_slice(":", 1))
		handle_old = {"key": "point", "value": target.get_point_position(point), "in": target.get_point_in(point), "out": target.get_point_out(point), "tilt": target.get_point_tilt(point)}
	elif target is NavigationObstacle3D:
		handle_old = {"key": "vertices", "value": target.vertices}
	elif target is AudioStreamPlayer3D:
		handle_old = {"key": "max_distance", "value": target.max_distance}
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
	elif target is NavigationObstacle3D:
		var corner: int = int(which.get_slice(":", 1))
		var points: PackedVector3Array = target.vertices
		if corner >= points.size():
			return _err("No handle")
		var ground = Plane(Vector3.UP, base * points[corner]).intersects_ray(cam3.project_ray_origin(at), cam3.project_ray_normal(at))
		if ground != null:
			points[corner] = base.affine_inverse() * ground
			target.vertices = points
	elif target is Curve3D and which.begins_with("tilt:"):
		var index: int = int(which.get_slice(":", 1))
		var forward := _curve_forward(target, index)
		var middle: Vector3 = base * target.get_point_position(index)
		var hit = Plane((base.basis * forward).normalized(), middle).intersects_ray(cam3.project_ray_origin(at), cam3.project_ray_normal(at))
		if hit == null:
			# Seen from the side the plane is only a line: the ray from below or behind misses it.
			return _ok()
		var arm: Vector3 = base.basis.inverse() * (hit - middle)
		if arm.length() > 0.0001:
			var turned: float = _tilt_up(forward).signed_angle_to(arm, forward)
			target.set_point_tilt(index, deg_to_rad(_snapf(rad_to_deg(turned), float(xsnap["rot"]) if bool(xsnap["on"]) else 0.0)))
	elif target is Curve3D and (which.begins_with("in:") or which.begins_with("out:")):
		var index: int = int(which.get_slice(":", 1))
		var out_side: bool = which.begins_with("out:")
		var point: Vector3 = target.get_point_position(index)
		var now: Vector3 = base * (point + _curve_handle(target, index, out_side))
		var hit = Plane(cam3.global_transform.basis.z.normalized(), now).intersects_ray(cam3.project_ray_origin(at), cam3.project_ray_normal(at))
		if hit != null:
			var pulled: Vector3 = base.affine_inverse() * hit - point
			# a[4] and a[5]: the other handle keeps the opposite direction, and the same length.
			var other: Vector3 = target.get_point_in(index) if out_side else target.get_point_out(index)
			if a.size() > 4 and bool(a[4]):
				other = -pulled.normalized() * (pulled.length() if bool(a[5]) or other.is_zero_approx() else other.length())
			elif a.size() > 5 and bool(a[5]) and not other.is_zero_approx():
				other = other.normalized() * pulled.length()
			target.set_point_out(index, pulled if out_side else other)
			target.set_point_in(index, other if out_side else pulled)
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
		elif which == "heard":
			target.max_distance = length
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
		_record_call("bone pose", target, "set_bone_pose_rotation", [bone, handle_old["value"]], "set_bone_pose_rotation", [bone, target.get_bone_pose_rotation(bone)])
	elif target is Curve3D and not which.begins_with("point:"):
		var index: int = int(which.get_slice(":", 1))
		var entries := []
		for part in ["in", "out", "tilt"]:
			entries.append({"k": "call", "obj": target, "label": "path point", "old_method": "set_point_" + part, "old_args": [index, handle_old[part]], "new_method": "set_point_" + part, "new_args": [index, target.call("get_point_" + part, index)]})
		_record({"k": "multi", "entries": entries})
	elif target is Curve3D:
		var index: int = int(which.get_slice(":", 1))
		_record_call("path point", target, "set_point_position", [index, handle_old["value"]], "set_point_position", [index, target.get_point_position(index)])
	else:
		_record_prop(target, handle_old["key"], handle_old["value"], target.get(handle_old["key"]), true)
	handle_old = null
	return _ok()

# The same for the outline of an obstacle, whose points lie on the floor.
func _obstacle_point(n: NavigationObstacle3D, a) -> Dictionary:
	var old: PackedVector3Array = n.vertices
	var points: PackedVector3Array = old.duplicate()
	if str(a[1]) == "remove":
		if int(a[2]) < 0 or int(a[2]) >= points.size():
			return _err("No such point")
		points.remove_at(int(a[2]))
	else:
		var at := Vector2(a[2], a[3])
		var hit = Plane(Vector3.UP, n.global_position).intersects_ray(cam3.project_ray_origin(at), cam3.project_ray_normal(at))
		if hit == null:
			return _err("Click on the floor of the obstacle")
		points.append(n.global_transform.affine_inverse() * hit)
	n.vertices = points
	_record_prop(n, "vertices", old, points, true)
	lines_dirty = true
	return _ok()

func _api_path_point(a):
	var n = _node(a[0])
	if n is NavigationObstacle3D and cam3 != null:
		return _obstacle_point(n, a)
	if not (n is Path3D) or cam3 == null:
		return _err("Pick a path")
	if n.curve == null:
		n.curve = Curve3D.new()
	var curve: Curve3D = n.curve
	if str(a[1]) == "remove":
		var index: int = int(a[2])
		if index < 0 or index >= curve.point_count:
			return _err("No such point")
		var before := _state(curve)
		curve.remove_point(index)
		_record_state("path point", curve, before, true)
	else:
		var at := Vector2(a[2], a[3])
		var level: float = n.global_position.y if curve.point_count == 0 else (n.global_transform * curve.get_point_position(curve.point_count - 1)).y
		var hit = Plane(Vector3.UP, level).intersects_ray(cam3.project_ray_origin(at), cam3.project_ray_normal(at))
		if hit == null:
			return _err("Click on the floor of the path")
		var local: Vector3 = n.global_transform.affine_inverse() * hit
		var count: int = curve.point_count
		curve.add_point(local)
		_record_call("path point", curve, "remove_point", [count], "add_point", [local, Vector3.ZERO, Vector3.ZERO, count])
	lines_dirty = true
	return _ok()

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
