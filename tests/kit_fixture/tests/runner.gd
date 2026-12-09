extends Node
var fails := 0
func ok(name: String, cond: bool) -> void:
	print("KITTEST ", name, " ", "PASS" if cond else "FAIL")
	if not cond:
		fails += 1
func _ready() -> void:
	await get_tree().process_frame
	var S = get_node("/root/KilnSave")
	var E = get_node("/root/KilnEvents")
	var U = get_node("/root/KilnNarration")
	var H = get_node("/root/KilnHub")
	var M = get_node("/root/KilnMaps")
	U.test_mode = true
	# --- save
	S.reset_data()
	S.set_switch("a", true); S.set_var("gold", 7); S.add_item("key", 2); S.mark_seen("x")
	ok("save writes", S.save_game(3, {"chapter": 1}))
	S.set_var("gold", 99); S.set_switch("a", false)
	ok("load reads", S.load_game(3))
	ok("load restores vars", S.get_var("gold") == 7 and S.get_switch("a") and S.item_count("key") == 2 and S.was_seen("x"))
	var slots: Array = S.list_slots()
	ok("list slots", slots.size() >= 1 and slots[0]["meta"].get("chapter") == 1)
	S.game_version = 2
	S.register_migration(1, func(p: Dictionary) -> Dictionary:
		p["data"]["vars"]["migrated"] = true
		return p)
	S.load_game(3)
	ok("migration runs", S.get_var("migrated", false) == true)
	S.set_setting("text_speed", 12.0)
	S.load_settings()
	ok("settings persist", is_equal_approx(float(S.get_setting("text_speed")), 12.0))
	S.delete_slot(3)
	ok("delete slot", not S.has_slot(3))
	S.reset_data()
	# --- events
	E.run_file  # exists
	await E.run([{"c": "set_switch", "name": "door", "value": true}, {"c": "set_var", "name": "n", "op": "=", "value": 2}, {"c": "set_var", "name": "n", "op": "*=", "value": 5}, {"c": "give_item", "item": "key", "count": 3}, {"c": "take_item", "item": "key", "count": 1}], "t1")
	ok("switch var items", S.get_switch("door") and S.get_var("n") == 10 and S.item_count("key") == 2)
	await E.run([{"c": "if", "cond": {"var": ["n", ">=", 10]}, "then": [{"c": "set_var", "name": "r", "value": "big"}], "else": [{"c": "set_var", "name": "r", "value": "small"}]}], "t2")
	ok("if/else", S.get_var("r") == "big")
	await E.run([{"c": "set_var", "name": "i", "value": 0}, {"c": "loop", "commands": [{"c": "set_var", "name": "i", "op": "+=", "value": 1}, {"c": "if", "cond": {"var": ["i", ">=", 5]}, "then": [{"c": "break_loop"}]}]}], "t3")
	ok("loop and break", S.get_var("i") == 5)
	U.test_choice = 1
	await E.run([{"c": "choice", "prompt": "?", "options": [{"text": "A", "commands": [{"c": "set_var", "name": "pick", "value": "A"}]}, {"text": "B", "commands": [{"c": "set_var", "name": "pick", "value": "B"}]}]}], "t4")
	ok("choice branch", S.get_var("pick") == "B")
	await E.run([{"c": "set_var", "name": "j", "value": 0}, {"c": "label", "name": "top"}, {"c": "set_var", "name": "j", "op": "+=", "value": 1}, {"c": "if", "cond": {"var": ["j", "<", 3]}, "then": [{"c": "jump", "name": "top"}]}, {"c": "end"}, {"c": "set_var", "name": "j", "value": 100}], "t5")
	ok("label jump end", S.get_var("j") == 3)
	ok("conditions", E.check({"all": [{"switch": "door"}, {"any": [{"item": ["key", 2]}, {"switch": "nope"}]}, {"not": {"switch": "nope"}}]}) and not E.check({"var": ["n", "<", 3]}))
	await E.run([{"c": "common", "name": "intro"}, {"c": "unlock", "moment": "cg_a"}, {"c": "unlock", "moment": "cg_b"}], "t6")
	ok("common event", S.get_var("intro_runs") == 1 and U.backlog.size() >= 1 and U.backlog[-1]["who"] == "Mira")
	# --- hub
	ok("hub loads", H.moments.size() == 4 and H.cast.size() == 2)
	ok("tags hide moment", H.visible_ids() == ["cg_a", "cg_c"] and not H.is_visible("cg_b"))
	ok("tier hides higher tier moment", not H.is_visible("cg_t2") and H.tier_rank("tier2") == 2)
	ok("unlock + completion", H.is_unlocked("cg_a") and is_equal_approx(H.completion(), 0.5))
	ok("censor variant", H.variant_path("cg_b").ends_with("intro_censored.json") and H.variant_path("cg_a").ends_with("intro.json"))
	S.set_setting("filters", ["romance"])
	ok("player filter", H.visible_ids() == ["cg_c"])
	S.set_setting("filters", [])
	ok("character name", H.character_name("mira") == "Mira")
	# --- event node pages
	var ev := KilnEvent.new()
	ev.event_json = '{"pages": [{"trigger": "action", "commands": [{"c": "set_var", "name": "page", "value": 1}]}, {"trigger": "action", "conditions": {"switch": "door"}, "commands": [{"c": "set_var", "name": "page", "value": 2}]}]}'
	add_child(ev)
	await ev.run()
	ok("event node uses last matching page", S.get_var("page") == 2)
	# --- maps
	await M.go("res://tests/mapB.tscn", "door", 0.0)
	var pl := get_tree().get_first_node_in_group("kiln_player") as Node2D
	ok("map change places player", pl != null and pl.global_position.distance_to(Vector2(100, 50)) < 0.5)
	ok("current scene changed", get_tree().current_scene != null and get_tree().current_scene.name == "MapB")
	# --- i18n
	var I = get_node("/root/KilnI18n")
	ok("voice stays the same in the default language", I.voice_path("res://voice/hi.ogg") == "res://voice/hi.ogg")
	ok("i18n key matches sha256", I.key_of("hello") == "t_2cf24dba5fb0")
	ok("i18n default passthrough", I.t("Hello there") == "Hello there")
	I.set_language("es")
	ok("i18n translates", I.t("Hello there") == "Hola" and I.t("Yes") == "Sí" and I.t("Unknown line") == "Unknown line")
	await E.run([{"c": "text", "who": "", "text": "Hello there"}], "i18")
	ok("events text uses i18n", U.backlog[-1]["text"] == "Hola")
	I.set_language("en")
	# --- vn
	var V = get_node("/root/KilnVN")
	await E.run([{"c": "bg", "path": "res://none.png"}, {"c": "show", "who": "mira", "face": "happy", "pos": "left"}, {"c": "show", "who": "brom", "pos": "right"}, {"c": "move", "who": "brom", "pos": "center"}, {"c": "expression", "who": "mira", "face": "sad"}], "vn1")
	var st: Dictionary = V.state()
	ok("vn stage state", st["bg"] == "res://none.png" and st["chars"]["mira"]["face"] == "sad" and st["chars"]["brom"]["pos"] == "center")
	await E.run([{"c": "hide", "who": "brom"}, {"c": "voice", "path": "res://v.ogg"}, {"c": "text", "who": "mira", "text": "voiced"}], "vn2")
	ok("vn hide and voice history", not V.state()["chars"].has("brom") and U.backlog[-1]["voice"] == "res://v.ogg")
	S.reset_data(); V.clear_stage()
	var counter_path := "/root/KilnVN"
	await V.play([{"c": "set_var", "name": "n", "value": 0}, {"c": "text", "who": "", "text": "one"}, {"c": "set_var", "name": "n", "op": "+=", "value": 1}, {"c": "text", "who": "", "text": "two"}, {"c": "set_var", "name": "n", "op": "+=", "value": 10}, {"c": "call", "node": counter_path, "method": "rollback_once"}, {"c": "text", "who": "", "text": "three"}, {"c": "set_var", "name": "done", "value": true}])
	ok("vn rollback restores state and replays", S.get_var("n") == 11 and S.get_var("done") == true)
	await V.play([{"c": "set_var", "name": "q", "value": 1}, {"c": "label", "name": "x"}, {"c": "set_var", "name": "q", "op": "+=", "value": 1}, {"c": "if", "cond": {"var": ["q", "<", 4]}, "then": [{"c": "jump", "name": "x"}]}])
	ok("vn top-level jump", S.get_var("q") == 4)
	# --- puzzle
	var P = get_node("/root/KilnPuzzle")
	P.puzzles = {"t": {"width": 6, "height": 6, "colors": 4, "moves": 5, "target": 100000}}
	var board = P.start("t", {}, 11)
	ok("puzzle starts with no matches and a move", board.find_matches().is_empty() and board.has_move())
	var move: Array = board.hint()
	var swapped: Dictionary = P.play(move[0], move[1])
	ok("puzzle swap scores and uses a move", swapped["ok"] and swapped["points"] > 0 and board.moves_left == 4)
	ok("puzzle board is stable after cascades", board.find_matches().is_empty() and not board.cells.has(board.EMPTY))
	ok("puzzle refuses far swaps", not P.play(0, 20)["ok"])
	board.set_rows(["000", "#12", "120"])
	var groups: Array = board.find_matches()
	ok("puzzle finds a row of three", groups.size() == 1 and (groups[0]["cells"] as Array).size() == 3)
	P.auto = true
	var outcome: String = await P.run("t")
	ok("puzzle auto play ends", outcome == "win" or outcome == "lose")
	P.auto = false

	# --- gacha
	var G = get_node("/root/KilnGacha")
	G.new_game_wallet()
	ok("gacha wallet starts", G.balance("gems") == 1600)
	G.rng.seed = 5
	var res: Array = G.pull("std", 10)
	ok("gacha pull spends and returns", res.size() == 10 and G.balance("gems") == 0)
	var has4 := false
	for r in res:
		if r["rarity"] != "3":
			has4 = true
	ok("gacha ten-pull guarantee", has4)
	ok("gacha cannot overspend", G.pull("std", 1).is_empty())
	var sim: Dictionary = G.simulate("std", 300000, 7)
	ok("gacha hard pity bound", sim["max_gap"] <= 90)
	ok("gacha top rate plausible", sim["top_rate"] > 0.01 and sim["top_rate"] < 0.022)
	ok("gacha featured share near 3/4", absf(sim["featured_share"] - 0.75) < 0.04 or absf(sim["featured_share"] - 0.667) < 0.05)
	ok("gacha mid guarantee", sim["worst_mid_gap"] <= 9)
	var odds: Dictionary = G.odds_table("std")
	ok("gacha odds published", odds["rates"].has("5") and odds["next_top_chance"] > 0.0)
	var d1: Dictionary = G.daily_login(100)
	var d2: Dictionary = G.daily_login(100)
	var d3: Dictionary = G.daily_login(101)
	ok("gacha daily login", d1.has("reward") and d2.is_empty() and d3["streak"] == 2 and G.balance("gems") == 130)
	S.set_flag("stamina_base", 100)
	ok("gacha stamina spend and regen", G.spend_stamina(40, 1000.0) and G.stamina_now(1000.0) == 60 and G.stamina_now(1000.0 + 600.0) == 70 and not G.spend_stamina(80, 1000.0))
	# --- scene player
	var root2 := Node2D.new()
	add_child(root2)
	var ap := AnimationPlayer.new()
	ap.name = "AnimationPlayer"
	root2.add_child(ap)
	var lib := AnimationLibrary.new()
	var an := Animation.new()
	an.length = 1.0
	lib.add_animation("loop1", an)
	lib.add_animation("loop1_cu", an.duplicate())
	ap.add_animation_library("", lib)
	var ov := Node2D.new()
	ov.name = "Sweat"
	ov.visible = false
	root2.add_child(ov)
	var sp := KilnScenePlayer.new()
	root2.add_child(sp)
	sp.load_def({"player": "AnimationPlayer", "stages": [{"name": "A", "animation": "loop1", "speed": [0.5, 2.0], "voice": "b", "sfx": [{"t": 0.0, "path": "res://s.ogg"}], "variants": {"cu": {"animation": "loop1_cu"}}}, {"name": "B", "animation": "loop1"}], "voice_banks": {"b": [["lo1", "lo2"], ["hi1", "hi2", "hi3"]]}, "overlays": {"sweat": "Sweat"}})
	var sfx_seen := []
	sp.sfx_requested.connect(func(p: String) -> void: sfx_seen.append(p))
	sp.play_stage(0)
	ok("scene player plays the stage animation", ap.current_animation == "loop1" and is_equal_approx(ap.speed_scale, 1.25))
	sp.set_intensity(1.0)
	ok("scene player speed follows intensity", is_equal_approx(ap.speed_scale, 2.0))
	var last := ""
	var rep := false
	for i in range(40):
		var v: String = sp.pick_voice()
		if v == last:
			rep = true
		last = v
	ok("scene player voice never repeats and uses the high tier", not rep and last.begins_with("hi"))
	sp.set_intensity(0.1)
	ok("scene player low intensity uses the low tier", sp.pick_voice().begins_with("lo"))
	sp.set_overlay("sweat", true)
	ok("scene player overlay", ov.visible)
	sp.set_variant("cu")
	ok("scene player variant animation", ap.current_animation == "loop1_cu")
	await get_tree().process_frame
	await get_tree().process_frame
	ok("scene player sfx on timeline", sfx_seen.size() >= 1 and sfx_seen[0] == "res://s.ogg")
	sp.zone_action("stage:1")
	ok("scene player zone action", sp.stage == 1)
	# --- censor
	ok("censor follows build profile", KilnCensorRegion.resolve("build") == "mosaic" and KilnCensorRegion.resolve("blur") == "blur")
	var cr := KilnCensorRegion.new()
	cr.mode = "mosaic"
	cr.size = Vector2(100, 60)
	add_child(cr)
	await get_tree().process_frame
	ok("censor region builds its shader", cr.visible and cr.material is ShaderMaterial)
	# --- R14: saves (encryption, checksum, profiles), path, npc, achievements, touch, screens
	S.reset_data()
	S.set_var("gold", 11)
	S.encrypt_key = "secret"
	ok("encrypted save writes", S.save_game(7, {"k": 1}))
	ok("encrypted save reads back", not S.read_slot(7).is_empty())
	var head := FileAccess.open(S.slot_file(7), FileAccess.READ)
	ok("encrypted file is not plain text", head.get_buffer(4).get_string_from_ascii() == "GDEC")
	head.close()
	S.encrypt_key = ""
	ok("encrypted save refuses without the key", S.read_slot(7).is_empty())
	S.encrypt_key = "wrong"
	ok("encrypted save refuses a wrong key", S.read_slot(7).is_empty())
	S.encrypt_key = ""
	S.save_game(8)
	var tf := FileAccess.open(S.slot_file(8), FileAccess.READ)
	var raw := tf.get_as_text()
	tf.close()
	var tw := FileAccess.open(S.slot_file(8), FileAccess.WRITE)
	tw.store_string(raw.replace("11", "99"))
	tw.close()
	var seen_corrupt := [false]
	S.corrupt.connect(func(_s: int) -> void: seen_corrupt[0] = true)
	ok("edited save fails its checksum", S.read_slot(8).is_empty() and seen_corrupt[0])
	S.set_profile("p2")
	ok("profiles keep separate slots", not S.has_slot(7))
	S.save_game(1)
	ok("profile slot exists and listed", S.has_slot(1) and S.list_profiles().has("p2"))
	S.set_profile("")
	S.delete_slot(7)
	S.delete_slot(8)
	var empty_world := World2D.new()
	ok("typed rays report no hit in an empty world", not KilnPath.ray_2d(empty_world, Vector2.ZERO, Vector2(100, 0))["hit"] and KilnPath.can_see_2d(empty_world, Vector2.ZERO, Vector2(50, 50)) and KilnPath.overlap_circle_2d(empty_world, Vector2.ZERO, 10.0).is_empty())
	var kp := KilnPath.new().setup(Vector2i(12, 12), Vector2i(16, 16))
	for y in range(0, 10):
		kp.set_blocked(Vector2i(5, y))
	var route := kp.find(Vector2(8, 8), Vector2(168, 8))
	var through := false
	for pt in route:
		if kp.to_cell(pt).x == 5 and kp.to_cell(pt).y < 10:
			through = true
	ok("path goes around a wall", route.size() > 11 and not through)
	kp.set_blocked(Vector2i(5, 10))
	kp.set_blocked(Vector2i(5, 11))
	ok("path is empty when walled in", kp.find(Vector2(8, 8), Vector2(168, 8)).is_empty())
	var npc := KilnNPC.new()
	npc.speed = 400.0
	add_child(npc)
	npc.global_position = Vector2.ZERO
	var arrived := [false]
	npc.arrived.connect(func() -> void: arrived[0] = true)
	npc.walk_path([Vector2(20, 0), Vector2(20, 20)] as Array[Vector2])
	for i in 60:
		await get_tree().physics_frame
	ok("npc walks a path and arrives", arrived[0] and npc.global_position.distance_to(Vector2(20, 20)) < 1.0)
	var A = get_node("/root/KilnAchievements")
	A.list = [{"id": "rich", "name": "Rich", "cond": {"var": ["gold", ">=", 5]}}, {"id": "both", "cond": {"all": [{"var": ["gold", ">=", 5]}, {"switch": "door"}]}}, {"id": "never", "cond": {"var": ["gold", ">", 1000]}}]
	S.reset_data()
	S.set_var("gold", 7)
	var got: Array = A.check_all()
	ok("achievement granted by a condition", got == ["rich"] and A.is_done("rich"))
	ok("achievement not granted twice", A.check_all().is_empty())
	S.set_switch("door", true)
	ok("achievement with all-conditions", A.check_all() == ["both"] and not A.is_done("never") and is_equal_approx(A.percent(), 2.0 / 3.0))
	InputMap.add_action("t_left")
	InputMap.add_action("t_right")
	InputMap.add_action("t_a")
	var tc := KilnTouch.new()
	tc.always_show = true
	tc.action_left = "t_left"
	tc.action_right = "t_right"
	tc.buttons = {"t_a": "A"}
	tc.size = Vector2(800, 480)
	add_child(tc)
	tc.size = Vector2(800, 480)
	var t1 := InputEventScreenTouch.new()
	t1.index = 0
	t1.pressed = true
	t1.position = Vector2(100, 300)
	tc._input(t1)
	var drag1 := InputEventScreenDrag.new()
	drag1.index = 0
	drag1.position = Vector2(170, 300)
	tc._input(drag1)
	ok("touch stick presses right", Input.is_action_pressed("t_right") and not Input.is_action_pressed("t_left"))
	t1.pressed = false
	tc._input(t1)
	ok("touch stick releases", not Input.is_action_pressed("t_right"))
	var t2 := InputEventScreenTouch.new()
	t2.index = 1
	t2.pressed = true
	t2.position = Vector2(730, 410)
	tc._input(t2)
	ok("touch button presses its action", Input.is_action_pressed("t_a"))
	t2.pressed = false
	tc._input(t2)
	ok("touch button releases", not Input.is_action_pressed("t_a"))
	U.open_settings()
	await get_tree().process_frame
	var slider: HSlider = U.find_child("text_speed", true, false)
	ok("settings screen has controls", slider != null and U.find_child("skip_unseen", true, false) != null and U.find_child("auto_delay", true, false) != null and U.find_child("master", true, false) != null)
	slider.value = 33
	ok("settings screen writes settings", is_equal_approx(float(S.get_setting("text_speed")), 33.0))
	var sp2 = U.open_slots("save", 3)
	await get_tree().process_frame
	var sb: Button = sp2.find_child("Slot2", true, false)
	sb.pressed.emit()
	ok("slot screen saves into the slot", S.has_slot(2))
	var sp3 = U.open_slots("save", 3)
	await get_tree().process_frame
	var sb3: Button = sp3.find_child("Slot2", true, false)
	sb3.pressed.emit()
	ok("overwriting a slot asks first", is_instance_valid(sp3) and not sp3.is_queued_for_deletion())
	var del: Button = sp3.find_child("Delete2", true, false)
	del.pressed.emit()
	ok("deleting a slot asks first", S.has_slot(2))
	del.pressed.emit()
	ok("slot screen deletes a slot", not S.has_slot(2))
	sp3.queue_free()
	# --- R16: i18n depth
	var LX = get_node("/root/KilnI18n")
	ok("plural rules en/fr/ja", LX.plural_category("en", 1) == "one" and LX.plural_category("en", 2) == "other" and LX.plural_category("fr", 0) == "one" and LX.plural_category("ja", 5) == "other")
	ok("plural rules ru/pl/ar", LX.plural_category("ru", 1) == "one" and LX.plural_category("ru", 3) == "few" and LX.plural_category("ru", 5) == "many" and LX.plural_category("ru", 11) == "many" and LX.plural_category("ru", 21) == "one" and LX.plural_category("pl", 22) == "few" and LX.plural_category("ar", 0) == "zero" and LX.plural_category("ar", 7) == "few")
	LX.language = "en"
	ok("tn picks singular/plural in the original", LX.tn("%d coin", "%d coins", 1) == "1 coin" and LX.tn("%d coin", "%d coins", 3) == "3 coins")
	LX.tables["ru"] = {LX.key_of("%d coin") + "#one": "%d монета", LX.key_of("%d coin") + "#few": "%d монеты", LX.key_of("%d coin") + "#many": "%d монет"}
	LX.language = "ru"
	ok("tn uses per-category translations", LX.tn("%d coin", "%d coins", 1) == "1 монета" and LX.tn("%d coin", "%d coins", 3) == "3 монеты" and LX.tn("%d coin", "%d coins", 5) == "5 монет")
	LX.enable_pseudo = true
	ok("pseudo language is offered", LX.available().has("pseudo"))
	LX.language = "pseudo"
	var ps: String = LX.t("Hello [b]you[/b]")
	ok("pseudo stretches, accents and keeps tags", ps.begins_with("[Hé") and ps.contains("[b]") and ps.contains("[/b]") and ps.length() > "Hello [b]you[/b]".length())
	ok("rtl languages are detected", LX.is_rtl("ar") and LX.is_rtl("he-IL") and not LX.is_rtl("en"))
	var probe := Control.new()
	add_child(probe)
	LX.set_language("ar")
	ok("rtl sets the window direction", probe.is_layout_rtl())
	LX.set_language("en")
	ok("ltr restores the direction", not probe.is_layout_rtl())
	LX.enable_pseudo = false
	# --- R16: NVL, choice timer, video background
	U.test_mode = false
	U.set_nvl(true)
	U.say("Mira", "First line")
	await get_tree().process_frame
	var went := [false]
	U.advanced.connect(func() -> void: went[0] = true, CONNECT_ONE_SHOT)
	var enter := InputEventAction.new()
	enter.action = "ui_accept"
	enter.pressed = true
	U._unhandled_input(enter)
	ok("nvl line advances on Enter", went[0])
	U.say("", "Second line")
	await get_tree().process_frame
	var nl: RichTextLabel = U.find_child("NvlPanel", true, false).get_child(0)
	ok("nvl keeps lines on one page", nl.text.contains("First line") and nl.text.contains("Second line"))
	U.advanced.emit()
	U.nvl_clear()
	ok("nvl clear empties the page", nl.text == "")
	U.set_nvl(false)
	S.set_setting("skip_unseen", false, false)
	U.skip_mode = true
	U.say("", "A line never read before", {"id": "t_unread_line"})
	await get_tree().process_frame
	ok("skip stops at an unread line", not U.skip_mode)
	U._finish_typing()
	U.advanced.emit()
	U.hide_box()
	var picked := [-1]
	(func() -> void: picked[0] = await U.choose(["A", "B"], "Pick", 0.3, 1)).call()
	await get_tree().create_timer(0.15).timeout
	ok("choice timer bar shows", U.find_child("ChoiceTimer", true, false) != null)
	await get_tree().create_timer(0.4).timeout
	ok("choice timer picks the default on timeout", picked[0] == 1)
	U.test_mode = true
	var VN = get_node("/root/KilnVN")
	await VN.set_background("res://bgvideo.ogv", 0.0)
	ok("video background plays", VN._bg_video != null and VN._bg_video.visible and VN._bg_video.stream != null)
	await VN.set_background("", 0.0)
	ok("image background stops the video", not VN._bg_video.visible)
	# --- text engine
	var T = get_node("/root/KilnText")
	S.reset_data()
	S.set_var("hero", "she"); S.set_var("gold", 12); S.set_var("mood", "happy"); S.set_switch("met", true)
	ok("text variable", T.render("You have {gold} gold") == "You have 12 gold")
	ok("text pronouns", T.render("{They:hero} drop{s:hero} {their:hero} sword and {is:hero} done.") == "She drops her sword and is done.")
	ok("text he and it", T.render("{they:hero}", {"hero": "he"}) == "he" and T.render("{their:x} {themself:x}", {"x": "it"}) == "its itself")
	var lang_before = get_node("/root/KilnI18n").language
	T.language_tables = {"fr": {"pronouns": {"she": ["elle", "la", "sa", "la sienne", "elle-même"]}, "verbs": {"is": "est|sont"}}}
	get_node("/root/KilnI18n").language = "fr"
	ok("pronouns follow the language table", T.render("{They:hero} {is:hero}") == "Elle est")
	get_node("/root/KilnI18n").language = lang_before
	T.language_tables = {}
	ok("english is back without the table", T.render("{They:hero} {is:hero}") == "She is")
	S.set_var("hero", "they")
	ok("text they agrees", T.render("{They:hero} drop{s:hero} {their:hero} sword and {are:hero} done.") == "They drop their sword and are done.")
	ok("text unknown pronoun var means they", T.render("{they:nobody}") == "they")
	ok("text if else", T.render("{if gold >= 10}rich{else}poor{end}") == "rich")
	ok("text elif", T.render("{if gold > 50}a{elif gold > 5}b{else}c{end}") == "b")
	ok("text nested", T.render("{if met}hi{if mood == happy} :){end}{end}") == "hi :)")
	ok("text and or not", T.render("{if met and not gold < 5}y{else}n{end}") == "y" and T.render("{if gold < 5 or mood == happy}y{else}n{end}") == "y")
	ok("text unknown on the left is zero", T.render("{if nothing >= 1}y{else}n{end}") == "n")
	S.add_item("key", 2)
	ok("text items", T.render("{if item:key >= 2}open{else}locked{end}") == "open")
	ok("text plural", T.render("{gold} {#gold:coin|coins}") == "12 coins")
	S.set_var("gold", 1)
	ok("text plural one", T.render("{gold} {#gold:coin|coins}") == "1 coin")
	ok("text random picks an option", ["red", "green"].has(T.render("{~red|green}")))
	ok("text escapes", T.render("a \\{b\\} c") == "a {b} c")
	ok("text call values come first", T.render("{gold}", {"gold": 5}) == "5")
	ok("text unknown stays and is reported", T.render("x {nope} y") == "x {nope} y" and not T.lint("x {nope} y").is_empty())
	ok("text lint finds block mistakes", T.lint("{if a}b").size() == 1 and T.lint("{if a}b{end}").is_empty() and T.lint("b{end}").size() == 1)
	S.set_var("hero", "he")
	await E.run([{"c": "text", "who": "", "text": "{They:hero} wave{s:hero}."}], "tpl")
	ok("events text fills templates", U.backlog[-1]["text"] == "He waves.")
	# --- items and shops
	var I2 = get_node("/root/KilnItems")
	S.reset_data()
	ok("items load", I2.info("potion").get("name") == "Potion" and I2.items.size() == 3)
	S.set_var("gold", 25)
	var bought = I2.buy("potion", 2)
	ok("buy takes gold and gives items", bought["ok"] and I2.gold() == 5 and I2.count("potion") == 2)
	ok("buy refuses without gold", I2.buy("sword")["reason"] == "gold")
	S.set_var("gold", 500)
	ok("buy refuses past the stack limit", I2.buy("potion", 4)["reason"] == "full" and I2.gold() == 500)
	ok("give stops at the limit", I2.give("potion", 99) == 3 and I2.count("potion") == 5)
	var sold = I2.sell("potion", 2)
	ok("sell pays half", sold["ok"] and sold["earned"] == 10 and I2.gold() == 510 and I2.count("potion") == 3)
	S.add_item("key")
	ok("keys cannot be sold", I2.sell("key")["reason"] == "unsellable")
	ok("equip needs the item", I2.equip("sword")["reason"] == "missing")
	S.add_item("sword")
	ok("equip works", I2.equip("sword")["ok"] and I2.equipped()["hand"] == "sword" and I2.stat("attack") == 3.0)
	S.set_var("player.attack", 2)
	ok("stats add to the base", I2.stat("attack") == 5.0)
	ok("unequip", I2.unequip("hand") and I2.stat("attack") == 2.0)
	S.set_var("hp", 5)
	ok("use runs the item commands", await I2.use("potion") and S.get_var("hp") == 15 and I2.count("potion") == 2)
	ok("items without a use command cannot be used", not await I2.use("sword"))
	I2.items["flour"] = {"id": "flour", "name": "Flour", "max": 9}
	I2.items["bread"] = {"id": "bread", "name": "Bread", "category": "Food", "rarity": "rare", "tags": ["food"], "craft": {"ingredients": {"flour": 2}, "yields": 2}}
	ok("rarity colours the name", I2.rarity_color("bread") == I2.RARITY["rare"] and I2.rarity_color("potion") == I2.RARITY["common"])
	ok("tags and categories", I2.has_tag("bread", "food") and I2.items_with_tag("food") == ["bread"] and I2.category_of("bread") == "Food" and I2.category_of("potion") == "Items")
	ok("crafting needs ingredients", not I2.can_craft("bread") and not I2.craft("bread")["ok"])
	I2.give("flour", 3)
	ok("crafting uses ingredients", I2.craft("bread")["ok"] and I2.count("flour") == 1 and I2.count("bread") == 2)
	ok("bag is sorted by category then name", I2.sorted_ids(["potion", "bread", "flour"]) == ["bread", "flour", "potion"])
	I2.take("bread", 2)
	I2.take("flour", 1)
	I2.reload()
	S.set_var("gold", 100)
	(func() -> void: await I2.open_shop({"title": "Smithy", "stock": ["potion", {"item": "sword", "price": 40, "stock": 1}]})).call()
	await get_tree().process_frame
	ok("shop window opens", I2.window_open and I2.find_child("Title", true, false).text == "Smithy")
	var buy_sword = I2.find_child("Buy_sword", true, false)
	ok("shop lists stock", buy_sword != null and not buy_sword.disabled)
	buy_sword.pressed.emit()
	await get_tree().process_frame
	ok("buying from a shop spends gold", S.get_var("gold") == 60 and I2.count("sword") == 2)
	var again = I2.find_child("Buy_sword", true, false)
	ok("limited stock runs out", again != null and again.disabled)
	I2.find_child("Tab_sell", true, false).pressed.emit()
	await get_tree().process_frame
	ok("sell tab lists what you own", I2.find_child("Sell_potion", true, false) != null)
	I2.find_child("Close", true, false).pressed.emit()
	await get_tree().process_frame
	ok("close ends the window", not I2.window_open)
	(func() -> void: await E.run([{"c": "shop", "title": "Event shop", "stock": ["potion"]}], "shop")).call()
	await get_tree().process_frame
	ok("shop event opens the window", I2.window_open and I2.find_child("Buy_potion", true, false) != null)
	I2.close_window()
	await get_tree().process_frame
	(func() -> void: await I2.open_inventory()).call()
	await get_tree().process_frame
	ok("bag shows wearable and usable items", I2.find_child("Equip_sword", true, false) != null and I2.find_child("Use_potion", true, false) != null)
	I2.find_child("Equip_sword", true, false).pressed.emit()
	ok("bag equips", I2.equipped().get("hand", "") == "sword")
	I2.close_window()
	await get_tree().process_frame
	# --- battle
	var B = get_node("/root/KilnBattle")
	S.reset_data()
	B.rng.seed = 7
	B.step_delay = 0.0
	ok("battle data loads", B.actors.size() == 2 and B.enemies.size() == 3 and B.skills.has("fire") and B.troops.has("slimes"))
	B.begin("slimes", ["hero"])
	ok("begin builds both sides", B.party.size() == 1 and B.foes.size() == 2 and B.foes[0]["name"] == "Slime A" and B.foes[1]["name"] == "Slime B")
	ok("stats grow with level", B.make_actor("hero")["max_hp"] == 60)
	S.set_flag("actor:hero", {"level": 3})
	ok("level raises max hp and stats", B.make_actor("hero")["max_hp"] == 80 and B.make_actor("hero")["stats"]["attack"] == 18.0)
	S.reset_data()
	var hero: Dictionary = B.make_actor("hero")
	var slime: Dictionary = B.make_enemy("slime", "Slime")
	var fire_hit: Dictionary = B.resolve(hero, "fire", slime)
	ok("weakness doubles element damage", fire_hit["hit"] and fire_hit["damage"] >= 20 and slime["hp"] == 0)
	slime = B.make_enemy("slime", "Slime")
	var plain: Dictionary = B.resolve(hero, "attack", slime)
	ok("attack hurts by attack minus defense", plain["damage"] >= 9 and plain["damage"] <= 17 or not plain["hit"])
	slime = B.make_enemy("slime", "Slime")
	slime["guarding"] = true
	var guarded_total := 0
	for i in 20:
		slime["hp"] = 20
		var r: Dictionary = B.resolve(hero, "attack", slime)
		guarded_total += int(r["damage"])
	ok("guarding halves damage", guarded_total < 20 * 9)
	hero["hp"] = 10
	B.use_skill(hero, "mend", hero)
	ok("heal skill restores and spends mp", hero["hp"] > 10 and hero["mp"] == 10)
	ok("not enough mp blocks a skill", (func() -> bool:
		hero["mp"] = 1
		return not B.can_use(hero, "fire")).call())
	B.skills["duet"] = {"name": "Duet", "target": "one_foe", "type": "damage", "stat": "magic", "base": 4, "scale": 1.0, "hit": 1.0, "combo": ["mend"]}
	B.skills["call"] = {"name": "Call", "target": "self", "type": "states", "summon": "bat"}
	B.begin("slimes", ["hero", "mira"])
	var lead: Dictionary = B.party[0]
	ok("combo needs a partner who knows the skill", B.combo_partners(lead, B.skills["duet"]).size() == 1)
	B.party[1]["hp"] = 0
	ok("a fallen partner cannot join a combo", B.combo_partners(lead, B.skills["duet"]).is_empty())
	B.party[1]["hp"] = 10
	B.set_formation(["mira", "hero"])
	ok("formation reorders the party", B.party[0]["id"] == "mira" and B.party[1]["id"] == "hero")
	B.foes.clear()
	ok("summon adds an enemy", B.summon("bat") and B.foes.size() == 1 and not B.summon("nobody"))
	B.use_skill(B.party[1], "call", B.party[1])
	ok("a skill with summon brings a foe", B.foes.size() == 2)
	var boss: Dictionary = B.make_enemy("brute", "Brute")
	boss["data"] = {"hp": 100, "phases": [{"hp_below": 0.5, "actions": [{"skill": "venom"}], "say": "Enough!", "commands": [{"c": "set_var", "name": "phase_two", "value": 1}]}]}
	boss["max_hp"] = 100
	boss["hp"] = 100
	B.hurt(boss, 60)
	ok("a boss changes phase once below the threshold", boss["phase"] == 1 and boss["actions"][0]["skill"] == "venom" and B._pending_commands.size() == 1)
	B.hurt(boss, 5)
	ok("a phase triggers only once", B._pending_commands.size() == 1)
	B._pending_commands.clear()
	var melee_back: Dictionary = B.make_enemy("slime", "S")
	melee_back["data"] = {"row": "back", "hp": 20}
	ok("the row comes from the fighter data", B._row_of(melee_back) == "back")
	B.skills.erase("duet")
	B.skills.erase("call")
	var bat: Dictionary = B.make_enemy("bat", "Bat")
	ok("immune enemies refuse a state", not B.add_state(bat, "poison") and B.add_state(bat, "sleep"))
	bat["hp"] = 12
	B.hurt(bat, 1)
	ok("damage wakes a sleeper", not B.has_state(bat, "sleep"))
	var target: Dictionary = B.make_enemy("slime", "Slime")
	B.add_state(target, "poison")
	var before: int = target["hp"]
	B.begin_turn_of(target)
	ok("poison drains a tenth each turn", target["hp"] == before - 2)
	B.end_turn_of(target)
	B.end_turn_of(target)
	B.end_turn_of(target)
	ok("states wear off", not B.has_state(target, "poison"))
	var sleeper: Dictionary = B.make_enemy("slime", "Slime")
	B.add_state(sleeper, "sleep")
	ok("asleep means no move", not B.begin_turn_of(sleeper))
	var weak: Dictionary = B.make_actor("hero")
	B.add_state(weak, "weak")
	ok("state mods change stats", B.stat(weak, "attack") == 7.0)
	var downed: Dictionary = B.make_actor("mira")
	downed["hp"] = 0
	hero = B.make_actor("hero")
	hero["skills"].append("raise")
	hero["mp"] = 12
	B.party = [hero, downed]
	B.use_skill(hero, "raise", downed)
	ok("revive brings an ally back at half", downed["hp"] == 20)
	B.foes = [B.make_enemy("bat", "Bat")]
	var weak_enemy: Dictionary = B.foes[0]
	B.turn = 1
	ok("enemy picks from its actions", B.enemy_action(weak_enemy)["skill"] == "attack")
	var goo_seen := false
	var slime2: Dictionary = B.make_enemy("slime", "Slime")
	slime2["hp"] = 5
	for i in 40:
		if B.enemy_action(slime2)["skill"] == "goo":
			goo_seen = true
	ok("conditional actions unlock when hurt", goo_seen)
	S.reset_data()
	S.set_var("gold", 0)
	B.auto = true
	B.show_ui = false
	B.rng.seed = 3
	var won: String = await B.run("slimes", ["hero", "mira"])
	ok("auto battle is won", won == "win" and B.last_rewards["exp"] == 12 and B.last_rewards["gold"] == 8)
	ok("rewards reach the save", S.get_var("gold") == 8 and B.actor_record("hero").get("exp", 0) == 2)
	ok("hp is kept after the battle", B.actor_record("hero")["hp"] > 0 and B.actor_record("hero")["hp"] <= 60)
	B.heal_party(["hero", "mira"])
	ok("heal_party resets stored hp", not B.actor_record("hero").has("hp"))
	var gained: String = await B.run("slimes", ["hero"])
	var level_before: int = B.level_of("hero")
	ok("exp curve levels the hero", gained == "win" and level_before >= 2 or B.actor_record("hero")["exp"] >= 4)
	S.reset_data()
	B.rng.seed = 5
	var lost: String = await B.run("wall", ["hero"])
	ok("a stronger enemy wins", lost == "lose" and B.actor_record("hero")["hp"] == 0)
	S.reset_data()
	await E.run([{"c": "battle", "troop": "bat", "party": ["hero", "mira"]}], "bt")
	ok("battle command sets the result and runs the win list", S.get_var("battle_result") == "win" and S.get_var("won_bat") == 1 and S.item_count("potion") == 1)
	S.reset_data()
	B.rng.seed = 5
	await E.run([{"c": "battle", "troop": "wall", "party": ["mira"]}], "bt2")
	ok("losing without a handler raises game_over", S.get_var("battle_result") == "lose" and S.get_switch("game_over"))
	S.reset_data()
	await E.run([{"c": "battle", "troop": "wall", "party": ["mira"], "can_lose": true}], "bt3")
	ok("can_lose avoids game_over", not S.get_switch("game_over"))
	S.reset_data()
	B.heal_party(["hero", "mira"])
	var finished_flag: Array = [""]
	B.finished.connect(func(r: String) -> void: finished_flag[0] = r)
	B.auto = false
	B.show_ui = true
	(func() -> void: await B.run("slimes", ["hero"])).call()
	await get_tree().process_frame
	ok("battle window opens with a menu", B.find_child("Pick_Attack", true, false) != null and B.find_child("Foes", true, false).get_child_count() == 2)
	B.find_child("Pick_Skills", true, false).pressed.emit()
	await get_tree().process_frame
	ok("skills menu lists skills with costs", B.find_child("Pick_Skill_fire", true, false) != null)
	B.find_child("Pick_Skill_fire", true, false).pressed.emit()
	await get_tree().process_frame
	ok("then asks for a target", B.find_child("Pick_Target_Slime A", true, false) != null)
	B.find_child("Pick_Target_Slime A", true, false).pressed.emit()
	await get_tree().process_frame
	await get_tree().process_frame
	ok("the chosen skill lands", B.foes[0]["hp"] == 0 and B.log_lines.any(func(l: String) -> bool: return l.contains("Fire")))
	B.find_child("Pick_Skills", true, false).pressed.emit()
	await get_tree().process_frame
	B.find_child("Pick_Skill_fire", true, false).pressed.emit()
	await get_tree().process_frame
	B.find_child("Pick_Target_Slime B", true, false).pressed.emit()
	await get_tree().process_frame
	await get_tree().process_frame
	ok("killing the last foe ends the battle", finished_flag[0] == "win" and B.find_child("KilnBattleWindow", true, false) == null)
	B.auto = true
	S.reset_data()
	# battle with an item that casts a skill
	var I3 = get_node("/root/KilnItems")
	I3.items["tonic"] = {"id": "tonic", "name": "Tonic", "skill": "mend", "price": 5}
	S.add_item("tonic")
	var user: Dictionary = B.make_actor("hero")
	user["hp"] = 5
	ok("battle items cast their skill and are used up", B.use_item(user, "tonic", user) and user["hp"] > 5 and S.item_count("tonic") == 0)
	# --- time
	var K = get_node("/root/KilnTime")
	S.reset_data()
	K.set_time(1, 480)
	ok("clock starts and mirrors into variables", K.clock_text() == "08:00" and S.get_var("time.hour") == 8 and S.get_var("time.phase") == "Morning" and S.get_var("time.weekday") == "Mon")
	K.advance(90)
	ok("advance moves minutes", K.clock_text() == "09:30" and S.get_var("time.minute") == 30)
	var days_seen: Array = []
	K.day_changed.connect(func(d: int) -> void: days_seen.append(d))
	K.advance(15 * 60)
	ok("passing midnight starts a new day", K.day() == 2 and K.clock_text() == "00:30" and days_seen == [2])
	K.advance_to("07:00")
	ok("advance_to goes to the next time", K.clock_text() == "07:00" and K.day() == 2)
	K.advance_to("07:00")
	ok("advance_to to the same time waits a day", K.day() == 3)
	ok("weekday follows the day", K.weekday(1) == "Mon" and K.weekday(8) == "Mon" and K.weekday(3) == "Wed")
	ok("months and day of month", K.month_name(11) == "Summer" and K.day_of_month(11) == 1 and K.month_name(1) == "Spring" and K.day_of_month(10) == 10)
	ok("year turns over", K.year(21) == 2 and K.year(20) == 1)
	ok("holiday is found", K.holiday(13) == "Festival" and K.holiday(14) == "")
	K.set_time(1, 23 * 60)
	ok("phase wraps to night", K.phase() == "Night")
	K.set_time(1, 3 * 60)
	ok("early hours are night too", K.phase() == "Night")
	var phases_seen: Array = []
	K.phase_changed.connect(func(p: String) -> void: phases_seen.append(p))
	K.set_time(1, 5 * 60 + 50)
	K.advance(20)
	ok("phase_changed fires", phases_seen == ["Morning"])
	K.set_time(1, 9 * 60 + 30)
	ok("schedule picks the entry for the day and hour", K.where("mira")["map"] == "shop")
	K.set_time(3, 9 * 60 + 30)
	ok("schedule falls back to the default entry", K.where("mira")["map"] == "park")
	K.set_time(3, 23 * 60)
	ok("overnight schedule entries wrap", K.where("mira")["map"] == "home" and K.where("mira", 3, 2 * 60)["map"] == "home")
	ok("npcs_in lists who is there", K.npcs_in("home") == ["mira"] and K.npcs_in("shop").is_empty())
	K.tints = {"Night": Color(0.3, 0.3, 0.6)}
	ok("light colour follows the part of the day", K.light_color("Night") == Color(0.3, 0.3, 0.6) and K.light_color("Morning") == Color.WHITE)
	K.tints = {}
	ok("clock line shows weekday, time and phase", K.clock_line().contains(K.clock_text()) and K.clock_line().contains(K.phase_label()))
	ok("month length comes from the months", K.month_length() == 10)
	K.show_clock(true)
	ok("clock shows in the corner", K.find_child("KilnClock", true, false) != null and K._hud_label.text == K.clock_line())
	K.show_clock(false)
	(func() -> void: await K.open_calendar()).call()
	await get_tree().process_frame
	ok("calendar marks today", K._calendar != null and K._calendar.find_child("Days", true, false).get_child_count() == K.weekdays.size() + K.weekdays.find(K.weekday(K.day() - K.day_of_month() + 1)) + 10)
	K.close_calendar()
	ok("calendar closes", K._calendar == null)
	await E.run([{"c": "advance_time", "minutes": 120}, {"c": "set_var", "name": "after", "value": 1}], "tm")
	ok("advance_time command", K.clock_text() == "01:00" and S.get_var("time.day") == 4)
	await E.run([{"c": "advance_time", "to": "18:00"}], "tm2")
	ok("advance_time to a clock time", K.clock_text() == "18:00")
	await E.run([{"c": "set_time", "day": 9, "time": "06:30"}], "tm3")
	ok("set_time command", K.day() == 9 and K.clock_text() == "06:30")
	ok("a condition can read the phase", E.check({"var": ["time.phase", "==", "Morning"]}))
	S.save_game(5)
	K.set_time(2, 100)
	S.load_game(5)
	K._day = int(S.get_var("time.day"))
	ok("the clock lives in the save", int(S.get_var("time.day")) == 9)
	S.delete_slot(5)
	# --- quests
	var Q = get_node("/root/KilnQuests")
	S.reset_data()
	ok("quests load", Q.quests.size() == 2 and Q.state_of("cat") == "")
	ok("start makes it active", Q.start("cat") and Q.is_active("cat") and S.get_var("quest.cat") == "active")
	ok("cannot start twice", not Q.start("cat"))
	ok("first step is current", Q.current_step("cat")["id"] == "ask")
	ok("finishing a step moves on", Q.finish_step("cat") and Q.current_step("cat")["id"] == "find" and S.get_var("quest.cat.step") == 1)
	ok("unknown step is refused", not Q.finish_step("cat", "nope"))
	Q.quests["cat"]["steps"][1]["map"] = "town"
	Q.quests["cat"]["steps"][1]["marker"] = "well"
	ok("quest markers follow the current step", Q.markers_for("res://maps/town.tscn") == [{"quest": "cat", "spawn": "well", "text": "Find the cat"}] and Q.markers_for("res://maps/other.tscn").is_empty())
	Q.quests["cat"]["steps"][1].erase("map")
	Q.quests["cat"]["steps"][1].erase("marker")
	var done_ids: Array = []
	Q.completed.connect(func(i: String) -> void: done_ids.append(i))
	Q.finish_step("cat", "find")
	ok("last step completes the quest and pays", Q.is_done("cat") and done_ids == ["cat"] and S.get_var("gold") == 50 and S.item_count("potion") == 2)
	ok("done quests cannot change", not Q.finish_step("cat") and not Q.fail("cat"))
	await E.run([{"c": "quest", "id": "pest", "op": "start"}, {"c": "quest", "id": "pest", "op": "fail"}], "q1")
	ok("quest command starts and fails", Q.state_of("pest") == "failed" and E.check({"var": ["quest.pest", "==", "failed"]}))
	ok("list filters by state", Q.list("done") == ["cat"] and Q.list("failed") == ["pest"] and Q.list().size() == 2)
	S.save_game(6)
	S.reset_data()
	S.load_game(6)
	ok("quests persist in saves", Q.is_done("cat"))
	S.delete_slot(6)
	S.reset_data()
	Q.start("cat")
	(func() -> void: await Q.open_journal()).call()
	await get_tree().process_frame
	ok("journal lists active quests with steps", Q.journal_open and Q.find_child("Quest_cat", true, false) != null)
	Q.find_child("Tab_done", true, false).pressed.emit()
	await get_tree().process_frame
	ok("journal tabs filter", Q.find_child("Quest_cat", true, false) == null)
	Q.find_child("Close", true, false).pressed.emit()
	await get_tree().process_frame
	ok("journal closes", not Q.journal_open)
	# --- relationships
	var R = get_node("/root/KilnRelations")
	S.reset_data()
	ok("people load", R.people.has("mira") and R.points("mira") == 0 and R.level("mira") == "Stranger")
	var seen_levels: Array = []
	R.level_changed.connect(func(i: String, l: String) -> void: seen_levels.append(l))
	R.set_points("mira", 0)
	R.add("mira", 25)
	ok("points raise the level", R.level("mira") == "Friend" and S.get_var("rel.mira.level") == "Friend" and seen_levels == ["Friend"])
	ok("next level threshold", R.next_level_at("mira") == 50)
	R.add("mira", 500)
	ok("points stop at the maximum", R.points("mira") == 100 and R.level("mira") == "Close" and R.next_level_at("mira") == -1)
	ok("met lists people with points", R.met() == ["mira"] or R.met()[0] == "mira")
	(func() -> void: await R.open_window()).call()
	await get_tree().process_frame
	ok("relationship window lists people", R.window_open and R.find_child("Person_mira", true, false) != null)
	R.close_window()
	ok("relationship window closes", not R.window_open)
	R.set_points("mira", 10)
	ok("talking gives points once a day", R.talk("mira") == 2 and R.talk("mira") == 0 and R.points("mira") == 12)
	K.set_time(K.day() + 1, 480)
	ok("talking works again the next day", R.talk("mira") == 2)
	S.add_item("flower")
	S.add_item("junk")
	S.add_item("bread")
	ok("liked gifts count double", R.gift("mira", "flower")["points"] == 10 and R.gift("mira", "flower")["reason"] == "missing")
	ok("disliked gifts cost points", R.gift("mira", "junk")["taste"] == "dislikes" and R.gift("mira", "bread")["points"] == 5)
	await E.run([{"c": "relation", "who": "mira", "set": 60}], "r1")
	ok("relation command sets points", R.points("mira") == 60 and E.check({"var": ["rel.mira.level", "==", "Close"]}))
	# --- gallery extras
	S.reset_data()
	H.load_all()
	ok("tracks load in order", H.track_ids() == ["title", "secret", "bonus"])
	ok("always tracks are open, others wait", H.is_track_unlocked("title") and not H.is_track_unlocked("secret") and not H.is_track_unlocked("bonus"))
	H.unlock("cg_a")
	ok("a track opens with its moment", H.is_track_unlocked("secret"))
	H.unlock_track("bonus")
	ok("unlock_track opens a track", H.is_track_unlocked("bonus"))
	await E.run([{"c": "unlock", "track": "bonus"}], "ut")
	S.reset_data()
	await E.run([{"c": "unlock", "track": "bonus"}], "ut2")
	ok("unlock command takes a track", H.is_track_unlocked("bonus"))
	S.reset_data()
	H.set_unlock_all(true)
	ok("unlock-all opens everything", H.is_unlocked("cg_c") and H.is_track_unlocked("secret") and not H.is_unlocked("nonsense"))
	H.set_unlock_all(false)
	ok("and switches off again", not H.is_unlocked("cg_c"))
	H.unlock_everything()
	ok("unlock_everything fills the ledger", H.is_unlocked("cg_a") and H.is_unlocked("cg_t2") and H.is_track_unlocked("bonus"))
	H.lock_all()
	ok("lock_all empties it", not H.is_unlocked("cg_a"))
	H.apply_option("cg_a", 1)
	ok("a scene option sets its variables", S.get_var("outfit") == "night")
	H.unlock("cg_a")
	var GAL = KilnGallery.new()
	GAL.show_unlock_all = true
	add_child(GAL)
	await get_tree().process_frame
	ok("gallery lists the moments", GAL.find_child("Moment_cg_a", true, false) != null and not GAL.find_child("Moment_cg_a", true, false).disabled and GAL.find_child("Moment_cg_c", true, false).disabled)
	GAL.find_child("UnlockAll", true, false).button_pressed = true
	await get_tree().process_frame
	ok("the unlock-all switch opens the locked cards", not GAL.find_child("Moment_cg_c", true, false).disabled)
	H.set_unlock_all(false)
	(func() -> void: await GAL.open_moment("cg_a")).call()
	await get_tree().process_frame
	ok("a moment with options asks which one", GAL.find_child("Option_1", true, false) != null)
	GAL.find_child("Option_1", true, false).pressed.emit()
	await get_tree().process_frame
	await get_tree().process_frame
	ok("choosing plays it with those variables", S.get_var("outfit") == "night" and GAL.find_child("OptionPicker", true, false) == null)
	GAL.queue_free()
	var room = KilnMusicRoom.new()
	add_child(room)
	await get_tree().process_frame
	ok("music room shows open tracks and ??? for locked ones", room.find_child("Track_title", true, false).text.begins_with("Opening") and room.find_child("Track_bonus", true, false).disabled)
	ok("a track without its file does not play", not room.play("title") and room.current == "")
	room.queue_free()
	# --- mods
	var MD = get_node("/root/KilnMods")
	ok("mod scripts that touch files or the network are refused", MD.script_problems("var f = FileAccess.open(p, 1)\nvar h = HTTPRequest.new()").size() == 2 and MD.script_problems("func mod_ready(m):\n\tprint(1)").is_empty())
	ok("unsigned packs are not trusted without a key", not MD.verify("user://none.zip", "x"))
	S.set_setting("mods_disabled", [])
	S.reset_data()
	DirAccess.make_dir_recursive_absolute(ProjectSettings.globalize_path("user://mods"))
	var make_zip := func(file_name: String, files: Dictionary) -> void:
		var zp := ZIPPacker.new()
		zp.open(ProjectSettings.globalize_path("user://mods/" + file_name))
		for entry in files:
			zp.start_file(entry)
			zp.write_file(str(files[entry]).to_utf8_buffer())
			zp.close_file()
		zp.close()
	make_zip.call("winter.zip", {
		"kiln_mods/winter/mod.json": JSON.stringify({"id": "winter", "name": "Winter pack", "version": "1.2", "author": "Ana", "order": 20, "script": "res://kiln_mods/winter/mod.gd"}),
		"kiln_mods/winter/items.json": JSON.stringify([{"id": "ice", "name": "Ice charm", "price": 9}, {"id": "potion", "name": "Frost potion", "price": 10}]),
		"kiln_mods/winter/quests.json": JSON.stringify({"snow": {"title": "Snow day", "steps": [{"id": "a", "text": "Go out"}]}}),
		"kiln_mods/winter/i18n/es.json": JSON.stringify({"t_xxxxxxxxxxxx": "nieve"}),
		"kiln_mods/winter/music.json": JSON.stringify([{"id": "snow_song", "title": "Snow", "unlock": "always"}]),
		"kiln_mods/winter/mod.gd": "extends Node\nfunc mod_ready(m: Node) -> void:\n\tm.set_meta(\"winter_ready\", true)\n",
	})
	make_zip.call("base_needs.zip", {"kiln_mods/needy/mod.json": JSON.stringify({"id": "needy", "requires": ["nothing"], "order": 5})})
	make_zip.call("broken.zip", {"readme.txt": "no manifest"})
	MD.set_enabled("needy", true)
	MD.load_all()
	ok("mods are found by their manifest", MD.found.has("winter") and MD.found["winter"]["name"] == "Winter pack" and MD.found["winter"]["version"] == "1.2")
	ok("a zip with no manifest is reported", MD.errors.any(func(e: String) -> bool: return e.contains("broken.zip")))
	ok("a missing requirement keeps a mod out", not MD.active.has("needy") and MD.errors.any(func(e: String) -> bool: return e.contains("nothing")))
	ok("good mods load in order", MD.active == ["winter"])
	ok("mod scripts get mod_ready", MD.has_meta("winter_ready") and MD.get_node("Script_winter") != null)
	var items2 = get_node("/root/KilnItems")
	ok("mod items merge into the kit", items2.items.has("ice") and items2.item_name("potion") == "Frost potion" and items2.items.has("sword"))
	var quests2 = get_node("/root/KilnQuests")
	ok("mod quests merge too", quests2.quests.has("snow") and quests2.quests.has("cat"))
	ok("mod music joins the music room list", H.tracks.has("snow_song") and H.is_track_unlocked("snow_song"))
	ok("mod language tables add lines", get_node("/root/KilnI18n").tables["es"].get("t_xxxxxxxxxxxx", "") == "nieve" and get_node("/root/KilnI18n").tables["es"].has("t_e8ea7a8d1e93"))
	MD.set_enabled("winter", false)
	MD.load_all()
	ok("disabled mods do not load", MD.active.is_empty() and not get_node("/root/KilnItems").items.has("ice") and get_node("/root/KilnItems").item_name("potion") == "Potion")
	ok("merge replaces by id and appends new ones", MD.merge_entries([{"id": "a", "v": 1}], [{"id": "a", "v": 2}, {"id": "b"}]).size() == 2 and MD.merge_entries([{"id": "a", "v": 1}], [{"id": "a", "v": 2}])[0]["v"] == 2)
	ok("dictionaries merge deeply", MD.merge_entries({"x": {"a": 1}}, {"x": {"b": 2}})["x"].size() == 2)
	(func() -> void: MD.open_manager()).call()
	await get_tree().process_frame
	ok("manager lists mods with their state", MD.window_open and MD.find_child("Mod_winter", true, false) != null and not MD.find_child("Mod_winter", true, false).button_pressed)
	MD.find_child("Mod_winter", true, false).button_pressed = true
	ok("the toggle enables a mod", MD.is_enabled("winter"))
	MD.find_child("Close", true, false).pressed.emit()
	await get_tree().process_frame
	ok("manager closes", not MD.window_open)
	for f in ["winter.zip", "base_needs.zip", "broken.zip"]:
		DirAccess.remove_absolute(ProjectSettings.globalize_path("user://mods/" + f))
	S.set_setting("mods_disabled", [])
	# --- secondary motion
	var spring: Array = KilnJiggle.step(Vector3.ZERO, Vector3.ZERO, Vector3(10, 0, 0), 50.0, 5.0, 0.02)
	ok("a push moves the spring", spring[0].x > 0.0 and spring[1].x > 0.0)
	var settle_state := [Vector3(5, 0, 0), Vector3.ZERO]
	for i in 600:
		settle_state = KilnJiggle.step(settle_state[0], settle_state[1], Vector3.ZERO, 80.0, 8.0, 0.016)
	ok("it settles back to rest", settle_state[0].length() < 0.01)
	ok("presets can be overridden", KilnJiggle.settings("tail", {"drag": 0.9})["drag"] == 0.9 and KilnJiggle.settings("nope")["wobble"] == KilnJiggle.PRESETS["hair"]["wobble"])
	var holder := Node2D.new()
	var part := Node2D.new()
	part.position = Vector2(10, 20)
	holder.add_child(part)
	add_child(holder)
	var jig := KilnJiggle.new()
	jig.preset = "ear"
	part.add_child(jig)
	await get_tree().process_frame
	jig.push(Vector3(300, 0, 0), 0.016)
	jig.push(Vector3(300, 0, 0), 0.016)
	ok("a push moves the wobbling part", part.position.x > 10.0 and part.position.y == 20.0)
	for i in 400:
		jig.push(Vector3.ZERO, 0.016)
	ok("and it returns to where it was", jig.is_settled() and absf(part.position.x - 10.0) < 0.05)
	jig.impulse(Vector3(0, 1, 0), 2.0)
	jig.push(Vector3.ZERO, 0.016)
	ok("impulse kicks the part", part.position.y != 20.0)
	jig.limit = 3.0
	jig.push(Vector3(100000, 0, 0), 0.5)
	ok("the wobble is kept inside its limit", jig.offset.length() <= 3.001)
	holder.queue_free()
	ok("spring bones are available in this engine", KilnJiggle.available())
	var skeleton := Skeleton3D.new()
	for bone_name in ["Root", "Hair1", "Hair2", "Hair3"]:
		skeleton.add_bone(bone_name)
	skeleton.set_bone_parent(1, 0)
	skeleton.set_bone_parent(2, 1)
	skeleton.set_bone_parent(3, 2)
	add_child(skeleton)
	var springs = KilnJiggle.chain(skeleton, "Hair1", "Hair3", "hair", {"stiffness": 0.5})
	ok("a chain adds a spring simulator", springs != null and springs.get_setting_count() == 1 and springs.get_root_bone_name(0) == "Hair1" and springs.get_end_bone_name(0) == "Hair3")
	ok("settings come from the preset and the overrides", is_equal_approx(springs.get_stiffness(0), 0.5) and is_equal_approx(springs.get_gravity(0), 0.6))
	var second = KilnJiggle.chain(skeleton, "Hair1", "Hair2", "tail")
	ok("more chains share one simulator", second == springs and springs.get_setting_count() == 2)
	ok("wrong bone names are refused", KilnJiggle.chain(skeleton, "Nope", "Hair2") == null)
	ok("apply builds a list of chains", KilnJiggle.apply(skeleton, [{"root": "Hair1", "end": "Hair3", "preset": "cloth"}, {"root": "x", "end": "y"}]) == 1)
	var sphere = KilnJiggle.collider(skeleton, "Root", 0.1)
	ok("collision spheres join the simulator", sphere != null and sphere.get_parent() == springs and is_equal_approx(float(sphere.get("radius")), 0.1) and KilnJiggle.collider(skeleton, "Nope", 0.1) == null)
	skeleton.queue_free()
	var rigged := Skeleton3D.new()
	for bone_name in ["Hips", "Chest", "Head", "Hair1", "Hair2", "Hair3", "LeftBust"]:
		rigged.add_bone(bone_name)
	rigged.set_bone_parent(1, 0)
	rigged.set_bone_parent(2, 1)
	rigged.set_bone_parent(3, 2)
	rigged.set_bone_parent(4, 3)
	rigged.set_bone_parent(5, 4)
	rigged.set_bone_parent(6, 1)
	add_child(rigged)
	ok("auto sets up a Kiln character's hair and bust", KilnJiggle.auto(rigged) == 2 and rigged.get_node("KilnSpringBones").get_node_or_null("Collide_Head") != null)
	rigged.queue_free()
	var skirt := MeshInstance3D.new()
	skirt.mesh = CylinderMesh.new()
	var skirt_holder := Node3D.new()
	add_child(skirt_holder)
	skirt_holder.add_child(skirt)
	var cloth = KilnJiggle.cloth(skirt, 0.9)
	ok("cloth swaps a mesh for a soft body", cloth is SoftBody3D and not skirt.visible and cloth.get_parent() == skirt_holder)
	skirt_holder.queue_free()
	# --- lip sync
	ok("loudness maps to 0..1", KilnLipSync.level_from_db(-80.0) == 0.0 and KilnLipSync.level_from_db(0.0) == 1.0 and absf(KilnLipSync.level_from_db(-29.0) - 0.5) < 0.01)
	ok("levels become mouth steps", KilnLipSync.quantize(0.0) == 0 and KilnLipSync.quantize(0.3) == 1 and KilnLipSync.quantize(0.9) == 2 and KilnLipSync.quantize(1.0, 5) == 4)
	var timeline: Array = KilnLipSync.text_timeline("Ha, hi!", 10.0)
	ok("text timeline carries vowel shapes", timeline[1]["v"] == "A" and timeline[0]["v"] == "")
	ok("letters map to visemes", KilnLipSync.letter_viseme("o") == "O" and KilnLipSync.letter_viseme("Y") == "I" and KilnLipSync.letter_viseme("k") == "")
	ok("formant bands pick a viseme", KilnLipSync.viseme_from_bands(0.0, 0.0, 0.0) == "" and KilnLipSync.viseme_from_bands(0.1, 0.1, 0.3) == "I" and KilnLipSync.viseme_from_bands(0.5, 0.05, 0.01) == "O" and KilnLipSync.viseme_from_bands(0.3, 0.2, 0.05) == "A")
	ok("text makes a mouth timeline", timeline.size() == 8 and timeline[1]["level"] == 1.0 and timeline[0]["level"] == 0.45 and timeline[-1]["level"] == 0.0 and timeline[-1]["t"] > timeline[1]["t"])
	var wav := AudioStreamWAV.new()
	wav.format = AudioStreamWAV.FORMAT_16_BITS
	wav.mix_rate = 8000
	var pcm := PackedByteArray()
	for i in 8000:
		var value := int(sin(float(i) * 0.4) * 20000.0) if i < 4000 else 0
		pcm.append(value & 255)
		pcm.append((value >> 8) & 255)
	wav.data = pcm
	var envelope := KilnLipSync.envelope_from_wav(wav, 10.0)
	ok("a wav gives a loudness envelope", envelope.size() == 10 and envelope[1] > 0.8 and envelope[8] < 0.05)
	var rect := TextureRect.new()
	add_child(rect)
	var mouth := KilnLipSync.new()
	var closed := PlaceholderTexture2D.new()
	var half := PlaceholderTexture2D.new()
	var wide := PlaceholderTexture2D.new()
	mouth.target = rect
	mouth.textures = [closed, half, wide]
	add_child(mouth)
	var seen_steps: Array = []
	mouth.level_changed.connect(func(l: float, st: int) -> void: seen_steps.append(st))
	for i in 20:
		mouth.feed(1.0, 0.05)
	ok("the mouth opens and swaps the picture", mouth.step_now == 2 and rect.texture == wide and seen_steps.has(2))
	for i in 40:
		mouth.feed(0.0, 0.05)
	ok("and closes again", mouth.step_now == 0 and rect.texture == closed and seen_steps[-1] == 0)
	var face := MeshInstance3D.new()
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = PackedVector3Array([Vector3(0, 0, 0), Vector3(1, 0, 0), Vector3(0, 1, 0)])
	var shape_arrays := []
	shape_arrays.resize(Mesh.ARRAY_MAX)
	shape_arrays[Mesh.ARRAY_VERTEX] = PackedVector3Array([Vector3(0, 0, 0), Vector3(1, 0, 0), Vector3(0, 2, 0)])
	var shaped := ArrayMesh.new()
	shaped.add_blend_shape("aa")
	shaped.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [shape_arrays])
	face.mesh = shaped
	add_child(face)
	var talker := KilnLipSync.new()
	talker.target = face
	talker.blend_shape = "aa"
	add_child(talker)
	for i in 20:
		talker.feed(0.8, 0.05)
	ok("a blend shape follows the level", absf(face.get_blend_shape_value(0) - 0.8) < 0.01)
	talker.start_text("aaa", 10.0)
	ok("text can drive the mouth when there is no voice", talker._timeline_on and talker._source_level(0.0) == 1.0)
	talker.stop_text()
	ok("and stops", not talker._timeline_on)
	var VNN = get_node("/root/KilnVN")
	ok("the visual novel kit knows who speaks", VNN.has_method("_set_mouth") and VNN.lip_sync)
	rect.queue_free()
	mouth.queue_free()
	face.queue_free()
	talker.queue_free()
	# --- cutscene
	var CT = get_node("/root/KilnCutscene")
	S.reset_data()
	CT.test_mode = true
	var mark := Node2D.new()
	mark.set_script(load("res://tests/probe.gd"))
	mark.name = "CutProbe"
	get_tree().root.add_child(mark)
	S.set_var("name", "Sam")
	ok("a cutscene loads and reports its length", CT.load_file("intro") and CT.length() == 6.0 and not CT.load_file("nope"))
	ok("keys interpolate", CT.value_at([{"t": 0, "value": 0.0}, {"t": 2, "value": 10.0}], 1.0, 0.0, "linear") == 5.0 and CT.value_at([{"t": 1, "value": 3.0}], 0.0, 0.0, "linear") == 3.0 and CT.value_at([{"t": 0, "value": 0.0}, {"t": 2, "value": 10.0}], 5.0, 0.0, "linear") == 10.0)
	ok("easing bends the curve", CT.value_at([{"t": 0, "value": 0.0}, {"t": 1, "value": 10.0}], 0.5, 0.0, "in") == 2.5 and CT.value_at([{"t": 0, "value": 0.0}, {"t": 1, "value": 10.0}], 0.5, 0.0, "step") == 0.0)
	ok("start applies the first frame and its events", CT.start("intro") and S.get_var("cut_started") == 1 and mark.position == Vector2.ZERO)
	CT.step(2.0)
	ok("stepping moves the property track", mark.position.is_equal_approx(Vector2(20, 10)) and CT.subtitle == "Mira: Hello Sam.")
	ok("call keys fire once at their time", mark.poked == 7)
	CT.step(0.5)
	ok("one-shot keys do not fire twice", mark.poked == 7)
	var ends: Array = []
	CT.finished.connect(func(i: String, sk: bool) -> void: ends.append([i, sk]))
	CT.step(10.0)
	ok("reaching the end finishes it and fires the last events", not CT.playing and ends == [["intro", false]] and S.get_var("cut_end") == 1 and mark.position.is_equal_approx(Vector2(40, 20)))
	S.reset_data()
	CT.start("intro")
	CT.step(0.5)
	CT.skip()
	ok("skipping jumps to the end state and still fires events", not CT.playing and ends[-1] == ["intro", true] and S.get_var("cut_end") == 1 and mark.poked == 14 and mark.position.is_equal_approx(Vector2(40, 20)))
	ok("cannot start one while another plays", CT.start("intro") and not CT.start("intro"))
	CT.skip()
	CT.seek(2.0)
	ok("seek sets the property tracks at that time", mark.position.is_equal_approx(Vector2(20, 10)))
	var pose_track := {"type": "pose", "keys": [{"t": 0, "bones": {"Head": [0, 0, 0]}}, {"t": 2, "bones": {"Head": [0, 90, 0]}}]}
	var mid: Dictionary = CT.pose_at(pose_track, 1.0)
	ok("pose tracks blend two poses", mid.has("Head") and is_equal_approx(rad_to_deg(mid["Head"].get_euler().y), 45.0))
	ok("pose tracks hold the last pose", is_equal_approx(rad_to_deg(CT.pose_at(pose_track, 9.0)["Head"].get_euler().y), 90.0))
	var skel := Skeleton3D.new()
	skel.name = "CutSkel"
	skel.add_bone("Head")
	get_tree().root.add_child(skel)
	CT.data = {"length": 2.0, "tracks": [{"type": "pose", "node": "/root/CutSkel", "keys": pose_track["keys"]}]}
	CT.apply_poses(2.0)
	ok("pose tracks turn the skeleton's bones", is_equal_approx(rad_to_deg(skel.get_bone_pose_rotation(0).get_euler().y), 90.0))
	skel.queue_free()
	S.reset_data()
	(func() -> void: await E.run([{"c": "cutscene", "id": "intro"}, {"c": "set_var", "name": "after_cut", "value": 1}], "cs")).call()
	await get_tree().process_frame
	ok("the event command waits for the cutscene", CT.playing and S.get_var("after_cut", 0) == 0)
	CT.step(20.0)
	await get_tree().process_frame
	ok("and carries on after it", S.get_var("after_cut") == 1)
	mark.queue_free()
	# --- plugin commands
	var seen_cmd: Array = []
	E.register_command("hello_plugin", func(c: Dictionary) -> void: seen_cmd.append(c.get("who", "")))
	await E.run([{"c": "hello_plugin", "who": "Ana"}], "pc")
	ok("a plugin can add an event command", seen_cmd == ["Ana"])
	E.unregister_command("hello_plugin")
	ok("and take it away again", not E.commands.has("hello_plugin"))
	ok("kits register their own commands", E.commands.has("shop") and E.commands.has("battle") and E.commands.has("quest") and E.commands.has("relation") and E.commands.has("advance_time") and E.commands.has("cutscene"))
	# --- crash reports
	var RP = get_node("/root/KilnReport")
	RP.clear()
	var wrote: Array = []
	RP.reported.connect(func(path: String) -> void: wrote.append(path))
	var manual: String = RP.report("Boom from the game", {"level": 3})
	ok("a manual report writes a file", manual != "" and FileAccess.file_exists(manual))
	var data: Variant = JSON.parse_string(FileAccess.get_file_as_string(manual))
	ok("it carries the game, system and data", data is Dictionary and data["message"] == "Boom from the game" and data["data"]["level"] == 3 and data["os"] != "" and data.has("log") and data["engine"] != "")
	ok("the same message is not written twice", RP.report("Boom from the game", {}) == "")
	push_error("KILN_REPORT_TEST engine error")
	await get_tree().process_frame
	await get_tree().process_frame
	var found := false
	for path in RP.pending():
		var d: Variant = JSON.parse_string(FileAccess.get_file_as_string(path))
		if d is Dictionary and str(d["message"]).contains("KILN_REPORT_TEST"):
			found = true
	ok("script and engine errors are caught by the logger", found)
	ok("pending lists the files and clear removes them", RP.pending().size() >= 2)
	RP.clear()
	ok("clear empties the folder", RP.pending().is_empty())
	RP.enabled = false
	ok("turning it off stops reports", RP.report("off") == "")
	RP.enabled = true
	# --- graphics
	var GX = get_node("/root/KilnGraphics")
	S.reset_data()
	ok("presets load from graphics.json", GX.names() == ["Low", "High"])
	ok("an unknown preset is refused", not GX.apply("Nope"))
	ok("Low applies to the running game", GX.apply("Low") and get_viewport().msaa_3d == Viewport.MSAA_DISABLED and is_equal_approx(get_viewport().scaling_3d_scale, 0.75) and get_viewport().scaling_3d_mode == Viewport.SCALING_3D_MODE_FSR and get_viewport().anisotropic_filtering_level == Viewport.ANISOTROPY_2X)
	ok("the choice is remembered", GX.current() == "Low" and S.get_setting("graphics_quality") == "Low")
	var seen_preset: Array = []
	GX.applied.connect(func(p: String) -> void: seen_preset.append(p))
	ok("High applies and says so", GX.apply("High") and get_viewport().msaa_3d == Viewport.MSAA_4X and is_equal_approx(get_viewport().scaling_3d_scale, 1.0) and get_viewport().scaling_3d_mode == Viewport.SCALING_3D_MODE_BILINEAR and seen_preset == ["High"])
	var warm_material := StandardMaterial3D.new()
	warm_material.albedo_color = Color(1, 0, 0)
	var sm := ShaderMaterial.new()
	sm.shader = Shader.new()
	sm.shader.code = "shader_type canvas_item;\nvoid fragment() { COLOR = vec4(1.0); }"
	var warmed: int = await GX.warm_up([warm_material, sm, "res://nothing.tres"])
	ok("warm_up draws the materials it can load", warmed == 2)
	ok("the hidden viewport is cleaned up", GX.get_child_count() == 0 or GX.find_children("*", "SubViewport", false, false).is_empty())
	S.set_setting("graphics_quality", "")
	var LiveOps = get_node_or_null("/root/KilnGacha")
	ok("gacha kit is loaded for the live-ops checks", LiveOps != null)
	if LiveOps != null:
		var kept_banners: Array = LiveOps.data["banners"]
		LiveOps.data["banners"] = [
			{"id": "old", "start": "2000-01-01", "end": "2000-01-02", "pity_group": "limited", "cost": {"currency": "gems", "amount": 0}, "pool": {"3": ["a"]}, "rates": {"5": 0.0, "3": 1.0}, "pity": {"hard": 0, "soft_start": 0, "guarantee_mid_in": 0}},
			{"id": "now", "pity_group": "limited", "cost": {"currency": "gems", "amount": 0}, "pool": {"3": ["a"]}, "rates": {"5": 0.0, "3": 1.0}, "pity": {"hard": 0, "soft_start": 0, "guarantee_mid_in": 0}},
			{"id": "later", "start": "2999-01-01"},
		]
		ok("banner dates open and close banners", LiveOps.window_state(LiveOps.banner("old")) == "ended" and LiveOps.window_state(LiveOps.banner("later")) == "soon" and LiveOps.is_open("now") and LiveOps.open_banners().size() == 1)
		ok("a closed banner cannot be pulled", LiveOps.pull("old").is_empty() and LiveOps.last_error == "ended")
		var counted: int = int(LiveOps.pity_state("now")["since_top"])
		var three_pulls: Array = LiveOps.pull("now", 3)
		ok("banners in one pity group share the counter", three_pulls.size() == 3 and int(LiveOps.pity_state("old")["since_top"]) == counted + 3 and int(LiveOps.banner_state("old")["total"]) == 0 and int(LiveOps.banner_state("now")["total"]) == 3)
		LiveOps.data["banners"] = kept_banners
		var no_ads: Dictionary = await LiveOps.watch_ad({"currency": {"gems": 5}})
		LiveOps.ad_handler = func() -> bool: return true
		var gems_before: int = LiveOps.balance("gems")
		var first_ad: Dictionary = await LiveOps.watch_ad({"currency": {"gems": 5}}, 1)
		var second_ad: Dictionary = await LiveOps.watch_ad({"currency": {"gems": 5}}, 1)
		ok("an ad pays once up to the daily limit", no_ads["reason"] == "no_ads" and first_ad["ok"] and second_ad["reason"] == "limit" and LiveOps.balance("gems") == gems_before + 5)
		LiveOps.ad_handler = Callable()
	var kept_cast: Dictionary = H.cast
	H.cast = {"mira": {"name": "Mira", "voice_clips": [{"id": "hi", "title": "Hello", "path": ""}, {"id": "secret", "title": "Secret", "unlock": "never_seen_moment"}], "outfits": {"coat": {}, "gown": {"unlock": "never_seen_moment"}}}}
	var unlocked_all: bool = H.unlock_all_enabled()
	H.set_unlock_all(false)
	ok("voice clips list and lock like the music room", H.voice_ids() == ["mira/hi", "mira/secret"] and H.is_voice_unlocked("mira/hi") and not H.is_voice_unlocked("mira/secret") and H.voice_clip("mira/hi")["artist"] == "Mira")
	ok("the wardrobe only dresses what is unlocked", H.set_outfit("mira", "coat") and H.outfit("mira") == "coat" and not H.set_outfit("mira", "gown") and H.outfit("mira") == "coat" and H.set_outfit("mira", "") and H.outfit("mira") == "")
	var booth := KilnMusicRoom.new()
	booth.voices = true
	add_child(booth)
	ok("the voice room lists the clips", booth.find_child("Track_mira_hi", true, false) != null and booth.find_child("Track_mira_secret", true, false).disabled)
	booth.queue_free()
	H.set_unlock_all(unlocked_all)
	H.cast = kept_cast
	var marked: String = U.format_markup("[ruby=kan]word[/ruby] end")
	ok("ruby text puts the reading above the word", marked.contains("[cell][center][font_size=") and marked.contains("kan[/font_size]") and marked.ends_with(" end") and U.plain_text("[ruby=kan]word[/ruby]") == "word")
	ok("a skin changes the text box look", U.apply_skin({"font_size": 30, "border": "#00ff00"}) and int(U.skin["font_size"]) == 30 and str(U.skin["border"]) == "#00ff00" and str(U.skin["text"]) == "#ffffff")
	ok("an unknown skin is refused", not U.apply_skin("no such skin"))
	var look := KilnNarrationSkin.new()
	look.name = "t_look"
	look.font_size = 22
	ok("a look resource changes the text box", U.apply_skin(look) and int(U.skin["font_size"]) == 22 and U.skin_name == "t_look")
	U.apply_skin("")
	var tone: AudioStreamWAV = U.tone_stream()
	ok("the built-in voice blip is a real sound", tone.data.size() > 500 and tone.mix_rate == 22050)
	var toucher := KilnScenePlayer.new()
	add_child(toucher)
	toucher.load_def({"stages": [{"name": "T", "regions": [{"name": "head", "rect": [0.1, 0.1, 0.4, 0.4], "gesture": "tap"}, {"name": "round", "rect": [0.6, 0.6, 0.2, 0.2], "shape": "ellipse"}]}]})
	toucher.stage = 0
	var touched := []
	toucher.region_touched.connect(func(region: String, gesture: String) -> void: touched.append([region, gesture]))
	toucher.pointer("down", Vector2(0.2, 0.2))
	toucher.pointer("up", Vector2(0.2, 0.2))
	toucher.pointer("down", Vector2(0.9, 0.1))
	toucher.pointer("up", Vector2(0.9, 0.1))
	ok("a tap on a touch region fires it once", touched == [["head", "tap"]])
	ok("an ellipse region leaves its corners out", toucher.region_at(Vector2(0.7, 0.7)).get("name", "") == "round" and toucher.region_at(Vector2(0.605, 0.605)).is_empty())
	var turns: Array = KilnScenePlayer.pose_at([[0.0, [[0.0, 0.0, 0.0]]], [2.0, [[90.0, 0.0, 0.0]]]], 1.0, false)
	ok("a pose clip blends between its keys", turns.size() == 1 and absf((turns[0] as Quaternion).angle_to(Quaternion.IDENTITY) - PI / 4.0) < 0.01)
	toucher.queue_free()
	var maker := KilnCharacterCreator.new()
	maker.build_ui = false
	maker.parts_file = ""
	var layers := {"size": [8, 8], "parts": [{"id": "body", "choices": [{"name": "A"}, {"name": "B"}]}, {"id": "hat", "optional": true, "tint": true, "choices": [{"name": "Cap"}]}]}
	ok("the character creator reads its parts", maker.load_parts(layers) and maker.choices["hat"]["pick"] == -1)
	maker.step_choice("hat", 1)
	maker.step_choice("body", -1)
	ok("choices step and wrap", maker.choices["hat"]["pick"] == 0 and maker.choices["body"]["pick"] == 1)
	maker.step_choice("hat", 1)
	maker.set_choices({"body": {"pick": 7}, "hat": {"pick": 0, "tint": "ff0000"}})
	ok("saved choices come back and bad ones are ignored", maker.choices["body"]["pick"] == 1 and maker.choices["hat"]["tint"] == "ff0000")
	ok("a picture of the right size is composed", maker.compose_image().get_size() == Vector2i(8, 8))
	maker.free()
	var puppet := Node2D.new()
	var dot := Polygon2D.new()
	dot.polygon = PackedVector2Array([Vector2(0, 0), Vector2(40, 0), Vector2(40, 80), Vector2(0, 80)])
	puppet.add_child(dot)
	dot.owner = puppet
	var mover := AnimationPlayer.new()
	puppet.add_child(mover)
	mover.owner = puppet
	var library := AnimationLibrary.new()
	library.add_animation("idle", Animation.new())
	library.add_animation("talk", Animation.new())
	mover.add_animation_library("", library)
	var packed := PackedScene.new()
	packed.pack(puppet)
	puppet.free()
	ResourceSaver.save(packed, "user://puppet.tscn")
	var live: Texture2D = H.animated_portrait("user://puppet.tscn")
	H.portrait_talking(live, true)
	var actor: AnimationPlayer = H.get_children().filter(func(n: Node) -> bool: return n is SubViewport)[0].find_children("*", "AnimationPlayer", true, false)[0]
	var talking := actor.current_animation == "talk"
	H.portrait_talking(live, false)
	ok("an animated portrait talks while a line types and rests after", live != null and talking and actor.current_animation == "idle")
	await _goals_saves_and_safe_area()
	print("KITTEST DONE fails=", fails)


func _goals_saves_and_safe_area() -> void:
	var A = get_node("/root/KilnAchievements")
	var S = get_node("/root/KilnSave")
	var kept = A.list
	A.list = [{"id": "t_a", "tag": "story", "cond": {"switch": "t_never"}}, {"id": "t_b", "tag": "story", "cond": {"playtime": [">=", 0]}}, {"id": "t_c", "tag": "side", "cond": {"not": {"switch": "t_never"}}}, {"id": "t_d", "cond": {"achieved": "t_c"}}]
	A.check_all()
	A.check_all()
	ok("playtime, not and achieved rules", A.is_done("t_b") and A.is_done("t_c") and A.is_done("t_d") and not A.is_done("t_a"))
	var by_tag: Dictionary = A.percent_by_tag()
	ok("completion per tag", is_equal_approx(A.percent("story"), 0.5) and is_equal_approx(by_tag["side"], 1.0) and is_equal_approx(A.percent(), 0.75))
	A.list = kept
	var mine := Image.create(8, 6, false, Image.FORMAT_RGBA8)
	mine.fill(Color(1, 0, 0))
	ok("own slot picture taken", S.set_next_picture(mine) and S.save_game(7, {}))
	var stored := Image.load_from_file(S.thumb_file(7))
	ok("own slot picture kept", stored != null and stored.get_width() == 8 and stored.get_pixel(2, 2).r > 0.9)
	var rules := "user://t_autosave.json"
	var f := FileAccess.open(rules, FileAccess.WRITE)
	f.store_string(JSON.stringify({"autosave": {"every_minutes": 0.001, "on_quit": true}}))
	f.close()
	S.load_autosave_rules(rules)
	S.delete_slot(0)
	for i in 30:
		await get_tree().create_timer(0.02).timeout
		if S.has_slot(0):
			break
	ok("timed autosave", S.has_slot(0))
	S.autosave_every_minutes = 0.0
	S.delete_slot(0)
	S.notification(NOTIFICATION_WM_CLOSE_REQUEST)
	ok("autosave on closing the window", S.has_slot(0))
	S.autosave_on_quit = false
	S.delete_slot(0)
	S.set_setting("autosave", false, false)
	ok("player can turn autosave off", not S.autosave() and not S.has_slot(0))
	S.set_setting("autosave", true, false)
	S.thumbnails = false
	ok("save without thumbnails", S.save_game(7, {}) and not FileAccess.file_exists(S.thumb_file(7)))
	S.thumbnails = true
	ok("no temporary file left", not FileAccess.file_exists(S.slot_file(7) + ".tmp"))
	S.delete_slot(7)
	var box := Control.new()
	add_child(box)
	load("res://addons/kiln_touch/touch.gd").apply_safe_area(box, {"left": 40, "top": 20, "right": 0, "bottom": 10})
	ok("safe area applied to a control", box.offset_left > 0.0 and box.offset_top > 0.0 and box.offset_right == 0.0 and box.offset_bottom < 0.0)
	box.free()
