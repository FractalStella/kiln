extends CanvasLayer

# Items, money, equipment, shops and an inventory screen.
# Items live in res://kiln/items.json, a list of
#   {"id": "potion", "name": "Potion", "desc": "...", "price": 10, "max": 99, "kind": "item",
#    "sell": true, "slot": "hand", "stats": {"attack": 3}, "use": [event commands], "consume": true,
#    "icon": "res://icons/potion.png", "category": "Medicine", "rarity": "rare", "tags": ["healing"],
#    "craft": {"ingredients": {"herb": 2}, "yields": 1, "station": "camp"}}
# Rarity (common, uncommon, rare, epic, legendary) colours the name. Category sorts and filters the bag.
# Crafting: an item with "craft" can be made from its ingredients in the crafting window (event command "craft").
# Counts live in KilnSave (give_item / take_item events and conditions keep working). Money is the KilnSave
# variable named by `currency_var`. Equipping does not remove the item from the inventory.
# Event commands added: {"c": "shop", "title": "..", "stock": ["potion", {"item": "sword", "price": 40, "stock": 1}], "id": "smithy"}
#                       {"c": "inventory"}

## Emitted when items, money or equipment change.
signal changed
## Emitted when the shop or bag window closes.
signal window_closed

const ITEMS_PATH := "res://kiln/items.json"

var items := {}
var currency_var := "gold"
var sell_ratio := 0.5
var window_open := false
var _root: Control = null
var _list: VBoxContainer = null
var _gold_label: Label = null
var _message: Label = null
var _mode := "buy"
var _shop := {}
var _owner := "player"
var owners: Array = ["player"]
var _category := ""
var _filters: HBoxContainer = null
var _owner_pick: OptionButton = null
const RARITY := {"common": Color(0.9, 0.9, 0.9), "uncommon": Color(0.45, 0.85, 0.45), "rare": Color(0.4, 0.65, 1.0), "epic": Color(0.75, 0.5, 1.0), "legendary": Color(1.0, 0.7, 0.2)}


func _ready() -> void:
	layer = 60
	process_mode = Node.PROCESS_MODE_ALWAYS
	reload()
	_register_commands.call_deferred()


func _register_commands() -> void:
	var events := get_node_or_null("/root/KilnEvents")
	if events == null:
		return
	events.register_command("shop", func(c: Dictionary) -> void: await open_shop(c))
	events.register_command("craft", func(c: Dictionary) -> void: await open_crafting(str(c.get("station", "")), str(c.get("title", "Crafting"))))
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
	var i18n := get_node_or_null("/root/KilnI18n")
	return i18n.t(text) if i18n != null else text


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


## The recipe of an item: ingredients, yields, station.
func recipe(id: String) -> Dictionary:
	return info(id).get("craft", {})


## True when every ingredient is in the bag and there is room for the result.
func can_craft(id: String) -> bool:
	var r := recipe(id)
	if r.is_empty():
		return false
	var need: Dictionary = r.get("ingredients", {})
	for ingredient in need:
		if count(str(ingredient)) < int(need[ingredient]):
			return false
	return count(id) < max_stack(id)


## Uses the ingredients and gives the result. Returns {"ok": bool, "made": int}.
func craft(id: String) -> Dictionary:
	if not can_craft(id):
		return {"ok": false, "made": 0}
	var r := recipe(id)
	var need: Dictionary = r.get("ingredients", {})
	for ingredient in need:
		take(str(ingredient), int(need[ingredient]))
	var made := int(r.get("yields", 1))
	give(id, made)
	changed.emit()
	return {"ok": true, "made": made}


## The item's description, translated.
func item_desc(id: String) -> String:
	return _t(str(info(id).get("desc", "")))


## How many of [param id] the player holds.
func count(id: String) -> int:
	var s := _save()
	return s.item_count(id) if s != null else 0


## The most of one item that can be carried (default 99).
func max_stack(id: String) -> int:
	return int(info(id).get("max", 99))


## The item's buy price.
func price_of(id: String) -> int:
	return int(info(id).get("price", 0))


## What a shop pays for one (half the price by default).
func sell_price(id: String) -> int:
	return int(floor(price_of(id) * sell_ratio))


## False for key items, items marked [code]sell: false[/code] and items without a price.
func can_sell(id: String) -> bool:
	var entry := info(id)
	return not entry.is_empty() and bool(entry.get("sell", true)) and str(entry.get("kind", "item")) != "key" and price_of(id) > 0


## The player's money (the variable named by [member currency_var]).
func gold() -> int:
	var s := _save()
	return int(s.get_var(currency_var, 0)) if s != null else 0


## Adds (or with a negative amount, removes) money.
func add_gold(amount: int) -> void:
	var s := _save()
	if s != null:
		s.set_var(currency_var, gold() + amount)
	changed.emit()


## Takes [param amount] of money. Returns false and takes nothing when there is not enough.
func spend(amount: int) -> bool:
	if gold() < amount:
		return false
	add_gold(-amount)
	return true


# Adds as many as fit under the item's stack limit and returns how many were taken.
## Adds items up to the stack limit and returns how many were taken.
func give(id: String, amount: int = 1) -> int:
	var s := _save()
	if s == null or amount <= 0:
		return 0
	var accepted := mini(amount, maxi(max_stack(id) - count(id), 0))
	if accepted > 0:
		s.add_item(id, accepted)
		changed.emit()
	return accepted


## Removes items. Returns false when the player does not have that many.
func take(id: String, amount: int = 1) -> bool:
	var s := _save()
	var ok: bool = s != null and s.take_item(id, amount)
	if ok:
		changed.emit()
	return ok


## Buys [param amount] of [param id]. Returns [code]{ok, reason, spent}[/code]; reasons are gold, full and unknown. [param price] overrides the item's price.
func buy(id: String, amount: int = 1, price: int = -1) -> Dictionary:
	if not items.has(id):
		return {"ok": false, "reason": "unknown"}
	var each := price if price >= 0 else price_of(id)
	if gold() < each * amount:
		return {"ok": false, "reason": "gold"}
	if count(id) + amount > max_stack(id):
		return {"ok": false, "reason": "full"}
	spend(each * amount)
	give(id, amount)
	return {"ok": true, "spent": each * amount}


## Sells items back. Returns [code]{ok, reason, earned}[/code].
func sell(id: String, amount: int = 1) -> Dictionary:
	if not can_sell(id):
		return {"ok": false, "reason": "unsellable"}
	if count(id) < amount:
		return {"ok": false, "reason": "missing"}
	take(id, amount)
	var earned := sell_price(id) * amount
	add_gold(earned)
	return {"ok": true, "earned": earned}


# ---- equipment ---------------------------------------------------------------------
## A Dictionary of slot to item id that [param owner_id] is wearing.
func equipped(owner_id: String = "player") -> Dictionary:
	var s := _save()
	if s == null:
		return {}
	var stored = s.get_flag("equip:" + owner_id, {})
	return stored.duplicate() if stored is Dictionary else {}


## Wears an item in its slot. Returns [code]{ok, replaced}[/code]. The item stays in the bag.
func equip(id: String, owner_id: String = "player") -> Dictionary:
	var slot := str(info(id).get("slot", ""))
	if slot == "":
		return {"ok": false, "reason": "not equipment"}
	if count(id) < 1:
		return {"ok": false, "reason": "missing"}
	var now := equipped(owner_id)
	var replaced := str(now.get(slot, ""))
	now[slot] = id
	_save().set_flag("equip:" + owner_id, now)
	changed.emit()
	return {"ok": true, "replaced": replaced}


## Takes off whatever is in [param slot].
func unequip(slot: String, owner_id: String = "player") -> bool:
	var now := equipped(owner_id)
	if not now.has(slot):
		return false
	now.erase(slot)
	_save().set_flag("equip:" + owner_id, now)
	changed.emit()
	return true


# Base value (the KilnSave variable "<owner>.<name>") plus the stats of everything the owner wears.
## A stat of [param owner_id]: the variable [code]owner.stat[/code] (or [param base]) plus the stats of everything worn.
func stat(stat_name: String, owner_id: String = "player", base: float = 0.0) -> float:
	var s := _save()
	var total: float = float(s.get_var(owner_id + "." + stat_name, base)) if s != null else base
	for slot in equipped(owner_id):
		total += float(info(str(equipped(owner_id)[slot])).get("stats", {}).get(stat_name, 0))
	return total


## Runs the item's [code]use[/code] event commands and consumes it unless [code]consume: false[/code]. Await it.
func use(id: String, _owner_id: String = "player") -> bool:
	var entry := info(id)
	if entry.is_empty() or count(id) < 1 or not entry.has("use"):
		return false
	var events := get_node_or_null("/root/KilnEvents")
	if events != null:
		await events.run(entry["use"], "item:" + id)
	if bool(entry.get("consume", true)):
		take(id, 1)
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


func _open_window(title: String) -> void:
	_close_window()
	window_open = true
	_root = Control.new()
	_root.name = "KilnItemsWindow"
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
	if _shop.is_empty() and owners.size() > 1:
		_owner_pick = OptionButton.new()
		_owner_pick.name = "Owner"
		for who in owners:
			_owner_pick.add_item(str(who))
		_owner_pick.select(maxi(0, owners.find(_owner)))
		_owner_pick.item_selected.connect(func(index: int) -> void:
			_owner = str(owners[index])
			_refresh())
		head.add_child(_owner_pick)
	if _shop.is_empty():
		_filters = HBoxContainer.new()
		_filters.name = "Filters"
		column.add_child(_filters)
	if not _shop.is_empty() and not _shop.has("craft"):
		var tabs := HBoxContainer.new()
		column.add_child(tabs)
		for mode in ["buy", "sell"]:
			if mode == "sell" and not bool(_shop.get("sell", true)):
				continue
			var tab := Button.new()
			tab.name = "Tab_" + mode
			tab.text = mode.capitalize()
			tab.toggle_mode = true
			tab.button_pressed = _mode == mode
			tab.pressed.connect(func() -> void:
				_mode = mode
				_refresh()
				for other in tabs.get_children():
					other.button_pressed = other.name == "Tab_" + mode)
			tabs.add_child(tab)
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


## Closes the shop or bag window.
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


func _row(label: String, detail: String, button_text: String, button_name: String, enabled: bool, on_press: Callable, id: String = "") -> void:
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


func _say(text: String) -> void:
	if _message != null:
		_message.text = text


func _stock_left(entry: Variant) -> int:
	if not (entry is Dictionary) or not entry.has("stock"):
		return -1
	var key := str(_shop.get("id", ""))
	var s := _save()
	if key != "" and s != null:
		var left: Dictionary = s.get_flag("shopstock:" + key, {})
		return int(left.get(str(entry["item"]), entry["stock"]))
	return int(entry.get("_left", entry["stock"]))


func _use_stock(entry: Dictionary) -> void:
	var key := str(_shop.get("id", ""))
	var s := _save()
	var left := _stock_left(entry) - 1
	if key != "" and s != null:
		var all: Dictionary = s.get_flag("shopstock:" + key, {})
		all[str(entry["item"])] = left
		s.set_flag("shopstock:" + key, all)
	else:
		entry["_left"] = left


func _refresh() -> void:
	if _list == null:
		return
	for child in _list.get_children():
		child.queue_free()
		_list.remove_child(child)
	if _gold_label != null:
		_gold_label.text = "%s: %d" % [currency_var.capitalize(), gold()]
	if _shop.is_empty():
		_refresh_inventory()
		_focus_first.call_deferred()
		return
	if _shop.has("craft"):
		_refresh_crafting()
		_focus_first.call_deferred()
		return
	if _mode == "buy":
		for raw in _shop.get("stock", []):
			var entry: Dictionary = raw if raw is Dictionary else {"item": str(raw)}
			var id := str(entry["item"])
			var each: int = int(entry.get("price", price_of(id)))
			var left := _stock_left(entry)
			var can: bool = items.has(id) and gold() >= each and count(id) < max_stack(id) and left != 0
			var detail := "%d  (have %d)" % [each, count(id)] + ("" if left < 0 else "  left %d" % left)
			_row(item_name(id), detail, "Buy", "Buy_" + id, can, func() -> void:
				var result := buy(id, 1, each)
				if result["ok"]:
					if left >= 0:
						_use_stock(entry)
					_say("Bought %s." % item_name(id))
				else:
					_say({"gold": "Not enough %s." % currency_var, "full": "You cannot carry more.", "unknown": "Not for sale."}.get(result["reason"], "Cannot buy."))
				_refresh(), id)
	else:
		var any := false
		for id in items:
			if count(id) > 0 and can_sell(id):
				any = true
				_row(item_name(id), "%d  (have %d)" % [sell_price(id), count(id)], "Sell", "Sell_" + id, true, func() -> void:
					var result := sell(id, 1)
					_say("Sold %s for %d." % [item_name(id), result["earned"]] if result["ok"] else "Cannot sell that.")
					_refresh(), id)
		if not any:
			_row("Nothing to sell.", "", "", "", false, Callable())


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
					_refresh())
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
			_row(item_name(id), "x%d" % have + ("  worn" if on else ""), "Take off" if on else "Wear", "Equip_" + id, true, func() -> void:
				if on:
					unequip(slot, _owner)
				else:
					equip(id, _owner)
				_refresh(), id)
		elif entry.has("use"):
			_row(item_name(id), "x%d" % have, "Use", "Use_" + id, true, func() -> void:
				await use(id, _owner)
				_refresh(), id)
		else:
			_row(item_name(id), "x%d" % have, "", "", false, Callable(), id)
	if not any:
		_row("Your bag is empty.", "", "", "", false, Callable())


func _refresh_crafting() -> void:
	var station := str(_shop.get("station", ""))
	var any := false
	for id in sorted_ids(items.keys()):
		var r := recipe(id)
		if r.is_empty() or (str(r.get("station", "")) != "" and str(r.get("station", "")) != station):
			continue
		any = true
		var parts := []
		var need: Dictionary = r.get("ingredients", {})
		for ingredient in need:
			parts.append("%s x%d (%d)" % [item_name(str(ingredient)), int(need[ingredient]), count(str(ingredient))])
		_row(item_name(id), ", ".join(parts), "Make", "Make_" + id, can_craft(id), func() -> void:
			var result := craft(id)
			_say("Made %s." % item_name(id) if result["ok"] else "Cannot make that.")
			_refresh(), id)
	if not any:
		_row("Nothing to make here.", "", "", "", false, Callable())


func _focus_first() -> void:
	if _list == null:
		return
	for row in _list.get_children():
		for child in row.get_children():
			if child is Button and not child.disabled:
				child.grab_focus()
				return


## Opens a shop window. [param shop] has [code]title[/code], [code]stock[/code], [code]id[/code] and [code]sell[/code]. Await it to wait until it closes.
func open_shop(shop: Dictionary = {}) -> void:
	if window_open:
		return
	_shop = shop.duplicate(true)
	if not _shop.has("stock"):
		_shop["stock"] = []
	_mode = "buy"
	_open_window(str(shop.get("title", "Shop")))
	_refresh()
	await window_closed


## Opens the bag window for [param owner_id]. Await it.
func open_inventory(owner_id: String = "player") -> void:
	if window_open:
		return
	_shop = {}
	_owner = owner_id
	_open_window("Bag")
	_refresh()
	await window_closed


## Opens the crafting window for [param station] ("" = recipes that need no station). Await it.
func open_crafting(station: String = "", title: String = "Crafting") -> void:
	if window_open:
		return
	_shop = {"craft": true, "station": station, "title": title}
	_open_window(title)
	_refresh()
	await window_closed
