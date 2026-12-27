@tool
class_name KilnGachaSetup
extends Resource
## Everything the gacha sells and gives, saved as res://kiln/gacha.tres. Kiln's Forge edits it too (Hub > Gacha).

@export var currencies: Array[KilnGachaCurrency] = []
@export var items: Array[KilnGachaItem] = []
@export var banners: Array[KilnGachaBanner] = []
@export var daily: Array[KilnGachaDaily] = []
@export var stamina_max := 120
@export var stamina_regen_seconds := 360
@export var shop: Array[KilnGachaOffer] = []


## The setup as KilnGacha reads it.
func to_data() -> Dictionary:
	var out := {"currencies": {}, "items": {}, "banners": [], "daily": [], "stamina": {"max": stamina_max, "regen_seconds": stamina_regen_seconds}, "shop": []}
	for c in currencies:
		if c != null:
			out["currencies"][c.id] = {"name": c.name, "start": c.start}
	for i in items:
		if i != null:
			out["items"][i.id] = {"name": i.name, "rarity": i.rarity, "shards": i.shards}
	for b in banners:
		if b != null:
			out["banners"].append({"id": b.id, "name": b.name, "desc": b.desc, "cost": {"currency": b.cost_currency, "amount": b.cost_amount},
				"top": b.top, "mid": b.mid, "rates": b.rates, "pool": b.pool, "featured": b.featured, "featured_rate": b.featured_rate,
				"pity": b.pity, "spark": b.spark, "pity_group": b.pity_group, "start": b.start, "end": b.end})
	for d in daily:
		if d != null:
			var day := {}
			if d.currency != "":
				day["currency"] = d.currency
				day["amount"] = d.amount
			if d.item != "":
				day["item"] = d.item
				day["count"] = d.count
			out["daily"].append(day)
	for o in shop:
		if o != null:
			out["shop"].append({"id": o.id, "name": o.name, "desc": o.desc, "price_label": o.price_label,
				"cost": {"currency": o.cost_currency, "amount": o.cost_amount} if o.cost_amount > 0 else {},
				"gives": o.gives, "limit": o.limit, "limit_period": o.limit_period, "start": o.start, "end": o.end})
	return out
