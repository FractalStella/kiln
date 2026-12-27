extends "core.gd"

func _unshare_resources(n: Node):
	# A copy of a node must not share its built-in shapes, materials and curves with the original (or with another scene it was pasted from).
	for info in n.get_property_list():
		if info.type != TYPE_OBJECT or not (int(info.usage) & PROPERTY_USAGE_STORAGE) or info.name == "script":
			continue
		var v = n.get(info.name)
		if v is Resource and not (v is Script):
			var rp: String = v.resource_path
			var own: String = rp.get_slice("::", 0)
			# What a placed scene brings from its own file stays, or the copy would no longer follow that file.
			if n != scene and own != "" and own == n.scene_file_path:
				continue
			if rp == "" or (rp.contains("::") and (own.ends_with(".tscn") or own.ends_with(".scn"))):
				n.set(info.name, v.duplicate())
	if n.scene_file_path == "" or n == scene:
		for c in n.get_children():
			_unshare_resources(c)

# Whose the node and what is in it are. Taking it out of the tree takes that away, and what is nobody's is not saved.
func _owners(n: Node) -> Dictionary:
	var out := {n: n.owner}
	for d in _own_inside(n):
		out[d] = d.owner
	return out

func _record_call(label: String, target: Object, old_method: String, old_args: Array, new_method: String, new_args: Array):
	_record({"k": "call", "obj": target, "label": label, "old_method": old_method, "old_args": old_args, "new_method": new_method, "new_args": new_args})

func _record_prop(target: Object, prop, old, now, nomerge := false, res_only := false):
	_record({"k": "prop", "obj": target, "name": prop, "old": old, "new": now, "nomerge": nomerge, "res_only": res_only})

# What an object keeps in its file, by property.
func _state(o: Object) -> Dictionary:
	var out := {}
	for info in o.get_property_list():
		if int(info.usage) & PROPERTY_USAGE_STORAGE and info.name != "script":
			var value = o.get(info.name)
			out[info.name] = value.duplicate() if value is Array or value is Dictionary else value
	return out

# One undo step for everything that changed in `o` since `before`, its _state then (take a property out of it to leave that out). `res_only`: the change is in a resource file, not in the scene.
func _record_state(label: String, o: Object, before: Dictionary, nomerge := false, res_only := false):
	var old := {}
	var now := {}
	var after := _state(o)
	for prop in after:
		if before.has(prop) and before[prop] != after[prop]:
			old[prop] = before[prop]
			now[prop] = after[prop]
	if not now.is_empty():
		_record({"k": "state", "obj": o, "label": label, "old": old, "new": now, "nomerge": nomerge, "res_only": res_only})

const ANCHOR_PROPS: Array = ["anchor_left", "anchor_top", "anchor_right", "anchor_bottom", "offset_left", "offset_top", "offset_right", "offset_bottom", "grow_horizontal", "grow_vertical"]
# Setting a preset writes the anchors, offsets and growth, so these come after it both on the way back and on the way forward.
# It also turns layout_mode to anchors, so an undo (last to first) puts the mode back after the preset.
const LAYOUT_PROPS: Array = ANCHOR_PROPS + ["layout_mode", "anchors_preset"] + ANCHOR_PROPS
# What a container also sets on what is in it.
const PLACE_PROPS: Array = ["rotation", "scale"] + LAYOUT_PROPS

# Where a screen part stands. Taking it out of its parent forgets some of it, and a container writes over the rest.
func _place_of(n: Node) -> Dictionary:
	var out := {}
	if n is Control:
		for prop in PLACE_PROPS:
			out[prop] = n.get(prop)
	return out

func _put_in_place(n: Node, place: Dictionary):
	if not place.is_empty():
		for prop in PLACE_PROPS:
			n.set(prop, place[prop])

# Puts a node under another one, at a place among its children (-1: last). `stay`: it keeps its place in the world.
func _put_under(n: Node, to: Node, at := -1, stay := false):
	var kept = n.global_transform if stay and (n is Node2D or n is Node3D) else null
	var owners := _owners(n)
	# It gets another name where a node there already has its own.
	var old_name := n.name
	var gone := _rm(n)
	to.add_child(n, true)
	for d in owners:
		d.owner = scene
	if at >= 0:
		to.move_child(n, mini(at, to.get_child_count() - 1))
	_record({"k": "reparent", "node": n, "old_parent": gone["parent"], "old_idx": gone["idx"], "new_parent": to, "new_idx": n.get_index(), "owners": owners, "old_name": old_name, "new_name": n.name, "old_place": gone["place"]})
	if kept != null and n.global_transform != kept:
		var before = n.transform
		n.global_transform = kept
		_record_prop(n, "transform", before, n.transform, true)

func _anim_restore(an: Animation, snapshot: Animation):
	while an.get_track_count() > 0:
		an.remove_track(0)
	for i in snapshot.get_track_count():
		snapshot.copy_track(i, an)
	an.length = snapshot.length
	an.loop_mode = snapshot.loop_mode
	an.step = snapshot.step

func _record_anim(an: Animation, before: Animation):
	_record_call("animation", self, "_anim_restore", [an, before], "_anim_restore", [an, an.duplicate(true)])

var records_made := 0

func _path_snapshot() -> Dictionary:
	var props := []
	var tracks := []
	if scene == null:
		return {"props": props, "tracks": tracks}
	var all := [scene]
	_desc(scene, all)
	for x in all:
		if x != scene and x.owner != scene:
			continue
		for p in x.get_property_list():
			if not (p.usage & PROPERTY_USAGE_STORAGE):
				continue
			if p.type == TYPE_NODE_PATH:
				var np: NodePath = x.get(p.name)
				var t = _path_target(x, np)
				if t != null:
					props.append([x, p.name, t, np.get_concatenated_subnames(), -1])
			elif p.type == TYPE_ARRAY:
				var arr = x.get(p.name)
				if arr is Array:
					for i in arr.size():
						if arr[i] is NodePath:
							var t2 = _path_target(x, arr[i])
							if t2 != null:
								props.append([x, p.name, t2, arr[i].get_concatenated_subnames(), i])
		if x is AnimationMixer:
			var root = x.get_node_or_null(x.root_node)
			if root == null:
				continue
			for lib_name in x.get_animation_library_list():
				var lib: AnimationLibrary = x.get_animation_library(lib_name)
				if lib == null or (lib.resource_path != "" and not lib.resource_path.contains("::")):
					continue
				for anim_name in lib.get_animation_list():
					var anim: Animation = lib.get_animation(anim_name)
					if anim == null or (anim.resource_path != "" and not anim.resource_path.contains("::")):
						continue
					for i in anim.get_track_count():
						var tp: NodePath = anim.track_get_path(i)
						var t3 = _path_target(root, tp)
						if t3 != null:
							tracks.append([anim, i, t3, tp.get_concatenated_subnames(), root])
	return {"props": props, "tracks": tracks}

func _path_target(from: Node, np: NodePath):
	if np.is_empty() or np.is_absolute() or np.get_name_count() == 0:
		return null
	var names := PackedStringArray()
	for i in np.get_name_count():
		names.append(str(np.get_name(i)))
	return from.get_node_or_null(NodePath("/".join(names)))

func _path_with(from: Node, to: Node, sub: String) -> NodePath:
	var text := str(from.get_path_to(to))
	if sub != "":
		text += ":" + sub
	return NodePath(text)

func _path_fix(snap: Dictionary) -> Array:
	var out := []
	for e in snap["props"]:
		var x = e[0]
		var t = e[2]
		if not is_instance_valid(x) or not is_instance_valid(t) or not x.is_inside_tree() or not t.is_inside_tree():
			continue
		var now := _path_with(x, t, e[3])
		if e[4] < 0:
			var old = x.get(e[1])
			if old != now:
				x.set(e[1], now)
				out.append({"k": "prop", "obj": x, "name": e[1], "old": old, "new": now, "nomerge": true})
		else:
			var old_arr: Array = x.get(e[1])
			if e[4] < old_arr.size() and old_arr[e[4]] != now:
				var arr: Array = old_arr.duplicate()
				arr[e[4]] = now
				x.set(e[1], arr)
				out.append({"k": "prop", "obj": x, "name": e[1], "old": old_arr, "new": arr, "nomerge": true})
	for e in snap["tracks"]:
		var anim: Animation = e[0]
		var t = e[2]
		var root = e[4]
		if not is_instance_valid(t) or not is_instance_valid(root) or not t.is_inside_tree() or not root.is_inside_tree():
			continue
		var before: NodePath = anim.track_get_path(e[1])
		var now := _path_with(root, t, e[3])
		if before != now:
			anim.track_set_path(e[1], now)
			out.append({"k": "call", "obj": anim, "old_method": "track_set_path", "old_args": [e[1], before], "new_method": "track_set_path", "new_args": [e[1], now]})
	return out

func _paths_follow(made_before: int, snap: Dictionary):
	var fixes := _path_fix(snap)
	if fixes.is_empty():
		return
	var done := []
	var count := mini(records_made - made_before, undo_stack.size())
	for i in count:
		done.push_front(undo_stack.pop_back())
	done.append_array(fixes)
	records_made = made_before
	_record({"k": "multi", "entries": done})

# Whether a change goes on where the last one was, like the next moment of a drag: the two are one undo step.
# Not across a save, so undo can go back to what was saved.
func _goes_on(last: Dictionary, entry: Dictionary) -> bool:
	return last["step"] != saved_step and entry["k"] in ["prop", "state"] and last["k"] == entry["k"] and last["obj"] == entry["obj"] and last.get("name") == entry.get("name") and last.get("label") == entry.get("label") and entry["t"] - int(last.get("t", 0)) < 500

# The same property of the same nodes, changed again at once: a value that is being dragged.
func _all_go_on(last: Dictionary, entry: Dictionary) -> bool:
	if last["k"] != "multi" or last["step"] == saved_step or last["entries"].size() != entry["entries"].size() or entry["t"] - int(last["t"]) >= 500:
		return false
	for i in entry["entries"].size():
		var old: Dictionary = last["entries"][i]
		var new: Dictionary = entry["entries"][i]
		if new["k"] != "prop" or old["k"] != "prop" or new.get("nomerge", false) or old["obj"] != new["obj"] or old["name"] != new["name"]:
			return false
	return true

func _record(entry: Dictionary):
	entry["t"] = Time.get_ticks_msec()
	steps_made += 1
	entry["step"] = steps_made
	redo_stack.clear()
	if undo_stack.size() > 0 and entry["k"] == "multi" and _all_go_on(undo_stack[-1], entry):
		var before: Dictionary = undo_stack[-1]
		for i in entry["entries"].size():
			before["entries"][i]["new"] = entry["entries"][i]["new"]
		before["t"] = entry["t"]
		before["step"] = entry["step"]
		return
	if undo_stack.size() > 0 and not entry.get("nomerge", false) and _goes_on(undo_stack[-1], entry):
		var last: Dictionary = undo_stack[-1]
		if entry["k"] == "state":
			last["old"].merge(entry["old"])
			last["new"].merge(entry["new"], true)
		else:
			last["new"] = entry["new"]
		last["t"] = entry["t"]
		last["step"] = entry["step"]
		return
	records_made += 1
	undo_stack.append(entry)

const MOST_STEPS := 200

# After a call, not while it records: thousands of changes may become one step at its end.
func _drop_old_steps(reply: Dictionary):
	if undo_stack.size() > MOST_STEPS and reply.has("undo_n"):
		reply["undo_n"] = MOST_STEPS
	while undo_stack.size() > MOST_STEPS:
		var dropped: Dictionary = undo_stack.pop_front()
		if not dropped.get("res_only", false):
			dropped_step = dropped["step"]

func _rm(n: Node) -> Dictionary:
	var e := {"k": "tree", "node": n, "present": true}
	_toggle(e)
	return e

func _added(n: Node) -> Dictionary:
	return {"k": "tree", "node": n, "parent": n.get_parent(), "idx": n.get_index(), "present": true}

func _adopt(parent: Node, n: Node) -> Dictionary:
	parent.add_child(n, true)
	n.owner = scene
	_record(_added(n))
	return _ok({"path": _path(n)})

func _adopt_at(parent: Node, n: Node, at: String) -> Dictionary:
	if at != "" and "position" in n:
		n.set("position", str_to_var(at))
	return _adopt(parent, n)

func _toggle(e: Dictionary):
	var n: Node = e["node"]
	if e["present"]:
		var p: Node = n.get_parent()
		e["parent"] = p
		e["idx"] = n.get_index()
		e["owners"] = _owners(n)
		e["place"] = _place_of(n)
		p.remove_child(n)
		e["present"] = false
	else:
		var p: Node = e["parent"]
		p.add_child(n, true)
		p.move_child(n, min(int(e["idx"]), p.get_child_count() - 1))
		for d in e["owners"]:
			d.owner = e["owners"][d]
		_put_in_place(n, e["place"])
		e["present"] = true

# The animated sprite that plays in the view, and the animation and frame the scene keeps for it.
var playing_sprite := {}

func _sprite_rest():
	if not playing_sprite.is_empty() and is_instance_valid(playing_sprite["node"]):
		var n = playing_sprite["node"]
		n.stop()
		n.animation = playing_sprite["animation"]
		n.set_frame_and_progress(playing_sprite["frame"], playing_sprite["progress"])
	playing_sprite = {}

func _sprite_play(n: Node, animation: StringName):
	_sprite_rest()
	playing_sprite = {"node": n, "animation": n.animation, "frame": n.frame, "progress": n.frame_progress}
	n.play(animation)

# The map that is being painted on, and how it was before.
var stroke := {}

func _begin_stroke(n: Node):
	if stroke.is_empty() or stroke["node"] != n:
		_end_stroke()
		stroke = {"node": n, "before": _state(n)}

# The undo step of what was painted. The end of a stroke can get lost, so the next one, a save and an undo end it too; painting on begins a new one.
func _end_stroke():
	if not stroke.is_empty() and is_instance_valid(stroke["node"]):
		_record_state("tiles", stroke["node"], stroke["before"], true)
	stroke = {}

# Before a save, an undo or a redo: what only plays goes back to rest, what was painted becomes a step.
func _settle():
	_sprite_rest()
	_end_stroke()

func _api_undo(_a):
	_settle()
	if undo_stack.is_empty():
		return _ok()
	var e: Dictionary = undo_stack.pop_back()
	_apply(e, true)
	loose_changes += 1
	redo_stack.append(e)
	return _ok()

func _api_clear_redo(_a):
	redo_stack.clear()
	return _ok()

func _api_redo(_a):
	_settle()
	if redo_stack.is_empty():
		return _ok()
	var e: Dictionary = redo_stack.pop_back()
	_apply(e, false)
	loose_changes += 1
	# The next change is a step of its own.
	e["t"] = 0
	undo_stack.append(e)
	return _ok()

func _apply(e: Dictionary, backwards: bool):
	match e["k"]:
		"prop":
			var value = e["old"] if backwards else e["new"]
			if e["obj"] is Node and e["name"] == "name":
				kiln_tools.put_name(e["obj"], value)
			else:
				e["obj"].set(e["name"], value)
		"state":
			var values: Dictionary = e["old"] if backwards else e["new"]
			var others := _state(e["obj"])
			for prop in values:
				e["obj"].set(prop, values[prop])
			# Setting one can change another: new frames send a sprite to its first one.
			for prop in others:
				if not values.has(prop) and e["obj"].get(prop) != others[prop]:
					e["obj"].set(prop, others[prop])
		"tree":
			_toggle(e)
		"reparent":
			var n: Node = e["node"]
			var p: Node = e["old_parent"] if backwards else e["new_parent"]
			var i: int = e["old_idx"] if backwards else e["new_idx"]
			var owners: Dictionary = e["owners"] if e.has("owners") else _owners(n)
			var back: bool = backwards or not e.has("owners")
			# Without an old place it only went to another spot in the same parent, so it stands where it stood.
			var place: Dictionary = _place_of(n) if not e.has("old_place") else (e["old_place"] if backwards else {})
			n.get_parent().remove_child(n)
			if e.has("old_name") and e["old_name"] != e["new_name"]:
				kiln_tools.put_name(n, e["old_name"] if backwards else e["new_name"])
			p.add_child(n, true)
			for d in owners:
				d.owner = owners[d] if back else scene
			p.move_child(n, min(i, p.get_child_count() - 1))
			_put_in_place(n, place)
		"multi":
			var list: Array = e["entries"]
			if backwards:
				for i in range(list.size() - 1, -1, -1):
					_apply(list[i], true)
			else:
				for sub in list:
					_apply(sub, false)
		"call":
			var method: String = e["old_method"] if backwards else e["new_method"]
			var args: Array = e["old_args"] if backwards else e["new_args"]
			e["obj"].callv(method, args)

func _entry_label(e: Dictionary) -> String:
	var k: String = str(e.get("k", ""))
	if k == "prop":
		var o = e["obj"]
		if not is_instance_valid(o):
			return "Change"
		var who: String = str(o.name) if o is Node else str(o.get_class())
		return "Set " + str(e["name"]).replace("_", " ") + " of " + who
	if k == "tree":
		var n = e["node"]
		var nm: String = str(n.name) if is_instance_valid(n) else "part"
		return ("Add " if e["present"] else "Delete ") + nm
	if k == "reparent":
		return "Move " + (str(e["node"].name) if is_instance_valid(e["node"]) else "part")
	if k == "multi":
		return str(e.get("label", "Layout change"))
	if k == "call" or k == "state":
		return "Edit " + str(e.get("label", "settings"))
	return k

func _api_history(_a):
	var out: Array = []
	for e in undo_stack:
		out.append(_entry_label(e))
	return {"undo": out, "redo": redo_stack.size()}

func _owned_by(n: Node, by: Node) -> Array:
	var all := []
	_desc(n, all)
	return all.filter(func(d): return d.owner == by)

# What an editor script added to the open scene is saved with it.
func _own_branch(n: Node):
	for c in n.get_children():
		if c.owner == null:
			c.owner = scene
		if c.scene_file_path == "":
			_own_branch(c)

func _ml_do(n: Node, list: Array):
	n.scene_file_path = ""
	for d in list:
		d.owner = scene

func _ml_undo(n: Node, f: String, list: Array):
	for d in list:
		d.owner = n
	n.scene_file_path = f

# Everything recorded since `made_before` (records_made then) becomes one undo step.
func _one_step(made_before: int, label := "Layout change"):
	var count := mini(records_made - made_before, undo_stack.size())
	# _paths_follow may have made it one step already, without a name.
	if count == 1 and undo_stack[-1]["k"] == "multi" and not undo_stack[-1].has("label"):
		undo_stack[-1]["label"] = label
	if count < 2:
		return
	var done: Array = undo_stack.slice(-count)
	undo_stack.resize(undo_stack.size() - count)
	records_made = made_before
	_record({"k": "multi", "entries": done, "label": label})
