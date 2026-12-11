@tool
class_name KilnMatchThreeLevel
extends Resource
## One match-three board. Listed in a KilnMatchThreeLevels resource (res://kiln/match_three.tres).

@export var id := ""
@export_range(3, 16) var width := 8
@export_range(3, 16) var height := 8
## Kinds of pieces.
@export_range(3, 8) var colors := 5
@export var moves := 20
## Score that wins; 0 plays for score until the moves run out.
@export var target := 1000
## Points per piece in a match.
@export var points := 10
## Extra points for each piece past three in a row.
@export var long_bonus := 20
## Extra share of points for each cascade after the first.
@export var cascade_bonus := 0.5
## Rows of the board; "#" is a blocked square, anything else a normal one.
@export var layout := PackedStringArray()
## The same board every time when not 0.
@export var seed := 0


## The settings as KilnMatchThreeBoard.setup reads them.
func to_config() -> Dictionary:
	return {"width": width, "height": height, "colors": colors, "moves": moves, "target": target, "points": points,
		"long_bonus": long_bonus, "cascade_bonus": cascade_bonus, "layout": Array(layout), "seed": seed}
