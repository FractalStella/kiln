@tool
class_name KilnPerson
extends Resource
## A character the player can grow closer to. Kept in a KilnPeople (res://kiln/relations.tres).

## The id used in code and events, such as "mira".
@export var id: String = ""
@export var name: String = ""
## Points at the start of a new game.
@export var start: int = 0
## The most points this character can reach.
@export var max_points: int = 100
## Named levels, lowest first.
@export var levels: Array[KilnRelationLevel] = []
@export var likes: PackedStringArray = []
@export var dislikes: PackedStringArray = []
## Points a neutral gift gives (liked gifts give double, disliked ones take this many).
@export var gift_points: int = 3
## Points [method KilnRelations.talk] gives once a day.
@export var talk_points: int = 1


## The person as KilnRelations reads it (and mods merge onto).
func to_dict() -> Dictionary:
	var out_levels := []
	for level in levels:
		if level != null:
			out_levels.append({"name": level.name, "at": level.at})
	return {"name": name, "start": start, "max": max_points, "levels": out_levels, "likes": Array(likes), "dislikes": Array(dislikes), "gift": gift_points, "talk": talk_points}
