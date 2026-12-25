class_name KilnGalleryView
extends Control
## Kiln Kit: the gallery / replay room, generated from KilnGallery's unlocks. Add it to any scene; it fills itself.
## Locked moments show a dark card, unlocked ones replay when clicked.

signal replay_requested(id: String)
signal closed

@export var columns := 4
@export var title_text := "Gallery"
@export var silhouettes := true
@export var show_unlock_all := false
## Show only moments with this cast member (a moment's "cast" list). Empty shows a "Who" picker when moments name any.
@export var character := ""
## What stands behind the pictures. Transparent shows the scene behind the gallery.
@export var background := Color("12100f")


func _gallery_t(text: String) -> String:
	return tr(text)


var _grid: GridContainer
var _filter: OptionButton
var _who: OptionButton
var _count: Label
var _page := 0
var _pages_total := 0
var _viewer: Control = null

signal _option_done
signal _viewer_step(step: int)


func _ready() -> void:
	# One that was not given a size (added from code) fills the screen.
	set_anchors_preset(Control.PRESET_FULL_RECT, size == Vector2.ZERO)
	if background.a > 0.0:
		var back := ColorRect.new()
		back.color = background
		back.set_anchors_preset(Control.PRESET_FULL_RECT)
		add_child(back)
	var col := VBoxContainer.new()
	col.set_anchors_preset(Control.PRESET_FULL_RECT)
	col.offset_left = 24
	col.offset_top = 24
	col.offset_right = -24
	col.offset_bottom = -24
	add_child(col)
	var head := HBoxContainer.new()
	head.add_theme_constant_override("separation", 16)
	col.add_child(head)
	var title := Label.new()
	title.text = _gallery_t(title_text)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(title)
	_count = Label.new()
	head.add_child(_count)
	_filter = OptionButton.new()
	_filter.item_selected.connect(func(_i: int) -> void: refresh())
	head.add_child(_filter)
	_who = OptionButton.new()
	_who.name = "Who"
	_who.item_selected.connect(func(_i: int) -> void: refresh())
	head.add_child(_who)
	if show_unlock_all:
		var all := CheckButton.new()
		all.name = "UnlockAll"
		all.text = "Unlock all"
		var gallery0 := get_node_or_null("/root/KilnGallery")
		all.button_pressed = gallery0 != null and gallery0.unlock_all_enabled()
		all.toggled.connect(func(on: bool) -> void:
			var g := get_node_or_null("/root/KilnGallery")
			if g != null:
				g.set_unlock_all(on)
			refresh())
		head.add_child(all)
	var back := Button.new()
	back.text = "Back"
	back.pressed.connect(func() -> void: closed.emit())
	head.add_child(back)
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	col.add_child(scroll)
	_grid = GridContainer.new()
	_grid.columns = columns
	_grid.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(_grid)
	_filter.add_item("All")
	var tags := {}
	var gallery := get_node_or_null("/root/KilnGallery")
	if gallery != null:
		for id in gallery.moment_ids():
			for t in gallery.moments[id].get("tags", []):
				tags[t] = true
	for t in tags:
		_filter.add_item(str(t))
	_who.add_item("Everyone")
	var people := {}
	if gallery != null:
		for id in gallery.moment_ids():
			for who in gallery.moments[id].get("cast", []):
				people[str(who)] = true
	for who in people:
		var label := str(who)
		var narration := get_node_or_null("/root/KilnNarration")
		if narration != null:
			label = narration.cast.character_name(str(who))
		_who.add_item(_gallery_t(label))
		_who.set_item_metadata(_who.item_count - 1, str(who))
	_who.visible = character == "" and not people.is_empty()
	refresh()


## The cast member the gallery shows now ("" = everyone).
func who() -> String:
	if character != "":
		return character
	if _who == null or _who.selected <= 0:
		return ""
	return str(_who.get_item_metadata(_who.selected))


## Rebuilds the grid for the current filters.
func refresh() -> void:
	for c in _grid.get_children():
		_grid.remove_child(c)
		c.queue_free()
	var gallery := get_node_or_null("/root/KilnGallery")
	if gallery == null:
		return
	var tag := "" if _filter.selected <= 0 else _filter.get_item_text(_filter.selected)
	var shown := 0
	for id in gallery.moment_ids():
		var m: Dictionary = gallery.moments[id]
		if tag != "" and not (m.get("tags", []) as Array).has(tag):
			continue
		if who() != "" and not (m.get("cast", []) as Array).has(who()):
			continue
		shown += 1
		var open: bool = gallery.is_unlocked(id)
		var b := Button.new()
		b.name = "Moment_" + id
		b.custom_minimum_size = Vector2(200, 130)
		b.text = _gallery_t(str(m.get("title", id))) if open else "???"
		b.disabled = not open
		var thumb := str(m.get("thumb", ""))
		if thumb != "" and ResourceLoader.exists(thumb) and (open or silhouettes):
			if not ResourceLoader.has_cached(thumb) and ResourceLoader.load_threaded_request(thumb) == OK:
				_icon_later(b, thumb)
			else:
				b.icon = load(thumb)
			b.expand_icon = true
			b.icon_alignment = HORIZONTAL_ALIGNMENT_CENTER
			b.vertical_icon_alignment = VERTICAL_ALIGNMENT_TOP
			if not open:
				b.add_theme_color_override("icon_disabled_color", Color.BLACK)
		b.pressed.connect(func() -> void: open_moment(id))
		_grid.add_child(b)
	_count.text = tr("%d%% unlocked") % int(round(gallery.completion() * 100.0))


# The picture loads on a background thread (Godot's ResourceLoader) so a big gallery opens at once.
func _icon_later(button: Button, path: String) -> void:
	while ResourceLoader.load_threaded_get_status(path) == ResourceLoader.THREAD_LOAD_IN_PROGRESS:
		await get_tree().process_frame
	var tex: Resource = ResourceLoader.load_threaded_get(path) if ResourceLoader.load_threaded_get_status(path) == ResourceLoader.THREAD_LOAD_LOADED else null
	if is_instance_valid(button) and tex is Texture2D:
		button.icon = tex


## Opens a moment: its choices, then the picture viewer or the replay.
func open_moment(id: String) -> void:
	var gallery := get_node_or_null("/root/KilnGallery")
	if gallery == null or not gallery.is_unlocked(id):
		return
	var m: Dictionary = gallery.moments[id]
	var options: Array = m.get("options", [])
	var chosen := -1
	if not options.is_empty():
		chosen = await _choose_option(m, options)
		if chosen < 0:
			return
	if str(m.get("kind", "scene")) == "image":
		await view_images(m)
		return
	replay_requested.emit(id)
	gallery.play_moment(id, chosen)


func _choose_option(m: Dictionary, options: Array) -> int:
	var overlay := ColorRect.new()
	overlay.name = "OptionPicker"
	overlay.color = Color(0, 0, 0, 0.7)
	overlay.set_anchors_preset(Control.PRESET_FULL_RECT)
	var centre := CenterContainer.new()
	centre.set_anchors_preset(Control.PRESET_FULL_RECT)
	overlay.add_child(centre)
	var box := VBoxContainer.new()
	centre.add_child(box)
	var heading := Label.new()
	heading.text = _gallery_t(str(m.get("option_title", "Version")))
	box.add_child(heading)
	var result: Array = [-2]
	for i in options.size():
		var button := Button.new()
		button.name = "Option_%d" % i
		button.text = _gallery_t(str(options[i].get("label", "Option %d" % (i + 1))))
		button.pressed.connect(func() -> void:
			result[0] = i
			_option_done.emit())
		box.add_child(button)
	var cancel := Button.new()
	cancel.name = "Option_cancel"
	cancel.text = "Cancel"
	cancel.pressed.connect(func() -> void:
		result[0] = -1
		_option_done.emit())
	box.add_child(cancel)
	add_child(overlay)
	await _option_done
	overlay.queue_free()
	return int(result[0])


## A full-screen picture viewer: click or press a key for the next page, Escape or the last click closes it.
func view_images(m: Dictionary) -> void:
	var pages: Array = (m.get("pages", []) as Array).duplicate()
	if pages.is_empty() and str(m.get("path", "")) != "":
		pages.append(str(m["path"]))
	if pages.is_empty():
		return
	var viewer := Control.new()
	viewer.name = "ImageViewer"
	viewer.set_anchors_preset(Control.PRESET_FULL_RECT)
	viewer.mouse_filter = Control.MOUSE_FILTER_STOP
	var back := ColorRect.new()
	back.color = Color.BLACK
	back.set_anchors_preset(Control.PRESET_FULL_RECT)
	viewer.add_child(back)
	var picture := TextureRect.new()
	picture.name = "Picture"
	picture.set_anchors_preset(Control.PRESET_FULL_RECT)
	picture.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	picture.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	viewer.add_child(picture)
	var counter := Label.new()
	counter.name = "Counter"
	counter.position = Vector2(16, 12)
	viewer.add_child(counter)
	add_child(viewer)
	_page = 0
	_pages_total = pages.size()
	while _page < pages.size():
		var path := str(pages[_page])
		picture.texture = load(path) as Texture2D if ResourceLoader.exists(path) else null
		counter.text = "%d / %d" % [_page + 1, pages.size()] if pages.size() > 1 else ""
		var step: int = await _viewer_step
		if step == 0:
			break
		_page = maxi(_page + step, 0)
	viewer.queue_free()
	_viewer = null


func _gui_input(event: InputEvent) -> void:
	_viewer_input(event)


func _input(event: InputEvent) -> void:
	_viewer_input(event)


func _viewer_input(event: InputEvent) -> void:
	if find_child("ImageViewer", false, false) == null:
		return
	# Only clicks, arrows, Space, Enter and Escape page; the wheel and modifier keys do nothing.
	if event is InputEventMouseButton and event.pressed and event.button_index in [MOUSE_BUTTON_LEFT, MOUSE_BUTTON_RIGHT]:
		get_viewport().set_input_as_handled()
		_viewer_step.emit(-1 if event.button_index == MOUSE_BUTTON_RIGHT else 1)
	elif event is InputEventKey and event.pressed and not event.echo:
		var step: Variant = {KEY_ESCAPE: 0, KEY_LEFT: -1, KEY_RIGHT: 1, KEY_SPACE: 1, KEY_ENTER: 1, KEY_KP_ENTER: 1}.get(event.keycode)
		if step != null:
			get_viewport().set_input_as_handled()
			_viewer_step.emit(step)
