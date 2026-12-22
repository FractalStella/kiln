#pragma once

#include "core/core_globals.h"
#include "core/error/error_macros.h"
#include "core/object/class_db.h"
#include "core/object/object.h"
#include "core/object/script_language.h"
#include "core/variant/array.h"
#include "core/variant/dictionary.h"
#include "modules/gdscript/gdscript.h"
#include "modules/gdscript/gdscript_analyzer.h"
#include "modules/gdscript/gdscript_parser.h"
#include "modules/gdscript/gdscript_warning.h"

#ifdef TOOLS_ENABLED
#include "modules/gdscript/editor/gdscript_editor_language.h"
#endif

// Runs Godot's own GDScriptParser and GDScriptAnalyzer (the same check as Godot's script editor), in the editor host, games and the headless lint worker. The host script looks it up with ClassDB.class_exists, so a newer Kiln still starts with an older engine.
class KilnLint : public Object {
	GDCLASS(KilnLint, Object);

protected:
	struct SilenceErrors {
		bool previous;
		SilenceErrors() {
			previous = CoreGlobals::print_error_enabled;
			CoreGlobals::print_error_enabled = false;
		}
		~SilenceErrors() {
			CoreGlobals::print_error_enabled = previous;
		}
	};

	static void _bind_methods() {
		ClassDB::bind_method(D_METHOD("validate", "source", "path"), &KilnLint::validate);
		ClassDB::bind_method(D_METHOD("complete", "source", "path", "line", "column"), &KilnLint::complete);
		ClassDB::bind_method(D_METHOD("lookup", "source", "path", "line", "column", "symbol"), &KilnLint::lookup);
		ClassDB::bind_method(D_METHOD("hint", "source", "path", "line", "column"), &KilnLint::hint);
	}

	static String with_marker(const String &p_source, int p_line, int p_column) {
		int offset = 0;
		for (int line = 0; line < p_line; line++) {
			int next = p_source.find_char('\n', offset);
			if (next < 0) {
				offset = p_source.length();
				break;
			}
			offset = next + 1;
		}
		int line_end = p_source.find_char('\n', offset);
		if (line_end < 0) {
			line_end = p_source.length();
		}
		offset = MIN(offset + MAX(p_column, 0), line_end);
		return p_source.substr(0, offset) + String::chr(0xFFFF) + p_source.substr(offset);
	}

	static Dictionary error_entry(const String &p_kind, const String &p_path, const GDScriptParser::ParserError &p_error) {
		Dictionary entry;
		entry["kind"] = p_kind;
		entry["path"] = p_path;
		entry["line"] = p_error.start_line;
		entry["column"] = p_error.start_column;
		entry["end_line"] = p_error.end_line;
		entry["end_column"] = p_error.end_column;
		entry["message"] = p_error.message;
		return entry;
	}

public:
	Array validate(const String &p_source, const String &p_path) {
		SilenceErrors silence;
		Array result;
		GDScriptParser parser;
		GDScriptAnalyzer analyzer(&parser);
		Error err = parser.parse(p_source, p_path, false);
		if (err == OK) {
			err = analyzer.analyze();
		}
		for (const GDScriptParser::ParserError &error : parser.get_errors()) {
			result.push_back(error_entry("error", p_path, error));
		}
#ifdef DEBUG_ENABLED
		for (const GDScriptWarning &warning : parser.get_warnings()) {
			Dictionary entry;
			entry["kind"] = "warning";
			entry["line"] = warning.start_line;
			entry["column"] = warning.start_column;
			entry["end_line"] = warning.end_line;
			entry["end_column"] = warning.end_column;
			entry["code"] = warning.get_name();
			entry["message"] = warning.get_message();
			result.push_back(entry);
		}
#endif
		for (const KeyValue<String, Ref<GDScriptParserRef>> &dependency : parser.get_depended_parsers()) {
			if (dependency.value.is_null() || dependency.value->get_parser() == nullptr) {
				continue;
			}
			for (const GDScriptParser::ParserError &error : dependency.value->get_parser()->get_errors()) {
				result.push_back(error_entry("dependency_error", dependency.key, error));
			}
		}
		return result;
	}

#ifdef TOOLS_ENABLED
	// Since Godot 4.8, completion and lookup live in GDScriptEditorLanguage, which only editor builds have (it is
	// made at the editor init level, which Kiln's editor binary reaches without loading the editor).
	static Error editor_complete(const String &p_code, const String &p_path, Object *p_owner, List<EditorLanguage::CompletionOption> *r_options, bool &r_force, String &r_call_hint) {
		if (GDScriptEditorLanguage::get_singleton()) {
			return GDScriptEditorLanguage::get_singleton()->complete_code(p_code, p_path, p_owner, r_options, r_force, r_call_hint);
		}
		return ERR_UNAVAILABLE;
	}

	static Error editor_lookup(const String &p_code, const String &p_symbol, const String &p_path, Object *p_owner, EditorLanguage::LookupResult &r_result) {
		if (GDScriptEditorLanguage::get_singleton()) {
			return GDScriptEditorLanguage::get_singleton()->lookup_code(p_code, p_symbol, p_path, p_owner, r_result);
		}
		return ERR_UNAVAILABLE;
	}

	Dictionary complete(const String &p_source, const String &p_path, int p_line, int p_column) {
		SilenceErrors silence;
		Dictionary result;
		Array items;
		List<EditorLanguage::CompletionOption> options;
		bool force = false;
		String hint;
		Error err = editor_complete(with_marker(p_source, p_line, p_column), p_path, nullptr, &options, force, hint);
		for (const EditorLanguage::CompletionOption &option : options) {
			Dictionary entry;
			entry["display"] = option.display;
			entry["insert"] = option.insert_text;
			entry["kind"] = (int)option.kind;
			entry["location"] = option.location;
			if (option.default_value.get_type() != Variant::NIL) {
				entry["default"] = option.default_value.operator String();
			}
			items.push_back(entry);
		}
		result["ok"] = err == OK || !options.is_empty();
		result["items"] = items;
		result["force"] = force;
		result["hint"] = hint;
		return result;
	}

	String hint(const String &p_source, const String &p_path, int p_line, int p_column) {
		SilenceErrors silence;
		List<EditorLanguage::CompletionOption> options;
		bool force = false;
		String call_hint;
		editor_complete(with_marker(p_source, p_line, p_column), p_path, nullptr, &options, force, call_hint);
		return call_hint;
	}

	Dictionary lookup(const String &p_source, const String &p_path, int p_line, int p_column, const String &p_symbol) {
		SilenceErrors silence;
		Dictionary result;
		EditorLanguage::LookupResult found;
		Error err = editor_lookup(with_marker(p_source, p_line, p_column), p_symbol, p_path, nullptr, found);
		result["ok"] = err == OK;
		if (err == OK) {
			result["type"] = (int)found.type;
			result["class_name"] = found.class_name;
			result["class_member"] = found.class_member;
			result["description"] = found.description;
			result["doc_type"] = found.doc_type;
			result["enumeration"] = found.enumeration;
			result["value"] = found.value;
			result["path"] = found.script_path;
			result["location"] = found.location;
			result["is_deprecated"] = found.is_deprecated;
		}
		return result;
	}
#else
	// Export templates have no editor language (Godot 4.8): no completion, hints or lookup there.
	Dictionary complete(const String &p_source, const String &p_path, int p_line, int p_column) {
		Dictionary result;
		result["ok"] = false;
		result["items"] = Array();
		result["force"] = false;
		result["hint"] = String();
		return result;
	}

	String hint(const String &p_source, const String &p_path, int p_line, int p_column) {
		return String();
	}

	Dictionary lookup(const String &p_source, const String &p_path, int p_line, int p_column, const String &p_symbol) {
		Dictionary result;
		result["ok"] = false;
		return result;
	}
#endif
};

inline void kiln_register_lint() {
	ClassDB::register_class<KilnLint>();
}
