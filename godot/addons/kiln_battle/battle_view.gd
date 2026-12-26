class_name KilnBattleView
extends Control
## Kiln Kit: the battle screen: foes, the party with HP and MP bars, the log and the command menu.
## KilnBattle shows its own when a fight starts. To use yours, put a KilnBattleView in a scene (restyle or extend it)
## and set KilnBattle.view to it before the fight; KilnBattle builds it, asks it for the party's actions and clears it.

signal _menu_done

var _built := false
var _foe_box: VBoxContainer = null
var _party_box: VBoxContainer = null
var _menu_box: VBoxContainer = null
var _log_label: Label = null
var _choice: Variant = null
var _can_go_back := false
var _given_up := false


# The KilnBattle autoload, typed so its functions' results keep their types.
const Battle := preload("battle.gd")


func _battle() -> Battle:
	return get_node_or_null("/root/KilnBattle") as Battle


func _ready() -> void:
	# One that was not given a size (added from code) fills the screen.
	set_anchors_preset(Control.PRESET_FULL_RECT, size == Vector2.ZERO)


func _style(border: Color) -> StyleBoxFlat:
	var box := StyleBoxFlat.new()
	box.bg_color = Color(0.1, 0.08, 0.075, 0.96)
	box.border_color = border
	box.set_border_width_all(2)
	box.set_corner_radius_all(8)
	box.content_margin_left = 14
	box.content_margin_right = 14
	box.content_margin_top = 10
	box.content_margin_bottom = 10
	return box


## Makes the screen for the fight that is starting (KilnBattle calls it).
func build() -> void:
	clear()
	_given_up = false
	var battle := _battle()
	var backdrop := str(battle.troops.get(battle.troop_id, {}).get("background", ""))
	if backdrop != "" and ResourceLoader.exists(backdrop):
		var wall := TextureRect.new()
		wall.name = "Background"
		wall.texture = load(backdrop)
		wall.set_anchors_preset(Control.PRESET_FULL_RECT)
		wall.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		wall.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_COVERED
		add_child(wall)
	var dim := ColorRect.new()
	dim.color = Color(0, 0, 0, 0.65 if backdrop == "" else 0.3)
	dim.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(dim)
	var column := VBoxContainer.new()
	column.set_anchors_preset(Control.PRESET_FULL_RECT)
	column.offset_left = 24
	column.offset_top = 24
	column.offset_right = -24
	column.offset_bottom = -24
	column.add_theme_constant_override("separation", 10)
	add_child(column)
	var foe_panel := PanelContainer.new()
	foe_panel.size_flags_vertical = Control.SIZE_EXPAND_FILL
	foe_panel.add_theme_stylebox_override("panel", _style(Color(0.85, 0.3, 0.25)))
	column.add_child(foe_panel)
	_foe_box = VBoxContainer.new()
	_foe_box.name = "Foes"
	foe_panel.add_child(_foe_box)
	_log_label = Label.new()
	_log_label.name = "Log"
	_log_label.custom_minimum_size = Vector2(0, 80)
	column.add_child(_log_label)
	var bottom := HBoxContainer.new()
	bottom.add_theme_constant_override("separation", 10)
	column.add_child(bottom)
	var party_panel := PanelContainer.new()
	party_panel.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	party_panel.add_theme_stylebox_override("panel", _style(Color(1.0, 0.48, 0.18)))
	bottom.add_child(party_panel)
	_party_box = VBoxContainer.new()
	_party_box.name = "Party"
	party_panel.add_child(_party_box)
	var menu_panel := PanelContainer.new()
	menu_panel.custom_minimum_size = Vector2(220, 0)
	menu_panel.add_theme_stylebox_override("panel", _style(Color(1.0, 0.48, 0.18)))
	bottom.add_child(menu_panel)
	_menu_box = VBoxContainer.new()
	_menu_box.name = "Menu"
	menu_panel.add_child(_menu_box)
	_built = true
	refresh()


## Empties the screen (between battles).
func clear() -> void:
	for child in get_children():
		remove_child(child)
		child.queue_free()
	_built = false
	_foe_box = null
	_party_box = null
	_menu_box = null
	_log_label = null


func _bar_row(b: Dictionary, with_mp: bool) -> HBoxContainer:
	var battle := _battle()
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	var name_label := Label.new()
	name_label.custom_minimum_size = Vector2(130, 0)
	var tags := ""
	for id in b["states"]:
		tags += " [%s]" % battle.tr(str(battle.state_info(id).get("name", id)))
	name_label.text = str(b["name"]) + tags
	row.add_child(name_label)
	var bar := ProgressBar.new()
	bar.max_value = maxi(int(b["max_hp"]), 1)
	bar.value = int(b["hp"])
	bar.custom_minimum_size = Vector2(150, 18)
	bar.show_percentage = false
	row.add_child(bar)
	var numbers := Label.new()
	numbers.text = battle.tr("HP %d/%d") % [b["hp"], b["max_hp"]] + ("   " + battle.tr("MP %d") % b["mp"] if with_mp else "")
	row.add_child(numbers)
	return row


func _battler_view(b: Dictionary) -> Control:
	var battle := _battle()
	var path := str(b["data"].get("sprite", ""))
	if path == "" or not ResourceLoader.exists(path):
		return null
	var texture: Texture2D = load(path)
	var frames := maxi(int(b["data"].get("frames", 1)), 1)
	var holder := TextureRect.new()
	holder.name = "Battler_" + str(b["id"])
	holder.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	holder.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	holder.custom_minimum_size = Vector2(96, 96)
	if frames > 1:
		var atlas := AtlasTexture.new()
		atlas.atlas = texture
		var width := texture.get_width() / frames
		atlas.region = Rect2(0, 0, width, texture.get_height())
		holder.texture = atlas
		var tween := holder.create_tween().set_loops()
		for i in frames:
			tween.tween_callback(func() -> void: atlas.region = Rect2(i * width, 0, width, texture.get_height()))
			tween.tween_interval(0.15)
	else:
		holder.texture = texture
	if not battle.is_alive(b):
		holder.modulate = Color(1, 1, 1, 0.3)
	return holder


## Redraws the fighters and the log.
func refresh() -> void:
	if not _built:
		return
	var battle := _battle()
	for box in [_foe_box, _party_box]:
		for child in box.get_children():
			box.remove_child(child)
			child.queue_free()
	var stage := HBoxContainer.new()
	stage.name = "Stage"
	stage.add_theme_constant_override("separation", 16)
	stage.alignment = BoxContainer.ALIGNMENT_BEGIN if not battle.side_view else BoxContainer.ALIGNMENT_CENTER
	var foe_sprites := HBoxContainer.new()
	var party_sprites := HBoxContainer.new()
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for b in battle.foes:
		var view := _battler_view(b)
		if view != null:
			foe_sprites.add_child(view)
	for b in battle.party:
		var view := _battler_view(b)
		if view != null and battle.side_view:
			party_sprites.add_child(view)
	if foe_sprites.get_child_count() > 0 or party_sprites.get_child_count() > 0:
		stage.add_child(foe_sprites)
		if battle.side_view:
			stage.add_child(spacer)
			stage.add_child(party_sprites)
		_foe_box.add_child(stage)
	for b in battle.foes:
		var row := _bar_row(b, false)
		if not battle.is_alive(b):
			row.modulate = Color(1, 1, 1, 0.35)
		_foe_box.add_child(row)
	for b in battle.party:
		_party_box.add_child(_bar_row(b, true))
	var last: Array = battle.log_lines.slice(maxi(battle.log_lines.size() - 4, 0))
	_log_label.text = "\n".join(last)


func _clear_menu() -> void:
	if _menu_box == null:
		return
	for child in _menu_box.get_children():
		_menu_box.remove_child(child)
		child.queue_free()


func _menu(title: String, options: Array) -> Variant:
	_clear_menu()
	if _menu_box == null:
		return null
	var heading := Label.new()
	heading.text = title
	_menu_box.add_child(heading)
	# The first entry that can be picked has the focus, for keyboard and gamepad; Back only when there is no other.
	var first: Button = null
	for entry in options:
		var button := Button.new()
		button.name = "Pick_" + str(entry.get("key", entry["text"]))
		button.text = str(entry["text"])
		button.disabled = not bool(entry.get("enabled", true))
		button.tooltip_text = str(entry.get("why", "")) if button.disabled else ""
		var value: Variant = entry.get("value")
		button.pressed.connect(func() -> void:
			_choice = value
			_menu_done.emit())
		_menu_box.add_child(button)
		if not button.disabled and (first == null or first.name == "Pick_Back"):
			first = button
	if first != null:
		first.grab_focus()
	# A menu with a Back entry also goes back on Escape.
	_can_go_back = options.any(func(o: Dictionary) -> bool: return str(o.get("key", "")) == "Back")
	await _menu_done
	_can_go_back = false
	_clear_menu()
	return null if _given_up else _choice


## Closes the menu that waits for the player: the fight is over before its end (KilnBattle calls it when a slot is loaded).
func give_up() -> void:
	_given_up = true
	_menu_done.emit()


func _unhandled_input(event: InputEvent) -> void:
	if _can_go_back and event.is_action_pressed("ui_cancel"):
		get_viewport().set_input_as_handled()
		_choice = null
		_menu_done.emit()


func _choose_target(user: Dictionary, skill: Dictionary) -> Variant:
	var battle := _battle()
	var kind := str(skill.get("target", "one_foe"))
	if kind.begins_with("all_") or kind == "self":
		return {}
	var list: Array = battle.targets_for(user, skill)
	var options: Array = [{"text": "Back", "key": "Back", "value": null}]
	for t in list:
		options.append({"text": "%s  %d/%d" % [t["name"], t["hp"], t["max_hp"]], "key": "Target_" + str(t["name"]), "value": t})
	return await _menu("Target", options)


## Asks the player what [param b] does; returns an action for KilnBattle.perform.
func choose_action(b: Dictionary) -> Dictionary:
	var battle := _battle()
	while not _given_up:
		var top: Variant = await _menu(str(b["name"]), [
			{"text": "Attack", "key": "Attack", "value": "attack"},
			{"text": "Skills", "key": "Skills", "value": "skills", "enabled": not b["skills"].is_empty()},
			{"text": "Items", "key": "Items", "value": "items", "enabled": _usable_items().size() > 0},
			{"text": "Guard", "key": "Guard", "value": "guard"},
			{"text": "Run", "key": "Run", "value": "escape", "enabled": bool(battle.troops.get(battle.troop_id, {}).get("can_escape", true)), "why": "There is no running from this fight"},
		])
		if top == "guard":
			return {"kind": "guard"}
		if top == "escape":
			return {"kind": "escape"}
		if top == "attack":
			var target: Variant = await _choose_target(b, battle.skill_info("attack"))
			if target != null:
				return {"kind": "skill", "skill": "attack", "target": target}
		elif top == "skills":
			var options: Array = [{"text": "Back", "key": "Back", "value": null}]
			for id in b["skills"]:
				var skill := battle.skill_info(str(id))
				options.append({"text": battle.tr("%s  (%d MP)") % [battle.tr(str(skill.get("name", id))), int(skill.get("mp", 0))], "key": "Skill_" + str(id), "value": str(id), "enabled": battle.can_use(b, str(id))})
			var chosen: Variant = await _menu("Skills", options)
			if chosen != null:
				var target: Variant = await _choose_target(b, battle.skill_info(str(chosen)))
				if target != null:
					return {"kind": "skill", "skill": str(chosen), "target": target}
		elif top == "items":
			var items := battle._items()
			var options: Array = [{"text": "Back", "key": "Back", "value": null}]
			for id in _usable_items():
				options.append({"text": "%s x%d" % [items.item_name(id), items.count(id)], "key": "Item_" + str(id), "value": str(id)})
			var picked: Variant = await _menu("Items", options)
			if picked != null:
				var skill := battle.skill_info(str(items.info(picked).get("skill", "")))
				var target: Variant = await _choose_target(b, skill)
				if target != null:
					return {"kind": "item", "item": str(picked), "target": target}
	return {"kind": "guard"}


func _usable_items() -> Array:
	var battle := _battle()
	var items := battle._items()
	var out: Array = []
	if items == null:
		return out
	for id in items.items:
		if items.count(id) > 0 and str(items.info(id).get("skill", "")) != "":
			out.append(id)
	return out


## Flashes a skill's picture over the screen.
func effect(path: String) -> void:
	if path == "" or not _built or not ResourceLoader.exists(path):
		return
	var pic := TextureRect.new()
	pic.name = "Effect"
	pic.texture = load(path)
	pic.set_anchors_preset(Control.PRESET_CENTER)
	pic.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(pic)
	var tween := create_tween()
	tween.tween_property(pic, "modulate:a", 0.0, 0.5)
	tween.tween_callback(pic.queue_free)
