//! The text without a screen: what each typing key does with one caret, several carets and a selection.
mod common;

use common::{Rng, carets, shown, text};
use kiln_code::language::{self, Language};
use kiln_code::letters::Place;
use kiln_code::moves::Move;
use kiln_code::text::{Caret, Edit, Text};
use kiln_code::typing::Habits;
use std::path::Path;

fn of(name: &str) -> &'static Language {
    language::of(Path::new(name))
}
/// Does something to a text that is written with its carets, and gives what comes out, written the same way.
fn after(name: &str, before: &str, act: impl Fn(&mut Text)) -> String {
    let mut text = text(name, before);
    act(&mut text);
    let done = shown(&text);
    let undone = |text: &mut Text| while text.undo() {};
    undone(&mut text);
    assert_eq!(shown(&text), before, "undo puts back the text and its carets");
    while text.redo() {}
    assert_eq!(shown(&text), done, "redo does it again");
    done
}
const HABITS: Habits = Habits { tab: 4, indents: true };

#[test]
fn letters_go_to_every_caret_and_replace_what_is_selected() {
    assert_eq!(after("a.rs", "a| b| c|", |t| t.type_text("x")), "ax| bx| cx|");
    assert_eq!(after("a.rs", "[one two\n|three", |t| t.type_text("é")), "é|three");
    assert_eq!(after("a.rs", "[aa| [bb|\n[cc|", |t| t.type_text("xyz")), "xyz| xyz|\nxyz|");
}

#[test]
fn brackets_and_quotes_close_step_over_and_go_together() {
    assert_eq!(after("a.rs", "f|", |t| t.type_text("(")), "f(|)");
    let mut over = text("a.rs", "f(|)");
    over.type_text(")");
    assert_eq!(shown(&over), "f()|");
    assert_eq!(after("a.rs", "f| g|", |t| t.type_text("(")), "f(|) g(|)");
    assert_eq!(after("a.rs", "f|x", |t| t.type_text("(")), "f(|x");
    assert_eq!(after("a.rs", "don|", |t| t.type_text("'")), "don'|");
    assert_eq!(after("a.txt", "f|", |t| t.type_text("(")), "f(|");
    assert_eq!(after("a.rs", "f(|)", |t| t.delete(Move::Left)), "f|");
    assert_eq!(after("a.txt", "f(|)", |t| t.delete(Move::Left)), "f|)");
}

#[test]
fn enter_keeps_the_indent_and_opens_blocks() {
    assert_eq!(after("a.rs", "    a|b", |t| t.enter(&HABITS)), "    a\n    |b");
    assert_eq!(after("a.rs", "  if x {|}", |t| t.enter(&HABITS)), "  if x {\n      |\n  }");
    assert_eq!(after("a.gd", "\tif x:|", |t| t.enter(&HABITS)), "\tif x:\n\t\t|");
    assert_eq!(after("a.py", "if x:|", |t| t.enter(&HABITS)), "if x:\n    |");
    assert_eq!(after("a.rs", "a {|\nb {|", |t| t.enter(&HABITS)), "a {\n    |\nb {\n    |");
    assert_eq!(after("a.rs", "  a {|", |t| t.enter(&Habits { indents: false, ..HABITS })), "  a {\n|");
}

#[test]
fn tab_indents_and_shift_tab_takes_as_many_spaces_as_a_tab_is_wide() {
    let two = Habits { tab: 2, indents: true };
    assert_eq!(after("a.rs", "a|", |t| t.tab(&two)), "a  |");
    assert_eq!(after("a.gd", "|a", |t| t.tab(&two)), "\t|a");
    assert_eq!(after("a.yaml", "|a", |t| t.tab(&two)), "  |a");
    assert_eq!(after("a.rs", "[a\n\nb|", |t| t.tab(&two)), "[  a\n\n  b|");
    assert_eq!(after("a.rs", "      a|", |t| t.untab(&two)), "    a|");
    assert_eq!(after("a.rs", "      a|", |t| t.untab(&HABITS)), "  a|");
    assert_eq!(after("a.rs", "[\ta\n b|", |t| t.untab(&HABITS)), "[a\nb|");
}

#[test]
fn whole_letters_are_passed_and_deleted() {
    for letter in ["é", "e\u{301}", "👩‍👩‍👧", "漢", "🇫🇷", "👍🏽"] {
        let line = format!("a{letter}|b");
        assert_eq!(after("a.txt", &line, |t| t.delete(Move::Left)), "a|b", "{letter}");
        assert_eq!(after("a.txt", &format!("a|{letter}b"), |t| t.delete(Move::Right)), "a|b", "{letter}");
        let mut t = text("a.txt", &line);
        t.go(Move::Left, false);
        assert_eq!(shown(&t), format!("a|{letter}b"));
        t.go(Move::Right, true);
        assert_eq!(shown(&t), format!("a[{letter}|b"));
    }
}

#[test]
fn moves_go_by_letters_words_and_lines() {
    let go = |before: &str, to, extend| {
        let mut t = text("a.rs", before);
        t.go(to, extend);
        shown(&t)
    };
    assert_eq!(go("a\n|b", Move::Left, false), "a|\nb");
    assert_eq!(go("a|\nb", Move::Right, false), "a\n|b");
    assert_eq!(go("one [two| x", Move::Left, false), "one |two x");
    assert_eq!(go("one [two| x", Move::Right, false), "one two| x");
    assert_eq!(go("foo_bar  +=| x", Move::WordLeft, false), "foo_bar  |+= x");
    assert_eq!(go("|foo_bar += x", Move::WordRight, true), "[foo_bar| += x");
    assert_eq!(go("  ab|c", Move::Home, false), "  |abc");
    assert_eq!(go("  |abc", Move::Home, false), "|  abc");
    assert_eq!(go("a|b\nc|d", Move::End, false), "ab|\ncd|");
    assert_eq!(go("a|b\ncd", Move::Bottom, true), "a[b\ncd|");
    assert_eq!(go("a|b\nc|d", Move::Top, false), "|ab\ncd", "carets at one place become one");
}

#[test]
fn deleting_words_at_two_carets_in_one_word_deletes_it_once() {
    assert_eq!(after("a.rs", "x one|two|", |t| t.delete(Move::WordLeft)), "x |");
}

#[test]
fn lines_are_commented_copied_moved_and_deleted() {
    assert_eq!(after("a.rs", "[  a\n\n  b|", |t| t.toggle_comment()), "[  // a\n\n  // b|");
    assert_eq!(after("a.rs", "  // a|\n  b", |t| t.toggle_comment()), "  a|\n  b");
    assert_eq!(after("a.sql", "a|", |t| t.toggle_comment()), "-- a|");
    assert_eq!(after("a.txt", "a|", |t| t.toggle_comment()), "# a|");
    assert_eq!(text_after("a.md", "a|", |t| t.toggle_comment()), "<!-- a -->");
    assert_eq!(text_after("a.css", "a|", |t| t.toggle_comment()), "/* a */");
    assert_eq!(text_after("a.css", "/* a */|", |t| t.toggle_comment()), "a");
    assert_eq!(after("a.rs", "a|\nb", |t| t.duplicate_lines()), "a\na|\nb");
    assert_eq!(after("a.rs", "[a\nb|\nc|", |t| t.duplicate_lines()), "a\nb\nc\n[a\nb|\nc|");
    assert_eq!(after("a.rs", "a\nb|\nc", |t| t.delete_lines()), "a\n|c");
    assert_eq!(after("a.rs", "a\nb|", |t| t.delete_lines()), "a|");
    assert_eq!(after("a.rs", "a|", |t| t.delete_lines()), "|");
    assert_eq!(after("a.rs", "a\nb|\nc|\nd", |t| t.move_lines(true)), "b|\nc|\na\nd");
    assert_eq!(after("a.rs", "a\n[b\nc|\nd", |t| t.move_lines(false)), "a\nd\n[b\nc|");
    assert_eq!(after("a.rs", "a|\nb", |t| t.move_lines(true)), "a|\nb");
}
fn text_after(name: &str, before: &str, act: impl Fn(&mut Text)) -> String {
    after(name, before, act).replace(['|', '['], "")
}

#[test]
fn the_clipboard_shares_its_lines_out_among_the_carets() {
    let mut t = text("a.rs", "[one| [two|");
    assert_eq!(t.cut(), "one\ntwo");
    assert_eq!(shown(&t), "| |");
    t.paste("one\r\ntwo");
    assert_eq!(shown(&t), "one| two|");
    assert_eq!(after("a.rs", "|", |t| t.paste("a\nb")), "a\nb|");
}

#[test]
fn what_is_selected_can_be_moved() {
    let to = |line, column| move |t: &mut Text| _ = t.move_selected(Place::new(line, column));
    assert_eq!(after("a.rs", "a [bc| d", to(0, 0)), "[bc|a  d");
    assert_eq!(after("a.rs", "a [bc| d", to(0, 6)), "a  d[bc|");
    assert_eq!(after("a.rs", "a[b\nc|d\ne", to(1, 2)), "ad[b\nc|\ne");
    assert_eq!(after("a.rs", "a[b\nc|d\ne", to(2, 1)), "ad\ne[b\nc|");
    assert_eq!(after("a.rs", "a [bc| d", to(0, 3)), "a [bc| d");
}

#[test]
fn indents_are_converted_and_line_ends_trimmed() {
    assert_eq!(after("a.rs", "\ta\n     b|", |t| t.convert_indent(false, 4)), "    a\n     b|");
    assert_eq!(after("a.rs", "    a\n     b|", |t| t.convert_indent(true, 4)), "\ta\n\t b|");
    assert_eq!(after("a.rs", "a  \nb  |", |t| t.trim_lines()), "a\nb  |", "the line that is being written keeps its spaces");
}

#[test]
fn typing_is_one_step_until_a_pause_or_a_move() {
    let mut t = text("a.rs", "|");
    let mut at = 0.0;
    for letter in ["a", "b", "c"] {
        t.type_text(letter);
        t.rest(at, 1.0);
        at += 0.5;
    }
    assert_eq!((t.unkept(), t.past().done()), (Some("Typing"), 0));
    t.rest(at + 1.0, 1.0);
    assert_eq!((t.unkept(), t.past().undo_name()), (None, Some("Typing")));
    t.type_text("d");
    t.go(Move::Left, false);
    t.type_text("e");
    t.edit("Replace all", vec![Edit::new(Place::new(0, 0), Place::new(0, 1), "A")]);
    assert_eq!(shown(&t), "Abce|d");
    let names: Vec<String> = t.past().list().map(|kept| kept.name.to_owned()).collect();
    assert_eq!(names, ["Typing", "Typing", "Typing", "Replace all"]);
    for expected in ["abce|d", "abc|d", "abc|", "|"] {
        assert!(t.undo());
        assert_eq!(shown(&t), expected);
    }
    assert!(!t.undo());
    t.go_to(2);
    assert_eq!(shown(&t), "abcd|");
}

#[test]
fn pins_follow_their_lines() {
    let mut t = text("a.rs", "a\nb\nc|\nd");
    t.pins_mut().bookmarks.extend([1, 3]);
    let marks = |t: &Text| t.pins().bookmarks.iter().map(|line| t.line(*line).to_owned()).collect::<Vec<_>>();
    t.set_caret(Caret::at(Place::new(0, 0)));
    t.enter(&HABITS);
    assert_eq!(marks(&t), ["b", "d"], "a line above pushes them down");
    t.set_caret(Caret::at(Place::new(2, 0)));
    t.move_lines(false);
    assert_eq!(marks(&t), ["b", "d"], "moved with its line");
    t.move_lines(true);
    t.set_caret(Caret::at(Place::new(1, 0)));
    t.move_lines(false);
    assert_eq!(marks(&t), ["b", "d"], "another line moved past it");
    t.undo();
    t.redo();
    assert_eq!(marks(&t), ["b", "d"]);
    t.set_caret(Caret::at(Place::new(1, 0)));
    t.delete_lines();
    assert_eq!(marks(&t), ["d"], "gone with its line");
    t.undo();
    assert_eq!(marks(&t), ["b", "d"], "and back with it");
}

#[test]
fn pins_stay_with_empty_lines_and_go_with_deleted_ones() {
    let pins = |written: &str, pinned: &[usize], act: fn(&mut Text)| {
        let mut t = text("a.rs", written);
        t.pins_mut().folds.extend(pinned);
        act(&mut t);
        let now: Vec<usize> = t.pins().folds.iter().copied().collect();
        t.undo();
        assert_eq!(t.pins().folds.iter().copied().collect::<Vec<_>>(), pinned, "undo puts them back");
        now
    };
    assert_eq!(pins("a\n|\nb\nc", &[1], |t| t.move_lines(false)), [2]);
    assert_eq!(pins("a\n|\nb", &[1], |t| t.move_lines(true)), [0]);
    assert_eq!(pins("a\n|\nb", &[0], |t| t.move_lines(true)), [1]);
    assert_eq!(pins("a\n\nlast|", &[1], |t| t.delete_lines()), [1]);
    assert_eq!(pins("a\n\nlast|", &[2], |t| t.delete_lines()), [0; 0]);
    assert_eq!(pins("a\n|\nb", &[1, 2], |t| t.duplicate_lines()), [1, 3]);
    assert_eq!(pins("a\n|\nb", &[1, 2], |t| t.delete_lines()), [1]);
}

#[test]
fn a_text_from_outside_changes_only_what_differs() {
    for (before, now, expected) in [
        ("one\ntwo\nthree|", "one\n2\nthree", "one\n2\nthree|"),
        ("one\ntwo|", "zero\none\ntwo", "zero\none\ntwo|"),
        ("one|", "one\ntwo", "one\ntwo|"),
        ("one|\ntwo\nthree", "one", "one|"),
        ("one\ntwo|", "two", "two|"),
        ("|", "a\nb", "a\nb|"),
    ] {
        assert_eq!(after("a.rs", before, |t| t.become_text(now, "Format")).replace('|', ""), expected.replace('|', ""));
    }
    let mut t = text("a.rs", "one\ntwo\nthree|");
    t.become_text("one\n2\nthree", "Format");
    assert_eq!(shown(&t), "one\n2\nthree|");
    t.become_text("one\n2\nthree", "Format");
    assert_eq!(t.past().done(), 1, "the same text is no step");
}

#[test]
fn line_ends_stay_as_the_file_had_them() {
    let mut t = Text::new("a\r\nb\r\n", of("a.rs"), Default::default());
    assert_eq!(t.lines(), ["a", "b", ""]);
    t.type_text("x");
    assert_eq!(t.whole(), "xa\r\nb\r\n");
    assert_eq!(Text::new("a\r\nb\n", of("a.rs"), Default::default()).whole(), "a\r\nb\n");
}

#[test]
fn hundreds_of_random_edits_are_all_undone_and_done_again() {
    let first = "fn a() {\n    let é = \"漢字\"; /* 👩‍👩‍👧\n */ b(1);\n}\n\n// end";
    for seed in 0..12 {
        let mut rng = Rng(seed + 1);
        let mut t = Text::new(first, of("a.rs"), Default::default());
        for _ in 0..180 {
            random_step(&mut t, &mut rng);
            let fresh = Text::new(&t.whole(), of("a.rs"), Default::default());
            for line in 0..t.lines().len() {
                assert_eq!(t.start(line), fresh.start(line), "the colours are the same as when read anew");
            }
            let sorted = t.carets().windows(2).all(|two| two[0].last() <= two[1].first());
            assert!(sorted && t.carets().iter().all(|c| t.inside(c.to) == c.to && t.inside(c.from) == c.from), "{:?}", carets(&t));
        }
        let last = t.whole();
        while t.undo() {}
        assert_eq!(t.whole(), first, "seed {seed}");
        while t.redo() {}
        assert_eq!(t.whole(), last, "seed {seed}");
    }
}
fn random_step(t: &mut Text, rng: &mut Rng) {
    let place = |t: &Text, rng: &mut Rng| {
        let line = rng.below(t.lines().len());
        t.inside(Place::new(line, rng.below(t.line(line).chars().count() + 1)))
    };
    match rng.below(16) {
        0..=2 => {
            let mut all = vec![];
            for _ in 0..1 + rng.below(4) {
                let (from, to) = (place(t, rng), place(t, rng));
                all.push(if rng.below(2) == 0 { Caret::at(to) } else { Caret::over(from, to) });
            }
            t.set_carets(all, 0);
        }
        3 => t.enter(&HABITS),
        4 => t.tab(&HABITS),
        5 => t.untab(&HABITS),
        6 => t.delete(Move::Left),
        7 => t.delete(Move::WordRight),
        8 => t.toggle_comment(),
        9 => t.duplicate_lines(),
        10 => t.delete_lines(),
        11 => t.move_lines(rng.below(2) == 0),
        12 => t.paste("é\n\"x"),
        13 => t.go(Move::Right, true),
        _ => t.type_text(["a", "(", "}", "\"", "/*", "漢", "*/"][rng.below(7)]),
    }
}
