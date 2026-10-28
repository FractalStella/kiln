extends Control
## Minimal dialogue box. Set dialogue_file (and optionally graph_name) in the inspector, run the scene.
## Click or press Enter/Space to continue. Needs the KILN Dialogue plugin enabled so .kdlg files import.

@export_file("*.kdlg") var dialogue_file: String = ""
@export var graph_name: String = ""
@export var characters_per_second: float = 45.0

var dialogue: KilnDialogue
var _portrait: TextureRect
var _name_label: Label
var _text: RichTextLabel
var _choices: VBoxContainer
var _typing := false


func _ready() -> void:
	_build_ui()
	dialogue = KilnDialogue.new()
	add_child(dialogue)
	dialogue.line_shown.connect(_on_line)
	dialogue.choices_shown.connect(_on_choices)
	dialogue.dialogue_finished.connect(_on_finished)
	dialogue.function_called.connect(func(fn: String, args: Array) -> void: print("[dialogue] ", fn, args))
	if dialogue_file != "" and dialogue.load_dialogue(dialogue_file):
		var start_name := graph_name if graph_name != "" else dialogue.get_graph_names()[0]
		dialogue.start(start_name)


func _build_ui() -> void:
	set_anchors_preset(Control.PRESET_FULL_RECT)
	var panel := PanelContainer.new()
	panel.anchor_left = 0.05
	panel.anchor_right = 0.95
	panel.anchor_top = 0.62
	panel.anchor_bottom = 0.97
	add_child(panel)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 12)
	panel.add_child(row)
	_portrait = TextureRect.new()
	_portrait.custom_minimum_size = Vector2(128, 128)
	_portrait.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_portrait.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	_portrait.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	row.add_child(_portrait)
	var col := VBoxContainer.new()
	col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(col)
	_name_label = Label.new()
	col.add_child(_name_label)
	_text = RichTextLabel.new()
	_text.bbcode_enabled = true
	_text.fit_content = true
	_text.size_flags_vertical = Control.SIZE_EXPAND_FILL
	col.add_child(_text)
	_choices = VBoxContainer.new()
	col.add_child(_choices)


func _on_line(speaker: Dictionary, text: String, expression: String, portrait: Texture2D, tags: Dictionary) -> void:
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
	for o in options:
		var b := Button.new()
		b.text = str((o as Dictionary).get("text", ""))
		b.pressed.connect(dialogue.choose.bind(int((o as Dictionary).get("index", 0))))
		_choices.add_child(b)


func _on_finished() -> void:
	_clear_choices()
	_text.text = "[i](end)[/i]"
	_text.visible_characters = -1


func _clear_choices() -> void:
	for c in _choices.get_children():
		c.queue_free()


func _process(delta: float) -> void:
	if _typing:
		_text.visible_characters += int(maxf(1.0, characters_per_second * delta))
		if _text.visible_characters >= _text.get_total_character_count():
			_text.visible_characters = -1
			_typing = false


func _unhandled_input(event: InputEvent) -> void:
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
