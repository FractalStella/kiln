@tool
class_name KilnBattleState
extends Resource
## A status effect (burn, sleep...). Listed in a KilnBattleSetup.

@export var id := ""
@export var name := ""
@export var turns := 3
## Damage each turn, as a share of max HP.
@export var dot := 0.0
## Stat multipliers, {"attack": 0.8}.
@export var mods := {}
@export var skip := false
@export var no_skills := false
@export var wake_on_hit := false
@export var confuse := false
