extends SceneTree
# Loads everything Kiln exported and checks the results on the nodes. Prints FAIL lines; see run.sh.
var fails := 0
var checked := {"gd": 0, "gdshader": 0, "tscn": 0, "tres": 0}

func fail(msg: String) -> void:
	fails += 1
	print("FAIL ", msg)

func walk(dir: String, out: Array[String]) -> void:
	for f in DirAccess.get_files_at(dir):
		out.append(dir.path_join(f))
	for d in DirAccess.get_directories_at(dir):
		if not d.begins_with("."):
			walk(dir.path_join(d), out)

func all_nodes(n: Node, out: Array[Node]) -> void:
	out.append(n)
	for c in n.get_children():
		all_nodes(c, out)

func find(root: Node, part: String) -> Node:
	var l: Array[Node] = []
	all_nodes(root, l)
	for n in l:
		if String(n.name).contains(part):
			return n
	return null

func _init() -> void:
	var files: Array[String] = []
	walk("res://", files)
	for f in files:
		var ext := f.get_extension()
		if not checked.has(ext) or f.ends_with("check.gd") or (f.contains("addons/") and not f.contains("/example/")):
			continue
		# the post-import script and editor plugins only exist in the editor: run.sh checks those with --editor
		if f.ends_with("kiln_post_import.gd"):
			continue
		var r: Resource = load(f)
		if r == null:
			fail("cannot load " + f)
			continue
		checked[ext] += 1
		if r is GDScript and not (r as GDScript).can_instantiate():
			fail("script does not compile " + f)
		if r is Shader:
			var sh := r as Shader
			if sh.get_shader_uniform_list().is_empty() and sh.code.contains("uniform "):
				fail("shader has no uniforms after compiling " + f)
			var m := ShaderMaterial.new()
			m.shader = sh
		if r is PackedScene:
			var inst: Node = (r as PackedScene).instantiate()
			if inst == null:
				fail("cannot instantiate " + f)
			else:
				inst.free()
	check_level("res://levels/lobby/lobby.tscn", true)
	check_level("res://levels/noenv/noenv.tscn", false)
	var sf: Resource = load("res://sheet/walk.tres")
	if not sf is SpriteFrames or (sf as SpriteFrames).get_frame_count("walk") != 2 or (sf as SpriteFrames).get_frame_texture("walk", 0) == null:
		fail("sprite frames do not reach the sheet")
	var mat: Resource = load("res://library/materials/anim.tres")
	if not mat is ShaderMaterial or (mat as ShaderMaterial).shader == null:
		fail("library animated material has no shader")
	await run_live()
	check_settings()
	print("CHECKED ", checked)
	print("FAILS ", fails)
	quit(1 if fails > 0 else 0)

func check_level(path: String, env: bool) -> void:
	var ps: PackedScene = load(path)
	if ps == null:
		fail("cannot load " + path)
		return
	var root: Node = ps.instantiate()
	if root == null:
		fail("cannot instantiate " + path)
		return
	if (find(root, "WorldEnvironment") != null) != env:
		fail(path + " WorldEnvironment should be " + str(env))
	if (find(root, "Sun") != null) != env:
		fail(path + " Sun should be " + str(env))
	if env and (find(root, "WorldEnvironment") as WorldEnvironment).environment == null:
		fail(path + " has no environment resource")
	if env:
		var e: Environment = (find(root, "WorldEnvironment") as WorldEnvironment).environment
		if e != null and e.fog_enabled and e.fog_mode == Environment.FOG_MODE_DEPTH and not is_equal_approx(e.fog_density, 0.8):
			fail(path + " depth fog strength should be 0.8, is %.2f" % e.fog_density)
		if e != null:
			var want := {"fog_depth_curve": 2.0, "fog_light_energy": 1.5, "fog_sun_scatter": 0.3, "fog_aerial_perspective": 0.2, "fog_sky_affect": 0.7, "fog_height": 1.0, "fog_height_density": 0.1, "volumetric_fog_density": 0.07, "volumetric_fog_anisotropy": 0.4, "volumetric_fog_length": 80.0}
			for k in want:
				if not is_equal_approx(float(e.get(k)), float(want[k])):
					fail(path + " " + k + " should be " + str(want[k]) + ", is " + str(e.get(k)))
			if not e.volumetric_fog_enabled or e.volumetric_fog_temporal_reprojection_enabled:
				fail(path + " volumetric switches did not reach Godot")
	for pair in [["Anim_Cube", 0], ["Book_Cube", 0], ["Kid", 0]]:
		var n := find(root, pair[0]) as MeshInstance3D
		if n == null:
			fail(path + " no mesh " + str(pair[0]))
			continue
		var m := n.get_surface_override_material(pair[1])
		if not m is ShaderMaterial or (m as ShaderMaterial).shader == null:
			fail(path + " " + str(pair[0]) + " has no shader material on its surface")
		elif (m as ShaderMaterial).get_shader_parameter("albedo_tex") == null:
			fail(path + " " + str(pair[0]) + " shader has no texture")
	var mixed := find(root, "Mixed") as MeshInstance3D
	if mixed == null:
		fail(path + " no Mixed")
	else:
		var shaders := 0
		for i in mixed.mesh.get_surface_count():
			if mixed.get_surface_override_material(i) is ShaderMaterial:
				shaders += 1
		if shaders != 2 or mixed.mesh.get_surface_count() != 3:
			fail(path + " Mixed: %d shader surfaces of %d" % [shaders, mixed.mesh.get_surface_count()])
	var wall := find(root, "Wall")
	if wall == null or find(wall, "StaticBody") == null and find(root.get_node("Level"), "StaticBody") == null:
		fail(path + " Wall has no collider")
	if find(root, "Uncut") != null:
		fail(path + " uncut hole shape was exported")
	var l: Array[Node] = []
	all_nodes(root, l)
	var fogs := 0
	var bodies := 0
	for n in l:
		if n is FogVolume:
			fogs += 1
			if (n as FogVolume).material == null:
				fail(path + " fog volume has no material")
		if n is CollisionShape3D and (n as CollisionShape3D).shape == null:
			fail(path + " collision shape is empty: " + String(n.get_path()))
		if n is StaticBody3D:
			bodies += 1
		if n is MeshInstance3D and String(n.name).begins_with("Hidden"):
			fail(path + " collider-only mesh is visible: " + String(n.name))
	if fogs != 5:
		fail(path + " expected 5 fog volumes, got %d" % fogs)
	var shapes := {"Fog_Box": RenderingServer.FOG_VOLUME_SHAPE_BOX, "Fog_Ball": RenderingServer.FOG_VOLUME_SHAPE_ELLIPSOID, "Fog_Cone": RenderingServer.FOG_VOLUME_SHAPE_CONE, "Fog_Cylinder": RenderingServer.FOG_VOLUME_SHAPE_CYLINDER}
	for k in shapes:
		var fv := find(root, k).get_node_or_null("Fog") as FogVolume if find(root, k) != null else null
		if fv == null or fv.shape != shapes[k]:
			fail(path + " " + k + " has the wrong fog shape")
		elif k == "Fog_Ball" and (fv.material as FogMaterial).height_falloff != 0.5:
			fail(path + " fog wall height falloff did not reach Godot")
	if bodies < 4:
		fail(path + " expected at least 4 static bodies, got %d" % bodies)
	if root.get_script() == null:
		fail(path + " root is missing kiln_fx.gd for its sounds")
	root.free()

# Scenes in the running tree, so their scripts actually execute (load errors alone would miss runtime mistakes).
func run_live() -> void:
	for path in ["res://levels/lobby/lobby.tscn", "res://rig/m.tscn", "res://fxstack/stack.tscn"]:
		var ps: PackedScene = load(path)
		if ps == null:
			fail("cannot load " + path)
			continue
		var n := ps.instantiate()
		root.add_child(n)
		for i in 5:
			await process_frame
		n.queue_free()
		await process_frame
	var fx: Node = (load("res://levels/lobby/lobby.tscn") as PackedScene).instantiate()
	root.add_child(fx)
	var player := find(fx, "AnimationPlayer") as AnimationPlayer
	if player == null or player.get_animation_list().is_empty():
		fail("lobby has no AnimationPlayer with its clip")
	else:
		var heard := false
		player.play(player.get_animation_list()[0])
		for i in 90:
			await create_timer(0.02).timeout
			var l: Array[Node] = []
			all_nodes(fx, l)
			for n in l:
				if (n is AudioStreamPlayer or n is AudioStreamPlayer3D) and n.stream != null and n.playing:
					heard = true
		if not heard:
			fail("the clip's sound event never played")
	fx.queue_free()
	await process_frame
	# post-import really ran during --import (run.sh sets it as the .glb's root script)
	var imported: Node = (load("res://levels/lobby/lobby.glb") as PackedScene).instantiate()
	var wall := find(imported, "Wall") as MeshInstance3D
	var wm := wall.mesh.surface_get_material(0) as BaseMaterial3D if wall != null else null
	if wm == null or wm.texture_filter != BaseMaterial3D.TEXTURE_FILTER_NEAREST_WITH_MIPMAPS:
		fail("post-import script did not set the nearest filter")
	imported.free()
	await play_dialogue()

func play_dialogue() -> void:
	var script: GDScript = load("res://addons/kiln_dialogue/kiln_dialogue_runner.gd")
	var d: Node = script.new()
	root.add_child(d)
	var lines := [0]
	var choices := [0]
	var finished := [false]
	d.line_shown.connect(func(_s, _t, _e, _p, _tags): lines[0] += 1)
	d.choices_shown.connect(func(_o): choices[0] += 1)
	d.dialogue_finished.connect(func(): finished[0] = true)
	if not d.load_dialogue("res://dialogue/story.kdlg"):
		fail("dialogue does not load")
		return
	var names: PackedStringArray = d.get_graph_names()
	if names.is_empty():
		fail("dialogue has no conversations")
		return
	d.start(names[0])
	for step in 500:
		if finished[0] or not d.is_running():
			break
		if d.state == d.State.CHOICE:
			d.choose(0)
		elif d.state == d.State.WAIT:
			d.advance()
		else:
			d.advance()
		await process_frame
	if lines[0] == 0:
		fail("dialogue showed no lines")
	if not finished[0]:
		fail("dialogue never finished after %d lines" % lines[0])
	print("DIALOGUE lines=", lines[0], " choices=", choices[0])
	d.queue_free()
	var box: Node = (load("res://addons/kiln_dialogue/example/dialogue_box.tscn") as PackedScene).instantiate()
	box.set("dialogue_file", "res://dialogue/story.kdlg")
	root.add_child(box)
	for i in 5:
		await process_frame
	box.queue_free()
	await process_frame

func check_settings() -> void:
	var f := FileAccess.open("res://expected.json", FileAccess.READ)
	var want: Dictionary = JSON.parse_string(f.get_as_text())
	var root: Node = (load("res://levels/allset/allset.tscn") as PackedScene).instantiate()
	var we := find(root, "WorldEnvironment") as WorldEnvironment
	var env: Environment = we.environment
	compare("Environment", env, Environment.new(), want["env"])
	compare("ProceduralSkyMaterial", env.sky.sky_material, ProceduralSkyMaterial.new(), want["sky"])
	compare("CameraAttributes", we.camera_attributes, CameraAttributesPractical.new(), want["cam_attr"])
	compare("Sun", find(root, "Sun"), DirectionalLight3D.new(), want["sun"])
	compare("Omni", find(root, "TheLamp"), OmniLight3D.new(), want["omni"])
	compare("Camera", find(root, "TheCam"), Camera3D.new(), want["camera"])
	var wall := find(root, "Wall") as MeshInstance3D
	compare("Mesh", wall, MeshInstance3D.new(), want["mesh"])
	compare("Material", wall.get_surface_override_material(0), StandardMaterial3D.new(), want["mat"])
	var box := find(root, "Fog_Box").get_node("Fog") as FogVolume
	if (box.material as FogMaterial).density_texture == null:
		fail("fog wall density noise did not reach Godot")
	var ps: Environment = load("res://levels/phys_env.tres")
	compare("PhysicalSky", ps.sky.sky_material, PhysicalSkyMaterial.new(), want["phys"])
	var lf := FileAccess.open("res://links.json", FileAccess.READ)
	var lk: Dictionary = JSON.parse_string(lf.get_as_text())
	linked("Environment", env, lk["env"])
	linked("Sky", env.sky.sky_material, lk["sky"])
	linked("Sun", find(root, "Sun"), lk["sun"])
	linked("WorldEnvironment", we, lk["we"])
	linked("Material", wall.get_surface_override_material(0), lk["mat"])
	linked("Mesh", wall, lk["mesh"])
	linked("Omni", find(root, "TheLamp"), lk["omni"])
	linked("Camera", find(root, "TheCam"), lk["camera"])
	linked("PhysicalSky", (load("res://levels/skies/phys.tres") as Environment).sky.sky_material, lk["sky_phys"])
	var pe: Environment = load("res://levels/skies/pano.tres")
	linked("PanoramaSky", pe.sky.sky_material, lk["sky_pano"])
	if not pe.sky.sky_material is PanoramaSkyMaterial or not is_equal_approx(pe.sky.sky_material.energy_multiplier, 2.0):
		fail("panorama sky settings did not reach Godot")
	root.free()

func linked(tag: String, obj: Object, names: Array) -> void:
	var ok := 0
	for n in names:
		var v = obj.get(n) if obj != null else null
		if v == null or (v is AABB and v.size == Vector3.ZERO) or (v is Vector2 and v == Vector2.ZERO):
			fail(tag + "." + n + " link did not reach Godot")
		else:
			ok += 1
	print("LINKS ", tag, " ", ok, "/", names.size())

func compare(tag: String, obj: Object, fresh: Object, names: Array) -> void:
	if obj == null:
		fail(tag + ": object missing")
		return
	var ok := 0
	for n in names:
		# set on purpose in the test's material, or only readable with Physical Light Units on in the project
		if n == "emission_intensity" or n == "proximity_fade_enabled" or n == "proximity_fade_distance":
			continue
		if obj.get(n) == fresh.get(n):
			fail(tag + "." + n + " stayed at its default: " + str(obj.get(n)))
		else:
			ok += 1
	print("SETTINGS ", tag, " ", ok, "/", names.size())
	if fresh is Node:
		(fresh as Node).free()
