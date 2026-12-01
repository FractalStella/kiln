extends Node
## Kiln Kit: online client for the Kiln server (run it yourself: kiln-native --serve): accounts, cloud saves, rooms with message relay.
## Autoload name: KilnOnline. Config: res://kiln/online.json {"server": "http://127.0.0.1:8787", "poll_ms": 400}.
## HTTP polling works everywhere, including web builds; it suits turn-based and light co-op games.

signal logged_in(user: String)
signal room_message(room: String, from: String, data: Variant)
signal room_members(room: String, members: Array)

var server := ""
var token := ""
var user := ""
var poll_ms := 400
var _poll_rooms := {}


func _ready() -> void:
	if FileAccess.file_exists("res://kiln/online.json"):
		var p = JSON.parse_string(FileAccess.get_file_as_string("res://kiln/online.json"))
		if p is Dictionary:
			server = str(p.get("server", ""))
			poll_ms = int(p.get("poll_ms", 400))
	var env := OS.get_environment("KILN_TEST_SERVER")
	if env != "":
		server = env


## True when there is a session token.
func is_logged_in() -> bool:
	return token != ""


func _request(method: int, path: String, body: Variant = null, raw: PackedByteArray = PackedByteArray()) -> Dictionary:
	if server == "":
		return {"code": 0, "json": null, "body": PackedByteArray(), "headers": []}
	var req := HTTPRequest.new()
	add_child(req)
	var headers := PackedStringArray(["Accept: application/json"])
	if token != "":
		headers.append("Authorization: Bearer " + token)
	var payload := ""
	if body != null:
		headers.append("Content-Type: application/json")
		payload = JSON.stringify(body)
	var err: int
	if raw.size() > 0:
		headers.append("Content-Type: application/octet-stream")
		err = req.request_raw(server + path, headers, method, raw)
	else:
		err = req.request(server + path, headers, method, payload)
	if err != OK:
		req.queue_free()
		return {"code": 0, "json": null, "body": PackedByteArray(), "headers": []}
	var res: Array = await req.request_completed
	req.queue_free()
	var bytes: PackedByteArray = res[3]
	return {"code": int(res[1]), "json": JSON.parse_string(bytes.get_string_from_utf8()) if bytes.size() > 0 and (bytes[0] == 123 or bytes[0] == 91) else null, "body": bytes, "headers": res[2]}


## Creates an account and logs in. Returns true on success.
func register(name: String, password: String) -> bool:
	var r := await _request(HTTPClient.METHOD_POST, "/api/register", {"user": name, "pass": password})
	return _took_token(r, name)


## Logs in with a name and password. Returns true on success and emits logged_in.
func login(name: String, password: String) -> bool:
	var r := await _request(HTTPClient.METHOD_POST, "/api/login", {"user": name, "pass": password})
	return _took_token(r, name)


func _took_token(r: Dictionary, name: String) -> bool:
	if r["code"] == 200 and r["json"] is Dictionary and r["json"].has("token"):
		token = str(r["json"]["token"])
		user = name
		logged_in.emit(user)
		return true
	return false


## Forgets the session on this device.
func logout() -> void:
	token = ""
	user = ""


# ---- account, leaderboards, friends -------------------------------------------------
## Changes the account's password.
func change_password(old_password: String, new_password: String) -> bool:
	var r := await _request(HTTPClient.METHOD_POST, "/api/password", {"old": old_password, "new": new_password})
	return r["code"] == 200


## Keeps your best score per board. mode "high" (default) or "low" (times). Returns {best, rank, improved} or {}.
func submit_score(board: String, score: float, mode: String = "high") -> Dictionary:
	var r := await _request(HTTPClient.METHOD_POST, "/api/scores/" + board, {"score": score, "mode": mode})
	return r["json"] if r["code"] == 200 and r["json"] is Dictionary else {}


## The best scores of a board, as a list with the name and score of each.
func top_scores(board: String, limit: int = 10, mode: String = "high") -> Array:
	var r := await _request(HTTPClient.METHOD_GET, "/api/scores/%s?limit=%d&mode=%s" % [board, limit, mode])
	return r["json"]["top"] if r["code"] == 200 and r["json"] is Dictionary else []


## Sends a friend request by name.
func add_friend(name: String) -> bool:
	var r := await _request(HTTPClient.METHOD_POST, "/api/friends", {"name": name})
	return r["code"] == 200


## [{name, mutual}]; mutual means they added you back.
func friends() -> Array:
	var r := await _request(HTTPClient.METHOD_GET, "/api/friends")
	return r["json"] if r["code"] == 200 and r["json"] is Array else []


## Removes a friend.
func remove_friend(name: String) -> bool:
	var r := await _request(HTTPClient.METHOD_DELETE, "/api/friends/" + name)
	return r["code"] == 200


## Everything the server keeps about you (for a "download my data" button).
func export_my_data() -> Dictionary:
	var r := await _request(HTTPClient.METHOD_GET, "/api/export")
	return r["json"] if r["code"] == 200 and r["json"] is Dictionary else {}


## Deletes the account and everything stored for it (needs the password).
func delete_account(password: String) -> bool:
	var r := await _request(HTTPClient.METHOD_POST, "/api/delete-account", {"pass": password})
	if r["code"] == 200:
		logout()
		return true
	return false


# ---- cloud saves -----------------------------------------------------------------
## Lists the cloud save slots with their times.
func list_saves() -> Array:
	var r := await _request(HTTPClient.METHOD_GET, "/api/saves")
	return r["json"] if r["code"] == 200 and r["json"] is Array else []


## Uploads a local save slot to the cloud.
func upload_slot(slot: int) -> bool:
	var s := get_node_or_null("/root/KilnSave")
	if s == null or not s.has_slot(slot):
		return false
	var bytes := FileAccess.get_file_as_bytes(s.slot_file(slot))
	var r := await _request(HTTPClient.METHOD_PUT, "/api/saves/%d" % slot, null, bytes)
	return r["code"] == 200


## Downloads a cloud save slot over the local one.
func download_slot(slot: int) -> bool:
	var s := get_node_or_null("/root/KilnSave")
	var r := await _request(HTTPClient.METHOD_GET, "/api/saves/%d" % slot)
	if s == null or r["code"] != 200:
		return false
	var f := FileAccess.open(s.slot_file(slot), FileAccess.WRITE)
	if f == null:
		return false
	f.store_buffer(r["body"])
	f.close()
	return true


## Deletes a cloud save slot.
func delete_remote(slot: int) -> bool:
	var r := await _request(HTTPClient.METHOD_DELETE, "/api/saves/%d" % slot)
	return r["code"] == 200


## Newest wins: uploads when the local slot is newer than the cloud one, downloads when the cloud one is newer.
func sync_slot(slot: int) -> String:
	var s := get_node_or_null("/root/KilnSave")
	var remote := {}
	for e in await list_saves():
		if int(e.get("slot", -1)) == slot:
			remote = e
	var local_time := 0.0
	if s != null and s.has_slot(slot):
		local_time = FileAccess.get_modified_time(s.slot_file(slot))
	if remote.is_empty():
		return "uploaded" if local_time > 0.0 and await upload_slot(slot) else "nothing"
	if local_time > float(remote.get("updated", 0)) + 1.0:
		return "uploaded" if await upload_slot(slot) else "failed"
	if local_time < float(remote.get("updated", 0)) - 1.0:
		return "downloaded" if await download_slot(slot) else "failed"
	return "same"


# ---- rooms -----------------------------------------------------------------------
## Opens a room others can join. Returns its id, or "" on failure.
func create_room(room_name: String, max_players: int = 4) -> String:
	var r := await _request(HTTPClient.METHOD_POST, "/api/rooms", {"name": room_name, "max": max_players})
	return str(r["json"].get("id", "")) if r["code"] == 200 and r["json"] is Dictionary else ""


## The rooms that are open.
func list_rooms() -> Array:
	var r := await _request(HTTPClient.METHOD_GET, "/api/rooms")
	return r["json"] if r["code"] == 200 and r["json"] is Array else []


## Joins a room by id.
func join_room(id: String) -> bool:
	var r := await _request(HTTPClient.METHOD_POST, "/api/rooms/%s/join" % id, {})
	return r["code"] == 200


## Leaves a room and stops watching it.
func leave_room(id: String) -> void:
	_poll_rooms.erase(id)
	await _request(HTTPClient.METHOD_POST, "/api/rooms/%s/leave" % id, {})


## Sends a value to everyone in the room.
func send(id: String, data: Variant) -> bool:
	var r := await _request(HTTPClient.METHOD_POST, "/api/rooms/%s/send" % id, {"data": data})
	return r["code"] == 200


## Where the live socket listens. Empty means the port after the web one, ws or wss to match the server address.
var live_url := ""
var _sockets := {}


## The websocket address for live rooms on the server at [param web].
func live_address(web: String) -> String:
	if live_url != "":
		return live_url.trim_suffix("/")
	var secure := web.begins_with("https://")
	var rest := web.trim_prefix("https://").trim_prefix("http://").get_slice("/", 0)
	var host := rest
	var port := 443 if secure else 80
	var colon := rest.rfind(":")
	if colon > rest.rfind("]"):
		host = rest.left(colon)
		port = int(rest.substr(colon + 1))
	return "%s://%s:%d" % ["wss" if secure else "ws", host, port + 1]


## Opens a live socket to a room you joined: messages arrive at once through room_message. False if it cannot connect.
func open_socket(id: String, seconds: float = 8.0) -> bool:
	close_socket(id)
	var socket := WebSocketPeer.new()
	if socket.connect_to_url("%s/rooms/%s?token=%s" % [live_address(server), id, token]) != OK:
		return false
	var left := seconds
	while left > 0.0:
		socket.poll()
		if socket.get_ready_state() == WebSocketPeer.STATE_OPEN:
			_sockets[id] = socket
			_pump_socket(id)
			return true
		if socket.get_ready_state() == WebSocketPeer.STATE_CLOSED:
			return false
		await get_tree().create_timer(0.02).timeout
		left -= 0.02
	return false


## Sends a value over the live socket.
func send_live(id: String, data: Variant) -> bool:
	var socket: WebSocketPeer = _sockets.get(id)
	return socket != null and socket.get_ready_state() == WebSocketPeer.STATE_OPEN and socket.send_text(JSON.stringify(data)) == OK


## Closes the live socket of a room.
func close_socket(id: String) -> void:
	var socket: WebSocketPeer = _sockets.get(id)
	if socket != null:
		socket.close()
	_sockets.erase(id)


func _pump_socket(id: String) -> void:
	while _sockets.has(id) and is_inside_tree():
		var socket: WebSocketPeer = _sockets[id]
		socket.poll()
		while socket.get_available_packet_count() > 0:
			var message: Variant = JSON.parse_string(socket.get_packet().get_string_from_utf8())
			if message is Dictionary:
				room_message.emit(id, str(message.get("from", "")), message.get("data"))
		if socket.get_ready_state() == WebSocketPeer.STATE_CLOSED:
			_sockets.erase(id)
			break
		await get_tree().process_frame


## Fetches what arrived since `seq`. Returns {"messages": [...], "members": [...], "seq": last}.
func poll(id: String, since: int = 0) -> Dictionary:
	var r := await _request(HTTPClient.METHOD_GET, "/api/rooms/%s/poll?since=%d" % [id, since])
	if r["code"] != 200 or not (r["json"] is Dictionary):
		return {"messages": [], "members": [], "seq": since}
	var last := since
	for m in r["json"].get("messages", []):
		last = maxi(last, int(m.get("seq", 0)))
	return {"messages": r["json"].get("messages", []), "members": r["json"].get("members", []), "seq": last}


## Keeps polling a room and emits room_message for every new message.
func watch_room(id: String) -> void:
	if _poll_rooms.has(id):
		return
	_poll_rooms[id] = 0
	while _poll_rooms.has(id) and is_inside_tree():
		var p := await poll(id, int(_poll_rooms.get(id, 0)))
		if not _poll_rooms.has(id):
			break
		_poll_rooms[id] = p["seq"]
		room_members.emit(id, p["members"])
		for m in p["messages"]:
			room_message.emit(id, str(m.get("from", "")), m.get("data"))
		await get_tree().create_timer(float(poll_ms) / 1000.0).timeout
