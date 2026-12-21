class_name KilnAchievementNotifier
extends Resource
## Tells the player an achievement was earned. KilnAchievements calls [method show_goal] on each new one.
## This default shows a toast through the Narration package when the game has it, and does nothing otherwise. To use
## your own pop-up (or a store overlay), extend this class, override [method show_goal], and point
## Project Settings > kiln/achievements/notifier at your script (or set KilnAchievements.notifier).


func show_goal(goal: KilnGoal, achievements: Node) -> void:
	var narration := achievements.get_node_or_null("/root/KilnNarration")
	if narration != null:
		var title := goal.name if goal.name != "" else goal.id
		narration.toast("%s: %s" % [achievements.tr("Achievement"), achievements.tr(title)], 3.0)
