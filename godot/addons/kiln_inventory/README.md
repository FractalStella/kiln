# Inventory (KilnInventory)

The item list, what the player carries, money, equipment with stats, usable items and the bag window. Shops and Crafting build on it.

## Set up
- Add `inventory.gd` as an autoload named **KilnInventory** (Kiln's Forge does it when you install the package).
- List the items in `res://kiln/items.json` (Forge: Hub > Data > Items): `{"id", "name", "desc", "icon", "category", "rarity", "price", "max", "sell", "slot", "stats", "consume", "skill", "craft"}`.

## Use
```gdscript
KilnInventory.give("potion", 3)        # how many fitted
KilnInventory.take("potion")           # false when there are not enough
KilnInventory.count("potion")
KilnInventory.add_gold(50) ; KilnInventory.spend(20)
KilnInventory.equip("sword", "hero")   # {ok, replaced}
KilnInventory.stat("attack", "hero", 10.0)   # 10 + what the hero wears
await KilnInventory.open_inventory()   # the bag window
```
Signal `changed` after items, money or equipment change.

## Saving
KilnInventory keeps what is carried, the money and what is worn itself: `get_state()` / `set_state(data)`. With KilnSave in the game they are saved with every slot.

## In a game
A chest that gives its loot once, and a coin counter on the screen:
```gdscript
# chest.gd
extends Area2D

@export var item := "potion"
@export var amount := 2
var opened := false

func open() -> void:
	if opened:
		return
	opened = true
	var given: int = KilnInventory.give(item, amount)
	KilnNarration.toast("%d x %s" % [given, KilnInventory.item_name(item)])

# coins_label.gd
extends Label

func _ready() -> void:
	KilnInventory.changed.connect(func() -> void: text = str(KilnInventory.gold()))
	text = str(KilnInventory.gold())
```
