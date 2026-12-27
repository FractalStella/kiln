#pragma once

#include "servers/display/display_server_headless.h"

#include "core/templates/hash_map.h"

class RenderingContextDriverVulkan;
class RenderingDevice;

class DisplayServerKiln : public DisplayServerHeadless {
	GDSOFTCLASS(DisplayServerKiln, DisplayServerHeadless);

	RenderingContextDriverVulkan *context = nullptr;
	RenderingDevice *device = nullptr;

	static Vector<String> get_rendering_drivers_func();
	static DisplayServer *create_func(const String &p_rendering_driver, DisplayServerEnums::WindowMode p_mode, DisplayServerEnums::VSyncMode p_vsync_mode, uint32_t p_flags, const Vector2i *p_position, const Vector2i &p_resolution, int p_screen, DisplayServerEnums::Context p_context, int64_t p_parent_window, Error &r_error);

public:
	static void register_driver();
	String get_name() const override { return "kiln"; }
	bool has_feature(DisplayServerEnums::Feature p_feature) const override;
	static Point2i kiln_mouse;
	Callable kiln_window_cb;
	void window_set_window_event_callback(const Callable &p_callable, DisplayServerEnums::WindowID p_window = DisplayServerEnums::MAIN_WINDOW_ID) override { kiln_window_cb = p_callable; }
	Point2i mouse_get_position() const override { return kiln_mouse; }
	void kiln_window_event(DisplayServerEnums::WindowEvent p_event) {
		if (kiln_window_cb.is_valid()) {
			kiln_window_cb.call((int)p_event);
		}
	}
	static DisplayServerKiln *kiln_self();
	static Size2i kiln_win_size;
	static float kiln_refresh;
	DisplayServerEnums::WindowMode kiln_mode = DisplayServerEnums::WINDOW_MODE_WINDOWED;
	String kiln_clip;
	Size2i window_get_size(DisplayServerEnums::WindowID p_window = DisplayServerEnums::MAIN_WINDOW_ID) const override { return kiln_win_size; }
	// Window reads its size back from here since Godot 4.8: without this, setting root.size (view.gd, play.gd) or a game's own window size did nothing.
	void window_set_size(const Size2i p_size, DisplayServerEnums::WindowID p_window = DisplayServerEnums::MAIN_WINDOW_ID) override { kiln_win_size = p_size.max(Size2i(64, 64)); }
	Size2i window_get_size_with_decorations(DisplayServerEnums::WindowID p_window = DisplayServerEnums::MAIN_WINDOW_ID) const override { return kiln_win_size; }
	int get_screen_count() const override { return 1; }
	Size2i screen_get_size(int p_screen = DisplayServerEnums::SCREEN_OF_MAIN_WINDOW) const override { return kiln_win_size; }
	Rect2i screen_get_usable_rect(int p_screen = DisplayServerEnums::SCREEN_OF_MAIN_WINDOW) const override { return Rect2i(Point2i(), kiln_win_size); }
	float screen_get_refresh_rate(int p_screen = DisplayServerEnums::SCREEN_OF_MAIN_WINDOW) const override { return kiln_refresh; }
	int window_get_current_screen(DisplayServerEnums::WindowID p_window = DisplayServerEnums::MAIN_WINDOW_ID) const override { return 0; }
	void window_set_mode(DisplayServerEnums::WindowMode p_mode, DisplayServerEnums::WindowID p_window = DisplayServerEnums::MAIN_WINDOW_ID) override;
	DisplayServerEnums::WindowMode window_get_mode(DisplayServerEnums::WindowID p_window = DisplayServerEnums::MAIN_WINDOW_ID) const override { return kiln_mode; }
	void clipboard_set(const String &p_text) override;
	String clipboard_get() const override { return kiln_clip; }
	bool clipboard_has() const override { return !kiln_clip.is_empty(); }
	bool window_can_draw(DisplayServerEnums::WindowID p_window = DisplayServerEnums::MAIN_WINDOW_ID) const override { return true; }
	bool can_any_window_draw() const override { return true; }

	DisplayServerEnums::CursorShape kiln_shape = DisplayServerEnums::CURSOR_ARROW;
	void cursor_set_shape(DisplayServerEnums::CursorShape p_shape) override;
	DisplayServerEnums::CursorShape cursor_get_shape() const override { return kiln_shape; }
	void cursor_set_custom_image(const Ref<Resource> &p_cursor, DisplayServerEnums::CursorShape p_shape = DisplayServerEnums::CURSOR_ARROW, const Vector2 &p_hotspot = Vector2()) override;
	DisplayServerEnums::MouseMode kiln_mouse_mode = DisplayServerEnums::MOUSE_MODE_VISIBLE;
	void mouse_set_mode(DisplayServerEnums::MouseMode p_mode) override;
	DisplayServerEnums::MouseMode mouse_get_mode() const override { return kiln_mouse_mode; }

	// Which key the player's keyboard has at a place of the US one. This process has no window to ask the system with, so
	// it learns from the keys that are pressed; until then the US keyboard's own key is the answer, as in stock Godot.
	HashMap<int, Key> kiln_layout;
	Key kiln_key_at(Key p_physical) const;
	Key keyboard_get_keycode_from_physical(Key p_keycode) const override { return kiln_key_at(p_keycode); }
	Key keyboard_get_label_from_physical(Key p_keycode) const override { return kiln_key_at(p_keycode); }

	Error dialog_show(String p_title, String p_description, Vector<String> p_buttons, const Callable &p_callback) override;
	Error dialog_input_text(String p_title, String p_description, String p_partial, const Callable &p_callback) override;

	Error init(const String &p_driver);
	~DisplayServerKiln();
};
