extends Node
## Kiln Kit: a game clock with days, weekdays, months, parts of the day, holidays and character schedules.
## Autoload name: KilnTime. The calendar is a KilnCalendar resource (res://kiln/time.tres, made in Kiln's Forge or in
## the inspector). The clock stays in KilnTime (get_state / set_state) and is saved with KilnSave slots when it is there.
## Nodes: KilnDayLight (tints a 2D map by part of the day), KilnClockLabel, KilnCalendarView. Schedules: a KilnSchedule
## set on each KilnNPC (maps package); where(schedule) says which entry holds now.
## Event commands: {"c": "advance_time", "minutes": 30} or {"to": "18:00"} or {"days": 1}; {"c": "set_time", "day": 3,
## "time": "07:00"}; {"c": "clock", "show": true}; {"c": "calendar"}.

## Emitted whenever the clock moves.
signal minute_changed(minute: int)
## Emitted when the hour or day changes.
signal hour_changed(hour: int)
## Emitted when the phase of the day (Morning, Night...) changes.
signal phase_changed(phase: String)
## Emitted at midnight.
signal day_changed(day: int)
## Emitted when the calendar window closes.
signal calendar_closed

const DATA_PATH := "res://kiln/time.tres"
const DAY := 1440

var weekdays: Array = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
## [{"name", "days"}] from the calendar.
var months: Array = []
## [{"name", "from"}] from the calendar.
var phases: Array = [{"name": "Night", "from": "00:00"}, {"name": "Morning", "from": "06:00"}, {"name": "Afternoon", "from": "12:00"}, {"name": "Evening", "from": "18:00"}]
## [{"name", "month", "day"}] from the calendar.
var holidays: Array = []
## Part of the day -> tint, from the calendar's phases.
var tints := {}
var start_day := 1
var start_minute := 480
var year_start := 1
var _day := 1
var _minute := 480
var _ready_done := false
var _hud: CanvasLayer = null
var _calendar: CanvasLayer = null


func _ready() -> void:
	reload()
	_day = start_day
	_minute = start_minute
	_ready_done = true
	_register_commands.call_deferred()


func _register_commands() -> void:
	var save := get_node_or_null("/root/KilnSave")
	if save != null:
		save.register("time", get_state, set_state)
	var events := get_node_or_null("/root/KilnEvents")
	if events == null:
		return
	events.register_command("advance_time", func(c: Dictionary) -> void:
		if c.has("to"):
			advance_to(str(c["to"]))
		elif c.has("days"):
			advance_days(int(c["days"]), str(c.get("at", "")))
		else:
			advance(int(c.get("minutes", 0))))
	events.register_command("clock", func(c: Dictionary) -> void: show_clock(bool(c.get("show", true))))
	events.register_command("calendar", func(_c: Dictionary) -> void: await open_calendar())
	events.register_command("set_time", func(c: Dictionary) -> void: set_time(int(c.get("day", _day)), parse_time(str(c.get("time", clock_text())))))


## What KilnTime keeps between sessions: the day and the minute. For a game's own save system.
func get_state() -> Dictionary:
	return {"day": _day, "minute": _minute}


## Puts back what [method get_state] returned; {} goes back to the calendar's start, as for a new game.
func set_state(state: Dictionary) -> void:
	set_time(int(state.get("day", start_day)), int(state.get("minute", start_minute)))


## Re-reads res://kiln/time.tres.
func reload() -> void:
	var book: Resource = load(DATA_PATH) if ResourceLoader.exists(DATA_PATH) else null
	if not (book is KilnCalendar):
		return
	start_day = book.start_day
	start_minute = parse_time(book.start_time)
	year_start = book.year_start
	if not book.weekdays.is_empty():
		weekdays = Array(book.weekdays)
	months = []
	for m in book.months:
		if m != null:
			months.append({"name": m.name, "days": maxi(m.days, 1)})
	tints.clear()
	if not book.phases.is_empty():
		phases = []
		for p in book.phases:
			if p != null:
				phases.append({"name": p.name, "from": p.from})
				if p.tint != Color.WHITE:
					tints[p.name] = p.tint
	holidays = []
	for h in book.holidays:
		if h != null:
			holidays.append({"name": h.name, "month": h.month, "day": h.day})


## Turns "HH:MM" into minutes since midnight ("24:00" is the end of the day).
static func parse_time(text: String) -> int:
	var parts := text.split(":")
	if parts.size() < 2:
		return 0
	return mini(clampi(int(parts[0]), 0, 24) * 60 + clampi(int(parts[1]), 0, 59), DAY)


## Turns minutes since midnight into "HH:MM".
static func format_time(minute: int) -> String:
	return "%02d:%02d" % [(minute / 60) % 24, minute % 60]


# ---- reading the clock ------------------------------------------------------------------
## The current day number (starts at 1).
func day() -> int:
	return _day


## Minutes since midnight.
func minute_of_day() -> int:
	return _minute


## The current hour (0 to 23).
func hour() -> int:
	return _minute / 60


## The time as "HH:MM".
func clock_text() -> String:
	return format_time(_minute)


## The weekday name of the current (or given) day.
func weekday(at_day: int = -1) -> String:
	var d := _day if at_day < 0 else at_day
	return str(weekdays[(d - 1) % weekdays.size()])


func _month_and_day(at_day: int) -> Array:
	if months.is_empty():
		return [0, at_day]
	var left := at_day - 1
	var year_days := 0
	for m in months:
		year_days += int(m["days"])
	left = left % year_days
	for i in months.size():
		var length := int(months[i]["days"])
		if left < length:
			return [i, left + 1]
		left -= length
	return [0, 1]


## The month name, or empty when no months are set.
func month_name(at_day: int = -1) -> String:
	if months.is_empty():
		return ""
	return str(months[_month_and_day(_day if at_day < 0 else at_day)[0]]["name"])


## The day within the month.
func day_of_month(at_day: int = -1) -> int:
	return int(_month_and_day(_day if at_day < 0 else at_day)[1])


## The year number.
func year(at_day: int = -1) -> int:
	if months.is_empty():
		return year_start
	var year_days := 0
	for m in months:
		year_days += int(m["days"])
	return year_start + ((_day if at_day < 0 else at_day) - 1) / year_days


## The phase of the day, such as "Morning".
func phase(at_minute: int = -1) -> String:
	var m := _minute if at_minute < 0 else at_minute
	var current := ""
	var best := -1
	for p in phases:
		var from := parse_time(str(p["from"]))
		if from <= m and from >= best:
			best = from
			current = str(p["name"])
	if current == "" and not phases.is_empty():
		var latest: Dictionary = phases[0]
		for p in phases:
			if parse_time(str(p["from"])) > parse_time(str(latest["from"])):
				latest = p
		current = str(latest["name"])
	return current


## The holiday that falls on the day, or empty.
func holiday(at_day: int = -1) -> String:
	if months.is_empty():
		return ""
	var md := _month_and_day(_day if at_day < 0 else at_day)
	for h in holidays:
		if int(h.get("month", 1)) - 1 == md[0] and int(h.get("day", 1)) == md[1]:
			return str(h["name"])
	return ""


func _t(text: String) -> String:
	return tr(text)


## The weekday name, translated.
func weekday_label(at_day: int = -1) -> String:
	return _t(weekday(at_day))


## The month name, translated.
func month_label(at_day: int = -1) -> String:
	return _t(month_name(at_day))


## The phase name, translated.
func phase_label(at_minute: int = -1) -> String:
	return _t(phase(at_minute))


## True when the time is inside the range; overnight ranges such as 22:00 to 06:00 work.
func is_between(from_text: String, to_text: String) -> bool:
	var from := parse_time(from_text)
	var to := parse_time(to_text)
	if from <= to:
		return _minute >= from and _minute < to
	return _minute >= from or _minute < to


# ---- moving it ----------------------------------------------------------------------------
## Jumps to a day and minute without passing time.
func set_time(day_number: int, minute: int) -> void:
	var before_day := _day
	var before_hour := hour()
	var before_phase := phase()
	_day = maxi(day_number, 1)
	_minute = clampi(minute, 0, DAY - 1)
	if _ready_done:
		_emit_changes(before_day, before_hour, before_phase)


## Moves the clock forward by minutes and emits the change signals.
func advance(minutes: int) -> void:
	if minutes <= 0:
		return
	var before_day := _day
	var before_hour := hour()
	var before_phase := phase()
	var total := _minute + minutes
	_day += total / DAY
	_minute = total % DAY
	_emit_changes(before_day, before_hour, before_phase)


# One place for the signals, so every way of moving the clock sends the same ones.
func _emit_changes(before_day: int, before_hour: int, before_phase: String) -> void:
	minute_changed.emit(_minute)
	if hour() != before_hour or _day != before_day:
		hour_changed.emit(hour())
	if phase() != before_phase:
		phase_changed.emit(phase())
	if _day != before_day:
		day_changed.emit(_day)


## Moves forward to the next time the clock shows [param time_text]; the same time means a whole day.
func advance_to(time_text: String) -> void:
	var target := parse_time(time_text)
	var gap := target - _minute
	if gap <= 0:
		gap += DAY
	advance(gap)


## Skips whole days, landing at [param time_text] (or the same time).
func advance_days(days: int, time_text: String = "") -> void:
	if days <= 0:
		return
	var target := _minute if time_text == "" else parse_time(time_text)
	set_time(_day + days, target)


# ---- schedules ---------------------------------------------------------------------------
func _entry_matches(entry: KilnScheduleEntry, at_day: int, at_minute: int) -> bool:
	var from := parse_time(entry.from) if entry.from != "" else 0
	var to := parse_time(entry.to) if entry.to != "" else DAY
	# The hours after midnight belong to the night that began the day before.
	var began := at_day - 1 if from > to and at_minute < to else at_day
	if not entry.days.is_empty() and not entry.days.has(weekday(began)):
		return false
	if from <= to:
		return at_minute >= from and at_minute < to
	return at_minute >= from or at_minute < to


## Which entry of [param schedule] holds now (or at a given time), as a Dictionary with map, spawn, enter, leave and
## doing; the entry with no days and no hours is the fallback; {} when none.
func where(schedule: KilnSchedule, at_day: int = -1, at_minute: int = -1) -> Dictionary:
	if schedule == null:
		return {}
	var d := _day if at_day < 0 else at_day
	var m := _minute if at_minute < 0 else at_minute
	var fallback := {}
	for entry in schedule.entries:
		if entry == null:
			continue
		if entry.days.is_empty() and entry.from == "" and entry.to == "":
			fallback = entry.to_dict()
		elif _entry_matches(entry, d, m):
			return entry.to_dict()
	return fallback


# ---- light, clock and calendar ------------------------------------------------------
## The tint for a part of the day (white when none is set). KilnDayLight shows it.
func light_color(phase_name: String = "") -> Color:
	return tints.get(phase() if phase_name == "" else phase_name, Color.WHITE)


## The line the clock shows: weekday, time, part of the day and any holiday.
func clock_line() -> String:
	var line := "%s %s  %s" % [weekday_label(), clock_text(), phase_label()]
	if holiday() != "":
		line += "  " + _t(holiday())
	return line


## Shows or hides a simple clock (a KilnClockLabel) in the top right corner. Place your own KilnClockLabel to style it.
func show_clock(on: bool = true) -> void:
	if not on:
		if _hud != null:
			_hud.queue_free()
		_hud = null
		return
	if _hud != null:
		return
	_hud = CanvasLayer.new()
	_hud.name = "KilnClock"
	_hud.layer = 55
	var panel := PanelContainer.new()
	panel.anchor_left = 1.0
	panel.anchor_right = 1.0
	panel.offset_left = -260
	panel.offset_right = -12
	panel.offset_top = 12
	panel.offset_bottom = 44
	_hud.add_child(panel)
	var label := KilnClockLabel.new()
	label.name = "Clock"
	label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	panel.add_child(label)
	add_child(_hud)


## Days in the month that [param at_day] falls in (7 when no months are set).
func month_length(at_day: int = -1) -> int:
	if months.is_empty():
		return 7
	return int(months[_month_and_day(_day if at_day < 0 else at_day)[0]]["days"])


## Opens a simple calendar window (a KilnCalendarView) of this month. Await it.
func open_calendar() -> void:
	if _calendar != null:
		return
	_calendar = CanvasLayer.new()
	_calendar.name = "KilnCalendar"
	_calendar.layer = 62
	var dim := ColorRect.new()
	dim.color = Color(0, 0, 0, 0.55)
	dim.set_anchors_preset(Control.PRESET_FULL_RECT)
	_calendar.add_child(dim)
	var centre := CenterContainer.new()
	centre.set_anchors_preset(Control.PRESET_FULL_RECT)
	_calendar.add_child(centre)
	var panel := PanelContainer.new()
	centre.add_child(panel)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 8)
	panel.add_child(column)
	column.add_child(KilnCalendarView.new())
	var close := Button.new()
	close.name = "Close"
	close.text = tr("Close")
	close.pressed.connect(close_calendar)
	column.add_child(close)
	add_child(_calendar)
	close.grab_focus.call_deferred()
	await calendar_closed


## Closes the calendar window.
func close_calendar() -> void:
	if _calendar == null:
		return
	_calendar.queue_free()
	_calendar = null
	calendar_closed.emit()


func _unhandled_input(event: InputEvent) -> void:
	if _calendar != null and event.is_action_pressed("ui_cancel"):
		get_viewport().set_input_as_handled()
		close_calendar()
