extends "shader.gd"

var kiln_lint := KilnLint.new()

func _api_editor_script(a):
	if scene == null:
		return _err("Open a scene first")
	var script := GDScript.new()
	script.source_code = str(a[0])
	if script.reload() != OK:
		return _err("The script does not compile here. Only get_scene() and the edited scene root are available.")
	var runner = script.new()
	if not runner.has_method("_run"):
		return _err("An editor script needs a _run() function")
	runner.set("_kiln_scene", scene)
	runner.call("_run")
	_own_branch(scene, scene, true)
	dirty = true
	return _ok({"msg": "Editor script ran. Its changes cannot be undone: reload the saved scene to go back."})

func _api_evaluate(a):
	var expression := Expression.new()
	if expression.parse(str(a[0])) != OK:
		return _err(expression.get_error_text())
	var result = expression.execute([], null, false, true)
	if expression.has_execute_failed():
		return _err(expression.get_error_text())
	return _ok({"result": var_to_str(result)})

func _api_hot_reload(a):
	var done := []
	for pth in a[0]:
		if not FileAccess.file_exists(pth):
			continue
		if not ResourceLoader.has_cached(pth):
			continue
		var sc = load(pth)
		if sc is GDScript:
			var src := FileAccess.get_file_as_string(pth)
			# An Ember script can be compiled anew without a change of its own text.
			if sc.source_code == src and not export_renames.has(pth) and pth.get_extension() != "ember":
				continue
			sc.source_code = src
			var e: int = sc.reload(true)
			done.append({"path": pth, "ok": e == OK})
			if e == OK and export_renames.has(pth):
				var r: Array = export_renames[pth]
				export_renames.erase(pth)
				for pair in r[1]:
					var n = pair[0]
					if is_instance_valid(n) and r[0] in n:
						n.set(r[0], pair[1])
						dirty = true
	return _ok({"reloaded": done})

func _api_node_methods(a):
	var out := []
	if scene_packed != null:
		var st := scene_packed.get_state()
		for i in st.get_node_count():
			var np := str(st.get_node_path(i))
			if np != str(a[0]) and not (i == 0 and str(a[0]) == "."):
				continue
			for j in st.get_node_property_count(i):
				if st.get_node_property_name(i, j) == "script":
					var sc = st.get_node_property_value(i, j)
					if sc is Script:
						for m in sc.get_script_method_list():
							var nm := str(m.name)
							if not nm.begins_with("_") or nm.begins_with("_on_"):
								out.append(nm)
			break
	return {"methods": out}

func _script_files(dir: String, out: Array) -> void:
	var d := DirAccess.open(dir)
	if d == null:
		return
	d.list_dir_begin()
	var n := d.get_next()
	while n != "":
		if not n.begins_with("."):
			if d.current_is_dir():
				_script_files(dir.path_join(n), out)
			elif n.get_extension() in ["gd", "ember"]:
				out.append(dir.path_join(n))
		n = d.get_next()
	d.list_dir_end()

func _refresh_scripts() -> void:
	var files: Array = []
	_script_files("res://", files)
	for p in files:
		if ResourceLoader.has_cached(p):
			var sc = ResourceLoader.load(p, "", ResourceLoader.CACHE_MODE_REUSE)
			if sc is Script:
				var src := FileAccess.get_file_as_string(p)
				if sc.source_code != src:
					sc.source_code = src
					sc.reload()

func _api_lint(a):
	return _ok({"diags": kiln_lint.validate(str(a[0]), str(a[1]))})

func _api_complete(a):
	return _ok({"result": kiln_lint.complete(str(a[0]), str(a[1]), int(a[2]), int(a[3]))})

func _api_hint(a):
	return _ok({"hint": str(kiln_lint.hint(str(a[0]), str(a[1]), int(a[2]), int(a[3])))})

func _api_lookup(a):
	return _ok({"result": kiln_lint.lookup(str(a[0]), str(a[1]), int(a[2]), int(a[3]), str(a[4]))})

func _api_warning_settings(a):
	var prefix := "debug/gdscript/warnings/"
	var levels: Dictionary = a.get("levels", {})
	for entry in ProjectSettings.get_property_list():
		var setting := str(entry.name)
		if not setting.begins_with(prefix) or setting == prefix + "enable" or setting == prefix + "directory_rules":
			continue
		var key := setting.trim_prefix(prefix)
		if levels.has(key):
			ProjectSettings.set_setting(setting, int(levels[key]))
		else:
			ProjectSettings.set_setting(setting, ProjectSettings.property_get_revert(setting))
	ProjectSettings.set_setting(prefix + "enable", bool(a.get("enable", true)))
	var rules: Variant = a.get("rules", null)
	if rules is Dictionary:
		ProjectSettings.set_setting(prefix + "directory_rules", rules)
	else:
		ProjectSettings.set_setting(prefix + "directory_rules", ProjectSettings.property_get_revert(prefix + "directory_rules"))
	ProjectSettings.emit_signal("settings_changed")
	return _ok()
