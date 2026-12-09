@tool
class_name KilnDayPhase
extends Resource
## A part of the day (Morning, Night...) of a KilnCalendar, from [member from] until the next one.

@export var name: String = "Morning"
## "HH:MM".
@export var from: String = "06:00"
## The light a KilnDayLight shows in this part of the day (white: no tint).
@export var tint: Color = Color.WHITE
