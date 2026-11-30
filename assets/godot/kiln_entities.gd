extends Node3D
## Kiln level entities: triggers, kill zones, teleports, ladders, doors, moving platforms, buttons, pickups, checkpoints,
## sounds, enemy spawns and relays, built from `data` (written by Kiln on export) when the level starts.
## Listen to kiln_event for your own logic: kiln_event.connect(func(name, source): print(name)).
## The player is any node in the "player" group, or any CharacterBody3D.

signal kiln_event(name: String, source: Node)
signal picked_up(item: String, amount: float)

@export_multiline var data := "[]"
var _by_name := {}
var _checkpoint: Variant = null
var _start: Variant = null
var _buttons: Array = []

func _ready() -> void:
	var list: Variant = JSON.parse_string(data)
	if typeof(list) != TYPE_ARRAY:
		push_warning("Kiln: entity data could not be read")
		return
	for e in list:
		_by_name[e["name"]] = e
	for e in list:
		_build(e)
	await get_tree().process_frame
	var p := _player()
	if p != null:
		_start = p.global_position

func _player() -> Node3D:
	var g := get_tree().get_nodes_in_group("player")
	if g.size() > 0 and g[0] is Node3D:
		return g[0]
	return _find_body(get_tree().current_scene)

func _find_body(n: Node) -> Node3D:
	if n == null:
		return null
	if n is CharacterBody3D:
		return n
	for c in n.get_children():
		var r := _find_body(c)
		if r != null:
			return r
	return null

func _xf(e: Dictionary) -> Transform3D:
	var m: Array = e["xf"]
	return Transform3D(Vector3(m[0], m[1], m[2]), Vector3(m[3], m[4], m[5]), Vector3(m[6], m[7], m[8]), Vector3(m[9], m[10], m[11]))

func _p(e: Dictionary, k: String, d: Variant = null) -> Variant:
	var p: Dictionary = e.get("p", {})
	return p.get(k, d)

func _v3(a: Variant) -> Vector3:
	if a is Array and a.size() >= 3:
		return Vector3(a[0], a[1], a[2])
	return Vector3.ZERO

func _is_player(b: Node) -> bool:
	return b.is_in_group("player") or b is CharacterBody3D

func _area(e: Dictionary, grow: Vector3 = Vector3.ZERO) -> Area3D:
	var a := Area3D.new()
	a.name = String(e["name"]).validate_node_name()
	var s := CollisionShape3D.new()
	if e.has("size"):
		var b := BoxShape3D.new()
		b.size = _v3(e["size"]) + grow
		s.shape = b
	else:
		var sp := SphereShape3D.new()
		sp.radius = float(_p(e, "radius", 1.0))
		s.shape = sp
	a.add_child(s)
	add_child(a)
	a.global_transform = _xf(e)
	return a

func _build(e: Dictionary) -> void:
	var cls: String = e["cls"]
	match cls:
		"Trigger", "KillZone", "Teleport", "Ladder", "Checkpoint", "Pickup":
			if cls == "Pickup":
				e["radius"] = 0.6
			var a := _area(e)
			e["node"] = a
			a.body_entered.connect(func(b: Node3D) -> void: _enter(e, b))
			a.body_exited.connect(func(b: Node3D) -> void: _exit(e, b))
			if cls == "Pickup":
				var mi := MeshInstance3D.new()
				var sm := SphereMesh.new()
				sm.radius = 0.25
				sm.height = 0.5
				mi.mesh = sm
				a.add_child(mi)
		"Door", "Platform", "Button":
			var n := get_node_or_null(NodePath(String(e.get("node", "")))) as Node3D
			if n == null:
				push_warning("Kiln: no node for " + String(e["name"]))
				return
			e["node"] = n
			e["home"] = n.position
			var off := _v3(_p(e, "move", [0, 0, 0]))
			var pb := n.get_parent() as Node3D
			e["away"] = n.position + (pb.global_transform.basis.inverse() * off if pb != null else off)
			e["open"] = false
			if cls == "Door" and _p(e, "auto", true):
				var near := _area(e, Vector3(3, 0.5, 3))
				near.body_entered.connect(func(b: Node3D) -> void:
					if _is_player(b):
						_door(e, true))
			elif cls == "Platform":
				e["paused"] = not _p(e, "start", true)
				_platform(e)
			elif cls == "Button":
				_buttons.append(e)
		"Sound":
			var s := AudioStreamPlayer3D.new()
			s.name = String(e["name"]).validate_node_name()
			var path: String = _p(e, "sound", "")
			if path != "" and ResourceLoader.exists(path):
				var st: AudioStream = load(path)
				if _p(e, "loop", true):
					if st is AudioStreamWAV:
						st.loop_mode = AudioStreamWAV.LOOP_FORWARD
						st.loop_end = int(st.get_length() * st.mix_rate)
					elif "loop" in st:
						st.set("loop", true)
				s.stream = st
			s.volume_db = float(_p(e, "volume", 0.0))
			s.max_distance = float(_p(e, "range", 20.0))
			add_child(s)
			s.global_transform = _xf(e)
			e["node"] = s
			if _p(e, "autoplay", true) and s.stream != null:
				s.play()
		_:
			var m := Marker3D.new()
			m.name = String(e["name"]).validate_node_name()
			var p: Dictionary = e.get("p", {})
			for k in p:
				m.set_meta(k, p[k])
			m.set_meta("kiln_class", cls)
			add_child(m)
			m.global_transform = _xf(e)
			e["node"] = m

func _enter(e: Dictionary, b: Node3D) -> void:
	if not _is_player(b):
		return
	match String(e["cls"]):
		"Trigger":
			if e.get("fired", false) and _p(e, "once", true):
				return
			e["fired"] = true
			var d := float(_p(e, "delay", 0.0))
			if d > 0.0:
				await get_tree().create_timer(d).timeout
			var ev: String = _p(e, "event", "")
			if ev != "":
				kiln_event.emit(ev, e["node"])
			_fire(e["targets"])
		"KillZone":
			_respawn(b)
		"Teleport":
			var t: Variant = _first_target(e)
			if t != null:
				b.global_transform = Transform3D(_xf(t).basis, _xf(t).origin)
				if "velocity" in b:
					b.set("velocity", Vector3.ZERO)
		"Ladder":
			b.set_meta("kiln_ladder", float(_p(e, "speed", 3.0)))
		"Checkpoint":
			_checkpoint = _xf(e).origin
			kiln_event.emit("checkpoint", e["node"])
		"Pickup":
			var a: Area3D = e["node"]
			if not a.visible:
				return
			picked_up.emit(String(_p(e, "item", "coin")), float(_p(e, "amount", 1.0)))
			kiln_event.emit("pickup:" + String(_p(e, "item", "coin")), a)
			a.visible = false
			a.set_deferred("monitoring", false)
			var r := float(_p(e, "respawn", 0.0))
			if r > 0.0:
				await get_tree().create_timer(r).timeout
				a.visible = true
				a.set_deferred("monitoring", true)

func _exit(e: Dictionary, b: Node3D) -> void:
	if String(e["cls"]) == "Ladder" and b.has_meta("kiln_ladder"):
		b.remove_meta("kiln_ladder")

func _first_target(e: Dictionary) -> Variant:
	for n in e["targets"]:
		if _by_name.has(n):
			return _by_name[n]
	return null

func _respawn(b: Node3D) -> void:
	var at: Variant = _checkpoint if _checkpoint != null else _start
	if at != null:
		b.global_position = at
	if "velocity" in b:
		b.set("velocity", Vector3.ZERO)
	kiln_event.emit("died", b)

func _fire(names: Array) -> void:
	for n in names:
		if _by_name.has(n):
			_activate(_by_name[n])

func _activate(t: Dictionary) -> void:
	match String(t["cls"]):
		"Door":
			_door(t, not t.get("open", false))
		"Platform":
			t["paused"] = not t.get("paused", false)
		"Sound":
			var s: AudioStreamPlayer3D = t.get("node")
			if s != null:
				s.play()
		"Relay":
			await get_tree().create_timer(float(_p(t, "delay", 1.0))).timeout
			_fire(t["targets"])
		"Trigger", "Button":
			_fire(t["targets"])
		"EnemySpawn":
			kiln_event.emit("spawn", t.get("node"))
		"Pickup":
			var a: Area3D = t.get("node")
			if a != null:
				a.visible = true
				a.set_deferred("monitoring", true)
		_:
			kiln_event.emit("activate:" + String(t["name"]), t.get("node"))

func _door(e: Dictionary, open: bool) -> void:
	var n: Node3D = e.get("node")
	if n == null or e.get("open", false) == open:
		return
	e["open"] = open
	var to: Vector3 = e["away"] if open else e["home"]
	var dist := n.position.distance_to(to)
	var tw := create_tween()
	tw.tween_property(n, "position", to, dist / max(float(_p(e, "speed", 2.0)), 0.01))
	var wait := float(_p(e, "wait", 3.0))
	if open and wait >= 0.0:
		await tw.finished
		await get_tree().create_timer(wait).timeout
		_door(e, false)

func _platform(e: Dictionary) -> void:
	var n: Node3D = e["node"]
	var speed: float = max(float(_p(e, "speed", 2.0)), 0.01)
	var wait := float(_p(e, "wait", 1.0))
	var t: float = Vector3(e["home"]).distance_to(e["away"]) / speed
	while is_inside_tree():
		for to in [e["away"], e["home"]]:
			while e.get("paused", false):
				await get_tree().physics_frame
			var tw := create_tween().set_process_mode(Tween.TWEEN_PROCESS_PHYSICS)
			tw.tween_property(n, "position", to, t)
			await tw.finished
			if wait > 0.0:
				await get_tree().create_timer(wait).timeout

func _unhandled_input(ev: InputEvent) -> void:
	if not (ev is InputEventKey and ev.pressed and not ev.echo and ev.keycode == KEY_E):
		return
	var p := _player()
	if p == null:
		return
	for b in _buttons:
		var n: Node3D = b["node"]
		if n.global_position.distance_to(p.global_position) <= float(_p(b, "range", 2.5)) + _v3(b.get("size", [0, 0, 0])).length() * 0.5:
			if b.get("fired", false) and _p(b, "once", false):
				continue
			b["fired"] = true
			var ev_name: String = _p(b, "event", "")
			if ev_name != "":
				kiln_event.emit(ev_name, n)
			_fire(b["targets"])
			var tw := create_tween()
			tw.tween_property(n, "position", b["home"] - n.basis.z * 0.04, 0.08)
			tw.tween_property(n, "position", b["home"], 0.12)
