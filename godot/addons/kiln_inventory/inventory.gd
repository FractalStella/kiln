extends CanvasLayer

# Inventory: the item list, counts, money and equipment, plus the bag window.
# Items live in res://kiln/items.json, a list of
#   {"id": "potion", "name": "Potion", "desc": "...", "price": 10, "max": 99, "kind": "item",
#    "sell": true, "slot": "hand", "stats": {"attack": 3}, "use": [event commands], "consume": true,
#    "icon": "res://icons/potion.png", "category": "Medicine", "rarity": "rare", "tags": ["healing"],
#    "craft": {"ingredients": {"herb": 2}, "yields": 1, "station": "camp"}}
# Rarity (common, uncommon, rare, epic, legendary) colours the name. Category sorts and filters the bag.
# Inventory keeps its own state (carried, money, worn) and saves it with KilnSave slots when KilnSave is there
# (get_state / set_state for a game's own save system). Equipping does not remove the item from the bag; a worn item
# comes off when its last copy leaves the bag.
# Shops (package kiln_shops, KilnShops) and crafting (kiln_crafting, KilnCrafting) build on this and use its window.
# Event command added: {"c": "inventory", "owner": "player"}

## Emitted when items, money or equipment change.
signal changed
## Emitted when the bag, shop or crafting window closes.
signal window_closed

const ITEMS_PATH := "res://kiln/items.json"

var items := {}
## The money's name, shown in the windows.
var currency_name := "gold"
## The items carried: id -> count.
var carried := {}
## The money.
var money := 0
## What each owner wears: owner -> {slot: item id}.
var worn := {}
var window_open := false
var _root: Control = null
var _list: VBoxContainer = null
var _gold_label: Label = null
var _message: Label = null
var _fill := Callable()
var _bag := false
var _owner := "player"
var owners: Array = ["player"]
var _category := ""
var _filters: HBoxContainer = null
var _owner_pick: OptionButton = null
const RARITY := {"common": Color(0.9, 0.9, 0.9), "uncommon": Color(0.45, 0.85, 0.45), "rare": Color(0.4, 0.65, 1.0), "epic": Color(0.75, 0.5, 1.0), "legendary": Color(1.0, 0.7, 0.2)}


func _ready() -> void:
	layer = 60
	process_mode = Node.PROCESS_MODE_ALWAYS
	add_to_group("kiln_mod_readers")
	reload()
	_register_commands.call_deferred()


func _register_commands() -> void:
	var save := _save()
	if save != null:
		save.register("inventory", get_state, set_state)
	var events := get_node_or_null("/root/KilnEvents")
	if events == null:
		return
	events.register_command("inventory", func(c: Dictionary) -> void: await open_inventory(str(c.get("owner", "player"))))


## Re-reads kiln/items.json (and mods).
func reload() -> void:
	items.clear()
	var parsed: Variant = null
	if FileAccess.file_exists(ITEMS_PATH):
		parsed = JSON.parse_string(FileAccess.get_file_as_string(ITEMS_PATH))
	var mods := get_node_or_null("/root/KilnMods")
	if mods != null:
		parsed = mods.merged("items", parsed)
	if parsed is Array:
		for entry in parsed:
			if entry is Dictionary and entry.has("id"):
				items[str(entry["id"])] = entry
	elif parsed is Dictionary:
		for key in parsed:
			var entry: Dictionary = parsed[key].duplicate()
			entry["id"] = str(key)
			items[str(key)] = entry


func _save() -> Node:
	return get_node_or_null("/root/KilnSave")


# ---- items and money --------------------------------------------------------------
## The item's data from items.json, or an empty Dictionary.
func info(id: String) -> Dictionary:
	return items.get(id, {})


func _t(text: String) -> String:
	return tr(text)


## The item's display name, translated when the Localisation plugin is on.
func item_name(id: String) -> String:
	return _t(str(info(id).get("name", id)))


## The bag section an item belongs to.
func category_of(id: String) -> String:
	return str(info(id).get("category", "Items"))


## The colour of an item's name, from its rarity.
func rarity_color(id: String) -> Color:
	return RARITY.get(str(info(id).get("rarity", "common")), RARITY["common"])


## True when the item carries [param tag].
func has_tag(id: String, tag: String) -> bool:
	return tag in info(id).get("tags", [])


## Every item id with [param tag].
func items_with_tag(tag: String) -> Array:
	var out := []
	for id in items:
		if has_tag(str(id), tag):
			out.append(str(id))
	return out


## Item ids sorted by category, then name.
func sorted_ids(ids: Array) -> Array:
	var out := ids.duplicate()
	out.sort_custom(func(a: Variant, b: Variant) -> bool:
		var ca := category_of(str(a))
		var cb := category_of(str(b))
		if ca != cb:
			return ca < cb
		return item_name(str(a)).naturalnocasecmp_to(item_name(str(b))) < 0)
	return out


## Sets who can carry and equip things (the owner picker in the bag shows them).
func set_owners(list: Array) -> void:
	owners = list.duplicate()
	if _owner not in owners and not owners.is_empty():
		_owner = str(owners[0])


## The item's description, translated.
func item_desc(id: String) -> String:
	return _t(str(info(id).get("desc", "")))


## How many of [param id] the player holds.
func count(id: String) -> int:
	return int(carried.get(id, 0))


## The most of one item that can be carried (default 99).
func max_stack(id: String) -> int:
	return int(info(id).get("max", 99))


## The item's buy price.
func price_of(id: String) -> int:
	return int(info(id).get("price", 0))


## The player's money.
func gold() -> int:
	return money


## Adds (or with a negative amount, removes) money.
func add_gold(amount: int) -> void:
	money += amount
	changed.emit()


## Takes [param amount] of money. Returns false and takes nothing when there is not enough.
func spend(amount: int) -> bool:
	if gold() < amount:
		return false
	add_gold(-amount)
	return true


## Adds items up to the stack limit and returns how many were taken.
func give(id: String, amount: int = 1) -> int:
	if amount <= 0:
		return 0
	var accepted := mini(amount, maxi(max_stack(id) - count(id), 0))
	if accepted > 0:
		carried[id] = count(id) + accepted
		changed.emit()
	return accepted


## Removes items. Returns false (and takes nothing) when the player does not have that many.
func take(id: String, amount: int = 1) -> bool:
	if amount <= 0 or count(id) < amount:
		return false
	carried[id] = count(id) - amount
	if int(carried[id]) <= 0:
		carried.erase(id)
	_drop_worn(id)
	changed.emit()
	return true


# A worn item comes off once fewer copies are left than characters wearing it.
func _drop_worn(id: String) -> void:
	for who in _wearers(id):
		if _wearers(id).size() <= count(id):
			break
		var now: Dictionary = worn.get(who, {})
		for slot in now.keys():
			if str(now[slot]) == id:
				now.erase(slot)


func _wearers(id: String) -> Array:
	var out := []
	for who in worn:
		if id in (worn[who] as Dictionary).values():
			out.append(str(who))
	return out


# ---- equipment ---------------------------------------------------------------------
## A Dictionary of slot to item id that [param owner_id] is wearing.
func equipped(owner_id: String = "player") -> Dictionary:
	return (worn.get(owner_id, {}) as Dictionary).duplicate()


## Wears an item in its slot. Returns [code]{ok, replaced}[/code]. The item stays in the bag.
func equip(id: String, owner_id: String = "player") -> Dictionary:
	var slot := str(info(id).get("slot", ""))
	if slot == "":
		return {"ok": false, "reason": "not equipment"}
	if count(id) < 1:
		return {"ok": false, "reason": "missing"}
	var others := _wearers(id).filter(func(who: String) -> bool: return who != owner_id)
	if not (str(owner_id) in _wearers(id)) and others.size() >= count(id):
		return {"ok": false, "reason": "worn"}
	if not worn.has(owner_id):
		worn[owner_id] = {}
	var replaced := str(worn[owner_id].get(slot, ""))
	worn[owner_id][slot] = id
	changed.emit()
	return {"ok": true, "replaced": replaced}


## Takes off whatever is in [param slot].
func unequip(slot: String, owner_id: String = "player") -> bool:
	if not (worn.get(owner_id, {}) as Dictionary).has(slot):
		return false
	worn[owner_id].erase(slot)
	changed.emit()
	return true


## What Inventory keeps between sessions: carried items, money and what is worn. For a game's own save system.
func get_state() -> Dictionary:
	return {"carried": carried.duplicate(), "money": money, "worn": worn.duplicate(true)}


## Puts back what [method get_state] returned ({} empties it, as for a new game).
func set_state(state: Dictionary) -> void:
	carried = state.get("carried", {}).duplicate()
	money = int(state.get("money", 0))
	worn = state.get("worn", {}).duplicate(true)
	changed.emit()


## A stat of [param owner_id]: [param base] plus the stats of everything the owner wears.
func stat(stat_name: String, owner_id: String = "player", base: float = 0.0) -> float:
	var total := base
	var now := equipped(owner_id)
	for slot in now:
		total += float(info(str(now[slot])).get("stats", {}).get(stat_name, 0))
	return total


## Consumes the item (unless [code]consume: false[/code]) and runs its [code]use[/code] event commands. Await it.
func use(id: String, _owner_id: String = "player") -> bool:
	var entry := info(id)
	if entry.is_empty() or count(id) < 1 or not entry.has("use"):
		return false
	# Before the commands, which may wait for the player: using it again meanwhile must find one less.
	if bool(entry.get("consume", true)):
		take(id, 1)
	var events := get_node_or_null("/root/KilnEvents")
	if events != null:
		await events.run(entry["use"], "item:" + id)
	changed.emit()
	return true


# ---- windows -----------------------------------------------------------------------
func _style(border: Color) -> StyleBoxFlat:
	var box := StyleBoxFlat.new()
	box.bg_color = Color(0.12, 0.094, 0.086, 0.97)
	box.border_color = border
	box.set_border_width_all(2)
	box.set_corner_radius_all(10)
	box.content_margin_left = 20
	box.content_margin_right = 20
	box.content_margin_top = 16
	box.content_margin_bottom = 16
	return box


var _header := Callable()


func _open_window(title: String) -> void:
	_close_window()
	window_open = true
	_root = Control.new()
	_root.name = "KilnInventoryWindow"
	_root.set_anchors_preset(Control.PRESET_FULL_RECT)
	var dim := ColorRect.new()
	dim.color = Color(0, 0, 0, 0.55)
	dim.set_anchors_preset(Control.PRESET_FULL_RECT)
	_root.add_child(dim)
	var centre := CenterContainer.new()
	centre.set_anchors_preset(Control.PRESET_FULL_RECT)
	_root.add_child(centre)
	var panel := PanelContainer.new()
	panel.custom_minimum_size = Vector2(560, 440)
	panel.add_theme_stylebox_override("panel", _style(Color(1.0, 0.48, 0.18)))
	centre.add_child(panel)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 8)
	panel.add_child(column)
	var head := HBoxContainer.new()
	column.add_child(head)
	var heading := Label.new()
	heading.text = title
	heading.name = "Title"
	heading.add_theme_font_size_override("font_size", 22)
	heading.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(heading)
	_gold_label = Label.new()
	_gold_label.name = "Gold"
	head.add_child(_gold_label)
	if _bag and owners.size() > 1:
		_owner_pick = OptionButton.new()
		_owner_pick.name = "Owner"
		for who in owners:
			_owner_pick.add_item(str(who))
		_owner_pick.select(maxi(0, owners.find(_owner)))
		_owner_pick.item_selected.connect(func(index: int) -> void:
			_owner = str(owners[index])
			refresh_window())
		head.add_child(_owner_pick)
	if _bag:
		_filters = HBoxContainer.new()
		_filters.name = "Filters"
		column.add_child(_filters)
	if _header.is_valid():
		_header.call(column)
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.custom_minimum_size = Vector2(0, 260)
	column.add_child(scroll)
	_list = VBoxContainer.new()
	_list.name = "List"
	_list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(_list)
	_message = Label.new()
	_message.name = "Message"
	column.add_child(_message)
	var close := Button.new()
	close.name = "Close"
	close.text = "Close"
	close.pressed.connect(close_window)
	column.add_child(close)
	add_child(_root)


## Closes the open window (bag, shop or crafting).
func close_window() -> void:
	if not window_open:
		return
	_close_window()
	window_open = false
	window_closed.emit()


func _close_window() -> void:
	_filters = null
	_owner_pick = null
	if _root != null:
		_root.queue_free()
		_root = null


func _unhandled_input(event: InputEvent) -> void:
	if window_open and event.is_action_pressed("ui_cancel"):
		get_viewport().set_input_as_handled()
		close_window()


## Adds a row to the open window's list: an item (with icon, rarity colour and description when [param id] is set), a detail and a button. For shops and crafting.
func add_row(label: String, detail: String, button_text: String, button_name: String, enabled: bool, on_press: Callable, id: String = "") -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 12)
	if id != "":
		var icon_path := str(info(id).get("icon", ""))
		if icon_path != "" and ResourceLoader.exists(icon_path):
			var pic := TextureRect.new()
			pic.name = "Icon"
			pic.texture = load(icon_path)
			pic.custom_minimum_size = Vector2(32, 32)
			pic.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
			pic.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
			row.add_child(pic)
	var text_column := VBoxContainer.new()
	text_column.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(text_column)
	var name_label := Label.new()
	name_label.text = label
	if id != "":
		name_label.add_theme_color_override("font_color", rarity_color(id))
	text_column.add_child(name_label)
	if id != "" and item_desc(id) != "":
		var desc_label := Label.new()
		desc_label.name = "Desc"
		desc_label.text = item_desc(id)
		desc_label.add_theme_font_size_override("font_size", 12)
		desc_label.modulate = Color(1, 1, 1, 0.65)
		desc_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		text_column.add_child(desc_label)
	var detail_label := Label.new()
	detail_label.text = detail
	row.add_child(detail_label)
	if button_text != "":
		var button := Button.new()
		button.name = button_name
		button.text = button_text
		button.disabled = not enabled
		button.pressed.connect(on_press)
		row.add_child(button)
	_list.add_child(row)


## Shows a short message under the open window's list.
func say(text: String) -> void:
	if _message != null:
		_message.text = text


## Rebuilds the open window's list.
func refresh_window() -> void:
	if _list == null:
		return
	for child in _list.get_children():
		child.queue_free()
		_list.remove_child(child)
	if _gold_label != null:
		_gold_label.text = "%s: %d" % [tr(currency_name.capitalize()), gold()]
	if _bag:
		_refresh_inventory()
	elif _fill.is_valid():
		_fill.call()
	_focus_first.call_deferred()


func _refresh_inventory() -> void:
	var worn := equipped(_owner)
	var any := false
	var present := {}
	for id in items:
		if count(id) > 0:
			present[category_of(id)] = true
	if _category != "" and not present.has(_category):
		_category = ""
	if _filters != null:
		for child in _filters.get_children():
			_filters.remove_child(child)
			child.queue_free()
		if present.size() > 1:
			for label in [""] + present.keys():
				var chip := Button.new()
				chip.name = "Filter_" + str(label)
				chip.text = "All" if label == "" else str(label)
				chip.toggle_mode = true
				chip.button_pressed = _category == label
				chip.pressed.connect(func() -> void:
					_category = label
					refresh_window())
				_filters.add_child(chip)
	for id in sorted_ids(items.keys()):
		var have := count(id)
		if have <= 0 or (_category != "" and category_of(id) != _category):
			continue
		any = true
		var entry := info(id)
		var slot := str(entry.get("slot", ""))
		if slot != "":
			var on: bool = str(worn.get(slot, "")) == id
			add_row(item_name(id), "x%d" % have + ("  " + tr("worn") if on else ""), "Take off" if on else "Wear", "Equip_" + id, true, func() -> void:
				if on:
					unequip(slot, _owner)
				else:
					equip(id, _owner)
				refresh_window(), id)
		elif entry.has("use"):
			add_row(item_name(id), "x%d" % have, "Use", "Use_" + id, true, func() -> void:
				await use(id, _owner)
				refresh_window(), id)
		else:
			add_row(item_name(id), "x%d" % have, "", "", false, Callable(), id)
	if not any:
		add_row("Your bag is empty.", "", "", "", false, Callable())


func _focus_first() -> void:
	if _list == null:
		return
	for row in _list.get_children():
		for child in row.get_children():
			if child is Button and not child.disabled:
				child.grab_focus()
				return


## Opens a list window, as shops and crafting do: [param fill] adds the rows (with [method add_row]) each time the list is rebuilt, [param header] (optional) gets the window's column once to add tabs. Await it to wait until it closes.
func open_list_window(title: String, fill: Callable, header: Callable = Callable()) -> void:
	if window_open:
		return
	_bag = false
	_fill = fill
	_header = header
	_open_window(title)
	refresh_window()
	await window_closed


## Opens the bag window for [param owner_id]. Await it.
func open_inventory(owner_id: String = "player") -> void:
	if window_open:
		return
	_bag = true
	_fill = Callable()
	_header = Callable()
	_owner = owner_id
	_open_window(_t("Bag"))
	refresh_window()
	await window_closed


## Called by KilnMods after it loads mods: reads the data again with theirs merged in.
func mods_changed() -> void:
	reload()
