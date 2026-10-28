extends SceneTree
# Loads every *.gdshader in the project dir and renders it for two frames; shader compile errors show up as SHADER ERROR lines in the log.
# Usage: copy dumped shaders + this file + a project.godot next to each other, run `godot --headless -s check.gd` (see README "Screen FX").
func _init():
	var d := DirAccess.open("res://")
	for f in d.get_files():
		if not f.ends_with(".gdshader"): continue
		var sh := load("res://" + f) as Shader
		var m := ShaderMaterial.new(); m.shader = sh
		var cr := ColorRect.new(); cr.material = m; cr.size = Vector2(64, 64); root.add_child(cr)
		await process_frame
		await process_frame
		print("LOADED ", f, " uniforms=", sh.get_shader_uniform_list().size())
	quit(0)
