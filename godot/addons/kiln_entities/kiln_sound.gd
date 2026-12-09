class_name KilnSound
extends AudioStreamPlayer3D
## A sound in the world. Loops and plays at start unless told otherwise; activating it plays it.

@export var loops := true
@export var plays_at_start := true


func _ready() -> void:
	if stream != null and loops:
		if stream is AudioStreamWAV:
			var w := stream as AudioStreamWAV
			w.loop_mode = AudioStreamWAV.LOOP_FORWARD
			w.loop_end = int(w.get_length() * w.mix_rate)
		elif "loop" in stream:
			stream.set("loop", true)
	if plays_at_start and stream != null:
		play()


func kiln_activate() -> void:
	play()
