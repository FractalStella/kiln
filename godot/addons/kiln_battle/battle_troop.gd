@tool
class_name KilnBattleTroop
extends Resource
## A group of foes fought together. Listed in a KilnBattleSetup; KilnBattle.run(troop id) starts it.

@export var id := ""
## Enemy ids.
@export var enemies: Array = []
@export var can_escape := true
@export_file var background := ""
@export_file var music := ""
## "" or "side" (foes left, party right).
@export var layout := ""
