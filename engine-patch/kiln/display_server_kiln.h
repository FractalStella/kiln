#pragma once

#include "servers/display/display_server_headless.h"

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
	Size2i window_get_size(DisplayServerEnums::WindowID p_window = DisplayServerEnums::MAIN_WINDOW_ID) const override { return Size2i(1280, 720); }
	bool window_can_draw(DisplayServerEnums::WindowID p_window = DisplayServerEnums::MAIN_WINDOW_ID) const override { return true; }
	bool can_any_window_draw() const override { return true; }

	DisplayServerEnums::MouseMode kiln_mouse_mode = DisplayServerEnums::MOUSE_MODE_VISIBLE;
	void mouse_set_mode(DisplayServerEnums::MouseMode p_mode) override;
	DisplayServerEnums::MouseMode mouse_get_mode() const override { return kiln_mouse_mode; }

	Error init(const String &p_driver);
	~DisplayServerKiln();
};
