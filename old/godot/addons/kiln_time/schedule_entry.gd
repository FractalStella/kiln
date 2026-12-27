@tool
class_name KilnScheduleEntry
extends Resource
## One line of a KilnSchedule.

## Weekday names (empty: every day).
@export var days: PackedStringArray = []
## "HH:MM"; empty from and to with no days makes this the fallback entry.
@export var from: String = ""
## "HH:MM" (24:00 for midnight); overnight ranges such as 22:00 to 06:00 work.
@export var to: String = ""
## The map (scene file name without extension) the character is on.
@export var map: String = ""
## The KilnSpawn where the character stands.
@export var spawn: String = ""
## Where the character walks in from and out to, instead of popping in and out.
@export var enter: String = ""
@export var leave: String = ""
## A word for the game, such as "works" or "sleeps".
@export var doing: String = ""


## The entry as a Dictionary (map, spawn, enter, leave, doing), as KilnNPC reads it.
func to_dict() -> Dictionary:
	return {"days": Array(days), "from": from, "to": to, "map": map, "spawn": spawn, "enter": enter, "leave": leave, "doing": doing}
