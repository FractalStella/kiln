#include "kiln_ink.h"

#include "core/core_bind.h"
#include "core/object/class_db.h"

using kiln_ink::Value;

// Goes up when inkcpp is updated to a release with another snapshot format: older saves then go on from their knot.
static const int STATE_FORMAT = 1;

static std::string to_std(const String &p_text) {
	return std::string(p_text.utf8().get_data());
}

static String from_std(const std::string &p_text) {
	return String::utf8(p_text.data(), p_text.size());
}

static std::string to_std(const PackedByteArray &p_bytes) {
	return std::string((const char *)p_bytes.ptr(), p_bytes.size());
}

static PackedByteArray bytes_of(const std::string &p_bytes) {
	PackedByteArray out;
	out.resize(p_bytes.size());
	if (!p_bytes.empty()) {
		memcpy(out.ptrw(), p_bytes.data(), p_bytes.size());
	}
	return out;
}

static Variant to_variant(const Value &p_value) {
	if (const std::string *text = std::get_if<std::string>(&p_value)) {
		return from_std(*text);
	}
	if (const bool *yes = std::get_if<bool>(&p_value)) {
		return *yes;
	}
	if (const int32_t *number = std::get_if<int32_t>(&p_value)) {
		return *number;
	}
	return std::get<float>(p_value);
}

static Value from_variant(const Variant &p_value) {
	switch (p_value.get_type()) {
		case Variant::NIL:
			return (int32_t)0; // a function that returns nothing
		case Variant::BOOL:
			return (bool)p_value;
		case Variant::INT:
			return (int32_t)CLAMP((int64_t)p_value, (int64_t)INT32_MIN, (int64_t)INT32_MAX);
		case Variant::FLOAT:
			return (float)p_value;
		default:
			return to_std(p_value.stringify());
	}
}

static Dictionary to_dictionary(const kiln_ink::Variables &p_variables) {
	Dictionary out;
	for (const auto &v : p_variables) {
		out[from_std(v.first)] = to_variant(v.second);
	}
	return out;
}

static Dictionary to_dictionary(const kiln_ink::Line &p_line) {
	PackedStringArray tags;
	for (const std::string &tag : p_line.tags) {
		tags.push_back(from_std(tag));
	}
	Dictionary out;
	out["text"] = from_std(p_line.text);
	out["tags"] = tags;
	return out;
}

Error KilnInk::open(const PackedByteArray &p_story) {
	return player.open(to_std(p_story)) ? OK : ERR_INVALID_DATA;
}

String KilnInk::get_error() const {
	return from_std(player.error);
}

PackedStringArray KilnInk::get_knots() const {
	PackedStringArray out;
	for (const std::string &knot : player.knots()) {
		out.push_back(from_std(knot));
	}
	return out;
}

void KilnInk::bind_function(const String &p_name, const Callable &p_callable) {
	player.bind(to_std(p_name), [p_name, p_callable](const std::vector<Value> &p_args) -> Value {
		// The object the function belongs to may be gone by now.
		ERR_FAIL_COND_V_MSG(!p_callable.is_valid(), (int32_t)0, vformat("The Ink function \"%s\" is not there any more.", p_name));
		Array args;
		for (const Value &arg : p_args) {
			args.push_back(to_variant(arg));
		}
		return from_variant(p_callable.callv(args));
	});
}

bool KilnInk::jump(const String &p_knot) {
	return player.jump(to_std(p_knot));
}

String KilnInk::get_current_knot() const {
	return from_std(player.current_knot());
}

bool KilnInk::can_continue() const {
	return player.can_continue();
}

Dictionary KilnInk::next() {
	// A function the story calls may let go of the last reference to it.
	const Ref<KilnInk> keep(this);
	kiln_ink::Line line;
	return player.next(line) ? to_dictionary(line) : Dictionary();
}

TypedArray<Dictionary> KilnInk::get_choices() const {
	TypedArray<Dictionary> out;
	for (const kiln_ink::Line &choice : player.choices()) {
		out.push_back(to_dictionary(choice));
	}
	return out;
}

bool KilnInk::choose(int p_index) {
	return p_index >= 0 && player.choose(p_index);
}

Dictionary KilnInk::get_variables() const {
	return to_dictionary(player.variables());
}

Variant KilnInk::get_variable(const String &p_name) const {
	const kiln_ink::Variables all = player.variables();
	auto found = all.find(to_std(p_name));
	return found == all.end() ? Variant() : to_variant(found->second);
}

bool KilnInk::set_variable(const String &p_name, const Variant &p_value) {
	return player.set_variable(to_std(p_name), from_variant(p_value));
}

// One text, so it stays whole in any kind of save file: JSON would turn whole numbers into decimals.
String KilnInk::save_state() const {
	const kiln_ink::Save save = player.save();
	Dictionary out;
	out["format"] = STATE_FORMAT;
	out["story"] = (int64_t)save.story;
	out["word_size"] = save.word_size;
	out["now"] = bytes_of(save.now);
	out["shot"] = bytes_of(save.last.shot);
	out["knot"] = from_std(save.last.knot);
	out["variables"] = to_dictionary(save.last.variables);
	return CoreBind::Marshalls::get_singleton()->variant_to_base64(out);
}

KilnInk::Restored KilnInk::restore_state(const String &p_state) {
	const Variant read = p_state.is_empty() ? Variant() : CoreBind::Marshalls::get_singleton()->base64_to_variant(p_state);
	if (read.get_type() != Variant::DICTIONARY) {
		player.error = "This is not a saved story";
		return RESTORED_NOTHING;
	}
	const Dictionary state = read;
	kiln_ink::Save save;
	save.story = (uint64_t)(int64_t)state.get("story", 0);
	// 0 fits no build, so the snapshots of another format are left alone.
	save.word_size = (int)state.get("format", 0) == STATE_FORMAT ? (uint32_t)state.get("word_size", 0) : 0;
	save.now = to_std((PackedByteArray)state.get("now", PackedByteArray()));
	save.last.shot = to_std((PackedByteArray)state.get("shot", PackedByteArray()));
	save.last.knot = to_std((String)state.get("knot", ""));
	const Dictionary variables = state.get("variables", Dictionary());
	for (const KeyValue<Variant, Variant> &v : variables) {
		save.last.variables[to_std((String)v.key)] = from_variant(v.value);
	}
	kiln_ink::Loaded how;
	if (!player.load(save, how)) {
		return RESTORED_NOTHING;
	}
	switch (how) {
		case kiln_ink::Loaded::EXACT:
			return RESTORED_EXACT;
		case kiln_ink::Loaded::CHECKPOINT:
			return RESTORED_CHECKPOINT;
		case kiln_ink::Loaded::KNOT:
			return RESTORED_KNOT;
		case kiln_ink::Loaded::VARIABLES:
			return RESTORED_VARIABLES;
	}
	return RESTORED_NOTHING;
}

#ifdef TOOLS_ENABLED
PackedByteArray KilnInk::compile(const String &p_json) {
	std::string story, error;
	ERR_FAIL_COND_V_MSG(!kiln_ink::compile(to_std(p_json), story, error), PackedByteArray(), "This Ink story cannot be prepared for the game: " + from_std(error));
	return bytes_of(story);
}
#endif

void KilnInk::_bind_methods() {
	ClassDB::bind_method(D_METHOD("open", "story"), &KilnInk::open);
	ClassDB::bind_method(D_METHOD("get_error"), &KilnInk::get_error);
	ClassDB::bind_method(D_METHOD("get_knots"), &KilnInk::get_knots);
	ClassDB::bind_method(D_METHOD("bind_function", "name", "callable"), &KilnInk::bind_function);
	ClassDB::bind_method(D_METHOD("jump", "knot"), &KilnInk::jump);
	ClassDB::bind_method(D_METHOD("get_current_knot"), &KilnInk::get_current_knot);
	ClassDB::bind_method(D_METHOD("can_continue"), &KilnInk::can_continue);
	ClassDB::bind_method(D_METHOD("next"), &KilnInk::next);
	ClassDB::bind_method(D_METHOD("get_choices"), &KilnInk::get_choices);
	ClassDB::bind_method(D_METHOD("choose", "index"), &KilnInk::choose);
	ClassDB::bind_method(D_METHOD("get_variables"), &KilnInk::get_variables);
	ClassDB::bind_method(D_METHOD("get_variable", "name"), &KilnInk::get_variable);
	ClassDB::bind_method(D_METHOD("set_variable", "name", "value"), &KilnInk::set_variable);
	ClassDB::bind_method(D_METHOD("save_state"), &KilnInk::save_state);
	ClassDB::bind_method(D_METHOD("restore_state", "state"), &KilnInk::restore_state);
#ifdef TOOLS_ENABLED
	ClassDB::bind_static_method("KilnInk", D_METHOD("compile", "json"), &KilnInk::compile);
#endif
	BIND_ENUM_CONSTANT(RESTORED_NOTHING);
	BIND_ENUM_CONSTANT(RESTORED_EXACT);
	BIND_ENUM_CONSTANT(RESTORED_CHECKPOINT);
	BIND_ENUM_CONSTANT(RESTORED_KNOT);
	BIND_ENUM_CONSTANT(RESTORED_VARIABLES);
}
