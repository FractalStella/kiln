#include "display_server_kiln.h"

#include "drivers/vulkan/rendering_context_driver_vulkan.h"
#include "servers/rendering/renderer_rd/renderer_compositor_rd.h"
#include "servers/rendering/rendering_device.h"

#include "scene/resources/texture.h"
#include "core/io/image.h"

#include "kiln_platform.h"

#include <cstdio>

Vector<String> DisplayServerKiln::get_rendering_drivers_func() {
	Vector<String> drivers;
	drivers.push_back("vulkan");
	return drivers;
}

DisplayServer *DisplayServerKiln::create_func(const String &p_rendering_driver, DisplayServerEnums::WindowMode p_mode, DisplayServerEnums::VSyncMode p_vsync_mode, uint32_t p_flags, const Vector2i *p_position, const Vector2i &p_resolution, int p_screen, DisplayServerEnums::Context p_context, int64_t p_parent_window, Error &r_error) {
	DisplayServerKiln *ds = memnew(DisplayServerKiln);
	r_error = ds->init(p_rendering_driver);
	if (r_error != OK) {
		memdelete(ds);
		return nullptr;
	}
	return ds;
}

void DisplayServerKiln::register_driver() {
	register_create_function("kiln", create_func, get_rendering_drivers_func);
}

void DisplayServerKiln::cursor_set_shape(DisplayServerEnums::CursorShape p_shape) {
	if (p_shape == kiln_shape) {
		return;
	}
	kiln_shape = p_shape;
	fprintf(stdout, "\x01KILN CURSOR %d\n", (int)p_shape);
	fflush(stdout);
}

void DisplayServerKiln::cursor_set_custom_image(const Ref<Resource> &p_cursor, DisplayServerEnums::CursorShape p_shape, const Vector2 &p_hotspot) {
	if (p_shape != DisplayServerEnums::CURSOR_ARROW) {
		return;
	}
	Ref<Texture2D> tex = p_cursor;
	Ref<Image> img;
	if (tex.is_valid()) {
		img = tex->get_image();
	}
	if (img.is_null() || img->is_empty()) {
		fprintf(stdout, "\x01KILN CURSORIMG 0 0 0 0\n");
		fflush(stdout);
		return;
	}
	img = img->duplicate();
	if (img->is_compressed()) {
		img->decompress();
	}
	img->convert(Image::FORMAT_RGBA8);
	Vector<uint8_t> data = img->get_data();
	kiln_lock_stream(stdout);
	fprintf(stdout, "\x01KILN CURSORIMG %d %d %d %d\n", img->get_width(), img->get_height(), (int)p_hotspot.x, (int)p_hotspot.y);
	fwrite(data.ptr(), 1, (size_t)data.size(), stdout);
	fflush(stdout);
	kiln_unlock_stream(stdout);
}

void DisplayServerKiln::mouse_set_mode(DisplayServerEnums::MouseMode p_mode) {
	if (p_mode == kiln_mouse_mode) {
		return;
	}
	kiln_mouse_mode = p_mode;
	fprintf(stdout, "\x01KILN MOUSE %d\n", (int)p_mode);
	fflush(stdout);
}

Point2i DisplayServerKiln::kiln_mouse = Point2i();
DisplayServerKiln *DisplayServerKiln::kiln_self() {
	return static_cast<DisplayServerKiln *>(DisplayServer::get_singleton());
}
Size2i DisplayServerKiln::kiln_win_size = Size2i(1280, 720);
float DisplayServerKiln::kiln_refresh = 60.0f;

void DisplayServerKiln::window_set_mode(DisplayServerEnums::WindowMode p_mode, DisplayServerEnums::WindowID p_window) {
	if (p_mode == kiln_mode) {
		return;
	}
	kiln_mode = p_mode;
	fprintf(stdout, "\x01KILN WINDOWMODE %d\n", (int)p_mode);
	fflush(stdout);
}

bool DisplayServerKiln::has_feature(DisplayServerEnums::Feature p_feature) const {
	switch (p_feature) {
		case DisplayServerEnums::FEATURE_CLIPBOARD:
		case DisplayServerEnums::FEATURE_MOUSE:
			return true;
		default:
			return false;
	}
}

Error DisplayServerKiln::init(const String &p_driver) {
	context = memnew(RenderingContextDriverVulkan);
	Error err = context->initialize();
	if (err != OK) {
		memdelete(context);
		context = nullptr;
		return err;
	}
	device = memnew(RenderingDevice);
	err = device->initialize(context);
	if (err != OK) {
		memdelete(device);
		device = nullptr;
		memdelete(context);
		context = nullptr;
		return err;
	}
	RendererCompositorRD::make_current();
	return OK;
}

DisplayServerKiln::~DisplayServerKiln() {
	if (device) {
		memdelete(device);
	}
	if (context) {
		memdelete(context);
	}
}
