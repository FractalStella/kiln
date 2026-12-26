// Checks kiln_ink::Player without Godot. Not in tests/unit, which is Rust: tools/ink_check.sh builds and runs it with
// the compiled JSON of gate, gate_changed, gate_renamed, gate_fewer, gate_inline, circles, empty_text, parts and parts_changed.
#include "ink_player.h"

#include <cstdio>
#include <fstream>
#include <iterator>

using namespace kiln_ink;

static int failed = 0;
#define CHECK(m_what)                                          \
	if (!(m_what)) {                                           \
		printf("line %d failed: %s\n", __LINE__, #m_what); \
		failed++;                                              \
	}

static std::string story(const char *p_path) {
	std::ifstream file(p_path, std::ios::binary);
	return std::string((std::istreambuf_iterator<char>(file)), {});
}

static std::vector<std::string> read(Player &p) {
	std::vector<std::string> out;
	Line line;
	while (p.next(line)) {
		if (!line.text.empty()) {
			out.push_back(line.text);
		}
	}
	return out;
}

// Plays to the end, always with another choice, and saves at every line and every choice: each save has to go on there.
static int saves_everywhere(const std::string &p_story, int p_first) {
	Player p;
	CHECK(p.open(p_story));
	int saves = 0;
	Line line;
	for (int step = 0; step < 60; step++) {
		const bool said = p.next(line);
		const auto choices = p.choices();
		Player again;
		Loaded how;
		const Save save = p.save();
		CHECK(save.error.empty() && again.open(p_story) && again.load(save, how) && how == Loaded::EXACT);
		CHECK(again.current_knot() == p.current_knot() && again.variables() == p.variables());
		CHECK(again.can_continue() == p.can_continue() && again.choices().size() == choices.size());
		saves++;
		if (said) {
			// The random texts too: the save holds the state of the dice.
			Player other;
			Line next, same;
			CHECK(other.open(p_story) && other.load(save, how) && again.next(next) == other.next(same) && next.text == same.text);
		} else if (choices.empty()) {
			break;
		} else {
			CHECK(p.choose((p_first + step) % choices.size()));
		}
	}
	CHECK(p.error.empty());
	return saves;
}

int main(int argc, char **argv) {
	if (argc != 10) {
		return 2;
	}
	std::string gate = story(argv[1]), changed = story(argv[2]), renamed = story(argv[3]);
	std::string given;
	auto bind = [&](Player &p) {
		p.bind("give_item", [&](const std::vector<Value> &a) -> Value {
			given = std::get<std::string>(a.at(0)) + std::to_string(std::get<int32_t>(a.at(1)));
			return std::string("a ") + given;
		});
	};
	Player p;
	CHECK(!p.open("nonsense") && !p.error.empty());
	CHECK(p.open(gate));
	bind(p);
	CHECK((p.knots() == std::vector<std::string>{ "gate", "gate.ask", "gate.pay", "give_item", "inside", "title" }));
	CHECK(p.variables().size() == 4);
	Line line;
	CHECK(p.next(line) && line.text == "The gate is shut.");
	CHECK((line.tags == std::vector<std::string>{ "speaker:guard", "expression:neutral" }));
	read(p);
	CHECK(p.choices().size() == 2 && p.choices()[1].text == "Pay");
	CHECK(p.choices()[1].tags.size() == 1 && p.choices()[1].tags[0] == "sure");
	CHECK(!p.choose(7));
	CHECK(p.choose(0));
	auto lines = read(p);
	CHECK(lines.size() == 2 && lines[0] == "\"Hello, Mira.\"");
	CHECK(p.choices().size() == 1); // asked once
	CHECK(p.set_variable("name", std::string("Ana")) && std::get<std::string>(p.variables()["name"]) == "Ana");
	CHECK(!p.set_variable("gold", std::string("much")) && !p.set_variable("nothing", 1));
	CHECK(p.set_variable("gold", 9.0f) && std::get<int32_t>(p.variables()["gold"]) == 9);

	Save at_choice = p.save();
	CHECK(at_choice.last.knot == "gate" && !at_choice.last.shot.empty());
	Loaded how;
	for (int again = 0; again < 2; again++) {
		Player same;
		CHECK(same.open(gate));
		bind(same);
		CHECK(same.load(at_choice, how) && how == Loaded::EXACT);
		CHECK(same.choices().size() == 1 && same.choose(0));
		lines = read(same);
		CHECK(lines.size() == 3 && lines[0] == "You pay. Gold left: 6." && lines[1] == "Given: a pass2.");
		CHECK(given == "pass2");
	}

	Player next;
	// `gold` and `name` were set after the last choice: the story goes on from that choice, as things were then.
	CHECK(next.open(changed) && next.load(at_choice, how) && how == Loaded::CHECKPOINT);
	lines = read(next);
	CHECK(lines.size() == 2 && lines[0] == "\"Hello, Mira.\"" && lines[1] == "The new gate is shut, calm, 5 gold, Mira.");
	CHECK(next.choices().size() == 1); // still asked once
	CHECK(std::get<int32_t>(next.variables()["stars"]) == 3 && std::get<bool>(next.variables()["met"]));
	// Saved again and changed back.
	Save twice = next.save();
	Player back;
	CHECK(back.open(gate) && back.load(twice, how) && how == Loaded::CHECKPOINT);
	CHECK(read(back).size() == 2 && back.choices().size() == 1);

	Player gone;
	CHECK(gone.open(renamed) && gone.load(at_choice, how) && how == Loaded::VARIABLES);
	lines = read(gone);
	CHECK(lines.size() == 1 && lines[0] == "The new gate is shut, calm, 5 gold, Mira.");

	// Saved between two lines.
	Player mid;
	CHECK(mid.open(gate));
	read(mid);
	CHECK(mid.choose(1) && mid.next(line));
	Save between = mid.save();
	Player mid_same, mid_changed;
	CHECK(mid_same.open(gate) && mid_same.load(between, how) && how == Loaded::EXACT && read(mid_same).size() == 2);
	CHECK(mid_changed.open(changed) && mid_changed.load(between, how) && how == Loaded::CHECKPOINT);
	lines = read(mid_changed);
	CHECK(lines.size() == 3 && lines[0] == "You pay. Gold left: 2."); // paid once

	// Before any choice, and from a build with another word size.
	Player early, late;
	CHECK(early.open(gate));
	Save start = early.save();
	CHECK(late.open(changed) && late.load(start, how));
	read(late);
	at_choice.word_size = 4;
	Player web;
	CHECK(web.open(gate) && web.load(at_choice, how) && how == Loaded::KNOT);
	CHECK(read(web).size() == 1);

	CHECK(web.jump("inside") && read(web).at(0) == "You stand inside." && !web.jump("nowhere"));
	CHECK(web.choose(1));
	read(web);
	CHECK(!web.can_continue() && web.choices().empty());
	// The choice taken is gone from its knot: that knot starts again.
	Player three, fewer;
	auto moves = [&](Player &on) {
		on.bind("title", [&](const std::vector<Value> &) -> Value {
			Loaded any;
			Line none;
			CHECK(!on.next(none) && !on.jump("gate") && !on.open(gate) && !on.load(start, any) && !on.choose(0));
			CHECK(on.set_variable("gold", 7));
			return std::string("Ana");
		});
	};
	moves(three); // before the story is opened
	CHECK(three.open(story(argv[5])) && read(three).size() == 1 && three.choose(2));
	Save third = three.save();
	lines = read(three);
	CHECK(lines.size() == 2 && lines[1] == "Ana goes on." && std::get<int32_t>(three.variables()["gold"]) == 7);
	CHECK(fewer.open(story(argv[4])) && fewer.load(third, how) && how == Loaded::KNOT);
	moves(fewer);
	CHECK(fewer.load(third, how) && how == Loaded::KNOT);
	lines = read(fewer);
	CHECK(lines.size() == 1 && lines[0] == "One way left, 5 gold.");

	Player circles;
	CHECK(circles.open(story(argv[6])));
	while (circles.next(line)) {
	}
	CHECK(circles.error.find("circles") != std::string::npos);

	// An empty text stays empty, also after a save.
	Player empty, empty_again;
	std::string asked;
	auto pictures = [&](Player &on) {
		on.bind("picture", [&](const std::vector<Value> &a) -> Value {
			asked += "[" + std::get<std::string>(a.at(0)) + "|" + std::get<std::string>(a.at(1)) + "]";
			return std::string();
		});
	};
	pictures(empty);
	CHECK(empty.open(story(argv[7])) && std::get<std::string>(empty.variables()["nickname"]).empty());
	lines = read(empty);
	CHECK(asked == "[forge|]");
	CHECK((lines == std::vector<std::string>{ "No nickname.", "Then nothing." }));
	asked.clear();
	Save saved_empty = empty.save();
	pictures(empty_again);
	CHECK(empty_again.open(story(argv[7])) && empty_again.load(saved_empty, how) && how == Loaded::EXACT);
	CHECK(empty_again.choose(0));
	read(empty_again);
	CHECK(asked == "[|warm]");

	const std::string parts = story(argv[8]);
	int saves = 0;
	for (int first = 0; first < 4; first++) {
		saves += saves_everywhere(parts, first);
	}
	CHECK(saves > 30);
	Player began, changed_parts;
	CHECK(began.open(parts) && began.jump("hub") && changed_parts.open(story(argv[9])));
	CHECK(changed_parts.load(began.save(), how) && how == Loaded::CHECKPOINT);
	CHECK(changed_parts.next(line) && line.text == "Now with lamp, key.");
	Player listed;
	CHECK(listed.open(parts) && std::get<std::string>(listed.variables()["bag"]) == "lamp, key");
	// A tunnel has nowhere to go back to when a game starts there.
	CHECK(listed.jump("dream") && listed.next(line) && !listed.next(line) && listed.choose(0));
	CHECK(!listed.next(line) && listed.error.find("nothing to go back to") != std::string::npos);

	printf(failed ? "%d failed\n" : "all passed\n", failed);
	return failed != 0;
}
