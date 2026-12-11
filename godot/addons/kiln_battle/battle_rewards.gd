class_name KilnBattleRewards
extends Resource
## Pays what a won fight gives. KilnBattle calls [method pay] after each win.
## This default gives the gold and the dropped items through the Inventory package when the game has it, and does
## nothing otherwise (KilnBattle.rewarded still tells the game). To use your own systems, extend this class,
## override [method pay], and point Project Settings > kiln/battle/rewards at your script (or set KilnBattle.rewards).


## [param won] is {"exp", "gold", "drops": [item ids], "levels": [{"id", "level"}]}. Exp is already given.
func pay(won: Dictionary, battle: Node) -> void:
	var inventory := battle.get_node_or_null("/root/KilnInventory")
	if inventory == null:
		return
	inventory.add_gold(int(won.get("gold", 0)))
	for id in won.get("drops", []):
		if inventory.give(str(id), 1) < 1:
			push_warning("KilnBattle: %s did not fit in the bag" % id)
