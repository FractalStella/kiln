@tool
class_name KilnBattleSkill
extends Resource
## Something a fighter can do. Listed in a KilnBattleSetup. "attack" and "guard" exist without being listed.

@export var id := ""
@export var name := ""
@export var mp := 0
@export_enum("one_foe", "all_foes", "one_ally", "all_allies", "self") var target := "one_foe"
@export_enum("damage", "heal", "revive", "states") var type := "damage"
## The stat the power grows with (empty: attack for damage, magic for healing).
@export var stat := ""
@export var base := 0.0
@export var scale := 1.0
@export var element := ""
## Chance to hit (0 to 1).
@export var hit := 0.95
## [{"state", "chance", "turns"}]
@export var states: Array = []
@export_file var sound := ""
## A picture flashed over the screen.
@export_file var animation := ""
@export var ranged := false
## Ignores the target's defense.
@export var pierce := false
## Share of the target's defense taken off the damage.
@export var defense_factor := 0.5
## Revive: share of max HP given back.
@export var fraction := 0.5
## State ids this skill removes.
@export var cures: Array = []
## An enemy id this skill calls in.
@export var summon := ""
## Skill ids partners must know for a combo.
@export var combo: Array = []
