extends Node
## Kiln Kit: translated text. Strings are keyed by their own text (md5), so editing a line in an event never loses the other languages by position.
## Autoload name: KilnI18n. Translations: res://kiln/i18n/<lang>.json = {"key": "translated text"}. Made in Kiln (Hub > Text).

signal language_changed(lang: String)

const DIR := "res://kiln/i18n"

var default_language := "en"
var language := "en"
var tables := {}


func _ready() -> void:
	load_all()
	var s := get_node_or_null("/root/KilnSave")
	if s != null:
		language = str(s.get_setting("language", default_language))
	var b := get_node_or_null("/root/KilnHub")
	if b != null and b.build.get("languages", []).size() == 1:
		language = str(b.build["languages"][0])


func key_of(text: String) -> String:
	return "t_" + text.md5_text().substr(0, 12)


func load_all() -> void:
	tables.clear()
	var d := DirAccess.open(DIR)
	if d == null:
		return
	for f in d.get_files():
		if f.ends_with(".json"):
			var parsed = JSON.parse_string(FileAccess.get_file_as_string(DIR + "/" + f))
			if parsed is Dictionary:
				tables[f.get_basename()] = parsed


func available() -> Array:
	var out := [default_language]
	for k in tables:
		if not out.has(k):
			out.append(k)
	return out


## The text in the current language, or the original when there is none.
func t(text: String) -> String:
	if text == "" or language == default_language or not tables.has(language):
		return text
	return str(tables[language].get(key_of(text), text))


func set_language(lang: String) -> void:
	language = lang
	var s := get_node_or_null("/root/KilnSave")
	if s != null:
		s.set_setting("language", lang)
	language_changed.emit(lang)
