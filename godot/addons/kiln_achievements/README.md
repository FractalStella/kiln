# Achievements (KilnAchievements)

Goals the game earns, counting goals with a progress bar, goals earned by finishing others, and a toast.

## Set up
- Add `achievements.gd` as an autoload named **KilnAchievements** (Kiln's Forge does it when you install the package).
- Make the goals: a **KilnGoals** resource saved as `res://kiln/achievements.tres`, holding one **KilnGoal** per achievement (id, name, description, hidden, tag, target, needs). Edit it in the inspector or in Forge (Systems > Game data > Goals), which also exports the list for Steam.

## Use
```gdscript
KilnAchievements.grant("first_boss")          # signals achieved(id) and shows the toast
KilnAchievements.progress("collector", 12)    # counting goal: earned when it reaches its target
KilnAchievements.add_progress("steps")        # +1
KilnAchievements.is_done("first_boss")
KilnAchievements.percent("story")             # 0.0 to 1.0, per tag or overall
```
Call these from your own code or signals (a quest's `completed`, an item picked up...). A goal with **needs** is earned by itself once every goal it lists is.

## Where earned goals are kept
Project Settings > `kiln/achievements/scope`:
- `player` (default): kept for the player in `user://achievements.json`, whatever save slot is played, like store achievements.
- `save`: kept in each save slot. With KilnSave in the game this is automatic; with your own save system call `get_state()` / `set_state(data)`.

`reset()` forgets everything.

## Your own pop-up
New goals are shown by a **KilnAchievementNotifier**. The default shows a toast through the Narration package when it is installed. To show your own, extend `KilnAchievementNotifier`, override `show_goal(goal, achievements)`, and point Project Settings > `kiln/achievements/notifier` at your script (or set `KilnAchievements.notifier`).

## In a game
Connect goals to what already happens in the game:
```gdscript
# game.gd (an autoload of your own)
func _ready() -> void:
	KilnBattle.finished.connect(func(result: String) -> void:
		if result == "win":
			KilnAchievements.add_progress("hundred_fights"))   # a goal with target 100
	KilnQuests.completed.connect(func(id: String) -> void:
		if id == "find_cat":
			KilnAchievements.grant("cat_person"))
```
A goal "completionist" with needs ["cat_person", "hundred_fights"] is earned by itself once both are.
