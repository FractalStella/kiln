@tool
class_name KilnCalendar
extends Resource
## A game's calendar for KilnTime: where the clock starts, weekdays, months, parts of the day and holidays.
## Saved as res://kiln/time.tres; Kiln's Forge (Systems > Game data > Time) edits it too.

@export var start_day: int = 1
## "HH:MM" on the first day.
@export var start_time: String = "08:00"
@export var year_start: int = 1
@export var weekdays: PackedStringArray = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
## Empty: no months, days only count up.
@export var months: Array[KilnMonth] = []
## Parts of the day with the light a KilnDayLight shows in each.
@export var phases: Array[KilnDayPhase] = []
@export var holidays: Array[KilnHoliday] = []
