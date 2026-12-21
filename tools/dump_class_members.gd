extends SceneTree

const SKIP: Array = ["RenderingServer", "Engine", "OS", "ResourceLoader", "Time", "Input", "ProjectSettings", "ClassDB", "AudioServer", "DisplayServer"]

func type_name(info: Dictionary) -> String:
	var named: String = str(info.get("class_name", ""))
	if named.contains(","):
		# Since Godot 4.8 a resource property can list every class it takes ("BoxMesh,...,Mesh"): keep the one the others extend.
		var listed: PackedStringArray = named.split(",")
		for base in listed:
			if Array(listed).all(func(other): return ClassDB.is_parent_class(other, base)):
				return base
	if named != "":
		return named
	var kind: int = int(info.get("type", 0))
	return "" if kind == TYPE_NIL else type_string(kind)

func _init() -> void:
	var source: String = FileAccess.get_file_as_string(OS.get_environment("FX_SCRIPT"))
	var pattern: RegEx = RegEx.new()
	pattern.compile("\\b[A-Z][A-Za-z0-9]+\\b")
	var wanted: Dictionary = {}
	for found in pattern.search_all(source):
		var word: String = found.get_string()
		if ClassDB.class_exists(word) and not SKIP.has(word):
			var current: String = word
			while current != "":
				wanted[current] = true
				current = ClassDB.get_parent_class(current)
	var out: Dictionary = {}
	for class_id in wanted:
		var methods: Array = []
		for method in ClassDB.class_get_method_list(class_id, true):
			if not str(method["name"]).begins_with("_"):
				methods.append([method["name"], type_name(method.get("return", {}))])
		var props: Array = []
		for prop in ClassDB.class_get_property_list(class_id, true):
			if int(prop["usage"]) & PROPERTY_USAGE_SCRIPT_VARIABLE == 0 and str(prop["name"]) != "" and not str(prop["name"]).contains("/"):
				props.append([prop["name"], type_name(prop)])
		var signals: Array = []
		for signal_info in ClassDB.class_get_signal_list(class_id, true):
			signals.append(signal_info["name"])
		var constants: Array = []
		for constant in ClassDB.class_get_integer_constant_list(class_id, true):
			constants.append(constant)
		out[class_id] = {"parent": ClassDB.get_parent_class(class_id), "methods": methods, "props": props, "signals": signals, "consts": constants}
	var file: FileAccess = FileAccess.open(OS.get_environment("FX_OUT"), FileAccess.WRITE)
	file.store_string(JSON.stringify(out))
	file.close()
	print("classes dumped: ", out.size())
	quit()
