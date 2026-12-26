class_name KilnPictureViewer
extends Control
## Kiln Kit: shows pictures one after the other over the whole screen, with the censor areas painted on them. A click,
## Space, Enter or a pad's accept button goes on, a right click or Left goes back, Escape or a pad's cancel button closes.

signal _stepped(by: int)

const CENSOR := "res://addons/kiln_censor/censor.gd"
const CLOSE := 0

var _picture: TextureRect
var _counter: Label


func _init() -> void:
	name = "ImageViewer"
	mouse_filter = Control.MOUSE_FILTER_STOP
	var back := ColorRect.new()
	back.color = Color.BLACK
	back.set_anchors_preset(Control.PRESET_FULL_RECT)
	back.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(back)
	_picture = TextureRect.new()
	_picture.name = "Picture"
	_picture.set_anchors_preset(Control.PRESET_FULL_RECT)
	_picture.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_picture.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	_picture.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_picture)
	_counter = Label.new()
	_counter.name = "Counter"
	_counter.position = Vector2(16, 12)
	add_child(_counter)


## Shows the picture files [param pages] over [param parent] and returns once the player has closed them.
static func open(parent: Node, pages: Array) -> void:
	if pages.is_empty():
		return
	var viewer := KilnPictureViewer.new()
	parent.add_child(viewer)
	viewer.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var at := 0
	while at < pages.size():
		viewer._show(str(pages[at]), "%d / %d" % [at + 1, pages.size()] if pages.size() > 1 else "")
		var step: int = await viewer._stepped
		if step == CLOSE:
			break
		at = maxi(at + step, 0)
	viewer.queue_free()


func _show(path: String, count: String) -> void:
	_picture.texture = load(path) as Texture2D if ResourceLoader.exists(path) else null
	_counter.text = count
	if ResourceLoader.exists(CENSOR):
		load(CENSOR).apply_regions(_picture, path)


# The wheel and other keys do nothing, and nothing behind the pictures hears a step.
func _input(event: InputEvent) -> void:
	var step: Variant = null
	if event is InputEventMouseButton and event.pressed:
		step = {MOUSE_BUTTON_LEFT: 1, MOUSE_BUTTON_RIGHT: -1}.get(event.button_index)
	elif event.is_action_pressed("ui_cancel"):
		step = CLOSE
	elif event.is_action_pressed("ui_accept") or event.is_action_pressed("ui_right"):
		step = 1
	elif event.is_action_pressed("ui_left"):
		step = -1
	if step != null:
		get_viewport().set_input_as_handled()
		_stepped.emit(step)
