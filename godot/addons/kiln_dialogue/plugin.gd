@tool
extends EditorPlugin
## Registers the importer that turns .kdlg files into KilnDialogueResource.
## The KilnDialogue and KilnDialogueBox nodes are available through their class_name (Add Node).

var _importer: EditorImportPlugin


func _enter_tree() -> void:
	_importer = preload("kiln_dialogue_importer.gd").new()
	add_import_plugin(_importer)


func _exit_tree() -> void:
	if _importer != null:
		remove_import_plugin(_importer)
		_importer = null
