class_name KilnGiftHandler
extends Resource
## Takes the item a gift is made of. KilnRelations calls [method take] before a gift counts.
## This default takes it from the Inventory package when the game has it (and refuses otherwise). To use your own
## inventory, extend this class, override [method take], and point Project Settings > kiln/relations/gifts at your
## script (or set KilnRelations.gifts).


## Returns true when the item was taken, so the gift counts.
func take(item_id: String, relations: Node) -> bool:
	var inventory := relations.get_node_or_null("/root/KilnInventory")
	return inventory != null and inventory.take(item_id, 1)
