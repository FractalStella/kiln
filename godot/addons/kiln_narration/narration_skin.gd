@tool
class_name KilnNarrationSkin
extends Resource
## One look for KilnNarration's text box. Kept in a KilnNarrationLooks (res://kiln/narration_looks.tres).

## The name players pick in the settings screen and KilnEvents' "skin" command uses.
@export var name: String = "Look"

@export_group("Colours")
@export var bg: Color = Color("#12100fe0")
@export var border: Color = Color("#ff7a2e")
@export var text: Color = Color("#ffffff")
@export var name_bg: Color = Color("#291f1aff")
@export var name_color: Color = Color("#ff7a2e")
@export var accent: Color = Color("#ff7a2e")
## Fully transparent keeps the default choice buttons.
@export var choice_bg: Color = Color(0, 0, 0, 0)

@export_group("Box")
@export_range(0.0, 1.0) var left: float = 0.05
@export_range(0.0, 1.0) var right: float = 0.95
@export_range(0.0, 1.0) var top: float = 0.72
@export_range(0.0, 1.0) var bottom: float = 0.96
@export_range(0, 16) var border_width: int = 2
@export_range(0, 48) var radius: int = 8
## A picture for the box (nine-patch); empty draws a flat box with the colours above.
@export var texture: Texture2D
@export_range(0, 128) var texture_margin: int = 16

@export_group("Text")
@export var font: Font
@export_range(8, 64) var font_size: int = 16

@export_group("Typing sound")
@export var blips: bool = false
## Empty uses a built-in beep.
@export var blip: AudioStream
@export_range(1, 12) var blip_every: int = 2
@export_range(0.25, 3.0) var blip_pitch: float = 1.0


## The look as KilnNarration reads it: colours as #rrggbbaa, pictures, font and sound as resources.
func to_dict() -> Dictionary:
	var out := {}
	for key in ["bg", "border", "text", "name_bg", "name_color", "accent"]:
		out[key] = "#" + (get(key) as Color).to_html(true)
	out["choice_bg"] = "#" + choice_bg.to_html(true) if choice_bg.a > 0.0 else ""
	for key in ["left", "right", "top", "bottom", "border_width", "radius", "texture_margin", "font_size", "blips", "blip_every", "blip_pitch"]:
		out[key] = get(key)
	out["texture"] = texture
	out["font"] = font
	out["blip"] = blip
	return out
