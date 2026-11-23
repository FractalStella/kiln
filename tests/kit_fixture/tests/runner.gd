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
	var U = get_node("/root/KilnUI")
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
	ok("hub loads", H.moments.size() == 3 and H.cast.size() == 2)
	ok("tags hide moment", H.visible_ids() == ["cg_a", "cg_c"] and not H.is_visible("cg_b"))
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
	print("KITTEST DONE fails=", fails)
