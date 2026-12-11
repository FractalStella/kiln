extends Node
## Kiln Kit: one-language builds. Autoload name: KilnBuildLanguage. When res://kiln/build.json (written by Forge's
## Build profiles, for example one build per language) lists a single language, the game plays in it whatever the
## player's system uses. A language the player picks in the settings (KilnSave "language") still wins.

## The build's languages, from build.json.
var languages: Array = []


func _ready() -> void:
	if FileAccess.file_exists("res://kiln/build.json"):
		var b: Variant = JSON.parse_string(FileAccess.get_file_as_string("res://kiln/build.json"))
		if b is Dictionary and b.get("languages") is Array:
			languages = b["languages"]
	if languages.size() != 1:
		return
	var save := get_node_or_null("/root/KilnSave")
	if save != null and str(save.get_setting("language", "")) != "":
		return
	TranslationServer.set_locale(str(languages[0]))
