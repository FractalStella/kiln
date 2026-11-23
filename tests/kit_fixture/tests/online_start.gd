extends Node
func _ready():
	var n := Node.new()
	n.set_script(load("res://tests/online_runner.gd"))
	get_tree().root.add_child.call_deferred(n)
