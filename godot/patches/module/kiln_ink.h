#pragma once

#include "ink/ink_player.h"

#include "core/object/ref_counted.h"
#include "core/variant/typed_array.h"

// Plays an Ink story in a game: var ink := KilnInk.new(); ink.open(story); while ink.can_continue(): ink.next().
// A thin cover over kiln_ink::Player, for GDScript, C# and every export.
class KilnInk : public RefCounted {
	GDCLASS(KilnInk, RefCounted);

	kiln_ink::Player player;

protected:
	static void _bind_methods();

public:
	// What a save could bring back; see kiln_ink::Loaded.
	enum Restored {
		RESTORED_NOTHING,
		RESTORED_EXACT,
		RESTORED_CHECKPOINT,
		RESTORED_KNOT,
		RESTORED_VARIABLES,
	};

	Error open(const PackedByteArray &p_story);
	String get_error() const;
	PackedStringArray get_knots() const;
	void bind_function(const String &p_name, const Callable &p_callable);

	bool jump(const String &p_knot);
	String get_current_knot() const;
	bool can_continue() const;
	Dictionary next();
	TypedArray<Dictionary> get_choices() const;
	bool choose(int p_index);

	Dictionary get_variables() const;
	Variant get_variable(const String &p_name) const;
	bool set_variable(const String &p_name, const Variant &p_value);

	String save_state() const;
	Restored restore_state(const String &p_state);

#ifdef TOOLS_ENABLED
	// Ink's compiled JSON to the bytes `open` takes; empty when it cannot, with the reason in the log.
	static PackedByteArray compile(const String &p_json);
#endif
};

VARIANT_ENUM_CAST(KilnInk::Restored);
