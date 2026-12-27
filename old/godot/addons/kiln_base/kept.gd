class_name KilnKept
extends RefCounted
## Kiln Kit: keeps what a node gives with get_state() and takes with set_state(). Project Settings > kiln/<id>/scope:
## "player" (default) keeps it for the player in user://<id>.json, whatever save slot is played; "save" keeps it in each
## save slot through the Save package (without it, it lasts until the game closes).

var file: String
## "player" or "save".
var scope := "player"
var _node: Node
var _id: String


func _init(node: Node, id: String) -> void:
	_node = node
	_id = id
	file = "user://%s.json" % id


## Brings back what was kept. Call it in _ready(), once the node's own data is read.
func start() -> void:
	scope = str(ProjectSettings.get_setting("kiln/%s/scope" % _id, "player"))
	if scope == "save":
		# KilnSave may be an autoload that comes later.
		_register.call_deferred()
	elif FileAccess.file_exists(file):
		var kept: Variant = JSON.parse_string(FileAccess.get_file_as_string(file))
		if kept is Dictionary:
			_node.set_state(kept)


func _register() -> void:
	var save := _node.get_node_or_null("/root/KilnSave")
	if save != null:
		save.register(_id, _node.get_state, _node.set_state)


## Call it after every change. With "save", the save slot asks for the data itself.
func write() -> void:
	if scope == "save":
		return
	# Written to a spare file first, so a crash in the middle cannot wipe what was kept.
	var f := FileAccess.open(file + ".tmp", FileAccess.WRITE)
	if f == null:
		return
	f.store_string(JSON.stringify(_node.get_state()))
	f.close()
	DirAccess.rename_absolute(file + ".tmp", file)
