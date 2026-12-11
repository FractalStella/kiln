class_name KilnCensorRegion
extends ColorRect
## Kiln Kit: covers part of the screen with a mosaic, bars, blur or soft light when the build profile (or the player) asks for it.
## Put it over the area to hide (resize it in the editor, or move it from a script). Mode "build" follows the build profile.

@export_enum("build", "off", "mosaic", "bars", "blur", "light") var mode := "build"
@export var block := 14.0
@export var ellipse := false

const FILE := "res://kiln/censor.json"
const META := "kiln_censor_region"

const CODE := "shader_type canvas_item;
uniform sampler2D screen_tex : hint_screen_texture, filter_linear_mipmap;
uniform int mode = 1;
uniform float block = 14.0;
uniform bool ellipse = false;
void fragment() {
	if (ellipse && distance(UV, vec2(0.5)) > 0.5) {
		discard;
	}
	vec2 px = 1.0 / vec2(textureSize(screen_tex, 0));
	if (mode == 1) {
		vec2 uv = (floor(SCREEN_UV / (px * block)) + 0.5) * (px * block);
		COLOR = vec4(texture(screen_tex, uv).rgb, 1.0);
	} else if (mode == 2) {
		COLOR = vec4(0.02, 0.02, 0.02, 1.0);
	} else if (mode == 3) {
		COLOR = vec4(textureLod(screen_tex, SCREEN_UV, 4.0).rgb, 1.0);
	} else {
		vec3 c = textureLod(screen_tex, SCREEN_UV, 3.0).rgb;
		COLOR = vec4(mix(c, vec3(1.0), 0.45), 1.0);
	}
}"

static var _shader: Shader


## The censor boxes stored for a picture or scene [param key].
static func regions_for(key: String) -> Array:
	if key == "" or not FileAccess.file_exists(FILE):
		return []
	var parsed: Variant = JSON.parse_string(FileAccess.get_file_as_string(FILE))
	if not (parsed is Dictionary):
		return []
	return parsed.get(key, [])


## Where a picture of size [param picture] lands inside [param box] (cover or fit).
static func picture_rect(box: Vector2, picture: Vector2, cover: bool) -> Rect2:
	if picture.x <= 0.0 or picture.y <= 0.0 or box.x <= 0.0 or box.y <= 0.0:
		return Rect2(Vector2.ZERO, box)
	var fit := maxf(box.x / picture.x, box.y / picture.y) if cover else minf(box.x / picture.x, box.y / picture.y)
	var drawn := picture * fit
	return Rect2((box - drawn) * 0.5, drawn)


## The rectangle the censor covers inside [param parent].
static func area_of(parent: Control) -> Rect2:
	if parent is TextureRect and parent.texture != null:
		if parent.stretch_mode == TextureRect.STRETCH_KEEP_ASPECT_CENTERED:
			return picture_rect(parent.size, parent.texture.get_size(), false)
		if parent.stretch_mode == TextureRect.STRETCH_KEEP_ASPECT_COVERED:
			return picture_rect(parent.size, parent.texture.get_size(), true)
	return Rect2(Vector2.ZERO, parent.size)


## The rectangle of one stored region, in 0..1 picture space.
static func bounds_of(entry: Dictionary) -> Rect2:
	var points: Array = entry.get("points", [])
	if not points.is_empty():
		var box := Rect2(Vector2(float(points[0][0]), float(points[0][1])), Vector2.ZERO)
		for point in points:
			box = box.expand(Vector2(float(point[0]), float(point[1])))
		return box
	var r: Array = entry.get("rect", [0.0, 0.0, 0.0, 0.0])
	return Rect2(float(r[0]), float(r[1]), float(r[2]), float(r[3]))


## Draws the censor boxes for [param key] over [param parent].
static func apply_regions(parent: Control, key: String, list: Array = []) -> int:
	for child in parent.get_children():
		if child.has_meta(META):
			parent.remove_child(child)
			child.queue_free()
	var entries: Array = list if not list.is_empty() else regions_for(key)
	var script: Script = load("res://addons/kiln_censor/censor.gd")
	for entry in entries:
		var node: ColorRect = script.new()
		node.set("mode", str(entry.get("mode", "build")))
		node.set("block", float(entry.get("block", 14.0)))
		node.set("ellipse", str(entry.get("shape", "rect")) == "ellipse")
		node.set_meta(META, bounds_of(entry))
		parent.add_child(node)
	if not entries.is_empty():
		var follow := _follow.bind(parent)
		if not parent.resized.is_connected(follow):
			parent.resized.connect(follow)
		_follow(parent)
	return entries.size()


static func _follow(parent: Control) -> void:
	var area := area_of(parent)
	for child in parent.get_children():
		if child.has_meta(META):
			var part: Rect2 = child.get_meta(META)
			child.position = area.position + part.position * area.size
			child.size = part.size * area.size


## The censor style to use for mode [param m] (mosaic, bar, blur or none).
static func resolve(m: String) -> String:
	if m != "build":
		return m
	var loop := Engine.get_main_loop()
	if loop is SceneTree:
		var gallery: Node = loop.root.get_node_or_null("KilnGallery")
		var save: Node = loop.root.get_node_or_null("KilnSave")
		var c := "none"
		if gallery != null:
			c = str(gallery.censor_mode())
		elif save != null and str(save.get_setting("censor", "")) != "":
			c = str(save.get_setting("censor", ""))
		return "off" if c == "none" else c
	return "off"


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	color = Color(0, 0, 0, 0)
	refresh()


## Redraws every censor box after the mode or the window changed.
func refresh() -> void:
	var m := resolve(mode)
	visible = m != "off"
	if not visible:
		return
	if _shader == null:
		_shader = Shader.new()
		_shader.code = CODE
	var mat := ShaderMaterial.new()
	mat.shader = _shader
	mat.set_shader_parameter("mode", {"mosaic": 1, "bars": 2, "blur": 3, "light": 4}.get(m, 1))
	mat.set_shader_parameter("block", block)
	mat.set_shader_parameter("ellipse", ellipse)
	material = mat
