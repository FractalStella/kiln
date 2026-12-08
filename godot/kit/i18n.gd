extends Node
## Kiln Kit: translated text. Strings are keyed by their own text (SHA-256), so editing a line in an event never loses the other languages by position.
## Autoload name: KilnI18n. Translations: res://kiln/i18n/<lang>.json = {"key": "translated text"}. Made in Kiln (Hub > Text).

signal language_changed(lang: String)

const DIR := "res://kiln/i18n"

var default_language := "en"
var language := "en"
var tables := {}


func _ready() -> void:
	load_all()
	_install_translations.call_deferred()
	var s := get_node_or_null("/root/KilnSave")
	if s != null:
		language = str(s.get_setting("language", default_language))
	var b := get_node_or_null("/root/KilnHub")
	if b != null and b.build.get("languages", []).size() == 1:
		language = str(b.build["languages"][0])


## The key a line is stored under: its own text hashed, so editing other lines never shifts the translations.
func key_of(text: String) -> String:
	return "t_" + text.sha256_text().substr(0, 12)


## Reads every language file in res://kiln/i18n (plus mod tables).
func load_all() -> void:
	tables.clear()
	var d := DirAccess.open(DIR)
	if d != null:
		for f in d.get_files():
			if f.ends_with(".json"):
				var parsed = JSON.parse_string(FileAccess.get_file_as_string(DIR + "/" + f))
				if parsed is Dictionary:
					tables[f.get_basename()] = parsed
	var mods := get_node_or_null("/root/KilnMods")
	if mods != null:
		var extra: Dictionary = mods.i18n_tables()
		for lang in extra:
			if not tables.has(lang):
				tables[lang] = {}
			tables[lang].merge(extra[lang], true)


## Turn on to list a "pseudo" language that stretches and accents every line, to spot clipped or untranslated text.
var enable_pseudo := false
const RTL_LANGS := ["ar", "he", "fa", "ur", "yi"]


## The languages that can be chosen, starting with the default.
func available() -> Array:
	var out := [default_language]
	for k in tables:
		if not out.has(k):
			out.append(k)
	if enable_pseudo:
		out.append("pseudo")
	return out


## Makes a stretched, accented copy of a line, used to spot clipped or untranslated text.
static func pseudo(text: String) -> String:
	var map := {"a": "á", "e": "é", "i": "í", "o": "ó", "u": "ú", "A": "Á", "E": "É", "I": "Í", "O": "Ó", "U": "Ú", "c": "ç", "n": "ñ", "y": "ý"}
	var out := ""
	var in_tag := false
	for ch in text:
		if ch == "[":
			in_tag = true
		if in_tag or not map.has(ch):
			out += ch
		else:
			out += map[ch]
		if ch == "]":
			in_tag = false
	var pad := maxi(1, int(ceil(text.length() * 0.3)))
	return "[" + out + " " + "~".repeat(pad) + "]"


## True when a language is written right to left.
func is_rtl(lang: String = "") -> bool:
	return RTL_LANGS.has((lang if lang != "" else language).split("-")[0])


## The plural category for n in a language: "zero", "one", "two", "few", "many" or "other" (CLDR rules for the common languages).
static func plural_category(lang: String, n: int) -> String:
	var base := lang.split("-")[0]
	var m10 := n % 10
	var m100 := n % 100
	match base:
		"ja", "zh", "ko", "vi", "th", "id", "ms":
			return "other"
		"fr", "pt":
			return "one" if n == 0 or n == 1 else "other"
		"ru", "uk", "be":
			if m10 == 1 and m100 != 11:
				return "one"
			if m10 >= 2 and m10 <= 4 and not (m100 >= 12 and m100 <= 14):
				return "few"
			return "many"
		"pl":
			if n == 1:
				return "one"
			if m10 >= 2 and m10 <= 4 and not (m100 >= 12 and m100 <= 14):
				return "few"
			return "many"
		"cs", "sk":
			if n == 1:
				return "one"
			if n >= 2 and n <= 4:
				return "few"
			return "other"
		"ar":
			if n == 0:
				return "zero"
			if n == 1:
				return "one"
			if n == 2:
				return "two"
			if m100 >= 3 and m100 <= 10:
				return "few"
			if m100 >= 11:
				return "many"
			return "other"
		_:
			return "one" if n == 1 else "other"


## Plural-aware text: tn("%d coin", "%d coins", 3). Translators add "<key>#few" etc. entries; "#one" and "#other" fall back to the originals.
func tn(singular: String, plural: String, n: int) -> String:
	var cat := plural_category(language, n)
	var base := plural if cat != "one" else singular
	var out := base
	if language == default_language or not tables.has(language):
		out = singular if n == 1 else plural
	elif language == "pseudo":
		out = pseudo(singular if n == 1 else plural)
	else:
		var key := key_of(singular) + "#" + cat
		var table: Dictionary = tables[language]
		if table.has(key):
			out = str(table[key])
		elif table.has(key_of(singular)) and cat == "one":
			out = str(table[key_of(singular)])
		elif table.has(key_of(plural)) and cat != "one":
			out = str(table[key_of(plural)])
	return out % n if out.contains("%d") else out


## Loads fallback fonts per language from res://kiln/i18n/_fonts.json {"ja": "res://fonts/NotoSansJP.ttf"}.
func apply_fonts() -> void:
	var p := DIR + "/_fonts.json"
	if not FileAccess.file_exists(p):
		return
	var map = JSON.parse_string(FileAccess.get_file_as_string(p))
	if not (map is Dictionary):
		return
	var path := str(map.get(language, map.get(language.split("-")[0], "")))
	if path == "" or not ResourceLoader.exists(path):
		return
	var f = load(path)
	var base: Font = ThemeDB.fallback_font
	if f is Font and base != null:
		base.fallbacks = [f]


class KilnTranslation extends Translation:
	var source: Node = null

	func _get_message(src_message: StringName, _context: StringName) -> StringName:
		return StringName(source.t(String(src_message))) if source != null else src_message

	func _get_plural_message(src_message: StringName, src_plural_message: StringName, n: int, _context: StringName) -> StringName:
		return StringName(source.tn(String(src_message), String(src_plural_message), n)) if source != null else src_message


## Lets Godot's own auto-translation (Label, Button and tr() in your scenes) use these tables.
func _install_translations() -> void:
	for lang in tables.keys():
		if str(lang).begins_with("_") or lang == default_language:
			continue
		var tr_obj := KilnTranslation.new()
		tr_obj.source = self
		tr_obj.locale = str(lang)
		TranslationServer.add_translation(tr_obj)
	TranslationServer.set_locale(language if language != "pseudo" else default_language)


## The voice file for the current language: <folder>/<lang>/<file> or <name>_<lang>.<ext> when one exists, else the original.
func voice_path(path: String) -> String:
	if path == "" or language == default_language:
		return path
	var by_folder := path.get_base_dir().path_join(language).path_join(path.get_file())
	if ResourceLoader.exists(by_folder):
		return by_folder
	var by_name := "%s_%s.%s" % [path.get_basename(), language, path.get_extension()]
	if ResourceLoader.exists(by_name):
		return by_name
	return path


## The text in the current language, or the original when there is none.
func t(text: String) -> String:
	if language == "pseudo":
		return pseudo(text) if text != "" else text
	if text == "" or language == default_language or not tables.has(language):
		return text
	return str(tables[language].get(key_of(text), text))


## Switches language (saved in the player's settings), mirrors the layout for right-to-left languages and emits language_changed.
func set_language(lang: String) -> void:
	language = lang
	var s := get_node_or_null("/root/KilnSave")
	if s != null:
		s.set_setting("language", lang)
	## Controls inherit their layout direction from the locale, so switching it mirrors every UI that did not pin a direction.
	TranslationServer.set_locale(lang if lang != "pseudo" else default_language)
	apply_fonts()
	language_changed.emit(lang)
