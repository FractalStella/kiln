extends Node

# A game clock with days, weekdays, months, phases of the day, holidays and NPC schedules.
# Data in res://kiln/time.json (all optional):
#   {"start_day": 1, "start_time": "08:00", "weekdays": ["Mon", ...],
#    "months": [{"name": "Spring", "days": 28}, ...], "year_start": 1,
#    "phases": [{"name": "Morning", "from": "06:00"}, {"name": "Night", "from": "21:00"}],
#    "holidays": [{"name": "Festival", "month": 2, "day": 14}],
#    "schedules": {"mira": [{"days": ["Mon", "Tue"], "from": "09:00", "to": "17:00", "map": "shop", "spawn": "counter", "doing": "works"}]}}
# Also: "tint": [{"phase": "Night", "color": "#5060a0"}] tints 2D maps by part of the day (CanvasModulate "KilnDayLight"),
#   "clock": true shows a clock in the corner from the start. Schedule entries may name "enter"/"leave" spawn points:
#   a KilnNPC then walks in from / out to them instead of popping in and out.
# Event commands: {"c": "clock", "show": true}, {"c": "calendar"} (opens the calendar window).
# The clock is stored in the save (variables time.day, time.hour, time.minute, time.weekday, time.phase, time.month,
# time.holiday), so event conditions on variables work for "after dark" or "on Fridays".
# Event commands: {"c": "advance_time", "minutes": 30} or {"to": "18:00"} or {"days": 1}; {"c": "set_time", "day": 3, "time": "07:00"}

## Emitted whenever the clock moves.
signal minute_changed(minute: int)
## Emitted when the hour or day changes.
signal hour_changed(hour: int)
## Emitted when the phase of the day (Morning, Night...) changes.
signal phase_changed(phase: String)
## Emitted at midnight.
signal day_changed(day: int)

const DATA_PATH := "res://kiln/time.json"
const DAY := 1440

var weekdays: Array = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
var months: Array = []
var phases: Array = [{"name": "Night", "from": "00:00"}, {"name": "Morning", "from": "06:00"}, {"name": "Afternoon", "from": "12:00"}, {"name": "Evening", "from": "18:00"}, {"name": "Night", "from": "22:00"}]
var holidays: Array = []
var schedules := {}
var start_day := 1
var start_minute := 480
var year_start := 1
var _day := 1
var _minute := 480
var _ready_done := false
var tints := {}
var lighting := true
var clock_on_start := false
var _hud: CanvasLayer = null
var _hud_label: Label = null
var _calendar: CanvasLayer = null

## Emitted when the calendar window closes.
signal calendar_closed


func _ready() -> void:
	reload()
	var s := _save()
	if s != null and s.data["vars"].has("time.day"):
		_day = int(s.get_var("time.day"))
		_minute = int(s.get_var("time.minute_of_day", start_minute))
	else:
		_day = start_day
		_minute = start_minute
	_sync()
	_ready_done = true
	_register_commands.call_deferred()
	minute_changed.connect(func(_m: int) -> void: _update_clock())
	phase_changed.connect(func(_p: String) -> void: apply_light(true))
	if get_tree().has_signal("scene_changed"):
		get_tree().connect("scene_changed", func() -> void: apply_light(false))
	apply_light.call_deferred(false)
	if clock_on_start:
		show_clock.call_deferred(true)


func _register_commands() -> void:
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


## Re-reads kiln/time.json.
func reload() -> void:
	if not FileAccess.file_exists(DATA_PATH):
		return
	var parsed: Variant = JSON.parse_string(FileAccess.get_file_as_string(DATA_PATH))
	if not (parsed is Dictionary):
		return
	start_day = int(parsed.get("start_day", start_day))
	start_minute = parse_time(str(parsed.get("start_time", "08:00")))
	year_start = int(parsed.get("year_start", year_start))
	if parsed.has("weekdays"):
		weekdays = parsed["weekdays"]
	if parsed.has("months"):
		months = parsed["months"]
	if parsed.has("phases"):
		phases = parsed["phases"]
	if parsed.has("holidays"):
		holidays = parsed["holidays"]
	schedules = parsed.get("schedules", {})
	clock_on_start = bool(parsed.get("clock", false))
	tints.clear()
	var tint: Variant = parsed.get("tint", [])
	if tint is Dictionary:
		for key in tint:
			tints[str(key)] = Color.from_string(str(tint[key]), Color.WHITE)
	elif tint is Array:
		for entry in tint:
			if entry is Dictionary:
				tints[str(entry.get("phase", ""))] = Color.from_string(str(entry.get("color", "#ffffff")), Color.WHITE)


func _save() -> Node:
	return get_node_or_null("/root/KilnSave")


## Turns "HH:MM" into minutes since midnight.
static func parse_time(text: String) -> int:
	var parts := text.split(":")
	if parts.size() < 2:
		return 0
	return clampi(int(parts[0]), 0, 23) * 60 + clampi(int(parts[1]), 0, 59)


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
	var i18n := get_node_or_null("/root/KilnI18n")
	return i18n.t(text) if i18n != null else text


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
func _sync() -> void:
	var s := _save()
	if s == null:
		return
	s.set_var("time.day", _day)
	s.set_var("time.minute_of_day", _minute)
	s.set_var("time.hour", hour())
	s.set_var("time.minute", _minute % 60)
	s.set_var("time.weekday", weekday())
	s.set_var("time.phase", phase())
	s.set_var("time.month", month_name())
	s.set_var("time.holiday", holiday())


## Jumps to a day and minute without passing time.
func set_time(day_number: int, minute: int) -> void:
	var before_day := _day
	var before_phase := phase()
	_day = maxi(day_number, 1)
	_minute = clampi(minute, 0, DAY - 1)
	_sync()
	if _ready_done:
		if _day != before_day:
			day_changed.emit(_day)
		if phase() != before_phase:
			phase_changed.emit(phase())
		minute_changed.emit(_minute)


## Moves the clock forward by minutes and emits the change signals.
func advance(minutes: int) -> void:
	if minutes <= 0:
		return
	var before_hour := hour()
	var before_phase := phase()
	var before_day := _day
	var total := _minute + minutes
	_day += total / DAY
	_minute = total % DAY
	_sync()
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
	hour_changed.emit(hour())


# ---- schedules ---------------------------------------------------------------------------
func _entry_matches(entry: Dictionary, at_day: int, at_minute: int) -> bool:
	if entry.has("days") and not entry["days"].has(weekday(at_day)):
		return false
	var from := parse_time(str(entry.get("from", "00:00")))
	var to := DAY
	if entry.has("to"):
		to = DAY if str(entry["to"]) == "24:00" else parse_time(str(entry["to"]))
	if from <= to:
		return at_minute >= from and at_minute < to
	return at_minute >= from or at_minute < to


## Where a character is now (or at a given time) from their schedule: a Dictionary with [code]map[/code], [code]spawn[/code] and [code]doing[/code].
func where(npc_id: String, at_day: int = -1, at_minute: int = -1) -> Dictionary:
	var d := _day if at_day < 0 else at_day
	var m := _minute if at_minute < 0 else at_minute
	var list: Array = schedules.get(npc_id, [])
	var result := {}
	for entry in list:
		if entry.has("days") or entry.has("from"):
			if _entry_matches(entry, d, m):
				return entry
		else:
			result = entry
	return result


## Which scheduled characters are on a map right now.
func npcs_in(map_id: String) -> Array:
	var out: Array = []
	for id in schedules:
		if str(where(id).get("map", "")) == map_id:
			out.append(id)
	return out


## True when the character's schedule puts them on that map now.
func scheduled_here(npc_id: String, map_id: String) -> bool:
	return str(where(npc_id).get("map", "")) == map_id


# ---- light, clock and calendar ------------------------------------------------------
## The tint for a part of the day (white when none is set).
func light_color(phase_name: String = "") -> Color:
	return tints.get(phase() if phase_name == "" else phase_name, Color.WHITE)


## Tints the current 2D map for the part of the day. Does nothing without "tint" data or with [member lighting] off.
func apply_light(animate: bool = true) -> void:
	if not lighting or tints.is_empty() or not is_inside_tree():
		return
	var scene := get_tree().current_scene
	if scene == null or not (scene is Node2D):
		return
	var mod := scene.get_node_or_null("KilnDayLight") as CanvasModulate
	if mod == null:
		mod = CanvasModulate.new()
		mod.name = "KilnDayLight"
		mod.color = light_color()
		scene.add_child(mod)
		return
	if animate:
		create_tween().tween_property(mod, "color", light_color(), 1.5)
	else:
		mod.color = light_color()


## The line the clock shows: weekday, time, part of the day and any holiday.
func clock_line() -> String:
	var line := "%s %s  %s" % [weekday_label(), clock_text(), phase_label()]
	if holiday() != "":
		line += "  " + _t(holiday())
	return line


## Shows or hides the clock in the top right corner.
func show_clock(on: bool = true) -> void:
	if not on:
		if _hud != null:
			_hud.queue_free()
		_hud = null
		_hud_label = null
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
	_hud_label = Label.new()
	_hud_label.name = "Clock"
	_hud_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	panel.add_child(_hud_label)
	add_child(_hud)
	_update_clock()


func _update_clock() -> void:
	if _hud_label != null:
		_hud_label.text = clock_line()


## Days in the month that [param at_day] falls in (7 when no months are set).
func month_length(at_day: int = -1) -> int:
	if months.is_empty():
		return 7
	return int(months[_month_and_day(_day if at_day < 0 else at_day)[0]]["days"])


## Opens a calendar of this month with today and holidays marked. Await it.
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
	var title := Label.new()
	title.name = "Title"
	title.text = ("%s, year %d" % [month_label(), year()]) if not months.is_empty() else "Week of day %d" % _day
	title.add_theme_font_size_override("font_size", 22)
	column.add_child(title)
	var grid := GridContainer.new()
	grid.name = "Days"
	grid.columns = weekdays.size()
	column.add_child(grid)
	for w in weekdays:
		var head := Label.new()
		head.text = _t(str(w))
		head.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		head.custom_minimum_size = Vector2(44, 24)
		grid.add_child(head)
	var first := _day - day_of_month() + 1 if not months.is_empty() else _day - weekdays.find(weekday())
	for i in weekdays.find(weekday(maxi(first, 1))):
		grid.add_child(Control.new())
	for d in month_length():
		var at := first + d
		var cell := Label.new()
		cell.name = "Day_%d" % (d + 1)
		cell.text = str(day_of_month(at)) if not months.is_empty() else str(at)
		cell.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		cell.custom_minimum_size = Vector2(44, 28)
		var feast := holiday(at)
		if feast != "":
			cell.add_theme_color_override("font_color", Color(1.0, 0.7, 0.2))
			cell.tooltip_text = _t(feast)
		if at == _day:
			cell.add_theme_color_override("font_color", Color(0.45, 1.0, 0.55))
			cell.text = "[" + cell.text + "]"
		grid.add_child(cell)
	var close := Button.new()
	close.name = "Close"
	close.text = "Close"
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
