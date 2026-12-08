class_name KilnLipSync
extends Node

# Mouth movement that follows a voice line (or the written text when there is no voice).
#   Add a KilnLipSync node, point `target` at a TextureRect / Sprite2D / Sprite3D (set `textures` to the closed, half and open
#   mouth pictures) or at a MeshInstance3D (set `blend_shape` to the mouth shape's name, such as "aa", "A" or "mouth_open").
#   It listens to the audio bus the voice plays on, or to `player`, and moves smoothly.
# In the visual novel kit, a character's portraits named "<face>_half" and "<face>_open" are used while that character speaks.
# Visemes: turn on `visemes` and fill `viseme_textures` ({"A": tex, "E": ..., "I", "O", "U"}) or `viseme_shapes`
#   ({"A": "aa", "E": "ee", ...}); the vowel comes from a spectrum analyzer on the voice bus (added when missing) or the text.
# Static helpers: level_from_db, quantize, text_timeline, envelope_from_wav, viseme_from_bands, bus_viseme, letter_viseme.

## Emitted when the mouth moves to another step.
signal level_changed(level: float, step: int)

@export var target: Node
@export var textures: Array[Texture2D] = []
@export var blend_shape := ""
@export var bus := "Voice"
@export var player: AudioStreamPlayer
@export var attack := 18.0
@export var release := 10.0
@export var steps := 3
@export var floor_db := -48.0
@export var ceiling_db := -10.0
@export var visemes := false
@export var viseme_textures: Dictionary = {}
@export var viseme_shapes: Dictionary = {}

const VOWEL_BANDS := [[200.0, 800.0], [800.0, 1600.0], [1600.0, 3200.0]]
var viseme := ""

var level := 0.0
var step_now := 0
var _timeline: Array = []
var _timeline_time := 0.0
var _timeline_on := false


## Maps loudness in decibels to 0..1.
static func level_from_db(db: float, floor_value: float = -48.0, ceiling_value: float = -10.0) -> float:
	return clampf((db - floor_value) / (ceiling_value - floor_value), 0.0, 1.0)


## Turns 0..1 into a mouth step (0 closed ... count-1 wide open).
static func quantize(value: float, count: int = 3) -> int:
	if count <= 1:
		return 0
	if value < 0.08:
		return 0
	return mini(1 + int((value - 0.08) / (0.92 / float(count - 1)) ), count - 1)


## The vowel shape (A, E, I, O, U, or "" when quiet) from the energy in three formant bands.
static func viseme_from_bands(low: float, mid: float, high: float) -> String:
	var total := low + mid + high
	if total < 0.0005:
		return ""
	var l := low / total
	var m := mid / total
	var h := high / total
	if h > 0.38:
		return "I"
	if m + h > 0.55:
		return "E"
	if l > 0.6 and m < 0.25:
		return "U" if total < 0.02 else "O"
	return "A"


## The spectrum analyzer on a bus, added when the bus has none.
static func analyzer(bus_name: String) -> AudioEffectSpectrumAnalyzerInstance:
	var index := AudioServer.get_bus_index(bus_name)
	if index < 0:
		return null
	for i in AudioServer.get_bus_effect_count(index):
		if AudioServer.get_bus_effect(index, i) is AudioEffectSpectrumAnalyzer:
			return AudioServer.get_bus_effect_instance(index, i)
	AudioServer.add_bus_effect(index, AudioEffectSpectrumAnalyzer.new())
	return AudioServer.get_bus_effect_instance(index, AudioServer.get_bus_effect_count(index) - 1)


## The vowel the voice on a bus is making now.
static func bus_viseme(bus_name: String) -> String:
	var a := analyzer(bus_name)
	if a == null:
		return ""
	var e: Array = []
	for band in VOWEL_BANDS:
		e.append(a.get_magnitude_for_frequency_range(band[0], band[1]).length())
	return viseme_from_bands(e[0], e[1], e[2])


## The vowel shape for a written letter ("" for consonants and spaces).
static func letter_viseme(c: String) -> String:
	var lower := c.to_lower()
	if "aáàäâ".contains(lower):
		return "A"
	if "eéèëê".contains(lower):
		return "E"
	if "iíìïîy".contains(lower):
		return "I"
	if "oóòöô".contains(lower):
		return "O"
	if "uúùüû".contains(lower):
		return "U"
	return ""


# Mouth levels over time for a written line: vowels open, consonants half, spaces and punctuation close.
## A mouth timeline made from written text.
static func text_timeline(text: String, chars_per_second: float = 14.0) -> Array:
	var out: Array = []
	var t := 0.0
	var gap := 1.0 / maxf(chars_per_second, 1.0)
	for i in text.length():
		var c := text.substr(i, 1).to_lower()
		var value := 0.0
		if "aeiouáéíóúàèìòùäëïöüâêîôû".contains(c):
			value = 1.0
		elif c == " " or c == "." or c == "," or c == "!" or c == "?" or c == "-" or c == "\n":
			value = 0.0
		elif c.unicode_at(0) > 0x2E80:
			value = 0.8
		else:
			value = 0.45
		out.append({"t": t, "level": value, "v": letter_viseme(c)})
		t += gap * (2.0 if c == "," else (3.0 if c == "." or c == "!" or c == "?" else 1.0))
	out.append({"t": t, "level": 0.0})
	return out


# Loudness per frame of a WAV (8 or 16 bit, mono or stereo), 0 to 1, for lining mouths up without playing the sound.
## Loudness per frame of a WAV.
static func envelope_from_wav(stream: AudioStreamWAV, fps: float = 30.0) -> PackedFloat32Array:
	var out := PackedFloat32Array()
	if stream == null or stream.data.is_empty():
		return out
	var bytes_per_sample := 2 if stream.format == AudioStreamWAV.FORMAT_16_BITS else 1
	var channels := 2 if stream.stereo else 1
	var frame_bytes := bytes_per_sample * channels
	var total_frames := stream.data.size() / frame_bytes
	var per_window := maxi(int(float(stream.mix_rate) / fps), 1)
	var window_count := int(ceil(float(total_frames) / float(per_window)))
	var peak := 0.0
	for w in window_count:
		var sum := 0.0
		var count := 0
		for f in range(w * per_window, mini((w + 1) * per_window, total_frames)):
			var at := f * frame_bytes
			var sample := 0.0
			if bytes_per_sample == 2:
				var raw := stream.data[at] | (stream.data[at + 1] << 8)
				if raw >= 32768:
					raw -= 65536
				sample = float(raw) / 32768.0
			else:
				sample = (float(stream.data[at]) - 128.0) / 128.0
			sum += sample * sample
			count += 1
		var rms := sqrt(sum / float(maxi(count, 1)))
		out.append(rms)
		peak = maxf(peak, rms)
	if peak > 0.0:
		for i in out.size():
			out[i] = clampf(out[i] / peak, 0.0, 1.0)
	return out


## Drives the mouth from text when there is no voice.
func start_text(text: String, chars_per_second: float = 14.0) -> void:
	_timeline = text_timeline(text, chars_per_second)
	_timeline_time = 0.0
	_timeline_on = true


## Stops text-driven movement.
func stop_text() -> void:
	_timeline_on = false
	_timeline = []


func _source_level(delta: float) -> float:
	if player != null and is_instance_valid(player):
		if not player.playing:
			return 0.0
		var index := AudioServer.get_bus_index(player.bus)
		return level_from_db(AudioServer.get_bus_peak_volume_left_db(index, 0), floor_db, ceiling_db) if index >= 0 else 1.0
	if _timeline_on:
		_timeline_time += delta
		var value := 0.0
		for entry in _timeline:
			if float(entry["t"]) <= _timeline_time:
				value = float(entry["level"])
				viseme = str(entry.get("v", ""))
			else:
				break
		if _timeline_time > float(_timeline[-1]["t"]):
			_timeline_on = false
		return value
	var bus_index := AudioServer.get_bus_index(bus)
	if bus_index < 0:
		return 0.0
	return level_from_db(AudioServer.get_bus_peak_volume_left_db(bus_index, 0), floor_db, ceiling_db)


func _process(delta: float) -> void:
	var wanted := _source_level(delta)
	if visemes and not _timeline_on:
		viseme = bus_viseme(player.bus if player != null and is_instance_valid(player) else bus) if wanted > 0.05 else ""
	feed(wanted, delta)


# Moves the mouth toward `wanted` (0 to 1) and applies it. Public so a scene player can drive it from an envelope.
## Moves the mouth toward a level (0..1) and applies it.
func feed(wanted: float, delta: float = 0.016) -> void:
	var rate := attack if wanted > level else release
	level = move_toward(level, wanted, rate * delta)
	var step := quantize(level, steps)
	_apply()
	if step != step_now:
		step_now = step
		level_changed.emit(level, step)


func _apply() -> void:
	if target == null or not is_instance_valid(target):
		return
	if visemes and target is MeshInstance3D and not viseme_shapes.is_empty():
		var face_mesh: MeshInstance3D = target
		for vowel in viseme_shapes:
			var shape_index := face_mesh.find_blend_shape_by_name(str(viseme_shapes[vowel]))
			if shape_index >= 0:
				face_mesh.set_blend_shape_value(shape_index, level if vowel == viseme else 0.0)
		return
	if visemes and viseme != "" and quantize(level, 3) > 0 and viseme_textures.has(viseme):
		var vowel_tex: Texture2D = viseme_textures[viseme]
		if target is TextureRect or target is Sprite2D or target is Sprite3D:
			target.texture = vowel_tex
		return
	if blend_shape != "" and target is MeshInstance3D:
		var mesh_node: MeshInstance3D = target
		var index := mesh_node.find_blend_shape_by_name(blend_shape)
		if index >= 0:
			mesh_node.set_blend_shape_value(index, level)
		return
	if textures.is_empty():
		return
	var tex := textures[clampi(quantize(level, textures.size()), 0, textures.size() - 1)]
	if target is TextureRect:
		target.texture = tex
	elif target is Sprite2D or target is Sprite3D:
		target.texture = tex
