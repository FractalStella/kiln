#include "core/crypto/crypto_core.h"
#include "display_server_kiln.h"

#include "core/object/callable_mp.h"
#include "core/object/script_backtrace.h"
#include "core/object/script_language.h"
#include "core/string/print_string.h"
#include "core/os/os.h"
#include "scene/gui/box_container.h"
#include "scene/gui/button.h"
#include "scene/gui/dialogs.h"
#include "scene/gui/label.h"
#include "scene/gui/line_edit.h"
#include "scene/main/scene_tree.h"
#include "scene/main/window.h"

#if defined(GLES3_ENABLED) && defined(EGL_ENABLED)
#include "drivers/gles3/rasterizer_gles3.h"
#include <platform_egl.h>
#ifndef EGL_PLATFORM_SURFACELESS_MESA
#define EGL_PLATFORM_SURFACELESS_MESA 0x31DD
#endif
#ifndef EGL_PLATFORM_DEVICE_EXT
#define EGL_PLATFORM_DEVICE_EXT 0x313F
#endif
#endif
#if defined(GLES3_ENABLED) && defined(WINDOWS_ENABLED) && !defined(EGL_ENABLED)
#include "drivers/gles3/rasterizer_gles3.h"
#include <windows.h>
#define KILN_WGL
#endif
#undef VK_USE_PLATFORM_XLIB_KHR
#undef VK_USE_PLATFORM_XCB_KHR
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
#if defined(GLES3_ENABLED) && defined(EGL_ENABLED)
	drivers.push_back("opengl3");
	drivers.push_back("opengl3_es");
#endif
#ifdef KILN_WGL
	drivers.push_back("opengl3");
#endif
	return drivers;
}

static void kiln_print_trace(void *, const String &, bool p_error, bool) {
	if (p_error) {
		return;
	}
	for (const Ref<ScriptBacktrace> &trace : ScriptServer::capture_script_backtraces(false)) {
		if (trace.is_null()) {
			continue;
		}
		for (int i = 0; i < MIN(trace->get_frame_count(), 6); i++) {
			printf("\t[trace] %s (%s:%d)\n", trace->get_frame_function(i).utf8().get_data(), trace->get_frame_file(i).utf8().get_data(), trace->get_frame_line(i));
		}
	}
	fflush(stdout);
}

static PrintHandlerList kiln_print_hook;
static bool kiln_print_hooked = false;

static void kiln_hook_prints() {
	if (!kiln_print_hooked && getenv("KILN_GAME") != nullptr) {
		kiln_print_hook.printfunc = kiln_print_trace;
		add_print_handler(&kiln_print_hook);
		kiln_print_hooked = true;
	}
}

static void kiln_unhook_prints() {
	if (kiln_print_hooked) {
		remove_print_handler(&kiln_print_hook);
		kiln_print_hooked = false;
	}
}

DisplayServer *DisplayServerKiln::create_func(const String &p_rendering_driver, DisplayServerEnums::WindowMode p_mode, DisplayServerEnums::VSyncMode p_vsync_mode, uint32_t p_flags, const Vector2i *p_position, const Vector2i &p_resolution, int p_screen, DisplayServerEnums::Context p_context, int64_t p_parent_window, Error &r_error) {
	DisplayServerKiln *ds = memnew(DisplayServerKiln);
	kiln_hook_prints();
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

Key DisplayServerKiln::kiln_key_at(Key p_physical) const {
	const HashMap<int, Key>::ConstIterator known = kiln_layout.find((int)(p_physical & KeyModifierMask::CODE_MASK));
	return known ? (known->value | (p_physical & KeyModifierMask::MODIFIER_MASK)) : p_physical;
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

void DisplayServerKiln::clipboard_set(const String &p_text) {
	if (p_text == kiln_clip) {
		return;
	}
	kiln_clip = p_text;
	CharString utf = p_text.utf8();
	if (utf.length() > 0 && utf.length() < 1 << 20) {
		String coded = CryptoCore::b64_encode_str((const uint8_t *)utf.get_data(), utf.length());
		printf("\x01KILN CLIP %s\n", coded.utf8().get_data());
		fflush(stdout);
	}
}

bool DisplayServerKiln::has_feature(DisplayServerEnums::Feature p_feature) const {
	switch (p_feature) {
		case DisplayServerEnums::FEATURE_CLIPBOARD:
		case DisplayServerEnums::FEATURE_MOUSE:
		case DisplayServerEnums::FEATURE_NATIVE_DIALOG:
		case DisplayServerEnums::FEATURE_NATIVE_DIALOG_INPUT:
			return true;
		default:
			return false;
	}
}

static Window *kiln_root_window() {
	SceneTree *tree = Object::cast_to<SceneTree>(OS::get_singleton()->get_main_loop());
	return tree ? tree->get_root() : nullptr;
}

static void kiln_finish_dialog(Object *p_dialog, const Callable &p_callback, const Variant &p_answer) {
	Node *node = Object::cast_to<Node>(p_dialog);
	if (!node || node->is_queued_for_deletion()) {
		return;
	}
	if (p_callback.is_valid() && p_answer.get_type() != Variant::NIL) {
		p_callback.call(p_answer);
	}
	node->queue_free();
}

static void kiln_dialog_button(const StringName &p_action, Object *p_dialog, const Callable &p_callback) {
	kiln_finish_dialog(p_dialog, p_callback, String(p_action).to_int());
}

static void kiln_dialog_typed(Object *p_dialog, Object *p_edit, const Callable &p_callback) {
	LineEdit *edit = Object::cast_to<LineEdit>(p_edit);
	kiln_finish_dialog(p_dialog, p_callback, edit ? edit->get_text() : String());
}

static AcceptDialog *kiln_new_dialog(const String &p_title, const String &p_text) {
	Window *root = kiln_root_window();
	if (!root) {
		return nullptr;
	}
	AcceptDialog *dialog = memnew(AcceptDialog);
	dialog->set_title(p_title);
	dialog->set_text(p_text);
	dialog->set_process_mode(Node::PROCESS_MODE_ALWAYS);
	root->call_deferred(SNAME("add_child"), dialog);
	return dialog;
}

Error DisplayServerKiln::dialog_show(String p_title, String p_description, Vector<String> p_buttons, const Callable &p_callback) {
	AcceptDialog *dialog = kiln_new_dialog(p_title, p_description);
	ERR_FAIL_NULL_V(dialog, ERR_UNAVAILABLE);
	dialog->get_ok_button()->hide();
	for (int i = 0; i < p_buttons.size(); i++) {
		dialog->add_button(p_buttons[i], false, itos(i));
	}
	if (p_buttons.is_empty()) {
		dialog->get_ok_button()->show();
		dialog->connect("confirmed", callable_mp_static(&kiln_finish_dialog).bind(dialog, p_callback, 0), Object::CONNECT_DEFERRED);
	}
	dialog->connect("custom_action", callable_mp_static(&kiln_dialog_button).bind(dialog, p_callback), Object::CONNECT_DEFERRED);
	dialog->connect("canceled", callable_mp_static(&kiln_finish_dialog).bind(dialog, p_callback, Variant()), Object::CONNECT_DEFERRED);
	dialog->call_deferred(SNAME("popup_centered"));
	return OK;
}

Error DisplayServerKiln::dialog_input_text(String p_title, String p_description, String p_partial, const Callable &p_callback) {
	AcceptDialog *dialog = kiln_new_dialog(p_title, String());
	ERR_FAIL_NULL_V(dialog, ERR_UNAVAILABLE);
	VBoxContainer *column = memnew(VBoxContainer);
	Label *label = memnew(Label);
	label->set_text(p_description);
	LineEdit *edit = memnew(LineEdit);
	edit->set_text(p_partial);
	edit->set_custom_minimum_size(Size2(280, 0));
	column->add_child(label);
	column->add_child(edit);
	dialog->add_child(column);
	dialog->register_text_enter(edit);
	dialog->connect("confirmed", callable_mp_static(&kiln_dialog_typed).bind(dialog, edit, p_callback), Object::CONNECT_DEFERRED);
	dialog->connect("canceled", callable_mp_static(&kiln_finish_dialog).bind(dialog, p_callback, Variant()), Object::CONNECT_DEFERRED);
	dialog->call_deferred(SNAME("popup_centered"));
	return OK;
}

#if defined(GLES3_ENABLED) && defined(EGL_ENABLED)
static EGLDisplay g_gl_display = EGL_NO_DISPLAY;
static EGLContext g_gl_context = EGL_NO_CONTEXT;
static EGLSurface g_gl_surface = EGL_NO_SURFACE;

static void kiln_close_gl() {
	if (g_gl_display == EGL_NO_DISPLAY) {
		return;
	}
	eglMakeCurrent(g_gl_display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
	if (g_gl_surface != EGL_NO_SURFACE) {
		eglDestroySurface(g_gl_display, g_gl_surface);
	}
	if (g_gl_context != EGL_NO_CONTEXT) {
		eglDestroyContext(g_gl_display, g_gl_context);
	}
	eglTerminate(g_gl_display);
	g_gl_display = EGL_NO_DISPLAY;
	g_gl_context = EGL_NO_CONTEXT;
	g_gl_surface = EGL_NO_SURFACE;
}

static Error kiln_open_gl(bool p_es) {
	ERR_FAIL_COND_V_MSG(!gladLoaderLoadEGL(nullptr), ERR_UNAVAILABLE, "The EGL library could not be loaded.");
	EGLint major = 0;
	EGLint minor = 0;
	auto usable = [&](EGLDisplay p_display) {
		if (p_display == EGL_NO_DISPLAY || !eglInitialize(p_display, &major, &minor)) {
			return false;
		}
		g_gl_display = p_display;
		return true;
	};
	typedef EGLBoolean (*KilnQueryDevices)(EGLint, void **, EGLint *);
	KilnQueryDevices query = (KilnQueryDevices)eglGetProcAddress("eglQueryDevicesEXT");
	bool ready = false;
	typedef EGLDisplay (*KilnPlatformDisplay)(EGLenum, void *, const EGLint *);
	KilnPlatformDisplay platform_display = (KilnPlatformDisplay)eglGetProcAddress("eglGetPlatformDisplayEXT");
	if (platform_display) {
		ready = usable(platform_display(EGL_PLATFORM_SURFACELESS_MESA, (void *)EGL_DEFAULT_DISPLAY, nullptr));
		if (!ready && query) {
			void *devices[16] = {};
			EGLint count = 0;
			if (query(16, devices, &count)) {
				for (EGLint i = 0; i < count && !ready; i++) {
					ready = usable(platform_display(EGL_PLATFORM_DEVICE_EXT, devices[i], nullptr));
				}
			}
		}
	}
	if (!ready) {
		ready = usable(eglGetDisplay(EGL_DEFAULT_DISPLAY));
	}
	ERR_FAIL_COND_V_MSG(!ready, ERR_UNAVAILABLE, "No EGL display for off-screen OpenGL.");
	ERR_FAIL_COND_V(!gladLoaderLoadEGL(g_gl_display), ERR_UNAVAILABLE);
	ERR_FAIL_COND_V(!eglBindAPI(p_es ? EGL_OPENGL_ES_API : EGL_OPENGL_API), ERR_UNAVAILABLE);
	const EGLint wanted[] = { EGL_SURFACE_TYPE, EGL_PBUFFER_BIT, EGL_RENDERABLE_TYPE, p_es ? EGL_OPENGL_ES3_BIT : EGL_OPENGL_BIT, EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8, EGL_ALPHA_SIZE, 8, EGL_NONE };
	EGLConfig config = nullptr;
	EGLint found = 0;
	ERR_FAIL_COND_V_MSG(!eglChooseConfig(g_gl_display, wanted, &config, 1, &found) || found < 1, ERR_UNAVAILABLE, "No matching EGL setup.");
	const EGLint desktop[] = { EGL_CONTEXT_MAJOR_VERSION, 3, EGL_CONTEXT_MINOR_VERSION, 3, EGL_CONTEXT_OPENGL_PROFILE_MASK, EGL_CONTEXT_OPENGL_CORE_PROFILE_BIT, EGL_NONE };
	const EGLint embedded[] = { EGL_CONTEXT_MAJOR_VERSION, 3, EGL_NONE };
	g_gl_context = eglCreateContext(g_gl_display, config, EGL_NO_CONTEXT, p_es ? embedded : desktop);
	ERR_FAIL_COND_V_MSG(g_gl_context == EGL_NO_CONTEXT, ERR_UNAVAILABLE, "OpenGL 3.3 is not available.");
	const EGLint size[] = { EGL_WIDTH, 16, EGL_HEIGHT, 16, EGL_NONE };
	g_gl_surface = eglCreatePbufferSurface(g_gl_display, config, size);
	ERR_FAIL_COND_V(!eglMakeCurrent(g_gl_display, g_gl_surface, g_gl_surface, g_gl_context), ERR_UNAVAILABLE);
	return OK;
}
#endif

#ifdef KILN_WGL
static HWND g_wgl_window = nullptr;
static HDC g_wgl_dc = nullptr;
static HGLRC g_wgl_context = nullptr;

typedef HGLRC(WINAPI *KilnWglCreate)(HDC);
typedef BOOL(WINAPI *KilnWglCurrent)(HDC, HGLRC);
typedef BOOL(WINAPI *KilnWglDelete)(HGLRC);
typedef PROC(WINAPI *KilnWglProc)(LPCSTR);
static KilnWglCreate kiln_wgl_create = nullptr;
static KilnWglCurrent kiln_wgl_current = nullptr;
static KilnWglDelete kiln_wgl_delete = nullptr;
static KilnWglProc kiln_wgl_proc = nullptr;

static bool kiln_load_wgl() {
	HMODULE library = LoadLibraryW(L"opengl32.dll");
	if (!library) {
		return false;
	}
	kiln_wgl_create = (KilnWglCreate)(void *)GetProcAddress(library, "wglCreateContext");
	kiln_wgl_current = (KilnWglCurrent)(void *)GetProcAddress(library, "wglMakeCurrent");
	kiln_wgl_delete = (KilnWglDelete)(void *)GetProcAddress(library, "wglDeleteContext");
	kiln_wgl_proc = (KilnWglProc)(void *)GetProcAddress(library, "wglGetProcAddress");
	return kiln_wgl_create && kiln_wgl_current && kiln_wgl_delete && kiln_wgl_proc;
}

static void kiln_close_wgl() {
	if (g_wgl_context) {
		kiln_wgl_current(nullptr, nullptr);
		kiln_wgl_delete(g_wgl_context);
		g_wgl_context = nullptr;
	}
	if (g_wgl_window) {
		if (g_wgl_dc) {
			ReleaseDC(g_wgl_window, g_wgl_dc);
		}
		DestroyWindow(g_wgl_window);
		g_wgl_window = nullptr;
		g_wgl_dc = nullptr;
	}
}

static Error kiln_open_wgl() {
	ERR_FAIL_COND_V_MSG(!kiln_load_wgl(), ERR_UNAVAILABLE, "opengl32.dll could not be loaded.");
	WNDCLASSW kind = {};
	kind.lpfnWndProc = DefWindowProcW;
	kind.hInstance = GetModuleHandleW(nullptr);
	kind.lpszClassName = L"KilnOffscreenGL";
	kind.style = CS_OWNDC;
	RegisterClassW(&kind);
	g_wgl_window = CreateWindowExW(0, kind.lpszClassName, L"Kiln", WS_OVERLAPPEDWINDOW, 0, 0, 16, 16, nullptr, nullptr, kind.hInstance, nullptr);
	ERR_FAIL_NULL_V_MSG(g_wgl_window, ERR_UNAVAILABLE, "The hidden OpenGL window could not be made.");
	g_wgl_dc = GetDC(g_wgl_window);
	PIXELFORMATDESCRIPTOR wanted = {};
	wanted.nSize = sizeof(wanted);
	wanted.nVersion = 1;
	wanted.dwFlags = PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER;
	wanted.iPixelType = PFD_TYPE_RGBA;
	wanted.cColorBits = 32;
	wanted.cDepthBits = 24;
	int format = ChoosePixelFormat(g_wgl_dc, &wanted);
	ERR_FAIL_COND_V_MSG(!format || !SetPixelFormat(g_wgl_dc, format, &wanted), ERR_UNAVAILABLE, "No OpenGL pixel format.");
	HGLRC first = kiln_wgl_create(g_wgl_dc);
	ERR_FAIL_COND_V_MSG(!first || !kiln_wgl_current(g_wgl_dc, first), ERR_UNAVAILABLE, "OpenGL could not be started.");
	typedef HGLRC(APIENTRY * KilnCreateContext)(HDC, HGLRC, const int *);
	KilnCreateContext create = (KilnCreateContext)(void *)kiln_wgl_proc("wglCreateContextAttribsARB");
	const int core[] = { 0x2091, 3, 0x2092, 3, 0x9126, 0x00000001, 0 };
	g_wgl_context = create ? create(g_wgl_dc, nullptr, core) : nullptr;
	kiln_wgl_current(nullptr, nullptr);
	kiln_wgl_delete(first);
	ERR_FAIL_NULL_V_MSG(g_wgl_context, ERR_UNAVAILABLE, "OpenGL 3.3 is not available.");
	ERR_FAIL_COND_V(!kiln_wgl_current(g_wgl_dc, g_wgl_context), ERR_UNAVAILABLE);
	return OK;
}
#endif

Error DisplayServerKiln::init(const String &p_driver) {
#ifdef KILN_WGL
	if (p_driver.begins_with("opengl3")) {
		Error opened = kiln_open_wgl();
		if (opened != OK) {
			kiln_close_wgl();
			return opened;
		}
		RasterizerGLES3::make_current(true);
		return OK;
	}
#endif
#if defined(GLES3_ENABLED) && defined(EGL_ENABLED)
	if (p_driver.begins_with("opengl3")) {
		bool embedded = p_driver == "opengl3_es";
		Error opened = kiln_open_gl(embedded);
		if (opened != OK) {
			kiln_close_gl();
			return opened;
		}
		RasterizerGLES3::make_current(!embedded);
		return OK;
	}
#endif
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
	kiln_unhook_prints();
#ifdef KILN_WGL
	kiln_close_wgl();
#endif
#if defined(GLES3_ENABLED) && defined(EGL_ENABLED)
	kiln_close_gl();
#endif
	if (device) {
		memdelete(device);
	}
	if (context) {
		memdelete(context);
	}
}
