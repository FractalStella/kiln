@tool
class_name KilnBattleEnemy
extends Resource
## A foe. Listed in a KilnBattleSetup; troops name it by id.

@export var id := ""
@export var name := ""
@export var hp := 20
@export var mp := 0
@export var stats := {}
## Skill ids it knows (its actions pick from them).
@export var skills: Array = []
@export var exp := 0
@export var gold := 0
## [{"item", "chance"}]
@export var drops: Array = []
## [{"skill", "weight", "hp_below"}]
@export var actions: Array = []
## Damage multipliers per element, {"fire": 1.5}.
@export var weak := {}
@export var resist := {}
## States it cannot get.
@export var immune: Array = []
@export_file var sprite := ""
## Chance multipliers for getting states, {"sleep": 0.5}.
@export var resist_states := {}
## Frames in a horizontal strip.
@export var frames := 1
## Boss phases: [{"hp_below", "actions", "say", "music"}]; KilnBattle.phase_started tells the game.
@export var phases: Array = []
