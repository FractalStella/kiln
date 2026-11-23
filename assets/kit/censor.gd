class_name KilnCensorRegion
extends ColorRect
## Kiln Kit: covers part of the screen with a mosaic, bars, blur or soft light when the build profile (or the player) asks for it.
## Put it over the area to hide (resize it in the editor, or move it from a script). Mode "build" follows the build profile.

@export_enum("build", "off", "mosaic", "bars", "blur", "light") var mode := "build"
@export var block := 14.0

const CODE := "shader_type canvas_item;
uniform sampler2D screen_tex : hint_screen_texture, filter_linear_mipmap;
uniform int mode = 1;
uniform float block = 14.0;
void fragment() {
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


static func resolve(m: String) -> String:
	if m != "build":
		return m
	var loop := Engine.get_main_loop()
	if loop is SceneTree:
		var hub: Node = loop.root.get_node_or_null("KilnHub")
		var save: Node = loop.root.get_node_or_null("KilnSave")
		var c := "none"
		if hub != null:
			c = str(hub.build.get("censor", "none"))
		if save != null and str(save.get_setting("censor", "")) != "":
			c = str(save.get_setting("censor", ""))
		return "off" if c == "none" else c
	return "off"


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	color = Color(0, 0, 0, 0)
	refresh()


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
	material = mat
