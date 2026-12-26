class_name KilnMusicRoom
extends Control
## Kiln Kit: a music room generated from res://kiln/music.json, a list of
##   {"id": "title", "title": "Opening", "artist": "Mira", "path": "res://music/title.ogg", "unlock": "always" | a moment id}
## A track without an unlock rule opens with KilnGallery.unlock_track(id). Unlocks are KilnGallery's.

signal closed
signal track_started(id: String)

@export var title_text := "Music room"
## Set to true to make this a voice room: it lists the cast's voice clips (KilnNarration.cast, Narration package) instead of music.
@export var voices := false

var current := ""
var _player: AudioStreamPlayer
var _list: VBoxContainer
var _now: Label
var _loop: CheckButton


func _t(text: String) -> String:
	return tr(text)


func _hub() -> Node:
	if not voices:
		return get_node_or_null("/root/KilnGallery")
	var narration := get_node_or_null("/root/KilnNarration")
	return narration.cast if narration != null else null


func _ready() -> void:
	# One that was not given a size (added from code) fills the screen.
	set_anchors_preset(Control.PRESET_FULL_RECT, size == Vector2.ZERO)
	_player = AudioStreamPlayer.new()
	_player.bus = "Music" if AudioServer.get_bus_index("Music") >= 0 else "Master"
	_player.finished.connect(_on_finished)
	add_child(_player)
	var col := VBoxContainer.new()
	col.set_anchors_preset(Control.PRESET_FULL_RECT)
	col.offset_left = 24
	col.offset_top = 24
	col.offset_right = -24
	col.offset_bottom = -24
	add_child(col)
	var head := HBoxContainer.new()
	col.add_child(head)
	var title := Label.new()
	title.text = title_text
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(title)
	_loop = CheckButton.new()
	_loop.name = "Loop"
	_loop.text = "Loop"
	head.add_child(_loop)
	var stop := Button.new()
	stop.name = "Stop"
	stop.text = "Stop"
	stop.pressed.connect(stop_music)
	head.add_child(stop)
	var back := Button.new()
	back.name = "Back"
	back.text = "Back"
	back.pressed.connect(func() -> void:
		stop_music()
		closed.emit())
	head.add_child(back)
	KilnWindow.make_way_out(back)
	_now = Label.new()
	_now.name = "Now"
	col.add_child(_now)
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	col.add_child(scroll)
	_list = VBoxContainer.new()
	_list.name = "Tracks"
	_list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(_list)
	refresh()


## Rebuilds the track list.
func refresh() -> void:
	for child in _list.get_children():
		_list.remove_child(child)
		child.queue_free()
	var hub := _hub()
	if hub == null:
		return
	for id in _ids(hub):
		var track: Dictionary = _entry(hub, id)
		var open: bool = _is_open(hub, id)
		var row := Button.new()
		row.name = "Track_" + str(id).replace("/", "_")
		row.alignment = HORIZONTAL_ALIGNMENT_LEFT
		row.text = ("%s   %s" % [_t(str(track.get("title", id))), _t(str(track.get("artist", "")))]).strip_edges() if open else "???"
		row.disabled = not open
		row.pressed.connect(func() -> void: play(id))
		_list.add_child(row)


## Plays the track [param id] if it is unlocked. Returns false when it cannot.
func play(id: String) -> bool:
	var hub := _hub()
	if hub == null or not _is_open(hub, id):
		return false
	var path := str(_entry(hub, id).get("path", ""))
	if path == "" or not ResourceLoader.exists(path):
		return false
	_player.stream = load(path)
	_player.play()
	current = id
	_now.text = "Now playing: %s" % _t(str(_entry(hub, id).get("title", id)))
	track_started.emit(id)
	return true


## Stops playback.
func stop_music() -> void:
	_player.stop()
	current = ""
	if _now != null:
		_now.text = ""


## Plays the next (or with -1 the previous) unlocked track.
func next_track(step: int = 1) -> void:
	var hub := _hub()
	if hub == null:
		return
	var ids: Array = _ids(hub).filter(func(i: String) -> bool: return _is_open(hub, i))
	if ids.is_empty():
		return
	var at := ids.find(current)
	play(ids[(at + step) % ids.size()] if at >= 0 else ids[0])


func _ids(hub: Node) -> Array:
	return hub.voice_ids() if voices else hub.track_ids()


func _entry(hub: Node, id: String) -> Dictionary:
	return hub.voice_clip(id) if voices else hub.tracks.get(id, {})


func _is_open(hub: Node, id: String) -> bool:
	return hub.is_voice_unlocked(id) if voices else hub.is_track_unlocked(id)


func _on_finished() -> void:
	if _loop.button_pressed and current != "":
		play(current)
	elif not voices:
		next_track()
