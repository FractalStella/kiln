class_name KilnMatchThreeBoard
extends RefCounted
## The rules of one match-three board, without any screen: swaps, matches, cascades, scoring, hints and reshuffles.
## KilnMatchThree uses it; a game can also drive one itself for its own puzzle screen.

const EMPTY := -1
const WALL := -2
const MAX_CHAIN := 100

var width := 8
var height := 8
var colors := 5
var points := 10
var long_bonus := 20
var cascade_bonus := 0.5
var moves_left := 20
var target := 1000
var score := 0
var best_chain := 0
var cells: Array = []
var rng := RandomNumberGenerator.new()


## Builds a board from a config (width, height, colours) and a seed.
func setup(config: Dictionary = {}, seed_value: int = 0) -> void:
	width = clampi(int(config.get("width", 8)), 3, 16)
	height = clampi(int(config.get("height", 8)), 3, 16)
	colors = clampi(int(config.get("colors", 5)), 3, 8)
	points = int(config.get("points", 10))
	long_bonus = int(config.get("long_bonus", 20))
	cascade_bonus = float(config.get("cascade_bonus", 0.5))
	moves_left = int(config.get("moves", 20))
	target = int(config.get("target", 1000))
	score = 0
	best_chain = 0
	var chosen := seed_value if seed_value != 0 else int(config.get("seed", 0))
	if chosen != 0:
		rng.seed = chosen
	else:
		rng.randomize()
	var layout: Array = config.get("layout", [])
	cells = []
	cells.resize(width * height)
	for y in range(height):
		var line := str(layout[y]) if y < layout.size() else ""
		for x in range(width):
			cells[y * width + x] = WALL if x < line.length() and line[x] == "#" else EMPTY
	fill_without_matches()
	if not has_move():
		shuffle()


## The cell index of column [param x], row [param y].
func index_of(x: int, y: int) -> int:
	return y * width + x


## The piece at column [param x], row [param y].
func at(x: int, y: int) -> int:
	if x < 0 or y < 0 or x >= width or y >= height:
		return WALL
	return int(cells[y * width + x])


## Fills the board from rows of piece numbers.
func set_rows(rows: Array) -> void:
	height = rows.size()
	width = str(rows[0]).length()
	cells = []
	for row in rows:
		for ch in str(row):
			cells.append(WALL if ch == "#" else (EMPTY if ch == "." else int(ch)))


## The board as rows of piece numbers.
func rows() -> Array:
	var out := []
	for y in range(height):
		var line := ""
		for x in range(width):
			var v := at(x, y)
			line += "#" if v == WALL else ("." if v == EMPTY else str(v))
		out.append(line)
	return out


func _makes_run(x: int, y: int, color: int) -> bool:
	return (at(x - 1, y) == color and at(x - 2, y) == color) or (at(x, y - 1) == color and at(x, y - 2) == color)


## Fills the board randomly without any ready-made matches.
func fill_without_matches() -> void:
	for y in range(height):
		for x in range(width):
			if at(x, y) != EMPTY:
				continue
			var color := rng.randi_range(0, colors - 1)
			for attempt in range(colors):
				if not _makes_run(x, y, color):
					break
				color = (color + 1) % colors
			cells[index_of(x, y)] = color


func _runs() -> Array:
	var out := []
	for across in [true, false]:
		var lines := height if across else width
		var length := width if across else height
		for line in range(lines):
			var start := 0
			while start < length:
				var color := at(start, line) if across else at(line, start)
				var end := start + 1
				while end < length and (at(end, line) if across else at(line, end)) == color:
					end += 1
				if color >= 0 and end - start >= 3:
					var found := []
					for i in range(start, end):
						found.append(index_of(i, line) if across else index_of(line, i))
					out.append({"color": color, "cells": found})
				start = end
	return out


## Every group of three or more in a line.
func find_matches() -> Array:
	var groups := []
	for run in _runs():
		var merged: Dictionary = {"color": run["color"], "cells": (run["cells"] as Array).duplicate(), "longest": (run["cells"] as Array).size()}
		for i in range(groups.size() - 1, -1, -1):
			var other: Dictionary = groups[i]
			if other["color"] != merged["color"]:
				continue
			if not (merged["cells"] as Array).any(func(c: int) -> bool: return (other["cells"] as Array).has(c)):
				continue
			for cell in other["cells"]:
				if not merged["cells"].has(cell):
					merged["cells"].append(cell)
			merged["longest"] = maxi(merged["longest"], other["longest"])
			groups.remove_at(i)
		groups.append(merged)
	return groups


## Points for a matched group at chain step [param chain].
func group_points(group: Dictionary, chain: int) -> int:
	var count: int = (group["cells"] as Array).size()
	var base := count * points + maxi(count - 3, 0) * long_bonus
	return int(round(float(base) * (1.0 + cascade_bonus * float(maxi(chain - 1, 0)))))


## Drops pieces into gaps and fills the top.
func collapse() -> void:
	for x in range(width):
		var bottom := height - 1
		while bottom >= 0:
			if at(x, bottom) == WALL:
				bottom -= 1
				continue
			var top := bottom
			while top - 1 >= 0 and at(x, top - 1) != WALL:
				top -= 1
			var write := bottom
			for y in range(bottom, top - 1, -1):
				var v := at(x, y)
				if v != EMPTY:
					cells[index_of(x, y)] = EMPTY
					cells[index_of(x, write)] = v
					write -= 1
			for y in range(write, top - 1, -1):
				cells[index_of(x, y)] = rng.randi_range(0, colors - 1)
			bottom = top - 1


## Clears matches and collapses until the board is still. Returns the points.
func resolve() -> Array:
	var steps := []
	var chain := 0
	while chain < MAX_CHAIN:
		var groups := find_matches()
		if groups.is_empty():
			break
		chain += 1
		var cleared := []
		var gained := 0
		for group in groups:
			gained += group_points(group, chain)
			cleared.append_array(group["cells"])
		for cell in cleared:
			cells[cell] = EMPTY
		var holes := cells.duplicate()
		collapse()
		score += gained
		steps.append({"chain": chain, "cleared": cleared, "points": gained, "holes": holes, "cells": cells.duplicate()})
	best_chain = maxi(best_chain, chain)
	return steps


## True when two cells touch.
func adjacent(a: int, b: int) -> bool:
	if a < 0 or b < 0 or a >= cells.size() or b >= cells.size():
		return false
	return absi(a % width - b % width) + absi(a / width - b / width) == 1


## True when two cells may be swapped.
func can_swap(a: int, b: int) -> bool:
	return adjacent(a, b) and int(cells[a]) >= 0 and int(cells[b]) >= 0


func _exchange(a: int, b: int) -> void:
	var held: int = cells[a]
	cells[a] = cells[b]
	cells[b] = held


## True when swapping the two cells makes a match.
func swap_matches(a: int, b: int) -> bool:
	if not can_swap(a, b):
		return false
	_exchange(a, b)
	var good := not find_matches().is_empty()
	_exchange(a, b)
	return good


## Swaps two cells and resolves the board. Returns the result.
func swap(a: int, b: int) -> Dictionary:
	if finished() or not swap_matches(a, b):
		return {"ok": false, "steps": [], "points": 0}
	var before := score
	_exchange(a, b)
	var steps := resolve()
	moves_left -= 1
	if not finished() and not has_move():
		shuffle()
	return {"ok": true, "steps": steps, "points": score - before}


## A swap that makes a match, or an empty Array.
func hint() -> Array:
	for y in range(height):
		for x in range(width):
			var a := index_of(x, y)
			if x + 1 < width and swap_matches(a, a + 1):
				return [a, a + 1]
			if y + 1 < height and swap_matches(a, a + width):
				return [a, a + width]
	return []


## True when any swap makes a match.
func has_move() -> bool:
	return not hint().is_empty()


## Shuffles the pieces until a move exists.
func shuffle() -> bool:
	var places := []
	var pieces := []
	for i in range(cells.size()):
		if int(cells[i]) >= 0:
			places.append(i)
			pieces.append(cells[i])
	for attempt in range(200):
		for i in range(pieces.size() - 1, 0, -1):
			var j := rng.randi_range(0, i)
			var held: int = pieces[i]
			pieces[i] = pieces[j]
			pieces[j] = held
		for i in range(places.size()):
			cells[places[i]] = pieces[i]
		if find_matches().is_empty() and has_move():
			return true
	for attempt in range(200):
		for place in places:
			cells[place] = EMPTY
		fill_without_matches()
		if has_move():
			return true
	return false


## True when the goal is reached or no moves are left.
func finished() -> bool:
	return (target > 0 and score >= target) or moves_left <= 0


## "won", "lost", "stuck" (no move left) or "playing".
func state() -> String:
	if target > 0 and score >= target:
		return "won"
	if moves_left <= 0:
		return "won" if target <= 0 else "lost"
	if not has_move():
		return "stuck"
	return "playing"
