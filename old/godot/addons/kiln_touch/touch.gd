extends Control
class_name KilnTouch
## Kiln Kit: on-screen controls for phones and tablets. Add a KilnTouch node to your UI layer; it presses input actions,
## so the same game code works with keyboard, pad and touch. It only shows on touch screens unless `always_show` is on.

## Show the controls even without a touch screen.
@export var always_show := false
## Size of the movement stick, in pixels.
@export var stick_radius := 70.0
## Input action pressed when the stick goes left.
@export var action_left := "ui_left"
## Input action pressed when the stick goes right.
@export var action_right := "ui_right"
## Input action pressed when the stick goes up.
@export var action_up := "ui_up"
## Input action pressed when the stick goes down.
@export var action_down := "ui_down"
## How far the stick must move before it counts (0 to 1).
@export var deadzone := 0.2
## Buttons on the right side: {"action": label}, drawn bottom-up from the corner.
@export var buttons := {"ui_accept": "A", "ui_cancel": "B"}
## Size of the round buttons, in pixels.
@export var button_radius := 36.0

var _stick_id := -1
var _stick_origin := Vector2.ZERO
var _stick_pos := Vector2.ZERO
var _pressed := {}
var _button_at := {}
var _held := {}
## How long a finger must stay still to count as a long press, in seconds.
@export var long_press_time := 0.5
## How far (pixels) a finger may move and still count as held still.
@export var long_press_slop := 12.0
## A long press anywhere outside the buttons and stick presses this action too ("" for none).
@export var long_press_action := ""
var _downs := {}

## Emitted when a finger stays still for long_press_time; [param position] is where it is.
signal long_press(position: Vector2)
## Emitted for a quick tap (pressed and released before a long press).
signal tapped(position: Vector2)


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	# One that was not given a size (added from code) fills the screen.
	set_anchors_preset(Control.PRESET_FULL_RECT, size == Vector2.ZERO)
	visible = always_show or DisplayServer.is_touchscreen_available()


## Keeps a full-screen Control inside the safe area, in the game's own units, whatever the stretch settings.
static func apply_safe_area(control: Control, margins: Dictionary = {}) -> void:
	var found := margins if not margins.is_empty() else safe_margins()
	var window := Vector2(DisplayServer.window_get_size())
	var shown := control.get_viewport_rect().size
	var scale_by := Vector2(shown.x / maxf(window.x, 1.0), shown.y / maxf(window.y, 1.0))
	control.set_anchors_preset(Control.PRESET_FULL_RECT)
	control.offset_left = float(found["left"]) * scale_by.x
	control.offset_top = float(found["top"]) * scale_by.y
	control.offset_right = -float(found["right"]) * scale_by.x
	control.offset_bottom = -float(found["bottom"]) * scale_by.y


## The safe area (notches, rounded corners) as margins you can apply to your UI roots.
static func safe_margins() -> Dictionary:
	var win := DisplayServer.window_get_size()
	var safe := DisplayServer.get_display_safe_area()
	if safe.size.x <= 0 or safe.size.y <= 0:
		return {"left": 0, "top": 0, "right": 0, "bottom": 0}
	return {"left": maxi(0, safe.position.x), "top": maxi(0, safe.position.y), "right": maxi(0, win.x - safe.end.x), "bottom": maxi(0, win.y - safe.end.y)}


func _button_centres() -> Dictionary:
	var out := {}
	var i := 0
	for act in buttons:
		out[act] = Vector2(size.x - 70.0 - (i % 2) * 90.0, size.y - 70.0 - (i / 2) * 90.0)
		i += 1
	return out


func _input(event: InputEvent) -> void:
	if not visible:
		return
	if event is InputEventScreenTouch:
		if event.pressed:
			_downs[event.index] = {"at": event.position, "time": Time.get_ticks_msec() / 1000.0, "fired": false}
		else:
			var down: Dictionary = _downs.get(event.index, {})
			if not down.is_empty() and not down["fired"] and down["at"].distance_to(event.position) <= long_press_slop:
				tapped.emit(event.position)
			_downs.erase(event.index)
	if event is InputEventScreenDrag and _downs.has(event.index) and _downs[event.index]["at"].distance_to(event.position) > long_press_slop:
		_downs.erase(event.index)
	if event is InputEventScreenTouch:
		if event.pressed:
			var hit := ""
			for act in _button_centres():
				if _button_centres()[act].distance_to(event.position) <= button_radius * 1.2:
					hit = act
			if hit != "":
				_button_at[event.index] = hit
				_press(hit, 1.0)
			elif _stick_id == -1 and event.position.x < size.x * 0.5:
				_stick_id = event.index
				_stick_origin = event.position
				_stick_pos = event.position
		else:
			if _button_at.has(event.index):
				_press(_button_at[event.index], 0.0)
				_button_at.erase(event.index)
			if event.index == _stick_id:
				_stick_id = -1
				_apply_stick(Vector2.ZERO)
		queue_redraw()
	elif event is InputEventScreenDrag and event.index == _stick_id:
		_stick_pos = event.position
		var d: Vector2 = (_stick_pos - _stick_origin) / stick_radius
		_apply_stick(d.limit_length(1.0))
		queue_redraw()


func _apply_stick(v: Vector2) -> void:
	_press(action_left, maxf(0.0, -v.x) if absf(v.x) > deadzone else 0.0)
	_press(action_right, maxf(0.0, v.x) if absf(v.x) > deadzone else 0.0)
	_press(action_up, maxf(0.0, -v.y) if absf(v.y) > deadzone else 0.0)
	_press(action_down, maxf(0.0, v.y) if absf(v.y) > deadzone else 0.0)


func _press(action: String, strength: float) -> void:
	if not InputMap.has_action(action):
		return
	if strength > 0.0:
		Input.action_press(action, strength)
		_held[action] = true
	elif _held.has(action):
		Input.action_release(action)
		_held.erase(action)


func _draw() -> void:
	if _stick_id != -1:
		draw_circle(_stick_origin, stick_radius, Color(1, 1, 1, 0.12))
		draw_circle(_stick_origin + (_stick_pos - _stick_origin).limit_length(stick_radius), stick_radius * 0.45, Color(1, 1, 1, 0.35))
	var centres := _button_centres()
	for act in centres:
		var down: bool = _button_at.values().has(act)
		draw_circle(centres[act], button_radius, Color(1, 1, 1, 0.35 if down else 0.15))
		var f := ThemeDB.fallback_font
		draw_string(f, centres[act] + Vector2(-8, 8), str(buttons[act]), HORIZONTAL_ALIGNMENT_CENTER, 24, 24)


func _process(_delta: float) -> void:
	var now := Time.get_ticks_msec() / 1000.0
	for index in _downs:
		var down: Dictionary = _downs[index]
		if not down["fired"] and now - float(down["time"]) >= long_press_time:
			down["fired"] = true
			long_press.emit(down["at"])
			if long_press_action != "" and not _button_at.has(index) and index != _stick_id:
				_press(long_press_action, 1.0)
				get_tree().create_timer(0.1).timeout.connect(func() -> void: _press(long_press_action, 0.0))


## True while some finger is down and has not moved (a long press may be coming).
func is_holding() -> bool:
	return not _downs.is_empty()
