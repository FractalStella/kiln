extends SceneTree

func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if args.size() < 2:
		printerr("KILN_CONVERT_FAIL usage")
		quit(2)
		return
	var g := GLTFDocument.new()
	var gs := GLTFState.new()
	if args[0].begins_with("res://"):
		var packed := load(args[0]) as PackedScene
		if packed == null:
			printerr("KILN_CONVERT_FAIL the imported scene did not load")
			quit(4)
			return
		var made := packed.instantiate()
		var failed := g.append_from_scene(made, gs)
		if failed == OK:
			failed = g.write_to_filesystem(gs, args[1])
		if failed != OK:
			printerr("KILN_CONVERT_FAIL write: " + error_string(failed))
			quit(5)
			return
		print("KILN_CONVERT_OK")
		quit(0)
		return
	var doc := FBXDocument.new()
	var state := FBXState.new()
	var err := doc.append_from_file(args[0], state, 0, args[0].get_base_dir())
	if err != OK:
		printerr("KILN_CONVERT_FAIL read: " + error_string(err))
		quit(3)
		return
	var scene := doc.generate_scene(state)
	if scene == null:
		printerr("KILN_CONVERT_FAIL empty scene")
		quit(4)
		return
	err = g.append_from_scene(scene, gs)
	if err == OK:
		err = g.write_to_filesystem(gs, args[1])
	if err != OK:
		printerr("KILN_CONVERT_FAIL write: " + error_string(err))
		quit(5)
		return
	print("KILN_CONVERT_OK")
	quit(0)
