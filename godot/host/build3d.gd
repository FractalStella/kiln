extends "2d.gd"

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
		var result: int = kiln_tools.bake_occluder(n, scene, stem + ".occluder.tres")
		if result != 0:
			return _err(["", "No scene root", "No meshes to bake from", "Could not save the occluder", "No meshes to bake from", "Occlusion needs a scene saved in the project", "The bake mask hides every mesh"][clampi(result, 0, 6)])
		dirty = true
		return _ok({"msg": "Occluder baked"})
	if n is LightmapGI:
		# ResourceLoader::import is only set by the editor, so lightmap.patch saves the baked layers as a .atlas.res Texture2DArray instead of importing them.
		var outcome: int = kiln_tools.bake_lightmap(n, scene, stem + ".lmbake")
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

func _api_nav_bake(a):
	var n = _node(a[0])
	if n is NavigationRegion3D and n.navigation_mesh != null:
		n.bake_navigation_mesh(false)
		return _ok()
	if n is NavigationRegion2D and n.navigation_polygon != null:
		n.bake_navigation_polygon(false)
		return _ok()
	return _err("Pick a navigation region")
