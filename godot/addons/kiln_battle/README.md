# Turn-based battles (KilnBattle)

Classic turn-based fights: party members with levels and growing stats, enemies with weighted actions and boss phases, skills, status effects, elements, front and back rows, combos, summons, escaping, exp, gold and drops, and a battle screen.

## Set up
- Add `battle.gd` as an autoload named **KilnBattle** (Kiln's Forge does it when you install the package).
- Make the setup: a **KilnBattleSetup** resource saved as `res://kiln/battle.tres`, holding **KilnBattleActor**, **KilnBattleEnemy**, **KilnBattleSkill**, **KilnBattleState** and **KilnBattleTroop** entries. Edit it in the inspector or in Forge (Hub > Data > Battles).

## Use
```gdscript
KilnBattle.set_party(["hero", "mira"])
var result: String = await KilnBattle.run("slimes")   # "win", "lose" or "escape"
KilnBattle.finished.connect(func(result): ...)
KilnBattle.phase_started.connect(func(enemy, index, phase): ...)   # a boss below its HP threshold
KilnBattle.rewarded.connect(func(won): ...)           # {exp, gold, drops, levels}
KilnBattle.heal_party()                               # full HP and MP again (an inn)
```
KilnBattle shows its own screen. For yours, put a **KilnBattleView** in a scene (restyle or extend it) and set `KilnBattle.view` to it before the fight.

## Saving
KilnBattle keeps the party and each member's level, exp, HP and MP itself: `get_state()` / `set_state(data)`. With KilnSave in the game they are saved with every slot; with your own save system, call the two functions.

## Rewards and your own inventory
Gold and drops are paid by a **KilnBattleRewards**. The default gives them through the Inventory package (and does nothing without it). To use your own systems, extend `KilnBattleRewards`, override `pay(won, battle)`, and point Project Settings > `kiln/battle/rewards` at your script (or set `KilnBattle.rewards`).

## In a game
An area in the field that starts a fight, and what happens after:
```gdscript
# encounter.gd
extends Area2D

@export var troop := "slimes"

func _on_body_entered(_body: Node) -> void:
	KilnBattle.set_party(["hero", "mira"])
	var result: String = await KilnBattle.run(troop)
	match result:
		"win": queue_free()
		"lose": get_tree().change_scene_to_file("res://game_over.tscn")
		"escape": pass
```
A boss that shakes the cave in its second phase:
```gdscript
KilnBattle.phase_started.connect(func(enemy: Dictionary, index: int, _phase: Dictionary) -> void:
	if enemy["id"] == "dragon" and index == 1:
		$Cave/AnimationPlayer.play("rumble"))
```
An inn: `KilnBattle.heal_party()`.
