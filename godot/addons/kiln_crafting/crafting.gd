extends Node
## Kiln Kit: crafting. An item with a "craft" recipe ({"ingredients": {"herb": 2}, "yields": 1, "station": "camp"}, in the
## Inventory package's item list) can be made from its ingredients. Autoload name: KilnCrafting.
## Event command added: {"c": "craft", "station": "camp", "title": "Campfire"}

## Emitted after something was made.
signal crafted(id: String, made: int)

var _station := ""


func _ready() -> void:
	_register_commands.call_deferred()


func _register_commands() -> void:
	var events := get_node_or_null("/root/KilnEvents")
	if events != null:
		events.register_command("craft", func(c: Dictionary) -> void: await open_crafting(str(c.get("station", "")), str(c.get("title", "Crafting"))))


func _inventory() -> Node:
	return get_node_or_null("/root/KilnInventory")


## The recipe of an item: ingredients, yields, station.
func recipe(id: String) -> Dictionary:
	return _inventory().info(id).get("craft", {})


## True when every ingredient is in the bag and there is room for everything the recipe makes.
func can_craft(id: String) -> bool:
	var r := recipe(id)
	if r.is_empty():
		return false
	var inv := _inventory()
	var need: Dictionary = r.get("ingredients", {})
	for ingredient in need:
		if inv.count(str(ingredient)) < int(need[ingredient]):
			return false
	return inv.count(id) + int(r.get("yields", 1)) <= inv.max_stack(id)


## Uses the ingredients and gives the result. Returns {"ok": bool, "made": int}.
func craft(id: String) -> Dictionary:
	if not can_craft(id):
		return {"ok": false, "made": 0}
	var inv := _inventory()
	var r := recipe(id)
	var need: Dictionary = r.get("ingredients", {})
	for ingredient in need:
		inv.take(str(ingredient), int(need[ingredient]))
	var made: int = inv.give(id, int(r.get("yields", 1)))
	crafted.emit(id, made)
	return {"ok": true, "made": made}


func _fill() -> void:
	var inv := _inventory()
	var any := false
	for id in inv.sorted_ids(inv.items.keys()):
		var r := recipe(id)
		if r.is_empty() or (str(r.get("station", "")) != "" and str(r.get("station", "")) != _station):
			continue
		any = true
		var parts := []
		var need: Dictionary = r.get("ingredients", {})
		for ingredient in need:
			parts.append("%s x%d (%d)" % [inv.item_name(str(ingredient)), int(need[ingredient]), inv.count(str(ingredient))])
		inv.add_row(inv.item_name(id), ", ".join(parts), tr("Make"), "Make_" + id, can_craft(id), func() -> void:
			var result := craft(id)
			inv.say(tr("Made %s.") % inv.item_name(id) if result["ok"] else "Cannot make that.")
			inv.refresh_window(), id)
	if not any:
		inv.add_row(tr("Nothing to make here."), "", "", "", false, Callable())


## Opens the crafting window for [param station] ("" = recipes that need no station). Await it.
func open_crafting(station: String = "", title: String = "Crafting") -> void:
	var inv := _inventory()
	if inv == null or inv.window_open:
		return
	_station = station
	await inv.open_list_window(tr(title), _fill)
