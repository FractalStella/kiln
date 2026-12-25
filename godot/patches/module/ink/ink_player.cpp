#include "ink_player.h"

#include <choice.h>
#include <globals.h>
#include <list.h>
#include <runner.h>
#include <snapshot.h>
#include <story.h>

#include <algorithm>

namespace kiln_ink {

namespace rt = ink::runtime;

// A compiled story: this mark, the names inkcpp only keeps as numbers (variables, then places), then inkcpp's own data.
static const char MARK[] = "KILNINK1";
static const size_t MARK_SIZE = sizeof(MARK) - 1;

static uint64_t hash_of(const std::string &p_bytes) {
	uint64_t h = 14695981039346656037ull;
	for (unsigned char c : p_bytes) {
		h = (h ^ c) * 1099511628211ull;
	}
	return h;
}

static bool read_names(const std::string &p_bytes, size_t &r_at, std::vector<std::string> &r_names) {
	while (true) {
		size_t end = p_bytes.find('\n', r_at);
		if (end == std::string::npos) {
			return false;
		}
		if (end == r_at) {
			r_at = end + 1;
			return true;
		}
		r_names.push_back(p_bytes.substr(r_at, end - r_at));
		r_at = end + 1;
	}
}

// "gate.pay.0.c-1" is in "gate.pay": a number, and a name with a dash, is Ink's own.
static std::string knot_of(const std::string &p_place) {
	size_t from = 0;
	while (from < p_place.size()) {
		size_t end = std::min(p_place.find('.', from), p_place.size());
		std::string part = p_place.substr(from, end - from);
		if (part.find('-') != std::string::npos || part.find_first_not_of("0123456789") == std::string::npos) {
			return p_place.substr(0, from == 0 ? 0 : from - 1);
		}
		from = end + 1;
	}
	return p_place;
}

static Value from_ink(const rt::value &p_value) {
	using Type = rt::value::Type;
	switch (p_value.type) {
		case Type::Bool:
			return p_value.get<Type::Bool>();
		case Type::Uint32:
			return (int32_t)p_value.get<Type::Uint32>();
		case Type::Int32:
			return p_value.get<Type::Int32>();
		case Type::Float:
			return p_value.get<Type::Float>();
		case Type::String:
			return std::string(p_value.get<Type::String>());
		case Type::List: {
			std::string text;
			for (const auto &flag : *p_value.get<Type::List>()) {
				text += (text.empty() ? "" : ", ") + std::string(flag.flag_name);
			}
			return text;
		}
	}
	return 0;
}

// The value borrows the text: `p_value` has to outlive it.
static rt::value to_ink(const Value &p_value) {
	return std::visit([](const auto &v) -> rt::value {
		if constexpr (std::is_same_v<std::decay_t<decltype(v)>, std::string>) {
			return rt::value(v.c_str());
		} else {
			return rt::value(v);
		}
	},
			p_value);
}

static std::string trimmed(const char *p_text) {
	std::string s = p_text ? p_text : "";
	size_t a = s.find_first_not_of(" \t\r\n");
	return a == std::string::npos ? "" : s.substr(a, s.find_last_not_of(" \t\r\n") - a + 1);
}

// A number in the type the variable has: a game may give 5 to a decimal, or 5.0 to a whole number.
static Value fitted(const Value &p_value, rt::value::Type p_type) {
	return std::visit([&](const auto &v) -> Value {
		if constexpr (!std::is_same_v<std::decay_t<decltype(v)>, std::string>) {
			switch (p_type) {
				case rt::value::Type::Bool:
					return v != 0;
				case rt::value::Type::Int32:
					return (int32_t)v;
				case rt::value::Type::Float:
					return (float)v;
				default:
					break;
			}
		}
		return v;
	},
			p_value);
}

struct Player::Inner {
	std::string bytes; // inkcpp reads the story from here for as long as it plays
	uint64_t hash = 0;
	std::unique_ptr<rt::story> story;
	rt::globals globals;
	rt::runner runner;
	std::vector<std::string> variables;
	std::vector<std::string> knots;
	std::map<ink::hash_t, std::string> knot_at; // the knot or stitch that holds a place
	Value answer; // keeps a function's text alive until inkcpp has copied it
	Checkpoint last;

	std::string knot() const {
		auto found = knot_at.find(runner->get_current_knot());
		return found == knot_at.end() ? "" : found->second;
	}

	Variables values() const {
		Variables out;
		for (const std::string &name : variables) {
			auto value = globals->get<rt::value>(name.c_str());
			if (value.has_value()) {
				out[name] = from_ink(value.value());
			}
		}
		return out;
	}

	// Inside a tunnel or a thread a snapshot only fits the same story: the checkpoint before it stays.
	void remember(const std::string &p_knot) {
		std::unique_ptr<rt::snapshot> shot(runner->create_snapshot());
		if (shot->can_be_migrated()) {
			last = { std::string((const char *)shot->get_data(), shot->get_data_len()), p_knot, values() };
		}
	}
};

// inkcpp reports a story it cannot play by throwing; where the engine is built without exceptions (web) it ends the
// program instead, so a story is checked in the editor before it gets there.
#ifdef INKCPP_NO_EXCEPTIONS
#define TRY_INK(m_code) m_code
#else
#define TRY_INK(m_code)                \
	try {                              \
		m_code                         \
	} catch (const std::exception &e) { \
		error = e.what();              \
		return false;                  \
	}
#endif

Player::Player() = default;
Player::~Player() = default;

void Player::bind_now(const std::string &p_name) {
	in->runner->bind(p_name.c_str(), [this, function = functions[p_name]](size_t p_count, const rt::value *p_args) -> rt::value {
		std::vector<Value> args;
		// inkcpp hands them over last one first.
		for (size_t i = p_count; i-- > 0;) {
			args.push_back(from_ink(p_args[i]));
		}
		in_function = true;
		in->answer = function(args);
		in_function = false;
		return to_ink(in->answer);
	});
}

void Player::bind_all() {
	for (const auto &f : functions) {
		bind_now(f.first);
	}
}

void Player::start_over() {
	in->globals = in->story->new_globals();
	in->runner = in->story->new_runner(in->globals);
	bind_all();
}

bool Player::movable() {
	if (in_function) {
		error = "A function of the story cannot move, open or load the story that called it";
	}
	return in && !in_function;
}

// Plays from a snapshot. False when this story has no such place any more: inkcpp then gives nothing back.
bool Player::restore(const std::string &p_shot) {
	std::unique_ptr<rt::snapshot> shot(rt::snapshot::from_binary((const unsigned char *)p_shot.data(), p_shot.size(), false));
	rt::globals globals = in->story->new_globals_from_snapshot(*shot);
	rt::runner runner = globals ? in->story->new_runner_from_snapshot(*shot, globals) : rt::runner();
	if (!runner) {
		return false;
	}
	in->globals = globals;
	in->runner = runner;
	bind_all();
	return true;
}

bool Player::open(const std::string &p_story) {
	if (in_function) {
		return movable();
	}
	in.reset();
	auto made = std::make_unique<Inner>();
	size_t at = MARK_SIZE;
	std::vector<std::string> places;
	if (p_story.compare(0, MARK_SIZE, MARK) != 0 || !read_names(p_story, at, made->variables) || !read_names(p_story, at, places)) {
		error = "This is not a story compiled by Kiln";
		return false;
	}
	for (const std::string &place : places) {
		std::string knot = knot_of(place);
		if (knot == place) {
			made->knots.push_back(knot);
		}
		made->knot_at[ink::hash_string(place.c_str())] = knot;
	}
	made->hash = hash_of(p_story);
	made->bytes = p_story.substr(at);
	in = std::move(made);
	if (!begin()) {
		in.reset();
	}
	return in != nullptr;
}

bool Player::begin() {
	TRY_INK({
		in->story.reset(rt::story::from_binary((const unsigned char *)in->bytes.data(), in->bytes.size(), false));
		start_over();
	})
	return true;
}

const std::vector<std::string> &Player::knots() const {
	static const std::vector<std::string> none;
	return in ? in->knots : none;
}

void Player::bind(const std::string &p_name, Function p_function) {
	functions[p_name] = p_function;
	if (in) {
		bind_now(p_name);
	}
}

bool Player::jump(const std::string &p_knot) {
	if (!movable()) {
		return false;
	}
	TRY_INK({
		if (!in->runner->move_to(ink::hash_string(p_knot.c_str()))) {
			error = "The story has no knot named " + p_knot;
			return false;
		}
		in->remember(p_knot);
	})
	return true;
}

bool Player::can_continue() const {
	return in && in->runner->can_continue();
}

bool Player::next(Line &r_line) {
	if (!movable()) {
		return false;
	}
	TRY_INK({
		while (can_continue()) {
			r_line.text = trimmed(in->runner->getline().c_str());
			r_line.tags.clear();
			for (size_t i = 0; i < in->runner->num_tags(); i++) {
				r_line.tags.push_back(trimmed(in->runner->get_tag(i)));
			}
			if (!r_line.text.empty() || !r_line.tags.empty()) {
				return true;
			}
		}
	})
	return false;
}

std::vector<Line> Player::choices() const {
	std::vector<Line> out;
	if (!in || in->runner->can_continue()) {
		return out;
	}
	for (const rt::choice &c : *in->runner) {
		Line line{ trimmed(c.text()), {} };
		for (size_t i = 0; i < c.num_tags(); i++) {
			line.tags.push_back(trimmed(c.get_tag(i)));
		}
		out.push_back(line);
	}
	return out;
}

bool Player::choose(size_t p_index) {
	if (!movable() || p_index >= choices().size()) {
		return false;
	}
	TRY_INK({
		in->runner->choose(p_index);
		in->remember(in->knot());
	})
	return true;
}

std::string Player::current_knot() const {
	return in ? in->knot() : "";
}

Variables Player::variables() const {
	return in ? in->values() : Variables();
}

bool Player::set_variable(const std::string &p_name, const Value &p_value) {
	if (!in) {
		return false;
	}
	auto now = in->globals->get<rt::value>(p_name.c_str());
	// A list goes out as text; writing text over it would break it.
	if (!now.has_value() || now.value().type == rt::value::Type::List) {
		error = "The story has no variable named " + p_name + " that can be set";
		return false;
	}
	const Value value = fitted(p_value, now.value().type);
	TRY_INK({
		if (!in->globals->set<rt::value>(p_name.c_str(), to_ink(value))) {
			error = "The variable " + p_name + " holds another type of value";
			return false;
		}
	})
	return true;
}

Save Player::save() const {
	Save out;
	if (in) {
		std::unique_ptr<rt::snapshot> shot(in->runner->create_snapshot());
		out.story = in->hash;
		out.word_size = sizeof(size_t);
		out.now = std::string((const char *)shot->get_data(), shot->get_data_len());
		out.last = in->last;
	}
	return out;
}

bool Player::load(const Save &p_save, Loaded &r_loaded) {
	if (!movable()) {
		return false;
	}
	bool same_build = p_save.word_size == sizeof(size_t);
	TRY_INK({
		if (same_build && p_save.story == in->hash && !p_save.now.empty() && restore(p_save.now)) {
			in->last = p_save.last;
			r_loaded = Loaded::EXACT;
			return true;
		}
		// A changed story. Its own start values first: inkcpp gives a variable that is new to the save no proper value.
		start_over();
		in->last = Checkpoint();
		Variables wanted = in->values();
		const Checkpoint &last = p_save.last;
		for (const auto &v : last.variables) {
			auto has = wanted.find(v.first);
			if (has != wanted.end() && has->second.index() == v.second.index()) {
				has->second = v.second;
			}
		}
		bool known = std::find(in->knots.begin(), in->knots.end(), last.knot) != in->knots.end();
		if (known && same_build && !last.shot.empty() && restore(last.shot)) {
			r_loaded = Loaded::CHECKPOINT;
		} else if (known && jump(last.knot)) {
			r_loaded = Loaded::KNOT;
		} else {
			r_loaded = Loaded::VARIABLES;
		}
		for (const auto &v : wanted) {
			set_variable(v.first, v.second);
		}
		in->remember(r_loaded == Loaded::VARIABLES ? "" : last.knot);
	})
	return true;
}

} // namespace kiln_ink
