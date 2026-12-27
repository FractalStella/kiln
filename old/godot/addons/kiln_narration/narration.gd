extends CanvasLayer
## Kiln Kit: how the story plays on screen: text box with typewriter, choices, NVL page, backlog, settings and save/load screens, fades, shake, toasts,
## and the characters (KilnNarration.cast, see KilnCast).
## Autoload name: KilnNarration. Everything that waits is a coroutine: `await KilnNarration.say("Mira", "Hello")`.

signal advanced
signal choice_made(index: int)
signal blipped(index: int)
signal skin_changed(name: String)

const LOOKS_FILE := "res://kiln/narration_looks.tres"
const BASE_SKIN := {"bg": "#12100fe0", "border": "#ff7a2e", "border_width": 2, "radius": 8, "text": "#ffffff", "name_bg": "#291f1aff", "name_color": "#ff7a2e", "accent": "#ff7a2e", "font": "", "font_size": 16, "top": 0.72, "bottom": 0.96, "left": 0.05, "right": 0.95, "texture": "", "texture_margin": 16, "choice_bg": "", "blips": false, "blip": "", "blip_every": 2, "blip_pitch": 1.0}

## The looks by name (KilnNarrationSkin), read from res://kiln/narration_looks.tres.
var skins := {}
var skin := {}
var skin_name := ""
var blip_count := 0
var _blip_player: AudioStreamPlayer = null
var _blip_stream: AudioStream = null
var _blip_pitch := 1.0
var _blip_next := 0
var _blip_on := false
var _tone: AudioStreamWAV = null
var _relabel_line := Callable()
var _relabel_choices := Callable()
var _nvl_entries: Array = []
var _ruby: RegEx = null
var _tags: RegEx = null

## The characters (names, portraits, outfits, voice clips): see KilnCast.
var cast: KilnCast = null
var test_mode := false
var test_choice := 0
var auto_mode := false
var skip_mode := false
var accent := Color(1.0, 0.48, 0.18)
var backlog: Array = []

## The text box and the fade are on this layer. A game's own pause menu belongs above it and under [constant
## SCREENS_LAYER], where the settings and save slots open that it leads to.
const TEXT_LAYER := 50
const SCREENS_LAYER := 80
var _root: Control
var _box: PanelContainer
var _name_panel: PanelContainer
var _name_label: Label
var _text: RichTextLabel
var _portrait: TextureRect
var _arrow: TextureRect
var _choices: VBoxContainer
var _fade: ColorRect
var _toast: Label
# The settings, save slots, log and toasts.
var _screens := CanvasLayer.new()
var _menu: HBoxContainer
var _typing := false
var _waiting := false
var _shown := 0.0
var _speed := 40.0
var _auto_t := 0.0
var _skip_t := 0.0
var _shake := 0.0
var _shake_left := 0.0
var _line_seen := false
# The running time limit of a choice.
var _choice_timer: Tween = null
# Counts the toasts, so the timer of one never hides the next.
var _toasts := 0
## Lines the player has read (by line id): Skip stops at the others. Saved with KilnSave slots when it is there; get_state() / set_state() otherwise.
var seen := {}


## What Narration keeps between sessions: the read lines and the outfits worn. For a game's own save system.
func get_state() -> Dictionary:
	return {"seen": seen.duplicate(), "worn": cast.worn.duplicate() if cast != null else {}}


## Puts back what [method get_state] returned ({} empties it, as for a new game).
func set_state(state: Dictionary) -> void:
	seen = state.get("seen", {}).duplicate()
	# The lines so far were said in another game.
	backlog.clear()
	if cast != null:
		cast.worn = state.get("worn", {}).duplicate()


func _ready() -> void:
	layer = TEXT_LAYER
	process_mode = Node.PROCESS_MODE_ALWAYS
	cast = KilnCast.new()
	cast.name = "Cast"
	add_child(cast)
	_build()
	load_skins()
	_connect_kits.call_deferred()


func _connect_kits() -> void:
	var save := _save()
	if save != null:
		save.register("narration", get_state, set_state)
		if save.has_signal("loading"):
			save.loading.connect(func(_slot: int) -> void: _stop())
		if save.has_signal("new_game"):
			save.new_game.connect(_stop)
	var events := get_node_or_null("/root/KilnEvents")
	if events != null:
		events.register_command("skin", func(c: Dictionary) -> void: apply_skin(str(c.get("name", ""))))


## Re-reads the looks (a KilnNarrationLooks resource, by default res://kiln/narration_looks.tres).
func load_skins(path: String = LOOKS_FILE) -> void:
	skins = {}
	var active := ""
	var book: Resource = load(path) if ResourceLoader.exists(path) else null
	if book != null and "looks" in book:
		for look in book.looks:
			if look != null:
				skins[str(look.name)] = look
		active = str(book.active)
	var chosen := str(_setting("text_box_look", ""))
	if skins.has(chosen):
		active = chosen
	if skins.has(active):
		apply_skin(active)
	else:
		skin = BASE_SKIN.duplicate()
		skin_name = ""


func _color(key: String) -> Color:
	var raw := str(skin.get(key, BASE_SKIN.get(key, "#ffffff")))
	return Color.html(raw) if Color.html_is_valid(raw) else Color.html(str(BASE_SKIN.get(key, "#ffffff")))


# A look's picture, font or sound: a resource, or a res:// path (looks given as a Dictionary in code).
func _res(value: Variant) -> Resource:
	if value is Resource:
		return value
	var path := str(value) if value != null else ""
	return load(path) if path != "" and ResourceLoader.exists(path) else null


func _skin_box(fill: String, textured: bool) -> StyleBox:
	var texture := _res(skin.get("texture", null))
	if textured and texture is Texture2D:
		var picture := StyleBoxTexture.new()
		picture.texture = texture
		picture.set_texture_margin_all(float(skin.get("texture_margin", 16)))
		picture.content_margin_left = 18
		picture.content_margin_right = 18
		picture.content_margin_top = 12
		picture.content_margin_bottom = 12
		return picture
	var flat := _style(_color(fill), _color("border"))
	flat.set_border_width_all(int(skin.get("border_width", 2)))
	flat.set_corner_radius_all(int(skin.get("radius", 8)))
	return flat


## Uses a text box look: its name, a KilnNarrationSkin, or a Dictionary of the same keys ("" goes back to the default look).
func apply_skin(which: Variant) -> bool:
	var chosen := {}
	var label := ""
	if which is Dictionary:
		chosen = which
	elif which is Resource and which.has_method("to_dict"):
		chosen = which.to_dict()
		label = str(which.name)
	elif skins.has(str(which)):
		chosen = skins[str(which)].to_dict()
		label = str(which)
	elif str(which) != "":
		push_warning("KilnNarration: no text box skin called '%s'" % str(which))
		return false
	skin = BASE_SKIN.duplicate()
	skin.merge(chosen, true)
	skin_name = label
	accent = _color("accent")
	_box.add_theme_stylebox_override("panel", _skin_box("bg", true))
	_box.anchor_left = float(skin["left"])
	_box.anchor_right = float(skin["right"])
	_box.anchor_top = float(skin["top"])
	_box.anchor_bottom = float(skin["bottom"])
	_name_panel.add_theme_stylebox_override("panel", _skin_box("name_bg", false))
	_name_label.add_theme_color_override("font_color", _color("name_color"))
	_arrow.modulate = accent
	_toast.add_theme_color_override("font_color", accent)
	_text.add_theme_color_override("default_color", _color("text"))
	var size := int(skin.get("font_size", 16))
	if "resize_font_to_fit" in _text:
		_text.maximum_font_size = maxi(size, 11)
	_text.add_theme_font_size_override("normal_font_size", size)
	var font := _res(skin.get("font", null))
	if font is Font:
		_text.add_theme_font_override("normal_font", font)
		_name_label.add_theme_font_override("font", font)
	else:
		_text.remove_theme_font_override("normal_font")
		_name_label.remove_theme_font_override("font")
	var look := _screen_theme()
	for panel in [_log_panel, _settings_panel, _slot_panel]:
		if _is_open(panel):
			panel.theme = look
	skin_changed.emit(skin_name)
	return true


# The look of the log, the settings and the save slots: the text box's colours, but never see-through, since they stand
# in front of anything.
func _screen_theme() -> Theme:
	const TICK_SIDE := 18
	var look := Theme.new()
	var back := _color("bg")
	back.a = 1.0
	var words := _color("text")
	var quiet := back.lerp(words, 0.25)
	look.set_stylebox("panel", "PanelContainer", _style(back, _color("border")))
	var font := _res(skin.get("font", null))
	if font is Font:
		look.default_font = font
	for type in ["Label", "Button", "OptionButton", "CheckBox"]:
		look.set_color("font_color", type, words)
	look.set_color("default_color", "RichTextLabel", words)
	for type in ["Button", "OptionButton"]:
		var tones := {"normal": 0.12, "hover": 0.22, "pressed": 0.3, "disabled": 0.05}
		for state in tones:
			var box := _style(back.lerp(words, tones[state]), quiet)
			box.set_border_width_all(1)
			box.set_corner_radius_all(4)
			box.set_content_margin_all(6)
			look.set_stylebox(state, type, box)
		for state in ["font_hover_color", "font_pressed_color", "font_focus_color"]:
			look.set_color(state, type, words)
		look.set_color("font_disabled_color", type, back.lerp(words, 0.5))
	var ring := StyleBoxFlat.new()
	ring.draw_center = false
	ring.border_color = accent
	ring.set_border_width_all(2)
	ring.set_corner_radius_all(4)
	for type in ["Button", "OptionButton", "CheckBox"]:
		look.set_stylebox("focus", type, ring)
	# Godot's own empty box is as dark as the window.
	look.set_icon("unchecked", "CheckBox", KilnSign.picture("box", TICK_SIDE))
	look.set_icon("checked", "CheckBox", KilnSign.picture("box_on", TICK_SIDE))
	look.set_color("checkbox_unchecked_color", "CheckBox", words)
	look.set_color("checkbox_checked_color", "CheckBox", accent)
	return look


## Turns Kiln markup into BBCode for the text box.
func format_markup(text: String) -> String:
	if not text.contains("[ruby="):
		return text
	if _ruby == null:
		_ruby = RegEx.create_from_string("\\[ruby=([^\\]]*)\\]([\\s\\S]*?)\\[/ruby\\]")
	var small := maxi(8, int(float(skin.get("font_size", 16)) * 0.55))
	return _ruby.sub(text, "[table=1,baseline,baseline,1][cell][center][font_size=%d]$1[/font_size][/center][/cell][cell][center]$2[/center][/cell][/table]" % small, true)


## The text without markup.
func plain_text(text: String) -> String:
	if _tags == null:
		_tags = RegEx.create_from_string("\\[[^\\]]*\\]")
	return _tags.sub(text, "", true)


## A short beep used as the default typing blip.
func tone_stream() -> AudioStreamWAV:
	if _tone != null:
		return _tone
	var rate := 22050
	var length := int(rate * 0.035)
	var bytes := PackedByteArray()
	bytes.resize(length * 2)
	for i in length:
		var fade_out := 1.0 - float(i) / float(length)
		var rise := minf(float(i) / 40.0, 1.0)
		var wave := sin(TAU * 520.0 * float(i) / float(rate)) + 0.35 * sin(TAU * 1040.0 * float(i) / float(rate))
		bytes.encode_s16(i * 2, int(clampf(wave * 0.5 * fade_out * rise, -1.0, 1.0) * 14000.0))
	_tone = AudioStreamWAV.new()
	_tone.format = AudioStreamWAV.FORMAT_16_BITS
	_tone.mix_rate = rate
	_tone.data = bytes
	return _tone


func _setup_blip(opts: Dictionary) -> void:
	var sound := _res(opts.get("blip", skin.get("blip", null)))
	_blip_on = str(opts.get("voice", "")) == "" and (sound != null or bool(skin.get("blips", false)))
	_blip_next = 0
	blip_count = 0
	if not _blip_on:
		return
	_blip_stream = sound as AudioStream if sound is AudioStream else tone_stream()
	_blip_pitch = float(opts.get("blip_pitch", 1.0)) * float(skin.get("blip_pitch", 1.0))


func _blip_to(visible_count: int) -> void:
	if not _blip_on or visible_count <= _blip_next:
		return
	var parsed := _text.get_parsed_text()
	var at := clampi(visible_count - 1, 0, maxi(parsed.length() - 1, 0))
	if parsed.length() > 0 and " .,!?…-\n\t".contains(parsed.substr(at, 1)):
		return
	_blip_next = visible_count + maxi(int(skin.get("blip_every", 2)), 1) - 1
	var volume := float(_setting("blip", 1.0))
	if volume <= 0.0:
		return
	if _blip_player == null:
		_blip_player = AudioStreamPlayer.new()
		_blip_player.bus = "SFX" if AudioServer.get_bus_index("SFX") >= 0 else "Master"
		add_child(_blip_player)
	_blip_player.stream = _blip_stream
	_blip_player.pitch_scale = maxf(0.05, _blip_pitch * randf_range(0.96, 1.04))
	_blip_player.volume_db = linear_to_db(maxf(volume * 0.7, 0.0001))
	_blip_player.play()
	blip_count += 1
	blipped.emit(visible_count)


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and _menu != null:
		relabel()


## Re-translates the open text box after the language changed.
func relabel() -> void:
	for b in _menu.get_children():
		b.text = _t(b.name)
	if _settings_panel != null and is_instance_valid(_settings_panel):
		open_settings.call_deferred()
	if _relabel_line.is_valid() and (_box.visible or (_nvl_panel != null and _nvl_panel.visible)):
		var fresh: Array = _relabel_line.call()
		if not backlog.is_empty():
			backlog[-1]["who"] = fresh[0]
			backlog[-1]["text"] = fresh[1]
		if nvl:
			if not _nvl_entries.is_empty():
				_nvl_entries[-1] = [fresh[0], fresh[1]]
				_nvl_redraw()
		else:
			_name_label.text = str(fresh[0])
			_text.text = format_markup(str(fresh[1]))
			if _typing:
				_finish_typing()
	if _relabel_choices.is_valid() and _choices.visible:
		var labels: Array = _relabel_choices.call()
		var at := 0
		for child in _choices.get_children():
			if child is Button and at < labels.size():
				child.text = plain_text(str(labels[at]))
				at += 1


func _nvl_redraw() -> void:
	if _nvl_label == null:
		return
	var out := ""
	for entry in _nvl_entries:
		out += ("[b]%s[/b]  " % entry[0] if str(entry[0]) != "" else "") + format_markup(str(entry[1])) + "\n\n"
	_nvl_label.text = out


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
	_arrow = TextureRect.new()
	_arrow.texture = KilnSign.picture("down", 12)
	_arrow.modulate = accent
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
		b.name = item[0]
		b.text = _t(item[0])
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

	_toast = Label.new()
	_toast.set_anchors_preset(Control.PRESET_CENTER_TOP)
	_toast.offset_top = 24
	_toast.add_theme_color_override("font_color", accent)
	_toast.visible = false
	_screens.layer = SCREENS_LAYER
	add_child(_screens)
	# A canvas layer inside another one does not hide with it.
	visibility_changed.connect(func() -> void: _screens.visible = visible)
	_screens.add_child(_toast)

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


## Translates a fixed label with Godot's translations (tr).
func _t(text: String) -> String:
	return tr(text)


func _voice_playing() -> bool:
	var vn := get_node_or_null("/root/KilnVN")
	return vn != null and vn.has_method("voice_playing") and vn.voice_playing()


# Holding Ctrl (or the kiln_skip action, when the game defines it) skips like the Skip button.
func _held_skip() -> bool:
	if InputMap.has_action("kiln_skip"):
		return Input.is_action_pressed("kiln_skip")
	return Input.is_key_pressed(KEY_CTRL)


func _may_skip() -> bool:
	return _line_seen or bool(_setting("skip_unseen", false))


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
	_nvl_entries.clear()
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
		# Where the text box is: under the choices, the menu, the log and the fade, and clicks go on to the story.
		_nvl_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
		_nvl_label.mouse_filter = Control.MOUSE_FILTER_IGNORE
		_root.add_child(_nvl_panel)
		_root.move_child(_nvl_panel, _box.get_index() + 1)
	_nvl_panel.visible = true
	_nvl_entries.append([who, text])
	_nvl_redraw()


## Shows a line with the typewriter and waits until the player advances. [param who] is a name shown as it is, or a
## KilnCharacter: then its name, colour, portrait and typing speed are used, and opts "face" picks the expression.
## opts can also hold color, portrait, voice, speed and id (and override the character's), and teller: the node that tells
## the story, when that is not the running scene. The line ends with its teller. Lines go to the backlog.
func say(who: Variant, text: String, opts: Dictionary = {}) -> void:
	if who is KilnCharacter:
		var full := character_options(who, str(opts.get("face", "default")))
		full.merge(opts, true)
		await _say(tr(who.name if who.name != "" else who.id), text, full)
	else:
		await _say(str(who), text, opts)


## Shows a line spoken by the character with this id (see KilnCast), for code that only has the id (lines from data).
func say_as(id: String, face: String, text: String, opts: Dictionary = {}) -> void:
	var known: KilnCharacter = cast.character(id) if cast != null else null
	if known == null:
		push_warning("KilnNarration: no character called '%s' in res://kiln/cast.tres" % id)
		await _say(id, text, opts)
		return
	var with_face := opts.duplicate()
	with_face["face"] = face
	await say(known, text, with_face)


## The say options a character brings: its name colour, its portrait for [param face], its typing speed.
func character_options(who: KilnCharacter, face: String = "default") -> Dictionary:
	var out := {"color": who.color}
	var picture: Texture2D = cast.portrait_of(who, face) if cast != null else null
	if picture != null:
		out["portrait"] = picture
	if who.text_speed != 1.0:
		out["speed"] = who.text_speed
	if who.blip != "":
		out["blip"] = who.blip
		out["blip_pitch"] = who.blip_pitch
	return out


func _say(who: String, text: String, opts: Dictionary) -> void:
	backlog.append({"who": who, "text": text, "voice": str(opts.get("voice", ""))})
	if backlog.size() > 500:
		backlog.pop_front()
	_relabel_line = opts.get("retranslate", Callable())
	# A caller's line id keeps the read state across languages; the text is the fallback.
	var key := "line:" + (str(opts["id"]) if opts.has("id") else str(hash(who + "|" + text)))
	_line_seen = seen.has(key)
	if (skip_mode or _held_skip()) and not _may_skip():
		skip_mode = false
	if nvl:
		_nvl_add(who, text)
	if test_mode:
		return
	_told_by(opts.get("teller", null))
	if nvl:
		_box.visible = false
		_menu.visible = true
		_waiting = true
	else:
		_type_line(who, text, opts)
	if await _wait_advance():
		seen[key] = true


# Puts a line in the text box and starts typing it.
func _type_line(who: String, text: String, opts: Dictionary) -> void:
	_box.visible = true
	_menu.visible = true
	_choices.visible = false
	_name_panel.visible = who != ""
	_name_label.text = who
	_name_label.add_theme_color_override("font_color", opts.get("color", _color("name_color")))
	if opts.has("portrait"):
		set_portrait(opts["portrait"])
	_text.text = format_markup(text)
	_setup_blip(opts)
	_text.visible_characters = 0
	_shown = 0.0
	_arrow.visible = false
	_typing = true
	_talk(true)
	_waiting = false
	_speed = float(_setting("text_speed", 40.0)) * float(opts.get("speed", 1.0))
	if _speed <= 0.0 or ((skip_mode or _held_skip()) and _may_skip()):
		_finish_typing()


# Waits until the player goes on. False when a slot was loaded instead: the line was not read in that game.
func _wait_advance() -> bool:
	_auto_t = 0.0
	_skip_t = 0.0
	var game := _loads
	_waits_in = game
	await advanced
	return game == _loads


# The node whose line or choice is on screen (0: none). When it is gone, nobody is left to go on with the story.
var _teller := 0


func _told_by(teller: Variant) -> void:
	var node: Node = teller if teller is Node else get_tree().current_scene
	_teller = node.get_instance_id() if node != null else 0


# Counts the loaded slots, and the stories that ended with their scene. _waits_in: the count when the newest line or choice began to wait.
var _loads := 0
var _waits_in := 0


# Ends the line or choice on screen, for whoever waits for it, and closes the box and the log: another game was loaded or
# begun, or the scene that told the story is gone.
func _stop() -> void:
	_loads += 1
	_teller = 0
	skip_mode = false
	_typing = false
	_waiting = false
	_talk(false)
	_arrow.visible = false
	if _is_open(_log_panel):
		_log_panel.queue_free()
	_box.visible = false
	_menu.visible = false
	set_portrait(null)
	nvl_clear()
	if _nvl_panel != null:
		_nvl_panel.visible = false
	# After this frame, when everything that waits for the player knows that its game is gone.
	_let_go.call_deferred()


# Ends the line or choice of the game before, unless the loaded one has its own by now.
func _let_go() -> void:
	if _waits_in == _loads:
		return
	advanced.emit()
	if _choices.visible:
		choice_made.emit(-1)


# The log, the settings or the save slots are in front of the story, which waits until they close.
func _screen_open() -> bool:
	return _is_open(_log_panel) or _is_open(_settings_panel) or _is_open(_slot_panel)


func _is_open(panel: Variant) -> bool:
	return is_instance_valid(panel) and not panel.is_queued_for_deletion()


func _talk(talking: bool) -> void:
	if cast != null and _portrait != null and _portrait.visible:
		cast.portrait_talking(_portrait.texture, talking)


func _finish_typing() -> void:
	_talk(false)
	_typing = false
	_text.visible_characters = -1
	_arrow.visible = true
	_waiting = true


func _process(delta: float) -> void:
	if _teller != 0 and not is_instance_id_valid(_teller):
		_stop()
	if _typing and _held_skip() and _may_skip():
		_finish_typing()
	elif _typing:
		_shown += delta * _speed
		_text.visible_characters = int(_shown)
		_blip_to(_text.visible_characters)
		if _text.visible_characters >= _text.get_total_character_count():
			_finish_typing()
	elif _waiting and not _screen_open():
		if (skip_mode or _held_skip()) and _may_skip():
			_skip_t += delta
			if _skip_t > 0.05:
				_advance()
		elif skip_mode:
			skip_mode = false
		elif auto_mode:
			if not _voice_playing():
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
	var nvl_shown := nvl and _nvl_panel != null and _nvl_panel.visible
	if not (_box.visible or nvl_shown) or _choices.visible or _screen_open():
		return
	if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_WHEEL_UP:
		get_viewport().set_input_as_handled()
		open_backlog()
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


## Shows a menu and returns the chosen index, or -1 when there is nothing to choose or a slot was loaded meanwhile.
## A timeout above 0 picks default_index when time runs out. teller is the node that tells the story, as in say.
func choose(options: Array, prompt: String = "", timeout: float = 0.0, default_index: int = 0, relabel_options: Callable = Callable(), teller: Node = null) -> int:
	if test_mode:
		return clampi(test_choice, 0, maxi(0, options.size() - 1))
	if options.is_empty():
		return -1
	_relabel_choices = relabel_options
	_relabel_line = Callable()
	_box.visible = prompt != ""
	if prompt != "":
		_name_panel.visible = false
		_text.text = format_markup(prompt)
		_text.visible_characters = -1
	_choices.visible = true
	for c in _choices.get_children():
		c.queue_free()
	var first: Button = null
	for i in range(options.size()):
		var b := Button.new()
		b.text = plain_text(str(options[i]))
		b.custom_minimum_size = Vector2(0, 44)
		if str(skin.get("choice_bg", "")) != "":
			for state in ["normal", "hover", "pressed", "focus"]:
				var look := _skin_box("choice_bg", false) as StyleBoxFlat
				if state != "normal":
					look.set_border_width_all(int(skin.get("border_width", 2)) + 1)
				b.add_theme_stylebox_override(state, look)
		b.pressed.connect(func() -> void: choice_made.emit(i))
		_choices.add_child(b)
		if first == null:
			first = b
	if first != null:
		first.grab_focus()
	if timeout > 0.0:
		var bar := ProgressBar.new()
		bar.name = "ChoiceTimer"
		bar.min_value = 0.0
		bar.max_value = timeout
		bar.value = timeout
		bar.show_percentage = false
		bar.custom_minimum_size = Vector2(0, 8)
		_choices.add_child(bar)
		var pick := clampi(default_index, 0, maxi(0, options.size() - 1))
		_choice_timer = create_tween()
		_choice_timer.tween_property(bar, "value", 0.0, timeout)
		_choice_timer.finished.connect(func() -> void: choice_made.emit(pick))
	_told_by(teller)
	var game := _loads
	_waits_in = game
	var index: int = await choice_made
	if _choice_timer != null:
		# Or it would still pick, for the choice that comes after this one.
		_choice_timer.kill()
		_choice_timer = null
	_choices.visible = false
	for c in _choices.get_children():
		c.queue_free()
	return index if game == _loads else -1


## Shows a portrait picture next to the text box (null hides it).
func set_portrait(tex: Texture2D) -> void:
	_portrait.texture = tex
	_portrait.visible = tex != null


## Hides the text box, its menu buttons and any choices.
func hide_box() -> void:
	_box.visible = false
	_menu.visible = false
	_choices.visible = false
	_teller = 0
	set_portrait(null)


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


## True while the colour overlay hides the game, wholly or in part.
func is_faded() -> bool:
	return _fade != null and _fade.color.a > 0.0


## Shakes the screen: strength in pixels for time seconds.
func shake(strength: float = 8.0, time: float = 0.4) -> void:
	_shake = strength
	_shake_left = time


## Shows a small message for a few seconds.
func toast(text: String, seconds: float = 2.0) -> void:
	if test_mode:
		return
	_toasts += 1
	var mine := _toasts
	_toast.text = text
	_toast.visible = true
	_toast.move_to_front()
	await get_tree().create_timer(seconds).timeout
	if mine == _toasts:
		_toast.visible = false


## Opens the list of lines shown so far.
func open_backlog() -> void:
	const WIDTH := 0.8
	_log_panel = _open_screen("LogScreen", _t("Log"), _root.size.x * WIDTH, _log_panel)
	var rows: VBoxContainer = _log_panel.find_child("Rows", true, false)
	if backlog.is_empty():
		var none := Label.new()
		none.text = _t("No lines yet")
		rows.add_child(none)
	for e in backlog:
		var l := RichTextLabel.new()
		l.bbcode_enabled = true
		l.fit_content = true
		l.scroll_active = false
		l.text = ("[color=#%s][b]%s[/b][/color]  " % [accent.to_html(false), e["who"]] if e["who"] != "" else "") + format_markup(str(e["text"]))
		var row := HBoxContainer.new()
		l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.add_child(l)
		if str(e.get("voice", "")) != "":
			var vb := Button.new()
			vb.icon = KilnSign.picture("right", 12)
			vb.tooltip_text = _t("Play the voice of this line")
			var vp: String = e["voice"]
			vb.pressed.connect(func() -> void:
				var vn := get_node_or_null("/root/KilnVN")
				if vn != null:
					vn.play_voice(vp))
			row.add_child(vb)
		rows.add_child(row)
	# The newest line, which is where the player was.
	_log_panel.scroll_to_end()


# ---- the log, the settings and the save slots ----------------------------------
var _log_panel: KilnWindow = null
var _settings_panel: KilnWindow = null
var _slot_panel: KilnWindow = null


# [param before] is the same screen when it is open already: the new one takes its place.
func _open_screen(screen_name: String, title: String, width: float, before: Variant) -> KilnWindow:
	var window := KilnWindow.new(title, Vector2(width, 0))
	if _is_open(before):
		window.take_over(before)
	window.name = screen_name
	window.theme = _screen_theme()
	var rows := VBoxContainer.new()
	rows.name = "Rows"
	window.add_scroll(rows, 0.0, true)
	var close := window.add_close()
	close.text = _t("Close")
	window.closed.connect(func() -> void:
		if window == _settings_panel and _save() != null:
			_save().save_settings()
		window.queue_free())
	_screens.add_child(window)
	close.grab_focus()
	return window


## Opens the player's settings panel (text speed, auto and skip, volume, language).
func open_settings() -> void:
	var save := _save()
	var panel := _open_screen("SettingsScreen", _t("Settings"), 420.0, _settings_panel)
	var box: VBoxContainer = panel.find_child("Rows", true, false)
	var rows := [["text_speed", "Text speed", 5.0, 120.0, 40.0, 1.0], ["auto_delay", "Auto wait (seconds)", 0.3, 5.0, 1.5, 0.1], ["master", "Main volume", 0.0, 1.0, 1.0, 0.01], ["voice", "Voice volume", 0.0, 1.0, 1.0, 0.01], ["music", "Music volume", 0.0, 1.0, 1.0, 0.01], ["sfx", "Effects volume", 0.0, 1.0, 1.0, 0.01], ["blip", "Text blip volume", 0.0, 1.0, 1.0, 0.01]]
	for r in rows:
		var sl := HSlider.new()
		sl.name = r[0]
		sl.min_value = r[2]
		sl.max_value = r[3]
		sl.step = r[5]
		sl.value = float(_setting(r[0], r[4]))
		var key: String = r[0]
		sl.value_changed.connect(func(v: float) -> void:
			if save != null:
				save.set_setting(key, v))
		box.add_child(_setting_row(str(r[1]), sl))
	var checks := [["skip_unseen", "Skip unread text", false], ["fullscreen", "Full screen", false]]
	if save != null and (save.autosave_every_minutes > 0.0 or save.autosave_on_scene_change or save.autosave_on_quit):
		checks.append(["autosave", "Autosave", true])
	for c in checks:
		var cb := CheckBox.new()
		cb.name = c[0]
		cb.text = _t(c[1])
		cb.button_pressed = bool(_setting(c[0], c[2]))
		var key2: String = c[0]
		cb.toggled.connect(func(on: bool) -> void:
			if save != null:
				save.set_setting(key2, on))
		box.add_child(cb)
	var langs := Array(TranslationServer.get_loaded_locales())
	if langs.size() > 1:
		langs.sort()
		var ob := OptionButton.new()
		ob.name = "language"
		var now := TranslationServer.get_locale()
		var closest := 0
		for i in langs.size():
			ob.add_item(TranslationServer.get_locale_name(str(langs[i])))
			# The nearest one, as Godot picks its translation: a system in "en_US" plays a game's "en".
			if TranslationServer.compare_locales(now, str(langs[i])) > TranslationServer.compare_locales(now, str(langs[closest])):
				closest = i
		ob.select(closest)
		ob.item_selected.connect(func(i: int) -> void:
			if save != null:
				save.set_setting("language", str(langs[i]))
			else:
				TranslationServer.set_locale(str(langs[i])))
		box.add_child(_setting_row("Language", ob))
	if skins.size() > 1:
		var looks := OptionButton.new()
		looks.name = "text_box_look"
		var names: Array = skins.keys()
		for i in names.size():
			looks.add_item(str(names[i]))
			if str(names[i]) == skin_name:
				looks.select(i)
		looks.item_selected.connect(func(i: int) -> void:
			apply_skin(str(names[i]))
			if save != null:
				save.set_setting("text_box_look", str(names[i])))
		box.add_child(_setting_row("Text box", looks))
	_settings_panel = panel


# A setting with its name in front, all names in one column.
func _setting_row(title: String, control: Control) -> HBoxContainer:
	var row := HBoxContainer.new()
	var name_label := Label.new()
	name_label.text = _t(title)
	name_label.custom_minimum_size = Vector2(150, 0)
	row.add_child(name_label)
	control.custom_minimum_size = Vector2(220, 0)
	row.add_child(control)
	return row


## Shows a list of save slots with their pictures. mode "save" writes to the chosen slot (asking before overwriting), "load" loads it. Filled slots can be deleted. Returns the panel.
func open_slots(mode: String = "load", count: int = 12) -> KilnWindow:
	var save := _save()
	# Taken before this screen covers the game.
	var shot: Image = save.take_picture() if mode == "save" and save != null and save.thumbnails else null
	var panel := _open_screen("SlotScreen", _t("Save game") if mode == "save" else _t("Load game"), 620.0, _slot_panel)
	var box: VBoxContainer = panel.find_child("Rows", true, false)
	var existing := {}
	if save != null:
		for e in save.list_slots(count + 1):
			existing[int(e["slot"])] = e
	# Slot 0 is the autosave: the game writes it, the player only loads it.
	var first := 0 if mode == "load" and existing.has(0) else 1
	for i in range(first, count + 1):
		box.add_child(_slot_row(panel, save, mode, i, existing.get(i, {}), shot))
	_slot_panel = panel
	return panel


# When a slot was saved, on the player's own clock, to the minute.
func _saved_at(unix_time: int) -> String:
	const TO_THE_MINUTE := "0000-00-00 00:00"
	return Time.get_datetime_string_from_unix_time(unix_time + int(Time.get_time_zone_from_system()["bias"]) * 60, true).left(TO_THE_MINUTE.length())


func _slot_row(panel: KilnWindow, save: Node, mode: String, slot: int, info: Dictionary, shot: Image) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.name = "Row%d" % slot
	var picture := TextureRect.new()
	picture.custom_minimum_size = Vector2(96, 54)
	picture.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	picture.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	picture.texture = info.get("thumb", null)
	row.add_child(picture)
	var b := Button.new()
	b.name = "Slot%d" % slot
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var slot_name := _t("Autosave") if slot == 0 else "%s %d" % [_t("Slot"), slot]
	var told: Array[String] = [slot_name]
	var chapter := str(info.get("meta", {}).get("chapter", ""))
	if chapter != "":
		told.append(tr(chapter))
	told.append(_saved_at(int(info["time"])) if not info.is_empty() else _t("empty"))
	b.text = "  -  ".join(told)
	b.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	b.disabled = save == null or (mode == "load" and info.is_empty())
	if save == null:
		b.tooltip_text = _t("This game has no saves")
	elif b.disabled:
		b.tooltip_text = _t("Nothing is saved here")
	# Overwriting and deleting take a second press on the same button, so there is no extra popup.
	var armed := [false]
	b.pressed.connect(func() -> void:
		if mode == "save":
			if not info.is_empty() and not armed[0]:
				armed[0] = true
				b.text = _t("Overwrite this save?")
				return
			if not save.save_game(slot, {}, shot):
				b.text = _t("Could not save here")
				return
			toast(_t("Saved"))
		elif not save.load_game(slot):
			b.text = _t("This save cannot be read")
			b.disabled = true
			b.tooltip_text = _t("The file is damaged")
			return
		panel.closed.emit())
	row.add_child(b)
	if not info.is_empty() and save != null:
		var del := Button.new()
		del.name = "Delete%d" % slot
		# As wide as its question from the start, so nothing moves under the pointer.
		del.ready.connect(func() -> void:
			del.text = _t("Delete for good?")
			del.custom_minimum_size.x = del.get_combined_minimum_size().x
			del.text = _t("Delete"))
		row.add_child(del)
		var del_armed := [false]
		del.pressed.connect(func() -> void:
			if not del_armed[0]:
				del_armed[0] = true
				del.text = _t("Delete for good?")
				return
			save.delete_slot(slot)
			picture.texture = null
			b.text = "%s  -  %s" % [slot_name, _t("empty")]
			b.disabled = mode == "load"
			b.tooltip_text = _t("Nothing is saved here") if b.disabled else ""
			info.clear()
			del.disabled = true
			del.focus_mode = Control.FOCUS_NONE
			del.modulate.a = 0.0
			# The keyboard goes on where it was.
			var next := b if not b.disabled else panel.find_child("Close", true, false) as Button
			next.grab_focus())
	return row
