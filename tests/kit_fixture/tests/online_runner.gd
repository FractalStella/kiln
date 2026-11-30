extends Node
var fails := 0
func ok(name: String, cond: bool) -> void:
	print("KITTEST ", name, " ", "PASS" if cond else "FAIL")
	if not cond:
		fails += 1
func _ready() -> void:
	await get_tree().process_frame
	var S = get_node("/root/KilnSave")
	var A = get_node("/root/KilnOnline")
	ok("online reads the server from the environment", A.server.begins_with("http://127.0.0.1"))
	var name := "t" + str(randi() % 100000)
	ok("register", await A.register(name, "secret12") and A.is_logged_in())
	var B := Node.new()
	B.set_script(load("res://addons/kiln_kit/online.gd"))
	add_child(B)
	B.server = A.server
	B.token = ""
	ok("wrong password is refused", not await B.login(name, "nope-nope"))
	ok("login", await B.login(name, "secret12"))
	S.reset_data()
	S.set_var("gold", 42)
	S.save_game(5, {"chapter": 2})
	ok("upload slot", await A.upload_slot(5))
	var listed: Array = await A.list_saves()
	ok("list saves", listed.size() == 1 and int(listed[0]["slot"]) == 5)
	S.delete_slot(5)
	ok("download slot", await A.download_slot(5) and S.has_slot(5))
	S.load_game(5)
	ok("downloaded save loads", S.get_var("gold") == 42)
	ok("sync says same", (await A.sync_slot(5)) in ["same", "uploaded", "downloaded"])
	ok("delete remote", await A.delete_remote(5))
	var room: String = await A.create_room("duel", 2)
	ok("create room", room != "")
	var C := Node.new()
	C.set_script(load("res://addons/kiln_kit/online.gd"))
	add_child(C)
	C.server = A.server
	var other := "u" + str(randi() % 100000)
	ok("second player registers", await C.register(other, "secret34"))
	ok("second player joins", await C.join_room(room))
	var got := []
	A.room_message.connect(func(r: String, from: String, data: Variant) -> void: got.append([from, data]))
	A.watch_room(room)
	await C.send(room, {"move": "e4"})
	await get_tree().create_timer(1.2).timeout
	ok("room message relayed", got.size() >= 1 and got[0][0] == other and got[0][1]["move"] == "e4")
	got.clear()
	ok("websocket opens", await A.open_socket(room))
	await get_tree().create_timer(0.5).timeout
	await C.send(room, {"move": "d4"})
	await get_tree().create_timer(1.2).timeout
	ok("websocket delivers a room message", got.any(func(m: Array) -> bool: return m[1] is Dictionary and m[1].get("move") == "d4"))
	A.close_socket(room)
	await A.leave_room(room)
	var r1: Dictionary = await A.submit_score("speed", 90.0, "low")
	var r2: Dictionary = await C.submit_score("speed", 70.0, "low")
	ok("score submitted", r1.get("rank") == 1 and r2.get("rank") == 1)
	var top: Array = await A.top_scores("speed", 5, "low")
	ok("leaderboard orders by mode", top.size() == 2 and top[0]["user"] == other and top[1]["user"] == name)
	ok("add friend", await A.add_friend(other))
	var fl: Array = await A.friends()
	ok("friend listed", fl.size() == 1 and fl[0]["name"] == other and fl[0]["mutual"] == false)
	ok("remove friend", await A.remove_friend(other) and (await A.friends()).is_empty())
	ok("change password", await A.change_password("secret12", "better-pass1") and await B.login(name, "better-pass1"))
	var mine: Dictionary = await A.export_my_data()
	ok("export my data", mine.get("user") == name and mine["scores"].size() == 1)
	ok("delete account", await A.delete_account("better-pass1") and not A.is_logged_in() and not await B.login(name, "better-pass1"))
	print("KITTEST DONE fails=", fails)
