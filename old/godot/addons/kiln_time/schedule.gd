@tool
class_name KilnSchedule
extends Resource
## Where a character is and when. Set it on a KilnNPC (maps package); KilnTime.where(schedule) says which entry holds now.

## Checked in order; the first entry whose days and hours match wins. An entry with no days and no hours is the fallback.
@export var entries: Array[KilnScheduleEntry] = []
