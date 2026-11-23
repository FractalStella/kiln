extends SceneTree

func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if args.size() < 2:
		printerr("KILN_CONVERT_FAIL usage")
		quit(2)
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
	var g := GLTFDocument.new()
	var gs := GLTFState.new()
	err = g.append_from_scene(scene, gs)
	if err == OK:
		err = g.write_to_filesystem(gs, args[1])
	if err != OK:
		printerr("KILN_CONVERT_FAIL write: " + error_string(err))
		quit(5)
		return
	print("KILN_CONVERT_OK")
	quit(0)
