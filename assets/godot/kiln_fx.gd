@tool
extends Node3D
# Kiln FX - the screen effects of a Kiln .glb, exactly as Kiln draws them. The <name>.tscn saved next to the .glb already has this script on its root: drag that scene into yours.
# How it works: a copy of the model is rendered on its own (with real transparency) into a SubViewport, every effect runs as one pass on that picture (each reads the pass before it,
# like Kiln's compositor), and the result is shown on a plane the size of the Kiln canvas where the model was. So the look does not depend on the camera angle, the sky or the lights.
# The original model stays in the scene (hidden) and drives the copy: every frame its final pose (bone poses, node transforms, visibility, blend shapes) is copied over,
# so anything that moves the original shows - AnimationPlayer blends and queues, AnimationTree, tweens, your own scripts. Material overrides (fades, tints) are copied too.
# Animate and edit the original as usual; never touch the copy under Kiln_FX_Render.

const MAX_WIDTH := 1920
var _model: Node3D = null
var _quad: Node3D = null
var _pairs: Array = []   # [original Node3D, copy Node3D]
var _skels: Array = []   # [original Skeleton3D, copy Skeleton3D]
var _meshes: Array = []   # [original MeshInstance3D, copy MeshInstance3D]

## Sounds placed on Kiln timelines play on this audio bus.
@export var sfx_bus: StringName = &"Master"
## Positional sounds (AudioStreamPlayer3D at this node) instead of flat ones.
@export var sfx_3d := false
## Also play the sounds while previewing animations in the editor.
@export var sfx_in_editor := false
var _sfx := {}   # clip name -> [[time, stream, volume, pitch semitones, random pitch]]
var _sfx_ap: AnimationPlayer = null
var _sfx_players: Array = []
var _sfx_next := 0
var _sfx_anim := ""
var _sfx_pos := -1.0

func _ready() -> void:
	process_priority = 1000   # after the animation players / trees of this frame
	_build()
	_build_sfx()

func _is_fx(n: Node) -> bool:
	if n is MeshInstance3D and n.has_meta("extras"):
		var ex = n.get_meta("extras")
		return typeof(ex) == TYPE_DICTIONARY and ex.has("kiln_fx")
	return false

func _find_fx(n: Node) -> Node:
	for c in n.get_children():
		if _is_fx(c):
			return c
		var r := _find_fx(c)
		if r != null:
			return r
	return null

# pair every node of the original with its twin in the copy (same names, same tree); the copy's own animation players / trees are switched off
func _pair(o: Node, c: Node) -> void:
	for oc in o.get_children():
		var cc := c.get_node_or_null(NodePath(oc.name))
		if cc == null:
			continue
		if cc is AnimationMixer:
			(cc as AnimationMixer).active = false
		elif oc is Skeleton3D and cc is Skeleton3D:
			_skels.append([oc, cc])
			_pairs.append([oc, cc])
		elif oc is Node3D and cc is Node3D:
			_pairs.append([oc, cc])
			if oc is MeshInstance3D and cc is MeshInstance3D:
				_meshes.append([oc, cc])
		_pair(oc, cc)

func _build() -> void:
	var old := get_node_or_null("Kiln_FX_Render")
	if old != null:
		old.free()
	var fx := _find_fx(self)
	if fx == null:
		return
	var info: Dictionary = fx.get_meta("extras")["kiln_fx"]
	var cw := float(info["canvas_units"][0])
	var chh := float(info["canvas_units"][1])
	var sx := mini(int(info["canvas_px"][0]), MAX_WIDTH)
	var size := Vector2i(sx, maxi(int(round(float(sx) * chh / cw)), 8))
	var model: Node = fx
	while model.get_parent() != self:
		model = model.get_parent()
	var masks: Texture2D = null
	var fx_mesh: MeshInstance3D = fx as MeshInstance3D
	if fx_mesh.mesh != null:
		var mm: Material = fx_mesh.mesh.surface_get_material(0)
		var base_material: BaseMaterial3D = mm as BaseMaterial3D
		if base_material != null and base_material.albedo_texture != null:
			masks = base_material.albedo_texture
	var holder := Node.new()
	holder.name = "Kiln_FX_Render"
	add_child(holder)
	# 1) the model, rendered alone with transparency: one picture per slice (the layers between two effect layers; an effect layer only changes what is below it)
	var n_slices := mini(int(info.get("slices", 1)), 20)
	var vp0 := _slice_view(holder, size, chh, 0, null)
	vp0.own_world_3d = true
	var copy := model.duplicate()
	if copy is Node3D:
		(copy as Node3D).transform = Transform3D.IDENTITY
	vp0.add_child(copy)
	if n_slices > 1:
		_set_slices(copy)
	var slices: Array[Texture2D] = [vp0.get_texture()]
	for k in range(1, n_slices):
		slices.append(_slice_view(holder, size, chh, k, vp0.find_world_3d()).get_texture())
	_pairs.clear()
	_skels.clear()
	_meshes.clear()
	_pair(model, copy)
	_model = model if model is Node3D else null
	_hide_original(model)
	# 2) the effects, one pass each
	var cur: Texture2D = slices[0]
	var base: Texture2D = cur
	for p in info["passes"]:
		var t := str(p["t"])
		if t == "over" and int(p["slice"]) >= n_slices:
			continue
		var vp := SubViewport.new()
		vp.size = size
		vp.transparent_bg = true
		vp.use_hdr_2d = true   # keeps values above 1 between passes, like Kiln's float targets
		vp.disable_3d = true
		vp.render_target_update_mode = SubViewport.UPDATE_ALWAYS
		holder.add_child(vp)
		var cr := ColorRect.new()
		cr.size = Vector2(size)
		var sh := Shader.new()
		sh.code = OVER_SHADER if t == "over" else str(p["shader"])
		var mat := ShaderMaterial.new()
		mat.shader = sh
		if t == "over":
			mat.set_shader_parameter("fx_top", slices[int(p["slice"])])
		mat.set_shader_parameter("fx_screen", cur)
		mat.set_shader_parameter("fx_base", base)
		if masks != null:
			mat.set_shader_parameter("fx_masks", masks)
		cr.material = mat
		vp.add_child(cr)
		cur = vp.get_texture()
		if t != "fx":
			base = cur
	# 3) the result on a plane the size of the canvas, where the model is
	var quad := MeshInstance3D.new()
	quad.name = "Kiln_FX_Plane"
	var qm := QuadMesh.new()
	qm.size = Vector2(cw, chh)
	quad.mesh = qm
	# the passes work on display (sRGB) values like Kiln; Forward+ / Mobile render 3D in linear light, so the plane decodes them there
	var m := ShaderMaterial.new()
	var psh := Shader.new()
	psh.code = PLANE_SHADER.replace("DECODE", "true" if RenderingServer.get_current_rendering_method() != "gl_compatibility" else "false")
	m.shader = psh
	m.set_shader_parameter("tex", cur)
	quad.material_override = m
	quad.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	if model is Node3D:
		quad.transform = (model as Node3D).transform
	add_child(quad)
	_quad = quad

const PLANE_SHADER := "shader_type spatial;\nrender_mode unshaded, cull_disabled, blend_premul_alpha, depth_draw_never, shadows_disabled;\nuniform sampler2D tex : filter_linear, repeat_disable;\nvec3 lin(vec3 c) { return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(vec3(0.04045), c)); }\nvoid fragment() {\n\tvec4 c = texture(tex, UV);\n\tvec3 rgb = clamp(c.rgb / max(c.a, 0.0001), vec3(0.0), vec3(1.0));\n\tif (DECODE) { rgb = lin(max(rgb, vec3(0.0))); }\n\tALBEDO = rgb * c.a;\n\tALPHA = c.a;\n}\n"
const OVER_SHADER := "shader_type canvas_item;\nrender_mode blend_premul_alpha;\nuniform sampler2D fx_screen : repeat_disable, filter_linear;\nuniform sampler2D fx_top : repeat_disable, filter_linear;\nvoid fragment() {\n\tvec4 b = textureLod(fx_screen, UV, 0.0);\n\tvec4 t = textureLod(fx_top, UV, 0.0);\n\tCOLOR = t + b * (1.0 - t.a);\n}\n"

# one picture of the model copy: only the meshes of slice k (render layer k + 1)
func _slice_view(holder: Node, size: Vector2i, chh: float, k: int, world: World3D) -> SubViewport:
	var vp := SubViewport.new()
	vp.size = size
	vp.transparent_bg = true
	vp.msaa_3d = Viewport.MSAA_4X
	vp.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	if world != null:
		vp.world_3d = world
	holder.add_child(vp)
	var cam := Camera3D.new()
	cam.projection = Camera3D.PROJECTION_ORTHOGONAL
	cam.keep_aspect = Camera3D.KEEP_HEIGHT
	cam.size = chh
	cam.position = Vector3(0, 0, 10)
	cam.cull_mask = 1 << k
	vp.add_child(cam)
	cam.current = true
	return vp

func _set_slices(n: Node) -> void:
	if n is VisualInstance3D:
		var k := 0
		if n.has_meta("extras"):
			var ex = n.get_meta("extras")
			if typeof(ex) == TYPE_DICTIONARY and ex.has("kiln_slice"):
				k = mini(int(ex["kiln_slice"]), 19)
		(n as VisualInstance3D).layers = 1 << k
	for c in n.get_children():
		_set_slices(c)

# the original model keeps running (it is what the game moves and animates) but is not drawn: the plane shows it
func _hide_original(n: Node) -> void:
	if n is MeshInstance3D:
		RenderingServer.instance_set_visible((n as MeshInstance3D).get_instance(), false)
	for c in n.get_children():
		_hide_original(c)

# ---- sounds: the Kiln_SFX node's table {folder, clips: {clip: [{t, file, vol, pitch, rand}]}}; files sit in <folder>/ next to this script.
# Played when the original model's AnimationPlayer passes their time (loops, clip changes and blends included).
func _find_meta(n: Node, key: String) -> Node:
	if n.has_meta("extras"):
		var ex = n.get_meta("extras")
		if typeof(ex) == TYPE_DICTIONARY and ex.has(key):
			return n
	for c in n.get_children():
		if c.name == "Kiln_FX_Render":
			continue
		var r := _find_meta(c, key)
		if r != null:
			return r
	return null

func _find_ap(n: Node) -> AnimationPlayer:
	if n is AnimationPlayer:
		return n
	for c in n.get_children():
		if c.name == "Kiln_FX_Render":
			continue
		var r := _find_ap(c)
		if r != null:
			return r
	return null

func _build_sfx() -> void:
	for p in _sfx_players:
		if is_instance_valid(p):
			p.queue_free()
	_sfx_players.clear()
	_sfx.clear()
	var m := _find_meta(self, "kiln_sfx")
	if m == null:
		return
	var info: Dictionary = m.get_meta("extras")["kiln_sfx"]
	var base: String = get_script().resource_path.get_base_dir() + "/" + str(info["folder"]) + "/"
	var streams := {}
	for clip in info["clips"]:
		var list := []
		for e in info["clips"][clip]:
			var f := str(e["file"])
			if not streams.has(f):
				streams[f] = load(base + f) if ResourceLoader.exists(base + f) else null
				if streams[f] == null:
					push_warning("Kiln: sound file missing: " + base + f)
			if streams[f] != null:
				list.append([float(e["t"]), streams[f], float(e["vol"]), float(e["pitch"]), float(e["rand"])])
		_sfx[str(clip).trim_suffix("-loop").trim_suffix("_loop")] = list   # Godot's importer drops the suffix from the animation's name
	_sfx_ap = _find_ap(self)
	for i in 8:
		var p: Node = AudioStreamPlayer3D.new() if sfx_3d else AudioStreamPlayer.new()
		p.set("bus", sfx_bus)
		add_child(p)
		_sfx_players.append(p)

func _sfx_tick() -> void:
	if _sfx.is_empty() or _sfx_ap == null or not is_instance_valid(_sfx_ap):
		return
	if Engine.is_editor_hint() and not sfx_in_editor:
		return
	if not _sfx_ap.is_playing():
		_sfx_anim = ""
		return
	var a := String(_sfx_ap.current_animation)
	var pos := _sfx_ap.current_animation_position
	if a != _sfx_anim:   # a clip that just started also fires its sounds at time 0
		_sfx_anim = a
		_sfx_pos = pos - 0.0001 if pos < 0.1 else pos
	var list = _sfx.get(a, _sfx.get(a.trim_suffix("-once").trim_suffix("-loop").trim_suffix("_loop"), null))   # "-once": clips kiln_rig_import.gd did not rename
	if list != null and pos != _sfx_pos:
		for e in list:
			var t: float = e[0]
			var hit := (t > _sfx_pos and t <= pos) if pos >= _sfx_pos else (t > _sfx_pos or t <= pos)   # wrapped around the loop
			if hit:
				_sfx_play(e)
	_sfx_pos = pos

func _sfx_play(e: Array) -> void:
	var p = _sfx_players[_sfx_next % _sfx_players.size()]
	_sfx_next += 1
	p.stream = e[1]
	p.volume_db = linear_to_db(maxf(e[2], 0.0001))
	p.pitch_scale = pow(2.0, (e[3] + randf_range(-e[4], e[4])) / 12.0)
	p.play()

func _process(_d: float) -> void:
	_sfx_tick()
	for p in _pairs:
		var o: Node3D = p[0]
		var c: Node3D = p[1]
		if not is_instance_valid(o) or not is_instance_valid(c):
			continue
		c.transform = o.transform
		c.visible = o.visible
	for s in _skels:
		var o: Skeleton3D = s[0]
		var c: Skeleton3D = s[1]
		if not is_instance_valid(o) or not is_instance_valid(c):
			continue
		for i in mini(o.get_bone_count(), c.get_bone_count()):
			c.set_bone_pose_position(i, o.get_bone_pose_position(i))
			c.set_bone_pose_rotation(i, o.get_bone_pose_rotation(i))
			c.set_bone_pose_scale(i, o.get_bone_pose_scale(i))
	for m in _meshes:
		var o: MeshInstance3D = m[0]
		var c: MeshInstance3D = m[1]
		if not is_instance_valid(o) or not is_instance_valid(c):
			continue
		# blend shapes: mesh-deform keys, and the far-away "hide" shape that switches skinned layers off
		for i in mini(o.get_blend_shape_count(), c.get_blend_shape_count()):
			var w := o.get_blend_shape_value(i)
			if c.get_blend_shape_value(i) != w:
				c.set_blend_shape_value(i, w)
		if c.material_override != o.material_override:
			c.material_override = o.material_override
		for i in mini(o.get_surface_override_material_count(), c.get_surface_override_material_count()):
			var om := o.get_surface_override_material(i)
			if c.get_surface_override_material(i) != om:
				c.set_surface_override_material(i, om)
	if _quad != null and _model != null and is_instance_valid(_model):
		_quad.transform = _model.transform   # the plane follows the model when the game moves it
