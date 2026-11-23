extends SceneTree

func _initialize():
	var vp := SubViewport.new()
	vp.name = "KilnView"
	vp.size = Vector2i(1280, 720)
	vp.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	vp.handle_input_locally = true
	root.add_child(vp)
	RenderingServer.viewport_set_active(root.get_viewport_rid(), false)
