extends CanvasLayer

# Turn-based battles: actors, enemies, skills, status effects, troops and rewards.
# Data lives in res://kiln/battle.tres, a KilnBattleSetup (edited in the inspector or in Kiln: Hub > Data > Battles).
# KilnBattleSetup.to_data() gives the shape below (fields left at their defaults are left out):
#   {"actors":  {"hero": {"name": "Hero", "hp": 40, "mp": 10, "stats": {"attack": 8, "defense": 3, "magic": 4, "speed": 6, "luck": 5},
#                         "skills": ["fire"], "growth": {"hp": 8, "attack": 2}, "exp_base": 10}},
#    "enemies": {"slime": {"name": "Slime", "hp": 18, "stats": {...}, "exp": 6, "gold": 4, "drops": [{"item": "potion", "chance": 0.3}],
#                          "actions": [{"skill": "attack", "weight": 3}, {"skill": "splash", "weight": 1, "hp_below": 0.5}],
#                          "weak": {"fire": 1.5}, "resist": {"water": 0.5}, "immune": ["poison"]}},
#    "skills":  {"fire": {"name": "Fire", "mp": 3, "target": "one_foe", "type": "damage", "stat": "magic", "base": 4, "scale": 1.2,
#                         "element": "fire", "hit": 1.0, "states": [{"state": "burn", "chance": 0.4, "turns": 3}]}},
#    "states":  {"burn": {"name": "Burn", "turns": 3, "dot": 0.1, "mods": {"attack": 0.8}, "skip": false, "no_skills": false,
#                         "wake_on_hit": false, "confuse": false}},
#    "troops":  {"slimes": {"enemies": ["slime", "slime"], "can_escape": true}}}
# Skill types: damage, heal, revive, states (only status changes). Targets: one_foe, all_foes, one_ally, all_allies, self.
# "attack" and "guard" exist without being declared. An item with a "skill" field uses that skill in battle.
# More fields: actor "row" (front/back), "portrait", "sprite" (+ enemy "frames" = frames in a horizontal strip);
#   skill "sound", "animation" (picture), "ranged": true, "summon": enemy id, "combo": [skill ids partners must know];
#   enemy "phases": [{"hp_below": 0.5, "actions": [...], "say": "text", "music": path}] (phase_started tells the game);
#   troop "background", "music", "layout": "side" (foes left, party right). Back row takes and deals 25% less melee damage.
# Progress (party, levels, exp, HP and MP) is this package's own state: get_state() / set_state(), saved with every
# slot when KilnSave is there. Rewards are paid by a KilnBattleRewards (Project Settings kiln/battle/rewards).

## Emitted for every line of the battle log.
signal message_added(text: String)
## Emitted when a battle ends with "win", "lose" or "escape".
signal finished(result: String)
## Emitted when a boss reaches one of its phases ([param phase] is its entry from the enemy's phases).
signal phase_started(enemy: Dictionary, index: int, phase: Dictionary)
## Emitted after a win with {exp, gold, drops, levels}, before the rewards handler pays them.
signal rewarded(rewards: Dictionary)

const DATA_PATH := "res://kiln/battle.tres"

## The party's actor ids (empty: the first actor).
var party_list: Array = []
## Each actor's progress: {id: {"level", "exp", "hp", "mp"}}.
var records := {}
## Pays a won fight's gold and drops (see KilnBattleRewards). Loaded from Project Settings > kiln/battle/rewards.
var rewards: KilnBattleRewards = null
## The screen that shows fights. Set it to your own KilnBattleView; when empty KilnBattle makes one.
var view: KilnBattleView = null
var _own_view := false

var actors := {}
var enemies := {}
var skills := {}
var states := {}
var troops := {}
var rng := RandomNumberGenerator.new()
var auto := false
var show_ui := true
var step_delay := 0.45
var party: Array = []
var foes: Array = []
var log_lines: Array = []
var turn := 0
var active := false
# A slot was loaded in the middle of the fight.
var _stopped := false
var troop_id := ""
var last_rewards := {}
var side_view := false
var _music: AudioStreamPlayer = null
var _paused_music: Node = null


func _ready() -> void:
	layer = 61
	process_mode = Node.PROCESS_MODE_ALWAYS
	rng.randomize()
	add_to_group("kiln_mod_readers")
	reload()
	_register_commands.call_deferred()


func _register_commands() -> void:
	_load_rewards()
	var save := _save()
	if save != null:
		save.register("battle", get_state, set_state)
		if save.has_signal("loading"):
			save.loading.connect(func(_slot: int) -> void: _stop())
	var events := get_node_or_null("/root/KilnEvents")
	if events == null:
		return
	events.register_command("battle", func(c: Dictionary) -> void: await run(str(c.get("troop", "")), c.get("party", [])))


func _load_rewards() -> void:
	var path := str(ProjectSettings.get_setting("kiln/battle/rewards", ""))
	if path != "" and ResourceLoader.exists(path):
		var loaded: Variant = load(path)
		if loaded is Script:
			loaded = loaded.new()
		if loaded is KilnBattleRewards:
			rewards = loaded
	if rewards == null:
		rewards = KilnBattleRewards.new()


## What Battle keeps between sessions: the party and each actor's level, exp, HP and MP.
func get_state() -> Dictionary:
	return {"party": party_list.duplicate(), "records": records.duplicate(true)}


## Puts back what [method get_state] returned ({} empties it, as for a new game).
func set_state(state: Dictionary) -> void:
	party_list = state.get("party", []).duplicate()
	records = state.get("records", {}).duplicate(true)


## Re-reads kiln/battle.tres (and mods).
func reload() -> void:
	actors.clear()
	enemies.clear()
	skills.clear()
	states.clear()
	troops.clear()
	var parsed: Variant = null
	if ResourceLoader.exists(DATA_PATH):
		var setup: Variant = load(DATA_PATH)
		if setup is KilnBattleSetup:
			parsed = setup.to_data()
	var mods := get_node_or_null("/root/KilnMods")
	if mods != null:
		parsed = mods.merged("battle", parsed, func(r: Resource) -> Variant: return r.to_data() if r is KilnBattleSetup else null)
	if not (parsed is Dictionary):
		return
	for key in parsed.get("actors", {}):
		actors[str(key)] = parsed["actors"][key]
	for key in parsed.get("enemies", {}):
		enemies[str(key)] = parsed["enemies"][key]
	for key in parsed.get("skills", {}):
		skills[str(key)] = parsed["skills"][key]
	for key in parsed.get("states", {}):
		states[str(key)] = parsed["states"][key]
	for key in parsed.get("troops", {}):
		troops[str(key)] = parsed["troops"][key]


func _save() -> Node:
	return get_node_or_null("/root/KilnSave")


func _t(text: String) -> String:
	return tr(text)


func _items() -> Node:
	return get_node_or_null("/root/KilnInventory")


# ---- party and battlers ---------------------------------------------------------------
## The actors in the party; defaults to the first actor.
func party_ids() -> Array:
	if not party_list.is_empty():
		return party_list.duplicate()
	var first: Array = []
	for id in actors:
		first.append(id)
		break
	return first


## Sets who is in the party.
func set_party(ids: Array) -> void:
	party_list = ids.duplicate()


## The saved level, exp, hp and mp of an actor.
func actor_record(id: String) -> Dictionary:
	return records.get(id, {}).duplicate()


## An actor's current level.
func level_of(id: String) -> int:
	return int(actor_record(id).get("level", 1))


## Exp needed to go from [param level] to the next one.
func exp_to_next(id: String, level: int) -> int:
	# At least 1, or a base of 0 would level up forever.
	return maxi(1, int(actors.get(id, {}).get("exp_base", 10))) * level * level


func _grown(data: Dictionary, key: String, level: int) -> float:
	return float(data.get("stats", {}).get(key, 0)) + float(data.get("growth", {}).get(key, 0)) * (level - 1)


## Builds a fighter Dictionary for an actor, using saved hp/mp, level growth and equipped item stats.
func make_actor(id: String) -> Dictionary:
	var data: Dictionary = actors.get(id, {})
	var record := actor_record(id)
	var level := int(record.get("level", 1))
	var max_hp := int(float(data.get("hp", 30)) + float(data.get("growth", {}).get("hp", 0)) * (level - 1))
	var max_mp := int(float(data.get("mp", 0)) + float(data.get("growth", {}).get("mp", 0)) * (level - 1))
	var stats := {}
	for key in ["attack", "defense", "magic", "speed", "luck"]:
		stats[key] = _grown(data, key, level)
	var items := _items()
	if items != null:
		var worn: Dictionary = items.equipped(id)
		for slot in worn:
			for key in stats:
				stats[key] += float(items.info(str(worn[slot])).get("stats", {}).get(key, 0))
	return {"id": id, "name": _t(str(data.get("name", id))), "side": "party", "max_hp": max_hp, "max_mp": max_mp,
		"hp": int(record.get("hp", max_hp)), "mp": int(record.get("mp", max_mp)), "stats": stats,
		"skills": data.get("skills", []).duplicate(), "states": {}, "guarding": false, "data": data, "level": level}


## Builds a fighter Dictionary for an enemy; [param label] is its display name.
func make_enemy(id: String, label: String) -> Dictionary:
	var data: Dictionary = enemies.get(id, {})
	var stats := {}
	for key in ["attack", "defense", "magic", "speed", "luck"]:
		stats[key] = float(data.get("stats", {}).get(key, 0))
	var max_hp := int(data.get("hp", 20))
	return {"id": id, "name": label, "side": "foes", "max_hp": max_hp, "max_mp": int(data.get("mp", 0)), "hp": max_hp,
		"mp": int(data.get("mp", 0)), "stats": stats, "skills": data.get("skills", []).duplicate(), "states": {},
		"guarding": false, "data": data, "level": 1}


## True while the fighter has hp.
func is_alive(b: Dictionary) -> bool:
	return int(b["hp"]) > 0


## Filters a list of fighters to the ones still standing.
func alive(side: Array) -> Array:
	return side.filter(func(b: Dictionary) -> bool: return is_alive(b))


## The data of a status effect.
func state_info(id: String) -> Dictionary:
	return states.get(id, {})


## True when the fighter has the status effect [param id].
func has_state(b: Dictionary, id: String) -> bool:
	return b["states"].has(id)


## A fighter's stat after status effect multipliers.
func stat(b: Dictionary, key: String) -> float:
	var value := float(b["stats"].get(key, 0))
	for id in b["states"]:
		value *= float(state_info(id).get("mods", {}).get(key, 1.0))
	return value


## A skill's data. [code]attack[/code] always exists.
func skill_info(id: String) -> Dictionary:
	if skills.has(id):
		return skills[id]
	if id == "attack":
		return {"name": "Attack", "target": "one_foe", "type": "damage", "stat": "attack", "base": 0, "scale": 1.0, "hit": 0.95, "mp": 0}
	return {}


## Adds a line to the battle log and the window.
func message(text: String) -> void:
	log_lines.append(text)
	message_added.emit(text)
	_refresh_ui()


# ---- starting and finishing -----------------------------------------------------------
## Sets up fighters for a troop without running the battle (for custom battle loops and tests).
func begin(troop: String, party_override: Array = []) -> void:
	troop_id = troop
	var ids: Array = party_override if not party_override.is_empty() else party_ids()
	party = []
	for id in ids:
		if actors.has(id):
			party.append(make_actor(str(id)))
	foes = []
	var counts := {}
	var totals := {}
	var list: Array = troops.get(troop, {}).get("enemies", [])
	for id in list:
		totals[id] = int(totals.get(id, 0)) + 1
	for id in list:
		counts[id] = int(counts.get(id, 0)) + 1
		var label := _t(str(enemies.get(id, {}).get("name", id)))
		if int(totals[id]) > 1:
			label += " " + char(64 + int(counts[id]))
		foes.append(make_enemy(str(id), label))
	log_lines = []
	turn = 0
	active = true
	_stopped = false
	last_rewards = {}


## Keeps each fighter's hp and mp for the next fight.
func store_party() -> void:
	for b in party:
		var record := actor_record(str(b["id"]))
		record["hp"] = int(b["hp"])
		record["mp"] = int(b["mp"])
		records[str(b["id"])] = record


## Restores the saved hp and mp of the listed actors (the whole party by default).
func heal_party(ids: Array = []) -> void:
	for id in (ids if not ids.is_empty() else party_ids()):
		var record := actor_record(str(id))
		record.erase("hp")
		record.erase("mp")
		records[str(id)] = record


## "win", "lose" or an empty string while the fight goes on.
func result() -> String:
	if alive(foes).is_empty():
		return "win"
	if alive(party).is_empty():
		return "lose"
	return ""


# ---- hits, damage and states ----------------------------------------------------------
## Who a skill may hit for [param user].
func targets_for(user: Dictionary, skill: Dictionary) -> Array:
	var mine: Array = party if user["side"] == "party" else foes
	var theirs: Array = foes if user["side"] == "party" else party
	match str(skill.get("target", "one_foe")):
		"one_foe", "all_foes":
			var living := alive(theirs)
			# "one_foe" is the default, so setups leave it out (KilnBattleSetup.to_data).
			if str(skill.get("target", "one_foe")) == "one_foe" and not bool(skill.get("ranged", false)):
				var front := living.filter(func(b: Dictionary) -> bool: return str(b["data"].get("row", "front")) != "back")
				if not front.is_empty() and user["side"] == "foes":
					return front
			return living
		"one_ally", "all_allies":
			return mine if str(skill.get("type", "")) == "revive" else alive(mine)
		"self":
			return [user]
	return []


func _element_factor(target: Dictionary, element: String) -> float:
	if element == "":
		return 1.0
	var data: Dictionary = target["data"]
	return float(data.get("weak", {}).get(element, 1.0)) * float(data.get("resist", {}).get(element, 1.0))


## Puts a status effect on a fighter. Returns false for immune fighters.
func add_state(target: Dictionary, id: String, turns: int = -1) -> bool:
	if not is_alive(target) or not states.has(id) or target["data"].get("immune", []).has(id):
		return false
	target["states"][id] = turns if turns >= 0 else int(state_info(id).get("turns", 3))
	message(_t("%s is %s.") % [target["name"], _t(str(state_info(id).get("name", id))).to_lower()])
	return true


## Takes a status effect off.
func remove_state(target: Dictionary, id: String) -> void:
	target["states"].erase(id)


## Deals [param amount] damage directly; wakes sleepers and logs a fall at zero hp.
func hurt(target: Dictionary, amount: int) -> void:
	target["hp"] = maxi(int(target["hp"]) - amount, 0)
	if target["hp"] == 0:
		target["states"].clear()
		message(_t("%s falls.") % target["name"])
	else:
		for id in target["states"].keys():
			if bool(state_info(id).get("wake_on_hit", false)):
				remove_state(target, id)
		_check_phases(target)


func _check_phases(b: Dictionary) -> void:
	if b["side"] != "foes":
		return
	var phases: Array = b["data"].get("phases", [])
	var reached := int(b.get("phase", 0))
	for i in range(reached, phases.size()):
		var entry: Dictionary = phases[i]
		if float(b["hp"]) / float(b["max_hp"]) >= float(entry.get("hp_below", 0.5)):
			break
		b["phase"] = i + 1
		if entry.has("actions"):
			b["actions"] = entry["actions"]
		if str(entry.get("say", "")) != "":
			message("%s: %s" % [b["name"], _t(str(entry["say"]))])
		if str(entry.get("music", "")) != "":
			_play_music(str(entry["music"]))
		phase_started.emit(b, i + 1, entry)


## Restores hp up to the maximum.
func heal(target: Dictionary, amount: int) -> void:
	target["hp"] = mini(int(target["hp"]) + amount, int(target["max_hp"]))


## Applies one skill from [param user] to one [param target] and returns [code]{hit, damage, healed, crit}[/code].
func resolve(user: Dictionary, skill_id: String, target: Dictionary) -> Dictionary:
	var skill := skill_info(skill_id)
	var kind := str(skill.get("type", "damage"))
	var out := {"skill": skill_id, "target": target["id"], "hit": true, "damage": 0, "healed": 0, "crit": false}
	if kind == "damage":
		var accuracy := float(skill.get("hit", 0.95))
		if rng.randf() > accuracy:
			out["hit"] = false
			message(_t("%s misses %s.") % [user["name"], target["name"]])
			return out
		var power := float(skill.get("base", 0)) + float(skill.get("scale", 1.0)) * stat(user, str(skill.get("stat", "attack")))
		var guard := 0.0 if bool(skill.get("pierce", false)) else float(skill.get("defense_factor", 0.5)) * stat(target, "defense")
		if skill.has("combo"):
			power *= 1.0 + 0.5 * combo_partners(user, skill).size()
		if not bool(skill.get("ranged", false)) and str(skill.get("type", "damage")) == "damage":
			if _row_of(user) == "back":
				power *= 0.75
			if _row_of(target) == "back":
				power *= 0.75
		var raw := maxf(power - guard, 1.0)
		raw *= rng.randf_range(0.9, 1.1) * _element_factor(target, str(skill.get("element", "")))
		if bool(target["guarding"]):
			raw *= 0.5
		var crit_chance := clampf(stat(user, "luck") * 0.01, 0.0, 0.5)
		if rng.randf() < crit_chance:
			raw *= 1.5
			out["crit"] = true
		var dealt := maxi(int(raw), 1)
		out["damage"] = dealt
		message(_t("%s hits %s for %d (critical)." if out["crit"] else "%s hits %s for %d.") % [user["name"], target["name"], dealt])
		hurt(target, dealt)
	elif kind == "heal":
		var amount := int(float(skill.get("base", 0)) + float(skill.get("scale", 1.0)) * stat(user, str(skill.get("stat", "magic"))))
		heal(target, amount)
		out["healed"] = amount
		message(_t("%s recovers %d.") % [target["name"], amount])
	elif kind == "revive":
		if not is_alive(target):
			target["hp"] = maxi(int(float(target["max_hp"]) * float(skill.get("fraction", 0.5))), 1)
			message(_t("%s stands up.") % target["name"])
	if is_alive(target):
		for entry in skill.get("states", []):
			var chance := float(entry.get("chance", 1.0)) * float(target["data"].get("resist_states", {}).get(str(entry["state"]), 1.0))
			if rng.randf() <= chance:
				add_state(target, str(entry["state"]), int(entry.get("turns", -1)))
		for id in skill.get("cures", []):
			remove_state(target, str(id))
	return out


## True when the fighter has the mp and is not sealed.
func can_use(user: Dictionary, skill_id: String) -> bool:
	var skill := skill_info(skill_id)
	if skill.is_empty() or int(user["mp"]) < int(skill.get("mp", 0)):
		return false
	if skill.has("combo") and combo_partners(user, skill).size() < skill["combo"].size():
		return false
	if skill_id != "attack":
		for id in user["states"]:
			if bool(state_info(id).get("no_skills", false)):
				return false
	return true


## Living allies who each know one of the skills a combo needs (one ally per listed skill).
func combo_partners(user: Dictionary, skill: Dictionary) -> Array:
	var out: Array = []
	var mine: Array = party if user["side"] == "party" else foes
	for need in skill.get("combo", []):
		for b in alive(mine):
			if b != user and b not in out and str(need) in b["skills"]:
				out.append(b)
				break
	return out


## Puts a copy of enemy [param id] into the fight. Returns false when the field is full (six foes).
func summon(id: String) -> bool:
	if not enemies.has(id) or foes.size() >= 6:
		return false
	var label := _t(str(enemies[id].get("name", id)))
	foes.append(make_enemy(id, label))
	message(_t("%s joins the fight.") % label)
	return true


## Changes the front/back order of the party; ids not listed keep their place after the listed ones.
func set_formation(ids: Array) -> void:
	var ordered: Array = []
	for id in ids:
		for b in party:
			if b["id"] == id:
				ordered.append(b)
	for b in party:
		if b not in ordered:
			ordered.append(b)
	party = ordered


func _row_of(b: Dictionary) -> String:
	return str(b["data"].get("row", "front"))


## Spends mp and applies a skill to its targets. Returns the results.
func use_skill(user: Dictionary, skill_id: String, target: Dictionary) -> Array:
	var skill := skill_info(skill_id)
	user["mp"] = int(user["mp"]) - int(skill.get("mp", 0))
	var label := _t(str(skill.get("name", skill_id)))
	if skill_id != "attack":
		message(_t("%s uses %s.") % [user["name"], label])
	var chosen: Array = []
	var kind := str(skill.get("target", "one_foe"))
	if kind.begins_with("all_"):
		chosen = targets_for(user, skill)
	else:
		chosen = [target] if not target.is_empty() else []
		if chosen.is_empty() or (not is_alive(chosen[0]) and str(skill.get("type", "")) != "revive"):
			var pool := targets_for(user, skill)
			chosen = [pool[0]] if not pool.is_empty() else []
	var results: Array = []
	_sfx(str(skill.get("sound", "")))
	if view != null and is_instance_valid(view):
		view.effect(str(skill.get("animation", "")))
	for t in chosen:
		results.append(resolve(user, skill_id, t))
	if skill.has("summon"):
		summon(str(skill["summon"]))
	return results


## Halves damage taken until the fighter's next turn.
func guard(user: Dictionary) -> void:
	user["guarding"] = true
	message(_t("%s guards.") % user["name"])


## Uses a bag item that has a [code]skill[/code] on a target and consumes it.
func use_item(user: Dictionary, item_id: String, target: Dictionary) -> bool:
	var items := _items()
	if items == null or items.count(item_id) < 1:
		return false
	var skill_id := str(items.info(item_id).get("skill", ""))
	if skill_id == "":
		return false
	message(_t("%s uses %s.") % [user["name"], items.item_name(item_id)])
	var skill := skill_info(skill_id)
	var chosen: Array = targets_for(user, skill) if str(skill.get("target", "")).begins_with("all_") else [target]
	for t in chosen:
		resolve(user, skill_id, t)
	if bool(items.info(item_id).get("consume", true)):
		items.take(item_id, 1)
	return true


## The chance that the party escapes, from the speed of both sides.
func flee_chance() -> float:
	var mine := 0.0
	for b in alive(party):
		mine += stat(b, "speed")
	var theirs := 0.0
	for b in alive(foes):
		theirs += stat(b, "speed")
	if mine + theirs <= 0.0:
		return 0.5
	return clampf(mine / (mine + theirs) + 0.2 * turn * 0.25, 0.1, 1.0)


# ---- turns ----------------------------------------------------------------------------
## The turn order of everyone alive, by speed with a little luck.
func order() -> Array:
	var all: Array = alive(party) + alive(foes)
	var keyed: Array = []
	for b in all:
		keyed.append({"b": b, "k": stat(b, "speed") + rng.randf_range(0.0, 2.0)})
	keyed.sort_custom(func(x: Dictionary, y: Dictionary) -> bool: return x["k"] > y["k"])
	return keyed.map(func(e: Dictionary) -> Dictionary: return e["b"])


## Applies damage over time at the start of a turn. Returns false when the fighter cannot act.
func begin_turn_of(b: Dictionary) -> bool:
	b["guarding"] = false
	var skip := false
	for id in b["states"].keys():
		var info := state_info(id)
		var dot := float(info.get("dot", 0.0))
		if dot > 0.0:
			var loss := maxi(int(float(b["max_hp"]) * dot), 1)
			message(_t("%s suffers %d from %s.") % [b["name"], loss, _t(str(info.get("name", id))).to_lower()])
			hurt(b, loss)
			if not is_alive(b):
				return false
		elif dot < 0.0:
			heal(b, maxi(int(float(b["max_hp"]) * -dot), 1))
		if bool(info.get("skip", false)):
			skip = true
	if skip:
		message(_t("%s cannot move.") % b["name"])
	return not skip


## Counts status effects down.
func end_turn_of(b: Dictionary) -> void:
	for id in b["states"].keys():
		var left := int(b["states"][id]) - 1
		if left <= 0:
			remove_state(b, id)
			message(_t("%s is no longer %s.") % [b["name"], _t(str(state_info(id).get("name", id))).to_lower()])
		else:
			b["states"][id] = left


## True when the fighter attacks anyone.
func confused(b: Dictionary) -> bool:
	for id in b["states"]:
		if bool(state_info(id).get("confuse", false)):
			return true
	return false


## Chooses an enemy's action from its weighted [code]actions[/code].
func enemy_action(b: Dictionary) -> Dictionary:
	var pool: Array = []
	var total := 0.0
	for entry in b.get("actions", b["data"].get("actions", [{"skill": "attack", "weight": 1}])):
		if entry.has("hp_below") and float(b["hp"]) / float(b["max_hp"]) >= float(entry["hp_below"]):
			continue
		if entry.has("turn_min") and turn < int(entry["turn_min"]):
			continue
		if entry.has("state_missing") and has_state(b, str(entry["state_missing"])):
			continue
		if not can_use(b, str(entry.get("skill", "attack"))):
			continue
		pool.append(entry)
		total += float(entry.get("weight", 1))
	if pool.is_empty():
		return {"kind": "skill", "skill": "attack"}
	var roll := rng.randf() * total
	for entry in pool:
		roll -= float(entry.get("weight", 1))
		if roll <= 0.0:
			return {"kind": "skill", "skill": str(entry.get("skill", "attack"))}
	return {"kind": "skill", "skill": str(pool[-1].get("skill", "attack"))}


## Chooses a target the way the computer would.
func pick_target(user: Dictionary, skill: Dictionary) -> Dictionary:
	var pool := targets_for(user, skill)
	if confused(user):
		pool = alive(party) + alive(foes)
	if pool.is_empty():
		return {}
	var kind := str(skill.get("target", "one_foe"))
	if kind == "one_ally" and str(skill.get("type", "")) == "heal":
		var lowest: Dictionary = pool[0]
		for b in pool:
			if float(b["hp"]) / float(b["max_hp"]) < float(lowest["hp"]) / float(lowest["max_hp"]):
				lowest = b
		return lowest
	return pool[rng.randi() % pool.size()]


## Carries out one action Dictionary ([code]kind[/code] skill, item, guard or escape). Returns the battle result.
func perform(user: Dictionary, action: Dictionary) -> String:
	match str(action.get("kind", "skill")):
		"guard":
			guard(user)
		"escape":
			if bool(troops.get(troop_id, {}).get("can_escape", true)) and rng.randf() < flee_chance():
				message(_t("The party gets away."))
				return "escape"
			message(_t("Cannot get away."))
		"item":
			use_item(user, str(action.get("item", "")), action.get("target", {}))
		_:
			var skill_id := str(action.get("skill", "attack"))
			var skill := skill_info(skill_id)
			var target: Dictionary = action.get("target", {})
			if confused(user) or target.is_empty():
				target = pick_target(user, skill)
			use_skill(user, skill_id, target)
	return result()


## The strongest damaging skill the fighter can afford.
func auto_action(user: Dictionary) -> Dictionary:
	var skill_id := "attack"
	var best := 0
	for id in user["skills"]:
		var skill := skill_info(str(id))
		if can_use(user, str(id)) and int(skill.get("mp", 0)) >= best and str(skill.get("type", "damage")) == "damage":
			skill_id = str(id)
			best = int(skill.get("mp", 0))
	return {"kind": "skill", "skill": skill_id}


## Runs a whole battle against a troop and returns "win", "lose" or "escape" (also when a slot is loaded meanwhile). Await it.
func run(troop: String, party_override: Array = []) -> String:
	begin(troop, party_override)
	if foes.is_empty() or party.is_empty():
		active = false
		return "win" if party.size() > 0 else "lose"
	var layout := str(troops.get(troop, {}).get("layout", ""))
	side_view = layout == "side"
	_open_view()
	_play_music(str(troops.get(troop, {}).get("music", "")))
	message(_t("%s appear.") % ", ".join(foes.map(func(b: Dictionary) -> String: return b["name"])))
	var outcome := ""
	while outcome == "" and not _stopped:
		turn += 1
		for b in order():
			if not is_alive(b) or outcome != "" or _stopped:
				continue
			if not begin_turn_of(b):
				if not is_alive(b):
					outcome = result()
				end_turn_of(b)
				await _beat()
				outcome = result() if outcome == "" else outcome
				continue
			var action: Dictionary
			if b["side"] == "foes" or auto or confused(b):
				action = enemy_action(b) if b["side"] == "foes" else auto_action(b)
			else:
				action = await view.choose_action(b) if view != null else auto_action(b)
				if _stopped:
					continue
			outcome = perform(b, action)
			end_turn_of(b)
			await _beat()
			if outcome == "":
				outcome = result()
	active = false
	if _stopped:
		outcome = "escape"
	else:
		if outcome == "win":
			_give_rewards()
		store_party()
		await _beat()
	_stop_music()
	_close_view()
	finished.emit(outcome)
	return outcome


# A slot is being loaded: the fight ends here, and nothing of it may reach the loaded game.
func _stop() -> void:
	if active:
		_stopped = true
		if view != null and is_instance_valid(view):
			view.give_up()


func _open_view() -> void:
	if not show_ui:
		return
	if view == null or not is_instance_valid(view):
		view = KilnBattleView.new()
		view.name = "KilnBattleWindow"
		add_child(view)
		_own_view = true
	view.show()
	view.build()


func _close_view() -> void:
	if view == null or not is_instance_valid(view):
		return
	view.clear()
	if _own_view:
		view.queue_free()
		view = null
		_own_view = false
	else:
		view.hide()


func _refresh_ui() -> void:
	if view != null and is_instance_valid(view):
		view.refresh()


func _play_music(path: String) -> void:
	if path == "" or not ResourceLoader.exists(path):
		return
	if _music == null:
		_paused_music = get_node_or_null("/root/KilnEvents/KilnMusic")
		if _paused_music != null:
			_paused_music.stream_paused = true
		_music = AudioStreamPlayer.new()
		_music.bus = "Music" if AudioServer.get_bus_index("Music") >= 0 else "Master"
		add_child(_music)
	var stream = load(path)
	if "loop" in stream:
		stream.loop = true
	_music.stream = stream
	_music.play()


func _stop_music() -> void:
	if _music != null:
		_music.queue_free()
		_music = null
	if _paused_music != null and is_instance_valid(_paused_music):
		_paused_music.stream_paused = false
	_paused_music = null


func _sfx(path: String) -> void:
	if path == "" or not ResourceLoader.exists(path) or not show_ui:
		return
	var player := AudioStreamPlayer.new()
	player.stream = load(path)
	player.bus = "SFX" if AudioServer.get_bus_index("SFX") >= 0 else "Master"
	player.finished.connect(player.queue_free)
	add_child(player)
	player.play()


func _beat() -> void:
	_refresh_ui()
	if step_delay > 0.0 and show_ui:
		await get_tree().create_timer(step_delay).timeout


# ---- rewards --------------------------------------------------------------------------
func _give_rewards() -> void:
	var total_exp := 0
	var total_gold := 0
	var drops: Array = []
	for f in foes:
		total_exp += int(f["data"].get("exp", 0))
		total_gold += int(f["data"].get("gold", 0))
		for drop in f["data"].get("drops", []):
			if rng.randf() <= float(drop.get("chance", 1.0)):
				drops.append(str(drop["item"]))
	var levels: Array = []
	for b in party:
		var record := actor_record(str(b["id"]))
		var level := int(record.get("level", 1))
		var points := int(record.get("exp", 0)) + total_exp
		while points >= exp_to_next(str(b["id"]), level):
			points -= exp_to_next(str(b["id"]), level)
			level += 1
			levels.append({"id": b["id"], "level": level})
			message(_t("%s reaches level %d.") % [b["name"], level])
		record["level"] = level
		record["exp"] = points
		# Kept before make_actor so the fighter grows from the new level.
		records[str(b["id"])] = record
		if level != int(b["level"]):
			var grown := make_actor(str(b["id"]))
			b["hp"] = mini(int(b["hp"]) + (int(grown["max_hp"]) - int(b["max_hp"])), int(grown["max_hp"]))
			b["mp"] = mini(int(b["mp"]) + (int(grown["max_mp"]) - int(b["max_mp"])), int(grown["max_mp"]))
			b["max_hp"] = grown["max_hp"]
			b["max_mp"] = grown["max_mp"]
	last_rewards = {"exp": total_exp, "gold": total_gold, "drops": drops, "levels": levels}
	message(_t("Gained %d exp and %d gold.") % [total_exp, total_gold])
	rewarded.emit(last_rewards)
	if rewards != null:
		rewards.pay(last_rewards, self)


## Called by KilnMods after it loads mods: reads the data again with theirs merged in.
func mods_changed() -> void:
	reload()
