#include "register_types.h"

#include "kiln_quality.h"

#include "core/config/engine.h"
#include "core/object/callable_mp.h"
#include "core/object/class_db.h"

static KilnQuality *kiln_quality = nullptr;

void initialize_kiln_module(ModuleInitializationLevel p_level) {
	if (p_level != MODULE_INITIALIZATION_LEVEL_SCENE) {
		return;
	}
	GDREGISTER_CLASS(KilnGraphicsPresets);
	GDREGISTER_CLASS(KilnQuality);
	kiln_quality = memnew(KilnQuality);
	Engine::get_singleton()->add_singleton(Engine::Singleton("KilnQuality", kiln_quality));
	// The scene tree does not exist yet: the player's saved preset is applied once the main loop runs.
	callable_mp(kiln_quality, &KilnQuality::startup).call_deferred();
}

void uninitialize_kiln_module(ModuleInitializationLevel p_level) {
	if (p_level != MODULE_INITIALIZATION_LEVEL_SCENE || kiln_quality == nullptr) {
		return;
	}
	Engine::get_singleton()->remove_singleton("KilnQuality");
	memdelete(kiln_quality);
	kiln_quality = nullptr;
}
