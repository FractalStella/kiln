#include "kiln_quality.h"

#include "core/config/project_settings.h"
#include "core/io/config_file.h"
#include "core/io/resource_loader.h"
#include "core/object/callable_mp.h"
#include "core/object/class_db.h"
#include "scene/main/scene_tree.h"
#include "scene/main/viewport.h"
#include "scene/main/window.h"
#include "scene/resources/environment.h"
#include "servers/rendering/rendering_server.h"
#ifndef _3D_DISABLED
#include "scene/3d/world_environment.h"
#endif

void KilnGraphicsPresets::_bind_methods() {
	ClassDB::bind_method(D_METHOD("set_presets", "presets"), &KilnGraphicsPresets::set_presets);
	ClassDB::bind_method(D_METHOD("get_presets"), &KilnGraphicsPresets::get_presets);
	ClassDB::bind_method(D_METHOD("set_order", "order"), &KilnGraphicsPresets::set_order);
	ClassDB::bind_method(D_METHOD("get_order"), &KilnGraphicsPresets::get_order);
	ADD_PROPERTY(PropertyInfo(Variant::DICTIONARY, "presets"), "set_presets", "get_presets");
	ADD_PROPERTY(PropertyInfo(Variant::PACKED_STRING_ARRAY, "order"), "set_order", "get_order");
}

void KilnQuality::_bind_methods() {
	ClassDB::bind_method(D_METHOD("reload"), &KilnQuality::reload);
	ClassDB::bind_method(D_METHOD("names"), &KilnQuality::names);
	ClassDB::bind_method(D_METHOD("current"), &KilnQuality::current);
	ClassDB::bind_method(D_METHOD("apply", "preset", "remember"), &KilnQuality::apply, DEFVAL(true));
	ClassDB::bind_method(D_METHOD("apply_environment", "root"), &KilnQuality::apply_environment, DEFVAL(Variant()));
	ADD_SIGNAL(MethodInfo("applied", PropertyInfo(Variant::STRING, "preset")));
}

// Preset values are kept as text, as in game.kgame ("0", "true", "0.75").
static double number(const Dictionary &p_settings, const String &p_key, double p_fallback) {
	if (!p_settings.has(p_key)) {
		return p_fallback;
	}
	const String text = String(p_settings[p_key]);
	return text.is_valid_float() ? text.to_float() : p_fallback;
}

static bool flag(const Dictionary &p_settings, const String &p_key, bool p_fallback) {
	return p_settings.has(p_key) ? String(p_settings[p_key]) == "true" : p_fallback;
}

static double project_number(const String &p_path, double p_fallback) {
	ProjectSettings *ps = ProjectSettings::get_singleton();
	return ps->has_setting(p_path) ? double(ps->get_setting(p_path)) : p_fallback;
}

void KilnQuality::startup() {
	GLOBAL_DEF(PropertyInfo(Variant::STRING, SETTING_PATH, PROPERTY_HINT_FILE, "*.tres,*.res"), "res://kiln/graphics.tres");
	reload();
	SceneTree *tree = SceneTree::get_singleton();
	if (tree != nullptr && tree->has_signal("scene_changed") && !tree->is_connected("scene_changed", callable_mp(this, &KilnQuality::on_scene_changed))) {
		tree->connect("scene_changed", callable_mp(this, &KilnQuality::on_scene_changed));
	}
	const String chosen = current();
	if (!chosen.is_empty()) {
		apply(chosen, false);
	}
}

void KilnQuality::reload() {
	book.unref();
	const String path = GLOBAL_GET(SETTING_PATH);
	if (!path.is_empty() && ResourceLoader::exists(path)) {
		book = ResourceLoader::load(path);
	}
}

PackedStringArray KilnQuality::names() const {
	if (book.is_null()) {
		return PackedStringArray();
	}
	if (!book->get_order().is_empty()) {
		return book->get_order();
	}
	PackedStringArray out;
	for (const Variant &key : book->get_presets().keys()) {
		out.push_back(String(key));
	}
	return out;
}

String KilnQuality::current() const {
	Ref<ConfigFile> file;
	file.instantiate();
	if (file->load(CHOICE_FILE) != OK) {
		return String();
	}
	return file->get_value("graphics", "preset", String());
}

bool KilnQuality::apply(const String &p_preset, bool p_remember) {
	if (book.is_null() || !book->get_presets().has(p_preset)) {
		return false;
	}
	apply_settings(book->get_presets()[p_preset]);
	if (p_remember) {
		Ref<ConfigFile> file;
		file.instantiate();
		file->load(CHOICE_FILE);
		file->set_value("graphics", "preset", p_preset);
		file->save(CHOICE_FILE);
	}
	emit_signal(SNAME("applied"), p_preset);
	return true;
}

void KilnQuality::apply_settings(const Dictionary &s) {
	SceneTree *tree = SceneTree::get_singleton();
	Viewport *viewport = tree != nullptr ? tree->get_root() : nullptr;
	if (viewport != nullptr) {
		// Viewport properties by name: the values map straight onto their enums.
		const String aa = "rendering/anti_aliasing/quality/";
		const struct {
			const char *key;
			const char *property;
		} ints[] = {
			{ "msaa_3d", "msaa_3d" },
			{ "msaa_2d", "msaa_2d" },
			{ "screen_space_aa", "screen_space_aa" },
		};
		for (const auto &entry : ints) {
			if (s.has(aa + entry.key)) {
				viewport->set(entry.property, int(number(s, aa + entry.key, 0)));
			}
		}
		if (s.has(aa + "use_taa")) {
			viewport->set("use_taa", flag(s, aa + "use_taa", false));
		}
		if (s.has(aa + "use_debanding")) {
			viewport->set("use_debanding", flag(s, aa + "use_debanding", false));
		}
		if (s.has("rendering/scaling_3d/mode")) {
			viewport->set("scaling_3d_mode", int(number(s, "rendering/scaling_3d/mode", 0)));
		}
		if (s.has("rendering/scaling_3d/scale")) {
			viewport->set("scaling_3d_scale", CLAMP(number(s, "rendering/scaling_3d/scale", 1.0), 0.25, 2.0));
		}
		if (s.has("rendering/mesh_lod/lod_change/threshold_pixels")) {
			viewport->set("mesh_lod_threshold", number(s, "rendering/mesh_lod/lod_change/threshold_pixels", 1.0));
		}
		if (s.has("rendering/occlusion_culling/use_occlusion_culling")) {
			viewport->set("use_occlusion_culling", flag(s, "rendering/occlusion_culling/use_occlusion_culling", false));
		}
		if (s.has("rendering/textures/default_filters/anisotropic_filtering_level")) {
			viewport->set("anisotropic_filtering_level", int(number(s, "rendering/textures/default_filters/anisotropic_filtering_level", 2)));
		}
		const String shadows = "rendering/lights_and_shadows/";
		if (s.has(shadows + "positional_shadow/atlas_size")) {
			viewport->set("positional_shadow_atlas_size", int(number(s, shadows + "positional_shadow/atlas_size", 4096)));
		}
	}
	RenderingServer *rs = RenderingServer::get_singleton();
	const String shadows = "rendering/lights_and_shadows/";
	if (s.has(shadows + "directional_shadow/size")) {
		rs->directional_shadow_atlas_set_size(int(number(s, shadows + "directional_shadow/size", 4096)), false);
	}
	if (s.has(shadows + "directional_shadow/soft_shadow_filter_quality")) {
		rs->directional_soft_shadow_filter_set_quality(RSE::ShadowQuality(int(number(s, shadows + "directional_shadow/soft_shadow_filter_quality", 2))));
	}
	if (s.has(shadows + "positional_shadow/soft_shadow_filter_quality")) {
		rs->positional_soft_shadow_filter_set_quality(RSE::ShadowQuality(int(number(s, shadows + "positional_shadow/soft_shadow_filter_quality", 2))));
	}
	const String env = "rendering/environment/";
	if (s.has(env + "ssao/quality")) {
		// Only quality and half size come from the preset; the rest keeps the project's own values.
		rs->environment_set_ssao_quality(
				RSE::EnvironmentSSAOQuality(int(number(s, env + "ssao/quality", 1))),
				flag(s, env + "ssao/half_size", true),
				project_number(env + "ssao/adaptive_target", 0.5),
				int(project_number(env + "ssao/blur_passes", 2)),
				project_number(env + "ssao/fadeout_from", 50.0),
				project_number(env + "ssao/fadeout_to", 300.0));
	}
	if (s.has(env + "ssr/roughness_quality")) {
		rs->environment_set_ssr_roughness_quality(RSE::EnvironmentSSRRoughnessQuality(int(number(s, env + "ssr/roughness_quality", 1))));
	}
	if (s.has(env + "volumetric_fog/volume_size")) {
		rs->environment_set_volumetric_fog_volume_size(int(number(s, env + "volumetric_fog/volume_size", 64)), int(number(s, env + "volumetric_fog/volume_depth", 64)));
	}
	if (s.has("rendering/global_illumination/sdfgi/probe_ray_count")) {
		rs->environment_set_sdfgi_ray_count(RSE::EnvironmentSDFGIRayCount(int(number(s, "rendering/global_illumination/sdfgi/probe_ray_count", 1))));
	}
	environment_switches.clear();
	for (const char *effect : { "ssao", "glow", "ssr", "ssil", "sdfgi", "volumetric_fog" }) {
		const String key = String("kiln/env/") + effect;
		if (s.has(key)) {
			environment_switches[effect] = flag(s, key, true);
		}
	}
	apply_environment();
}

void KilnQuality::on_scene_changed() {
	apply_environment();
}

int KilnQuality::apply_environment(Node *p_root) {
	int changed = 0;
	// The slim players for 2D games have no WorldEnvironment.
#ifndef _3D_DISABLED
	Node *scene = p_root;
	if (scene == nullptr && SceneTree::get_singleton() != nullptr) {
		scene = SceneTree::get_singleton()->get_current_scene();
	}
	if (scene == nullptr) {
		return 0;
	}
	TypedArray<Node> holders = scene->find_children("*", "WorldEnvironment", true, false);
	if (Object::cast_to<WorldEnvironment>(scene) != nullptr) {
		holders.push_back(scene);
	}
	for (int i = 0; i < holders.size(); i++) {
		WorldEnvironment *holder = Object::cast_to<WorldEnvironment>(holders[i]);
		Ref<Environment> environment = holder != nullptr ? holder->get_environment() : Ref<Environment>();
		if (environment.is_null()) {
			continue;
		}
		for (const char *effect : { "ssao", "glow", "ssr", "ssil", "sdfgi", "volumetric_fog" }) {
			const StringName property = String(effect) + "_enabled";
			const StringName kept = String("_kiln_quality_") + effect;
			// The scene's own choice is kept on the Environment the first time, so a higher preset can put it back.
			if (!environment->has_meta(kept)) {
				environment->set_meta(kept, environment->get(property));
			}
			const bool scene_on = environment->get_meta(kept);
			const bool allowed = !environment_switches.has(effect) || bool(environment_switches[effect]);
			const bool want = scene_on && allowed;
			if (bool(environment->get(property)) != want) {
				environment->set(property, want);
				changed++;
			}
		}
	}
#endif
	return changed;
}
