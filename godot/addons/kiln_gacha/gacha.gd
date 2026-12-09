extends Node
## Kiln Kit: gacha / loot pulls with published odds, soft and hard pity, featured items, guarantees, spark, duplicates, daily login and stamina.
## Autoload name: KilnGacha. Data: res://kiln/gacha.json (edited in Kiln: Hub > Gacha). Offline: everything is decided on the device.

signal pulled(banner_id: String, results: Array)
signal bought(offer_id: String)
signal store_closed

var payment_handler := Callable()
var ad_handler := Callable()
var now_override := -1.0
var last_error := ""
var _store_layer: CanvasLayer = null
var _store_list: VBoxContainer = null
var _store_wallet: Label = null
var _store_message: Label = null

const FILE := "res://kiln/gacha.json"

var data := {"currencies": {}, "items": {}, "banners": [], "daily": [], "stamina": {"max": 120, "regen_seconds": 360}}
var rng := RandomNumberGenerator.new()


func _ready() -> void:
	rng.randomize()
	load_data()
	_register_commands.call_deferred()


func _register_commands() -> void:
	var save := _save()
	if save != null:
		save.register("gacha", get_state, set_state)
	var events := get_node_or_null("/root/KilnEvents")
	if events != null:
		events.register_command("gacha_shop", func(_c: Dictionary) -> void: await open_store())


## Re-reads kiln/gacha.json.
func load_data() -> void:
	if FileAccess.file_exists(FILE):
		var p = JSON.parse_string(FileAccess.get_file_as_string(FILE))
		if p is Dictionary:
			data.merge(p, true)


## Currencies ("cur:<id>") and owned items ("own:<id>"): name -> count. Saved with KilnSave slots when it is there.
var counts := {}


func _count(key: String) -> int:
	return int(counts.get(key, 0))


func _add(key: String, amount: int) -> void:
	counts[key] = _count(key) + amount
	if int(counts[key]) <= 0:
		counts.erase(key)


## What Gacha keeps between sessions: wallets and owned items. For a game's own save system.
func get_state() -> Dictionary:
	return {"counts": counts.duplicate()}


## Puts back what [method get_state] returned ({} empties it, as for a new game).
func set_state(state: Dictionary) -> void:
	counts = state.get("counts", {}).duplicate()


func _save() -> Node:
	return get_node_or_null("/root/KilnSave")


## The banner Dictionary with this id, or empty.
func banner(id: String) -> Dictionary:
	for b in data["banners"]:
		if str(b.get("id", "")) == id:
			return b
	return {}


# ---- wallet ---------------------------------------------------------------------
## How much of a currency the player has.
func balance(currency: String) -> int:
	return _count("cur:" + currency)


## Gives (or with a negative amount takes) some of a currency.
func add_currency(currency: String, amount: int) -> void:
	_add("cur:" + currency, amount)


## Gives each currency its starting amount on a new game, once.
func new_game_wallet() -> void:
	for c in data["currencies"]:
		var start := int(data["currencies"][c].get("start", 0))
		if start > 0 and balance(c) == 0:
			add_currency(c, start)


## How many copies of an item the player owns.
func owned(item_id: String) -> int:
	return _count("own:" + item_id)


## The current time in seconds (Unix time).
func now_time() -> float:
	return now_override if now_override >= 0.0 else Time.get_unix_time_from_system()


## Reads a date like 2026-12-24 or 2026-12-24 18:00; [param end_of_day] moves a bare date to 23:59:59.
static func parse_time(text: String, end_of_day: bool = false) -> float:
	var clean := text.strip_edges().replace(" ", "T").trim_suffix("Z")
	if clean == "":
		return -1.0
	if clean.length() == 10:
		clean += "T23:59:59" if end_of_day else "T00:00:00"
	elif clean.length() == 16:
		clean += ":00"
	return float(Time.get_unix_time_from_datetime_string(clean))


## "soon", "open" or "closed" for an entry with start and end dates.
func window_state(entry: Dictionary, at: float = -1.0) -> String:
	var now := at if at >= 0.0 else now_time()
	var start := parse_time(str(entry.get("start", "")))
	var finish := parse_time(str(entry.get("end", "")), true)
	if start >= 0.0 and now < start:
		return "soon"
	if finish >= 0.0 and now > finish:
		return "ended"
	return "open"


## True when the banner [param banner_id] can be pulled now.
func is_open(banner_id: String, at: float = -1.0) -> bool:
	var b := banner(banner_id)
	return not b.is_empty() and window_state(b, at) == "open"


## The ids of every banner open at that time.
func open_banners(at: float = -1.0) -> Array:
	return (data["banners"] as Array).filter(func(b: Dictionary) -> bool: return window_state(b, at) == "open")


## Seconds until the entry closes (or opens when it is not open yet).
func time_left(entry: Dictionary, at: float = -1.0) -> float:
	var finish := parse_time(str(entry.get("end", "")), true)
	return -1.0 if finish < 0.0 else maxf(0.0, finish - (at if at >= 0.0 else now_time()))


# ---- pity state ------------------------------------------------------------------
func _state_of(store: Dictionary, id: String) -> Dictionary:
	if not store.has(id):
		store[id] = {"since_top": 0, "since_mid": 0, "lost_5050": false, "total": 0, "spark": 0}
	return store[id]


func _store() -> Dictionary:
	var f: Dictionary = _save().data["flags"]
	if not f.has("gacha"):
		f["gacha"] = {}
	return f["gacha"]


## The pity counters of a banner: pulls since the last top and mid rarity, a lost 50/50, total pulls and spark.
func pity_state(banner_id: String) -> Dictionary:
	var group := str(banner(banner_id).get("pity_group", ""))
	return _state_of(_store(), banner_id if group == "" else "group:" + group)


## Pity, pulls and the next guarantee for the banner.
func banner_state(banner_id: String) -> Dictionary:
	return _state_of(_store(), banner_id)


## One pull. `st` is the banner's pity state and is updated. Returns {item, rarity, featured}.
func roll(b: Dictionary, st: Dictionary, r: RandomNumberGenerator) -> Dictionary:
	var rates: Dictionary = b.get("rates", {"5": 0.006, "4": 0.051, "3": 0.943})
	var pity: Dictionary = b.get("pity", {})
	var top := str(b.get("top", "5"))
	var mid := str(b.get("mid", "4"))
	var hard := int(pity.get("hard", 90))
	var soft := int(pity.get("soft_start", 74))
	var step := float(pity.get("soft_step", 0.06))
	var n := int(st["since_top"]) + 1
	var rate_top := float(rates.get(top, 0.006))
	if soft > 0 and n >= soft:
		rate_top += float(n - soft + 1) * step
	if hard > 0 and n >= hard:
		rate_top = 1.0
	var rarity := ""
	var x := r.randf()
	if x < rate_top:
		rarity = top
	else:
		var g := int(pity.get("guarantee_mid_in", 10))
		if g > 0 and int(st["since_mid"]) + 1 >= g:
			rarity = mid
		else:
			var rest := 0.0
			for k in rates:
				if k != top:
					rest += float(rates[k])
			var y := r.randf() * rest
			for k in rates:
				if k == top:
					continue
				y -= float(rates[k])
				if y <= 0.0:
					rarity = str(k)
					break
			if rarity == "":
				rarity = str(rates.keys()[-1])
	st["total"] = int(st["total"]) + 1
	st["spark"] = int(st["spark"]) + 1
	st["since_top"] = 0 if rarity == top else n
	if rarity == mid or rarity == top:
		st["since_mid"] = 0
	else:
		st["since_mid"] = int(st["since_mid"]) + 1
	var pool: Array = b.get("pool", {}).get(rarity, [])
	var feat: Array = b.get("featured", {}).get(rarity, [])
	var item := ""
	var is_feat := false
	if rarity == top and feat.size() > 0:
		var use_feat: bool = bool(st["lost_5050"]) or r.randf() < float(b.get("featured_rate", 0.5))
		if use_feat:
			item = feat[r.randi() % feat.size()]
			is_feat = true
			st["lost_5050"] = false
		else:
			var others := pool.filter(func(i): return not feat.has(i))
			item = (others if others.size() > 0 else pool)[r.randi() % maxi(1, (others if others.size() > 0 else pool).size())]
			st["lost_5050"] = true
	elif pool.size() > 0:
		item = pool[r.randi() % pool.size()]
	return {"item": item, "rarity": rarity, "featured": is_feat}


## Spends the cost and pulls `count` times. Returns the results (empty when the player cannot pay).
func pull(banner_id: String, count: int = 1) -> Array:
	var b := banner(banner_id)
	last_error = ""
	if b.is_empty():
		last_error = "unknown"
		return []
	if window_state(b) != "open":
		last_error = window_state(b)
		return []
	var cost: Dictionary = b.get("cost", {"currency": "gems", "amount": 160})
	var total := int(cost.get("amount", 160)) * count
	var s := _save()
	if balance(str(cost.get("currency", "gems"))) < total:
		last_error = "currency"
		return []
	add_currency(str(cost.get("currency", "gems")), -total)
	var st := pity_state(banner_id)
	var own := banner_state(banner_id)
	var out := []
	for i in range(count):
		var res := roll(b, st, rng)
		if not is_same(own, st):
			own["total"] = int(own["total"]) + 1
			own["spark"] = int(own["spark"]) + 1
		var it: Dictionary = data["items"].get(res["item"], {})
		res["new"] = owned(res["item"]) == 0
		_add("own:" + res["item"], 1)
		if not res["new"]:
			var shards := int(it.get("shards", 0))
			if shards > 0:
				add_currency("shards", shards)
				res["shards"] = shards
		out.append(res)
	pulled.emit(banner_id, out)
	return out


## True when the player has enough pulls on a banner to claim a chosen item.
func spark_ready(banner_id: String) -> bool:
	var b := banner(banner_id)
	return int(b.get("spark", 0)) > 0 and int(banner_state(banner_id)["spark"]) >= int(b.get("spark", 0))


## Spends the spark of a banner to get the chosen item. Returns false when it is not ready.
func claim_spark(banner_id: String, item_id: String) -> bool:
	if not spark_ready(banner_id):
		return false
	var st := banner_state(banner_id)
	st["spark"] = int(st["spark"]) - int(banner(banner_id).get("spark", 0))
	_add("own:" + item_id, 1)
	return true


## The published odds (what you show players): base rates, pity rules and the effective chance of the next pull.
func odds_table(banner_id: String) -> Dictionary:
	var b := banner(banner_id)
	var st := pity_state(banner_id)
	var pity: Dictionary = b.get("pity", {})
	var top := str(b.get("top", "5"))
	var n := int(st["since_top"]) + 1
	var rate := float(b.get("rates", {}).get(top, 0.0))
	var soft := int(pity.get("soft_start", 0))
	if soft > 0 and n >= soft:
		rate += float(n - soft + 1) * float(pity.get("soft_step", 0.0))
	if int(pity.get("hard", 0)) > 0 and n >= int(pity["hard"]):
		rate = 1.0
	return {"rates": b.get("rates", {}), "pity": pity, "featured_rate": b.get("featured_rate", 0.5), "next_top_chance": minf(rate, 1.0), "pulls_since_top": st["since_top"]}


## Runs `n` pulls from a fresh state with a fixed seed. Used by Kiln to show you what players will really see.
func simulate(banner_id: String, n: int, seed_value: int = 1) -> Dictionary:
	var b := banner(banner_id)
	var r := RandomNumberGenerator.new()
	r.seed = seed_value
	var st := {"since_top": 0, "since_mid": 0, "lost_5050": false, "total": 0, "spark": 0}
	var counts := {}
	var top := str(b.get("top", "5"))
	var gaps := []
	var last_top := 0
	var feat_hits := 0
	var tops := 0
	var worst_mid_gap := 0
	var mid_gap := 0
	var mid := str(b.get("mid", "4"))
	for i in range(n):
		var res := roll(b, st, r)
		counts[res["rarity"]] = int(counts.get(res["rarity"], 0)) + 1
		if res["rarity"] == top:
			gaps.append(i + 1 - last_top)
			last_top = i + 1
			tops += 1
			if res["featured"]:
				feat_hits += 1
		if res["rarity"] == mid or res["rarity"] == top:
			mid_gap = 0
		else:
			mid_gap += 1
			worst_mid_gap = maxi(worst_mid_gap, mid_gap)
	var max_gap := 0
	var sum_gap := 0
	for g in gaps:
		max_gap = maxi(max_gap, g)
		sum_gap += g
	return {"pulls": n, "counts": counts, "top_rate": float(tops) / float(maxi(n, 1)), "avg_pulls_per_top": float(sum_gap) / float(maxi(tops, 1)), "max_gap": max_gap, "featured_share": float(feat_hits) / float(maxi(tops, 1)), "worst_mid_gap": worst_mid_gap}


# ---- daily login and stamina ---------------------------------------------------
## The current day number (days since 1970), used by the daily login.
func today() -> int:
	return int(Time.get_unix_time_from_system() / 86400.0)


## Counts today's login: raises the streak (or restarts it after a missed day) and pays the day's reward. Returns {} if already claimed today, else {streak, reward}.
func daily_login(day_override: int = -1) -> Dictionary:
	var s := _save()
	var day := day_override if day_override >= 0 else today()
	var last := int(s.get_flag("daily_last", -1))
	if last == day:
		return {}
	var streak := int(s.get_flag("daily_streak", 0))
	streak = streak + 1 if last == day - 1 else 1
	s.set_flag("daily_last", day)
	s.set_flag("daily_streak", streak)
	var sched: Array = data.get("daily", [])
	if sched.is_empty():
		return {"streak": streak}
	var reward: Dictionary = sched[(streak - 1) % sched.size()]
	if reward.has("currency"):
		add_currency(str(reward["currency"]), int(reward.get("amount", 0)))
	if reward.has("item"):
		_add("own:" + str(reward["item"]), int(reward.get("count", 1)))
	return {"streak": streak, "reward": reward}


## Stamina right now, counting what has regenerated since it was last spent.
func stamina_now(now_override: float = -1.0) -> int:
	var s := _save()
	var cfg: Dictionary = data["stamina"]
	var mx := int(cfg.get("max", 120))
	var base := int(s.get_flag("stamina_base", mx))
	var at := float(s.get_flag("stamina_at", 0.0))
	var now := now_override if now_override >= 0.0 else Time.get_unix_time_from_system()
	if base >= mx or at <= 0.0:
		return mini(base, mx)
	return mini(mx, base + int((now - at) / float(cfg.get("regen_seconds", 360))))


## Spends stamina if there is enough. Returns false when there is not.
func spend_stamina(amount: int, now_override: float = -1.0) -> bool:
	var s := _save()
	var cur := stamina_now(now_override)
	if cur < amount:
		return false
	s.set_flag("stamina_base", cur - amount)
	s.set_flag("stamina_at", now_override if now_override >= 0.0 else Time.get_unix_time_from_system())
	return true


# ---- shop ----------------------------------------------------------------------
## Every shop offer as a list of Dictionaries.
func offers() -> Array:
	return data.get("shop", [])


## The shop offer [param offer_id].
func offer(offer_id: String) -> Dictionary:
	for entry in offers():
		if str(entry.get("id", "")) == offer_id:
			return entry
	return {}


func _period(entry: Dictionary) -> String:
	match str(entry.get("limit_period", "ever")):
		"day":
			return "d%d" % int(now_time() / 86400.0)
		"week":
			return "w%d" % int((now_time() / 86400.0 + 3.0) / 7.0)
	return "ever"


## How many times the player bought the offer.
func times_bought(offer_id: String) -> int:
	var record: Dictionary = _save().get_flag("shop:" + offer_id, {})
	return int(record.get("count", 0)) if str(record.get("period", "")) == _period(offer(offer_id)) else 0


## Why the offer cannot be bought now ("" when it can).
func buy_block(offer_id: String) -> String:
	var entry := offer(offer_id)
	if entry.is_empty():
		return "unknown"
	var window := window_state(entry)
	if window != "open":
		return window
	var limit := int(entry.get("limit", 0))
	if limit > 0 and times_bought(offer_id) >= limit:
		return "limit"
	if str(entry.get("product", "")) != "":
		return "" if payment_handler.is_valid() else "no_payment"
	var cost: Dictionary = entry.get("cost", {})
	if not cost.is_empty() and balance(str(cost.get("currency", "gems"))) < int(cost.get("amount", 0)):
		return "currency"
	return ""


## A sentence for a buy_block reason.
static func block_text(reason: String) -> String:
	return {"": "", "unknown": "Not sold here", "soon": "Not open yet", "ended": "No longer sold", "limit": "Sold out for now", "no_payment": "Payments are not set up in this game", "currency": "Not enough to pay", "declined": "The payment did not go through", "busy": "A purchase is already running"}.get(reason, reason)


var _buying := false


## Buys the offer: pays its price and grants what it gives. Returns a result Dictionary.
func buy(offer_id: String) -> Dictionary:
	if _buying:
		return {"ok": false, "reason": "busy"}
	var reason := buy_block(offer_id)
	if reason != "":
		return {"ok": false, "reason": reason}
	var entry := offer(offer_id)
	_buying = true
	if str(entry.get("product", "")) != "":
		var paid: Variant = await payment_handler.call(str(entry["product"]), entry)
		if not (paid is bool and paid):
			_buying = false
			return {"ok": false, "reason": "declined"}
	else:
		var cost: Dictionary = entry.get("cost", {})
		if not cost.is_empty():
			add_currency(str(cost.get("currency", "gems")), -int(cost.get("amount", 0)))
	var record := {"period": _period(entry), "count": times_bought(offer_id) + 1}
	_save().set_flag("shop:" + offer_id, record)
	grant(entry.get("gives", {}))
	_buying = false
	bought.emit(offer_id)
	return {"ok": true, "reason": ""}


## Grants [param reward] for watching an ad, up to [param daily_limit] times a day.
func watch_ad(reward: Dictionary, daily_limit: int = 5) -> Dictionary:
	if not ad_handler.is_valid():
		return {"ok": false, "reason": "no_ads"}
	var store := _store()
	var seen: Dictionary = store.get("ads", {"day": -1, "count": 0})
	if int(seen["day"]) != today():
		seen = {"day": today(), "count": 0}
	if int(seen["count"]) >= daily_limit:
		return {"ok": false, "reason": "limit"}
	var watched: bool = await ad_handler.call()
	if not watched:
		return {"ok": false, "reason": "skipped"}
	seen["count"] = int(seen["count"]) + 1
	store["ads"] = seen
	grant(reward)
	return {"ok": true, "left": daily_limit - int(seen["count"])}


## Gives currencies and items from a gives Dictionary.
func grant(gives: Dictionary) -> void:
	var money: Dictionary = gives.get("currency", {})
	for key in money:
		add_currency(str(key), int(money[key]))
	var things: Dictionary = gives.get("items", {})
	for key in things:
		_add("own:" + str(key), int(things[key]))


## A short text for a time span, such as 2d 4h.
static func left_text(seconds: float) -> String:
	if seconds < 0.0:
		return ""
	if seconds >= 172800.0:
		return "%d days left" % int(seconds / 86400.0)
	if seconds >= 3600.0:
		return "%d hours left" % int(seconds / 3600.0)
	return "%d minutes left" % maxi(1, int(seconds / 60.0))


## Opens the store window.
func open_store() -> void:
	var ui := get_node_or_null("/root/KilnNarration")
	if ui != null and ui.test_mode:
		return
	_build_store()
	refresh_store()
	await store_closed


## Closes the store window.
func close_store() -> void:
	if _store_layer == null:
		return
	_store_layer.queue_free()
	_store_layer = null
	store_closed.emit()


func _build_store() -> void:
	if _store_layer != null:
		return
	_store_layer = CanvasLayer.new()
	_store_layer.layer = 62
	add_child(_store_layer)
	var shade := ColorRect.new()
	shade.color = Color(0.04, 0.03, 0.03, 0.96)
	shade.set_anchors_preset(Control.PRESET_FULL_RECT)
	_store_layer.add_child(shade)
	var column := VBoxContainer.new()
	column.set_anchors_preset(Control.PRESET_FULL_RECT)
	column.offset_left = 24
	column.offset_top = 20
	column.offset_right = -24
	column.offset_bottom = -20
	_store_layer.add_child(column)
	var head := HBoxContainer.new()
	column.add_child(head)
	_store_wallet = Label.new()
	_store_wallet.name = "Wallet"
	_store_wallet.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_store_wallet.clip_text = true
	head.add_child(_store_wallet)
	var close := Button.new()
	close.name = "Close"
	close.text = "Close"
	close.pressed.connect(close_store)
	head.add_child(close)
	_store_message = Label.new()
	_store_message.name = "Message"
	_store_message.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	column.add_child(_store_message)
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	column.add_child(scroll)
	_store_list = VBoxContainer.new()
	_store_list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(_store_list)


## The display name of the currency [param id].
func currency_name(id: String) -> String:
	return str(data["currencies"].get(id, {}).get("name", id))


func _item_name(id: String) -> String:
	return str(data["items"].get(id, {}).get("name", id))


func _heading(text: String) -> void:
	var label := Label.new()
	label.text = text
	_store_list.add_child(label)


func _row(text: String) -> HBoxContainer:
	var row := HBoxContainer.new()
	var label := Label.new()
	label.text = text
	label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	row.add_child(label)
	_store_list.add_child(row)
	return row


func _action(row: HBoxContainer, id: String, text: String, reason: String, run: Callable) -> void:
	var button := Button.new()
	button.name = id
	button.text = text
	button.disabled = reason != ""
	button.tooltip_text = block_text(reason)
	button.pressed.connect(run)
	row.add_child(button)


## Rebuilds the store window.
func refresh_store() -> void:
	if _store_layer == null:
		return
	var wallet: Array = (data["currencies"] as Dictionary).keys().map(func(c: String) -> String: return "%s %d" % [currency_name(c), balance(c)])
	_store_wallet.text = "   ".join(PackedStringArray(wallet))
	for child in _store_list.get_children():
		_store_list.remove_child(child)
		child.queue_free()
	var banners := open_banners()
	if not banners.is_empty():
		_heading("Banners")
	for b in banners:
		var id := str(b.get("id", ""))
		var cost: Dictionary = b.get("cost", {"currency": "gems", "amount": 160})
		var money := str(cost.get("currency", "gems"))
		var note := left_text(time_left(b))
		var row := _row("%s\n%s" % [str(b.get("name", id)), note] if note != "" else str(b.get("name", id)))
		for count in [1, 10]:
			var price: int = int(cost.get("amount", 160)) * int(count)
			_action(row, "Pull_%s_%d" % [id, count], "Pull %d: %d %s" % [count, price, currency_name(money)], "" if balance(money) >= price else "currency", func() -> void: _store_pull(id, count))
		if spark_ready(id):
			for wanted in b.get("featured", {}).get(str(b.get("top", "5")), []):
				var pick := str(wanted)
				_action(_row("Spark: " + _item_name(pick)), "Spark_" + pick, "Claim", "", func() -> void:
					claim_spark(id, pick)
					refresh_store())
	var shown := offers().filter(func(o: Dictionary) -> bool: return window_state(o) != "ended")
	if not shown.is_empty():
		_heading("Shop")
	for entry in shown:
		var offer_id := str(entry.get("id", ""))
		var lines: Array = [str(entry.get("name", offer_id))]
		if str(entry.get("desc", "")) != "":
			lines.append(str(entry["desc"]))
		if int(entry.get("limit", 0)) > 0:
			lines.append("%d of %d bought" % [times_bought(offer_id), int(entry["limit"])])
		var price_text := str(entry.get("price_label", "Buy"))
		var pay: Dictionary = entry.get("cost", {})
		if str(entry.get("product", "")) == "":
			price_text = "Free" if pay.is_empty() or int(pay.get("amount", 0)) <= 0 else "%d %s" % [int(pay["amount"]), currency_name(str(pay.get("currency", "gems")))]
		_action(_row("\n".join(PackedStringArray(lines))), "Buy_" + offer_id, price_text, buy_block(offer_id), func() -> void: _store_buy(offer_id))
		var blocked := buy_block(offer_id)
		if blocked != "":
			_row(block_text(blocked)).modulate = Color(1, 1, 1, 0.6)


func _store_pull(banner_id: String, count: int) -> void:
	var results := pull(banner_id, count)
	if results.is_empty():
		_store_message.text = block_text(last_error)
	else:
		var names: Array = results.map(func(r: Dictionary) -> String: return "%s (%s)%s" % [_item_name(str(r["item"])), r["rarity"], " new" if r["new"] else ""])
		_store_message.text = ", ".join(PackedStringArray(names))
	refresh_store()


func _store_buy(offer_id: String) -> void:
	var result: Dictionary = await buy(offer_id)
	if _store_layer == null:
		return
	_store_message.text = "Bought %s" % str(offer(offer_id).get("name", offer_id)) if result["ok"] else block_text(str(result["reason"]))
	refresh_store()
