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

var running := false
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
					await ui.say(who, templates.render(shown) if templates != null else shown, opts)
			"choice":
				var options: Array = c.get("options", [])
				var labels := []
				var shown := []
				for o in options:
					if check(o.get("cond")):
						var ot := str(o.get("text", ""))
						var i18n2 := get_node_or_null("/root/KilnI18n")
						var label: String = i18n2.t(ot) if i18n2 != null else ot
						var templates2 := get_node_or_null("/root/KilnText")
						labels.append(templates2.render(label) if templates2 != null else label)
						shown.append(o)
				var pick := 0
				if ui != null:
					pick = await ui.choose(labels, str(c.get("prompt", "")), float(c.get("timeout", 0.0)), int(c.get("default", 0)))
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


func _has_var(name: String) -> bool:
	return _save().data["vars"].has(name)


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
			await ui.say(_shown(str(speaker.get("name", ""))), _shown(text), {"portrait": portrait} if portrait != null else {})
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
	runner.dialogue_finished.connect(func() -> void: done[0] = true)
	runner.start(str(c.get("graph", "")))
	var guard := 0
	while not done[0] and guard < 1000000:
		guard += 1
		await get_tree().process_frame
	runner.queue_free()
