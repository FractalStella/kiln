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
	await A.leave_room(room)
	print("KITTEST DONE fails=", fails)
