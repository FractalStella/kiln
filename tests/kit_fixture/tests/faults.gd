extends Node
# Faults found by the audit of 25 December 2026, one check for each (run by runner.gd, last).
var t: Node
var S: Node
var E: Node
var U: Node
var INV: Node


func ok(name: String, cond: bool) -> void:
	t.ok(name, cond)


func frames(count: int) -> void:
	for i in count:
		await get_tree().process_frame


func seconds(time: float) -> void:
	await get_tree().create_timer(time).timeout


func run(runner: Node) -> void:
	t = runner
	S = get_node("/root/KilnSave")
	E = get_node("/root/KilnEvents")
	U = get_node("/root/KilnNarration")
	INV = get_node("/root/KilnInventory")
	S.reset_data()
	await _events()
	await _loading_a_slot()
	_shared_saves()
	await _saves_in_a_conversation()
	await _narration()
	await _dialogue()
	await _systems()
	await _cutscene()
	await _scene_player()
	await _maps()
	await _screens()


func _events() -> void:
	U.test_mode = false
	for name in ["one", "two"]:
		var tone := AudioStreamWAV.new()
		tone.data = PackedByteArray([0, 0, 0, 0])
		ResourceSaver.save(tone, "user://%s.tres" % name)
	E._play("user://one.tres", "Music", true)
	E._play("user://two.tres", "Music", true)
	var music := E.get_children().filter(func(n: Node) -> bool: return n is AudioStreamPlayer)
	ok("a new track takes the place of the old one", music.size() == 1 and music[0].name == "KilnMusic" and music[0].stream.resource_path == "user://two.tres")
	E._stop_music()
	ok("stop music stops the track that plays", E.get_node_or_null("KilnMusic") == null)
	U.test_mode = true
	await E.run([{"c": "loop", "commands": [{"c": "jump", "name": "out"}]}, {"c": "set_var", "name": "wrong", "value": 1}, {"c": "label", "name": "out"}, {"c": "set_var", "name": "left_loop", "value": 1}])
	ok("a jump leaves a loop", S.get_var("left_loop") == 1 and S.get_var("wrong") == 0)
	await E.run([{"c": "loop", "commands": [{"c": "jump", "name": "nowhere"}]}, {"c": "set_var", "name": "wrong", "value": 1}])
	ok("a jump to a label that is not there ends the event", S.get_var("wrong") == 0 and not E.running)
	var rolls: Array = JSON.parse_string("[{\"rand\": [1, 6]}, {\"rand\": [0.5, 0.75]}]")
	var whole := true
	for i in 30:
		var die: Variant = E.value_of(rolls[0])
		whole = whole and die is int and die >= 1 and die <= 6
	var part: Variant = E.value_of(rolls[1])
	ok("a die from an event file gives whole numbers", whole and part is float and part >= 0.5 and part <= 0.75)
	U.test_mode = false
	await E.run([{"c": "choice", "options": [{"text": "A", "cond": {"switch": "never"}}]}, {"c": "set_var", "name": "went_on", "value": 1}])
	ok("a choice without any option goes on", S.get_var("went_on") == 1)
	await E.run([{"c": "choice", "timeout": 0.05, "default": 2, "options": [{"text": "A", "cond": {"switch": "never"}}, {"text": "B", "commands": [{"c": "set_var", "name": "took", "value": "B"}]}, {"text": "C", "commands": [{"c": "set_var", "name": "took", "value": "C"}]}]}])
	ok("the default choice is the one meant when others are hidden", S.get_var("took") == "C")
	S.set_flag("note", "some text")
	ok("a flag that holds a text counts as set", E.check({"flag": "note"}) and not E.check({"flag": "no_note"}))
	E._due_timers.append([{"c": "set_var", "name": "late", "value": 1}])
	E.screen().tint("#ff0000", 0.0)
	S.reset_data()
	await frames(2)
	ok("a new game clears timers and the screen", S.get_var("late") == 0 and E._due_timers.is_empty() and str(E.screen()._state().get("tint", "")) == "")


func _loading_a_slot() -> void:
	U.test_mode = false
	S.set_var("x", 1)
	S.save_game(5)
	var ended := []
	var story := [{"c": "text", "who": "", "text": "Waiting"}, {"c": "set_var", "name": "x", "value": 2}]
	(func() -> void: ended.append(await E.run(story))).call()
	await frames(2)
	var waited: bool = U._box.visible and E.running
	S.load_game(5)
	await frames(3)
	ok("loading a slot stops the event that runs", waited and ended == [false] and S.get_var("x") == 1 and not U._box.visible and not E.running)
	(func() -> void: ended.append(await E.run([{"c": "choice", "options": [{"text": "A", "commands": story}]}, story[1]]))).call()
	await frames(2)
	S.load_game(5)
	await frames(3)
	ok("loading a slot stops a choice", ended.size() == 2 and S.get_var("x") == 1 and not U._choices.visible)
	var after := []
	var resume := func(_slot: int) -> void: after.append(await U.choose(["Yes", "No"]))
	S.loaded.connect(resume)
	(func() -> void: ended.append(await E.run(story))).call()
	await frames(2)
	S.load_game(5)
	await frames(3)
	var kept: bool = after.is_empty() and U._choices.visible
	U.choice_made.emit(1)
	await frames(2)
	S.loaded.disconnect(resume)
	ok("what the loaded game asks right away stays open", kept and after == [1])
	U.advanced.emit()
	await frames(2)
	ok("and the event of the game before ends", ended.size() == 3 and S.get_var("x") == 1)
	(func() -> void: ended.append(await E.run([{"c": "wait", "seconds": 0.1}, story[1]]))).call()
	S.load_game(5)
	ok("nothing runs right after a load", not E.running)
	await seconds(0.2)
	ok("a stopped event does not touch the loaded game", ended.size() == 4 and S.get_var("x") == 1)
	var stage = get_node("/root/KilnVN")
	U.test_mode = true
	stage.set_background("res://none.png", 0.0)
	stage.show_character("mira", "happy", "left", 0.0)
	S.save_game(5)
	S.reset_data()
	ok("a new game empties the stage", stage.chars.is_empty() and stage.bg_path == "")
	S.load_game(5)
	await frames(2)
	ok("a slot brings its stage back", stage.bg_path == "res://none.png" and stage.chars["mira"]["face"] == "happy")
	stage.restore_state({})
	S.delete_slot(5)
	S.set_setting("language", "", false)
	var own := TranslationServer.get_locale()
	S.set_setting("language", "es", false)
	S.set_setting("language", "", false)
	ok("no language goes back to the system's", TranslationServer.get_locale() == own)


func _narration() -> void:
	U.test_mode = false
	var picks := []
	(func() -> void:
		picks.append(await U.choose(["A", "B"], "", 0.1, 1))
		picks.append(await U.choose(["C", "D"], "", 0.0, 1))).call()
	U.choice_made.emit(0)
	await seconds(0.25)
	ok("the timer of one choice leaves the next alone", picks == [0])
	U.choice_made.emit(0)
	U.set_nvl(true)
	U.seen.clear()
	U.say("", "On the page", {"id": "page"})
	await frames(2)
	ok("the page is under the choices and lets clicks through", U._nvl_panel.get_parent() == U._root and U._nvl_panel.get_index() < U._choices.get_index() and U._nvl_panel.mouse_filter == Control.MOUSE_FILTER_IGNORE and U._nvl_label.mouse_filter == Control.MOUSE_FILTER_IGNORE)
	U._advance()
	ok("a line read on the page counts as read", U.seen.has("line:page"))
	U.set_nvl(false)
	U.say("", "Wait for me")
	await frames(1)
	U._finish_typing()
	U.auto_mode = true
	U.open_backlog()
	S.set_setting("auto_delay", 0.05, false)
	await seconds(0.15)
	var held: bool = U._waiting
	U._log_panel.find_child("Close", true, false).pressed.emit()
	var closed: bool = not U._screen_open()
	await seconds(0.15)
	ok("auto waits while the log is open, and a button closes it", held and closed and not U._waiting)
	U.auto_mode = false
	U.hide_box()
	U.toast("First", 0.1)
	await seconds(0.05)
	U.toast("Second", 0.2)
	await seconds(0.1)
	ok("the timer of one toast leaves the next alone", U._toast.visible and U._toast.text == "Second")
	var here := int(Time.get_time_zone_from_system()["bias"]) * 60
	ok("save slots show the player's own time", U._saved_at(86400) == Time.get_datetime_string_from_unix_time(86400 + here, true).trim_suffix(":00"))
	TranslationServer.set_locale("es_MX")
	U.open_settings()
	var languages: OptionButton = U._settings_panel.find_child("language", true, false)
	ok("the language list shows the one that is played", languages == null or languages.get_item_text(languages.selected) == TranslationServer.get_locale_name("es"))
	U._settings_panel.free()
	TranslationServer.set_locale("en")
	await _narration_screens()
	await _stories_end_with_their_scene()
	U.test_mode = true


func _esc() -> void:
	var esc := InputEventAction.new()
	esc.action = "ui_cancel"
	esc.pressed = true
	Input.parse_input_event(esc)
	await frames(2)


func _saves_in_a_conversation() -> void:
	U.test_mode = false
	var box := KilnDialogueBox.new()
	box.autostart = false
	add_child(box)
	var lines := []
	box.dialogue.line_shown.connect(func(_who: Dictionary, text: String, _face: String, _portrait: Texture2D, _tags: Dictionary) -> void: lines.append(text))
	var ends := []
	(func() -> void:
		await box.play("res://talk.inkjson", "greet")
		ends.append("first")).call()
	var stops := [0]
	box.stopped.connect(func() -> void: stops[0] += 1)
	await frames(2)
	U.advanced.emit()
	await frames(2)
	var place: Dictionary = box.dialogue.save_state()
	var here: String = lines[-1]
	S.save_game(5)
	S.loaded.connect(func(_slot: int) -> void: ends.append("loaded"), CONNECT_ONE_SHOT)
	S.load_game(5)
	ok("a load closes the conversation without telling the game that it is over", not box.is_running and ends.is_empty() and stops[0] == 1)
	await frames(4)
	ok("nor once the save is in", ends == ["loaded"])
	lines.clear()
	(func() -> void:
		await box.play("res://talk.inkjson", "greet", place)
		ends.append("again")).call()
	await frames(2)
	ok("a conversation goes on where the save was", lines == [here] and box.is_running)
	U.advanced.emit()
	await frames(2)
	ok("one click is one line after a load", lines.size() <= 2)
	ok("only what waits for this conversation goes on after it", ends == ["loaded", "again"] and stops[0] == 2)
	await box.play("res://talk.inkjson", "greet", {"ink": "", "state": KilnDialogue.State.LINE})
	ok("a place that is gone ends at once", not box.is_running)
	ends.clear()
	for name in ["one", "two"]:
		(func() -> void:
			await box.play("res://talk.inkjson", "greet")
			ends.append(name)).call()
		await frames(1)
	for i in 12:
		U.advanced.emit()
		await frames(2)
	ok("a conversation that starts over another one ends both", ends.size() == 2)
	box.free()
	S.delete_slot(5)
	S.reset_data()
	await frames(2)
	U.test_mode = true


func _shared_saves() -> void:
	const NOTE := {"chapter": "One"}
	ok("autosave takes a note that can't change", S.autosave(NOTE) and S.read_slot(0)["meta"] == {"chapter": "One", "auto": true})
	S.delete_slot(0)
	S.reset_data()
	S.set_var("kept", {3: Vector2(1, 2), "said": "Object(GDScript; \"Resource(\" \\", "icon": load("res://kiln/cast.tres"), "own": Gradient.new(), "resource": Resource.new()})
	ok("a game keeps numbers, texts, its files and its objects", S.save_game(5) and S.read_slot(5)["data"]["vars"]["kept"][3] == Vector2(1, 2) and S.read_slot(5)["data"]["vars"]["kept"]["own"] is Gradient and S.read_slot(5)["data"]["vars"]["kept"]["resource"] is Resource and S.read_slot(5)["data"]["vars"]["kept"]["icon"] == load("res://kiln/cast.tres"))
	var evil: Array[String] = [
		'Object(GDScript,"script/source":"extends Node")',
		'Object ( GDScript,"script/source":"extends Node")',
		'Resource("user://evil.tres")',
		'Resource("res://../evil.tres")',
		'Resource("uid://nothing", "user://evil.tres")',
		'Array[Resource("uid://nothing","user://evil.gd")]([])',
		'Resource("res://.\\./evil.tres")',
		'Resource("res://\\u002e\\u002e/evil.tres")',
		'[; "\nObject(GDScript,"script/source":"extends Node")\n; "\n]',
	]
	for text in evil:
		var f := FileAccess.open(S.slot_file(5), FileAccess.WRITE)
		f.store_string('{"data": {}, "game_version": 1, "meta": %s}' % text)
		f.close()
		ok("a save that brings its own code is not read: " + text.left(24), S.read_slot(5).is_empty())
	S.delete_slot(5)
	S.reset_data()


func _narration_screens() -> void:
	var under := Button.new()
	add_child(under)
	under.grab_focus()
	var screen := get_viewport().get_visible_rect()
	U.open_slots("save", 12)
	await frames(3)
	var panel: Control = U._slot_panel._panel
	var close: Button = U._slot_panel.find_child("Close", true, false)
	ok("the save slots stand in the middle with Close on screen", screen.encloses(panel.get_global_rect()) and screen.encloses(close.get_global_rect()) and panel.get_global_rect().get_center().distance_to(screen.get_center()) < 2.0)
	ok("nothing shows through the save slots", (panel.get_theme_stylebox("panel") as StyleBoxFlat).bg_color.a == 1.0)
	await _esc()
	ok("Escape closes the save slots, and the keyboard is back where it was", not U._screen_open() and under.has_focus())
	U.open_settings()
	await frames(3)
	ok("the settings fit the screen", screen.encloses(U._settings_panel._panel.get_global_rect()))
	await _esc()
	ok("Escape closes the settings", not U._screen_open())
	under.free()
	S.autosave()
	var slots: KilnWindow = U.open_slots("load", 3)
	await frames(1)
	ok("the autosave can be loaded from the slots", slots.find_child("Slot0", true, false) != null)
	S.delete_slot(0)
	slots.free()
	var gallery := KilnGalleryView.new()
	add_child(gallery)
	await frames(2)
	ok("a gallery added from code fills the screen", gallery.size == screen.size)
	gallery.free()
	ok("every sign has a picture", KilnMatchThreeView.MARKS.all(func(mark: String) -> bool: return KilnSign.picture(mark).get_image().get_used_rect().has_area()))


func _stories_end_with_their_scene() -> void:
	var teller := Node.new()
	add_child(teller)
	var after := []
	(func() -> void:
		await U.say("Mira", "Listen", {"teller": teller})
		after.append(U._box.visible)).call()
	await frames(1)
	var shown: bool = U._box.visible
	U.open_backlog()
	teller.free()
	await frames(3)
	ok("a line ends with the scene that told it", shown and after == [false] and not U._box.visible and not U._menu.visible and not U._screen_open())
	U.backlog.append({"who": "", "text": "Of the game before"})
	S.reset_data()
	ok("a new game starts with an empty log", U.backlog.is_empty())
	S._paused_picture = null
	var given := Image.create_empty(8, 8, false, Image.FORMAT_RGBA8)
	S._paused_picture = given
	ok("a save made while paused shows the game, not the menu", S.take_picture() == given)
	get_tree().paused = true
	get_tree().paused = false
	ok("the picture of the pause ends with it", S._paused_picture == null)


func _dialogue() -> void:
	var talk := KilnDialogue.new()
	add_child(talk)
	var ends := [0]
	talk.dialogue_finished.connect(func() -> void: ends[0] += 1)
	var said := []
	talk.line_shown.connect(func(speaker: Dictionary, text: String, expression: String, _portrait: Texture2D, tags: Dictionary) -> void:
		said.append([speaker.get("name", ""), text, expression, tags.get("mood", "")]))
	var offered := [0]
	talk.choices_shown.connect(func(options: Array) -> void: offered[0] = options.size())
	ok("a compiled Ink story loads", talk.load_dialogue("res://talk.inkjson"))
	ok("its conversations are its knots", "greet" in talk.get_graph_names())
	talk.start("ask")
	ok("all options are there at first", offered[0] == 2)
	talk.choose(0)
	var kept: Dictionary = JSON.parse_string(JSON.stringify(talk.save_state()))
	talk.reset_variables()
	ends[0] = 0
	talk.load_state(kept)
	ok("an option taken once stays taken after a load", talk.state == KilnDialogue.State.CHOICE and offered[0] == 1)
	talk.load_state({"variables": {}, "state": 0})
	ok("loading a state without a conversation closes the open one", not talk.is_running() and ends[0] == 1)
	talk.start("empty")
	ok("a conversation without lines also finishes", ends[0] == 2)
	talk.auto_advance_waits = false
	talk.set_variable("who", "Bob")
	talk.start("greet")
	ok("a wait comes before its line", talk.state == KilnDialogue.State.WAIT and said.is_empty())
	talk.advance()
	ok("a line has its speaker, look and tags", said == [["Bob", "Hello [b]you[/b] there.", "happy", "glad"]])
	kept = talk.save_state()
	talk.advance()
	ok("the story changes its variables", talk.get_variable("who") == "Ann")
	talk.load_state(kept)
	var story: String = FileAccess.get_file_as_string("res://talk.inkjson")
	var renamed := KilnDialogue.new()
	add_child(renamed)
	renamed.load_story(story.replace("greet", "hello"))
	renamed.load_state(kept)
	ok("a save in a conversation that was renamed keeps its variables and plays nothing", not renamed.is_running() and renamed.get_variable("who") == "Bob")
	renamed.free()
	ok("a load shows the line of the save again", said.size() == 3 and said[2] == said[0] and talk.get_variable("who") == "Bob")
	talk.start("question")
	talk.advance()
	var asked: Array = said[-1]
	kept = JSON.parse_string(JSON.stringify(talk.save_state()))
	talk.choose(1)
	offered[0] = 0
	talk.load_state(kept)
	ok("a save at a choice comes back with its question", talk.state == KilnDialogue.State.LINE and said[-1] == asked and asked[1] == "Who goes there?")
	talk.advance()
	ok("and then with its answers", talk.state == KilnDialogue.State.CHOICE and offered[0] == 2)
	talk.start("ask")
	ok("a choice without a question does not get the one of another conversation", talk.state == KilnDialogue.State.CHOICE and talk.save_state()["line"].is_empty())
	talk.free()


func _systems() -> void:
	INV.items["slow"] = {"id": "slow", "name": "Slow", "use": [{"c": "wait", "seconds": 0.05}, {"c": "set_var", "name": "drunk", "op": "+=", "value": 1}]}
	U.test_mode = false
	INV.give("slow", 1)
	INV.use("slow")
	var again: bool = await INV.use("slow")
	await seconds(0.15)
	ok("one item cannot be used twice at once", not again and S.get_var("drunk") == 1 and INV.count("slow") == 0)
	U.test_mode = true
	var G = get_node("/root/KilnGacha")
	var before: Dictionary = G.data
	G.data = {"currencies": {}, "items": {}, "daily": [], "stamina": {"max": 10, "regen_seconds": 100}, "banners": [{"id": "plain", "cost": {"currency": "gems", "amount": 5}, "pool": {"5": ["a"], "4": ["b"], "3": ["c"]}}, {"id": "bare", "cost": {"currency": "gems", "amount": 5}, "pool": {"5": ["a"], "4": ["b"]}}]}
	G.set_state({"stamina": {"base": 5, "at": 1000.0}})
	G.spend_stamina(1, 1090.0)
	ok("spending stamina keeps what has grown already", G.stamina_now(1099.0) == 4 and G.stamina_now(1101.0) == 5)
	G.set_state({})
	G.spend_stamina(1, 1000.0)
	ok("a full bar starts growing when it is spent", G.stamina_now(1099.0) == 9 and G.stamina_now(1101.0) == 10)
	G.pity_state("plain")["since_top"] = 89
	var draws := RandomNumberGenerator.new()
	ok("the odds shown are the ones used", G.odds_table("plain")["next_top_chance"] == 1.0 and G.roll(G.banner("plain"), {"since_top": 89, "since_mid": 0, "lost_5050": false, "total": 0, "spark": 0}, draws)["rarity"] == "5")
	var only := {"pool": {"3": ["c"]}, "featured": {"5": ["a"]}, "rates": {"5": 0.5, "3": 0.5}}
	var got := {}
	for i in 60:
		got[G.roll(only, {"since_top": 0, "since_mid": 20, "lost_5050": false, "total": 0, "spark": 0}, draws)["item"]] = true
	ok("a banner with only featured top items, and without the middle rarity, never comes out empty", G.empty_rarities(only).is_empty() and got.keys().size() == 2 and not got.has(""))
	G.add_currency("gems", 5)
	ok("a pull that could come out empty is not paid", G.pull("bare").is_empty() and G.balance("gems") == 5 and G.last_error == "empty")
	G.data = before
	G.set_state({})
	var K = get_node("/root/KilnTime")
	var night := KilnScheduleEntry.new()
	night.days = PackedStringArray([str(K.weekdays[0])])
	night.from = "22:00"
	night.to = "06:00"
	night.map = "home"
	var plan := KilnSchedule.new()
	plan.entries.append(night)
	ok("the hours after midnight belong to the night before", K.where(plan, 1, 23 * 60).get("map") == "home" and K.where(plan, 2, 60).get("map") == "home" and K.where(plan, 1, 60).is_empty())
	K.set_time(1, 600)
	K.advance_to("24:00")
	ok("24:00 is midnight", K.day() == 2 and K.minute_of_day() == 0)
	var A = get_node("/root/KilnAchievements")
	var goals: Array = A.list
	var first := KilnGoal.new()
	first.id = "f_first"
	var all := KilnGoal.new()
	all.id = "f_all"
	all.needs = PackedStringArray(["f_first"])
	A.list = [first, all] as Array[KilnGoal]
	A.set_state({"done": {"f_first": true}})
	ok("a goal added later is earned when its needs already are", A.is_done("f_all"))
	A.list = goals
	A.reset()


func _cutscene() -> void:
	var C = get_node("/root/KilnCutscene")
	var tested: bool = C.test_mode
	var keys := [{"t": 0.0, "value": 1}, {"t": 2.0, "value": 5}]
	ok("a step track gets its last value", C.value_at(keys, 1.9, 0, "step") == 1 and C.value_at(keys, 2.0, 0, "step") == 5)
	var near := Camera2D.new()
	near.name = "FaultsNear"
	near.offset = Vector2(12, 3)
	get_tree().root.add_child(near)
	var first := Camera2D.new()
	get_tree().root.add_child(first)
	first.make_current()
	C.test_mode = true
	C.data = {"length": 3.0, "tracks": [
		{"type": "event", "keys": [{"t": 2.0, "commands": [{"c": "set_var", "name": "order", "value": "late"}]}]},
		{"type": "event", "keys": [{"t": 1.0, "commands": [{"c": "set_var", "name": "order", "value": "early"}]}]},
		{"type": "camera", "keys": [{"t": 1.5, "cut": "/root/FaultsNear"}]}]}
	C._last_time = 0.0
	C.playing = true
	C.skip()
	ok("skipping runs what was left in the order of time", S.get_var("order") == "late")
	ok("skipping cuts to the last camera", near.is_current())
	C._skipped = false
	C.shake(30.0, 0.08)
	await seconds(0.06)
	C.shake(30.0, 0.08)
	await seconds(0.3)
	ok("a shaken camera comes back to where it was", near.offset.distance_to(Vector2(12, 3)) < 0.01)
	C.test_mode = false
	C._play_audio("user://one.tres", "Music", false)
	C._play_audio("user://two.tres", "SFX", false)
	ok("a sound does not stop the music", C._music.stream.resource_path == "user://one.tres" and C._sounds.size() == 1)
	C.playing = true
	S.save_game(5)
	S.load_game(5)
	ok("loading a slot ends a cutscene", not C.playing and C._sounds.is_empty())
	S.delete_slot(5)
	C.test_mode = tested
	near.free()
	first.free()


func _scene_player() -> void:
	var stage := Node2D.new()
	add_child(stage)
	var own := Camera2D.new()
	var close := Camera2D.new()
	close.name = "Close"
	stage.add_child(own)
	stage.add_child(close)
	own.make_current()
	var zone := Area2D.new()
	zone.name = "Zone"
	stage.add_child(zone)
	var show := KilnScenePlayer.new()
	stage.add_child(show)
	var def := {"stages": [{"name": "A", "sfx": [{"t": 0.0, "path": "a"}], "variants": {"close": {"camera": "Close"}}}], "zones": [{"area": "Zone", "action": "next"}]}
	show.load_def(def)
	show.load_def(def)
	ok("loading a scene again links its zones once", zone.input_event.get_connections().size() == 1)
	var ends := [0]
	var sounds := [0]
	show.finished.connect(func() -> void: ends[0] += 1)
	show.sfx_requested.connect(func(_path: String) -> void: sounds[0] += 1)
	show.play_stage(0)
	show._process(0.5)
	show.set_variant("close")
	show._process(0.25)
	ok("a variant goes on where the stage is", is_equal_approx(show._stage_time, 0.75 * show._speed_now) and close.is_current() and sounds[0] == 1)
	show.set_variant("default")
	ok("the default variant has the scene's own camera", own.is_current())
	show.auto_advance_seconds = 0.1
	for i in 5:
		show._process(0.2)
	ok("the end of the scene is told once", ends[0] == 1)
	stage.free()


func _maps() -> void:
	var walker := KilnNPC.new()
	var body := CollisionShape2D.new()
	body.shape = CircleShape2D.new()
	walker.add_child(body)
	var wall := StaticBody2D.new()
	var side := CollisionShape2D.new()
	side.shape = RectangleShape2D.new()
	side.shape.size = Vector2(20, 400)
	wall.add_child(side)
	wall.position = Vector2(40, 0)
	add_child(wall)
	add_child(walker)
	walker.speed = 200.0
	walker.wait_time = 0.0
	walker.route = [Vector2(200, 0), Vector2(-60, 0)] as Array[Vector2]
	walker.mode = KilnNPC.Mode.ROUTE
	await seconds(1.3)
	ok("a route goes on when a wall is in the way", walker.global_position.x < 10.0)
	var spot := Marker2D.new()
	spot.name = "FaultsSpot"
	spot.add_to_group("kiln_spawn")
	add_child(spot)
	walker.walk_path([Vector2(-500, 0)] as Array[Vector2])
	var plan := KilnSchedule.new()
	var always := KilnScheduleEntry.new()
	always.map = "here"
	always.spawn = "FaultsSpot"
	plan.entries.append(always)
	walker.schedule = plan
	walker.schedule_map = "here"
	walker.apply_schedule()
	ok("a schedule change without a walk forgets the old path", walker.path.is_empty() and walker.mode != KilnNPC.Mode.FOLLOW_PATH and walker.global_position == spot.global_position)
	walker.free()
	wall.free()
	spot.free()
	var M = get_node("/root/KilnMaps")
	var Q = get_node("/root/KilnQuests")
	var quests: Dictionary = Q.quests
	Q.quests = {"f": {"title": "F", "map": "mapB", "marker": "door", "steps": []}}
	Q.start("f")
	M.current_map = "res://tests/start.tscn"
	get_tree().change_scene_to_file("res://tests/mapB.tscn")
	await frames(4)
	ok("quest marks follow a scene the game changed itself", get_tree().get_nodes_in_group("kiln_quest_marker").size() == 1)
	Q.quests = quests
	Q.set_state({})


func _screens() -> void:
	var B = get_node("/root/KilnBattle")
	var shown: bool = B.show_ui
	var auto: bool = B.auto
	B.show_ui = true
	B.auto = false
	U.test_mode = false
	(func() -> void: await B.run("slimes", ["hero"])).call()
	await frames(5)
	var focus := get_viewport().gui_get_focus_owner()
	ok("a fight starts with a button in focus", focus != null and focus.name == "Pick_Attack")
	if focus != null:
		focus.pressed.emit()
		await frames(2)
		focus = get_viewport().gui_get_focus_owner()
		ok("picking a target starts on the first one, not on Back", focus != null and str(focus.name).begins_with("Pick_Target"))
	S.save_game(5)
	var kept: Dictionary = B.get_state()
	B.party[0]["hp"] = 1
	S.load_game(5)
	await frames(3)
	ok("loading a slot ends the fight and keeps nothing of it", not B.active and B.view == null and str(B.get_state()) == str(kept))
	S.delete_slot(5)
	B.show_ui = shown
	B.auto = auto
	U.test_mode = true
	var world := Node3D.new()
	var view := Camera3D.new()
	view.rotation = Vector3(-0.4, 2.0, 0.0)
	world.add_child(view)
	add_child(world)
	view.make_current()
	var look = get_node("/root/KilnGallery").add_free_look(world)
	await frames(2)
	var drag := InputEventMouseMotion.new()
	drag.button_mask = MOUSE_BUTTON_MASK_LEFT
	drag.relative = Vector2(10, 0)
	look._unhandled_input(drag)
	ok("free look starts from the scene's own camera", look.cam3d.rotation.distance_to(Vector3(-0.4, 1.95, 0.0)) < 0.01)
	world.free()
