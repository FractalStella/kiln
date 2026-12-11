extends "history.gd"

var cam2 := {"zoom": 1.0, "ox": 0.0, "oy": 0.0}
var show_grid: bool = true
var show_gizmos: bool = true
var ortho: bool = false
var sel_paths: Array = []
var grid3: MeshInstance3D
var outline3: MeshInstance3D
var helpers3: MeshInstance3D
var outline_mesh: ArrayMesh
var helpers_mesh: ArrayMesh
var gizmo2: Node2D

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
const LIGHT_COLOR: Color = Color(1.0, 0.85, 0.35, 0.95)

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

func _sphere(vs: PackedVector3Array, cs: PackedColorArray, c: Vector3, ax: Vector3, ay: Vector3, az: Vector3, r: float, col: Color, seg: int):
	_circle(vs, cs, c, ax, ay, r, col, seg)
	_circle(vs, cs, c, ax, az, r, col, seg)
	_circle(vs, cs, c, ay, az, r, col, seg)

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
	for v in n.find_children("*", "VisualInstance3D", true, false):
		if not (v is Light3D):
			out.append(v)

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
		var col: Color = LIGHT_COLOR
		_circle(vs, cs, pos, right, up, 0.5, col, 24)
		for i in 4:
			var ang: float = TAU * float(i) / 4.0
			var off: Vector3 = (right * cos(ang) + up * sin(ang)) * 0.5
			_line(vs, cs, pos + off, pos + off + fwd * 2.5, col)
		_line(vs, cs, pos, pos + fwd * 2.5, col)
	elif n is OmniLight3D:
		var col: Color = LIGHT_COLOR
		var r: float = n.omni_range if is_sel else 0.35
		_sphere(vs, cs, pos, right, up, fwd, r, col, 32)
	elif n is SpotLight3D:
		var col: Color = LIGHT_COLOR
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
		_sphere(vs, cs, pos, right, up, fwd, 0.4, col, 20)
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
		_sphere(vs, cs, pos, xf.basis.x.normalized(), xf.basis.y.normalized(), xf.basis.z.normalized(), radius, col, 32)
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
		for n in tool_nodes:
			if is_instance_valid(n) and n is Node3D and n.is_visible_in_tree() and n.has_method("_kiln_gizmo"):
				var g := ScriptGizmo.new()
				g.xf3 = n.global_transform
				g.selected = selected.has(n)
				n._kiln_gizmo(g)
				hv.append_array(g.vs)
				hc.append_array(g.cs)
	_set_lines(outline_mesh, ov, oc)
	_set_lines(helpers_mesh, hv, hc)

# What a @tool script's _kiln_gizmo(gizmo) draws on in Forge's scene view, in the node's own space.
class ScriptGizmo:
	var selected := false
	var xf3 := Transform3D.IDENTITY
	var xf2 := Transform2D.IDENTITY
	var vs := PackedVector3Array()
	var cs := PackedColorArray()
	var flat: Array = []

	func line(from, to, color: Color = Color(1.0, 0.85, 0.35, 0.95)):
		if from is Vector3:
			vs.append(xf3 * from)
			vs.append(xf3 * to)
			cs.append(color)
			cs.append(color)
		else:
			flat.append([xf2 * Vector2(from), xf2 * Vector2(to), color])

	func circle(center, radius: float, color: Color = Color(1.0, 0.85, 0.35, 0.95)):
		var prev = null
		for i in 33:
			var ang: float = TAU * float(i) / 32.0
			var p = center
			if center is Vector3:
				p = center + Vector3(cos(ang), 0.0, sin(ang)) * radius
			else:
				p = center + Vector2(cos(ang), sin(ang)) * radius
			if prev != null:
				line(prev, p, color)
			prev = p

	func box(from, to, color: Color = Color(1.0, 0.85, 0.35, 0.95)):
		if from is Vector3:
			var c: Array = []
			for i in 8:
				c.append(Vector3(to.x if (i & 1) != 0 else from.x, to.y if (i & 2) != 0 else from.y, to.z if (i & 4) != 0 else from.z))
			for e in [[0, 1], [2, 3], [4, 5], [6, 7], [0, 2], [1, 3], [4, 6], [5, 7], [0, 4], [1, 5], [2, 6], [3, 7]]:
				line(c[e[0]], c[e[1]], color)
		else:
			var a := Vector2(from)
			var b := Vector2(to)
			line(a, Vector2(b.x, a.y), color)
			line(Vector2(b.x, a.y), b, color)
			line(b, Vector2(a.x, b.y), color)
			line(Vector2(a.x, b.y), a, color)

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
		for n in host.tool_nodes:
			if is_instance_valid(n) and n is CanvasItem and n.is_visible_in_tree() and n.has_method("_kiln_gizmo"):
				var g := ScriptGizmo.new()
				g.xf2 = n.get_global_transform()
				g.selected = host.sel_paths.has(host._path(n))
				n._kiln_gizmo(g)
				for seg in g.flat:
					draw_line(seg[0], seg[1], seg[2], lw)

func _tick_gizmo2():
	if gizmo2 == null:
		var g: Gizmo2D = Gizmo2D.new()
		g.host = self
		g.name = "KilnGizmo2D"
		view.add_child(g)
		gizmo2 = g
	gizmo2.queue_redraw()
