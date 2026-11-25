extends Node
## Kiln Kit: gacha / loot pulls with published odds, soft and hard pity, featured items, guarantees, spark, duplicates, daily login and stamina.
## Autoload name: KilnGacha. Data: res://kiln/gacha.json (edited in Kiln: Hub > Gacha). Offline: everything is decided on the device.

signal pulled(banner_id: String, results: Array)

const FILE := "res://kiln/gacha.json"

var data := {"currencies": {}, "items": {}, "banners": [], "daily": [], "stamina": {"max": 120, "regen_seconds": 360}}
var rng := RandomNumberGenerator.new()


func _ready() -> void:
	rng.randomize()
	load_data()


func load_data() -> void:
	if FileAccess.file_exists(FILE):
		var p = JSON.parse_string(FileAccess.get_file_as_string(FILE))
		if p is Dictionary:
			data.merge(p, true)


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
	return _save().item_count("cur:" + currency)


## Gives (or with a negative amount takes) some of a currency.
func add_currency(currency: String, amount: int) -> void:
	_save().add_item("cur:" + currency, amount)


## Gives each currency its starting amount on a new game, once.
func new_game_wallet() -> void:
	for c in data["currencies"]:
		var start := int(data["currencies"][c].get("start", 0))
		if start > 0 and balance(c) == 0:
			add_currency(c, start)


## How many copies of an item the player owns.
func owned(item_id: String) -> int:
	return _save().item_count("own:" + item_id)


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
	if b.is_empty():
		return []
	var cost: Dictionary = b.get("cost", {"currency": "gems", "amount": 160})
	var total := int(cost.get("amount", 160)) * count
	var s := _save()
	if balance(str(cost.get("currency", "gems"))) < total:
		return []
	add_currency(str(cost.get("currency", "gems")), -total)
	var st := pity_state(banner_id)
	var out := []
	for i in range(count):
		var res := roll(b, st, rng)
		var it: Dictionary = data["items"].get(res["item"], {})
		res["new"] = owned(res["item"]) == 0
		s.add_item("own:" + res["item"], 1)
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
	return int(b.get("spark", 0)) > 0 and int(pity_state(banner_id)["spark"]) >= int(b.get("spark", 0))


## Spends the spark of a banner to get the chosen item. Returns false when it is not ready.
func claim_spark(banner_id: String, item_id: String) -> bool:
	if not spark_ready(banner_id):
		return false
	var st := pity_state(banner_id)
	st["spark"] = int(st["spark"]) - int(banner(banner_id).get("spark", 0))
	_save().add_item("own:" + item_id, 1)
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
		s.add_item("own:" + str(reward["item"]), int(reward.get("count", 1)))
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
