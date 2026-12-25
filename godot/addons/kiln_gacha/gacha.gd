extends Node
## Kiln Kit: gacha / loot pulls with published odds, soft and hard pity, featured items, guarantees, spark, duplicates, daily login and stamina.
## Autoload name: KilnGacha. Data: res://kiln/gacha.tres, a KilnGachaSetup (edited in the inspector or in Kiln: Hub > Gacha).
## Offline: everything is decided on the device. Everything the player has (wallet, items, pity, login streak, stamina,
## purchases) is this package's own state: get_state() / set_state(), saved with every slot when KilnSave is there.

signal pulled(banner_id: String, results: Array)
signal bought(offer_id: String)
signal store_closed

var now_override := -1.0
var last_error := ""
var _store_layer: CanvasLayer = null

const FILE := "res://kiln/gacha.tres"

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


## Re-reads kiln/gacha.tres.
func load_data() -> void:
	if ResourceLoader.exists(FILE):
		var setup: Variant = load(FILE)
		if setup is KilnGachaSetup:
			data.merge(setup.to_data(), true)


## Currencies ("cur:<id>") and owned items ("own:<id>"): name -> count.
var counts := {}
## Pity counters per banner or pity group (see pity_state).
var pity := {}
## The login streak: {"last": day number, "streak": days}.
var login := {}
## Stamina after it was last spent: {"base": amount, "at": unix time}.
var stamina := {}
## Shop purchases per offer: {offer id: {"period", "count"}}.
var purchases := {}


func _count(key: String) -> int:
	return int(counts.get(key, 0))


func _add(key: String, amount: int) -> void:
	counts[key] = _count(key) + amount
	if int(counts[key]) <= 0:
		counts.erase(key)


## What Gacha keeps between sessions: wallet, owned items, pity, login streak, stamina and purchases.
func get_state() -> Dictionary:
	return {"counts": counts.duplicate(), "pity": pity.duplicate(true), "login": login.duplicate(), "stamina": stamina.duplicate(), "purchases": purchases.duplicate(true)}


## Puts back what [method get_state] returned ({} empties it, as for a new game).
func set_state(state: Dictionary) -> void:
	counts = state.get("counts", {}).duplicate()
	pity = state.get("pity", {}).duplicate(true)
	login = state.get("login", {}).duplicate()
	stamina = state.get("stamina", {}).duplicate()
	purchases = state.get("purchases", {}).duplicate(true)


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
	return pity


## The pity counters of a banner: pulls since the last top and mid rarity, a lost 50/50, total pulls and spark.
func pity_state(banner_id: String) -> Dictionary:
	var group := str(banner(banner_id).get("pity_group", ""))
	return _state_of(_store(), banner_id if group == "" else "group:" + group)


## Pity, pulls and the next guarantee for the banner.
func banner_state(banner_id: String) -> Dictionary:
	return _state_of(_store(), banner_id)


# The rates and pity rules of a banner, with the ones it leaves out filled in (as in KilnGachaBanner).
const RATES := {"5": 0.006, "4": 0.051, "3": 0.943}
const PITY := {"hard": 90, "soft_start": 74, "soft_step": 0.06, "guarantee_mid_in": 10}


func _rates(b: Dictionary) -> Dictionary:
	return b.get("rates", RATES)


func _pity_rules(b: Dictionary) -> Dictionary:
	return (b.get("pity", {}) as Dictionary).merged(PITY)


## The chance (0.0 to 1.0) that the next pull is of the top rarity: the base rate and what pity adds. `st` is the
## banner's pity state. The pulls and the odds shown to the player both come from here.
func top_chance(b: Dictionary, st: Dictionary) -> float:
	if not _gives(b, str(b.get("top", "5"))):
		return 0.0
	var rules := _pity_rules(b)
	var n := int(st["since_top"]) + 1
	var hard := int(rules["hard"])
	if hard > 0 and n >= hard:
		return 1.0
	var rate := float(_rates(b).get(str(b.get("top", "5")), 0.0))
	var soft := int(rules["soft_start"])
	if soft > 0 and n >= soft:
		rate += float(n - soft + 1) * float(rules["soft_step"])
	return clampf(rate, 0.0, 1.0)


# The banner has items of this rarity.
func _has_items(b: Dictionary, rarity: String) -> bool:
	return not b.get("pool", {}).get(rarity, []).is_empty() or (rarity == str(b.get("top", "5")) and not b.get("featured", {}).get(rarity, []).is_empty())


# The banner has this rarity at all. Pity never gives one that it leaves out.
func _gives(b: Dictionary, rarity: String) -> bool:
	return float(_rates(b).get(rarity, 0.0)) > 0.0 or _has_items(b, rarity)


## The rarities a pull can give although the banner has no item of them.
func empty_rarities(b: Dictionary) -> Array:
	var rates := _rates(b)
	return rates.keys().filter(func(rarity: Variant) -> bool: return float(rates[rarity]) > 0.0 and not _has_items(b, str(rarity)))


## One pull. `st` is the banner's pity state and is updated. Returns {item, rarity, featured}.
func roll(b: Dictionary, st: Dictionary, r: RandomNumberGenerator) -> Dictionary:
	var rates := _rates(b)
	var top := str(b.get("top", "5"))
	var mid := str(b.get("mid", "4"))
	var n := int(st["since_top"]) + 1
	var rarity := ""
	var x := r.randf()
	if x < top_chance(b, st):
		rarity = top
	else:
		var g := int(_pity_rules(b)["guarantee_mid_in"]) if _gives(b, mid) else 0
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
		var others := pool.filter(func(i): return not feat.has(i))
		var use_feat: bool = others.is_empty() or bool(st["lost_5050"]) or r.randf() < float(b.get("featured_rate", 0.5))
		if use_feat:
			item = feat[r.randi() % feat.size()]
			is_feat = true
			st["lost_5050"] = false
		else:
			item = others[r.randi() % others.size()]
			st["lost_5050"] = true
	elif pool.size() > 0:
		item = pool[r.randi() % pool.size()]
	return {"item": item, "rarity": rarity, "featured": is_feat}


## What one pull of the banner costs: {"currency", "amount"} (amount 0: free).
func pull_cost(banner_id: String) -> Dictionary:
	var cost: Dictionary = banner(banner_id).get("cost", {})
	return {"currency": str(cost.get("currency", "gems")), "amount": int(cost.get("amount", 0))}


## Spends the cost and pulls `count` times. Returns the results, or none when it cannot be done: `last_error` says why.
func pull(banner_id: String, count: int = 1) -> Array:
	var b := banner(banner_id)
	last_error = ""
	if b.is_empty():
		last_error = "unknown"
		return []
	if window_state(b) != "open":
		last_error = window_state(b)
		return []
	var missing := empty_rarities(b)
	if not missing.is_empty():
		# Not paid: the pull could come out empty.
		push_warning("KilnGacha: banner '%s' has no items of rarity %s" % [banner_id, ", ".join(missing)])
		last_error = "empty"
		return []
	var cost := pull_cost(banner_id)
	var total := int(cost["amount"]) * count
	if balance(str(cost["currency"])) < total:
		last_error = "currency"
		return []
	add_currency(str(cost["currency"]), -total)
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


## Spends the spark of a banner to get the chosen item, one of the banner's own. Returns false when it is not ready
## or the banner does not offer that item.
func claim_spark(banner_id: String, item_id: String) -> bool:
	if not spark_ready(banner_id):
		return false
	var b := banner(banner_id)
	var offered := false
	for list_name in ["pool", "featured"]:
		for rarity in b.get(list_name, {}):
			if (b[list_name][rarity] as Array).has(item_id):
				offered = true
	if not offered:
		return false
	var st := banner_state(banner_id)
	st["spark"] = int(st["spark"]) - int(banner(banner_id).get("spark", 0))
	_add("own:" + item_id, 1)
	return true


## The published odds (what you show players): base rates, pity rules and the effective chance of the next pull.
func odds_table(banner_id: String) -> Dictionary:
	var b := banner(banner_id)
	var st := pity_state(banner_id)
	return {"rates": _rates(b), "pity": _pity_rules(b), "featured_rate": b.get("featured_rate", 0.5), "next_top_chance": top_chance(b, st), "pulls_since_top": st["since_top"]}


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
	var day := day_override if day_override >= 0 else today()
	var last := int(login.get("last", -1))
	if last == day:
		return {}
	var streak := int(login.get("streak", 0))
	streak = streak + 1 if last == day - 1 else 1
	login = {"last": day, "streak": streak}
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
	var cfg: Dictionary = data["stamina"]
	var mx := int(cfg.get("max", 120))
	var base := int(stamina.get("base", mx))
	var at := float(stamina.get("at", 0.0))
	var now := now_override if now_override >= 0.0 else Time.get_unix_time_from_system()
	if base >= mx or at <= 0.0:
		return mini(base, mx)
	return mini(mx, base + int((now - at) / float(cfg.get("regen_seconds", 360))))


## Spends stamina if there is enough. Returns false when there is not.
func spend_stamina(amount: int, now_override: float = -1.0) -> bool:
	var cur := stamina_now(now_override)
	if cur < amount:
		return false
	var now := now_override if now_override >= 0.0 else Time.get_unix_time_from_system()
	var regen := float(data["stamina"].get("regen_seconds", 360))
	# What has already grown towards the next point goes on; a full bar grows nothing.
	var started := 0.0 if cur >= int(data["stamina"].get("max", 120)) or regen <= 0.0 else fposmod(now - float(stamina.get("at", now)), regen)
	stamina = {"base": cur - amount, "at": now - started}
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
	var record: Dictionary = purchases.get(offer_id, {})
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
	var cost: Dictionary = entry.get("cost", {})
	if not cost.is_empty() and balance(str(cost.get("currency", "gems"))) < int(cost.get("amount", 0)):
		return "currency"
	return ""


## A sentence for a buy_block reason or a pull's last_error.
static func block_text(reason: String) -> String:
	return {"": "", "unknown": "Not sold here", "soon": "Not open yet", "ended": "No longer sold", "empty": "This banner has nothing to win yet", "limit": "Sold out for now", "currency": "Not enough to pay"}.get(reason, reason)


## Buys the offer: pays its price in a currency and grants what it gives. Returns {"ok", "reason"}.
func buy(offer_id: String) -> Dictionary:
	var reason := buy_block(offer_id)
	if reason != "":
		return {"ok": false, "reason": reason}
	var entry := offer(offer_id)
	var cost: Dictionary = entry.get("cost", {})
	if not cost.is_empty():
		add_currency(str(cost.get("currency", "gems")), -int(cost.get("amount", 0)))
	purchases[offer_id] = {"period": _period(entry), "count": times_bought(offer_id) + 1}
	grant(entry.get("gives", {}))
	bought.emit(offer_id)
	return {"ok": true, "reason": ""}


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
		return TranslationServer.translate("%d days left") % int(seconds / 86400.0)
	if seconds >= 3600.0:
		return TranslationServer.translate("%d hours left") % int(seconds / 3600.0)
	return TranslationServer.translate("%d minutes left") % maxi(1, int(seconds / 60.0))


## Opens a KilnGachaStore over the game and returns when the player closes it.
func open_store() -> void:
	var ui := get_node_or_null("/root/KilnNarration")
	if ui != null and ui.test_mode:
		return
	if _store_layer != null:
		return
	_store_layer = CanvasLayer.new()
	_store_layer.layer = 62
	add_child(_store_layer)
	var screen := KilnGachaStore.new()
	screen.closed.connect(close_store)
	_store_layer.add_child(screen)
	await store_closed


## Closes the store window opened by open_store.
func close_store() -> void:
	if _store_layer == null:
		return
	_store_layer.queue_free()
	_store_layer = null
	store_closed.emit()


## The display name of the currency [param id].
func currency_name(id: String) -> String:
	return str(data["currencies"].get(id, {}).get("name", id))


## The display name of the item [param id].
func item_name(id: String) -> String:
	return str(data["items"].get(id, {}).get("name", id))
