class_name KilnGachaStore
extends Control
## Kiln Kit: the gacha store screen: wallet, open banners with Pull 1 / Pull 10, sparks ready to claim, and the shop.
## Add it to any scene (it fills itself from KilnGacha) and connect closed, or call KilnGacha.open_store().

signal closed

var _list: VBoxContainer = null
var _wallet: Label = null
var _message: Label = null


func _gacha() -> Node:
	return get_node_or_null("/root/KilnGacha")


func _ready() -> void:
	# One that was not given a size (added from code) fills the screen.
	set_anchors_preset(Control.PRESET_FULL_RECT, size == Vector2.ZERO)
	_build()
	refresh()
	var gacha := _gacha()
	if gacha != null:
		gacha.pulled.connect(func(_b: String, _r: Array) -> void: refresh())
		gacha.bought.connect(func(_o: String) -> void: refresh())


func _build() -> void:
	var shade := ColorRect.new()
	shade.color = Color(0.04, 0.03, 0.03, 0.96)
	shade.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(shade)
	var column := VBoxContainer.new()
	column.set_anchors_preset(Control.PRESET_FULL_RECT)
	column.offset_left = 24
	column.offset_top = 20
	column.offset_right = -24
	column.offset_bottom = -20
	add_child(column)
	var head := HBoxContainer.new()
	column.add_child(head)
	_wallet = Label.new()
	_wallet.name = "Wallet"
	_wallet.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_wallet.clip_text = true
	head.add_child(_wallet)
	var close := Button.new()
	close.name = "Close"
	close.text = "Close"
	close.pressed.connect(func() -> void: closed.emit())
	head.add_child(close)
	KilnWindow.make_way_out(close)
	_message = Label.new()
	_message.name = "Message"
	_message.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	column.add_child(_message)
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	column.add_child(scroll)
	_list = VBoxContainer.new()
	_list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(_list)


func _heading(text: String) -> void:
	var label := Label.new()
	label.text = text
	_list.add_child(label)


func _row(text: String) -> HBoxContainer:
	var row := HBoxContainer.new()
	var label := Label.new()
	label.text = text
	label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	row.add_child(label)
	_list.add_child(row)
	return row


func _action(row: HBoxContainer, id: String, text: String, reason: String, run: Callable) -> void:
	var button := Button.new()
	button.name = id
	button.text = text
	button.disabled = reason != ""
	button.tooltip_text = _gacha().block_text(reason)
	button.pressed.connect(run)
	row.add_child(button)


## Rebuilds the store window.
func refresh() -> void:
	if _list == null:
		return
	var gacha := _gacha()
	if gacha == null:
		return
	var wallet: Array = (gacha.data["currencies"] as Dictionary).keys().map(func(c: String) -> String: return "%s %d" % [gacha.currency_name(c), gacha.balance(c)])
	_wallet.text = "   ".join(PackedStringArray(wallet))
	for child in _list.get_children():
		_list.remove_child(child)
		child.queue_free()
	var banners: Array = gacha.open_banners()
	if not banners.is_empty():
		_heading("Banners")
	for b in banners:
		var id := str(b.get("id", ""))
		var cost: Dictionary = gacha.pull_cost(id)
		var money := str(cost["currency"])
		var note: String = gacha.left_text(gacha.time_left(b))
		var row := _row("%s\n%s" % [str(b.get("name", id)), note] if note != "" else str(b.get("name", id)))
		for count in [1, 10]:
			var price: int = int(cost["amount"]) * int(count)
			var price_text := _price_text(price, money)
			_action(row, "Pull_%s_%d" % [id, count], tr("Pull %d: %s") % [count, price_text], "" if gacha.balance(money) >= price else "currency", func() -> void: _store_pull(id, count))
		if gacha.spark_ready(id):
			for wanted in b.get("featured", {}).get(str(b.get("top", "5")), []):
				var pick := str(wanted)
				_action(_row(tr("Spark: %s") % gacha.item_name(pick)), "Spark_" + pick, tr("Claim %s") % gacha.item_name(pick), "", func() -> void:
					gacha.claim_spark(id, pick)
					refresh())
	var shown: Array = gacha.offers().filter(func(o: Dictionary) -> bool: return gacha.window_state(o) != "ended")
	if not shown.is_empty():
		_heading("Shop")
	for entry in shown:
		var offer_id := str(entry.get("id", ""))
		var lines: Array = [str(entry.get("name", offer_id))]
		if str(entry.get("desc", "")) != "":
			lines.append(str(entry["desc"]))
		if int(entry.get("limit", 0)) > 0:
			lines.append(tr("%d of %d bought") % [gacha.times_bought(offer_id), int(entry["limit"])])
		var pay: Dictionary = entry.get("cost", {})
		var price_text := _price_text(int(pay.get("amount", 0)), str(pay.get("currency", "gems")))
		_action(_row("\n".join(PackedStringArray(lines))), "Buy_" + offer_id, price_text, gacha.buy_block(offer_id), func() -> void: _store_buy(offer_id))


func _price_text(amount: int, currency: String) -> String:
	return tr("Free") if amount <= 0 else "%d %s" % [amount, _gacha().currency_name(currency)]


func _store_pull(banner_id: String, count: int) -> void:
	var gacha := _gacha()
	var results: Array = gacha.pull(banner_id, count)
	if results.is_empty():
		_message.text = gacha.block_text(gacha.last_error)
	else:
		var names: Array = results.map(func(r: Dictionary) -> String: return (tr("%s (%s-star, new)") if r["new"] else tr("%s (%s-star)")) % [gacha.item_name(str(r["item"])), r["rarity"]])
		_message.text = ", ".join(PackedStringArray(names))
	refresh()


func _store_buy(offer_id: String) -> void:
	var gacha := _gacha()
	var result: Dictionary = gacha.buy(offer_id)
	_message.text = tr("Bought %s") % tr(str(gacha.offer(offer_id).get("name", offer_id))) if result["ok"] else gacha.block_text(str(result["reason"]))
	refresh()
