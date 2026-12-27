#include "core/config/engine.h"
#include "core/crypto/crypto_core.h"
#include "kiln_host.h"
#include <cstdlib>

#include "core/input/input.h"
#include "core/input/input_event.h"
#include "core/io/file_access.h"
#include "core/os/os.h"
#include "core/io/resource_importer.h"
#include "core/io/resource_loader.h"
#include "scene/resources/compressed_texture.h"
#include "core/object/callable_mp.h"
#include "servers/rendering/rendering_device.h"
#include "servers/rendering/rendering_server.h"
#include "servers/display/display_server.h"
#include "main/main.h"
#include "display_server_kiln.h"
#include "modules/gdscript/gdscript.h"
#include "modules/gdscript/gdscript_warning.h"
#include "kiln_platform.h"
#include "scene/main/scene_tree.h"
#include "scene/main/viewport.h"
#include "scene/main/window.h"
#include "scene/resources/image_texture.h"
#include "servers/audio/audio_server.h"

#include <set>
#include <map>
#include <atomic>
#include <cstdio>
#include <cstring>
#include <string>

static const size_t SHM_CAP = 16 + (size_t)4096 * 2304 * 4;

struct ShmHeader {
	uint32_t magic;
	uint32_t width;
	uint32_t height;
	std::atomic<uint32_t> seq;
};

static bool g_game = false;

static Viewport *kiln_view() {
	SceneTree *tree = Object::cast_to<SceneTree>(OS::get_singleton()->get_main_loop());
	if (!tree || !tree->get_root()) {
		return nullptr;
	}
	if (g_game) {
		return tree->get_root();
	}
	String name = tree->get("capture");
	if (name.is_empty()) {
		name = "KilnView";
	}
	if (name == "root") {
		return tree->get_root();
	}
	return Object::cast_to<Viewport>(tree->get_root()->get_node_or_null(NodePath(name)));
}

static unsigned long long request_id(const std::string &p_line, size_t p_from) {
	char *after_length = nullptr;
	strtoull(p_line.c_str() + p_from, &after_length, 10);
	return after_length ? strtoull(after_length, nullptr, 10) : 0;
}

static void reply(const std::string &p_text, unsigned long long p_id) {
	char head[72];
	int n = snprintf(head, sizeof(head), "\x01KILN R %zu %llu\n", p_text.size(), p_id);
	fwrite(head, 1, n, stdout);
	fwrite(p_text.data(), 1, p_text.size(), stdout);
	fflush(stdout);
}

// A game's warnings are about its own scripts: this first line keeps them away from the ones Kiln sends it.
static String no_warnings() {
	String names;
#ifdef DEBUG_ENABLED
	for (int i = 0; i < GDScriptWarning::WARNING_MAX; i++) {
		names += (i ? ", \"" : "\"") + GDScriptWarning::get_name_from_code((GDScriptWarning::Code)i).to_lower() + "\"";
	}
#endif
	return names.is_empty() ? String() : "@warning_ignore_start(" + names + ")\n";
}

static std::string run_script(const std::string &p_source) {
	Ref<GDScript> script;
	script.instantiate();
	const String source = String::utf8(p_source.c_str(), p_source.size());
	script->set_source_code(g_game ? no_warnings() + source : source);
	if (script->reload() != OK) {
		return "ERR script did not compile";
	}
	Variant obj = script->call("new");
	Callable::CallError ce;
	Variant ret;
	obj.callp("run", nullptr, 0, ret, ce);
	if (ce.error != Callable::CallError::CALL_OK) {
		return "ERR run() failed";
	}
	return std::string(String(ret).utf8().get_data());
}

static std::string run_api(const std::string &p_payload) {
	MainLoop *loop = OS::get_singleton()->get_main_loop();
	size_t nl = p_payload.find('\n');
	String method = String::utf8(p_payload.substr(0, nl).c_str());
	String json = nl == std::string::npos ? String() : String::utf8(p_payload.c_str() + nl + 1, p_payload.size() - nl - 1);
	Variant m = method;
	Variant j = json;
	const Variant *args[2] = { &m, &j };
	Callable::CallError ce;
	Variant ret = loop->callp("api", args, 2, ce);
	if (ce.error != Callable::CallError::CALL_OK) {
		return "ERR api call failed";
	}
	return std::string(String(ret).utf8().get_data());
}

static void kiln_deliver(Viewport *vp, const Ref<InputEvent> &p_event) {
	SceneTree *tree = Object::cast_to<SceneTree>(OS::get_singleton()->get_main_loop());
	if (g_game || (tree && String(tree->get("capture")) == "root")) {
		Input::get_singleton()->parse_input_event(p_event);
	} else {
		vp->push_input(p_event);
	}
}

static bool g_mouse_inside = false;

static void do_mouse(float x, float y, int buttons, int changed, int pressed, float wheel, float rx, float ry) {
	Viewport *vp = kiln_view();
	if (!vp) {
		return;
	}
	Vector2 pos(x, y);
	DisplayServerKiln::kiln_mouse = Point2i((int)x, (int)y);
	if (!g_mouse_inside) {
		g_mouse_inside = true;
		DisplayServerKiln::kiln_self()->kiln_window_event(DisplayServerEnums::WINDOW_EVENT_MOUSE_ENTER);
	}
	if (changed) {
		Ref<InputEventMouseButton> b;
		b.instantiate();
		b->set_position(pos);
		b->set_global_position(pos);
		b->set_button_index((MouseButton)changed);
		b->set_pressed(pressed != 0);
		b->set_button_mask((BitField<MouseButtonMask>)buttons);
		if (wheel != 0) {
			b->set_factor(wheel);
		}
		kiln_deliver(vp, b);
	} else {
		Ref<InputEventMouseMotion> m;
		m.instantiate();
		m->set_position(pos);
		m->set_global_position(pos);
		m->set_button_mask((BitField<MouseButtonMask>)buttons);
		m->set_relative(Vector2(rx, ry));
		m->set_relative_screen_position(Vector2(rx, ry));
		kiln_deliver(vp, m);
	}
}

static void do_key(int keycode, int physical, int unicode, int pressed, int mods) {
	Viewport *vp = kiln_view();
	if (!vp) {
		return;
	}
	// With Shift, Ctrl or Alt a key can stand for another one.
	if (pressed && !(mods & 7)) {
		DisplayServerKiln::kiln_self()->kiln_layout.insert(physical, (Key)keycode);
	}
	Ref<InputEventKey> k;
	k.instantiate();
	k->set_keycode((Key)keycode);
	k->set_physical_keycode((Key)physical);
	k->set_key_label((Key)keycode);
	k->set_unicode(unicode);
	k->set_echo((mods & 8) != 0 && pressed != 0);
	k->set_pressed(pressed != 0);
	k->set_shift_pressed(mods & 1);
	k->set_ctrl_pressed(mods & 2);
	k->set_alt_pressed(mods & 4);
	kiln_deliver(vp, k);
}

static bool g_live = false;
static int g_settle = 0;
static uint64_t g_game_step = 16666;

static std::set<int> g_pads;
static void kiln_joy_connect(int p_dev) {
	if (g_pads.insert(p_dev).second) {
		Input::get_singleton()->joy_connection_changed(p_dev, true, "Kiln gamepad " + itos(p_dev));
	}
}

static std::map<int, uint64_t> g_rumble_seen;
static void kiln_report_rumble() {
	Input *input = Input::get_singleton();
	for (int dev : g_pads) {
		uint64_t stamp = input->get_joy_vibration_timestamp(dev);
		if (g_rumble_seen[dev] == stamp) {
			continue;
		}
		g_rumble_seen[dev] = stamp;
		Vector2 strength = input->get_joy_vibration_strength(dev);
		printf("\x01KILN RUMBLE %d %f %f %f\n", dev, strength.x, strength.y, input->get_joy_vibration_duration(dev));
		fflush(stdout);
	}
}

static void kiln_stop_sounds(Node *p_node) {
	if (p_node->is_class("AudioStreamPlayer") || p_node->is_class("AudioStreamPlayer2D") || p_node->is_class("AudioStreamPlayer3D")) {
		p_node->call("stop");
		p_node->call("set_stream", Variant());
	}
	for (int i = 0; i < p_node->get_child_count(true); i++) {
		kiln_stop_sounds(p_node->get_child(i, true));
	}
}

static void kiln_hush() {
	SceneTree *tree = Object::cast_to<SceneTree>(OS::get_singleton()->get_main_loop());
	if (!tree || !tree->get_root()) {
		return;
	}
	kiln_stop_sounds(tree->get_root());
	for (int i = 0; i < 4; i++) {
		OS::get_singleton()->delay_usec(15000);
		AudioServer::get_singleton()->update();
	}
}

static void handle_commands(std::string &p_buf, bool &r_quit) {
	for (;;) {
		size_t nl = p_buf.find('\n');
		if (nl == std::string::npos) {
			return;
		}
		std::string line = p_buf.substr(0, nl);
		g_settle = 12;
		if (line.rfind("eval ", 0) == 0) {
			size_t len = (size_t)strtoul(line.c_str() + 5, nullptr, 10);
			if (p_buf.size() < nl + 1 + len) {
				return;
			}
			std::string src = p_buf.substr(nl + 1, len);
			p_buf.erase(0, nl + 1 + len);
			reply(run_script(src), request_id(line, 5));
			continue;
		}
		if (line.rfind("api ", 0) == 0) {
			size_t len = (size_t)strtoul(line.c_str() + 4, nullptr, 10);
			if (p_buf.size() < nl + 1 + len) {
				return;
			}
			std::string src = p_buf.substr(nl + 1, len);
			p_buf.erase(0, nl + 1 + len);
			reply(run_api(src), request_id(line, 4));
			continue;
		}
		p_buf.erase(0, nl + 1);
		float x, y, w, rx = 0, ry = 0;
		int b, c, p, kc, u, m, ph = 0;
		int got = 0;
		if (sscanf(line.c_str(), "mouse %f %f %d %d %d %f %f %f", &x, &y, &b, &c, &p, &w, &rx, &ry) >= 6) {
			do_mouse(x, y, b, c, p, w, rx, ry);
		} else if ((got = sscanf(line.c_str(), "key %d %d %d %d %d", &kc, &u, &p, &m, &ph)) >= 4) {
			do_key(kc, got >= 5 ? ph : kc, u, p, m);
		} else if (sscanf(line.c_str(), "gsize %d %d", &kc, &u) == 2) {
			SceneTree *gt = Object::cast_to<SceneTree>(OS::get_singleton()->get_main_loop());
			if (gt && gt->get_root()) {
				// The display server's size first: since Godot 4.8 set_size reads it back, so the old order left every
				// resize one step behind.
				DisplayServerKiln::kiln_win_size = Size2i(MAX(kc, 64), MAX(u, 64));
				gt->get_root()->set_size(DisplayServerKiln::kiln_win_size);
			}
		} else if (line.rfind("greload ", 0) == 0) {
			String rp = String::utf8(line.c_str() + 8).strip_edges();
			Ref<Resource> cached = ResourceCache::get_ref(rp);
			Ref<CompressedTexture2D> ctex = cached;
			SceneTree *tree = Object::cast_to<SceneTree>(OS::get_singleton()->get_main_loop());
			if (ctex.is_valid()) {
				ctex->load(ResourceFormatImporter::get_singleton()->get_internal_resource_path(rp));
			} else if (!rp.ends_with(".gd") && cached.is_valid()) {
				cached->reload_from_file();
				if (g_game && tree && tree->get_current_scene() && tree->get_current_scene()->get_scene_file_path() == rp) {
					tree->reload_current_scene();
				}
			} else if (rp.ends_with(".tscn") || rp.ends_with(".scn")) {
				if (g_game && tree && tree->get_current_scene() && tree->get_current_scene()->get_scene_file_path() == rp) {
					Ref<Resource> fresh = ResourceLoader::load(rp, "", ResourceFormatLoader::CACHE_MODE_REPLACE);
					if (fresh.is_valid()) {
						tree->reload_current_scene();
					}
				}
			} else {
				Ref<GDScript> sc = ResourceLoader::load(rp);
				if (sc.is_valid() && FileAccess::exists(rp)) {
					sc->set_source_code(FileAccess::get_file_as_string(rp));
					sc->reload(true);
				}
			}
		} else if (line.rfind("clip ", 0) == 0) {
			CharString coded = String::utf8(line.c_str() + 5).strip_edges().ascii();
			Vector<uint8_t> bytes;
			bytes.resize(coded.length() + 1);
			size_t made = 0;
			if (CryptoCore::b64_decode(bytes.ptrw(), bytes.size(), &made, (const unsigned char *)coded.get_data(), coded.length()) == OK) {
				DisplayServerKiln::kiln_self()->kiln_clip = String::utf8((const char *)bytes.ptr(), (int)made);
			}
		} else if (line == "mexit") {
			if (g_mouse_inside) {
				g_mouse_inside = false;
				DisplayServerKiln::kiln_self()->kiln_window_event(DisplayServerEnums::WINDOW_EVENT_MOUSE_EXIT);
			}
		} else if (sscanf(line.c_str(), "gfocus %d", &kc) == 1) {
			SceneTree *gt = Object::cast_to<SceneTree>(OS::get_singleton()->get_main_loop());
			if (gt && gt->get_root()) {
				if (kc) {
					gt->notification(MainLoop::NOTIFICATION_APPLICATION_FOCUS_IN);
					DisplayServerKiln::kiln_self()->kiln_window_event(DisplayServerEnums::WINDOW_EVENT_FOCUS_IN);
				} else {
					Input::get_singleton()->release_pressed_events();
					gt->notification(MainLoop::NOTIFICATION_APPLICATION_FOCUS_OUT);
					DisplayServerKiln::kiln_self()->kiln_window_event(DisplayServerEnums::WINDOW_EVENT_FOCUS_OUT);
				}
			}
		} else if (sscanf(line.c_str(), "gfps %d", &kc) == 1) {
			g_game_step = 1000000 / CLAMP(kc, 15, 360);
			DisplayServerKiln::kiln_refresh = (float)CLAMP(kc, 15, 360);
		} else if (line == "gaudio") {
			AudioServer *audio = AudioServer::get_singleton();
			if (audio) {
				String report;
				for (int i = 0; i < audio->get_bus_count(); i++) {
					report += audio->get_bus_name(i).replace("|", " ").replace("=", " ") + "=" + rtos(audio->get_bus_peak_volume_left_db(i, 0)) + "," + rtos(audio->get_bus_peak_volume_right_db(i, 0)) + "|";
				}
				fprintf(stdout, "\x01KILN AUDIO %s\n", report.utf8().get_data());
				fflush(stdout);
			}
		} else if (float scale = 0; sscanf(line.c_str(), "gscale %f", &scale) == 1) {
			Engine::get_singleton()->set_time_scale(CLAMP(scale, 0.05f, 8.0f));
		} else if (line == "gpause 1" || line == "gpause 0") {
			SceneTree *gt = Object::cast_to<SceneTree>(OS::get_singleton()->get_main_loop());
			if (gt) {
				gt->set_pause(line == "gpause 1");
			}
		} else if (sscanf(line.c_str(), "joyb %d %d %d", &kc, &u, &p) == 3) {
			kiln_joy_connect(kc);
			Input::get_singleton()->joy_button(kc, (JoyButton)u, p != 0);
		} else if (sscanf(line.c_str(), "joya %d %d %f", &kc, &u, &x) == 3) {
			kiln_joy_connect(kc);
			Input::get_singleton()->joy_axis(kc, (JoyAxis)u, x);
		} else if (line == "live 1") {
			g_live = true;
		} else if (line == "live 0") {
			g_live = false;
		} else if (line == "quit") {
			r_quit = true;
			return;
		}
	}
}

static std::atomic<int> g_inflight[2];

// A seqlock: the count is odd while pixels are written, so Kiln (another process) drops a frame it read mid-write.
static uint8_t *kiln_begin_frame(ShmHeader *p_shm) {
	p_shm->seq.fetch_add(1, std::memory_order_acq_rel);
	std::atomic_thread_fence(std::memory_order_release);
	return reinterpret_cast<uint8_t *>(p_shm) + 16;
}

static void kiln_end_frame(ShmHeader *p_shm, int p_w, int p_h) {
	p_shm->width = p_w;
	p_shm->height = p_h;
	p_shm->seq.fetch_add(1, std::memory_order_release);
}

static void kiln_on_texture(const Vector<uint8_t> &p_data, int64_t p_shm, int p_w, int p_h, int p_bgra, int p_slot) {
	g_inflight[p_slot].fetch_sub(1);
	ShmHeader *shm = reinterpret_cast<ShmHeader *>((uintptr_t)p_shm);
	size_t bytes = (size_t)p_w * p_h * 4;
	if ((size_t)p_data.size() < bytes || bytes + 16 > SHM_CAP) {
		return;
	}
	uint8_t *dst = kiln_begin_frame(shm);
	const uint8_t *src = p_data.ptr();
	if (p_bgra) {
		for (size_t i = 0; i < bytes; i += 4) {
			dst[i] = src[i + 2];
			dst[i + 1] = src[i + 1];
			dst[i + 2] = src[i];
			dst[i + 3] = src[i + 3];
		}
	} else {
		memcpy(dst, src, bytes);
	}
	kiln_end_frame(shm, p_w, p_h);
}

static bool capture_async(ShmHeader *p_shm, Viewport *vp, int p_slot) {
	RenderingDevice *rd = RenderingDevice::get_singleton();
	if (!rd) {
		return false;
	}
	RID tex = RenderingServer::get_singleton()->texture_get_rd_texture(vp->get_texture()->get_rid(), false);
	if (!tex.is_valid()) {
		return false;
	}
	RenderingDevice::TextureFormat f = rd->texture_get_format(tex);
	bool bgra = f.format == RenderingDevice::DATA_FORMAT_B8G8R8A8_UNORM;
	if (f.format != RenderingDevice::DATA_FORMAT_R8G8B8A8_UNORM && !bgra) {
		return false;
	}
	if (g_inflight[p_slot].load() >= 2) {
		return true;
	}
	g_inflight[p_slot].fetch_add(1);
	Error e = rd->texture_get_data_async(tex, 0, callable_mp_static(&kiln_on_texture).bind((int64_t)(uintptr_t)p_shm, (int)f.width, (int)f.height, (int)bgra, p_slot));
	if (e != OK) {
		g_inflight[p_slot].fetch_sub(1);
		return false;
	}
	return true;
}

static bool g_async_ok = true;

static void capture(ShmHeader *p_shm, Viewport *vp, int p_slot = 0) {
	if (!vp) {
		return;
	}
	if (g_async_ok) {
		if (capture_async(p_shm, vp, p_slot)) {
			return;
		}
		g_async_ok = false;
	}
	Ref<Image> img = vp->get_texture()->get_image();
	if (img.is_null() || img->is_empty()) {
		return;
	}
	if (img->get_format() != Image::FORMAT_RGBA8) {
		img->convert(Image::FORMAT_RGBA8);
	}
	size_t bytes = (size_t)img->get_width() * img->get_height() * 4;
	if (bytes + 16 > SHM_CAP) {
		return;
	}
	Vector<uint8_t> data = img->get_data();
	memcpy(kiln_begin_frame(p_shm), data.ptr(), bytes);
	kiln_end_frame(p_shm, img->get_width(), img->get_height());
}

static void capture_all(ShmHeader *p_shm, ShmHeader *p_shm2) {
	SceneTree *tree = Object::cast_to<SceneTree>(OS::get_singleton()->get_main_loop());
	if (g_game) {
		if (tree && tree->get_root()) {
			capture(p_shm, tree->get_root());
		}
		return;
	}
	if (tree && tree->get_root()) {
		bool dual = tree->get("dual");
		String cap = tree->get("capture");
		if (dual && cap == "root") {
			Viewport *edit = Object::cast_to<Viewport>(tree->get_root()->get_node_or_null(NodePath("KilnView")));
			static int edit_tick = 0;
			if ((edit_tick++ % 4) == 0) {
				capture(p_shm, edit);
			}
			capture(p_shm2, tree->get_root(), 1);
			return;
		}
	}
	capture(p_shm, kiln_view());
}

std::vector<char *> kiln_host_args(int p_argc, char **p_argv, const char **r_shm) {
	std::vector<char *> args;
	for (int i = 0; i < p_argc; i++) {
		if (i > 0 && i + 1 < p_argc && strcmp(p_argv[i], "--kiln-shm") == 0) {
			*r_shm = p_argv[++i];
			continue;
		}
		args.push_back(p_argv[i]);
	}
	if (*r_shm) {
		DisplayServerKiln::register_driver();
	}
	return args;
}

int kiln_host_loop(const char *p_shm_path) {
	kiln_prepare_stdio();
	void *map = kiln_map_shared_file(p_shm_path, SHM_CAP);
	if (!map) {
		return EXIT_FAILURE;
	}
	ShmHeader *shm = reinterpret_cast<ShmHeader *>(map);
	shm->magic = 0x4B46524D;
	shm->width = 0;
	shm->height = 0;
	shm->seq.store(0);

	std::string game_path = std::string(p_shm_path) + ".game";
	void *map2 = kiln_map_shared_file(game_path.c_str(), SHM_CAP);
	if (!map2) {
		return EXIT_FAILURE;
	}
	ShmHeader *shm2 = reinterpret_cast<ShmHeader *>(map2);
	shm2->magic = 0x4B46524D;
	shm2->width = 0;
	shm2->height = 0;
	shm2->seq.store(0);

	g_game = getenv("KILN_GAME") != nullptr;
	if (const char *hz_env = getenv("KILN_HZ")) {
		int hz_value = atoi(hz_env);
		if (hz_value >= 15 && hz_value <= 360) {
			g_game_step = 1000000 / hz_value;
			DisplayServerKiln::kiln_refresh = (float)hz_value;
		}
	}
	if (const char *win_env = getenv("KILN_WIN")) {
		int win_w = 0;
		int win_h = 0;
		if (sscanf(win_env, "%dx%d", &win_w, &win_h) == 2 && win_w >= 64 && win_h >= 64) {
			DisplayServerKiln::kiln_win_size = Size2i(win_w, win_h);
		}
	}
	if (g_game) {
		g_live = true;
	}
	MainLoop *loop = OS::get_singleton()->get_main_loop();
	if (!loop) {
		return EXIT_FAILURE;
	}
	loop->initialize();
	fprintf(stdout, "\x01KILN READY 3\n");
	fflush(stdout);

	std::string buf;
	bool quit = false;
	auto drain = [&]() {
		while (true) {
			int state = kiln_stdin_wait(0);
			if (state < 0) {
				quit = true;
				break;
			}
			if (state == 0) {
				break;
			}
			char tmp[65536];
			long n = kiln_stdin_read(tmp, sizeof(tmp));
			if (n <= 0) {
				quit = true;
				break;
			}
			buf.append(tmp, (size_t)n);
		}
	};
	uint64_t idle_ticks = 0;
	uint64_t last_activity = OS::get_singleton()->get_ticks_usec();
	uint64_t next_frame = OS::get_singleton()->get_ticks_usec();
	while (!quit) {
		uint64_t now = OS::get_singleton()->get_ticks_usec();
		bool busy = g_live || g_settle > 0;
		if (now < next_frame) {
			int wait_ms = (int)((next_frame - now) / 1000);
			if (kiln_stdin_wait(wait_ms) != 0) {
				drain();
				handle_commands(buf, quit);
				last_activity = now;
				if (quit) {
					break;
				}
				if (!busy) {
					next_frame = now;
				} else {
					OS::get_singleton()->delay_usec(500);
					continue;
				}
			} else {
				uint64_t after = OS::get_singleton()->get_ticks_usec();
				if (after < next_frame) {
					OS::get_singleton()->delay_usec((uint32_t)MIN(next_frame - after, (uint64_t)1000));
				}
				continue;
			}
		}
		drain();
		handle_commands(buf, quit);
		if (quit) {
			break;
		}
		busy = g_live || g_settle > 0;
		if (busy || !buf.empty()) {
			last_activity = now;
		}
		uint64_t step = busy ? g_game_step : (now - last_activity > 3000000 ? 250000 : 100000);
		next_frame = MAX(next_frame + step, now - step);
		if (busy && next_frame > now + g_game_step) {
			next_frame = now + g_game_step;
		}
		DisplayServer::get_singleton()->process_events();
		if (g_game) {
			Input::get_singleton()->flush_buffered_events();
		}
		if (Main::iteration()) {
			SceneTree *quit_tree = Object::cast_to<SceneTree>(OS::get_singleton()->get_main_loop());
			if (!quit && quit_tree && !g_game) {
				quit_tree->kiln_cancel_quit();
				quit_tree->call("_api_stop", Variant());
				fprintf(stdout, "\x01KILN GAMEQUIT\n");
				fflush(stdout);
				continue;
			}
			break;
		}
		idle_ticks++;
		kiln_report_rumble();
		if (busy || idle_ticks % 100 == 0 || (idle_ticks % 10 == 0 && RenderingServer::get_singleton()->has_changed())) {
			capture_all(shm, shm2);
		}
		if (g_settle > 0) {
			g_settle--;
		}
	}
	kiln_hush();
	loop->finalize();
	(void)map;
	(void)map2;
	return EXIT_SUCCESS;
}
