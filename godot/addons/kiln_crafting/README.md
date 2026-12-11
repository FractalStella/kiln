# Crafting (KilnCrafting)

Make items from ingredients, at a station or anywhere, in the Inventory window. Needs the Inventory package.

## Set up
- Add `crafting.gd` as an autoload named **KilnCrafting** (Kiln's Forge does it when you install the package).
- Give an item a recipe in the Inventory item list: `"craft": {"ingredients": {"herb": 2}, "yields": 1, "station": "camp"}` (no station: anywhere).

## Use
```gdscript
KilnCrafting.can_craft("tonic")    # ingredients there and room for the result
KilnCrafting.craft("tonic")        # {ok, made}; signal crafted(id, made)
await KilnCrafting.open_crafting("camp", "Campfire")
```

## In a game
A campfire that opens its recipes, and a first-time hint:
```gdscript
# campfire.gd
extends Area2D

func _ready() -> void:
	KilnCrafting.crafted.connect(func(id: String, made: int) -> void:
		KilnNarration.toast("Made %d %s" % [made, KilnInventory.item_name(id)]))

func use() -> void:
	await KilnCrafting.open_crafting("camp", "Campfire")
```
