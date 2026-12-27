@tool
class_name KilnBattleActor
extends Resource
## A party member. Listed in a KilnBattleSetup.

@export var id := ""
@export var name := ""
@export var hp := 30
@export var mp := 0
## {"attack", "defense", "magic", "speed", "luck"}
@export var stats := {}
## Skill ids.
@export var skills: Array = []
## What each level adds: {"hp": 8, "attack": 2...}
@export var growth := {}
## Exp to the next level is exp_base x level x level.
@export var exp_base := 10
@export_file var portrait := ""
@export_file var sprite := ""
## Chance multipliers for getting states, {"sleep": 0.5}.
@export var resist_states := {}
## "" or "front" (default), or "back": back row takes and deals 25% less melee damage.
@export var row := ""
