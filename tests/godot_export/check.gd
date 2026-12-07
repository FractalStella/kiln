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
	check_misc()
	check_settings()
	check_3d_extras()
	check_rig2d()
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
	# Sounds placed on clips become audio tracks when Kiln's engine imports the .glb (KilnSounds, godot/patches/kiln/kiln_gltf.h).
	var sounds := false
	var ap := find(root, "AnimationPlayer") as AnimationPlayer
	if ap != null:
		for clip in ap.get_animation_list():
			var a := ap.get_animation(clip)
			for t in a.get_track_count():
				if a.track_get_type(t) == Animation.TYPE_AUDIO:
					sounds = true
	if not sounds:
		fail(path + " has no audio track for its sounds")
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

# Particles, Screen FX stack, Tiles, WAV loop points, dialogue expressions and Set +=.
func check_misc() -> void:
	var fire: Resource = load("res://kfire.tscn")
	if not fire is PackedScene:
		fail("particle scene with two emitters does not load")
	else:
		var n: Node = (fire as PackedScene).instantiate()
		if n.get_child_count() != 2 or (n.get_child(0) as CPUParticles2D).texture == null or (n.get_child(1) as CPUParticles2D).texture == null:
			fail("particle emitters or their textures missing")
		n.free()
	for f in DirAccess.get_files_at("res://fxstack"):
		if f.ends_with(".tscn"):
			var st: Node = (load("res://fxstack/" + f) as PackedScene).instantiate()
			var rects := 0
			var copies := 0
			for c in st.get_children():
				if c is ColorRect:
					rects += 1
					if rects > 1 and (c.get_index() == 0 or not st.get_child(c.get_index() - 1) is BackBufferCopy):
						fail("Screen FX effect %s reads the screen without a BackBufferCopy before it" % c.name)
				if c is BackBufferCopy:
					copies += 1
			if rects < 2 or copies != rects - 1:
				fail("Screen FX stack: %d effects, %d back buffer copies" % [rects, copies])
			st.free()
	var map: Resource = load("res://kmap.tscn")
	if not map is PackedScene:
		fail("tile map does not load")
	else:
		var m: Node = (map as PackedScene).instantiate()
		var a := m.get_child(0) as TileMapLayer
		var b := m.get_child(1) as TileMapLayer
		if a.name == b.name or a.texture_filter != CanvasItem.TEXTURE_FILTER_NEAREST or not is_equal_approx(b.modulate.a, 0.5) or not is_equal_approx(a.modulate.a, 1.0):
			fail("tile layers: names %s/%s filter %d alpha %.2f" % [a.name, b.name, a.texture_filter, b.modulate.a])
		if a.get_cell_source_id(Vector2i(1, 1)) != 1 or a.get_cell_atlas_coords(Vector2i(1, 1)) != Vector2i(1, 0):
			fail("tile map cell lost its tile")
		var src := a.tile_set.get_source(1) as TileSetAtlasSource
		var img := Image.load_from_file(ProjectSettings.globalize_path("res://kmap_1.png"))
		var reg := src.get_tile_texture_region(Vector2i(1, 0))
		var mid := img.get_pixelv(reg.position + reg.size / 2)
		if reg.size != Vector2i(16, 16) or mid.r < 0.9 or mid.g > 0.1 or img.get_pixel(8, 8).g < 0.9:
			fail("tileset of another tile size: region %s colour %s" % [reg, mid])
		if (a.tile_set.get_source(0) as TileSetAtlasSource).get_tile_data(Vector2i(0, 0), 0).get_collision_polygons_count(0) != 1:
			fail("solid tile lost its collision")
		m.free()
	var w: Resource = load("res://audio/loop.wav")
	if not w is AudioStreamWAV or (w as AudioStreamWAV).loop_mode != AudioStreamWAV.LOOP_FORWARD or (w as AudioStreamWAV).loop_begin != 10 or (w as AudioStreamWAV).loop_end != 150:
		fail("WAV loop points: %s" % [[w.loop_mode, w.loop_begin, w.loop_end] if w is AudioStreamWAV else w])
	var cases: Dictionary = JSON.parse_string(FileAccess.get_file_as_string("res://dialogue/expr_cases.json"))
	var names := PackedStringArray()
	var vals := []
	for k in cases["vars"]:
		names.append(k)
		vals.append(int(cases["vars"][k]) if k == "gold" else cases["vars"][k])
	for c in cases["cases"]:
		var e := Expression.new()
		var ok: bool = e.parse(c["expr"], names) == OK
		if ok:
			e.execute(vals, null, false)
			ok = not e.has_execute_failed()
		if ok != bool(c["ok"]):
			fail("dialogue expression '%s': Kiln says %s, Godot %s" % [c["expr"], "ok" if c["ok"] else "error", "ok" if ok else "error"])
	var script: GDScript = load("res://addons/kiln_dialogue/kiln_dialogue_runner.gd")
	var d: Node = script.new()
	root.add_child(d)
	var said := [""]
	d.line_shown.connect(func(_s, t, _e, _p, _tags): said[0] = t)
	d.load_dialogue("res://dialogue/mix.kdlg")
	d.start("Mix")
	if said[0] != "Hi Bob" or d.get_variable("who") != "Bob":
		fail("dialogue Set text += number: line '%s', who=%s" % [said[0], d.get_variable("who")])
	d.queue_free()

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

# Rig 2D export (rig_fixture in src/export.rs), imported by Kiln's engine (KilnRigImport in godot/patches/kiln/kiln_gltf.h)
func check_rig2d() -> void:
	var sf = load("res://sheet/walk_film.tres")
	if sf == null or absf(sf.get_animation_speed(&"walk") - 23.976) > 0.001: fail("rig2d: sprite sheet .tres fps not kept (23.976)")
	var ps = load("res://rig2d/r.glb")
	if ps == null:
		fail("rig2d: r.glb did not import")
		return
	var sc: Node = ps.instantiate()
	root.add_child(sc)
	var ap: AnimationPlayer = sc.find_children("*", "AnimationPlayer", true, false)[0]
	var want := {"Walk_Cycle": Animation.LOOP_NONE, "a_b": Animation.LOOP_LINEAR, "a_b_2": Animation.LOOP_LINEAR, "jump": Animation.LOOP_NONE}
	for n in want:
		if not ap.has_animation(n): fail("rig2d: clip %s missing (have %s)" % [n, ap.get_animation_list()])
		elif ap.get_animation(n).loop_mode != want[n]: fail("rig2d: clip %s loop mode %d" % [n, ap.get_animation(n).loop_mode])
	var base: Node = ap.get_node(ap.root_node)
	for n in ap.get_animation_list():
		var a: Animation = ap.get_animation(n)
		for t in a.get_track_count():
			if not base.has_node(NodePath(str(a.track_get_path(t)).get_slice(":", 0))): fail("rig2d: %s: unresolved track %s" % [n, a.track_get_path(t)])
	var mats := {}
	for m in sc.find_children("*", "MeshInstance3D", true, false): mats[str(m.name)] = m
	var mat = func(n: String) -> BaseMaterial3D: return mats[n].mesh.surface_get_material(0) if mats.has(n) else null
	if mat.call("mul") == null or mat.call("mul").blend_mode != BaseMaterial3D.BLEND_MODE_MUL or str(mat.call("mul").resource_name).contains("__kiln"): fail("rig2d: multiply layer not BLEND_MODE_MUL / name not cleaned")
	var tc: Color = mat.call("tinted").albedo_color if mat.call("tinted") else Color.BLACK
	if absf(tc.r - 1.0) > 0.02 or absf(tc.g - 0.5) > 0.02 or absf(tc.b - 0.25) > 0.02: fail("rig2d: tint albedo %s, want (1, 0.5, 0.25)" % tc)
	if mats.has("flick") and mats["flick"].mesh.get_blend_shape_count() > 0: fail("rig2d: flicker layer got morph targets")
	var flick_track := false
	var tint_track := false
	var jump: Animation = ap.get_animation("jump") if ap.has_animation("jump") else Animation.new()
	for t in jump.get_track_count():
		var tp := str(jump.track_get_path(t))
		if tp.contains("flick") and tp.contains("albedo_color"): flick_track = jump.track_get_key_count(t) > 1
		if tp.contains("tinted") and tp.contains("albedo_color"):
			var k0: Color = jump.track_get_key_value(t, 0)
			tint_track = true
			if absf(k0.g - tc.g) > 0.02 or absf(k0.b - tc.b) > 0.02: fail("rig2d: tint in the opacity track %s differs from the material's %s (sRGB / linear)" % [k0, tc])
	if not flick_track: fail("rig2d: flicker layer has no albedo_color track")
	if not tint_track: fail("rig2d: fading tinted layer has no albedo_color track")
	for pair in [["clipped", 48, 16], ["masked", 16, 48]]:
		var m = mat.call(pair[0])
		var img: Image = m.albedo_texture.get_image() if m and m.albedo_texture else null
		if img == null:
			fail("rig2d: %s has no texture" % pair[0])
			continue
		if img.is_compressed(): img.decompress()
		if img.get_pixel(pair[1], 32).a > 0.05 or img.get_pixel(pair[2], 32).a < 0.95: fail("rig2d: %s mask / clip not baked (hidden a=%.2f, shown a=%.2f)" % [pair[0], img.get_pixel(pair[1], 32).a, img.get_pixel(pair[2], 32).a])
	if mat.call("fade") == null or mat.call("fade").transparency == BaseMaterial3D.TRANSPARENCY_ALPHA_SCISSOR: fail("rig2d: 50% opacity layer exported as a hard-edge cutout")
	if mat.call("solid") == null or mat.call("solid").transparency != BaseMaterial3D.TRANSPARENCY_ALPHA_SCISSOR: fail("rig2d: opaque layer in cutout mode is not alpha scissor")
	var cam: Camera3D = sc.find_children("*", "Camera3D", true, false)[0]
	var swap: Node3D = sc.find_child("swap", true, false)
	var rest_size := cam.size
	ap.play("jump")
	ap.seek(0.0, true)
	if absf(cam.size - rest_size) > 0.01: fail("rig2d: camera size %.3f at clip start, rest %.3f" % [cam.size, rest_size])
	ap.seek(1.0, true)
	if absf(cam.size - rest_size * 2.0) > 0.02: fail("rig2d: camera size %.3f at clip end, want %.3f" % [cam.size, rest_size * 2.0])
	ap.seek(0.295, true)
	if swap.scale.x < 0.99: fail("rig2d: stepped hide shrinks the layer early (scale %.2f just before the key)" % swap.scale.x)
	ap.seek(0.31, true)
	if swap.scale.x > 0.01: fail("rig2d: layer not hidden after its visibility key (scale %.2f)" % swap.scale.x)
	sc.queue_free()

# 3D regressions: see the "extras" scene in dump_godot_exports
func check_3d_extras() -> void:
	var ps: PackedScene = load("res://levels/extras/extras.tscn")
	if ps == null:
		fail("extras: cannot load")
		return
	var sc: Node = ps.instantiate()
	root.add_child(sc)
	var lv: Node = sc.get_node("Level")
	var mat := func(path: String) -> Material:
		var n := lv.get_node_or_null(path) as MeshInstance3D
		if n == null:
			fail("extras: no mesh at Level/" + path)
			return null
		return n.get_active_material(0)
	var blue = mat.call("Blue")
	var red = mat.call("Red")
	if blue == null or red == null or blue == red or (blue as BaseMaterial3D).albedo_color.b < 0.9 or (red as BaseMaterial3D).albedo_color.r < 0.9:
		fail("extras: two materials named Dup share one .tres")
	elif (blue as BaseMaterial3D).transparency != BaseMaterial3D.TRANSPARENCY_ALPHA_DEPTH_PRE_PASS:
		fail("extras: blend material should use depth pre-pass like the glTF import")
	var painted = mat.call("Painted")
	if painted == null or not (painted as BaseMaterial3D).vertex_color_use_as_albedo:
		fail("extras: painted vertex colours are not used as albedo")
	var glow = mat.call("Glow")
	if glow == null or absf((glow as BaseMaterial3D).emission_energy_multiplier - 4.0) > 0.01 or (glow as BaseMaterial3D).emission.g > 0.6:
		fail("extras: emission strength did not reach Godot: " + str(glow.emission if glow else null) + " " + str(glow.emission_energy_multiplier if glow else null))
	var cut = mat.call("AnimCut")
	if not cut is ShaderMaterial or not (cut as ShaderMaterial).shader.code.contains("cull_disabled") or not (cut as ShaderMaterial).shader.code.contains("ALPHA_SCISSOR_THRESHOLD"):
		fail("extras: animated-texture material lost cutout / double-sided")
	for p in ["Skeleton3D/Body", "Skeleton3D/Arm/Sword", "Skeleton3D/Arm/Shield", "WallCol/Lamp", "Door/Knob"]:
		var m = mat.call(p)
		if m == null or not (m as BaseMaterial3D).rim_enabled:
			fail("extras: material override did not land on " + p)
	var mir := lv.get_node_or_null("Mirrored") as MeshInstance3D
	if mir == null or mir.find_blend_shape_by_name("Blink Left") < 0:
		fail("extras: shape key lost through the Mirror modifier")
	var ap := lv.get_node_or_null("AnimationPlayer") as AnimationPlayer
	if ap == null or not ap.has_animation("Move"):
		fail("extras: no Move clip")
	else:
		var a := ap.get_animation("Move")
		var base: Node = ap.get_node(ap.root_node)
		if a.get_track_count() < 5:
			fail("extras: Move has %d tracks, expected 5" % a.get_track_count())
		for t in a.get_track_count():
			var tp := a.track_get_path(t)
			var target := base.get_node_or_null(NodePath(str(tp).get_slice(":", 0)))
			if target == null:
				fail("extras: track path does not resolve: " + str(tp))
			elif a.track_get_type(t) == Animation.TYPE_BLEND_SHAPE and (target as MeshInstance3D).find_blend_shape_by_name(tp.get_concatenated_subnames()) < 0:
				fail("extras: blend shape track does not resolve: " + str(tp))
	sc.queue_free()
