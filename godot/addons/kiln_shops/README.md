# Shops (KilnShops)

Buying and selling items for money, with stock limits per shop, in the Inventory window. Needs the Inventory package.

## Set up
- Add `shops.gd` as an autoload named **KilnShops** (Kiln's Forge does it when you install the package). Prices come from the Inventory item list.

## Use
```gdscript
KilnShops.buy("potion", 2)      # {ok, reason, spent}: reasons gold, full, unknown
KilnShops.sell("herb", 5)       # {ok, reason, earned}
KilnShops.sell_ratio = 0.5      # what shops pay, as a share of the price
await KilnShops.open_shop({"id": "smithy", "title": "Smithy", "stock": ["potion", {"item": "sword", "price": 40, "stock": 1}]})
```
A shop with an `id` remembers its limited stock (`get_state()` / `set_state()`, saved with KilnSave slots).

## In a game
A shopkeeper the player talks to:
```gdscript
# smith.gd
extends Area2D

const STOCK := ["potion", {"item": "sword", "price": 40, "stock": 1}]

func talk() -> void:
	await KilnNarration.say("Smith", "Take a look.")
	await KilnShops.open_shop({"id": "smithy", "title": "Smithy", "stock": STOCK})
	await KilnNarration.say("Smith", "Come again.")
```
