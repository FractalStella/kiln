extends SceneTree

func _initialize() -> void:
	var tool: Object = ClassDB.instantiate("KilnLint")
	if tool == null:
		print("\u0001LINT MISSING")
		quit(1)
		return
	print("\u0001LINT READY")
	while true:
		var line: String = OS.read_string_from_stdin(4194304)
		if line == "":
			break
		var request: Variant = JSON.parse_string(line)
		if not (request is Dictionary):
			continue
		var args: Array = request.get("args", [])
		var result: Variant = null
		match str(request.get("method", "")):
			"validate":
				result = tool.call("validate", str(args[0]), str(args[1]))
			"complete":
				result = tool.call("complete", str(args[0]), str(args[1]), int(args[2]), int(args[3]))
			"hint":
				result = tool.call("hint", str(args[0]), str(args[1]), int(args[2]), int(args[3]))
			"lookup":
				result = tool.call("lookup", str(args[0]), str(args[1]), int(args[2]), int(args[3]), str(args[4]))
		print("\u0001LINT " + JSON.stringify({"id": int(request.get("id", 0)), "result": result}))
	quit()
