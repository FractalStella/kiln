class_name KilnSceneMenu
extends Control
## The title screen of a KilnSceneBook: one button per scene, then Quit. Opening a scene shows a
## KilnSceneView over the menu; leaving it comes back here.

@export var book: KilnSceneBook

var _list: VBoxContainer
var _player: KilnSceneView


func _ready() -> void:
	# One that was not given a size (added from code) fills the screen.
	set_anchors_preset(Control.PRESET_FULL_RECT, size == Vector2.ZERO)
	if book == null:
		push_warning("KilnSceneMenu: no book set")
		return
	var bg := ColorRect.new()
	bg.color = book.menu_color
	bg.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(bg)
	if book.menu_background != null:
		add_child(KilnScenesUI.cover(book.menu_background))
	var center := CenterContainer.new()
	center.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(center)
	_list = VBoxContainer.new()
	_list.add_theme_constant_override("separation", 16)
	center.add_child(_list)
	var title := Label.new()
	title.text = book.title
	title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	title.add_theme_font_size_override("font_size", 84)
	title.add_theme_color_override("font_color", book.accent)
	_list.add_child(title)
	for i in book.scenes.size():
		var s := book.scenes[i]
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 12)
		row.alignment = BoxContainer.ALIGNMENT_CENTER
		_list.add_child(row)
		if s.thumbnail != null:
			var t := TextureRect.new()
			t.texture = s.thumbnail
			t.custom_minimum_size = Vector2(72, 72)
			t.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
			t.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
			row.add_child(t)
		var b := KilnScenesUI.button(book, s.name, Vector2(520, 72), 30)
		row.add_child(b)
		b.pressed.connect(open.bind(i))
		if i == 0:
			b.grab_focus.call_deferred()
	var q := KilnScenesUI.button(book, book.quit_label, Vector2(520, 72), 30)
	_list.add_child(q)
	q.pressed.connect(func() -> void: get_tree().quit())
	KilnScenesUI.play_music(get_tree(), book.menu_music)


## Plays scene `index` over the menu.
func open(index: int) -> void:
	if _player != null:
		_player.queue_free()
	_player = KilnSceneView.new()
	_player.book = book
	_player.scene_index = index
	_player.left.connect(_back)
	add_child(_player)


func _back() -> void:
	if _player != null:
		_player.queue_free()
		_player = null
	KilnScenesUI.play_music(get_tree(), book.menu_music)
	if _list != null and _list.get_child_count() > 1:
		var first := _list.get_child(1)
		var b := first.get_child(first.get_child_count() - 1) as Button
		if b != null:
			b.grab_focus.call_deferred()
