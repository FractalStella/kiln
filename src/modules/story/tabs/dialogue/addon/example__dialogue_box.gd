@tool
extends Control
## A ready-made dialogue box. Set Dialogue File (and optionally Graph Name) in the inspector, then run the scene.
## Click or press Enter / Space to continue.
##
## From code:
##   await $DialogueBox.play("res://dialogue/story.kdlg", "Intro")   # returns when the conversation is over
##   $DialogueBox.finished.connect(_on_dialogue_done)                 # or listen for the signal

## Emitted when the conversation has ended.
signal finished
## Emitted when the player picks an answer (index in the list shown).
signal choice_made(index: int)

@export_file("*.kdlg") var dialogue_file: String = "":
	set(value):
		dialogue_file = value
		update_configuration_warnings()
@export var graph_name: String = ""
@export var characters_per_second: float = 45.0
## Start the conversation as soon as the scene runs.
@export var autostart: bool = true
## Hide the box when the conversation ends. Turn off to leave the last line on screen.
@export var hide_when_finished: bool = true

const Runner := preload("res://addons/kiln_dialogue/kiln_dialogue_runner.gd")

var dialogue: Runner
var is_running := false
var _panel: PanelContainer
var _portrait: TextureRect
var _name_label: Label
var _hint: Label
var _text: RichTextLabel
var _choices: VBoxContainer
var _typing := false


func _get_configuration_warnings() -> PackedStringArray:
	var warnings := PackedStringArray()
	if dialogue_file == "":
		warnings.append("Dialogue File is empty. Pick a .kdlg file in the inspector or call play(path).")
	elif not FileAccess.file_exists(dialogue_file):
		warnings.append("Dialogue File does not exist: " + dialogue_file)
	return warnings


func _ready() -> void:
	if Engine.is_editor_hint():
		return
	_build_ui()
	dialogue = Runner.new()
	add_child(dialogue)
	dialogue.line_shown.connect(_on_line)
	dialogue.choices_shown.connect(_on_choices)
	dialogue.dialogue_finished.connect(_on_finished)
	dialogue.function_called.connect(func(fn: String, args: Array) -> void: print("[dialogue] ", fn, args))
	get_viewport().size_changed.connect(_fit)
	_fit()
	if autostart:
		if dialogue_file == "":
			_show_problem("No dialogue file is set on this DialogueBox.\nPick one in the inspector (Dialogue File) or call play(path).")
		else:
			_begin(dialogue_file, graph_name)
	else:
		_panel.visible = false


## Plays a conversation and returns when it is over.
func play(file: String = "", graph: String = "") -> void:
	var path := file if file != "" else dialogue_file
	var conversation := graph if graph != "" else graph_name
	if path == "":
		_show_problem("play() needs a dialogue file.")
		return
	if not _begin(path, conversation):
		return
	await finished


func _begin(path: String, graph: String) -> bool:
	if not FileAccess.file_exists(path):
		_show_problem("Dialogue file not found:\n" + path)
		return false
	if not dialogue.load_dialogue(path):
		_show_problem("The dialogue file could not be read:\n" + path)
		return false
	var names := dialogue.get_graph_names()
	if names.is_empty():
		_show_problem("The dialogue file has no conversations in it.")
		return false
	var start_name := graph if graph != "" else names[0]
	if not names.has(start_name):
		_show_problem("There is no conversation called \"%s\" in this file.\nFound: %s" % [start_name, ", ".join(names)])
		return false
	_panel.visible = true
	is_running = true
	dialogue.start(start_name)
	return true


func _show_problem(message: String) -> void:
	push_warning(message)
	_panel.visible = true
	_portrait.visible = false
	_name_label.text = "Dialogue"
	_name_label.modulate = Color(1.0, 0.75, 0.3)
	_text.text = message
	_text.visible_characters = -1
	_typing = false


func _fit() -> void:
	# A Control inside a Node2D, a CanvasLayer or another Control always covers the whole game window.
	if get_parent() is Container:
		return
	if get_parent() is Control:
		set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	else:
		set_anchors_preset(Control.PRESET_TOP_LEFT)
		position = Vector2.ZERO
		size = get_viewport_rect().size


func _build_ui() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_panel = PanelContainer.new()
	_panel.anchor_left = 0.04
	_panel.anchor_right = 0.96
	_panel.anchor_top = 0.68
	_panel.anchor_bottom = 0.96
	_panel.grow_vertical = Control.GROW_DIRECTION_BEGIN
	var card := StyleBoxFlat.new()
	card.bg_color = Color(0.078, 0.059, 0.055)
	card.set_corner_radius_all(10)
	card.border_color = Color(0.34, 0.26, 0.23)
	card.set_border_width_all(1)
	_panel.add_theme_stylebox_override("panel", card)
	add_child(_panel)
	var margin := MarginContainer.new()
	margin.add_theme_constant_override("margin_left", 16)
	margin.add_theme_constant_override("margin_right", 16)
	margin.add_theme_constant_override("margin_top", 12)
	margin.add_theme_constant_override("margin_bottom", 12)
	_panel.add_child(margin)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 14)
	margin.add_child(row)
	_portrait = TextureRect.new()
	_portrait.custom_minimum_size = Vector2(88, 88)
	_portrait.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	_portrait.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_portrait.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	_portrait.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	row.add_child(_portrait)
	var col := VBoxContainer.new()
	col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	col.add_theme_constant_override("separation", 6)
	row.add_child(col)
	_name_label = Label.new()
	_name_label.add_theme_font_size_override("font_size", 14)
	col.add_child(_name_label)
	_text = RichTextLabel.new()
	_text.bbcode_enabled = true
	_text.fit_content = false
	_text.scroll_active = false
	_text.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_text.mouse_filter = Control.MOUSE_FILTER_IGNORE
	col.add_child(_text)
	_hint = Label.new()
	_hint.text = "click, Space or Enter"
	_hint.add_theme_font_size_override("font_size", 11)
	_hint.modulate = Color(0.62, 0.55, 0.5)
	_hint.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	_hint.visible = false
	col.add_child(_hint)
	_choices = VBoxContainer.new()
	_choices.add_theme_constant_override("separation", 4)
	col.add_child(_choices)


func _on_line(speaker: Dictionary, text: String, _expression: String, portrait: Texture2D, _tags: Dictionary) -> void:
	_clear_choices()
	_portrait.texture = portrait
	_portrait.visible = portrait != null
	_name_label.text = str(speaker.get("name", ""))
	var color := str(speaker.get("color", ""))
	_name_label.modulate = Color.html(color) if color != "" else Color.WHITE
	_text.text = text
	_text.visible_characters = 0
	_typing = true


func _on_choices(options: Array) -> void:
	_clear_choices()
	_hint.visible = false
	var number := 1
	for o in options:
		var index := int((o as Dictionary).get("index", 0))
		var b := Button.new()
		b.text = "%d   %s" % [number, str((o as Dictionary).get("text", ""))]
		number += 1
		b.custom_minimum_size = Vector2(0, 30)
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT
		b.pressed.connect(_choose.bind(index))
		_choices.add_child(b)


func _choose(index: int) -> void:
	choice_made.emit(index)
	dialogue.choose(index)


func _on_finished() -> void:
	_clear_choices()
	is_running = false
	_typing = false
	if hide_when_finished:
		_panel.visible = false
	else:
		_text.text = "[i](end)[/i]"
		_text.visible_characters = -1
	finished.emit()


func _clear_choices() -> void:
	for c in _choices.get_children():
		c.queue_free()


func _process(delta: float) -> void:
	if Engine.is_editor_hint():
		return
	if _typing:
		_text.visible_characters += int(maxf(1.0, characters_per_second * delta))
		if _text.visible_characters >= _text.get_total_character_count():
			_text.visible_characters = -1
			_typing = false
	_hint.visible = is_running and not _typing and _choices.get_child_count() == 0
	if _hint.visible:
		_hint.modulate.a = 1.0 if int(Time.get_ticks_msec() / 500) % 2 == 0 else 0.35


func _unhandled_input(event: InputEvent) -> void:
	if Engine.is_editor_hint() or not is_running:
		return
	var clicked := false
	if event is InputEventMouseButton:
		var mb := event as InputEventMouseButton
		clicked = mb.pressed and mb.button_index == MOUSE_BUTTON_LEFT
	if clicked or event.is_action_pressed("ui_accept"):
		if _typing:
			_text.visible_characters = -1
			_typing = false
		else:
			dialogue.advance()
