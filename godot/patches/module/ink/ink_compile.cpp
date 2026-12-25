#include "ink_player.h"

#include <compiler.h>
#include <json.hpp>

#include <sstream>

namespace kiln_ink {

// Every named part of the story by its path: knots and stitches, and the choices ("c-0") and gathers ("g-0") that Ink
// names itself, in which the player can stand too. inkcpp leaves the number of an unnamed part out of the path.
// The named parts of a list are in the object at its end.
static void add_places(const nlohmann::json &p_list, const std::string &p_path, std::string &r_names) {
	if (!p_list.is_array() || p_list.empty()) {
		return;
	}
	for (size_t i = 0; i + 1 < p_list.size(); i++) {
		add_places(p_list[i], p_path, r_names);
	}
	if (!p_list.back().is_object()) {
		return;
	}
	for (const auto &item : p_list.back().items()) {
		if (item.value().is_array() && item.key() != "global decl") {
			r_names += p_path + item.key() + "\n";
			add_places(item.value(), p_path + item.key() + ".", r_names);
		}
	}
}

static void add_variables(const nlohmann::json &p_content, std::string &r_names) {
	const auto declared = p_content.back().find("global decl");
	if (declared == p_content.back().end()) {
		return;
	}
	for (const auto &step : *declared) {
		if (step.is_object() && step.contains("VAR=")) {
			r_names += step["VAR="].get<std::string>() + "\n";
		}
	}
}

bool compile(const std::string &p_json, std::string &r_story, std::string &r_error) {
	try {
		size_t start = p_json.compare(0, 3, "\xEF\xBB\xBF") == 0 ? 3 : 0;
		const nlohmann::json story = nlohmann::json::parse(p_json.substr(start));
		const auto &root = story.at("root");
		std::string variables, places;
		if (root.is_array() && !root.empty() && root.back().is_object()) {
			add_variables(root, variables);
			add_places(root, "", places);
		}
		std::stringstream out(std::ios::in | std::ios::out | std::ios::binary);
		ink::compiler::compilation_results results;
		std::istringstream in(p_json.substr(start));
		ink::compiler::run(in, out, &results);
		if (!results.errors.empty()) {
			r_error = results.errors.front();
			return false;
		}
		r_story = "KILNINK1" + variables + "\n" + places + "\n" + out.str();
		return true;
	} catch (const std::exception &e) {
		r_error = e.what();
		return false;
	}
}

} // namespace kiln_ink
