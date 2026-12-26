extends "thumbs.gd"

var scene_path := ""

var scene_stash := {}
var stash_order := []
const STASH_LIMIT := 12

func _drop_stash(path: String):
	if not scene_stash.has(path):
		return
	var kept: Dictionary = scene_stash[path]
	if is_instance_valid(kept["scene"]):
		kept["scene"].free()
	scene_stash.erase(path)
	stash_order.erase(path)

# The buses belong to the project, not to one scene: kept with a scene, undoing there would also take back what was changed since.
func _forget_buses(steps: Array):
	steps.assign(steps.filter(func(step): return step.get("old_method") != "_restore_buses"))

func _stash_current():
	_forget_buses(undo_stack)
	_forget_buses(redo_stack)
	if scene == null or scene_path == "" or dirty or scene_lacks or (undo_stack.is_empty() and redo_stack.is_empty()):
		return
	_drop_stash(scene_path)
	view.remove_child(scene)
	scene_stash[scene_path] = {"scene": scene, "packed": scene_packed, "undo": undo_stack.duplicate(), "redo": redo_stack.duplicate(), "time": FileAccess.get_modified_time(scene_path), "deps": _instanced_times(scene)}
	stash_order.append(scene_path)
	scene = null
	while stash_order.size() > STASH_LIMIT:
		_drop_stash(stash_order[0])

func _take_stash(path: String) -> bool:
	if not scene_stash.has(path):
		return false
	var kept: Dictionary = scene_stash[path]
	if FileAccess.get_modified_time(path) != kept["time"] or not is_instance_valid(kept["scene"]) or _instanced_times(kept["scene"]) != kept.get("deps", {}):
		_drop_stash(path)
		return false
	scene = kept["scene"]
	scene_packed = kept["packed"]
	undo_stack.assign(kept["undo"])
	redo_stack.assign(kept["redo"])
	# Only a scene with nothing to save is kept.
	dirty = false
	scene_stash.erase(path)
	stash_order.erase(path)
	return true

func _clear_scene():
	_free_pristine()
	if scene != null:
		view.remove_child(scene)
		scene.queue_free()
		scene = null
	# Held on to, it would be what the engine gives for this file, also when the file has changed since.
	scene_packed = null
	undo_stack.clear()
	redo_stack.clear()
	dirty = false

# Files it names were missing when it was read: it is read again next time, not kept.
var scene_lacks := false

# Arguments: the scene, then "fresh" (do not take the kept one) and "anyway" (also when parts of it could not be imported).
func _api_open(a):
	var path := str(a[0])
	var fresh: bool = a.has("fresh")
	var waiting := _parts_to_import(path)
	if not waiting.is_empty() and not a.has("anyway"):
		return _ok({"waiting": waiting})
	var own := _parts_of(path)
	var missing := own.filter(func(part): return not ResourceLoader.exists(part) and not FileAccess.file_exists(part))
	# Saving this scene does not change the scenes in it, which name the others.
	var unread := waiting.filter(func(part): return own.has(part))
	if scene != null and scene_path != str(a[0]):
		_stash_current()
	_clear_scene()
	scene_lacks = not (missing.is_empty() and waiting.is_empty())
	if fresh:
		_drop_stash(str(a[0]))
	if _take_stash(str(a[0])):
		scene_path = a[0]
		_apply_2d_override()
		view.add_child(scene)
		capture = "KilnQuad" if _composite() else "KilnView"
		_setup_cam()
		return _ok({"root": str(scene.name), "is3d": scene is Node3D, "isui": scene is Control, "inherited": _inherited(), "missing": missing, "unread": unread})
	var ps = load(a[0])
	if ps == null or not (ps is PackedScene):
		return _err("Could not load " + str(a[0]))
	var inherited: bool = ps.get_state().get_base_scene_state() != null
	if inherited:
		scene = _edit_instantiate(ps, PackedScene.GEN_EDIT_STATE_MAIN_INHERITED)
	else:
		scene = _edit_instantiate(ps, PackedScene.GEN_EDIT_STATE_MAIN)
	scene_path = a[0]
	scene_packed = ps
	_apply_2d_override()
	view.add_child(scene)
	capture = "KilnQuad" if _composite() else "KilnView"
	_setup_cam()
	return _ok({"root": str(scene.name), "is3d": scene is Node3D, "isui": scene is Control, "inherited": inherited, "missing": missing, "unread": unread})

func _api_new(a):
	if not ClassDB.class_exists(a[1]) or not ClassDB.can_instantiate(a[1]):
		return _err("Unknown node type " + str(a[1]))
	var n: Node = ClassDB.instantiate(a[1])
	n.name = a[2]
	if n is Control:
		n.set_anchors_preset(Control.PRESET_FULL_RECT)
	DirAccess.make_dir_recursive_absolute(ProjectSettings.globalize_path(a[0]).get_base_dir())
	var ps := PackedScene.new()
	ps.pack(n)
	var printing := Engine.print_error_messages
	Engine.print_error_messages = false
	var e := ResourceSaver.save(ps, a[0])
	Engine.print_error_messages = printing
	n.free()
	if e != OK:
		return _err("Could not save: " + error_string(e))
	return _api_open([a[0]])

var pristine := {}

func _free_pristine():
	for key in pristine:
		if is_instance_valid(pristine[key]):
			pristine[key].free()
	pristine.clear()

func _api_recovery_save(a):
	if scene == null or not dirty:
		return _ok()
	var path := str(a[0])
	var folder := path.get_base_dir()
	DirAccess.make_dir_recursive_absolute(folder)
	if not FileAccess.file_exists(folder.path_join(".gdignore")):
		var mark := FileAccess.open(folder.path_join(".gdignore"), FileAccess.WRITE)
		if mark != null:
			mark.close()
	var ps := PackedScene.new()
	var e := ps.pack(scene)
	if e == OK:
		var printing := Engine.print_error_messages
		# Saving a text scene to a new path makes Godot print a false 'Parse Error'.
		Engine.print_error_messages = false
		e = ResourceSaver.save(ps, path)
		Engine.print_error_messages = printing
	if e != OK:
		return _err("Could not keep a recovery copy: " + error_string(e))
	return _ok()

func _api_recovery_open(a):
	var out = _api_open([str(a[1]), "fresh"] + a.slice(2))
	if out.has("waiting"):
		out["copy"] = str(a[1])
		return out
	if scene == null or scene_path != str(a[1]):
		return out
	scene_path = str(a[0])
	dirty = true
	return out

func _api_res_moved(a):
	var done := 0
	for pair in a[0]:
		var old := str(pair[0])
		if not ResourceLoader.has_cached(old):
			continue
		var r: Resource = ResourceLoader.get_cached_ref(old)
		if r != null:
			r.take_over_path(str(pair[1]))
			done += 1
	return _ok({"moved": done})

func _api_rename_connections(a):
	if scene == null:
		return _ok({"count": 0})
	var old := str(a[0])
	var new_name := str(a[1])
	var script_res := str(a[2])
	var count := 0
	var all := [scene]
	_desc(scene, all)
	for n in all:
		for sig in n.get_signal_list():
			for c in n.get_signal_connection_list(sig["name"]):
				var cb: Callable = c["callable"]
				var target = cb.get_object()
				if cb.get_method() != old or target == null or cb.get_bound_arguments_count() > 0:
					continue
				if script_res != "" and (target.get_script() == null or target.get_script().resource_path != script_res):
					continue
				var flags: int = c["flags"]
				n.disconnect(sig["name"], cb)
				n.connect(sig["name"], Callable(target, new_name), flags)
				count += 1
	if count > 0:
		dirty = true
	return _ok({"count": count})

func _api_set_scene_path(a):
	_drop_stash(str(a[0]))
	if scene_path == str(a[0]):
		scene_path = str(a[1])
	return _ok()

func _api_save(a):
	if scene == null:
		return _err("No scene open")
	_settle()
	var path := scene_path
	if a != null and a.size() > 0:
		path = a[0]
	var ps := PackedScene.new()
	var e := ps.pack(scene)
	if e != OK:
		return _err("Could not pack the scene: " + error_string(e))
	e = ResourceSaver.save(ps, path)
	if e != OK:
		return _err("Could not save: " + error_string(e))
	scene_path = path
	dirty = false
	scene_lacks = false
	_write_thumb(path)
	return _ok()

func _api_placeholder(a):
	var n = _node(a[0])
	if n == null or n == scene or n.scene_file_path == "":
		return _err("Not an instanced scene")
	var on: bool = a[1]
	n.set_scene_instance_load_placeholder(on)
	_record({"k": "call", "obj": n, "old_method": "set_scene_instance_load_placeholder", "old_args": [not on], "new_method": "set_scene_instance_load_placeholder", "new_args": [on]})
	return _ok()

func _upgrade_walk(dir: String, out: Array) -> void:
	var d := DirAccess.open(dir)
	if d == null:
		return
	for f in d.get_files():
		if f.get_extension() in ["tscn", "tres", "scn", "res"]:
			out.append(dir.path_join(f))
	for sub in d.get_directories():
		if not sub.begins_with(".") and sub != "addons" and sub != "builds":
			_upgrade_walk(dir.path_join(sub), out)

## Loads and saves every scene and resource so they are written in this engine's format.
func _api_upgrade_project(_a):
	var files: Array = []
	_upgrade_walk("res://", files)
	var saved := 0
	var failed: Array = []
	for path in files:
		var res := ResourceLoader.load(path, "", ResourceLoader.CACHE_MODE_IGNORE)
		if res == null:
			failed.append(path)
			continue
		if ResourceSaver.save(res, path) == OK:
			saved += 1
		else:
			failed.append(path)
	var msg := "Upgraded %d file(s)" % saved
	if not failed.is_empty():
		msg += "; %d could not be read: %s" % [failed.size(), ", ".join(failed.slice(0, 3))]
	return _ok({"msg": msg})

func _api_close(_a):
	_clear_scene()
	scene_path = ""
	return _ok()

# Whether a value from a list is this node. The engine complains when it compares a node with a number, or a freed one.
func _is_node(value, n: Node) -> bool:
	return typeof(value) == TYPE_OBJECT and is_instance_valid(value) and value == n

func _move_refs(from: Node, to: Node):
	for sig in from.get_signal_list():
		for c in from.get_signal_connection_list(sig["name"]):
			if not (int(c["flags"]) & CONNECT_PERSIST) or not to.has_signal(sig["name"]):
				continue
			from.disconnect(sig["name"], c["callable"])
			if not to.is_connected(sig["name"], c["callable"]):
				to.connect(sig["name"], c["callable"], int(c["flags"]))
	var everyone := [scene]
	_desc(scene, everyone)
	for m in everyone:
		if m == from:
			continue
		for sig in m.get_signal_list():
			for c in m.get_signal_connection_list(sig["name"]):
				var cb: Callable = c["callable"]
				if cb.get_object() != from or not (int(c["flags"]) & CONNECT_PERSIST):
					continue
				var moved := Callable(to, cb.get_method())
				if cb.get_bound_arguments_count() > 0:
					moved = moved.bindv(cb.get_bound_arguments())
				m.disconnect(sig["name"], cb)
				m.connect(sig["name"], moved, int(c["flags"]))
		if m != scene and m.owner != scene:
			continue
		for p in m.get_property_list():
			if not (p.usage & PROPERTY_USAGE_STORAGE):
				continue
			if p.type == TYPE_OBJECT and m.get(p.name) == from:
				m.set(p.name, to)
			elif p.type == TYPE_ARRAY:
				var arr = m.get(p.name)
				if arr is Array and arr.any(_is_node.bind(from)):
					var copy: Array = arr.duplicate()
					for i in copy.size():
						if _is_node(copy[i], from):
							copy[i] = to
					m.set(p.name, copy)

# Puts a new node where another one is, with what was in it, as one undo step.
func _swap_node(from: Node, to: Node):
	to.name = from.name
	var places := {}
	for part in [from] + from.get_children():
		places[part] = _place_of(part)
	_ct_swap(from, to)
	_record({"k": "call", "obj": self, "old_method": "_ct_swap", "old_args": [to, from, places], "new_method": "_ct_swap", "new_args": [from, to]})

# `places`: where the screen parts go back to, by node.
func _ct_swap(from: Node, to: Node, places := {}):
	var parent: Node = from.get_parent()
	var idx: int = from.get_index()
	var owned := _owned_by(from, scene)
	for c in from.get_children():
		from.remove_child(c)
		to.add_child(c)
	parent.remove_child(from)
	parent.add_child(to, true)
	parent.move_child(to, idx)
	if from == scene:
		scene = to
		to.scene_file_path = from.scene_file_path
		from.scene_file_path = ""
	else:
		to.owner = scene
	for d in owned:
		d.owner = scene
	for part in places:
		_put_in_place(part, places[part])
	# Last: it only follows what the scene owns.
	_move_refs(from, to)

func _swap_root(new_root: Node, old_root: Node, old_parent: Node, _index: int):
	var owned := _owned_by(old_root, old_root)
	old_parent.remove_child(new_root)
	view.remove_child(old_root)
	view.add_child(new_root)
	new_root.add_child(old_root)
	scene = new_root
	new_root.scene_file_path = old_root.scene_file_path
	old_root.scene_file_path = ""
	new_root.owner = null
	old_root.owner = new_root
	for d in owned:
		if d != new_root:
			d.owner = new_root

func _unswap_root(new_root: Node, old_root: Node, old_parent: Node, index: int):
	var owned := _owned_by(new_root, new_root)
	new_root.remove_child(old_root)
	view.remove_child(new_root)
	view.add_child(old_root)
	old_parent.add_child(new_root)
	old_parent.move_child(new_root, index)
	scene = old_root
	old_root.scene_file_path = new_root.scene_file_path
	new_root.scene_file_path = ""
	old_root.owner = null
	new_root.owner = old_root
	for d in owned:
		if d != old_root:
			d.owner = old_root

func _inherited() -> bool:
	return scene_packed != null and scene_packed.get_state().get_base_scene_state() != null

func _api_make_root(a):
	var n = _node(a[0])
	if n == null or n == scene:
		return _err("Pick a node below the root")
	if n.owner != scene or n.scene_file_path != "":
		return _err("A node from another scene cannot become the root. Use Unlink from the original first")
	if _inherited():
		return _err("The root of an inherited scene cannot change")
	var old_root: Node = scene
	var old_parent: Node = n.get_parent()
	var index: int = n.get_index()
	var snap := _path_snapshot()
	var made := records_made
	_swap_root(n, old_root, old_parent, index)
	_record_call("make root", self, "_unswap_root", [n, old_root, old_parent, index], "_swap_root", [n, old_root, old_parent, index])
	_paths_follow(made, snap)
	sel_paths = []
	return _ok()

func _api_change_type(a):
	var n = _node(a[0])
	if n == null:
		return _err("No node")
	if n == scene and _inherited():
		return _err("The root of an inherited scene cannot change")
	var why := _fixed(n)
	if why != "":
		return _err(why)
	if n != scene and n.get_children().any(func(c): return c.owner == n):
		return _err("A placed scene cannot change its type. Use Unlink from the original first")
	var cls: String = a[1]
	if not ClassDB.class_exists(cls) or not ClassDB.can_instantiate(cls) or not ClassDB.is_parent_class(cls, "Node"):
		return _err("Not a node type: " + cls)
	var nn: Node = ClassDB.instantiate(cls)
	var scr = n.get_script()
	if scr != null and ClassDB.is_parent_class(cls, scr.get_instance_base_type()):
		nn.set_script(scr)
	for p in nn.get_property_list():
		if not (p.usage & PROPERTY_USAGE_STORAGE) or p.name in ["name", "owner", "scene_file_path", "script"]:
			continue
		if p.name in n and typeof(n.get(p.name)) == p.type:
			nn.set(p.name, n.get(p.name))
	for g in n.get_groups():
		if not str(g).begins_with("_"):
			nn.add_to_group(g, true)
	for m in n.get_meta_list():
		nn.set_meta(m, n.get_meta(m))
	_swap_node(n, nn)
	return _ok({"path": _path(nn)})

func _api_save_branch(a):
	var n = _node(a[0])
	if n == null:
		return _err("No node")
	var ps := PackedScene.new()
	var e: int
	if n == scene:
		# As it is open: a copy of a scene's root is made from its file, without what is not saved yet.
		_settle()
		e = ps.pack(scene)
	else:
		var d := _edit_duplicate(n)
		d.scene_file_path = ""
		_own_copy(d, _own_paths(n), d)
		e = ps.pack(d)
		d.free()
	if e == OK:
		e = ResourceSaver.save(ps, a[1])
	if e != OK:
		return _err("Could not save: " + error_string(e))
	if a.size() > 2 and bool(a[2]) and n != scene:
		var from := _brought_by(n)
		if from != "":
			return _err("Saved as " + str(a[1]).get_file() + ", but not put back here: " + str(n.name) + " comes from " + from + ". Change it there")
		var ps2 = ResourceLoader.load(str(a[1]), "PackedScene", ResourceLoader.CACHE_MODE_REPLACE)
		if ps2 is PackedScene:
			var inst: Node = _edit_instantiate(ps2)
			var parent: Node = n.get_parent()
			var idx: int = n.get_index()
			var nm: StringName = n.name
			_move_refs(n, inst)
			var gone := _rm(n)
			inst.name = nm
			parent.add_child(inst, true)
			parent.move_child(inst, idx)
			inst.owner = scene
			var added := _added(inst)
			var refs := {"k": "call", "obj": self, "old_method": "_move_refs", "old_args": [inst, n], "new_method": "_move_refs", "new_args": [n, inst]}
			_record({"k": "multi", "entries": [refs, gone, added]})
			return _ok({"path": _path(inst)})
	return _ok()

func _api_merge(a):
	var parent = _node(a[0])
	var ps = load(a[1])
	if parent == null or ps == null or not (ps is PackedScene):
		return _err("Could not merge " + str(a[1]))
	var inst: Node = _edit_instantiate(ps)
	var out := []
	var entries := []
	for c in inst.get_children():
		var d := _place_copy(c, _own_paths(c), parent)
		entries.append(_added(d))
		out.append(_path(d))
	inst.free()
	if entries.size() > 0:
		_record({"k": "multi", "entries": entries})
	return _ok({"paths": out})

func _api_editable(a):
	var n = _node(a[0])
	if n == null or n == scene or n.scene_file_path == "":
		return _err("Not an instanced scene")
	var v: bool = a[1]
	scene.set_editable_instance(n, v)
	_record({"k": "call", "obj": scene, "old_method": "set_editable_instance", "old_args": [n, not v], "new_method": "set_editable_instance", "new_args": [n, v]})
	return _ok()

func _api_make_local(a):
	var n = _node(a[0])
	if n == null or n == scene or n.scene_file_path == "":
		return _err("Not an instanced scene")
	var why := _fixed(n)
	if why != "":
		return _err(why)
	var f: String = n.scene_file_path
	var all := []
	_desc(n, all)
	var list := []
	for d in all:
		if d.owner == n:
			list.append(d)
	scene.set_editable_instance(n, false)
	_ml_do(n, list)
	_record({"k": "call", "obj": self, "old_method": "_ml_undo", "old_args": [n, f, list], "new_method": "_ml_do", "new_args": [n, list]})
	return _ok()
