# Relationships (KilnRelations)

Points per character, named levels (Stranger, Friend, Close...), gifts that depend on tastes, and once-a-day talking.

## Set up
- Add `relations.gd` as an autoload named **KilnRelations** (Kiln's Forge does it when you install the package).
- Make the characters: a **KilnPeople** resource saved as `res://kiln/relations.tres`, holding one **KilnPerson** per character (id, name, start and most points, **KilnRelationLevel** levels, likes, dislikes, points per gift and per talk). Edit it in the inspector or in Forge (Systems > Game data > Relationships).
- Show them: put a **KilnRelationsPanel** in any scene (it follows the points by itself), or call `await KilnRelations.open_window()` for a simple window.

## Use
```gdscript
KilnRelations.add("mira", 5)              # signals changed(id, points) and level_changed(id, level)
KilnRelations.level("mira")               # "Friend"; level_label() translated, next_level_at() for the bar
KilnRelations.talk("mira")                # the character's talk points, once a day
KilnRelations.gift("mira", "flower")      # {ok, taste, points}: liked x2, disliked takes points; reasons unknown, missing
```
A day is the Clock package's day (KilnTime) when it is there, the real date otherwise.

## Saving
KilnRelations keeps points and talk days itself: `get_state()` / `set_state(data)`. With KilnSave in the game they are saved with every slot; with your own save system, call the two functions.

## Gifts and your own inventory
The gift's item is taken by a **KilnGiftHandler**. The default takes it from the Inventory package (and refuses when it is not installed). To use your own inventory, extend `KilnGiftHandler`, override `take(item_id, relations)`, and point Project Settings > `kiln/relations/gifts` at your script (or set `KilnRelations.gifts`).

## In a game
A villager who takes gifts and opens a new line of talk once you are friends:
```gdscript
# villager.gd
@export var who := "ana"

func talk() -> void:
	KilnRelations.talk(who)   # points once a day
	if KilnRelations.level(who) == "Friend":
		await KilnNarration.say_as(who, "happy", "Want to go fishing tomorrow?")
	else:
		await KilnNarration.say_as(who, "default", "Nice weather today.")

func give(item_id: String) -> void:
	var result: Dictionary = KilnRelations.gift(who, item_id)
	match result.get("taste", ""):
		"likes": await KilnNarration.say_as(who, "happy", "I love it!")
		"dislikes": await KilnNarration.say_as(who, "sad", "...Thanks, I guess.")
```
Put a KilnRelationsPanel in the pause menu to list everyone met.
