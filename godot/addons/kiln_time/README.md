# Clock and schedules (KilnTime)

A game clock with days, weekdays, months, parts of the day, holidays and character schedules.

## Set up
- Add `time.gd` as an autoload named **KilnTime** (Kiln's Forge does it when you install the package).
- Make the calendar: a **KilnCalendar** resource saved as `res://kiln/time.tres` (start day and time, weekday names, **KilnMonth** months, **KilnDayPhase** parts of the day with their light, **KilnHoliday** holidays). Edit it in the inspector or in Forge (Systems > Game data > Time). Without it: seven weekdays, no months, four parts of the day.
- Place what you need: **KilnDayLight** (a CanvasModulate that tints a 2D map by part of the day), **KilnClockLabel** (the weekday, time and part of the day), **KilnCalendarView** (this month, today and holidays marked). `show_clock()` and `await open_calendar()` give simple ready-made versions.
- Schedules: give a **KilnNPC** (maps package) a **KilnSchedule** of **KilnScheduleEntry** lines (days, from, to, map, spawn, enter, leave) and its map name; it shows up, walks in and walks out as the clock says. `KilnTime.where(schedule)` gives the entry that holds now.

## Use
```gdscript
KilnTime.advance(30)            # minutes; also advance_to("18:00"), advance_days(1, "07:00"), set_time(day, minute)
KilnTime.clock_text()           # "08:30"; day(), hour(), weekday(), month_name(), year(), phase(), holiday()
KilnTime.is_between("22:00", "06:00")
```
Signals: `minute_changed`, `hour_changed`, `phase_changed`, `day_changed` (every way of moving the clock sends the same ones).

## Saving
KilnTime keeps the day and minute itself: `get_state()` / `set_state(data)` (`{}` goes back to the calendar's start). With KilnSave in the game the clock is saved with every slot and a new game starts it again; with your own save system, call the two functions.

## In a game
Shops that close at night, and a bed that skips to the morning:
```gdscript
# shop_door.gd
func enter() -> void:
	if KilnTime.is_between("20:00", "08:00"):
		await KilnNarration.say("", "The shop is closed.")
		return
	get_tree().change_scene_to_file("res://maps/shop.tscn")

# bed.gd
func sleep() -> void:
	await KilnNarration.fade(Color.BLACK, 0.5)
	KilnTime.advance_days(1, "07:00")
	KilnSave.autosave()
	await KilnNarration.fade_in(0.5)
```
Add a KilnDayLight to a map to tint it by the time of day, a KilnClockLabel to the HUD, and give NPCs a KilnSchedule.
