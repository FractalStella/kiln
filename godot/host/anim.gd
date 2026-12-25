extends "seltools.gd"

func _player(path: String) -> AnimationPlayer:
	var n = _node(path)
	return n if n is AnimationPlayer else null

func _api_anims(a):
	var p := _player(a[0])
	if p == null:
		return _err("Not an AnimationPlayer")
	var out := []
	for nm in p.get_animation_list():
		var an: Animation = p.get_animation(nm)
		var tracks := []
		for i in an.get_track_count():
			var keys := []
			var vals := []
			var trs := []
			for k in an.track_get_key_count(i):
				keys.append(an.track_get_key_time(i, k))
				var kind: int = an.track_get_type(i)
				var kv = null if kind == Animation.TYPE_AUDIO else an.track_get_key_value(i, k)
				vals.append(float(kv) if typeof(kv) == TYPE_FLOAT or typeof(kv) == TYPE_INT else null)
				trs.append(an.track_get_key_transition(i, k))
			var texts := []
			var handles := []
			for k in an.track_get_key_count(i):
				texts.append(_key_text(an, i, k))
				if an.track_get_type(i) == Animation.TYPE_BEZIER:
					vals[k] = an.bezier_track_get_key_value(i, k)
					var left: Vector2 = an.bezier_track_get_key_in_handle(i, k)
					var right: Vector2 = an.bezier_track_get_key_out_handle(i, k)
					handles.append([left.x, left.y, right.x, right.y])
			var kind_now: int = an.track_get_type(i)
			var track := {"p": str(an.track_get_path(i)), "t": kind_now, "k": keys, "kv": vals, "kt": trs, "s": texts, "h": handles, "on": an.track_is_enabled(i), "interp": an.track_get_interpolation_type(i)}
			if kind_now == Animation.TYPE_VALUE:
				track["update"] = an.value_track_get_update_mode(i)
			tracks.append(track)
		out.append({"n": str(nm), "len": an.length, "loop": an.loop_mode != Animation.LOOP_NONE, "loop_mode": an.loop_mode, "step": an.step, "tracks": tracks})
	var libraries := []
	for library_name in p.get_animation_library_list():
		var library: AnimationLibrary = p.get_animation_library(library_name)
		var names := []
		for item in library.get_animation_list():
			names.append(str(item))
		libraries.append({"name": str(library_name), "path": library.resource_path, "anims": names})
	return _ok({"anims": out, "libraries": libraries, "autoplay": p.autoplay, "root_motion": str(p.root_motion_track)})

func _key_text(an: Animation, track: int, key: int) -> String:
	match an.track_get_type(track):
		Animation.TYPE_METHOD:
			return str(an.method_track_get_name(track, key)) + " " + var_to_str(an.method_track_get_params(track, key)).replace("\n", " ")
		Animation.TYPE_BEZIER:
			return str(an.bezier_track_get_key_value(track, key))
		Animation.TYPE_AUDIO:
			var stream = an.audio_track_get_key_stream(track, key)
			return stream.resource_path if stream != null else ""
		Animation.TYPE_ANIMATION:
			return str(an.animation_track_get_key_animation(track, key))
	return var_to_str(an.track_get_key_value(track, key)).replace("\n", " ")

func _anim_of(a: Array) -> Animation:
	var p := _player(a[0])
	return p.get_animation(a[1]) if p != null and p.has_animation(a[1]) else null

func _api_anim_add_track(a):
	var an := _anim_of(a)
	var p := _player(a[0])
	var target = _node(a[3])
	if an == null or target == null:
		return _err("Pick an animation and a node")
	var kind: int = int(a[2])
	var base: String = str(p.get_node(p.root_node).get_path_to(target))
	var extra: String = str(a[4]).strip_edges()
	var path: String = base
	if kind == Animation.TYPE_VALUE or kind == Animation.TYPE_BEZIER or kind == Animation.TYPE_BLEND_SHAPE:
		if extra == "":
			return _err("Type the property or blend shape name")
		path = base + ":" + extra
	elif extra != "" and (kind == Animation.TYPE_POSITION_3D or kind == Animation.TYPE_ROTATION_3D or kind == Animation.TYPE_SCALE_3D):
		path = base + ":" + extra
	if kind in [Animation.TYPE_POSITION_3D, Animation.TYPE_ROTATION_3D, Animation.TYPE_SCALE_3D] and not (target is Node3D):
		return _err("That track type needs a 3D node")
	if kind == Animation.TYPE_BLEND_SHAPE and not (target is MeshInstance3D):
		return _err("Blend shape tracks need a mesh node")
	if kind == Animation.TYPE_AUDIO and not (target is AudioStreamPlayer or target is AudioStreamPlayer2D or target is AudioStreamPlayer3D):
		return _err("Audio tracks need a sound player node")
	if kind == Animation.TYPE_ANIMATION and not (target is AnimationPlayer):
		return _err("Animation tracks need another animator node")
	if an.find_track(NodePath(path), kind) >= 0:
		return _err("That track is already there")
	var index: int = an.add_track(kind)
	an.track_set_path(index, NodePath(path))
	_record_call("track", self, "_anim_drop_track", [an, path, kind], "_anim_add_back", [an, path, kind])
	return _ok()

func _anim_drop_track(an: Animation, path: String, kind: int):
	var index: int = an.find_track(NodePath(path), kind)
	if index >= 0:
		an.remove_track(index)

func _anim_add_back(an: Animation, path: String, kind: int):
	an.track_set_path(an.add_track(kind), NodePath(path))

func _api_anim_track(a):
	var an := _anim_of(a)
	var index: int = int(a[2])
	if an == null or index < 0 or index >= an.get_track_count():
		return _err("No such track")
	var action: String = a[3]
	var before: Animation = an.duplicate(true)
	if action == "remove":
		an.remove_track(index)
	elif action == "enabled":
		an.track_set_enabled(index, bool(a[4]))
	elif action == "interp":
		an.track_set_interpolation_type(index, int(a[4]))
	elif action == "update":
		an.value_track_set_update_mode(index, int(a[4]))
	elif action == "move":
		var to := clampi(int(a[4]), 0, an.get_track_count() - 1)
		# In Godot "up" is towards the end of the list.
		while index > to:
			an.track_move_down(index)
			index -= 1
		while index < to:
			an.track_move_up(index)
			index += 1
	_record_anim(an, before)
	return _ok()

# a = [player, animation, skeleton, seconds, which of "position", "rotation" and "scale"]: a key for every bone as it stands now.
func _api_bone_keys(a):
	var p := _player(a[0])
	var n = _node(a[2])
	if p == null or not p.has_animation(a[1]) or not (n is Skeleton3D):
		return _err("Open an animation in the Animation tab first")
	var an: Animation = p.get_animation(a[1])
	var before: Animation = an.duplicate(true)
	var at := str(p.get_node(p.root_node).get_path_to(n))
	for i in n.get_bone_count():
		var path := NodePath(at + ":" + n.get_bone_name(i))
		for part in a[4]:
			var kind: int = {"position": Animation.TYPE_POSITION_3D, "rotation": Animation.TYPE_ROTATION_3D, "scale": Animation.TYPE_SCALE_3D}[part]
			var track := an.find_track(path, kind)
			if track < 0:
				track = an.add_track(kind)
				an.track_set_path(track, path)
			an.call(part + "_track_insert_key", track, float(a[3]), n.call("get_bone_pose_" + part, i))
	_record_anim(an, before)
	return _ok()

# Keys the tracks a[2] at one time; none of them when one cannot be keyed.
func _api_anim_insert(a):
	var an := _anim_of(a)
	if an == null:
		return _err("No animation")
	var before: Animation = an.duplicate(true)
	for track in a[2]:
		var reply = _anim_insert_raw([a[0], a[1], track, a[3], a[4]])
		if reply is Dictionary and reply.get("ok") == false:
			_anim_restore(an, before)
			return reply
	_record_anim(an, before)
	return _ok()

func _anim_insert_raw(a):
	var an := _anim_of(a)
	var p := _player(a[0])
	var index: int = int(a[2])
	if an == null or index < 0 or index >= an.get_track_count():
		return _err("No such track")
	var time: float = float(a[3])
	var text: String = str(a[4]).strip_edges()
	var path: NodePath = an.track_get_path(index)
	var target = p.get_node(p.root_node).get_node_or_null(NodePath(str(path.get_concatenated_names())))
	var property: String = str(path.get_concatenated_subnames())
	var kind: int = an.track_get_type(index)
	if kind != Animation.TYPE_AUDIO and kind != Animation.TYPE_METHOD and kind != Animation.TYPE_ANIMATION and target == null:
		return _err("The node of this track is gone")
	match kind:
		Animation.TYPE_VALUE:
			an.track_insert_key(index, time, str_to_var(text) if text != "" else target.get_indexed(NodePath(property)))
		Animation.TYPE_BEZIER:
			var number: float = float(text) if text != "" else float(target.get_indexed(NodePath(property)))
			an.bezier_track_insert_key(index, time, number, Vector2(-0.15, 0), Vector2(0.15, 0))
		Animation.TYPE_POSITION_3D:
			an.position_track_insert_key(index, time, str_to_var(text) if text != "" else (target.get_bone_pose_position(target.find_bone(property)) if property != "" and target is Skeleton3D else target.position))
		Animation.TYPE_ROTATION_3D:
			an.rotation_track_insert_key(index, time, str_to_var(text) if text != "" else (target.get_bone_pose_rotation(target.find_bone(property)) if property != "" and target is Skeleton3D else target.quaternion))
		Animation.TYPE_SCALE_3D:
			an.scale_track_insert_key(index, time, str_to_var(text) if text != "" else (target.get_bone_pose_scale(target.find_bone(property)) if property != "" and target is Skeleton3D else target.scale))
		Animation.TYPE_BLEND_SHAPE:
			an.blend_shape_track_insert_key(index, time, float(text) if text != "" else float(target.get("blend_shapes/" + property)))
		Animation.TYPE_METHOD:
			if text == "":
				return _err("Type the method name, with any values after it")
			var name: String = text.get_slice(" ", 0)
			var rest: String = text.substr(name.length()).strip_edges()
			var args = str_to_var(rest) if rest.begins_with("[") else []
			an.track_insert_key(index, time, {"method": StringName(name), "args": args if args is Array else []})
		Animation.TYPE_AUDIO:
			var stream = load(text) if text.begins_with("res://") else null
			if not (stream is AudioStream):
				return _err("Pick a sound file")
			an.audio_track_insert_key(index, time, stream)
		Animation.TYPE_ANIMATION:
			if text == "":
				return _err("Type the name of the animation to play")
			an.animation_track_insert_key(index, time, StringName(text))
	return _ok()

func _api_anim_key_value(a):
	var an := _anim_of(a)
	var index: int = int(a[2])
	var key: int = int(a[3])
	if an == null or index >= an.get_track_count() or key >= an.track_get_key_count(index):
		return _err("No such key")
	var time: float = an.track_get_key_time(index, key)
	var transition: float = an.track_get_key_transition(index, key)
	var kind: int = an.track_get_type(index)
	if kind == Animation.TYPE_BEZIER:
		var kept: Animation = an.duplicate(true)
		an.bezier_track_set_key_value(index, key, float(a[4]))
		_record_anim(an, kept)
		return _ok()
	if kind == Animation.TYPE_METHOD or kind == Animation.TYPE_AUDIO or kind == Animation.TYPE_ANIMATION:
		var whole: Animation = an.duplicate(true)
		an.track_remove_key(index, key)
		var reply = _anim_insert_raw([a[0], a[1], index, time, a[4]])
		if reply is Dictionary and reply.get("ok") == false:
			_anim_restore(an, whole)
		else:
			_record_anim(an, whole)
		return reply
	var value = str_to_var(str(a[4]))
	if value == null:
		return _err("Could not read that value")
	var old = an.track_get_key_value(index, key)
	an.track_set_key_value(index, key, value)
	an.track_set_key_transition(index, key, transition)
	_record_call("keys", an, "track_set_key_value", [index, key, old], "track_set_key_value", [index, key, value])
	return _ok()

func _api_anim_handle(a):
	var an := _anim_of(a)
	var index: int = int(a[2])
	var key: int = int(a[3])
	if an == null or index >= an.get_track_count() or an.track_get_type(index) != Animation.TYPE_BEZIER:
		return _err("Not a bezier track")
	var handle := Vector2(a[5], a[6])
	var before: Animation = an.duplicate(true)
	if str(a[4]) == "in":
		an.bezier_track_set_key_in_handle(index, key, Vector2(minf(handle.x, 0.0), handle.y))
	else:
		an.bezier_track_set_key_out_handle(index, key, Vector2(maxf(handle.x, 0.0), handle.y))
	_record_anim(an, before)
	return _ok()

func _api_anim_settings(a):
	var p := _player(a[0])
	if p == null:
		return _err("Not an AnimationPlayer")
	var key: String = a[2]
	if key == "autoplay":
		_record(_prop_entry(p, "autoplay", str(a[3])))
	elif key == "root_motion":
		_record(_prop_entry(p, "root_motion_track", NodePath(str(a[3]))))
	else:
		var an := _anim_of(a)
		if an == null:
			return _err("No animation")
		var before: Animation = an.duplicate(true)
		if key == "loop":
			an.loop_mode = int(a[3])
		elif key == "step":
			an.step = float(a[3])
		_record_anim(an, before)
	return _ok()

# A library with a file of its own is saved at every change.
func _own_library(library: AnimationLibrary):
	if library.resource_path != "" and not library.resource_path.contains("::"):
		ResourceSaver.save(library, library.resource_path)

# Puts an animation in a library, or takes out the one with that name when `an` is null.
func _library_put(library: AnimationLibrary, item: StringName, an: Animation):
	if an != null:
		library.add_animation(item, an)
	else:
		library.remove_animation(item)
	_own_library(library)

func _library_rename(library: AnimationLibrary, from: StringName, to: StringName):
	library.rename_animation(from, to)
	_own_library(library)

# Does _library_put and records it.
# What the engine refuses in the name of an animation or a library.
func _bad_name(name: String) -> bool:
	for c in ["/", ":", ",", "["]:
		if name.contains(c):
			return true
	return false

const BAD_NAME := "A name cannot have / : , or ["

func _library_change(library: AnimationLibrary, item: StringName, an: Animation):
	var old: Animation = library.get_animation(item) if library.has_animation(item) else null
	_library_put(library, item, an)
	_record_call("animations", self, "_library_put", [library, item, old], "_library_put", [library, item, an])

func _api_anim_library(a):
	var p := _player(a[0])
	if p == null:
		return _err("Not an AnimationPlayer")
	var action: String = a[1]
	var library_name := StringName(str(a[2]))
	var item := StringName(str(a[3]))
	var value: String = str(a[4])
	if (action in ["add", "load"] and _bad_name(library_name)) or (action in ["rename", "rename_library"] and _bad_name(value)):
		return _err(BAD_NAME)
	if action == "add":
		if p.has_animation_library(library_name):
			return _err("A library with that name is already here")
		_add_library(p, library_name, AnimationLibrary.new())
	elif action == "load":
		var found = load(value)
		if not (found is AnimationLibrary):
			return _err("That file is not an animation library")
		if p.has_animation_library(library_name):
			return _err("A library with that name is already here")
		_add_library(p, library_name, found)
	else:
		if not p.has_animation_library(library_name):
			return _err("No such library")
		var library: AnimationLibrary = p.get_animation_library(library_name)
		if action == "remove":
			p.remove_animation_library(library_name)
			_record_call("animations", p, "add_animation_library", [library_name, library], "remove_animation_library", [library_name])
		elif action == "save":
			var error: int = ResourceSaver.save(library, value)
			if error != OK:
				return _err("Could not save: " + error_string(error))
			library.take_over_path(value)
			# The scene now points at the file. A file that was written cannot be undone.
			dirty = true
		elif action == "rename_library":
			if p.has_animation_library(StringName(value)):
				return _err("A library with that name is already here")
			p.rename_animation_library(library_name, StringName(value))
			_record_call("animations", p, "rename_animation_library", [StringName(value), library_name], "rename_animation_library", [library_name, StringName(value)])
		elif action == "delete" and library.has_animation(item):
			_library_change(library, item, null)
		elif action == "rename" and library.has_animation(item) and value != "" and not library.has_animation(value):
			_library_rename(library, item, StringName(value))
			_record_call("animations", self, "_library_rename", [library, StringName(value), item], "_library_rename", [library, item, StringName(value)])
		elif action == "duplicate" and library.has_animation(item):
			var copy := str(item) + "_copy"
			while library.has_animation(copy):
				copy += "_copy"
			_library_change(library, StringName(copy), library.get_animation(item).duplicate(true))
		elif action == "move" and library.has_animation(item) and p.has_animation_library(StringName(value)):
			var target: AnimationLibrary = p.get_animation_library(StringName(value))
			if target.has_animation(item):
				return _err("That library already has an animation with this name")
			var made := records_made
			_library_change(target, item, library.get_animation(item))
			_library_change(library, item, null)
			_one_step(made, "Move animation " + str(item))
		else:
			return _err("Could not do that")
	return _ok()

func _add_library(p: AnimationPlayer, name: StringName, library: AnimationLibrary):
	p.add_animation_library(name, library)
	_record_call("animations", p, "remove_animation_library", [name], "add_animation_library", [name, library])

var ghost_rects := []
var ghost_job := {}

func _clear_ghosts():
	for rect in ghost_rects:
		if is_instance_valid(rect):
			rect.queue_free()
	ghost_rects = []
	ghost_job = {}
	if onion_on:
		onion_on = false
		_set_composite()

func _api_onion(a):
	var p := _player(a[0])
	_clear_ghosts()
	if p == null or not bool(a[2]) or not p.has_animation(a[1]) or DisplayServer.get_name() == "headless":
		return _ok()
	onion_on = true
	_set_composite()
	var now: float = float(a[3])
	var step: float = maxf(float(a[4]), 0.01)
	var count: int = clampi(int(a[5]), 1, 4)
	var times := []
	for i in range(count, 0, -1):
		if now - step * i >= 0.0:
			times.append([now - step * i, Color(1.0, 0.45, 0.35, 0.34 / float(i))])
		if now + step * i <= p.get_animation(a[1]).length:
			times.append([now + step * i, Color(0.35, 0.65, 1.0, 0.28 / float(i))])
	ghost_job = {"player": a[0], "anim": a[1], "now": now, "times": times, "wait": 0, "pending": null, "pictures": []}
	return _ok()

func _tick_ghosts():
	if ghost_job.is_empty():
		return
	if ghost_job["wait"] > 0:
		ghost_job["wait"] -= 1
		return
	var p := _player(ghost_job["player"])
	if p == null:
		ghost_job = {}
		return
	if ghost_job["pending"] != null:
		var image: Image = view.get_texture().get_image()
		if image != null and not image.is_empty():
			ghost_job["pictures"].append([image, ghost_job["pending"]])
		ghost_job["pending"] = null
	if not ghost_job["times"].is_empty():
		var next: Array = ghost_job["times"].pop_front()
		p.seek(next[0], true)
		ghost_job["pending"] = next[1]
		ghost_job["wait"] = 2
		lines_dirty = true
		return
	p.seek(ghost_job["now"], true)
	for entry in ghost_job["pictures"]:
		var rect := TextureRect.new()
		rect.texture = ImageTexture.create_from_image(entry[0])
		rect.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		rect.stretch_mode = TextureRect.STRETCH_SCALE
		rect.modulate = entry[1]
		rect.size = Vector2(view.size)
		rect.set_meta("kiln_ghost", true)
		quadv.add_child(rect)
		ghost_rects.append(rect)
	ghost_job = {}

func _api_anim_new(a):
	var p := _player(a[0])
	if p == null:
		return _err("Not an AnimationPlayer")
	var name := StringName(str(a[1]))
	if name == &"" or _bad_name(name):
		return _err(BAD_NAME if name != &"" else "Give it a name")
	if p.has_animation(name):
		return _err("There is already an animation called " + str(name))
	var made := records_made
	if not p.has_animation_library(""):
		_add_library(p, "", AnimationLibrary.new())
	var an := Animation.new()
	an.length = float(a[2])
	_library_change(p.get_animation_library(""), name, an)
	_one_step(made, "New animation " + str(name))
	return _ok()

func _api_anim_seek(a):
	var p := _player(a[0])
	if p == null:
		return _err("Not an AnimationPlayer")
	if p.has_animation(a[1]):
		p.assigned_animation = a[1]
		p.seek(float(a[2]), true)
	return _ok()

func _api_anim_key(a):
	var p := _player(a[0])
	var tgt = _node(a[2])
	if p == null or tgt == null or not p.has_animation(a[1]):
		return _err("Pick an animation and a node")
	var an: Animation = p.get_animation(a[1])
	var np := NodePath(str(p.get_node(p.root_node).get_path_to(tgt)) + ":" + a[3])
	var before: Animation = an.duplicate(true)
	var ti := an.find_track(np, Animation.TYPE_VALUE)
	if ti < 0:
		ti = an.add_track(Animation.TYPE_VALUE)
		an.track_set_path(ti, np)
	an.track_insert_key(ti, float(a[4]), tgt.get(a[3]))
	_record_anim(an, before)
	return _ok()

func _api_anim_len(a):
	var an := _anim_of(a)
	if an == null:
		return _err("No animation")
	var before: Animation = an.duplicate(true)
	an.length = float(a[2])
	_record_anim(an, before)
	return _ok()

func _sm(path: String):
	var n = _node(path)
	if n is AnimationTree and n.tree_root is AnimationNodeStateMachine:
		return n.tree_root
	return null

func _api_sm(a):
	var sm = _sm(str(a[0]))
	if sm == null:
		return _ok({"has": false})
	var states: Array = []
	for nm in sm.get_node_list():
		var pos: Vector2 = sm.get_node_position(nm)
		var node = sm.get_node(nm)
		states.append({"n": str(nm), "x": pos.x, "y": pos.y, "a": str(node.animation) if node is AnimationNodeAnimation else ""})
	var trans: Array = []
	for i in sm.get_transition_count():
		var link: AnimationNodeStateMachineTransition = sm.get_transition(i)
		var rule: String = str(link.advance_condition)
		if rule == "":
			rule = link.advance_expression
		if rule == "" and link.switch_mode == AnimationNodeStateMachineTransition.SWITCH_MODE_AT_END:
			rule = "at the end"
		trans.append([str(sm.get_transition_from(i)), str(sm.get_transition_to(i)), rule])
	var anims: Array = []
	var tree: AnimationTree = _node(str(a[0]))
	var pl = tree.get_node_or_null(tree.anim_player)
	if pl is AnimationPlayer:
		for an in pl.get_animation_list():
			anims.append(str(an))
	var now := ""
	if tree.active:
		var playback = tree.get("parameters/playback")
		if playback is AnimationNodeStateMachinePlayback and playback.is_playing():
			now = str(playback.get_current_node())
	return _ok({"has": true, "states": states, "trans": trans, "anims": anims, "now": now})

func _api_sm_add(a):
	var sm = _sm(str(a[0]))
	if sm == null:
		return _err("No state machine")
	var node: AnimationNodeAnimation = AnimationNodeAnimation.new()
	node.animation = str(a[2])
	var pos: Vector2 = Vector2(float(a[3]), float(a[4]))
	sm.add_node(str(a[1]), node, pos)
	_record_call("states", sm, "remove_node", [str(a[1])], "add_node", [str(a[1]), node, pos])
	return _ok()

func _api_sm_remove(a):
	var sm = _sm(str(a[0]))
	if sm == null or not sm.has_node(str(a[1])):
		return _err("No such state")
	var nm: String = str(a[1])
	var node = sm.get_node(nm)
	var pos: Vector2 = sm.get_node_position(nm)
	var made := records_made
	# Its links go first, as steps of their own: removing the state would drop them for good.
	for i in range(sm.get_transition_count() - 1, -1, -1):
		if nm in [str(sm.get_transition_from(i)), str(sm.get_transition_to(i))]:
			_sm_unlink(sm, i)
	sm.remove_node(nm)
	_record_call("states", sm, "add_node", [nm, node, pos], "remove_node", [nm])
	_one_step(made, "Delete state " + nm)
	return _ok()

func _sm_unlink(sm: AnimationNodeStateMachine, i: int):
	var ends := [sm.get_transition_from(i), sm.get_transition_to(i)]
	var link = sm.get_transition(i)
	sm.remove_transition_by_index(i)
	_record_call("states", sm, "add_transition", ends + [link], "remove_transition", ends)

func _api_sm_connect(a):
	var sm = _sm(str(a[0]))
	if sm == null or sm.has_transition(str(a[1]), str(a[2])):
		return _err("Already connected")
	var link := AnimationNodeStateMachineTransition.new()
	sm.add_transition(str(a[1]), str(a[2]), link)
	_record_call("states", sm, "remove_transition", [str(a[1]), str(a[2])], "add_transition", [str(a[1]), str(a[2]), link])
	return _ok()

func _api_sm_disconnect(a):
	var sm = _sm(str(a[0]))
	if sm == null:
		return _err("No state machine")
	for i in sm.get_transition_count():
		if str(sm.get_transition_from(i)) == str(a[1]) and str(sm.get_transition_to(i)) == str(a[2]):
			_sm_unlink(sm, i)
			return _ok()
	return _err("No such link")

func _tree_anims(path: String) -> Array:
	var out := []
	var tree = _node(path)
	if tree is AnimationTree:
		var player = tree.get_node_or_null(tree.anim_player)
		if player is AnimationPlayer:
			for name in player.get_animation_list():
				out.append(str(name))
	return out

func _api_tree_info(a):
	var tree = _node(str(a[0]))
	if not (tree is AnimationTree):
		return _ok({"kind": ""})
	var root_node: AnimationNode = tree.tree_root
	var base := {"kind": root_node.get_class() if root_node != null else "none", "anims": _tree_anims(str(a[0])), "root_motion": str(tree.root_motion_track), "active": tree.active}
	if root_node is AnimationNodeBlendSpace1D or root_node is AnimationNodeBlendSpace2D:
		var flat: bool = root_node is AnimationNodeBlendSpace2D
		var points := []
		for i in root_node.get_blend_point_count():
			var at = root_node.get_blend_point_position(i)
			var inner = root_node.get_blend_point_node(i)
			points.append({"x": at.x if flat else at, "y": at.y if flat else 0.0, "anim": str(inner.animation) if inner is AnimationNodeAnimation else inner.get_class()})
		var low = root_node.min_space
		var high = root_node.max_space
		var now = tree.get("parameters/blend_position")
		base["points"] = points
		base["min"] = [low.x, low.y] if flat else [low, 0.0]
		base["max"] = [high.x, high.y] if flat else [high, 0.0]
		base["blend"] = [now.x, now.y] if flat and now != null else [now if now != null else 0.0, 0.0]
	elif root_node is AnimationNodeBlendTree:
		var nodes := []
		var links := []
		for name in root_node.get_node_list():
			var inner = root_node.get_node(name)
			var at: Vector2 = root_node.get_node_position(name)
			var inputs := []
			for i in inner.get_input_count():
				inputs.append(inner.get_input_name(i))
			var entry := {"name": str(name), "class": inner.get_class(), "x": at.x, "y": at.y, "inputs": inputs}
			if inner is AnimationNodeAnimation:
				entry["anim"] = str(inner.animation)
			var amounts := []
			for p in tree.get_property_list():
				if str(p.name).begins_with("parameters/" + str(name) + "/") and p.type == TYPE_FLOAT:
					amounts.append({"key": str(p.name), "value": float(tree.get(p.name))})
			entry["amounts"] = amounts
			nodes.append(entry)
		if root_node.has_method("get_node_connections"):
			for link in root_node.call("get_node_connections"):
				links.append(link)
		else:
			var stored = root_node.get("node_connections")
			if stored is Array:
				for i in range(0, stored.size() - 2, 3):
					links.append({"input_node": str(stored[i]), "input_index": int(stored[i + 1]), "output_node": str(stored[i + 2])})
		base["nodes"] = nodes
		base["links"] = links
	return _ok(base)

func _api_tree_edit(a):
	var tree = _node(str(a[0]))
	if not (tree is AnimationTree):
		return _err("Pick an animation tree")
	var action: String = a[1]
	if action == "root":
		var made = ClassDB.instantiate(str(a[2]))
		if not (made is AnimationRootNode):
			return _err("Cannot make that")
		var before = tree.tree_root
		tree.tree_root = made
		_record_prop(tree, "tree_root", before, made, true)
		return _ok()
	var original: AnimationNode = tree.tree_root
	var root_node: AnimationNode = original
	var structural: bool = action != "blend" and action != "amount" and original != null and (original.resource_path == "" or original.resource_path.contains("::"))
	if structural:
		root_node = original.duplicate(true)
	if root_node is AnimationNodeBlendSpace1D or root_node is AnimationNodeBlendSpace2D:
		var flat: bool = root_node is AnimationNodeBlendSpace2D
		match action:
			"point_add":
				var clip := AnimationNodeAnimation.new()
				clip.animation = StringName(str(a[2]))
				if flat:
					root_node.add_blend_point(clip, Vector2(a[3], a[4]))
				else:
					root_node.add_blend_point(clip, float(a[3]))
			"point_move":
				root_node.set_blend_point_position(int(a[2]), Vector2(a[3], a[4]) if flat else float(a[3]))
			"point_remove":
				root_node.remove_blend_point(int(a[2]))
			"blend":
				_tree_amount(tree, "parameters/blend_position", Vector2(a[2], a[3]) if flat else float(a[2]))
			"limits":
				root_node.min_space = Vector2(a[2], a[3]) if flat else float(a[2])
				root_node.max_space = Vector2(a[4], a[5]) if flat else float(a[4])
			_:
				return _err("Unknown change")
	elif root_node is AnimationNodeBlendTree:
		match action:
			"node_add":
				var inner = ClassDB.instantiate(str(a[2]))
				if not (inner is AnimationNode):
					return _err("Cannot make that node")
				var title: String = str(a[2]).trim_prefix("AnimationNode")
				var count := 1
				var unique: String = title
				while root_node.has_node(unique):
					count += 1
					unique = title + str(count)
				root_node.add_node(unique, inner, Vector2(a[3], a[4]))
			"node_remove":
				if str(a[2]) == "output":
					return _err("The output stays")
				root_node.remove_node(StringName(str(a[2])))
			"node_move":
				root_node.set_node_position(StringName(str(a[2])), Vector2(a[3], a[4]))
			"node_anim":
				var picked = root_node.get_node(StringName(str(a[2])))
				if picked is AnimationNodeAnimation:
					picked.animation = StringName(str(a[3]))
			"connect":
				root_node.disconnect_node(StringName(str(a[2])), int(a[3]))
				root_node.connect_node(StringName(str(a[2])), int(a[3]), StringName(str(a[4])))
			"disconnect":
				root_node.disconnect_node(StringName(str(a[2])), int(a[3]))
			"amount":
				_tree_amount(tree, str(a[2]), float(a[3]))
			_:
				return _err("Unknown change")
	else:
		return _err("This tree has no editable root")
	if structural:
		tree.tree_root = root_node
		_record_prop(tree, "tree_root", original, root_node, true)
	elif action != "blend" and action != "amount":
		# A blend tree with a file of its own is changed in place.
		dirty = true
	return _ok()

func _tree_amount(tree: AnimationTree, key: String, now):
	var old = tree.get(key)
	tree.set(key, now)
	_record_prop(tree, key, old, tree.get(key))

func _api_sm_transition(a):
	var sm = _sm(str(a[0]))
	if sm == null:
		return _err("No state machine")
	for i in sm.get_transition_count():
		if str(sm.get_transition_from(i)) == str(a[1]) and str(sm.get_transition_to(i)) == str(a[2]):
			var link: AnimationNodeStateMachineTransition = sm.get_transition(i)
			if a.size() > 3:
				var key: String = a[3]
				var old = link.get(key)
				link.set(key, StringName(str(a[4])) if key == "advance_condition" else a[4])
				_record_prop(link, key, old, link.get(key))
			return _ok({"xfade_time": link.xfade_time, "switch_mode": link.switch_mode, "advance_mode": link.advance_mode, "advance_condition": str(link.advance_condition), "advance_expression": link.advance_expression, "priority": link.priority})
	return _err("No such link")

func _api_sm_move(a):
	var sm = _sm(str(a[0]))
	if sm == null or not sm.has_node(str(a[1])):
		return _err("No such state")
	var before: Vector2 = sm.get_node_position(str(a[1]))
	var after := Vector2(float(a[2]), float(a[3]))
	sm.set_node_position(str(a[1]), after)
	_record_call("states", sm, "set_node_position", [str(a[1]), before], "set_node_position", [str(a[1]), after])
	return _ok()

# The keys a call names, [[track, key], ...], as track -> its key numbers, highest first: taking one out leaves the numbers of the ones still to come alone.
func _anim_keys(an: Animation, list: Array) -> Dictionary:
	var out := {}
	for pair in list:
		var track := int(pair[0])
		var key := int(pair[1])
		if track < 0 or track >= an.get_track_count() or key < 0 or key >= an.track_get_key_count(track):
			continue
		var keys: Array = out.get_or_add(track, [])
		if not keys.has(key):
			keys.append(key)
	for track in out:
		out[track].sort()
		out[track].reverse()
	return out

# Moves keys by a[3] seconds, or puts copies of them there with a[4]. All are taken out first, so keys that move together never replace each other.
func _api_anim_keys_move(a):
	var an := _anim_of(a)
	if an == null:
		return _err("No animation")
	var before: Animation = an.duplicate(true)
	var picked := _anim_keys(an, a[2])
	for track in picked:
		var held := []
		for key in picked[track]:
			held.append([an.track_get_key_time(track, key), an.track_get_key_value(track, key), an.track_get_key_transition(track, key)])
			if not bool(a[4]):
				an.track_remove_key(track, key)
		for key in held:
			an.track_insert_key(track, maxf(key[0] + float(a[3]), 0.0), key[1], key[2])
	_record_anim(an, before)
	return _ok()

func _api_anim_keys_del(a):
	var an := _anim_of(a)
	if an == null:
		return _err("No animation")
	var before: Animation = an.duplicate(true)
	var picked := _anim_keys(an, a[2])
	for track in picked:
		for key in picked[track]:
			an.track_remove_key(track, key)
	_record_anim(an, before)
	return _ok()

func _api_anim_keys_ease(a):
	var an := _anim_of(a)
	if an == null:
		return _err("No animation")
	var before: Animation = an.duplicate(true)
	var picked := _anim_keys(an, a[2])
	for track in picked:
		for key in picked[track]:
			an.track_set_key_transition(track, key, float(a[3]))
	_record_anim(an, before)
	return _ok()
