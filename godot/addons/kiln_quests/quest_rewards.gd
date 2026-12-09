class_name KilnQuestRewards
extends Resource
## Pays a finished quest's reward. KilnQuests calls [method pay] when a quest is completed.
## This default pays gold and items through the Inventory package when the game has it, and runs the reward's event
## commands when the game has KilnEvents; without them it does nothing. To use your own systems, extend this class,
## override [method pay], and point Project Settings > kiln/quests/rewards at your script (or set KilnQuests.rewards).


## [param reward] is the quest's "reward" entry, such as {"gold": 50, "items": {"potion": 2}}.
func pay(quest_id: String, reward: Dictionary, quests: Node) -> void:
	var inventory := quests.get_node_or_null("/root/KilnInventory")
	if inventory != null:
		if reward.has("gold"):
			inventory.add_gold(int(reward["gold"]))
		for item_id in reward.get("items", {}):
			var wanted := int(reward["items"][item_id])
			var given: int = inventory.give(str(item_id), wanted)
			if given < wanted:
				push_warning("KilnQuests: %d %s from quest %s did not fit in the bag" % [wanted - given, item_id, quest_id])
	var events := quests.get_node_or_null("/root/KilnEvents")
	if events != null and reward.has("commands"):
		events.run(reward["commands"], "quest:" + quest_id)
