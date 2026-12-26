class_name KilnSign
extends RefCounted
## Kiln Kit: small signs as pictures, white so a colour can be laid over them. A letter such as ▼ is not in Godot's own
## font, and a game on the web has no system fonts to borrow it from: there it shows as an empty box.

# A frame: around the outside, across, and around the inside the other way.
const BOX := [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.0, 0.0], [0.11, 0.11], [0.11, 0.89], [0.89, 0.89], [0.89, 0.11], [0.11, 0.11]]
## Each sign is one or more shapes on a square from 0 to 1.
const SIGNS := {
	"triangle": [[[0.5, 0.08], [0.96, 0.9], [0.04, 0.9]]],
	"down": [[[0.04, 0.2], [0.96, 0.2], [0.5, 0.84]]],
	"right": [[[0.18, 0.04], [0.9, 0.5], [0.18, 0.96]]],
	"square": [[[0.12, 0.12], [0.88, 0.12], [0.88, 0.88], [0.12, 0.88]]],
	"box": [BOX],
	"box_on": [BOX, [[0.28, 0.28], [0.72, 0.28], [0.72, 0.72], [0.28, 0.72]]],
	"diamond": [[[0.5, 0.02], [0.9, 0.5], [0.5, 0.98], [0.1, 0.5]]],
	"star": [[[0.5, 0.02], [0.62, 0.36], [0.98, 0.37], [0.69, 0.59], [0.79, 0.94], [0.5, 0.73], [0.21, 0.94], [0.31, 0.59], [0.02, 0.37], [0.38, 0.36]]],
	"cross": [[[0.35, 0.05], [0.65, 0.05], [0.65, 0.35], [0.95, 0.35], [0.95, 0.65], [0.65, 0.65], [0.65, 0.95], [0.35, 0.95], [0.35, 0.65], [0.05, 0.65], [0.05, 0.35], [0.35, 0.35]]],
	"tick": [[[0.04, 0.55], [0.18, 0.41], [0.38, 0.61], [0.82, 0.14], [0.96, 0.28], [0.38, 0.88]]],
	"heart": [[[0.06, 0.4], [0.94, 0.4], [0.5, 0.94]]],
}
## Discs that belong to a sign: the middle and how far it reaches.
const DISCS := {
	"disc": [[0.5, 0.5, 0.44]],
	"heart": [[0.28, 0.32, 0.235], [0.72, 0.32, 0.235]],
	"club": [[0.5, 0.27, 0.22], [0.25, 0.58, 0.22], [0.75, 0.58, 0.22], [0.5, 0.5, 0.14]],
}
const STEM := [[0.46, 0.5], [0.54, 0.5], [0.64, 0.96], [0.36, 0.96]]

static var _made := {}


## The sign called [param sign_name] (a key of SIGNS or DISCS), [param side] pixels wide and high.
static func picture(sign_name: String, side: int = 16) -> ImageTexture:
	var key := "%s %d" % [sign_name, side]
	if not _made.has(key):
		_made[key] = ImageTexture.create_from_image(_draw(sign_name, side))
	return _made[key]


# How much of a pixel is covered, from FINE x FINE points in it, so the edges are smooth.
static func _draw(sign_name: String, side: int) -> Image:
	const FINE := 4
	var shapes: Array[PackedVector2Array] = []
	for corners: Array in SIGNS.get(sign_name, []) + ([STEM] if sign_name == "club" else []):
		var shape := PackedVector2Array()
		for corner: Array in corners:
			shape.append(Vector2(corner[0], corner[1]))
		shapes.append(shape)
	var discs: Array = DISCS.get(sign_name, [])
	var image := Image.create_empty(side, side, false, Image.FORMAT_RGBA8)
	for y in side:
		for x in side:
			var hits := 0
			for sample in FINE * FINE:
				var at := (Vector2(x, y) + (Vector2(sample % FINE, sample / FINE) + Vector2(0.5, 0.5)) / FINE) / side
				var inside := discs.any(func(disc: Array) -> bool: return at.distance_to(Vector2(disc[0], disc[1])) <= disc[2])
				if inside or shapes.any(func(shape: PackedVector2Array) -> bool: return Geometry2D.is_point_in_polygon(at, shape)):
					hits += 1
			image.set_pixel(x, y, Color(1, 1, 1, float(hits) / (FINE * FINE)))
	return image
