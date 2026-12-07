extends Node

# Text templates for dialogue, descriptions and any line a writer wants to adapt to the game's state.
#   {name}                      a variable (the call's own values first, then KilnSave vars, flags and switches)
#   {they:who} {them:who} {their:who} {theirs:who} {themself:who}
#                               pronouns of whoever the variable `who` holds: she, he, they or it
#   {They:who}                  the same with a capital letter
#   {is:who} {are:who} {has:who} {was:who}   verbs that agree with the pronoun
#   {s:who}                     "s" for she/he/it and nothing for they: "she run{s:who}"
#   {if cond}..{elif cond}..{else}..{end}    blocks, nested as deep as needed
#   {#coins:coin|coins}         plural by the number in a variable (uses KilnI18n.tn when it is installed)
#   {~red|green|blue}           one of the options at random
#   \{ and \}                   literal braces
# Other languages: res://kiln/pronouns.json = {"fr": {"pronouns": {"she": ["elle", "la", "sa", "la sienne", "elle-même"], ...},
#   "verbs": {"is": ["est", "sont"]}}} replaces the English words while KilnI18n speaks that language (extra pronoun sets allowed).
# Conditions: name, not name, name == x, name != x, name > n, >=, <, <=, item:id >= n, joined by `and` / `or`.

const PRONOUNS := {
	"she": ["she", "her", "her", "hers", "herself"],
	"he": ["he", "him", "his", "his", "himself"],
	"they": ["they", "them", "their", "theirs", "themself"],
	"it": ["it", "it", "its", "its", "itself"],
}
const PRONOUN_TAGS := ["they", "them", "their", "theirs", "themself"]
const VERBS := {
	"is": ["is", "are"],
	"are": ["is", "are"],
	"was": ["was", "were"],
	"were": ["was", "were"],
	"has": ["has", "have"],
	"have": ["has", "have"],
	"does": ["does", "do"],
	"do": ["does", "do"],
}

var rng := RandomNumberGenerator.new()
var warnings: Array = []
var language_tables := {}
const TABLES_PATH := "res://kiln/pronouns.json"


func _ready() -> void:
	rng.randomize()
	reload_tables()


## Re-reads kiln/pronouns.json.
func reload_tables() -> void:
	language_tables = {}
	if FileAccess.file_exists(TABLES_PATH):
		var parsed: Variant = JSON.parse_string(FileAccess.get_file_as_string(TABLES_PATH))
		if parsed is Dictionary:
			language_tables = parsed


func _language() -> String:
	var i18n := get_node_or_null("/root/KilnI18n")
	return str(i18n.language) if i18n != null else TranslationServer.get_locale().substr(0, 2)


## Pronoun sets for the current language: English merged with the language's own table.
func pronoun_table() -> Dictionary:
	var out := PRONOUNS.duplicate()
	var own: Dictionary = language_tables.get(_language(), {}).get("pronouns", {})
	for key in own:
		if own[key] is Array and (own[key] as Array).size() == 5:
			out[str(key)] = own[key]
	return out


## Agreeing verbs for the current language.
func verb_table() -> Dictionary:
	var out := VERBS.duplicate()
	var own: Dictionary = language_tables.get(_language(), {}).get("verbs", {})
	for key in own:
		var forms: Variant = own[key]
		if forms is String:
			forms = (forms as String).split("|")
		if forms is Array or forms is PackedStringArray:
			if forms.size() == 2:
				out[str(key)] = [str(forms[0]), str(forms[1])]
	return out


func _save() -> Node:
	return get_node_or_null("/root/KilnSave")


## True when the name is a call value, a variable, a flag or a switch.
func has_value(name: String, ctx: Dictionary) -> bool:
	if ctx.has(name):
		return true
	var s := _save()
	if s == null:
		return false
	return s.data["vars"].has(name) or s.data["flags"].has(name) or s.data["switches"].has(name)


## The value behind a name, looking in the call's values first.
func value_of(name: String, ctx: Dictionary) -> Variant:
	if ctx.has(name):
		return ctx[name]
	var s := _save()
	if s == null:
		return null
	if s.data["vars"].has(name):
		return s.data["vars"][name]
	if s.data["flags"].has(name):
		return s.data["flags"][name]
	if s.data["switches"].has(name):
		return s.data["switches"][name]
	return null


## "she", "he", "they" or "it" for whoever the variable holds.
func pronoun_set(who: String, ctx: Dictionary) -> String:
	var raw: Variant = value_of(who, ctx)
	var key := str(raw).to_lower() if raw != null else "they"
	return key if pronoun_table().has(key) else "they"


func _capital(text: String) -> String:
	return text.substr(0, 1).to_upper() + text.substr(1) if text != "" else text


# ---- parsing ------------------------------------------------------------------
func _tokens(template: String) -> Array:
	var out: Array = []
	var buffer := ""
	var i := 0
	var n := template.length()
	while i < n:
		var c := template[i]
		if c == "\\" and i + 1 < n and (template[i + 1] == "{" or template[i + 1] == "}"):
			buffer += template[i + 1]
			i += 2
		elif c == "{":
			var close := template.find("}", i + 1)
			if close < 0:
				buffer += c
				i += 1
			else:
				if buffer != "":
					out.append({"t": "text", "s": buffer})
					buffer = ""
				out.append({"t": "tag", "s": template.substr(i + 1, close - i - 1).strip_edges()})
				i = close + 1
		else:
			buffer += c
			i += 1
	if buffer != "":
		out.append({"t": "text", "s": buffer})
	return out


func _is_keyword(tag: String, word: String) -> bool:
	return tag == word or tag.begins_with(word + " ")


# Returns [nodes, next index, the closing keyword that stopped the block ("" at the end of the text)].
func _block(tokens: Array, start: int, stops: Array, problems: Array) -> Array:
	var nodes: Array = []
	var i := start
	while i < tokens.size():
		var token: Dictionary = tokens[i]
		if token["t"] == "text":
			nodes.append(token)
			i += 1
			continue
		var tag: String = token["s"]
		for stop in stops:
			if _is_keyword(tag, stop):
				return [nodes, i, stop]
		if _is_keyword(tag, "if"):
			var branches: Array = []
			var cond: String = tag.substr(2).strip_edges()
			var cursor := i + 1
			while true:
				var inner := _block(tokens, cursor, ["elif", "else", "end"], problems)
				branches.append({"cond": cond, "nodes": inner[0]})
				cursor = inner[1]
				if inner[2] == "":
					problems.append("{if %s} is never closed with {end}" % cond)
					break
				var closing: String = tokens[cursor]["s"]
				cursor += 1
				if inner[2] == "end":
					break
				cond = closing.substr(4).strip_edges() if inner[2] == "elif" else ""
			nodes.append({"t": "if", "branches": branches})
			i = cursor
		elif _is_keyword(tag, "elif") or _is_keyword(tag, "else") or tag == "end":
			problems.append("{%s} without a matching {if}" % tag)
			i += 1
		else:
			nodes.append(token)
			i += 1
	return [nodes, i, ""]


## Parses a template into blocks and a list of problems.
func parse(template: String) -> Dictionary:
	var problems: Array = []
	var result := _block(_tokens(template), 0, [], problems)
	return {"nodes": result[0], "problems": problems}


# ---- conditions ---------------------------------------------------------------
func _operand(text: String, ctx: Dictionary, bare_word_is_text: bool = false) -> Variant:
	var s := text.strip_edges()
	if s.length() >= 2 and ((s.begins_with("\"") and s.ends_with("\"")) or (s.begins_with("'") and s.ends_with("'"))):
		return s.substr(1, s.length() - 2)
	if s.is_valid_float():
		return s.to_float() if s.contains(".") else s.to_int()
	if s == "true":
		return true
	if s == "false":
		return false
	if s.begins_with("item:"):
		var sv := _save()
		return sv.item_count(s.substr(5)) if sv != null else 0
	if has_value(s, ctx):
		return value_of(s, ctx)
	return s if bare_word_is_text else null


func _truthy(v: Variant) -> bool:
	if v == null:
		return false
	if v is bool:
		return v
	if v is int or v is float:
		return v != 0
	return str(v) != "" and str(v) != "false" and str(v) != "0"


func _compare(left: Variant, op: String, right: Variant) -> bool:
	if left == null:
		left = 0 if (right is int or right is float) else ""
	if right == null:
		right = 0 if (left is int or left is float) else ""
	var numeric := (left is int or left is float) and (right is int or right is float)
	match op:
		"==":
			return float(left) == float(right) if numeric else str(left) == str(right)
		"!=":
			return float(left) != float(right) if numeric else str(left) != str(right)
		">":
			return float(left) > float(right) if numeric else str(left) > str(right)
		">=":
			return float(left) >= float(right) if numeric else str(left) >= str(right)
		"<":
			return float(left) < float(right) if numeric else str(left) < str(right)
		"<=":
			return float(left) <= float(right) if numeric else str(left) <= str(right)
	return false


func _atom(text: String, ctx: Dictionary) -> bool:
	var s := text.strip_edges()
	if s.begins_with("not "):
		return not _atom(s.substr(4), ctx)
	for op in ["==", "!=", ">=", "<=", ">", "<"]:
		var at := s.find(" %s " % op)
		if at >= 0:
			return _compare(_operand(s.substr(0, at), ctx), op, _operand(s.substr(at + op.length() + 2), ctx, true))
	return _truthy(_operand(s, ctx))


## Evaluates a condition such as [code]gold >= 5 and not met[/code].
func check(condition: String, ctx: Dictionary = {}) -> bool:
	for group in condition.split(" or "):
		var all_true := true
		for part in group.split(" and "):
			if not _atom(part, ctx):
				all_true = false
				break
		if all_true:
			return true
	return false


# ---- rendering ----------------------------------------------------------------
func _plural(variable: String, singular: String, plural: String, ctx: Dictionary) -> String:
	var count := int(float(str(value_of(variable, ctx)))) if has_value(variable, ctx) else 0
	var i18n := get_node_or_null("/root/KilnI18n")
	if i18n != null:
		return i18n.tn(singular, plural, count)
	return singular if count == 1 else plural


func _tag(tag: String, ctx: Dictionary) -> String:
	if tag.begins_with("~"):
		var options := tag.substr(1).split("|")
		return options[rng.randi() % options.size()] if options.size() > 0 else ""
	if tag.begins_with("#"):
		var colon := tag.find(":")
		if colon > 0:
			var forms := tag.substr(colon + 1).split("|")
			if forms.size() == 2:
				return _plural(tag.substr(1, colon - 1).strip_edges(), forms[0], forms[1], ctx)
		warnings.append("bad plural tag {%s}" % tag)
		return "{%s}" % tag
	var colon_at := tag.find(":")
	if colon_at > 0:
		var head := tag.substr(0, colon_at).strip_edges()
		var who := tag.substr(colon_at + 1).strip_edges()
		var lower := head.to_lower()
		var set_key := pronoun_set(who, ctx)
		var table := pronoun_table()
		var verbs := verb_table()
		if PRONOUN_TAGS.has(lower):
			var word: String = table[set_key][PRONOUN_TAGS.find(lower)]
			return _capital(word) if head != lower else word
		if verbs.has(lower):
			var verb: String = verbs[lower][1 if set_key == "they" else 0]
			return _capital(verb) if head != lower else verb
		if lower == "s":
			return "" if set_key == "they" else "s"
	if has_value(tag, ctx):
		return str(value_of(tag, ctx))
	warnings.append("unknown value {%s}" % tag)
	return "{%s}" % tag


func _run(nodes: Array, ctx: Dictionary) -> String:
	var out := ""
	for node in nodes:
		match node["t"]:
			"text":
				out += node["s"]
			"tag":
				out += _tag(node["s"], ctx)
			"if":
				for branch in node["branches"]:
					if branch["cond"] == "" or check(branch["cond"], ctx):
						out += _run(branch["nodes"], ctx)
						break
	return out


## Fills in a template: {variables}, {They:hero}, {if}...{end}, {#coins:coin|coins}, {~a|b}.
func render(template: String, ctx: Dictionary = {}) -> String:
	if not template.contains("{") and not template.contains("\\"):
		return template
	var parsed := parse(template)
	for problem in parsed["problems"]:
		warnings.append(problem)
	return _run(parsed["nodes"], ctx)


# Everything wrong with a template, for a writer's checker: unclosed blocks, stray tags, unknown values.
## Lists what is wrong with a template: unclosed blocks, stray tags, unknown values.
func lint(template: String, ctx: Dictionary = {}) -> Array:
	var before := warnings.size()
	var parsed := parse(template)
	var found: Array = parsed["problems"].duplicate()
	_run(parsed["nodes"], ctx)
	for i in range(before, warnings.size()):
		found.append(warnings[i])
	warnings.resize(before)
	return found
