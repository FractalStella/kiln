extends SceneTree

func _initialize() -> void:
	var list: PackedStringArray = FileAccess.get_file_as_string(OS.get_environment("LINT_LIST")).split("\n", false)
	var output: FileAccess = FileAccess.open(OS.get_environment("LINT_OUT"), FileAccess.WRITE)
	for path in list:
		var source: String = FileAccess.get_file_as_string(path)
		var found: Array = kiln_validate_script(source, path)
		output.store_line(path + "\t" + JSON.stringify(found))
	output.close()
	quit()
