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


func _save() -> Node:
	return get_node_or_null("/root/KilnSave")


func _ui() -> Node:
	return get_node_or_null("/root/KilnUI")


func _hub() -> Node:
	return get_node_or_null("/root/KilnHub")


func _maps() -> Node:
	return get_node_or_null("/root/KilnMaps")


func _vn() -> Node:
	return get_node_or_null("/root/KilnVN")


func _fast() -> bool:
	var u := _ui()
	return u != null and u.test_mode


# ---- values and conditions ---------------------------------------------------
## Resolves a value that may point at the game state: {"var": name}, {"switch": name}, {"item": id} or {"rand": [min, max]}. Plain values come back unchanged.
func value_of(v: Variant) -> Variant:
	if v is Dictionary:
		if v.has("var"):
			return _save().get_var(str(v["var"]), 0)
		if v.has("switch"):
			return _save().get_switch(str(v["switch"]))
		if v.has("item"):
			return _save().item_count(str(v["item"]))
		if v.has("rand"):
			var r: Array = v["rand"]
			if r[0] is int and r[1] is int:
				return randi_range(r[0], r[1])
			return randf_range(float(r[0]), float(r[1]))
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
			return s.item_count(str(it[0])) >= int(it[1])
		return s.item_count(str(it)) >= 1
	if cond.has("moment"):
		var h := _hub()
		return h != null and h.is_unlocked(str(cond["moment"]))
	if cond.has("flag"):
		return bool(s.get_flag(str(cond["flag"])))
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


## Runs a list of commands one after the other and waits for them. Emits event_started and event_finished.
func run(commands: Array, event_name: String = "event") -> void:
	_depth += 1
	running = true
	event_started.emit(event_name)
	await _exec(commands)
	_depth -= 1
	if _depth <= 0:
		_depth = 0
		running = false
	event_finished.emit(event_name)


func _exec(cmds: Array) -> int:
	var s := _save()
	var ui := _ui()
	var i := 0
	var guard := 0
	while i < cmds.size():
		guard += 1
		if guard > 200000:
			push_warning("KilnEvents: command list ran too long, stopped")
			return 2
		var c = cmds[i]
		i += 1
		if not (c is Dictionary):
			continue
		var code := 0
		match str(c.get("c", "")):
			"text":
				if ui != null:
					var opts := {}
					var hub := _hub()
					if hub != null and c.get("who", "") != "":
						var ch: Dictionary = hub.character(str(c["who"]))
						if not ch.is_empty():
							if ch.has("color"):
								opts["color"] = Color.html(str(ch["color"]))
							var tex: Texture2D = hub.portrait(str(c["who"]), str(c.get("face", "default")))
							if tex != null:
								opts["portrait"] = tex
					var who := str(c.get("who", ""))
					if hub != null and who != "" and not hub.character(who).is_empty():
						who = str(hub.character(who).get("name", who))
					var i18n := get_node_or_null("/root/KilnI18n")
					var vn := _vn()
					if vn != null:
						vn.speaker = str(c.get("who", ""))
						var v: String = vn.consume_voice()
						if v != "":
							opts["voice"] = v
					var body := str(c.get("text", ""))
					var shown: String = i18n.t(body) if i18n != null else body
					var templates := get_node_or_null("/root/KilnText")
					var speaker_id := str(c.get("who", ""))
					if hub != null and speaker_id != "":
						var entry: Dictionary = hub.character(speaker_id)
						for key in ["blip", "blip_pitch"]:
							if entry.has(key):
								opts[key] = entry[key]
						if entry.has("text_speed"):
							opts["speed"] = float(entry["text_speed"])
					if c.has("speed"):
						opts["speed"] = float(c["speed"])
					var shown_who := who
					opts["retranslate"] = func() -> Array: return [shown_who, _shown(body)]
					opts["id"] = speaker_id + "|" + body
					await ui.say(who, templates.render(shown) if templates != null else shown, opts)
			"choice":
				var options: Array = c.get("options", [])
				var labels := []
				var shown := []
				var sources := []
				for o in options:
					if check(o.get("cond")):
						var ot := str(o.get("text", ""))
						var i18n2 := get_node_or_null("/root/KilnI18n")
						var label: String = i18n2.t(ot) if i18n2 != null else ot
						var templates2 := get_node_or_null("/root/KilnText")
						labels.append(templates2.render(label) if templates2 != null else label)
						sources.append(ot)
						shown.append(o)
				var pick := 0
				if ui != null:
					var again := func() -> Array: return sources.map(func(line: String) -> String: return _shown(line))
					pick = await ui.choose(labels, str(c.get("prompt", "")), float(c.get("timeout", 0.0)), int(c.get("default", 0)), again)
				if pick >= 0 and pick < shown.size():
					code = await _exec(shown[pick].get("commands", []))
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
					code = await _exec(c.get("then", []))
				else:
					code = await _exec(c.get("else", []))
			"loop":
				var rounds := 0
				while rounds < 100000:
					rounds += 1
					var r: int = await _exec(c.get("commands", []))
					if r == 1:
						break
					if r == 2:
						code = 2
						break
					await get_tree().process_frame
			"break_loop":
				return 1
			"jump":
				_jump_name = str(c.get("name", ""))
				code = 3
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
				var mp := get_node_or_null("KilnMusic")
				if mp != null:
					mp.queue_free()
			"give_item":
				s.add_item(str(c.get("item", "")), int(c.get("count", 1)))
			"take_item":
				s.take_item(str(c.get("item", "")), int(c.get("count", 1)))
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
				var h := _hub()
				if h != null:
					if c.has("track"):
						h.unlock_track(str(c["track"]))
					else:
						h.unlock(str(c.get("moment", "")))
			"moment":
				var h2 := _hub()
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
				return 2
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
		if code == 3:
			var found := false
			for j in range(cmds.size()):
				if cmds[j] is Dictionary and cmds[j].get("c", "") == "label" and cmds[j].get("name", "") == _jump_name:
					i = j + 1
					found = true
					break
			if found:
				code = 0
		if code != 0:
			return code
	return 0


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
		s.loaded.connect(func(_slot: int) -> void:
			_due_timers.clear()
			screen().restore())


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


func _run_background(id: String, commands: Array) -> void:
	_busy_background[id] = true
	await _exec(commands)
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
	var answer: Variant = e.execute([s.data["vars"], s.data["switches"], s.data["items"]], self)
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
		var old := get_node_or_null("KilnMusic")
		if old != null:
			old.queue_free()
		p.name = "KilnMusic"
		if "loop" in stream:
			stream.loop = true
	else:
		p.finished.connect(p.queue_free)
	add_child(p)
	p.play()


func _has_var(key: String) -> bool:
	return _save().data["vars"].has(key)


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
	var i18n := get_node_or_null("/root/KilnI18n")
	var out: String = i18n.t(text) if i18n != null else text
	var templates := get_node_or_null("/root/KilnText")
	return templates.render(out) if templates != null else out


func _dialogue(c: Dictionary) -> void:
	var path := "res://addons/kiln_dialogue/kiln_dialogue_runner.gd"
	if not ResourceLoader.exists(path):
		push_warning("KilnEvents: the Kiln Dialogue add-on is not in this project (export it from the Story module)")
		return
	var ui := _ui()
	var runner: Node = load(path).new()
	runner.set("dialogue_file", str(c.get("file", "")))
	add_child(runner)
	var done := [false]
	runner.line_shown.connect(func(speaker: Dictionary, text: String, _expression: String, portrait: Texture2D, _tags: Dictionary) -> void:
		if ui != null:
			var line_opts := {"id": str(speaker.get("id", speaker.get("name", ""))) + "|" + text}
			if portrait != null:
				line_opts["portrait"] = portrait
			await ui.say(_shown(str(speaker.get("name", ""))), _shown(text), line_opts)
		runner.advance())
	runner.choices_shown.connect(func(options: Array) -> void:
		var names := []
		for o in options:
			names.append(_shown(str(o.get("text", o.get("label", "")))))
		var idx := 0
		if ui != null:
			idx = await ui.choose(names)
		runner.choose(idx))
	var shared: bool = bool(c.get("share_vars", true))
	if shared:
		for key in runner.variables.keys():
			if _has_var(str(key)):
				runner.set_variable(str(key), _save().get_var(str(key)))
		runner.variable_changed.connect(func(var_name: String, value: Variant) -> void: _save().set_var(var_name, value))
	var story_file := str(c.get("file", ""))
	if runner.has_signal("node_entered"):
		runner.node_entered.connect(func(graph_id: String, node_id: String) -> void: _note_story(story_file, graph_id, node_id))
	runner.dialogue_finished.connect(func() -> void: done[0] = true)
	runner.start(str(c.get("graph", "")))
	var guard := 0
	while not done[0] and guard < 1000000:
		guard += 1
		await get_tree().process_frame
	runner.queue_free()
