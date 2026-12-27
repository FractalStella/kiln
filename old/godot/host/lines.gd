extends "history.gd"

var cam2 := {"zoom": 1.0, "ox": 0.0, "oy": 0.0}
var show_grid: bool = true
# The colour of each kind of gizmo, 2D and 3D. The names are nav::GIZMO_KINDS and those KilnTools.scene_lines reads.
const GIZMO_COLOURS := {
	"lights": Color(KILN_LIGHT, 0.95),
	"cameras": Color(KILN_FILM, 0.95),
	"shapes": Color(KILN_ZONE, 0.95),
	"sounds": Color(KILN_SOUND, 0.95),
	"paths": Color(KILN_ZONE, 0.95),
	"effects": Color(KILN_EFFECT, 0.95),
	"bones": Color(KILN_NEUTRAL, 0.95),
	"scripts": Color(KILN_NEUTRAL, 0.95),
}
# Lines that are no kind of node: the box around the selection and a marker's axes.
const PLAIN_COLOURS := {"selection": KILN_ACCENT, "axis_x": KILN_AXIS_X, "axis_y": KILN_AXIS_Y, "axis_z": KILN_AXIS_Z}
# The colours of what is drawn: a hidden kind is left out.
var shown_colours: Dictionary = _colours_of(GIZMO_COLOURS.keys())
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
uniform vec3 grid_color : source_color;
uniform vec3 axis_x_color : source_color;
uniform vec3 axis_z_color : source_color;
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
	vec3 col = grid_color;
	float alpha = max(minor * 0.12, major * 0.3);
	col = mix(col, axis_x_color, axis_x);
	col = mix(col, axis_z_color, axis_z);
	alpha = max(alpha, max(axis_x, axis_z) * 0.85);
	ALBEDO = col;
	ALPHA = alpha * fade;
}
"""

static func _colours_of(kinds: Array) -> Dictionary:
	var out: Dictionary = PLAIN_COLOURS.duplicate()
	for kind in kinds:
		if GIZMO_COLOURS.has(kind):
			out[kind] = GIZMO_COLOURS[kind]
	return out

func _line_material(no_depth: bool) -> StandardMaterial3D:
	var m: StandardMaterial3D = StandardMaterial3D.new()
	m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	m.vertex_color_use_as_albedo = true
	m.vertex_color_is_srgb = true # without it the view shows the palette's colours much paler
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
	gm.set_shader_parameter("grid_color", KILN_GRID)
	gm.set_shader_parameter("axis_x_color", KILN_AXIS_X)
	gm.set_shader_parameter("axis_z_color", KILN_AXIS_Z)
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

func _visuals(n: Node, out: Array):
	if n is VisualInstance3D and not (n is Light3D):
		out.append(n)
	for c in n.get_children():
		_visuals(c, out)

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

func _tick_lines3():
	var selected: Array = []
	for p in sel_paths:
		var sn: Node = _node(str(p))
		if sn != null and not selected.has(sn):
			selected.append(sn)
	var lines: Array = kiln_tools.scene_lines(scene, selected, shown_colours)
	var hv: PackedVector3Array = lines[2]
	var hc: PackedColorArray = lines[3]
	if shown_colours.has("scripts"):
		for n in tool_nodes:
			if is_instance_valid(n) and n is Node3D and n.is_visible_in_tree() and n.has_method("_kiln_gizmo"):
				var g := ScriptGizmo.new()
				g.xf3 = n.global_transform
				g.selected = selected.has(n)
				n._kiln_gizmo(g)
				hv.append_array(g.vs)
				hc.append_array(g.cs)
	_set_lines(outline_mesh, lines[0], lines[1])
	_set_lines(helpers_mesh, hv, hc)

# What a @tool script's _kiln_gizmo(gizmo) draws on in Forge's scene view, in the node's own space.
class ScriptGizmo:
	var selected := false
	var xf3 := Transform3D.IDENTITY
	var xf2 := Transform2D.IDENTITY
	var vs := PackedVector3Array()
	var cs := PackedColorArray()
	var flat: Array = []

	func line(from, to, color: Color = GIZMO_COLOURS["scripts"]):
		if from is Vector3:
			vs.append(xf3 * from)
			vs.append(xf3 * to)
			cs.append(color)
			cs.append(color)
		else:
			flat.append([xf2 * Vector2(from), xf2 * Vector2(to), color])

	func circle(center, radius: float, color: Color = GIZMO_COLOURS["scripts"]):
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

	func box(from, to, color: Color = GIZMO_COLOURS["scripts"]):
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

	# The kind (GIZMO_COLOURS) of a node this draws, "" for any other.
	static func _kind_of(n: Node) -> String:
		if n is PointLight2D:
			return "lights"
		if n is Camera2D:
			return "cameras"
		if n is CollisionShape2D or n is CollisionPolygon2D or n is RayCast2D or n is Joint2D or n is VisibleOnScreenNotifier2D:
			return "shapes"
		if n is Path2D or n is Marker2D or n is NavigationRegion2D:
			return "paths"
		if n is GPUParticles2D or n is CPUParticles2D:
			return "effects"
		return "bones" if n is Bone2D else ""

	func _draw():
		if host == null or host.scene == null or host.shown_colours.size() == PLAIN_COLOURS.size():
			return
		if host._view3():
			return
		var zoom: float = host.cam2["zoom"]
		var lw: float = 1.5 / maxf(zoom, 0.02)
		var inks: Dictionary = host.shown_colours
		var edge: Color = GIZMO_COLOURS["shapes"]
		var fill: Color = Color(edge, 0.18)
		var way: Color = GIZMO_COLOURS["paths"]
		var light: Color = GIZMO_COLOURS["lights"]
		var bone: Color = GIZMO_COLOURS["bones"]
		for n in host._all_nodes():
			if not (n is CanvasItem) or not n.is_visible_in_tree():
				continue
			if not inks.has(_kind_of(n)):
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
						draw_colored_polygon(shape, Color(bone, 0.35))
						shape.append(n.global_position)
						draw_polyline(shape, bone, lw)
				draw_circle(n.global_position, 3.5 / maxf(zoom, 0.02), bone)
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
				draw_line(Vector2(-arm, 0.0), Vector2(arm, 0.0), KILN_AXIS_X, lw)
				draw_line(Vector2(0.0, -arm), Vector2(0.0, arm), KILN_AXIS_Y, lw)
			elif n is PointLight2D and n.texture != null:
				draw_set_transform_matrix(n.get_global_transform())
				var rr: float = maxf(n.texture.get_width(), n.texture.get_height()) * 0.5 * n.texture_scale
				draw_arc(n.offset, rr, 0.0, TAU, 48, light, lw)
				draw_circle(n.offset, 4.0 / maxf(zoom, 0.02), light)
			elif n is Joint2D:
				draw_set_transform_matrix(Transform2D.IDENTITY)
				for side in [n.node_a, n.node_b]:
					var body = n.get_node_or_null(side) if str(side) != "" else null
					if body is Node2D:
						draw_line(n.global_position, body.global_position, edge, lw)
				draw_circle(n.global_position, 4.0 / maxf(zoom, 0.02), edge)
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
						draw_colored_polygon(area, Color(way, 0.12))
						area.append(area[0])
						draw_polyline(area, way, lw)
				for k in nav.get_outline_count():
					var outline: PackedVector2Array = nav.get_outline(k)
					if outline.size() > 1:
						outline.append(outline[0])
						draw_polyline(outline, way, lw)
			elif (n is GPUParticles2D or n is CPUParticles2D) and host.sel_paths.has(host._path(n)):
				draw_set_transform_matrix(n.get_global_transform())
				var source: Object = n.process_material if n is GPUParticles2D else n
				if source is ParticleProcessMaterial or source is CPUParticles2D:
					var shape: int = source.emission_shape
					var spark: Color = GIZMO_COLOURS["effects"]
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
				draw_line(Vector2.ZERO, n.target_position, edge, lw)
				draw_circle(n.target_position, 3.5 / maxf(zoom, 0.02), edge)
			elif n is Path2D and n.curve != null and n.curve.point_count > 1:
				draw_set_transform_matrix(n.get_global_transform())
				draw_polyline(n.curve.tessellate(), way, lw)
				for i in n.curve.point_count:
					draw_circle(n.curve.get_point_position(i), 4.0 / maxf(zoom, 0.02), way)
			elif n is VisibleOnScreenNotifier2D:
				draw_set_transform_matrix(n.get_global_transform())
				draw_rect(n.rect, edge, false, lw)
			elif n is Camera2D:
				draw_set_transform_matrix(Transform2D.IDENTITY)
				var vw: float = float(ProjectSettings.get_setting("display/window/size/viewport_width", 1152))
				var vh: float = float(ProjectSettings.get_setting("display/window/size/viewport_height", 648))
				var zoom_now := Vector2(maxf(absf(n.zoom.x), 0.01), maxf(absf(n.zoom.y), 0.01))
				var half_size: Vector2 = Vector2(vw, vh) * 0.5 / zoom_now
				var c: Vector2 = n.global_position + n.offset
				if n.anchor_mode == Camera2D.ANCHOR_MODE_FIXED_TOP_LEFT:
					c += half_size
				draw_rect(Rect2(c - half_size, half_size * 2.0), GIZMO_COLOURS["cameras"], false, lw)
		draw_set_transform_matrix(Transform2D.IDENTITY)
		if not inks.has("scripts"):
			return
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
