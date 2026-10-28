@tool
class_name KilnDialogueResource
extends Resource
## Parsed contents of a .kdlg file written by KILN's dialogue editor.

@export var data: Dictionary = {}
## res:// path of the original .kdlg (used to find the portrait PNGs next to it).
@export var source_path: String = ""


func get_title() -> String:
	return str(data.get("name", ""))


func get_graph_names() -> PackedStringArray:
	var out := PackedStringArray()
	for g in data.get("graphs", []):
		out.append(str((g as Dictionary).get("name", "")))
	return out


## Find a conversation by name or id. Returns {} when missing.
func get_graph(key: String) -> Dictionary:
	for g in data.get("graphs", []):
		var gd: Dictionary = g
		if str(gd.get("id", "")) == key or str(gd.get("name", "")) == key:
			return gd
	return {}


func get_character(id: String) -> Dictionary:
	for c in data.get("characters", []):
		var cd: Dictionary = c
		if str(cd.get("id", "")) == id or str(cd.get("name", "")) == id:
			return cd
	return {}


func get_variable_defaults() -> Dictionary:
	var out := {}
	for v in data.get("variables", []):
		var vd: Dictionary = v
		out[str(vd.get("name", ""))] = vd.get("default")
	return out


func get_function_names() -> PackedStringArray:
	var out := PackedStringArray()
	for f in data.get("functions", []):
		out.append(str((f as Dictionary).get("name", "")))
	return out
