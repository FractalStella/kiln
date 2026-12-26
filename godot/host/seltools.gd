extends "build3d.gd"

# The calls behind the tools for the selection (src/modules/forge/tabs/forge/stage/pick_tools.rs). Each one is one undo step.

# The steps of `each` in the history, where the call's own name does not say it.
const EACH_SAYS := {"dup": "Duplicate", "poly_uv": "Change UV", "poly_bones": "Change bone weights", "bone_pose": "Change bone pose"}

func _each_says(method: String, rest: Array) -> String:
	match method:
		"set":
			return "Set " + str(rest[1]).replace("_", " ")
		"set_plain":
			return "Set " + str(rest[0].keys()[0]).replace("_", " ")
		"lock":
			return "Lock" if rest[0] else "Unlock"
	return EACH_SAYS.get(method, method.replace("_", " ").capitalize())

# a = [method, paths, the arguments after the path]: one call for every selected node, as one undo step.
func _api_each(a):
	var made := records_made
	var reply := _ok()
	var failed := ""
	var live := []
	var picked := []
	var done := 0
	for path in a[1]:
		var one: Dictionary = call("_api_" + str(a[0]), [path] + a[2])
		if one.has("live"):
			live.append(one["live"])
		if one.get("ok", false):
			reply = one
			done += 1
			if one.has("path"):
				picked.append(one["path"])
		else:
			failed = str(one.get("err", ""))
	_one_step(made, _each_says(str(a[0]), a[2]) + " (" + str(done) + " nodes)")
	# A new node is selected after a call; of several, all of them.
	if a[1].size() > 1:
		reply.erase("path")
		if picked.size() == a[1].size():
			reply["picked"] = picked
	# The steps are counted again, now that they are one.
	reply.merge(_ok(), true)
	if failed != "":
		reply = _err(failed)
	# What a running game does too, in the order it happened.
	reply["live"] = live
	return reply

func _prop_entry(target: Object, prop: String, now) -> Dictionary:
	var old = target.get(prop)
	target.set(prop, now)
	return {"k": "prop", "obj": target, "name": prop, "old": old, "new": target.get(prop), "nomerge": true}

# a = [path, {property: value}]
func _api_set_plain(a):
	var n = _node(a[0])
	if n == null:
		return _err("Nothing selected")
	var entries := []
	for prop in a[1]:
		if not (prop in n):
			return _err("This node has no " + str(prop).replace("_", " "))
		var value = a[1][prop]
		if value is Array:
			value = Rect2(value[0], value[1], value[2], value[3])
		entries.append(_prop_entry(n, prop, type_convert(value, typeof(n.get(prop)))))
	_record({"k": "multi", "entries": entries})
	return _ok()

# ---- Colliders

# The box of everything seen under `under`, in the space of `into`.
func _seen_box(under: Node, into: Node3D) -> AABB:
	var box := AABB()
	var nodes := [under]
	_desc(under, nodes)
	for o in nodes:
		if not (o is GeometryInstance3D) or o.get_aabb().size == Vector3.ZERO:
			continue
		var here: AABB = into.global_transform.affine_inverse() * o.global_transform * o.get_aabb()
		box = here if box.size == Vector3.ZERO else box.merge(here)
	return box

# An animated sprite does not tell its own size.
func _frame_rect(n: AnimatedSprite2D) -> Rect2:
	var frames := n.sprite_frames
	if frames == null or not frames.has_animation(n.animation) or n.frame >= frames.get_frame_count(n.animation):
		return Rect2()
	var picture := frames.get_frame_texture(n.animation, n.frame)
	if picture == null:
		return Rect2()
	return Rect2(n.offset - (picture.get_size() * 0.5 if n.centered else Vector2.ZERO), picture.get_size())

func _seen_rect(under: Node, into: Node2D) -> Rect2:
	var rect := Rect2()
	var nodes := [under]
	_desc(under, nodes)
	for o in nodes:
		var own := Rect2()
		if o is Control:
			own.size = o.size
		elif o is AnimatedSprite2D:
			own = _frame_rect(o)
		elif o is CanvasItem and not (o is CollisionShape2D) and o.has_method("get_rect"):
			own = o.get_rect()
		if own.size == Vector2.ZERO:
			continue
		var here: Rect2 = into.get_global_transform().affine_inverse() * o.get_global_transform() * own
		rect = here if rect.size == Vector2.ZERO else rect.merge(here)
	return rect

func _shape3(kind: String, size: Vector3) -> Shape3D:
	var wide: float = maxf(maxf(size.x, size.z) * 0.5, 0.01)
	match kind:
		"box":
			var box := BoxShape3D.new()
			box.size = size.max(Vector3.ONE * 0.01)
			return box
		"sphere":
			var sphere := SphereShape3D.new()
			sphere.radius = maxf(wide, size.y * 0.5)
			return sphere
		"capsule":
			var capsule := CapsuleShape3D.new()
			capsule.height = maxf(size.y, wide * 2.0)
			capsule.radius = wide
			return capsule
		"cylinder":
			var cylinder := CylinderShape3D.new()
			cylinder.height = maxf(size.y, 0.01)
			cylinder.radius = wide
			return cylinder
	return null

func _shape2(kind: String, size: Vector2) -> Shape2D:
	match kind:
		"box":
			var box := RectangleShape2D.new()
			box.size = size.max(Vector2.ONE)
			return box
		"sphere":
			var circle := CircleShape2D.new()
			circle.radius = maxf(maxf(size.x, size.y) * 0.5, 1.0)
			return circle
		"capsule":
			var capsule := CapsuleShape2D.new()
			capsule.height = maxf(size.y, size.x)
			capsule.radius = maxf(size.x * 0.5, 1.0)
			return capsule
	return null

# The convex pieces of a mesh. Only the node can cut one up, and it puts them in a body under itself.
func _convex_pieces(n: MeshInstance3D) -> Array:
	var before := n.get_children()
	n.create_multiple_convex_collisions(MeshConvexDecompositionSettings.new())
	var shapes := []
	for body in n.get_children():
		if body in before:
			continue
		for c in body.get_children():
			if c is CollisionShape3D:
				shapes.append(c.shape)
		n.remove_child(body)
		body.free()
	return shapes

# a = [mesh, shape, in a new static body]. The shape is one of exact, convex, simple, several, box, sphere, capsule, cylinder.
func _api_mesh_collision(a):
	var n = _node(a[0])
	if not (n is MeshInstance3D) or n.mesh == null:
		return _err("Pick a mesh with a shape first")
	# Left open, it goes beside the mesh when that is in a body: a body looks for its shapes right under itself.
	var in_body: bool = n == scene or not (n.get_parent() is CollisionObject3D)
	if a.size() > 2 and a[2] != null:
		in_body = a[2]
	if n == scene and not in_body:
		return _err("The scene root has nothing beside it: put the collider in a new static body")
	var kind: String = str(a[1])
	var box: AABB = n.mesh.get_aabb()
	var place := Transform3D.IDENTITY
	var shapes := []
	match kind:
		"exact":
			shapes = [n.mesh.create_trimesh_shape()]
		"convex", "simple":
			shapes = [n.mesh.create_convex_shape(true, kind == "simple")]
		"several":
			shapes = _convex_pieces(n)
		_:
			shapes = [_shape3(kind, box.size)]
			place.origin = box.get_center()
	if shapes.is_empty() or shapes[0] == null:
		return _err("This mesh has no faces to build a shape from")
	var parent: Node = n if in_body else n.get_parent()
	var body: StaticBody3D = null
	var entries := []
	if in_body:
		body = StaticBody3D.new()
		body.name = "StaticBody3D"
		parent.add_child(body, true)
		body.owner = scene
	var last: Node = null
	for shape in shapes:
		var cs := CollisionShape3D.new()
		cs.name = "CollisionShape3D"
		cs.shape = shape
		cs.transform = place if in_body else n.transform * place
		(body if in_body else parent).add_child(cs, true)
		cs.owner = scene
		last = cs
		if not in_body:
			entries.append(_added(cs))
	if in_body:
		entries = [_added(body)]
		last = body
	_record({"k": "multi", "entries": entries})
	return _ok({"path": _path(last)})

# a = [body, shape]: a collider under a body, as big as what is seen under it.
func _api_body_collider(a):
	var n = _node(a[0])
	if n is CollisionObject3D:
		var box := _seen_box(n, n)
		var cs := CollisionShape3D.new()
		cs.name = "CollisionShape3D"
		cs.shape = _shape3(a[1], box.size if box.size != Vector3.ZERO else Vector3.ONE)
		cs.position = box.get_center()
		return _adopt(n, cs)
	if n is CollisionObject2D:
		if a[1] == "cylinder":
			return _err("There is no cylinder in 2D")
		var rect := _seen_rect(n, n)
		if a[1] == "polygon":
			var poly := CollisionPolygon2D.new()
			poly.name = "CollisionPolygon2D"
			var r := rect if rect.size != Vector2.ZERO else Rect2(-32, -32, 64, 64)
			poly.polygon = PackedVector2Array([r.position, Vector2(r.end.x, r.position.y), r.end, Vector2(r.position.x, r.end.y)])
			return _adopt(n, poly)
		var flat := CollisionShape2D.new()
		flat.name = "CollisionShape2D"
		flat.shape = _shape2(a[1], rect.size if rect.size != Vector2.ZERO else Vector2(64, 64))
		flat.position = rect.get_center()
		return _adopt(n, flat)
	return _err("Pick a body first")

# a = [collision shape, shape]: another kind of shape, about as big as the one it had.
func _api_shape_kind(a):
	var n = _node(a[0])
	if n is CollisionShape3D:
		var size := Vector3.ONE
		if n.shape != null and n.shape.get_debug_mesh() != null:
			size = n.shape.get_debug_mesh().get_aabb().size
		_record(_prop_entry(n, "shape", _shape3(a[1], size)))
		return _ok()
	if n is CollisionShape2D:
		if a[1] == "cylinder":
			return _err("There is no cylinder in 2D")
		var flat: Vector2 = n.shape.get_rect().size if n.shape != null else Vector2(64, 64)
		_record(_prop_entry(n, "shape", _shape2(a[1], flat)))
		return _ok()
	return _err("Pick a collision shape")

# a = [collision shape]: as big as what is seen beside it, and in its middle.
func _api_fit_shape(a):
	var n = _node(a[0])
	if n == null or n == scene:
		return _err("Pick a collision shape inside a body")
	var kinds := {"BoxShape3D": "box", "SphereShape3D": "sphere", "CapsuleShape3D": "capsule", "CylinderShape3D": "cylinder", "RectangleShape2D": "box", "CircleShape2D": "sphere", "CapsuleShape2D": "capsule"}
	var kind: String = kinds.get(n.shape.get_class() if n.shape != null else "", "box")
	var parent: Node = n.get_parent()
	if n is CollisionShape3D and parent is Node3D:
		var box := _seen_box(parent, parent)
		if box.size == Vector3.ZERO:
			return _err("There is no mesh beside this shape")
		_record({"k": "multi", "entries": [_prop_entry(n, "shape", _shape3(kind, box.size)), _prop_entry(n, "transform", Transform3D(Basis(), box.get_center()))]})
		return _ok()
	if n is CollisionShape2D and parent is Node2D:
		var rect := _seen_rect(parent, parent)
		if rect.size == Vector2.ZERO:
			return _err("There is no picture beside this shape")
		_record({"k": "multi", "entries": [_prop_entry(n, "shape", _shape2(kind, rect.size)), _prop_entry(n, "transform", Transform2D(0.0, rect.get_center()))]})
		return _ok()
	return _err("Pick a collision shape inside a body")

# ---- Meshes

func _api_walkable(a):
	var n = _node(a[0])
	if not (n is MeshInstance3D) or n.mesh == null:
		return _err("Pick a mesh with a shape first")
	var region := NavigationRegion3D.new()
	region.name = "NavigationRegion3D"
	region.navigation_mesh = NavigationMesh.new()
	region.navigation_mesh.create_from_mesh(n.mesh)
	return _adopt(n, region)

const UV_MOST := 8000

# a = [mesh, 1 or 2]: the triangles of a UV set as u, v, u, v... "more" when the mesh has more than are sent.
func _api_uv(a):
	var n = _node(a[0])
	if not (n is MeshInstance3D) or n.mesh == null:
		return _err("Pick a mesh with a shape first")
	var slot: int = Mesh.ARRAY_TEX_UV if int(a[1]) == 1 else Mesh.ARRAY_TEX_UV2
	var out := PackedFloat32Array()
	var more := false
	for s in n.mesh.get_surface_count():
		var arrays: Array = n.mesh.surface_get_arrays(s)
		if arrays[slot] == null:
			continue
		var uv: PackedVector2Array = arrays[slot]
		var index = arrays[Mesh.ARRAY_INDEX]
		var count: int = index.size() if index != null and index.size() > 0 else uv.size()
		for i in count - count % 3:
			if out.size() >= UV_MOST * 6:
				more = true
				break
			var at: Vector2 = uv[index[i] if index != null and index.size() > 0 else i]
			out.append(at.x)
			out.append(at.y)
	return _ok({"path": a[0], "set": int(a[1]), "uv": Array(out), "more": more})

const TEXEL := 0.2

# Gives a mesh a second UV set in which nothing overlaps, for baked light. The node gets a mesh of its own.
func _api_uv_unwrap(a):
	var n = _node(a[0])
	if not (n is MeshInstance3D) or n.mesh == null:
		return _err("Pick a mesh with a shape first")
	if n.mesh is ArrayMesh and n.mesh.get_blend_shape_count() > 0:
		return _err("A mesh with shape keys cannot be unwrapped here")
	var made := ArrayMesh.new()
	for s in n.mesh.get_surface_count():
		if n.mesh is ArrayMesh and n.mesh.surface_get_primitive_type(s) != Mesh.PRIMITIVE_TRIANGLES:
			return _err("Only a mesh of triangles can be unwrapped")
		made.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, n.mesh.surface_get_arrays(s))
		made.surface_set_material(s, n.mesh.surface_get_material(s))
	var error: int = made.lightmap_unwrap(n.global_transform, TEXEL)
	if error != OK:
		return _err("This mesh could not be unwrapped: " + error_string(error))
	_record(_prop_entry(n, "mesh", made))
	return _ok({"msg": "UV2 is ready for baked light"})

# ---- Screen nodes

# a = [path]: the edges keep their place as a share of the parent, so the part grows with the screen.
func _api_anchor_ratio(a):
	var n = _node(a[0])
	if not (n is Control):
		return _err("Not a screen part")
	var room: Vector2 = n.get_parent_area_size()
	if room.x <= 0.0 or room.y <= 0.0:
		return _err("Its parent has no size yet")
	var rect := Rect2(n.position, n.size)
	var old := {}
	for pn in LAYOUT_PROPS:
		old[pn] = n.get(pn)
	n.set("layout_mode", 1)
	n.set("anchors_preset", -1)
	n.anchor_left = rect.position.x / room.x
	n.anchor_top = rect.position.y / room.y
	n.anchor_right = rect.end.x / room.x
	n.anchor_bottom = rect.end.y / room.y
	for side in 4:
		n.set_offset(side, 0.0)
	_record({"k": "multi", "entries": _layout_entries(n, old)})
	return _ok()

# a = [paths, class]: puts screen nodes with one parent in a new container, which takes the place of the first.
func _api_wrap(a):
	var chosen := []
	for path in a[0]:
		var n = _node(path)
		if n is Control and n != scene:
			chosen.append(n)
	if chosen.is_empty():
		return _err("Pick a screen node below the root")
	var why := _fixed_any(chosen)
	if why != "":
		return _err(why)
	var parent: Node = chosen[0].get_parent()
	for n in chosen:
		if n.get_parent() != parent:
			return _err("Pick nodes that have the same parent")
	chosen.sort_custom(func(x, y): return x.get_index() < y.get_index())
	var snap := _path_snapshot()
	var before := records_made
	# The container lays them out anew: undo gives them back the place they had.
	var kept := []
	for n in chosen:
		for pn in ["rotation", "scale"] + LAYOUT_PROPS:
			kept.append({"k": "prop", "obj": n, "name": pn, "old": n.get(pn), "new": n.get(pn), "nomerge": true})
	_record({"k": "multi", "entries": kept})
	var made: Control = ClassDB.instantiate(a[1])
	made.name = str(a[1])
	var first: Control = chosen[0]
	if not (parent is Container):
		made.set("layout_mode", first.get("layout_mode"))
		made.set("anchors_preset", first.get("anchors_preset"))
		for pn in ANCHOR_PROPS:
			made.set(pn, first.get(pn))
	for pn in ["size_flags_horizontal", "size_flags_vertical", "size_flags_stretch_ratio"]:
		made.set(pn, first.get(pn))
	parent.add_child(made, true)
	parent.move_child(made, first.get_index())
	made.owner = scene
	_record(_added(made))
	for n in chosen:
		_put_under(n, made)
	_paths_follow(before, snap)
	_one_step(before, "Wrap in " + str(made.name))
	return _ok({"path": _path(made)})

# ---- Pictures

func _api_sprite_shadow(a):
	var n = _node(a[0])
	if not (n is Sprite2D) or n.texture == null:
		return _err("Pick a sprite with a picture first")
	if n == scene:
		return _err("The scene root has no parent to put a sibling in")
	var points: PackedVector2Array = _sprite_outline(n)["points"]
	if points.is_empty():
		return _err("The picture has no solid pixels")
	var occluder := LightOccluder2D.new()
	occluder.name = "LightOccluder2D"
	occluder.occluder = OccluderPolygon2D.new()
	occluder.occluder.polygon = points
	occluder.transform = n.transform
	return _adopt(n.get_parent(), occluder)

# a = [sprite, "mesh" or "polygon"]: the same picture on a shape that can bend. Its children stay.
func _api_sprite_into(a):
	var n = _node(a[0])
	if not (n is Sprite2D) or n.texture == null or n == scene:
		return _err("Pick a sprite with a picture, below the root")
	var outline := _sprite_outline(n)
	var points: PackedVector2Array = outline["points"]
	if points.is_empty():
		return _err("The picture has no solid pixels")
	var made: Node2D
	if a[1] == "polygon":
		made = Polygon2D.new()
		made.polygon = points
		made.uv = outline["pixels"]
	else:
		var index := Geometry2D.triangulate_polygon(points)
		if index.is_empty():
			return _err("The outline of this picture is too tangled for a mesh")
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		var flat := PackedVector3Array()
		var uv := PackedVector2Array()
		var whole: Vector2 = n.texture.get_size()
		for i in points.size():
			flat.append(Vector3(points[i].x, points[i].y, 0.0))
			uv.append(outline["pixels"][i] / whole)
		arrays[Mesh.ARRAY_VERTEX] = flat
		arrays[Mesh.ARRAY_TEX_UV] = uv
		arrays[Mesh.ARRAY_INDEX] = index
		made = MeshInstance2D.new()
		made.mesh = ArrayMesh.new()
		made.mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	made.texture = n.texture
	made.transform = n.transform
	for prop in ["visible", "modulate", "self_modulate", "z_index", "z_as_relative", "y_sort_enabled", "show_behind_parent", "light_mask", "visibility_layer", "texture_filter", "texture_repeat", "material", "use_parent_material"]:
		made.set(prop, n.get(prop))
	for group in n.get_groups():
		if not str(group).begins_with("_"):
			made.add_to_group(group, true)
	for key in n.get_meta_list():
		made.set_meta(key, n.get_meta(key))
	made.unique_name_in_owner = n.unique_name_in_owner
	_ct_swap(n, made)
	_record({"k": "call", "obj": self, "old_method": "_ct_swap", "old_args": [made, n], "new_method": "_ct_swap", "new_args": [n, made]})
	return _ok({"path": _path(made)})

# Plays an animated sprite in the view, or stops it. The frame the scene keeps does not change.
func _api_sprite_play(a):
	var n = _node(a[0])
	if not (n is AnimatedSprite2D or n is AnimatedSprite3D) or n.sprite_frames == null:
		return _err("Give it frames first")
	var same: bool = not playing_sprite.is_empty() and playing_sprite["node"] == n
	_sprite_rest()
	if not same:
		_sprite_play(n, n.animation)
	return _ok()

# ---- Polygons

# a = [polygon, "fit", "points" or "clear"]: where the picture lies on the shape.
func _api_poly_uv(a):
	var n = _node(a[0])
	if not (n is Polygon2D):
		return _err("Pick a polygon")
	var uv := PackedVector2Array()
	if a[1] == "points":
		uv = n.polygon
	elif a[1] == "fit":
		if n.texture == null or n.polygon.is_empty():
			return _err("Give the polygon a picture and points first")
		var box := Rect2(n.polygon[0], Vector2.ZERO)
		for p in n.polygon:
			box = box.expand(p)
		for p in n.polygon:
			uv.append((p - box.position) / box.size.max(Vector2.ONE * 0.001) * n.texture.get_size())
	_record(_prop_entry(n, "uv", uv))
	return _ok()

func _poly_bones(n: Polygon2D) -> Array:
	var out := []
	for i in n.get_bone_count():
		out.append([n.get_bone_path(i), n.get_bone_weights(i)])
	return out

func _poly_bones_set(n: Polygon2D, skeleton: NodePath, bones: Array):
	n.skeleton = skeleton
	n.clear_bones()
	for bone in bones:
		n.add_bone(bone[0], bone[1])

# a = [polygon, "take" or "clear"]. "take" ties each point to the bones of the nearest skeleton, the closest bone the most.
func _api_poly_bones(a):
	var n = _node(a[0])
	if not (n is Polygon2D):
		return _err("Pick a polygon")
	var skeleton: Node = null
	var bones := []
	if a[1] == "take":
		skeleton = n.get_node_or_null(n.skeleton) if not n.skeleton.is_empty() else null
		if skeleton == null:
			for o in _all_nodes():
				if o is Skeleton2D:
					skeleton = o
					break
		if not (skeleton is Skeleton2D) or skeleton.get_bone_count() == 0:
			return _err("Add a skeleton with bones to the scene first")
		if n.polygon.is_empty():
			return _err("Give the polygon points first")
		var weights := []
		for i in skeleton.get_bone_count():
			weights.append(PackedFloat32Array())
		for p in n.polygon:
			var at: Vector2 = n.get_global_transform() * p
			var near := PackedFloat32Array()
			var total := 0.0
			for i in skeleton.get_bone_count():
				var bone: Bone2D = skeleton.get_bone(i)
				var from: Vector2 = bone.global_position
				var to: Vector2 = bone.get_global_transform() * (Vector2.from_angle(bone.get_bone_angle()) * bone.get_length())
				for c in bone.get_children():
					if c is Bone2D:
						to = c.global_position
						break
				var pull: float = 1.0 / maxf(Geometry2D.get_closest_point_to_segment(at, from, to).distance_squared_to(at), 1.0)
				pull *= pull
				near.append(pull)
				total += pull
			for i in near.size():
				weights[i].append(near[i] / total)
		for i in skeleton.get_bone_count():
			bones.append([skeleton.get_path_to(skeleton.get_bone(i)), weights[i]])
	var path: NodePath = n.get_path_to(skeleton) if skeleton != null else NodePath()
	var before := [n, n.skeleton, _poly_bones(n)]
	_poly_bones_set(n, path, bones)
	_record_call("bones of a polygon", self, "_poly_bones_set", before, "_poly_bones_set", [n, path, bones])
	return _ok()

# ---- Paths

# A closed path: the last point joins the first. In 2D that is one more point on top of the first.
func _api_path_close(a):
	var n = _node(a[0])
	if n is Path3D and n.curve != null:
		_record(_prop_entry(n.curve, "closed", not n.curve.closed))
		lines_dirty = true
		return _ok()
	if n is Path2D and n.curve != null and n.curve.point_count > 2:
		var last: int = n.curve.point_count - 1
		var made: Curve2D = n.curve.duplicate()
		if made.get_point_position(last).is_equal_approx(made.get_point_position(0)):
			made.remove_point(last)
		else:
			made.add_point(made.get_point_position(0), made.get_point_in(0), Vector2.ZERO)
		_record(_prop_entry(n, "curve", made))
		return _ok()
	return _err("Give the path three points first")

# ---- Skeletons

func _bones_pose(n: Skeleton3D, poses: Array):
	for i in poses.size():
		n.set_bone_pose(i, poses[i])

func _bones_rest(n: Skeleton3D, rests: Array):
	for i in rests.size():
		n.set_bone_rest(i, rests[i])

# a = [skeleton, "reset" (back to the rest pose) or "rest" (this pose becomes the rest pose)]
func _api_bone_pose(a):
	var n = _node(a[0])
	if n is Skeleton3D:
		var poses := []
		var rests := []
		for i in n.get_bone_count():
			poses.append(n.get_bone_pose(i))
			rests.append(n.get_bone_rest(i))
		if a[1] == "reset":
			n.reset_bone_poses()
			_record_call("pose", self, "_bones_pose", [n, poses], "_bones_pose", [n, rests])
		else:
			_bones_rest(n, poses)
			_record_call("rest pose", self, "_bones_rest", [n, rests], "_bones_rest", [n, poses])
		lines_dirty = true
		return _ok()
	if n is Skeleton2D:
		var entries := []
		var nodes := []
		_desc(n, nodes)
		for bone in nodes:
			if bone is Bone2D:
				entries.append(_prop_entry(bone, "transform", bone.rest) if a[1] == "reset" else _prop_entry(bone, "rest", bone.transform))
		if entries.is_empty():
			return _err("This skeleton has no bones yet")
		_record({"k": "multi", "entries": entries})
		return _ok()
	return _err("Pick a skeleton")

# A body with a capsule for every bone that has another after it, for a ragdoll.
func _api_physical_bones(a):
	var n = _node(a[0])
	if not (n is Skeleton3D):
		return _err("Pick a skeleton")
	for c in n.get_children():
		if c is PhysicalBoneSimulator3D:
			return _err("This skeleton has physical bones already")
	var holder := PhysicalBoneSimulator3D.new()
	holder.name = "PhysicalBoneSimulator3D"
	n.add_child(holder, true)
	holder.owner = scene
	for i in n.get_bone_count():
		var after: PackedInt32Array = n.get_bone_children(i)
		if after.is_empty():
			continue
		var tip: Vector3 = n.get_bone_rest(after[0]).origin
		var half: float = tip.length() * 0.5
		if half < 0.0001:
			continue
		var bone := PhysicalBone3D.new()
		bone.name = "PhysicalBone " + n.get_bone_name(i).validate_node_name()
		bone.set("bone_name", n.get_bone_name(i))
		var up := Vector3.UP if not Vector3.UP.cross(tip).is_zero_approx() else Vector3.BACK
		var turned := Basis.looking_at(tip, up)
		bone.body_offset = Transform3D(turned, turned * Vector3(0, 0, -half))
		bone.joint_offset = Transform3D(Basis(), Vector3(0, 0, half))
		if n.get_bone_parent(i) >= 0:
			bone.joint_type = PhysicalBone3D.JOINT_TYPE_PIN
		var cs := CollisionShape3D.new()
		cs.name = "CollisionShape3D"
		var capsule := CapsuleShape3D.new()
		capsule.height = half * 2.0
		capsule.radius = half * 0.2
		cs.shape = capsule
		cs.transform = Transform3D(Basis(Vector3.RIGHT, Vector3.BACK, Vector3.DOWN), Vector3.ZERO)
		bone.add_child(cs, true)
		holder.add_child(bone, true)
		bone.owner = scene
		cs.owner = scene
	if holder.get_child_count() == 0:
		n.remove_child(holder)
		holder.free()
		return _err("This skeleton has no bones to give a body")
	_record(_added(holder))
	return _ok({"path": _path(holder)})

# ---- Grid maps

const GM_FILL_MOST := 20000

func _gm_turns(n: GridMap, orientation: int) -> int:
	for turns in 4:
		if n.get_orthogonal_index_from_basis(Basis(Vector3.UP, PI * 0.5 * turns)) == orientation:
			return turns
	return 0

# a = [grid map, x, y, floor]: the tile under the pointer, to paint with.
func _api_gm_pick(a):
	var n = _node(a[0])
	if not (n is GridMap) or cam3 == null:
		return _err("Not a grid map")
	var cell = _gm_cell(n, Vector2(a[1], a[2]), int(a[3]))
	if cell == null or n.get_cell_item(cell) == GridMap.INVALID_CELL_ITEM:
		return _err("There is no tile there on this floor")
	return _ok({"item": n.get_cell_item(cell), "turns": _gm_turns(n, n.get_cell_item_orientation(cell))})

# a = [grid map, x, y, erase, floor, item, turns]: every joined cell of the same kind, within the part of the floor in use.
func _api_gm_fill(a):
	var n = _node(a[0])
	if not (n is GridMap) or cam3 == null:
		return _err("Not a grid map")
	var from = _gm_cell(n, Vector2(a[1], a[2]), int(a[4]))
	if from == null:
		return _err("That is above the floor level")
	var area := Rect2i(from.x, from.z, 1, 1)
	for cell in n.get_used_cells():
		if cell.y == from.y:
			area = area.merge(Rect2i(cell.x, cell.z, 1, 1))
	var item: int = -1 if bool(a[3]) else int(a[5])
	var orient: int = n.get_orthogonal_index_from_basis(Basis(Vector3.UP, PI * 0.5 * int(a[6])))
	var kind: int = n.get_cell_item(from)
	if kind == item:
		return _ok()
	var entries := []
	var open := [from]
	var seen := {from: true}
	while not open.is_empty() and entries.size() < GM_FILL_MOST:
		var cell: Vector3i = open.pop_back()
		entries.append({"k": "call", "obj": n, "label": "gridmap", "old_method": "set_cell_item", "old_args": [cell, kind, n.get_cell_item_orientation(cell)], "new_method": "set_cell_item", "new_args": [cell, item, orient]})
		for step in [Vector3i.LEFT, Vector3i.RIGHT, Vector3i.FORWARD, Vector3i.BACK]:
			var next: Vector3i = cell + step
			if not seen.has(next) and area.has_point(Vector2i(next.x, next.z)) and n.get_cell_item(next) == kind:
				seen[next] = true
				open.append(next)
	for entry in entries:
		n.callv("set_cell_item", entry["new_args"])
	_record({"k": "multi", "entries": entries})
	return _ok()

# a = [multimesh node, mesh node to cover, how many, turn at random, how much the size varies (0 to 1)]
func _api_scatter(a):
	var n = _node(a[0])
	var ground = _node(a[1])
	if not (n is MultiMeshInstance3D) or n.multimesh == null or n.multimesh.mesh == null:
		return _err("Give it a multimesh with the mesh to scatter first")
	if not (ground is MeshInstance3D) or ground.mesh == null:
		return _err("Pick a mesh to scatter on")
	var points: PackedVector3Array = kiln_tools.surface_points(ground.mesh, n.global_transform.affine_inverse() * ground.global_transform, int(a[2]))
	if points.is_empty():
		return _err("That mesh has no faces")
	var made := MultiMesh.new()
	made.transform_format = MultiMesh.TRANSFORM_3D
	made.mesh = n.multimesh.mesh
	made.instance_count = points.size()
	for i in points.size():
		var turned := Basis(Vector3.UP, randf() * TAU if bool(a[3]) else 0.0)
		made.set_instance_transform(i, Transform3D(turned.scaled(Vector3.ONE * (1.0 + randf_range(-1.0, 1.0) * float(a[4]) * 0.5)), points[i]))
	_record(_prop_entry(n, "multimesh", made))
	return _ok()

# ---- Cameras, light, sound, walking

# Puts a camera or a light where the view looks from. A 2D camera shows what the view shows.
func _api_match_view(a):
	var n = _node(a[0])
	if n is Camera2D:
		var shown: Transform2D = view.global_canvas_transform
		var zoom: Vector2 = shown.get_scale().max(Vector2.ONE * 0.001)
		var game := float(ProjectSettings.get_setting("display/window/size/viewport_width", 1152))
		_record({"k": "multi", "entries": [_prop_entry(n, "global_position", shown.affine_inverse() * (Vector2(view.size) * 0.5)), _prop_entry(n, "zoom", zoom * game / maxf(view.size.x, 1.0))]})
		return _ok()
	if n is Node3D and cam3 != null:
		var at := cam3.global_transform.orthonormalized()
		_record(_prop_entry(n, "global_transform", at))
		return _ok()
	return _err("Pick a camera or a light")

# Plays the sound of an audio node, or stops it.
func _api_listen(a):
	var n = _node(a[0])
	var stream = n.get("stream") if n != null else null
	if not (stream is AudioStream):
		return _err("Give it a sound first")
	if audio_preview != null and audio_preview.playing and audio_preview.stream == stream:
		audio_preview.stop()
		return _ok()
	return _hear(stream)

func _api_nav_clear(a):
	var n = _node(a[0])
	if n is NavigationRegion3D and n.navigation_mesh != null:
		var walk: NavigationMesh = n.navigation_mesh.duplicate()
		walk.clear()
		_record(_prop_entry(n, "navigation_mesh", walk))
		return _ok()
	if n is NavigationRegion2D and n.navigation_polygon != null:
		var flat: NavigationPolygon = n.navigation_polygon.duplicate()
		flat.clear_polygons()
		flat.vertices = PackedVector2Array()
		_record(_prop_entry(n, "navigation_polygon", flat))
		return _ok()
	if n is NavigationObstacle3D:
		_record(_prop_entry(n, "vertices", PackedVector3Array()))
		return _ok()
	if n is NavigationObstacle2D:
		_record(_prop_entry(n, "vertices", PackedVector2Array()))
		return _ok()
	return _err("There is nothing to clear")

# The other way round, an obstacle keeps walkers in instead of out.
func _api_obstacle_flip(a):
	var n = _node(a[0])
	if not (n is NavigationObstacle3D or n is NavigationObstacle2D):
		return _err("Pick an obstacle")
	var points = n.vertices
	points.reverse()
	_record(_prop_entry(n, "vertices", points))
	return _ok()
