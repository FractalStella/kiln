@tool
extends EditorImportPlugin

const ResourceScript := preload("kiln_dialogue_resource.gd")


func _get_importer_name() -> String:
	return "kiln.dialogue"


func _get_visible_name() -> String:
	return "KILN Dialogue"


func _get_recognized_extensions() -> PackedStringArray:
	return PackedStringArray(["kdlg"])


func _get_save_extension() -> String:
	return "res"


func _get_resource_type() -> String:
	return "Resource"


func _get_priority() -> float:
	return 1.0


func _get_import_order() -> int:
	return 0


func _get_preset_count() -> int:
	return 1


func _get_preset_name(_preset_index: int) -> String:
	return "Default"


func _get_import_options(_path: String, _preset_index: int) -> Array[Dictionary]:
	return []


func _get_option_visibility(_path: String, _option_name: StringName, _options: Dictionary) -> bool:
	return true


func _import(source_file: String, save_path: String, _options: Dictionary, _platform_variants: Array[String], _gen_files: Array[String]) -> Error:
	var file := FileAccess.open(source_file, FileAccess.READ)
	if file == null:
		return FileAccess.get_open_error()
	var parsed: Variant = JSON.parse_string(file.get_as_text())
	if typeof(parsed) != TYPE_DICTIONARY or str((parsed as Dictionary).get("format", "")) != "kiln_dialogue":
		push_error("KILN Dialogue: %s is not a valid .kdlg file" % source_file)
		return ERR_PARSE_ERROR
	var res: Resource = ResourceScript.new()
	res.set("data", parsed)
	res.set("source_path", source_file)
	return ResourceSaver.save(res, "%s.%s" % [save_path, _get_save_extension()])
