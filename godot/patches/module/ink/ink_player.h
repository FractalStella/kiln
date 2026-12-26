#pragma once

// Plays compiled Ink stories with inkcpp. No Godot here, so tools/ink_check.sh can test it on its own;
// kiln_ink.h is the class games see.

#include <cstdint>
#include <functional>
#include <map>
#include <memory>
#include <string>
#include <variant>
#include <vector>

namespace kiln_ink {

using Value = std::variant<bool, int32_t, float, std::string>;
using Variables = std::map<std::string, Value>;
using Function = std::function<Value(const std::vector<Value> &)>;

struct Line {
	std::string text;
	std::vector<std::string> tags;
};

// Where the player stood right after a choice or a jump, with the variables of that moment: going on from here in a
// changed story does nothing twice.
struct Checkpoint {
	std::string shot;
	std::string knot;
	Variables variables;
};

// `now` and `last.shot` are inkcpp's own snapshots. `now` only fits the very same story.
struct Save {
	uint64_t story = 0;
	uint32_t word_size = 0;
	std::string now;
	Checkpoint last;
	std::string error; // why there is no `now`
};

// How much of a save a story could take.
enum class Loaded {
	EXACT, // the same story: the very same place
	CHECKPOINT, // a changed story: right after the last choice, with what was visited
	KNOT, // the start of the knot of the last choice: the save comes from a build with another word size (web, desktop)
	VARIABLES, // the start of the story with the variables: the knot is gone
};

// Ink's own compiled JSON in the form inkcpp reads, with the names it only keeps as numbers.
struct Story {
	std::vector<std::string> variables;
	std::vector<std::string> places;
	std::string bytes;
};

// Throws where it can (see TRY_INK).
bool compile(const std::string &p_json, Story &r_story, std::string &r_error);

// Every call that can fail returns false or nothing and says why in `error`; the player then stands still.
class Player {
	struct Inner;
	std::unique_ptr<Inner> in;
	std::map<std::string, Function> functions;
	bool in_function = false; // the story waits for a bound function: it must not be moved or closed under it

	void bind_now(const std::string &p_name);
	bool begin(const std::string &p_json);
	void start_over();
	void bind_all();
	bool restore(const std::string &p_shot);
	bool movable();

public:
	std::string error;

	Player();
	~Player();

	// Takes the JSON that any Ink compiler writes.
	bool open(const std::string &p_json);
	// Every knot, and every stitch as knot.stitch.
	const std::vector<std::string> &knots() const;
	// Also before `open`, and kept for the next story. The function may read and set variables, not move the story.
	void bind(const std::string &p_name, Function p_function);

	bool jump(const std::string &p_knot);
	bool can_continue() const;
	// False too when only empty lines are left (a choice whose text is all in brackets leaves one).
	bool next(Line &r_line);
	std::vector<Line> choices() const;
	bool choose(size_t p_index);
	std::string current_knot() const;

	Variables variables() const;
	bool set_variable(const std::string &p_name, const Value &p_value);

	Save save() const;
	bool load(const Save &p_save, Loaded &r_loaded);
};

} // namespace kiln_ink
