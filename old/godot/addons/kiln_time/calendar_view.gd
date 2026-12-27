class_name KilnCalendarView
extends VBoxContainer
## A month of KilnTime's calendar with today and holidays marked. Place and style it anywhere; it follows the clock.

## Colour of today's number.
@export var today_color: Color = Color(0.45, 1.0, 0.55)
## Colour of a holiday's number.
@export var holiday_color: Color = Color(1.0, 0.7, 0.2)


func _ready() -> void:
	var clock := get_node_or_null("/root/KilnTime")
	if clock != null:
		clock.day_changed.connect(func(_d: int) -> void: refresh())
	refresh()


## Rebuilds the month.
func refresh() -> void:
	for child in get_children():
		remove_child(child)
		child.queue_free()
	var clock := get_node_or_null("/root/KilnTime")
	if clock == null:
		return
	var today: int = clock.day()
	var title := Label.new()
	title.name = "Title"
	title.text = (tr("%s, year %d") % [clock.month_label(), clock.year()]) if not clock.months.is_empty() else tr("Week of day %d") % today
	title.add_theme_font_size_override("font_size", 22)
	add_child(title)
	var grid := GridContainer.new()
	grid.name = "Days"
	grid.columns = maxi(clock.weekdays.size(), 1)
	add_child(grid)
	for w in clock.weekdays:
		var head := Label.new()
		head.text = tr(str(w))
		head.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		head.custom_minimum_size = Vector2(44, 24)
		grid.add_child(head)
	var first: int = today - clock.day_of_month() + 1 if not clock.months.is_empty() else today - Array(clock.weekdays).find(clock.weekday())
	for i in Array(clock.weekdays).find(clock.weekday(maxi(first, 1))):
		grid.add_child(Control.new())
	for d in clock.month_length():
		var at: int = first + d
		var cell := Label.new()
		cell.name = "Day_%d" % (d + 1)
		cell.text = str(clock.day_of_month(at)) if not clock.months.is_empty() else str(at)
		cell.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		cell.custom_minimum_size = Vector2(44, 28)
		var feast: String = clock.holiday(at)
		if feast != "":
			cell.add_theme_color_override("font_color", holiday_color)
			cell.tooltip_text = tr(feast)
		if at == today:
			cell.add_theme_color_override("font_color", today_color)
			cell.text = "[" + cell.text + "]"
		grid.add_child(cell)
