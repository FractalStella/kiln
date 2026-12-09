#pragma once

#include "core/io/resource.h"
#include "core/object/object.h"
#include "core/variant/typed_array.h"

class Environment;
class Node;

// The graphics quality presets of a game (Low, Medium, High...): each maps setting names
// (project setting paths such as "rendering/anti_aliasing/quality/msaa_3d", and "kiln/env/<effect>")
// to values. Kiln's Forge writes it as res://kiln/graphics.tres; it can also be edited in the inspector.
class KilnGraphicsPresets : public Resource {
	GDCLASS(KilnGraphicsPresets, Resource);

	Dictionary presets;
	PackedStringArray order;

protected:
	static void _bind_methods();

public:
	void set_presets(const Dictionary &p_presets) { presets = p_presets; }
	Dictionary get_presets() const { return presets; }
	void set_order(const PackedStringArray &p_order) { order = p_order; }
	PackedStringArray get_order() const { return order; }
};

// Lets players pick a graphics preset in the running game and remembers the choice
// (user://kiln_graphics.cfg). Built into Kiln's engine, so every game has it without a package.
class KilnQuality : public Object {
	GDCLASS(KilnQuality, Object);

	Ref<KilnGraphicsPresets> book;
	Dictionary environment_switches;

	void apply_settings(const Dictionary &p_settings);
	void on_scene_changed();

protected:
	static void _bind_methods();

public:
	static constexpr const char *SETTING_PATH = "kiln/graphics/presets";
	static constexpr const char *CHOICE_FILE = "user://kiln_graphics.cfg";

	void startup();
	void reload();
	PackedStringArray names() const;
	String current() const;
	bool apply(const String &p_preset, bool p_remember = true);
	int apply_environment(Node *p_root = nullptr);
};
