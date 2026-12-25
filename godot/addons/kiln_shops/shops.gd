extends Node
## Kiln Kit: shops. Buying and selling items (package Inventory) for money, with stock limits per shop.
## Autoload name: KilnShops. Event command added: {"c": "shop", "title": "..", "stock": ["potion", {"item": "sword", "price": 40, "stock": 1}], "id": "smithy", "sell": true}

## What a shop pays for an item, as a share of its price.
var sell_ratio := 0.5

## Limited stock left per shop: shop id -> {item id: count}. Saved with KilnSave slots when it is there.
var stock_left := {}
var _shop := {}
var _mode := "buy"


func _ready() -> void:
	_register_commands.call_deferred()


## What Shops keeps between sessions: the stock left in shops with an id. For a game's own save system.
func get_state() -> Dictionary:
	return {"stock_left": stock_left.duplicate(true)}


## Puts back what [method get_state] returned ({} empties it, as for a new game).
func set_state(state: Dictionary) -> void:
	stock_left = state.get("stock_left", {}).duplicate(true)


func _register_commands() -> void:
	var save := _save()
	if save != null:
		save.register("shops", get_state, set_state)
	var events := get_node_or_null("/root/KilnEvents")
	if events != null:
		events.register_command("shop", func(c: Dictionary) -> void: await open_shop(c))


func _inventory() -> Node:
	return get_node_or_null("/root/KilnInventory")


func _save() -> Node:
	return get_node_or_null("/root/KilnSave")


## What a shop pays for one (half the price by default).
func sell_price(id: String) -> int:
	return int(floor(_inventory().price_of(id) * sell_ratio))


## False for key items, items marked [code]sell: false[/code] and items without a price.
func can_sell(id: String) -> bool:
	var inv := _inventory()
	var entry: Dictionary = inv.info(id)
	return not entry.is_empty() and bool(entry.get("sell", true)) and str(entry.get("kind", "item")) != "key" and inv.price_of(id) > 0


## Buys [param amount] of [param id]. Returns [code]{ok, reason, spent}[/code]; reasons are gold, full and unknown. [param price] overrides the item's price.
func buy(id: String, amount: int = 1, price: int = -1) -> Dictionary:
	var inv := _inventory()
	if not inv.items.has(id):
		return {"ok": false, "reason": "unknown"}
	var each: int = price if price >= 0 else inv.price_of(id)
	if inv.gold() < each * amount:
		return {"ok": false, "reason": "gold"}
	if inv.count(id) + amount > inv.max_stack(id):
		return {"ok": false, "reason": "full"}
	inv.spend(each * amount)
	inv.give(id, amount)
	return {"ok": true, "spent": each * amount}


## Sells items back. Returns [code]{ok, reason, earned}[/code].
func sell(id: String, amount: int = 1) -> Dictionary:
	var inv := _inventory()
	if not can_sell(id):
		return {"ok": false, "reason": "unsellable"}
	if inv.count(id) < amount:
		return {"ok": false, "reason": "missing"}
	inv.take(id, amount)
	var earned := sell_price(id) * amount
	inv.add_gold(earned)
	return {"ok": true, "earned": earned}


func _stock_left(entry: Variant) -> int:
	if not (entry is Dictionary) or not entry.has("stock"):
		return -1
	var key := str(_shop.get("id", ""))
	if key != "":
		return int(stock_left.get(key, {}).get(str(entry["item"]), entry["stock"]))
	return int(entry.get("_left", entry["stock"]))


func _use_stock(entry: Dictionary) -> void:
	var key := str(_shop.get("id", ""))
	var left := _stock_left(entry) - 1
	if key != "":
		if not stock_left.has(key):
			stock_left[key] = {}
		stock_left[key][str(entry["item"])] = left
	else:
		entry["_left"] = left


func _tabs(column: VBoxContainer) -> void:
	var tabs := HBoxContainer.new()
	column.add_child(tabs)
	for mode in ["buy", "sell"]:
		if mode == "sell" and not bool(_shop.get("sell", true)):
			continue
		var tab := Button.new()
		tab.name = "Tab_" + mode
		tab.text = tr(mode.capitalize())
		tab.toggle_mode = true
		tab.button_pressed = _mode == mode
		tab.pressed.connect(func() -> void:
			_mode = mode
			_inventory().refresh_window()
			for other in tabs.get_children():
				other.button_pressed = other.name == "Tab_" + mode)
		tabs.add_child(tab)


func _fill() -> void:
	var inv := _inventory()
	var currency: String = inv.currency_name
	if _mode == "buy":
		for raw in _shop.get("stock", []):
			var entry: Dictionary = raw if raw is Dictionary else {"item": str(raw)}
			var id := str(entry["item"])
			var each: int = int(entry.get("price", inv.price_of(id)))
			var left := _stock_left(entry)
			var can: bool = inv.items.has(id) and inv.gold() >= each and inv.count(id) < inv.max_stack(id) and left != 0
			var detail := tr("%d  (have %d)") % [each, inv.count(id)] + ("" if left < 0 else "  " + tr("left %d") % left)
			inv.add_row(inv.item_name(id), detail, tr("Buy"), "Buy_" + id, can, func() -> void:
				var result := buy(id, 1, each)
				if result["ok"]:
					if left >= 0:
						_use_stock(entry)
					inv.say(tr("Bought %s.") % inv.item_name(id))
				else:
					inv.say({"gold": tr("Not enough %s.") % tr(currency), "full": "You cannot carry more.", "unknown": "Not for sale."}.get(result["reason"], "Cannot buy."))
				inv.refresh_window(), id)
		return
	var any := false
	for id in inv.items:
		if inv.count(id) > 0 and can_sell(id):
			any = true
			inv.add_row(inv.item_name(id), tr("%d  (have %d)") % [sell_price(id), inv.count(id)], tr("Sell"), "Sell_" + id, true, func() -> void:
				var result := sell(id, 1)
				inv.say(tr("Sold %s for %d.") % [inv.item_name(id), result["earned"]] if result["ok"] else "Cannot sell that.")
				inv.refresh_window(), id)
	if not any:
		inv.add_row(tr("Nothing to sell."), "", "", "", false, Callable())


## Opens a shop window. [param shop] has [code]title[/code], [code]stock[/code], [code]id[/code] and [code]sell[/code]. Await it to wait until it closes.
func open_shop(shop: Dictionary = {}) -> void:
	var inv := _inventory()
	if inv == null or inv.window_open:
		return
	_shop = shop.duplicate(true)
	if not _shop.has("stock"):
		_shop["stock"] = []
	_mode = "buy"
	await inv.open_list_window(str(shop.get("title", tr("Shop"))), _fill, _tabs)
