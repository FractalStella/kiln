extends "props.gd"

const BUS_LAYOUT := "res://default_bus_layout.tres"
# The buses as they were last kept in the project, for the undo step of the next change.
var buses_kept: AudioBusLayout = null

func _bus_layout_path() -> String:
	var path := str(ProjectSettings.get_setting("audio/buses/default_bus_layout", BUS_LAYOUT))
	return ResourceUID.get_id_path(ResourceUID.text_to_id(path)) if path.begins_with("uid://") else path

# A copy: the engine's own layout shares its effects, so later changes would show in it.
func _bus_layout() -> AudioBusLayout:
	return AudioServer.generate_bus_layout().duplicate(true)

func _api_bus_list(_a):
	if buses_kept == null:
		buses_kept = _bus_layout()
	var out := []
	for i in AudioServer.bus_count:
		var fx := []
		for k in AudioServer.get_bus_effect_count(i):
			var effect := AudioServer.get_bus_effect(i, k)
			fx.append({"c": effect.get_class(), "on": AudioServer.is_bus_effect_enabled(i, k), "p": _effect_params(effect)})
		out.append({"n": AudioServer.get_bus_name(i), "db": AudioServer.get_bus_volume_db(i), "mute": AudioServer.is_bus_mute(i), "solo": AudioServer.is_bus_solo(i), "send": str(AudioServer.get_bus_send(i)), "fx": fx})
	return _ok({"buses": out})

func _effect_params(effect: AudioEffect) -> Array:
	var out := []
	for info in effect.get_property_list():
		if not (int(info.usage) & PROPERTY_USAGE_EDITOR) or str(info.name).begins_with("resource_") or str(info.name) == "script":
			continue
		var value = effect.get(info.name)
		var entry := {"n": str(info.name), "t": int(info.type), "v": value if int(info.type) != TYPE_OBJECT else null}
		if int(info.hint) == PROPERTY_HINT_RANGE:
			var parts := str(info.hint_string).split(",")
			if parts.size() >= 2:
				entry["min"] = float(parts[0])
				entry["max"] = float(parts[1])
		elif int(info.hint) == PROPERTY_HINT_ENUM:
			entry["names"] = Array(str(info.hint_string).split(","))
		if int(info.type) in [TYPE_BOOL, TYPE_INT, TYPE_FLOAT]:
			out.append(entry)
	return out

func _api_bus_set(a):
	var i := int(a[0])
	if i < 0 or i >= AudioServer.bus_count:
		return _err("No such bus")
	match str(a[1]):
		"db":
			AudioServer.set_bus_volume_db(i, float(a[2]))
		"mute":
			AudioServer.set_bus_mute(i, bool(a[2]))
		"solo":
			AudioServer.set_bus_solo(i, bool(a[2]))
		"name":
			var old := AudioServer.get_bus_name(i)
			AudioServer.set_bus_name(i, str(a[2]))
			for k in AudioServer.bus_count:
				if str(AudioServer.get_bus_send(k)) == old:
					AudioServer.set_bus_send(k, AudioServer.get_bus_name(i))
		"send":
			AudioServer.set_bus_send(i, str(a[2]))
		"remove":
			if i == 0:
				return _err("The Master bus cannot be removed")
			AudioServer.remove_bus(i)
		"fx_add":
			if not ClassDB.class_exists(str(a[2])) or not ClassDB.is_parent_class(str(a[2]), "AudioEffect"):
				return _err("Not an audio effect")
			AudioServer.add_bus_effect(i, ClassDB.instantiate(str(a[2])))
		"fx_remove":
			AudioServer.remove_bus_effect(i, int(a[2]))
		"fx_on":
			AudioServer.set_bus_effect_enabled(i, int(a[2]), bool(a[3]))
		"fx_set":
			var k := int(a[2])
			if k < 0 or k >= AudioServer.get_bus_effect_count(i):
				return _err("No such effect")
			var effect := AudioServer.get_bus_effect(i, k)
			var now = effect.get(str(a[3]))
			if now == null:
				return _err("No such setting")
			effect.set(str(a[3]), type_convert(a[4], typeof(now)))
	return _ok()

func _api_bus_add(a):
	AudioServer.add_bus()
	var i := AudioServer.bus_count - 1
	AudioServer.set_bus_name(i, str(a[0]))
	AudioServer.set_bus_send(i, "Master")
	return _ok()

func _write_buses(layout: AudioBusLayout):
	var e := ResourceSaver.save(layout, _bus_layout_path())
	if e != OK:
		return _err(error_string(e))
	return _ok()

# Keeps the buses in the project as one undo step.
func _api_bus_save(_a):
	var before := buses_kept
	var now := _bus_layout()
	var reply = _write_buses(now)
	if reply.get("ok") == false:
		return reply
	buses_kept = now
	if before != null:
		# The buses are not in the scene: it has nothing new to save.
		_record({"k": "call", "obj": self, "label": "audio buses", "old_method": "_restore_buses", "old_args": [before], "new_method": "_restore_buses", "new_args": [now], "res_only": true})
	return reply

func _restore_buses(layout: AudioBusLayout):
	AudioServer.set_bus_layout(layout.duplicate(true))
	buses_kept = layout
	_write_buses(layout)

func _api_bus_load(_a):
	var path := _bus_layout_path()
	if ResourceLoader.exists(path):
		var l = load(path)
		if l is AudioBusLayout:
			AudioServer.set_bus_layout(l)
			buses_kept = _bus_layout()
	return _ok()

func _api_joy(a):
	var ev: InputEvent
	if str(a[0]) == "btn":
		var b := InputEventJoypadButton.new()
		b.device = int(a[1])
		b.button_index = int(a[2])
		b.pressed = bool(a[3])
		ev = b
	else:
		var m := InputEventJoypadMotion.new()
		m.device = int(a[1])
		m.axis = int(a[2])
		m.axis_value = float(a[3])
		ev = m
	# With letterbox stretch the captured frame excludes the bars, but parse_input_event wants window coordinates: the pane adds (sent size - frame size) / 2.
	Input.parse_input_event(ev)
	return _ok()

var export_renames := {}

func _api_rename_export(a):
	if scene == null:
		return _ok()
	var old := str(a[0])
	var new_name := str(a[1])
	var res := str(a[2])
	var kept := []
	var all := [scene]
	_desc(scene, all)
	for n in all:
		if n.get_script() != null and n.get_script().resource_path == res and old in n:
			kept.append([n, n.get(old)])
	if not kept.is_empty():
		export_renames[res] = [new_name, kept]
	return _ok()

func _api_frame_rate(a):
	Engine.max_fps = clampi(int(a[0]), 1, 1000)
	return _ok()

func _setting_kind(h: int) -> String:
	match h:
		PROPERTY_HINT_RANGE: return "range"
		PROPERTY_HINT_ENUM: return "enum"
		PROPERTY_HINT_ENUM_SUGGESTION: return "enum_sugg"
		PROPERTY_HINT_FLAGS: return "flags"
		PROPERTY_HINT_FILE: return "file"
		PROPERTY_HINT_GLOBAL_FILE: return "file"
		PROPERTY_HINT_DIR: return "dir"
		PROPERTY_HINT_GLOBAL_DIR: return "dir"
		PROPERTY_HINT_MULTILINE_TEXT: return "multiline"
		PROPERTY_HINT_COLOR_NO_ALPHA: return "color_noalpha"
		PROPERTY_HINT_LAYERS_2D_RENDER, PROPERTY_HINT_LAYERS_2D_PHYSICS, PROPERTY_HINT_LAYERS_2D_NAVIGATION, PROPERTY_HINT_LAYERS_3D_RENDER, PROPERTY_HINT_LAYERS_3D_PHYSICS, PROPERTY_HINT_LAYERS_3D_NAVIGATION: return "layers"
	return ""

func _api_settings_list(_a):
	var out := []
	for p in ProjectSettings.get_property_list():
		var n: String = p.name
		if not (p.usage & PROPERTY_USAGE_EDITOR) or n.find("/") < 0:
			continue
		if n.begins_with("input/") or n.begins_with("autoload/") or n.begins_with("layer_names/") or n.begins_with("global_group/"):
			continue
		var cur = ProjectSettings.get_setting(n)
		var d = ProjectSettings.property_get_revert(n)
		var cs := var_to_str(cur)
		var ds := var_to_str(d) if d != null else ""
		out.append({"n": n, "t": p.type, "k": _setting_kind(p.hint), "hs": p.hint_string, "v": cs, "d": ds, "c": d != null and cs != ds})
	return _ok({"settings": out})

func _api_class_info(a):
	var c: String = a[0]
	if not ClassDB.class_exists(c):
		return _err("no class " + c)
	var methods := []
	for m in ClassDB.class_get_method_list(c, true):
		if str(m.name).begins_with("_") and not (m.flags & METHOD_FLAG_VIRTUAL):
			continue
		var args := []
		for ar in m.args:
			args.append(str(ar.name) + ":" + (ar.class_name if ar.class_name != "" else _tname(ar.type)))
		var r := ""
		if m.return.type != TYPE_NIL or m.return.class_name != "":
			r = m.return.class_name if m.return.class_name != "" else _tname(m.return.type)
		methods.append({"n": m.name, "a": args, "r": r, "s": bool(m.flags & METHOD_FLAG_STATIC), "v": bool(m.flags & METHOD_FLAG_VIRTUAL)})
	var props := []
	for p in ClassDB.class_get_property_list(c, true):
		if (p.usage & (PROPERTY_USAGE_GROUP | PROPERTY_USAGE_CATEGORY | PROPERTY_USAGE_SUBGROUP)) == 0 and str(p.name) != "" and not str(p.name).begins_with("_"):
			props.append({"n": p.name, "t": p.class_name if p.class_name != "" else _tname(p.type)})
	var sigs := []
	for s in ClassDB.class_get_signal_list(c, true):
		var args := []
		for ar in s.args:
			args.append(str(ar.name) + ":" + (ar.class_name if ar.class_name != "" else _tname(ar.type)))
		sigs.append({"n": s.name, "a": args})
	var consts := []
	for k in ClassDB.class_get_integer_constant_list(c, true):
		consts.append(k)
	return {"parent": ClassDB.get_parent_class(c), "methods": methods, "props": props, "signals": sigs, "consts": consts}

# Each open theme with the MD5 of its file: one that was changed outside Kiln is read again.
var theme_cache: Dictionary = {}

func _theme_open(path: String) -> Theme:
	var now := FileAccess.get_md5(path)
	if theme_cache.has(path) and theme_cache[path][1] == now:
		return theme_cache[path][0]
	var res = ResourceLoader.load(path, "Theme", ResourceLoader.CACHE_MODE_IGNORE)
	if res is Theme:
		theme_cache[path] = [res, now]
		return res
	return null

func _theme_box(b: StyleBox) -> Dictionary:
	var d := {"class": b.get_class()}
	if b is StyleBoxFlat:
		d["bg"] = _col_arr(b.bg_color)
		d["border_color"] = _col_arr(b.border_color)
		d["border"] = [b.border_width_left, b.border_width_top, b.border_width_right, b.border_width_bottom]
		d["radius"] = [b.corner_radius_top_left, b.corner_radius_top_right, b.corner_radius_bottom_right, b.corner_radius_bottom_left]
		d["margin"] = [b.content_margin_left, b.content_margin_top, b.content_margin_right, b.content_margin_bottom]
	return d

func _api_theme_load(a):
	var t: Theme = _theme_open(str(a[0]))
	if t == null:
		return _err("That file is not a Theme")
	var types := {}
	for ty in t.get_type_list():
		var e := {"colors": {}, "constants": {}, "font_sizes": {}, "styleboxes": {}, "fonts": []}
		for n in t.get_color_list(ty):
			e["colors"][n] = _col_arr(t.get_color(n, ty))
		for n in t.get_constant_list(ty):
			e["constants"][n] = t.get_constant(n, ty)
		for n in t.get_font_size_list(ty):
			e["font_sizes"][n] = t.get_font_size(n, ty)
		for n in t.get_stylebox_list(ty):
			e["styleboxes"][n] = _theme_box(t.get_stylebox(n, ty))
		for n in t.get_font_list(ty):
			e["fonts"].append(n)
		types[ty] = e
	return _ok({"types": types, "default_font_size": t.default_font_size})

func _theme_save(path: String, t: Theme):
	var err: int = ResourceSaver.save(t, path)
	if err != OK:
		return _err("Could not save the theme (error " + str(err) + ")")
	theme_cache[path] = [t, FileAccess.get_md5(path)]
	return _api_theme_load([path])

func _api_theme_set(a):
	# [path, type, kind, name, value]
	var path: String = str(a[0])
	var t: Theme = _theme_open(path)
	if t == null:
		return _err("That file is not a Theme")
	var ty: String = str(a[1])
	var kind: String = str(a[2])
	var nm: String = str(a[3])
	var v = a[4]
	match kind:
		"color":
			t.set_color(nm, ty, Color(float(v[0]), float(v[1]), float(v[2]), float(v[3])))
		"constant":
			t.set_constant(nm, ty, int(v))
		"font_size":
			t.set_font_size(nm, ty, int(v))
		"stylebox":
			var b: StyleBox = t.get_stylebox(nm, ty) if t.has_stylebox(nm, ty) else StyleBoxFlat.new()
			if b is StyleBoxFlat:
				var d: Dictionary = v
				if d.has("bg"):
					b.bg_color = Color(float(d["bg"][0]), float(d["bg"][1]), float(d["bg"][2]), float(d["bg"][3]))
				if d.has("border_color"):
					b.border_color = Color(float(d["border_color"][0]), float(d["border_color"][1]), float(d["border_color"][2]), float(d["border_color"][3]))
				if d.has("border"):
					b.border_width_left = int(d["border"][0])
					b.border_width_top = int(d["border"][1])
					b.border_width_right = int(d["border"][2])
					b.border_width_bottom = int(d["border"][3])
				if d.has("radius"):
					b.corner_radius_top_left = int(d["radius"][0])
					b.corner_radius_top_right = int(d["radius"][1])
					b.corner_radius_bottom_right = int(d["radius"][2])
					b.corner_radius_bottom_left = int(d["radius"][3])
				if d.has("margin"):
					b.content_margin_left = float(d["margin"][0])
					b.content_margin_top = float(d["margin"][1])
					b.content_margin_right = float(d["margin"][2])
					b.content_margin_bottom = float(d["margin"][3])
			t.set_stylebox(nm, ty, b)
		_:
			return _err("Unknown kind")
	return _theme_save(path, t)

func _api_theme_add(a):
	# [path, type, kind, name]
	var path: String = str(a[0])
	var t: Theme = _theme_open(path)
	if t == null:
		return _err("That file is not a Theme")
	var ty: String = str(a[1])
	var nm: String = str(a[3])
	if nm.strip_edges() == "" or ty.strip_edges() == "":
		return _err("Type a type and a name")
	match str(a[2]):
		"color":
			t.set_color(nm, ty, Color(1, 1, 1, 1))
		"constant":
			t.set_constant(nm, ty, 0)
		"font_size":
			t.set_font_size(nm, ty, 16)
		"stylebox":
			t.set_stylebox(nm, ty, StyleBoxFlat.new())
		_:
			return _err("Unknown kind")
	return _theme_save(path, t)

func _api_theme_remove(a):
	var path: String = str(a[0])
	var t: Theme = _theme_open(path)
	if t == null:
		return _err("That file is not a Theme")
	var ty: String = str(a[1])
	var nm: String = str(a[3])
	match str(a[2]):
		"color":
			t.clear_color(nm, ty)
		"constant":
			t.clear_constant(nm, ty)
		"font_size":
			t.clear_font_size(nm, ty)
		"stylebox":
			t.clear_stylebox(nm, ty)
		_:
			return _err("Unknown kind")
	return _theme_save(path, t)

func _load_translations():
	var listed = ProjectSettings.get_setting("internationalization/locale/translations", PackedStringArray())
	for path in listed:
		var found = load(path) if ResourceLoader.exists(path) else null
		if found is Translation:
			TranslationServer.remove_translation(found)
			TranslationServer.add_translation(found)

func _api_locales(_a):
	_load_translations()
	return _ok({"locales": Array(TranslationServer.get_loaded_locales()), "now": TranslationServer.get_locale()})

var preview_locale_before := ""

func _api_preview_locale(a):
	_load_translations()
	if preview_locale_before == "":
		preview_locale_before = TranslationServer.get_locale()
	var wanted: String = str(a[0])
	TranslationServer.set_locale(wanted if wanted != "" else preview_locale_before)
	if scene != null:
		scene.propagate_notification(MainLoop.NOTIFICATION_TRANSLATION_CHANGED)
	lines_dirty = true
	return _ok()

func _api_pseudoloc(a):
	TranslationServer.pseudolocalization_enabled = bool(a[0])
	return _ok()
