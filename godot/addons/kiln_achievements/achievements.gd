extends Node
## Kiln Kit: achievements. Autoload name: KilnAchievements. Goals: res://kiln/achievements.tres (a KilnGoals).
## The game earns goals by calling grant(id), or progress(id, value) for goals with a target; goals with "needs" are
## earned once every goal they list is. Where earned goals are kept is set by Project Settings > kiln/achievements/scope:
## "player" (default) keeps them for the player in user://achievements.json, whatever save slot is played;
## "save" keeps them in each save slot through the Save package (without it they last until the game closes).

signal achieved(id: String)
signal progressed(id: String, value: int, target: int)

const GOALS := "res://kiln/achievements.tres"

var list: Array[KilnGoal] = []
## Shows newly earned goals (see KilnAchievementNotifier). Loaded from Project Settings > kiln/achievements/notifier.
var notifier: KilnAchievementNotifier = null
## Earned goal ids, as {id: true}.
var done := {}
## Progress of counting goals, as {id: value}.
var counts := {}
var _kept := KilnKept.new(self, "achievements")


func _ready() -> void:
	load_data()
	if notifier == null:
		notifier = KilnHandler.from_setting("kiln/achievements/notifier", KilnAchievementNotifier)
	_kept.start()


## Reads the goals file again.
func load_data() -> void:
	list = []
	if ResourceLoader.exists(GOALS):
		var res: Variant = load(GOALS)
		if res is KilnGoals:
			list = res.goals


func get_state() -> Dictionary:
	return {"done": done.duplicate(), "counts": counts.duplicate()}


func set_state(state: Dictionary) -> void:
	done = state.get("done", {}).duplicate()
	counts = state.get("counts", {}).duplicate()
	# A goal added by an update may need only goals the player has earned already.
	_grant_dependents()


## The goal with this id, or null.
func goal(id: String) -> KilnGoal:
	for g in list:
		if g.id == id:
			return g
	return null


## True when an achievement is already earned.
func is_done(id: String) -> bool:
	return done.has(id)


## Ids of every earned achievement.
func done_ids() -> Array:
	var out := []
	for g in list:
		if is_done(g.id):
			out.append(g.id)
	return out


## Share of achievements earned, from 0.0 to 1.0. With a tag, only goals carrying that tag count.
func percent(tag: String = "") -> float:
	var total := 0
	var earned := 0
	for g in list:
		if tag == "" or g.tag == tag:
			total += 1
			earned += int(is_done(g.id))
	return float(earned) / float(total) if total > 0 else 0.0


## Share earned for every tag in use, as {tag: 0.0 to 1.0}. Goals without a tag are listed under "".
func percent_by_tag() -> Dictionary:
	var out := {}
	for g in list:
		if not out.has(g.tag):
			out[g.tag] = percent(g.tag) if g.tag != "" else _untagged()
	return out


func _untagged() -> float:
	var total := 0
	var earned := 0
	for g in list:
		if g.tag == "":
			total += 1
			earned += int(is_done(g.id))
	return float(earned) / float(total) if total > 0 else 0.0


## Earns an achievement, tells the player and emits achieved. False when it was already earned.
func grant(id: String) -> bool:
	if is_done(id):
		return false
	done[id] = true
	achieved.emit(id)
	var g := goal(id)
	if g != null and notifier != null:
		notifier.show_goal(g, self)
	_grant_dependents()
	_kept.write()
	return true


## Sets a counting goal's progress (it only goes up) and earns it at its target. [param target] overrides the goal's own.
## Returns true when this call earned it.
func progress(id: String, value: int, target: int = -1) -> bool:
	if is_done(id):
		return false
	var g := goal(id)
	var aim := maxi(target, 0)
	if aim == 0 and g != null:
		aim = g.target
	if value <= int(counts.get(id, 0)):
		return false
	counts[id] = value
	progressed.emit(id, value, aim)
	if aim > 0 and value >= aim:
		return grant(id)
	_kept.write()
	return false


## Adds to a counting goal's progress. Returns true when this call earned it.
func add_progress(id: String, amount: int = 1) -> bool:
	return progress(id, int(counts.get(id, 0)) + amount)


func _grant_dependents() -> void:
	for g in list:
		if g.needs.is_empty() or is_done(g.id):
			continue
		var all := true
		for other in g.needs:
			if not is_done(other):
				all = false
				break
		if all:
			grant(g.id)


## Forgets every earned goal and all progress.
func reset() -> void:
	set_state({})
	_kept.write()
