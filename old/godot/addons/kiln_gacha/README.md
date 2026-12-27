# Gacha (KilnGacha)

Pulls with published odds, soft and hard pity, 50/50 featured items, a ten-pull guarantee, sparks, duplicates turned into shards, a daily login streak, stamina and a shop paid with the game's own currencies. Everything is decided on the device, offline.

## Set up
- Add `gacha.gd` as an autoload named **KilnGacha** (Kiln's Forge does it when you install the package).
- Make the setup: a **KilnGachaSetup** resource saved as `res://kiln/gacha.tres`, holding **KilnGachaCurrency**, **KilnGachaItem**, **KilnGachaBanner**, **KilnGachaDaily** and **KilnGachaOffer** entries. Edit it in the inspector or in Forge (Hub > Gacha, which also simulates a banner's odds).
- Show the store: put a **KilnGachaStore** in a scene (it fills itself, connect `closed`), or `await KilnGacha.open_store()`.

A banner always has a cost when made in Forge; one without (a mod's, say) pulls for free.

## Use
```gdscript
KilnGacha.new_game_wallet()             # each currency's start amount
var results := KilnGacha.pull("std", 10)  # [{item, rarity, featured, new}], empty when the player cannot pay
KilnGacha.odds_table("std")             # what to show players: rates, pity, chance of the next pull
KilnGacha.claim_spark("std", "a5")      # after enough pulls, one of the banner's own items
KilnGacha.daily_login()                 # {streak, reward} once a day
KilnGacha.spend_stamina(20)
KilnGacha.buy("pack")                   # {ok, reason}
```

## Saving
KilnGacha keeps the wallet, owned items, pity, the login streak, stamina and purchases itself: `get_state()` / `set_state(data)`. With KilnSave in the game they are saved with every slot; with your own save system, call the two functions.

Days and stamina use the device's clock, so a player who changes it can get them early.

## In a game
A daily reward when the game starts, and a store button in the menu:
```gdscript
# main_menu.gd
func _ready() -> void:
	var today: Dictionary = KilnGacha.daily_login()
	if today.has("reward"):
		KilnNarration.toast("Day %d reward!" % today["streak"])
	KilnGacha.pulled.connect(func(_banner: String, results: Array) -> void:
		if results.any(func(r: Dictionary) -> bool: return r["rarity"] == "5"):
			$Fanfare.play())

func _on_store_pressed() -> void:
	await KilnGacha.open_store()
```
Show `KilnGacha.odds_table("std")` next to every banner: players should see the odds before they pull.
