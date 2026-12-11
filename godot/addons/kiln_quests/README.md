# Quests (KilnQuests)

Quests with steps and rewards, map markers for the current step, and a journal window.

## Set up
- Add `quests.gd` as an autoload named **KilnQuests** (Kiln's Forge does it when you install the package).
- List the quests in `res://kiln/quests.json` (Forge: Hub > Data > Quests): `{"find_cat": {"title", "desc", "steps": [{"id", "text", "map", "marker"}], "reward": {"gold": 50, "items": {"potion": 2}}}}`.

## Use
```gdscript
KilnQuests.start("find_cat")
KilnQuests.finish_step("find_cat", "ask")   # the next step when none is given; the last one completes it
KilnQuests.complete("find_cat") ; KilnQuests.fail("find_cat")
KilnQuests.is_active("find_cat") ; KilnQuests.current_step("find_cat")
await KilnQuests.open_journal()
```
Signals: `started`, `updated`, `completed`, `failed`.

## Saving
KilnQuests keeps every started quest itself: `get_state()` / `set_state(data)`, saved with KilnSave slots when it is there.

## Rewards and your own systems
Rewards are paid by a **KilnQuestRewards**: the default gives gold and items through the Inventory package. To use your own, extend it, override `pay(quest_id, reward, quests)`, and point Project Settings > `kiln/quests/rewards` at your script.

## In a game
A villager who gives the quest, and the cat that finishes it:
```gdscript
# villager.gd
func talk() -> void:
	if not KilnQuests.is_active("find_cat") and not KilnQuests.is_done("find_cat"):
		await KilnNarration.say("Ana", "Have you seen my cat?")
		KilnQuests.start("find_cat")
	elif KilnQuests.is_done("find_cat"):
		await KilnNarration.say("Ana", "Thank you!")

# cat.gd
func pet() -> void:
	if KilnQuests.is_active("find_cat"):
		KilnQuests.finish_step("find_cat")
		queue_free()
```
