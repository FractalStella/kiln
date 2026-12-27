extends Node
var n := 0
func _process(_d):
	n += 1
	if n == 90 and OS.get_environment("SHOT") != "":
		get_viewport().get_texture().get_image().save_png(OS.get_environment("SHOT"))
		get_tree().quit()
