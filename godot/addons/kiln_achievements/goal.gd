@tool
class_name KilnGoal
extends Resource
## One achievement. Listed in a KilnGoals resource (res://kiln/achievements.tres), which Kiln's Forge edits too.

## Name the game uses in [method KilnAchievements.grant] and [method KilnAchievements.progress].
@export var id := ""
@export var name := ""
@export_multiline var description := ""
## Hidden goals stay secret in lists until they are earned.
@export var hidden := false
## Groups goals for [method KilnAchievements.percent] (for example "story" or "side").
@export var tag := ""
## Above 0, the goal counts up with [method KilnAchievements.progress] and is earned when it reaches this value.
@export var target := 0
## When set, the goal is earned by itself once every listed goal is earned.
@export var needs := PackedStringArray()
