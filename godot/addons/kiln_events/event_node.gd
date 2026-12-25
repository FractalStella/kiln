class_name KilnEvent
extends Area2D
## Kiln Kit: put this on an Area2D with a CollisionShape2D, point it at an event file made in Kiln (Hub > Events).
## Triggers (per page): "action" = player stands in the area and presses ui_accept, "touch" = player walks in,
## "auto" = runs once when the scene starts, "parallel" = repeats while the conditions hold.

@export_file("*.json") var event_file := ""
@export_multiline var event_json := ""
@export var once := false

var _pages: Array = []
var _inside := false
var _busy := false


func _events() -> Node:
	return get_node_or_null("/root/KilnEvents")


func _save() -> Node:
	return get_node_or_null("/root/KilnSave")


func _ready() -> void:
	add_to_group("kiln_event")
	collision_layer = 4
	collision_mask = 2
	body_entered.connect(_on_enter)
	body_exited.connect(_on_exit)
	_load()
	var page := active_page()
	if not page.is_empty() and str(page.get("trigger", "action")) == "auto":
		run.call_deferred()


func _load() -> void:
	var text := event_json
	if event_file != "" and FileAccess.file_exists(event_file):
		text = FileAccess.get_file_as_string(event_file)
	var parsed = JSON.parse_string(text) if text != "" else null
	if parsed is Dictionary:
		_pages = parsed.get("pages", [])
	elif parsed is Array:
		_pages = [{"trigger": "action", "commands": parsed}]


## The first page whose conditions pass, or an empty Dictionary.
func active_page() -> Dictionary:
	var ev := _events()
	for i in range(_pages.size() - 1, -1, -1):
		if ev == null or ev.check(_pages[i].get("conditions")):
			return _pages[i]
	return {}


func _key() -> String:
	var scene := get_tree().current_scene
	return "ev_done:%s:%s" % [scene.scene_file_path if scene != null else "", name]


func _on_enter(body: Node) -> void:
	if body.is_in_group("kiln_player"):
		_inside = true
		var page := active_page()
		if not page.is_empty() and str(page.get("trigger", "action")) == "touch":
			run()


func _on_exit(body: Node) -> void:
	if body.is_in_group("kiln_player"):
		_inside = false


func _process(_delta: float) -> void:
	var ev := _events()
	if _busy or ev == null or ev.running:
		return
	var page := active_page()
	if page.is_empty():
		return
	var trig := str(page.get("trigger", "action"))
	if trig == "action" and _inside and Input.is_action_just_pressed("ui_accept"):
		run()
	elif trig == "parallel":
		run()


## Runs the active page's commands.
func run() -> void:
	var ev := _events()
	var page := active_page()
	if page.is_empty() or _busy or ev == null or ev.running:
		return
	var s := _save()
	if once and s != null and s.get_flag(_key()):
		return
	_busy = true
	var ended: bool = await ev.run(page.get("commands", []), name)
	if ended and once and s != null:
		s.set_flag(_key(), true)
	_busy = false
