class_name KilnHandler
extends RefCounted
## Kiln Kit: a part of a package that the game can replace with its own script.


## The script or resource at the path in the project setting [param setting], or a new [param fallback] when the setting
## is empty or names something that is not one.
static func from_setting(setting: String, fallback: Script) -> Variant:
	var path := str(ProjectSettings.get_setting(setting, ""))
	if path != "" and ResourceLoader.exists(path):
		var loaded: Variant = load(path)
		if loaded is Script:
			loaded = loaded.new()
		if is_instance_of(loaded, fallback):
			return loaded
	return fallback.new()
