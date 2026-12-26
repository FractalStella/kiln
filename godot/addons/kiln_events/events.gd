extends Node
## Kiln Kit: event interpreter (RPG-Maker style command lists, also used for visual-novel scenes).
## Autoload name: KilnEvents. Event files are JSON edited in Kiln (Hub > Events).

signal event_started(event_name: String)
signal event_finished(event_name: String)
signal custom(signal_name: String, args: Array)

# Commands added by plugins: KilnEvents.register_command("shop", func(c: Dictionary) -> void: await open_shop(c))
var commands := {}


## Adds an event command that plugins and games can provide. The handler gets the command's Dictionary and may be a coroutine.
func register_command(command_name: String, handler: Callable) -> void:
	commands[command_name] = handler


## Removes a command added with register_command.
func unregister_command(command_name: String) -> void:
	commands.erase(command_name)

const SCREEN_SCRIPT := "res://addons/kiln_events/screen.gd"
const TIMERS := "kiln_timers"
const BACKGROUND := "kiln_background"

signal timer_finished(id: String)

var running := false
var _screen_node: Node = null
var _busy_background := {}
var _due_timers: Array = []
var _depth := 0
var _jump_name := ""
# Goes up when a slot is loaded. A command list belongs to the game it began in and stops once that game is gone.
var _game := 0


func _inventory_count(id: String) -> int:
	var inventory := get_node_or_null("/root/KilnInventory")
	return inventory.count(id) if inventory != null else 0


func _save() -> Node:
	return get_node_or_null("/root/KilnSave")


func _ui() -> Node:
	return get_node_or_null("/root/KilnNarration")


# The characters, kept by the Narration package (KilnNarration.cast).
func _cast() -> KilnCast:
	var narration := get_node_or_null("/root/KilnNarration")
	return narration.cast if narration != null else null


func _maps() -> Node:
	return get_node_or_null("/root/KilnMaps")


func _vn() -> Node:
	return get_node_or_null("/root/KilnVN")


func _fast() -> bool:
	var u := _ui()
	return u != null and u.test_mode


# ---- values and conditions ---------------------------------------------------
## Resolves a value that may point at the game state: {"var": name}, {"switch": name}, {"item": id} or {"rand": [min, max]} (a whole number when both ends are whole). Plain values come back unchanged.
func value_of(v: Variant) -> Variant:
	if v is Dictionary:
		if v.has("var"):
			return _save().get_var(str(v["var"]), 0)
		if v.has("switch"):
			return _save().get_switch(str(v["switch"]))
		if v.has("item"):
			return _inventory_count(str(v["item"]))
		if v.has("rand"):
			var low := float(v["rand"][0])
			var high := float(v["rand"][1])
			# By value, not by type: every number from an event file is a float.
			if low == floorf(low) and high == floorf(high):
				return randi_range(int(low), int(high))
			return randf_range(low, high)
	return v


func _compare(a: Variant, op: String, b: Variant) -> bool:
	match op:
		"==", "=":
			return a == b
		"!=":
			return a != b
		">":
			return a > b
		">=":
			return a >= b
		"<":
			return a < b
		"<=":
			return a <= b
	return false


## Evaluates an event condition: all / any / not, switch, var [name, op, value], item, moment and flag. An empty condition is true.
func check(cond: Variant) -> bool:
	if cond == null:
		return true
	var s := _save()
	if cond is Array:
		for c in cond:
			if not check(c):
				return false
		return true
	if not (cond is Dictionary):
		return bool(cond)
	if cond.has("all"):
		return check(cond["all"])
	if cond.has("any"):
		for c in cond["any"]:
			if check(c):
				return true
		return false
	if cond.has("not"):
		return not check(cond["not"])
	if cond.has("switch"):
		var sw = cond["switch"]
		if sw is Array:
			return s.get_switch(str(sw[0])) == bool(sw[1])
		return s.get_switch(str(sw))
	if cond.has("var"):
		var v: Array = cond["var"]
		return _compare(s.get_var(str(v[0]), 0), str(v[1]), value_of(v[2]))
	if cond.has("item"):
		var it = cond["item"]
		if it is Array:
			return _inventory_count(str(it[0])) >= int(it[1])
		return _inventory_count(str(it)) >= 1
	if cond.has("moment"):
		var g := get_node_or_null("/root/KilnGallery")
		return g != null and g.is_unlocked(str(cond["moment"]))
	if cond.has("flag"):
		return true if s.get_flag(str(cond["flag"])) else false
	return true


# ---- running -----------------------------------------------------------------
## Runs an event JSON file: a list of commands, or pages where the last page whose conditions hold is used.
func run_file(path: String) -> void:
	var parsed = JSON.parse_string(FileAccess.get_file_as_string(path))
	if parsed is Dictionary:
		if parsed.has("commands"):
			await run(parsed["commands"], path.get_file())
		elif parsed.has("pages") and parsed["pages"].size() > 0:
			var page: Dictionary = parsed["pages"][0]
			for p in parsed["pages"]:
				if check(p.get("conditions")):
					page = p
			await run(page.get("commands", []), path.get_file())
	elif parsed is Array:
		await run(parsed, path.get_file())
	else:
		push_warning("KilnEvents: cannot read " + path)


## Runs a list of commands one after the other and waits for them. Emits event_started and event_finished. Returns false
## when it was stopped because a slot was loaded.
func run(list: Array, event_name: String = "event") -> bool:
	var game := _game
	_depth += 1
	running = true
	event_started.emit(event_name)
	if await _exec(list, game) == JUMP:
		warn_no_label(event_name)
	if game == _game:
		_depth -= 1
		running = _depth > 0
	event_finished.emit(event_name)
	return game == _game


## Says that a jump found no label to go to, which ended [param event_name].
func warn_no_label(event_name: String) -> void:
	push_warning("KilnEvents: %s jumps to '%s', but there is no such label. It ends here" % [event_name, _jump_name])


# How a command list ends: at its last command, at break_loop, at "end" (or stopped), or with a jump to a label that is
# not in it, which the list around it then looks for.
enum {DONE, BREAK, END, JUMP}


# Runs [param cmds] for the game they began in ([member _game] by default) and tells how they ended.
func _exec(cmds: Array, game: int = _game) -> int:
	var s := _save()
	var ui := _ui()
	var i := 0
	var guard := 0
	while i < cmds.size():
		if game != _game:
			return END
		guard += 1
		if guard > 200000:
			push_warning("KilnEvents: command list ran too long, stopped")
			return END
		var c = cmds[i]
		i += 1
		if not (c is Dictionary):
			continue
		var code := DONE
		match str(c.get("c", "")):
			"text":
				if ui != null:
					var opts := {}
					var cast := _cast()
					var ch: KilnCharacter = cast.character(str(c.get("who", ""))) if cast != null else null
					if ch != null:
						opts["color"] = ch.color
						var tex: Texture2D = cast.portrait(ch.id, str(c.get("face", "default")))
						if tex != null:
							opts["portrait"] = tex
					var who := str(c.get("who", ""))
					if ch != null:
						who = ch.name if ch.name != "" else who
					var vn := _vn()
					if vn != null:
						vn.speaker = str(c.get("who", ""))
						var v: String = vn.consume_voice()
						if v != "":
							opts["voice"] = v
					var body := str(c.get("text", ""))
					var shown: String = tr(body)
					if ch != null:
						if ch.text_speed != 1.0:
							opts["speed"] = ch.text_speed
						if ch.blip != "":
							opts["blip"] = ch.blip
							opts["blip_pitch"] = ch.blip_pitch
					if c.has("speed"):
						opts["speed"] = float(c["speed"])
					var shown_who := who
					opts["retranslate"] = func() -> Array: return [shown_who, _shown(body)]
					opts["id"] = str(c.get("who", "")) + "|" + body
					# An event goes on in the next map.
					opts["teller"] = self
					await ui.say(who, shown, opts)
			"choice":
				var options: Array = c.get("options", [])
				var labels := []
				# The places in `options` of the ones shown.
				var shown := []
				var sources := []
				for at in options.size():
					if check(options[at].get("cond")):
						var ot := str(options[at].get("text", ""))
						labels.append(tr(ot))
						sources.append(ot)
						shown.append(at)
				var pick := 0
				if ui != null:
					var again := func() -> Array: return sources.map(func(line: String) -> String: return _shown(line))
					pick = await ui.choose(labels, str(c.get("prompt", "")), float(c.get("timeout", 0.0)), maxi(shown.find(int(c.get("default", 0))), 0), again, self)
				if pick >= 0 and pick < shown.size():
					code = await _exec(options[shown[pick]].get("commands", []), game)
			"set_switch":
				s.set_switch(str(c.get("name", "")), bool(c.get("value", true)))
			"toggle_switch":
				s.set_switch(str(c.get("name", "")), not s.get_switch(str(c.get("name", ""))))
			"set_var":
				var n := str(c.get("name", ""))
				var v = value_of(c.get("value", 0))
				var cur = s.get_var(n, 0)
				match str(c.get("op", "=")):
					"+=":
						cur += v
					"-=":
						cur -= v
					"*=":
						cur *= v
					"/=":
						cur = cur / v if v != 0 else cur
					_:
						cur = v
				s.set_var(n, cur)
			"if":
				if check(c.get("cond")):
					code = await _exec(c.get("then", []), game)
				else:
					code = await _exec(c.get("else", []), game)
			"loop":
				var rounds := 0
				while rounds < 100000 and game == _game:
					rounds += 1
					code = await _exec(c.get("commands", []), game)
					if code != DONE:
						break
					await get_tree().process_frame
				if code == BREAK:
					code = DONE
			"break_loop":
				return BREAK
			"jump":
				_jump_name = str(c.get("name", ""))
				code = JUMP
			"wait":
				if not _fast():
					await get_tree().create_timer(float(c.get("seconds", 1.0))).timeout
			"warp":
				var m := _maps()
				if m != null:
					await m.go(str(c.get("scene", "")), str(c.get("spawn", "start")), float(c.get("time", 0.3)))
			"fade":
				if ui != null:
					if str(c.get("to", "black")) == "clear":
						await ui.fade_in(float(c.get("time", 0.5)))
					else:
						await ui.fade(Color.html(str(c.get("to", "black"))) if str(c.get("to", "black")).begins_with("#") else Color.BLACK, float(c.get("time", 0.5)))
			"shake":
				if ui != null:
					ui.shake(float(c.get("strength", 8.0)), float(c.get("time", 0.4)))
			"play_sound":
				_play(str(c.get("path", "")), "SFX")
			"play_music":
				_play(str(c.get("path", "")), "Music", true)
			"stop_music":
				_stop_music()
			"give_item":
				var inv_give := get_node_or_null("/root/KilnInventory")
				if inv_give != null:
					inv_give.give(str(c.get("item", "")), int(c.get("count", 1)))
			"take_item":
				var inv_take := get_node_or_null("/root/KilnInventory")
				if inv_take != null:
					inv_take.take(str(c.get("item", "")), int(c.get("count", 1)))
			"set_property":
				var node := _find(str(c.get("node", "")))
				if node != null:
					node.set(str(c.get("prop", "")), str_to_var(str(c.get("value", "null"))))
			"call":
				var target := _find(str(c.get("node", "")))
				if target != null and target.has_method(str(c.get("method", ""))):
					var args = c.get("args", [])
					await target.callv(str(c.get("method", "")), args if args is Array else [])
			"dialogue":
				await _dialogue(c)
			"unlock":
				var h := get_node_or_null("/root/KilnGallery")
				if h != null:
					if c.has("track"):
						h.unlock_track(str(c["track"]))
					else:
						h.unlock(str(c.get("moment", "")))
			"moment":
				var h2 := get_node_or_null("/root/KilnGallery")
				if h2 != null:
					await h2.play_moment(str(c.get("id", "")))
			"save":
				if c.has("slot"):
					s.save_game(int(c["slot"]))
				else:
					s.autosave()
			"common":
				await run_file("res://events/common/%s.json" % str(c.get("name", "")))
			"emit":
				custom.emit(str(c.get("name", "")), c.get("args", []))
			"move_route":
				if bool(c.get("wait", true)):
					await move_route(c)
				else:
					move_route(c)
			"timer":
				await _timer_command(c)
			"background":
				_background_command(c)
			"tint", "weather", "picture", "screen_clear":
				await screen().run_command(c)
			"eval":
				var answer: Variant = evaluate(str(c.get("code", "")))
				if str(c.get("into", "")) != "" and answer != null:
					s.set_var(str(c["into"]), answer)
			"comment", "label":
				pass
			"end":
				return END
			_:
				var vn2 := _vn()
				var handled := false
				var wanted := str(c.get("c", ""))
				if commands.has(wanted):
					await commands[wanted].call(c)
					handled = true
				elif vn2 != null:
					handled = await vn2.run_command(c)
				if not handled:
					push_warning("KilnEvents: unknown command '%s'" % str(c.get("c", "")))
		if code == JUMP:
			var label := find_label(cmds)
			if label >= 0:
				i = label + 1
				code = DONE
		if code != DONE:
			return code
	return DONE


## The place in [param cmds] of the label the last jump goes to, or -1.
func find_label(cmds: Array) -> int:
	for at in cmds.size():
		if cmds[at] is Dictionary and str(cmds[at].get("c", "")) == "label" and str(cmds[at].get("name", "")) == _jump_name:
			return at
	return -1


## The KilnScreen node (tint, weather, pictures), or null.
func screen() -> Node:
	if _screen_node == null or not is_instance_valid(_screen_node):
		_screen_node = load(SCREEN_SCRIPT).new()
		_screen_node.name = "KilnScreen"
		add_child(_screen_node)
	return _screen_node


func _ready() -> void:
	var s := _save()
	if s != null:
		if s.has_signal("loading"):
			s.loading.connect(func(_slot: int) -> void: _stop_all())
		s.loaded.connect(func(_slot: int) -> void: _show_state())
		s.new_game.connect(_show_state)


# The timers that were due and what the screen shows follow the game state, which has just been replaced.
func _show_state() -> void:
	_due_timers.clear()
	screen().restore()


# Every command list stops at its next command: nothing of the game before may go on in the loaded one.
func _stop_all() -> void:
	_game += 1
	_depth = 0
	running = false
	_busy_background.clear()


func _process(delta: float) -> void:
	if not _fast():
		tick(delta)


## Advances timers and background events by [param delta] seconds.
func tick(delta: float) -> void:
	var s := _save()
	if s == null:
		return
	_tick_timers(s, delta)
	_tick_background(s, delta)
	if not running and not _due_timers.is_empty():
		var next: Array = _due_timers.pop_front()
		run(next, "timer")


func _store(key: String) -> Dictionary:
	var flags: Dictionary = _save().data["flags"]
	if not flags.has(key):
		flags[key] = {}
	return flags[key]


## Starts a countdown [param id]; [param on_end] commands run when it reaches zero.
func start_timer(id: String, seconds: float, on_end: Array = []) -> void:
	_store(TIMERS)[id] = {"left": maxf(seconds, 0.0), "commands": on_end.duplicate(true)}
	_save().set_var("timer." + id, int(ceil(seconds)))


## Stops the countdown [param id] without running its commands.
func stop_timer(id: String) -> void:
	_store(TIMERS).erase(id)
	_save().set_var("timer." + id, 0)


## Seconds left on the countdown [param id] (0 when none).
func timer_left(id: String) -> float:
	return float(_store(TIMERS).get(id, {}).get("left", 0.0))


func _tick_timers(s: Node, delta: float) -> void:
	if not s.data["flags"].has(TIMERS):
		return
	var timers: Dictionary = s.data["flags"][TIMERS]
	for id in timers.keys():
		var entry: Dictionary = timers[id]
		entry["left"] = float(entry["left"]) - delta
		s.set_var("timer." + str(id), int(ceil(maxf(float(entry["left"]), 0.0))))
		if float(entry["left"]) <= 0.0:
			timers.erase(id)
			if not (entry.get("commands", []) as Array).is_empty():
				_due_timers.append(entry["commands"])
			timer_finished.emit(str(id))


func _timer_command(c: Dictionary) -> void:
	var id := str(c.get("id", "timer"))
	match str(c.get("op", "start")):
		"stop":
			stop_timer(id)
		"wait":
			if _fast():
				stop_timer(id)
				return
			while _store(TIMERS).has(id):
				await get_tree().process_frame
		_:
			var on_end: Array = c.get("on_end", [])
			if on_end.is_empty() and str(c.get("common", "")) != "":
				on_end = [{"c": "common", "name": str(c["common"])}]
			start_timer(id, float(c.get("seconds", 10.0)), on_end)


## Runs [param commands] every [param every] seconds while [param cond] holds.
func start_background(id: String, every: float, commands: Array, cond: Variant = null) -> void:
	_store(BACKGROUND)[id] = {"every": maxf(every, 0.0), "wait": 0.0, "commands": commands.duplicate(true), "cond": cond}


## Stops the background event [param id].
func stop_background(id: String) -> void:
	_store(BACKGROUND).erase(id)


## True while the background event [param id] runs.
func has_background(id: String) -> bool:
	return _store(BACKGROUND).has(id)


func _background_command(c: Dictionary) -> void:
	var id := str(c.get("id", c.get("common", "background")))
	if str(c.get("op", "start")) == "stop":
		stop_background(id)
		return
	var list: Array = c.get("commands", [])
	if list.is_empty() and str(c.get("common", "")) != "":
		list = [{"c": "common", "name": str(c["common"])}]
	start_background(id, float(c.get("every", 1.0)), list, c.get("cond"))


func _tick_background(s: Node, delta: float) -> void:
	if not s.data["flags"].has(BACKGROUND):
		return
	var jobs: Dictionary = s.data["flags"][BACKGROUND]
	for id in jobs.keys():
		if not jobs.has(id) or _busy_background.has(id):
			continue
		var job: Dictionary = jobs[id]
		job["wait"] = float(job["wait"]) - delta
		if float(job["wait"]) > 0.0 or not check(job.get("cond")):
			continue
		job["wait"] = float(job["every"])
		_run_background(str(id), job["commands"])


func _run_background(id: String, list: Array) -> void:
	var game := _game
	_busy_background[id] = true
	if await _exec(list, game) == JUMP:
		warn_no_label("background event " + id)
	if game == _game:
		_busy_background.erase(id)


## Turns a route text such as "up 2, left 1" into steps of [param step_size] pixels.
func route_steps(route: String, step_size: float) -> Array:
	var out := []
	var dirs := {"up": Vector2(0, -1), "down": Vector2(0, 1), "left": Vector2(-1, 0), "right": Vector2(1, 0)}
	for part in route.replace("\n", ",").replace(";", ",").split(",", false):
		var words := part.strip_edges().to_lower().split(" ", false)
		if words.is_empty():
			continue
		var verb := str(words[0])
		var amount := float(words[1]) if words.size() > 1 and str(words[1]).is_valid_float() else 1.0
		if dirs.has(verb):
			out.append({"op": "by", "offset": dirs[verb] * amount * step_size, "face": verb})
		elif verb == "wait":
			out.append({"op": "wait", "seconds": amount})
		elif verb == "face" and words.size() > 1:
			out.append({"op": "face", "face": str(words[1])})
		elif (verb == "to" or verb == "by") and words.size() > 2:
			out.append({"op": verb, "offset": Vector2(float(words[1]), float(words[2]))})
		else:
			push_warning("KilnEvents: unknown move step '%s'" % part.strip_edges())
	return out


## Runs the move_route command: walks a character along a route.
func move_route(c: Dictionary) -> void:
	var node := _find(str(c.get("who", "")))
	if not (node is Node2D or node is Node3D):
		push_warning("KilnEvents: move_route needs a 2D or 3D node, got '%s'" % str(c.get("who", "")))
		return
	var flat := node is Node2D
	var speed := maxf(float(c.get("speed", 60.0 if flat else 2.0)), 0.001)
	var npc_mode: Variant = null
	if node.has_method("walk_path") and "mode" in node:
		npc_mode = node.mode
		node.mode = 0
	for step in route_steps(str(c.get("route", "")), float(c.get("step", 16.0 if flat else 1.0))):
		if not is_instance_valid(node):
			return
		if step.has("face") and node.has_method("face"):
			node.face(str(step["face"]))
		match str(step["op"]):
			"wait":
				if not _fast():
					await get_tree().create_timer(float(step["seconds"])).timeout
			"by", "to":
				var offset: Vector2 = step["offset"]
				var from: Variant = node.position
				var move: Variant = offset if flat else Vector3(offset.x, 0.0, offset.y)
				var target: Variant = move if str(step["op"]) == "to" else from + move
				if _fast():
					node.position = target
					continue
				while is_instance_valid(node) and node.position.distance_to(target) > 0.001:
					node.position = node.position.move_toward(target, speed * get_process_delta_time())
					await get_tree().process_frame
	if npc_mode != null and is_instance_valid(node):
		node.mode = npc_mode


## Runs a GDScript expression for the eval command and returns its value.
func evaluate(code: String) -> Variant:
	if code.strip_edges() == "":
		return null
	var s := _save()
	var e := Expression.new()
	if e.parse(code, PackedStringArray(["vars", "switches", "items"])) != OK:
		push_warning("KilnEvents: bad expression '%s': %s" % [code, e.get_error_text()])
		return null
	var inventory := get_node_or_null("/root/KilnInventory")
	var answer: Variant = e.execute([s.data["vars"], s.data["switches"], inventory.carried if inventory != null else {}], self)
	if e.has_execute_failed():
		push_warning("KilnEvents: expression failed '%s': %s" % [code, e.get_error_text()])
		return null
	return answer


func _find(path: String) -> Node:
	if path == "":
		return null
	var tree := get_tree()
	if path.begins_with("group:"):
		return tree.get_first_node_in_group(path.substr(6))
	if tree.current_scene != null:
		var n := tree.current_scene.get_node_or_null(path)
		if n != null:
			return n
	return get_node_or_null(path)


func _play(path: String, bus: String, loop: bool = false) -> void:
	if path == "" or not ResourceLoader.exists(path) or _fast():
		return
	var stream = load(path)
	if stream == null:
		return
	var p := AudioStreamPlayer.new()
	p.stream = stream
	p.bus = bus if AudioServer.get_bus_index(bus) >= 0 else "Master"
	if loop:
		_stop_music()
		p.name = "KilnMusic"
		if "loop" in stream:
			stream.loop = true
	else:
		p.finished.connect(p.queue_free)
	add_child(p)
	p.play()


func _stop_music() -> void:
	var old := get_node_or_null("KilnMusic")
	if old != null:
		# Out of the tree at once: the next track takes its name, which "stop music" and the battles look for.
		remove_child(old)
		old.queue_free()


const STORY_SEEN := "user://kiln_story_seen.json"
var _story_seen := {}


## Remembers which Story nodes a playthrough reached (debug builds only), so Kiln can show coverage.
func _note_story(file: String, graph_id: String, node_id: String) -> void:
	if not OS.is_debug_build() or file == "" or node_id == "":
		return
	if _story_seen.is_empty() and FileAccess.file_exists(STORY_SEEN):
		var parsed: Variant = JSON.parse_string(FileAccess.get_file_as_string(STORY_SEEN))
		if parsed is Dictionary:
			_story_seen = parsed
	var per_file: Dictionary = _story_seen.get(file, {})
	var seen: Array = per_file.get(graph_id, [])
	if node_id in seen:
		return
	seen.append(node_id)
	per_file[graph_id] = seen
	_story_seen[file] = per_file
	var f := FileAccess.open(STORY_SEEN, FileAccess.WRITE)
	if f != null:
		f.store_string(JSON.stringify(_story_seen))


func _shown(text: String) -> String:
	return tr(text)


func _dialogue(c: Dictionary) -> void:
	var path := "res://addons/kiln_dialogue/kiln_dialogue_box.gd"
	if not ResourceLoader.exists(path):
		push_warning("KilnEvents: the Kiln Dialogue add-on is not in this project (export it from the Story module)")
		return
	# KilnDialogueBox plays the conversation through KilnNarration, the same text box as the say command.
	var box: Node = load(path).new()
	box.autostart = false
	box.share_variables = bool(c.get("share_vars", false))
	add_child(box)
	var story_file := str(c.get("file", ""))
	if box.dialogue.has_signal("node_entered"):
		box.dialogue.node_entered.connect(func(graph_id: String, node_id: String) -> void: _note_story(story_file, graph_id, node_id))
	box.play(story_file, str(c.get("graph", "")))
	if box.is_running:
		# A Dialogue package from before `stopped` has only `finished`.
		await (box.stopped if box.has_signal("stopped") else box.finished)
	box.queue_free()
