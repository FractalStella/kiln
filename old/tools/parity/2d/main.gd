extends Node2D
var f := 0
func _physics_process(_d):
	f += 1
	queue_redraw()
func _draw():
	var t = min(f, 30)
	draw_rect(Rect2(0, 0, 640, 360), Color(0.1, 0.12, 0.2))
	draw_rect(Rect2(20 + t * 4, 40, 120, 80), Color(0.9, 0.4, 0.1))
	draw_circle(Vector2(320, 200), 60, Color(0.2, 0.8, 0.5))
	draw_line(Vector2(0, 0), Vector2(640, 360), Color.WHITE, 3.0)
	draw_string(ThemeDB.fallback_font, Vector2(30, 300), "Parity test 123", HORIZONTAL_ALIGNMENT_LEFT, -1, 32)
	draw_colored_polygon(PackedVector2Array([Vector2(500, 250), Vector2(600, 340), Vector2(480, 340)]), Color(0.8, 0.2, 0.7))
