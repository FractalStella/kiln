# Kiln Rig 2D: makes the layers of a Kiln .glb use plain Alpha transparency (Godot imports them as depth pre-pass, which hides deformed layers),
# keeps Kiln's layer order, applies the layer blend modes, and repairs the clips (track paths, camera zoom, non-looping "-once" clips).
# Hooked up in <name>.glb.import (Import dock > Import Script); re-import the .glb after changing it.
@tool
extends EditorScenePostImport
func _post_import(scene):
	var meshes: Array = []
	_collect(scene, meshes)
	meshes.sort_custom(func(a, b): return a.mesh.get_aabb().get_center().z < b.mesh.get_aabb().get_center().z)
	for i in meshes.size():
		var mesh: Mesh = meshes[i].mesh
		for s in mesh.get_surface_count():
			var m = mesh.surface_get_material(s)
			if not (m is BaseMaterial3D): continue
			if m.transparency == BaseMaterial3D.TRANSPARENCY_ALPHA_DEPTH_PRE_PASS:
				m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
				if meshes.size() <= 256: m.render_priority = i - 128
			_blend(m)
	_fix_tracks(scene)
	return scene
# Kiln layer blend modes travel in the material name ("<layer>__kiln_mul")
func _blend(m: BaseMaterial3D) -> void:
	var n: String = m.resource_name
	for pair in [["__kiln_mul", BaseMaterial3D.BLEND_MODE_MUL], ["__kiln_add", BaseMaterial3D.BLEND_MODE_ADD], ["__kiln_sub", BaseMaterial3D.BLEND_MODE_SUB]]:
		if n.ends_with(pair[0]):
			m.blend_mode = pair[1]
			m.resource_name = n.trim_suffix(pair[0])
# Godot names opacity (albedo_color) tracks from KHR_animation_pointer by the node's name only, which breaks for layers
# under the skeleton ("couldn't resolve track"): point them at the real node. The camera zoom (glTF ymag) arrives as Camera3D.size
# unscaled: size is the full height, so x2. Clips Kiln exports as "<name>-once" do not loop (Godot would loop them by their name).
func _fix_tracks(scene: Node) -> void:
	for ap in scene.find_children("*", "AnimationPlayer", true, false):
		var base: Node = ap.get_node_or_null(ap.root_node)
		if base == null: continue
		for lib_name in ap.get_animation_library_list():
			var lib = ap.get_animation_library(lib_name)
			var once: Array = []
			for an in lib.get_animation_list():
				var a: Animation = lib.get_animation(an)
				if str(an).ends_with("-once"): once.append(an)
				for t in a.get_track_count():
					var np: NodePath = a.track_get_path(t)
					var node_part := NodePath(str(np).get_slice(":", 0))
					if not base.has_node(node_part):
						var found = base.find_child(str(node_part).get_file(), true, false)
						if found == null: continue
						a.track_set_path(t, NodePath(str(base.get_path_to(found)) + str(np).substr(str(node_part).length())))
						np = a.track_get_path(t)
					if a.track_get_type(t) == Animation.TYPE_SCALE_3D: _hold_switches(a, t)
					var nd = base.get_node_or_null(NodePath(str(np).get_slice(":", 0)))
					if nd is Camera3D and str(np).ends_with(":size") and a.track_get_type(t) == Animation.TYPE_VALUE:
						for k in a.track_get_key_count(t): a.track_set_key_value(t, k, float(a.track_get_key_value(t, k)) * 2.0)
			for an in once:
				var a: Animation = lib.get_animation(an)
				a.loop_mode = Animation.LOOP_NONE
				var plain := str(an).trim_suffix("-once")
				if not lib.has_animation(plain): lib.rename_animation(an, plain)
# Kiln's visibility switches are scale-0 keys; Godot resamples clips at its import fps, which turns a switch into a shrink over one sample:
# hold the old scale until just before the switch
func _hold_switches(a: Animation, t: int) -> void:
	var adds: Array = []
	for k in range(1, a.track_get_key_count(t)):
		var p: Vector3 = a.track_get_key_value(t, k - 1)
		var q: Vector3 = a.track_get_key_value(t, k)
		if (Vector2(p.x, p.y).length() < 1e-6) != (Vector2(q.x, q.y).length() < 1e-6):
			var tk: float = a.track_get_key_time(t, k)
			adds.append([maxf(tk - 0.0005, (a.track_get_key_time(t, k - 1) + tk) * 0.5), p])
	for e in adds: a.scale_track_insert_key(t, e[0], e[1])
func _collect(n: Node, out: Array) -> void:
	if n is MeshInstance3D and n.mesh: out.append(n)
	for c in n.get_children(): _collect(c, out)
