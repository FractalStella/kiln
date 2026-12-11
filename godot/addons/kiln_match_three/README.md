# Match three (KilnMatchThree)

Match-three boards as a minigame: swap two pieces to line up three or more, cascades, combo bonuses, blocked squares, hints, a reshuffle when no move is left, a goal score and a number of moves.

## Set up
- Add `match_three.gd` as an autoload named **KilnMatchThree** (Kiln's Forge does it when you install the package).
- Make the boards: a **KilnMatchThreeLevels** resource saved as `res://kiln/match_three.tres`, holding one **KilnMatchThreeLevel** per board (id, size, colours, moves, target, points, blocked squares as `layout` rows with `#`).

## Use
```gdscript
var result: String = await KilnMatchThree.run("gems")   # "win", "lose" or "quit"
KilnMatchThree.finished.connect(func(id, result, score): ...)
KilnMatchThree.best("gems")
```
KilnMatchThree shows its own screen. For yours, put a **KilnMatchThreeView** in a scene and set `KilnMatchThree.view` to it, or drive a **KilnMatchThreeBoard** yourself (`setup`, `swap`, `hint`, `state`).

## Best scores
Project Settings > `kiln/match_three/scope`: `player` (default) keeps them for the player in `user://match_three.json`; `save` keeps them in each save slot (automatic with KilnSave, otherwise `get_state()` / `set_state()`).

## In a game
A lock picked by solving a board:
```gdscript
# locked_door.gd
func open() -> void:
	var result: String = await KilnMatchThree.run("lock")
	if result == "win":
		$AnimationPlayer.play("open")
	else:
		await KilnNarration.say("", "The lock holds.")
```
