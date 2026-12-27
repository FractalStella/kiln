@tool
class_name KilnBattleSetup
extends Resource
## Everything battles use, saved as res://kiln/battle.tres. Kiln's Forge edits it too (Hub > Data > Battles).

@export var actors: Array[KilnBattleActor] = []
@export var enemies: Array[KilnBattleEnemy] = []
@export var skills: Array[KilnBattleSkill] = []
@export var states: Array[KilnBattleState] = []
@export var troops: Array[KilnBattleTroop] = []


## The setup as KilnBattle reads it: {"actors": {id: {...}}, ...}, leaving out fields at their defaults so KilnBattle's
## own defaults apply.
func to_data() -> Dictionary:
	var out := {}
	for section in ["actors", "enemies", "skills", "states", "troops"]:
		out[section] = {}
		for entry in get(section):
			if entry != null:
				out[section][entry.id] = _fields(entry)
	return out


static func _fields(entry: Resource) -> Dictionary:
	var blank: Resource = entry.get_script().new()
	var out := {}
	for prop in entry.get_property_list():
		if not (prop["usage"] & PROPERTY_USAGE_SCRIPT_VARIABLE) or prop["name"] == "id":
			continue
		var value: Variant = entry.get(prop["name"])
		if value != blank.get(prop["name"]):
			out[prop["name"]] = value
	return out
