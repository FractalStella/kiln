class_name KilnRelationsPanel
extends VBoxContainer
## Lists the characters with their level and points to the next one. Place it in any scene and style it like any
## Control; it follows KilnRelations by itself. KilnRelations.open_window() shows one in a simple window.

## List every character, not only the ones with points.
@export var everyone: bool = false


func _ready() -> void:
	var relations := get_node_or_null("/root/KilnRelations")
	if relations != null:
		relations.changed.connect(func(_id: String, _points: int) -> void: refresh())
	refresh()


## Rebuilds the rows.
func refresh() -> void:
	for child in get_children():
		remove_child(child)
		child.queue_free()
	var relations := get_node_or_null("/root/KilnRelations")
	if relations == null:
		return
	var ids: Array = relations.met(everyone)
	for id in ids:
		var row := HBoxContainer.new()
		row.name = "Person_" + id
		row.add_theme_constant_override("separation", 12)
		var who := Label.new()
		who.text = relations.person_name(id)
		who.custom_minimum_size = Vector2(140, 0)
		row.add_child(who)
		var bar := ProgressBar.new()
		bar.max_value = maxi(relations.max_points(id), 1)
		bar.value = relations.points(id)
		bar.show_percentage = false
		bar.custom_minimum_size = Vector2(160, 16)
		bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.add_child(bar)
		var info := Label.new()
		var next: int = relations.next_level_at(id)
		info.text = relations.level_label(id) + ("" if next < 0 else "  " + tr("(%d to go)") % (next - relations.points(id)))
		row.add_child(info)
		add_child(row)
	if ids.is_empty():
		var none := Label.new()
		none.text = tr("Nobody yet.")
		add_child(none)
