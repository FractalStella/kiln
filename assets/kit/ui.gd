extends CanvasLayer
## Kiln Kit: text box with typewriter, choices, backlog, fades, shake, toasts.
## Autoload name: KilnUI. Everything that waits is a coroutine: `await KilnUI.say("Mira", "Hello")`.

signal advanced
signal choice_made(index: int)

var test_mode := false
var test_choice := 0
var auto_mode := false
var skip_mode := false
var accent := Color(1.0, 0.48, 0.18)
var backlog: Array = []

var _root: Control
var _box: PanelContainer
var _name_panel: PanelContainer
var _name_label: Label
var _text: RichTextLabel
var _portrait: TextureRect
var _arrow: Label
var _choices: VBoxContainer
var _fade: ColorRect
var _toast: Label
var _log_panel: PanelContainer
var _log_list: VBoxContainer
var _menu: HBoxContainer
var _typing := false
var _waiting := false
var _shown := 0.0
var _speed := 40.0
var _auto_t := 0.0
var _skip_t := 0.0
var _shake := 0.0
var _shake_left := 0.0


func _ready() -> void:
	layer = 50
	process_mode = Node.PROCESS_MODE_ALWAYS
	_build()


func _style(bg: Color, border: Color) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = bg
	s.border_color = border
	s.set_border_width_all(2)
	s.set_corner_radius_all(8)
	s.content_margin_left = 18
	s.content_margin_right = 18
	s.content_margin_top = 12
	s.content_margin_bottom = 12
	return s


func _build() -> void:
	_root = Control.new()
	_root.set_anchors_preset(Control.PRESET_FULL_RECT)
	_root.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_root)

	_box = PanelContainer.new()
	_box.add_theme_stylebox_override("panel", _style(Color(0.07, 0.06, 0.06, 0.88), accent))
	_box.anchor_left = 0.05
	_box.anchor_right = 0.95
	_box.anchor_top = 0.72
	_box.anchor_bottom = 0.96
	_box.visible = false
	_box.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_root.add_child(_box)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 16)
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_box.add_child(row)
	_portrait = TextureRect.new()
	_portrait.custom_minimum_size = Vector2(140, 140)
	_portrait.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_portrait.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	_portrait.visible = false
	row.add_child(_portrait)
	var col := VBoxContainer.new()
	col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	col.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_child(col)
	_name_panel = PanelContainer.new()
	_name_panel.add_theme_stylebox_override("panel", _style(Color(0.16, 0.12, 0.1, 1.0), accent))
	_name_panel.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	_name_label = Label.new()
	_name_label.add_theme_color_override("font_color", accent)
	_name_panel.add_child(_name_label)
	col.add_child(_name_panel)
	_text = RichTextLabel.new()
	_text.bbcode_enabled = true
	_text.fit_content = false
	_text.scroll_active = false
	if "resize_font_to_fit" in _text:
		_text.resize_font_to_fit = true
		_text.minimum_font_size = 11
		_text.maximum_font_size = 16
	_text.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_text.mouse_filter = Control.MOUSE_FILTER_IGNORE
	col.add_child(_text)
	_arrow = Label.new()
	_arrow.text = "▼"
	_arrow.add_theme_color_override("font_color", accent)
	_arrow.size_flags_horizontal = Control.SIZE_SHRINK_END
	_arrow.visible = false
	col.add_child(_arrow)

	_menu = HBoxContainer.new()
	_menu.set_anchors_preset(Control.PRESET_TOP_RIGHT)
	_menu.offset_left = -300
	_menu.offset_top = 8
	_menu.offset_right = -8
	_menu.visible = false
	_root.add_child(_menu)
	for item in [["Auto", "_toggle_auto"], ["Skip", "_toggle_skip"], ["Log", "open_backlog"]]:
		var b := Button.new()
		b.text = item[0]
		b.focus_mode = Control.FOCUS_NONE
		b.pressed.connect(Callable(self, item[1]))
		_menu.add_child(b)

	_choices = VBoxContainer.new()
	_choices.set_anchors_preset(Control.PRESET_CENTER)
	_choices.anchor_left = 0.25
	_choices.anchor_right = 0.75
	_choices.anchor_top = 0.2
	_choices.anchor_bottom = 0.7
	_choices.alignment = BoxContainer.ALIGNMENT_CENTER
	_choices.add_theme_constant_override("separation", 10)
	_choices.visible = false
	_root.add_child(_choices)

	_log_panel = PanelContainer.new()
	_log_panel.add_theme_stylebox_override("panel", _style(Color(0.05, 0.04, 0.04, 0.95), accent))
	_log_panel.anchor_left = 0.1
	_log_panel.anchor_right = 0.9
	_log_panel.anchor_top = 0.08
	_log_panel.anchor_bottom = 0.9
	_log_panel.visible = false
	_root.add_child(_log_panel)
	var scroll := ScrollContainer.new()
	_log_panel.add_child(scroll)
	_log_list = VBoxContainer.new()
	_log_list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(_log_list)

	_toast = Label.new()
	_toast.set_anchors_preset(Control.PRESET_CENTER_TOP)
	_toast.offset_top = 24
	_toast.add_theme_color_override("font_color", accent)
	_toast.visible = false
	_root.add_child(_toast)

	_fade = ColorRect.new()
	_fade.set_anchors_preset(Control.PRESET_FULL_RECT)
	_fade.color = Color(0, 0, 0, 0)
	_fade.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_root.add_child(_fade)


func _save() -> Node:
	return get_node_or_null("/root/KilnSave")


func _setting(key: String, default_value: Variant) -> Variant:
	var s := _save()
	return s.get_setting(key, default_value) if s != null else default_value


func _toggle_auto() -> void:
	auto_mode = not auto_mode
	skip_mode = false


func _toggle_skip() -> void:
	skip_mode = not skip_mode
	auto_mode = false


# ---- dialogue ----------------------------------------------------------------
var nvl := false
var _nvl_panel: PanelContainer = null
var _nvl_label: RichTextLabel = null


## Switches between the normal text box and full-screen novel (NVL) mode.
func set_nvl(on: bool) -> void:
	nvl = on
	if not on and _nvl_panel != null:
		_nvl_panel.visible = false


## Empties the NVL page.
func nvl_clear() -> void:
	if _nvl_label != null:
		_nvl_label.text = ""


func _nvl_add(who: String, text: String) -> void:
	if _nvl_panel == null:
		_nvl_panel = PanelContainer.new()
		_nvl_panel.name = "NvlPanel"
		_nvl_panel.set_anchors_preset(Control.PRESET_FULL_RECT)
		_nvl_label = RichTextLabel.new()
		_nvl_label.bbcode_enabled = true
		_nvl_label.scroll_following = true
		_nvl_panel.add_child(_nvl_label)
		add_child(_nvl_panel)
	_nvl_panel.visible = true
	_nvl_label.text += ("[b]%s[/b]  " % who if who != "" else "") + text + "\n\n"


## Shows a line with the typewriter and waits until the player advances. opts can hold color, portrait and voice. Lines are added to the backlog.
func say(who: String, text: String, opts: Dictionary = {}) -> void:
	backlog.append({"who": who, "text": text, "voice": str(opts.get("voice", ""))})
	if backlog.size() > 500:
		backlog.pop_front()
	if nvl:
		_nvl_add(who, text)
		if test_mode:
			return
		_box.visible = false
		_menu.visible = true
		_waiting = true
		await _wait_advance()
		return
	if test_mode:
		return
	_box.visible = true
	_menu.visible = true
	_choices.visible = false
	_name_panel.visible = who != ""
	_name_label.text = who
	if opts.has("color"):
		_name_label.add_theme_color_override("font_color", opts["color"])
	if opts.has("portrait"):
		set_portrait(opts["portrait"])
	_text.text = text
	_text.visible_characters = 0
	_shown = 0.0
	_arrow.visible = false
	_typing = true
	_waiting = false
	_speed = float(_setting("text_speed", 40.0))
	var key := "line:" + str(hash(who + "|" + text))
	var seen: bool = _save() != null and _save().was_seen(key)
	var may_skip: bool = skip_mode and (seen or bool(_setting("skip_unseen", false)))
	if _speed <= 0.0 or may_skip:
		_finish_typing()
	await _wait_advance()
	if _save() != null:
		_save().mark_seen(key)


func _wait_advance() -> void:
	_auto_t = 0.0
	_skip_t = 0.0
	await advanced


func _finish_typing() -> void:
	_typing = false
	_text.visible_characters = -1
	_arrow.visible = true
	_waiting = true


func _process(delta: float) -> void:
	if _typing:
		_shown += delta * _speed
		_text.visible_characters = int(_shown)
		if _text.visible_characters >= _text.get_total_character_count():
			_finish_typing()
	elif _waiting:
		if skip_mode:
			_skip_t += delta
			if _skip_t > 0.05:
				_advance()
		elif auto_mode:
			_auto_t += delta
			if _auto_t >= float(_setting("auto_delay", 1.5)):
				_advance()
	if _shake_left > 0.0:
		_shake_left -= delta
		_root.position = Vector2(randf_range(-_shake, _shake), randf_range(-_shake, _shake))
		if _shake_left <= 0.0:
			_root.position = Vector2.ZERO


func _advance() -> void:
	if _waiting:
		_waiting = false
		_arrow.visible = false
		advanced.emit()


func _unhandled_input(event: InputEvent) -> void:
	if _log_panel.visible:
		if event.is_action_pressed("ui_cancel"):
			_log_panel.visible = false
			get_viewport().set_input_as_handled()
		return
	if not _box.visible or _choices.visible:
		return
	var click: bool = event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT
	if event.is_action_pressed("ui_accept") or click:
		get_viewport().set_input_as_handled()
		if _typing:
			_finish_typing()
		else:
			skip_mode = false
			auto_mode = false
			_advance()


## Shows a menu and returns the chosen index. A timeout above 0 picks default_index when time runs out.
func choose(options: Array, prompt: String = "", timeout: float = 0.0, default_index: int = 0) -> int:
	if test_mode:
		return clampi(test_choice, 0, maxi(0, options.size() - 1))
	_box.visible = prompt != ""
	if prompt != "":
		_name_panel.visible = false
		_text.text = prompt
		_text.visible_characters = -1
	_choices.visible = true
	for c in _choices.get_children():
		c.queue_free()
	var first: Button = null
	for i in range(options.size()):
		var b := Button.new()
		b.text = str(options[i])
		b.custom_minimum_size = Vector2(0, 44)
		b.pressed.connect(func() -> void: choice_made.emit(i))
		_choices.add_child(b)
		if first == null:
			first = b
	if first != null:
		first.grab_focus()
	var bar: ProgressBar = null
	if timeout > 0.0:
		bar = ProgressBar.new()
		bar.name = "ChoiceTimer"
		bar.min_value = 0.0
		bar.max_value = timeout
		bar.value = timeout
		bar.show_percentage = false
		bar.custom_minimum_size = Vector2(0, 8)
		_choices.add_child(bar)
		var pick := clampi(default_index, 0, maxi(0, options.size() - 1))
		var tw := create_tween()
		tw.tween_property(bar, "value", 0.0, timeout)
		tw.finished.connect(func() -> void: choice_made.emit(pick))
	var index: int = await choice_made
	if bar != null and is_instance_valid(bar):
		bar.queue_free()
	_choices.visible = false
	for c in _choices.get_children():
		c.queue_free()
	return index


## Shows a portrait picture next to the text box (null hides it).
func set_portrait(tex: Texture2D) -> void:
	_portrait.texture = tex
	_portrait.visible = tex != null


## Hides the text box, its menu buttons and any choices.
func hide_box() -> void:
	_box.visible = false
	_menu.visible = false
	_choices.visible = false


# ---- effects -----------------------------------------------------------------
## Fades the screen to a colour and waits until done.
func fade(color: Color = Color.BLACK, time: float = 0.5) -> void:
	if test_mode or time <= 0.0:
		_fade.color = Color(color.r, color.g, color.b, 1.0)
		return
	_fade.color = Color(color.r, color.g, color.b, _fade.color.a)
	var tw := create_tween()
	tw.tween_property(_fade, "color:a", 1.0, time)
	await tw.finished


## Fades the colour overlay away and waits until done.
func fade_in(time: float = 0.5) -> void:
	if test_mode or time <= 0.0:
		_fade.color.a = 0.0
		return
	var tw := create_tween()
	tw.tween_property(_fade, "color:a", 0.0, time)
	await tw.finished


## Shakes the screen: strength in pixels for time seconds.
func shake(strength: float = 8.0, time: float = 0.4) -> void:
	_shake = strength
	_shake_left = time


## Shows a small message for a few seconds.
func toast(text: String, seconds: float = 2.0) -> void:
	if test_mode:
		return
	_toast.text = text
	_toast.visible = true
	await get_tree().create_timer(seconds).timeout
	_toast.visible = false


## Opens the list of lines shown so far.
func open_backlog() -> void:
	for c in _log_list.get_children():
		c.queue_free()
	for e in backlog:
		var l := RichTextLabel.new()
		l.bbcode_enabled = true
		l.fit_content = true
		l.scroll_active = false
		l.text = ("[color=#%s][b]%s[/b][/color]  " % [accent.to_html(false), e["who"]] if e["who"] != "" else "") + e["text"]
		var row := HBoxContainer.new()
		l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.add_child(l)
		if str(e.get("voice", "")) != "":
			var vb := Button.new()
			vb.text = "▶"
			vb.focus_mode = Control.FOCUS_NONE
			var vp: String = e["voice"]
			vb.pressed.connect(func() -> void:
				var vn := get_node_or_null("/root/KilnVN")
				if vn != null:
					vn.play_voice(vp))
			row.add_child(vb)
		_log_list.add_child(row)
	_log_panel.visible = true


# ---- settings and save-slot screens -------------------------------------------
var _settings_panel: PanelContainer = null


## Opens the player's settings panel (text speed, auto and skip, volume, language).
func open_settings() -> void:
	if _settings_panel != null and is_instance_valid(_settings_panel):
		_settings_panel.queue_free()
	var save := _save()
	var panel := PanelContainer.new()
	panel.set_anchors_preset(Control.PRESET_CENTER)
	panel.custom_minimum_size = Vector2(420, 0)
	var box := VBoxContainer.new()
	panel.add_child(box)
	var title := Label.new()
	title.text = "Settings"
	box.add_child(title)
	var rows := [["text_speed", "Text speed", 5.0, 120.0, 40.0], ["voice_volume", "Voice volume", 0.0, 1.0, 1.0], ["music_volume", "Music volume", 0.0, 1.0, 1.0], ["sfx_volume", "Effects volume", 0.0, 1.0, 1.0]]
	for r in rows:
		var row := HBoxContainer.new()
		var l := Label.new()
		l.text = r[1]
		l.custom_minimum_size = Vector2(150, 0)
		row.add_child(l)
		var sl := HSlider.new()
		sl.name = r[0]
		sl.min_value = r[2]
		sl.max_value = r[3]
		sl.step = 0.01 if r[3] <= 1.0 else 1.0
		sl.custom_minimum_size = Vector2(220, 0)
		sl.value = float(_setting(r[0], r[4]))
		var key: String = r[0]
		sl.value_changed.connect(func(v: float) -> void:
			if save != null:
				save.set_setting(key, v))
		row.add_child(sl)
		box.add_child(row)
	var checks := [["skip_unread", "Skip unread text", false], ["fullscreen", "Full screen", false]]
	for c in checks:
		var cb := CheckBox.new()
		cb.name = c[0]
		cb.text = c[1]
		cb.button_pressed = bool(_setting(c[0], c[2]))
		var key2: String = c[0]
		cb.toggled.connect(func(on: bool) -> void:
			if save != null:
				save.set_setting(key2, on))
		box.add_child(cb)
	var i18n := get_node_or_null("/root/KilnI18n")
	if i18n != null:
		var ob := OptionButton.new()
		ob.name = "language"
		var langs: Array = i18n.available()
		for i in langs.size():
			ob.add_item(str(langs[i]))
			if str(langs[i]) == i18n.language:
				ob.select(i)
		ob.item_selected.connect(func(i: int) -> void:
			i18n.set_language(str(langs[i])))
		box.add_child(ob)
	var close := Button.new()
	close.text = "Close"
	close.pressed.connect(func() -> void:
		if save != null:
			save.save_settings()
		panel.queue_free())
	box.add_child(close)
	add_child(panel)
	_settings_panel = panel


## Shows a list of save slots. mode "save" writes to the chosen slot, "load" loads it. Returns the panel.
func open_slots(mode: String = "load", count: int = 12) -> PanelContainer:
	var save := _save()
	var panel := PanelContainer.new()
	panel.name = "SlotScreen"
	panel.set_anchors_preset(Control.PRESET_CENTER)
	var box := VBoxContainer.new()
	panel.add_child(box)
	var title := Label.new()
	title.text = "Save game" if mode == "save" else "Load game"
	box.add_child(title)
	var existing := {}
	if save != null:
		for e in save.list_slots(count + 1):
			existing[int(e["slot"])] = e
	for i in range(1, count + 1):
		var b := Button.new()
		b.name = "Slot%d" % i
		var info: Dictionary = existing.get(i, {})
		b.text = "Slot %d  -  %s" % [i, Time.get_datetime_string_from_unix_time(int(info["time"])) if not info.is_empty() else "empty"]
		b.disabled = save == null or (mode == "load" and info.is_empty())
		var slot := i
		b.pressed.connect(func() -> void:
			if mode == "save":
				save.save_game(slot, {})
			else:
				save.load_game(slot)
			panel.queue_free())
		box.add_child(b)
	var close := Button.new()
	close.text = "Close"
	close.pressed.connect(func() -> void: panel.queue_free())
	box.add_child(close)
	add_child(panel)
	return panel
