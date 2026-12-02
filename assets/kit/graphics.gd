extends Node

## Graphics quality for players and shader warm-up for loading screens.
## The presets come from kiln/graphics.json, written by Project > Graphics in Kiln: Low, Medium, High, Ultra, Mobile, Web and Pixel art.
## [method apply] changes the running game at once (anti-aliasing, 3D scale, shadows, ambient occlusion, reflections, fog, global illumination,
## texture sharpness, level of detail) and remembers the choice in the player's settings. The renderer itself (Forward+, Mobile, Compatibility) can only change on the next start.
## [method warm_up] draws materials once while a loading screen is up, so the graphics card compiles their shaders before the player sees them.

## Emitted after a preset was applied.
signal applied(preset: String)

const DATA_PATH := "res://kiln/graphics.json"
const SETTING := "graphics_quality"

var presets := {}


func _ready() -> void:
	if get_tree().has_signal("scene_changed"):
		get_tree().connect("scene_changed", func() -> void: apply_environment())
	reload()
	var save := get_node_or_null("/root/KilnSave")
	var chosen := str(save.get_setting(SETTING, "")) if save != null else ""
	if chosen != "" and presets.has(chosen):
		apply(chosen, false)


## Re-reads kiln/graphics.json.
func reload() -> void:
	presets.clear()
	if not FileAccess.file_exists(DATA_PATH):
		return
	var parsed: Variant = JSON.parse_string(FileAccess.get_file_as_string(DATA_PATH))
	if parsed is Dictionary and parsed.get("presets") is Dictionary:
		presets = parsed["presets"]


## The preset names in the order the Kiln project lists them.
func names() -> Array:
	return presets.keys()


## The preset the player chose, or an empty string.
func current() -> String:
	var save := get_node_or_null("/root/KilnSave")
	return str(save.get_setting(SETTING, "")) if save != null else ""


func _number(settings: Dictionary, key: String, fallback: float) -> float:
	return float(settings[key]) if settings.has(key) and str(settings[key]).is_valid_float() else fallback


func _flag(settings: Dictionary, key: String, fallback: bool) -> bool:
	return str(settings[key]) == "true" if settings.has(key) else fallback


## Applies a preset to the running game and, when [param remember] is true, stores it in the player's settings. Returns false for an unknown preset.
func apply(preset: String, remember: bool = true) -> bool:
	if not presets.has(preset):
		return false
	var s: Dictionary = presets[preset]
	var viewport := get_viewport()
	var aa := "rendering/anti_aliasing/quality/"
	if s.has(aa + "msaa_3d"):
		viewport.msaa_3d = int(_number(s, aa + "msaa_3d", 0)) as Viewport.MSAA
	if s.has(aa + "msaa_2d"):
		viewport.msaa_2d = int(_number(s, aa + "msaa_2d", 0)) as Viewport.MSAA
	if s.has(aa + "screen_space_aa"):
		viewport.screen_space_aa = int(_number(s, aa + "screen_space_aa", 0)) as Viewport.ScreenSpaceAA
	if s.has(aa + "use_taa"):
		viewport.use_taa = _flag(s, aa + "use_taa", false)
	if s.has(aa + "use_debanding"):
		viewport.use_debanding = _flag(s, aa + "use_debanding", false)
	if s.has("rendering/scaling_3d/mode"):
		viewport.scaling_3d_mode = int(_number(s, "rendering/scaling_3d/mode", 0)) as Viewport.Scaling3DMode
	if s.has("rendering/scaling_3d/scale"):
		viewport.scaling_3d_scale = clampf(_number(s, "rendering/scaling_3d/scale", 1.0), 0.25, 2.0)
	if s.has("rendering/mesh_lod/lod_change/threshold_pixels"):
		viewport.mesh_lod_threshold = _number(s, "rendering/mesh_lod/lod_change/threshold_pixels", 1.0)
	if s.has("rendering/occlusion_culling/use_occlusion_culling"):
		viewport.use_occlusion_culling = _flag(s, "rendering/occlusion_culling/use_occlusion_culling", false)
	if s.has("rendering/textures/default_filters/anisotropic_filtering_level"):
		viewport.anisotropic_filtering_level = int(_number(s, "rendering/textures/default_filters/anisotropic_filtering_level", 2)) as Viewport.AnisotropicFiltering
	var shadows := "rendering/lights_and_shadows/"
	if s.has(shadows + "positional_shadow/atlas_size"):
		viewport.positional_shadow_atlas_size = int(_number(s, shadows + "positional_shadow/atlas_size", 4096))
	if s.has(shadows + "directional_shadow/size"):
		RenderingServer.directional_shadow_atlas_set_size(int(_number(s, shadows + "directional_shadow/size", 4096)), false)
	if s.has(shadows + "directional_shadow/soft_shadow_filter_quality"):
		RenderingServer.directional_soft_shadow_filter_set_quality(int(_number(s, shadows + "directional_shadow/soft_shadow_filter_quality", 2)) as RenderingServer.ShadowQuality)
	if s.has(shadows + "positional_shadow/soft_shadow_filter_quality"):
		RenderingServer.positional_soft_shadow_filter_set_quality(int(_number(s, shadows + "positional_shadow/soft_shadow_filter_quality", 2)) as RenderingServer.ShadowQuality)
	var env := "rendering/environment/"
	if s.has(env + "ssao/quality"):
		RenderingServer.environment_set_ssao_quality(int(_number(s, env + "ssao/quality", 1)) as RenderingServer.EnvironmentSSAOQuality, _flag(s, env + "ssao/half_size", true), 0.5, 2, 50.0, 300.0)
	if s.has(env + "ssr/roughness_quality"):
		RenderingServer.environment_set_ssr_roughness_quality(int(_number(s, env + "ssr/roughness_quality", 1)) as RenderingServer.EnvironmentSSRRoughnessQuality)
	if s.has(env + "volumetric_fog/volume_size"):
		RenderingServer.environment_set_volumetric_fog_volume_size(int(_number(s, env + "volumetric_fog/volume_size", 64)), int(_number(s, env + "volumetric_fog/volume_depth", 64)))
	if s.has("rendering/global_illumination/sdfgi/probe_ray_count"):
		RenderingServer.environment_set_sdfgi_ray_count(int(_number(s, "rendering/global_illumination/sdfgi/probe_ray_count", 1)) as RenderingServer.EnvironmentSDFGIRayCount)
	_environment_settings = {}
	for key in ["ssao", "glow", "ssr", "ssil", "sdfgi", "volumetric_fog"]:
		if s.has("kiln/env/" + key):
			_environment_settings[key] = _flag(s, "kiln/env/" + key, true)
	apply_environment()
	if remember:
		var save := get_node_or_null("/root/KilnSave")
		if save != null:
			save.set_setting(SETTING, preset)
	applied.emit(preset)
	return true


var _environment_settings := {}


## Switches ambient occlusion, glow, reflections, SSIL, SDFGI and volumetric fog on every WorldEnvironment of the
## current scene to match the chosen preset (only effects a preset turns off are turned off; on keeps your scene's choice).
func apply_environment(root: Node = null) -> int:
	if _environment_settings.is_empty():
		return 0
	var scene := root if root != null else (get_tree().current_scene if is_inside_tree() else null)
	if scene == null:
		return 0
	var changed := 0
	var holders: Array = scene.find_children("*", "WorldEnvironment", true, false)
	if scene is WorldEnvironment:
		holders.append(scene)
	for holder in holders:
		var env: Environment = holder.environment
		if env == null:
			continue
		for key in _environment_settings:
			var prop: String = key + "_enabled"
			if not _environment_settings[key] and env.get(prop) == true:
				env.set(prop, false)
				changed += 1
	return changed


## Every material a scene (and what it loads) uses, found without loading the scene into the tree.
func materials_in(scene_path: String) -> Array:
	var out: Array = []
	for dep in ResourceLoader.get_dependencies(scene_path):
		var path := dep.get_slice("::", 2) if dep.contains("::") else dep
		if path.ends_with(".tres") or path.ends_with(".res") or path.ends_with(".material") or path.ends_with(".gdshader"):
			out.append(path)
	return out


## Draws each material once on a hidden quad so its shaders compile now. [param materials] holds Material resources or paths to materials/shaders.
## Await it during a loading screen; returns how many materials were drawn.
func warm_up(materials: Array, frames: int = 2) -> int:
	var holder := SubViewport.new()
	holder.size = Vector2i(64, 64)
	holder.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	var camera := Camera3D.new()
	camera.position = Vector3(0, 0, 2)
	holder.add_child(camera)
	var count := 0
	for entry in materials:
		var material: Material = null
		if entry is Material:
			material = entry
		elif entry is String and ResourceLoader.exists(entry):
			var loaded: Resource = load(entry)
			if loaded is Material:
				material = loaded
			elif loaded is Shader:
				material = ShaderMaterial.new()
				(material as ShaderMaterial).shader = loaded
		if material == null:
			continue
		if material is CanvasItemMaterial or (material is ShaderMaterial and material.shader != null and material.shader.get_mode() == Shader.MODE_CANVAS_ITEM):
			var sprite := Sprite2D.new()
			sprite.texture = PlaceholderTexture2D.new()
			sprite.material = material
			holder.add_child(sprite)
		else:
			var mesh := MeshInstance3D.new()
			mesh.mesh = QuadMesh.new()
			mesh.material_override = material
			holder.add_child(mesh)
		count += 1
	add_child(holder)
	for i in maxi(frames, 1):
		await get_tree().process_frame
	remove_child(holder)
	holder.queue_free()
	return count


## Warms up every material of the listed scenes.
func warm_up_scenes(scene_paths: Array, frames: int = 2) -> int:
	var all: Array = []
	for path in scene_paths:
		for m in materials_in(str(path)):
			if not all.has(m):
				all.append(m)
	return await warm_up(all, frames)


## Loads a resource on a background thread and returns it when ready (await it). Falls back to a normal load.
func load_async(path: String) -> Resource:
	if path == "" or not ResourceLoader.exists(path):
		return null
	if ResourceLoader.has_cached(path):
		return ResourceLoader.get_cached_ref(path)
	if ResourceLoader.load_threaded_request(path) != OK:
		return load(path)
	while ResourceLoader.load_threaded_get_status(path) == ResourceLoader.THREAD_LOAD_IN_PROGRESS:
		await get_tree().process_frame
	if ResourceLoader.load_threaded_get_status(path) == ResourceLoader.THREAD_LOAD_LOADED:
		return ResourceLoader.load_threaded_get(path)
	return load(path)


## Starts loading several resources in the background so they are ready later (scene changes, galleries).
func preload_paths(paths: Array) -> int:
	var started := 0
	for path in paths:
		var p := str(path)
		if p != "" and ResourceLoader.exists(p) and not ResourceLoader.has_cached(p) and ResourceLoader.load_threaded_request(p) == OK:
			started += 1
	return started
