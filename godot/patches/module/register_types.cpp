#include "register_types.h"

#include "kiln_debug.h"
#include "kiln_gltf.h"
#include "kiln_quality.h"
#include "kiln_tools.h"

#include "modules/modules_enabled.gen.h"
// KilnLint stays where it was before the move (editor and desktop templates) until Fractal says whether exported
// games use it (docs/status/questions.md); then this becomes TOOLS_ENABLED only.
#if defined(MODULE_GDSCRIPT_ENABLED) && (defined(TOOLS_ENABLED) || defined(LINUXBSD_ENABLED) || defined(WINDOWS_ENABLED))
#define KILN_LINT
#include "kiln_lint.h"
#endif

#include "core/config/engine.h"
#include "core/config/project_settings.h"
#include "core/object/callable_mp.h"
#include "core/object/class_db.h"

static KilnQuality *kiln_quality = nullptr;

void initialize_kiln_module(ModuleInitializationLevel p_level) {
	if (p_level == MODULE_INITIALIZATION_LEVEL_EDITOR) {
		kiln_register_gltf_editor();
		return;
	}
	if (p_level != MODULE_INITIALIZATION_LEVEL_SCENE) {
		return;
	}
	kiln_register_gltf_scene();
	kiln_register_tools();
#ifdef KILN_LINT
	kiln_register_lint();
#endif
	GDREGISTER_CLASS(KilnGraphicsPresets);
	GDREGISTER_ABSTRACT_CLASS(KilnDebug);
	GDREGISTER_INTERNAL_CLASS(KilnDebugDraw);
	GLOBAL_DEF(KilnDebug::SETTING, false);
	Engine::get_singleton()->add_singleton(Engine::Singleton("KilnDebug", KilnDebug::get_singleton()));
	GDREGISTER_CLASS(KilnQuality);
	kiln_quality = memnew(KilnQuality);
	Engine::get_singleton()->add_singleton(Engine::Singleton("KilnQuality", kiln_quality));
	// The scene tree does not exist yet: the player's saved preset is applied once the main loop runs.
	callable_mp(kiln_quality, &KilnQuality::startup).call_deferred();
}

void uninitialize_kiln_module(ModuleInitializationLevel p_level) {
	if (p_level == MODULE_INITIALIZATION_LEVEL_EDITOR) {
		kiln_unregister_gltf_editor();
		return;
	}
	if (p_level != MODULE_INITIALIZATION_LEVEL_SCENE) {
		return;
	}
	Engine::get_singleton()->remove_singleton("KilnDebug");
	KilnDebug::free_singleton();
	if (kiln_quality == nullptr) {
		return;
	}
	Engine::get_singleton()->remove_singleton("KilnQuality");
	memdelete(kiln_quality);
	kiln_quality = nullptr;
}
