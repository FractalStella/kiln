//! The editor on screen: the keyboard, the mouse, scrolling and the left edge.
mod common;

use common::bench::{Bench, SIZE};
use egui::output::OutputCommand;
use egui::{Event, ImeEvent, Key, Modifiers, MouseWheelUnit, TouchPhase, pos2, vec2};
use kiln_code::letters::Place;
use kiln_code::moves::Move;
use kiln_code::text::Caret;
use kiln_code::{Marks, Text};

const CTRL: Modifiers = Modifiers::COMMAND;
const SHIFT: Modifiers = Modifiers::SHIFT;
const ALT: Modifiers = Modifiers::ALT;

fn long(count: usize) -> Text {
    let words: Vec<String> = (0..count).map(|n| format!("fn f{n}() {{ g(\"é\", {n}); }} // line")).collect();
    Text::new(&words.join("\n"), kiln_code::language::of("a.rs".as_ref()), Default::default())
}
fn wheel(bench: &mut Bench, points: f32) {
    let at = pos2(300.0, 100.0);
    let turn = Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, points),
        modifiers: Modifiers::NONE,
        phase: TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
    };
    bench.send(vec![Event::PointerMoved(at), turn]);
    bench.wait();
}

#[test]
fn a_long_file_is_laid_out_only_where_it_is_visible() {
    let mut bench = Bench::of(long(10_000));
    let seen = bench.rest();
    let rows = (SIZE.y / bench.sizes().0) as usize + 1;
    assert!(seen.shown.start == 0 && seen.shown.len() <= rows, "{:?}", seen.shown);
    bench.key(Key::End, CTRL);
    let seen = bench.rest();
    assert!(seen.shown.end == 10_000 && seen.shown.len() <= rows + 1, "{:?}", seen.shown);
    bench.look.wrap = true;
    let seen = bench.rest();
    assert!(seen.shown.len() <= rows + 1, "{:?}", seen.shown);
}

#[test]
fn every_key_does_the_same_with_one_caret_several_and_a_selection() {
    type Same = fn(&mut Text);
    let keys: [(Key, Modifiers, Same); 26] = [
        (Key::Enter, Modifiers::NONE, |t| t.enter(&Default::default())),
        (Key::Tab, Modifiers::NONE, |t| t.tab(&Default::default())),
        (Key::Tab, SHIFT, |t| t.untab(&Default::default())),
        (Key::Backspace, Modifiers::NONE, |t| t.delete(Move::Left)),
        (Key::Backspace, CTRL, |t| t.delete(Move::WordLeft)),
        (Key::Delete, Modifiers::NONE, |t| t.delete(Move::Right)),
        (Key::Delete, CTRL, |t| t.delete(Move::WordRight)),
        (Key::ArrowLeft, Modifiers::NONE, |t| t.go(Move::Left, false)),
        (Key::ArrowRight, SHIFT, |t| t.go(Move::Right, true)),
        (Key::ArrowLeft, CTRL, |t| t.go(Move::WordLeft, false)),
        (Key::ArrowRight, CTRL.plus(SHIFT), |t| t.go(Move::WordRight, true)),
        (Key::Home, Modifiers::NONE, |t| t.go(Move::Home, false)),
        (Key::End, SHIFT, |t| t.go(Move::End, true)),
        (Key::Home, CTRL, |t| t.go(Move::Top, false)),
        (Key::End, CTRL.plus(SHIFT), |t| t.go(Move::Bottom, true)),
        (Key::A, CTRL, |t| t.select_all()),
        (Key::Slash, CTRL, |t| t.toggle_comment()),
        (Key::D, CTRL, |t| t.duplicate_lines()),
        (Key::K, CTRL.plus(SHIFT), |t| t.delete_lines()),
        (Key::ArrowUp, ALT, |t| t.move_lines(true)),
        (Key::ArrowDown, ALT, |t| t.move_lines(false)),
        (Key::Z, CTRL, |t| _ = t.undo()),
        (Key::Y, CTRL, |t| _ = t.redo()),
        (Key::Z, CTRL.plus(SHIFT), |t| _ = t.redo()),
        (Key::Escape, Modifiers::NONE, |t| t.set_caret(t.main())),
        (Key::F9, Modifiers::NONE, |t| {
            let line = t.main().to.line;
            t.pins_mut().breakpoints.insert(line);
        }),
    ];
    for written in ["a\n    foo b|ar\nc", "a|b\n  c|d\ne|f", "a\n[    foo {\n  ba|r\nc"] {
        for (key, held, same) in keys {
            let mut bench = Bench::new("a.rs", written);
            let mut expected = common::text("a.rs", written);
            for text in [&mut bench.text, &mut expected] {
                text.type_text("x");
                text.finish();
            }
            bench.key(key, held);
            same(&mut expected);
            assert_eq!(bench.shown(), common::shown(&expected), "{key:?} {held:?} on {written:?}");
            assert_eq!(bench.text.pins(), expected.pins());
        }
    }
}

#[test]
fn letters_of_all_kinds_are_typed_pasted_copied_and_deleted_whole() {
    let mut bench = Bench::new("a.txt", "|");
    bench.types("é漢");
    bench.send(vec![Event::Paste("👩‍👩‍👧!".into())]);
    assert_eq!(bench.shown(), "é漢👩‍👩‍👧!|");
    bench.press(Key::ArrowLeft);
    bench.key(Key::ArrowLeft, SHIFT);
    let (_, out) = bench.full(vec![Event::Copy], &Marks::default());
    assert_eq!(out.platform_output.commands, [OutputCommand::CopyText("👩‍👩‍👧".into())]);
    bench.send(vec![Event::Cut]);
    bench.press(Key::Backspace);
    assert_eq!(bench.shown(), "é|!");
}

#[test]
fn an_input_method_writes_what_it_put_together() {
    let mut bench = Bench::new("a.txt", "a|b");
    let preedit = |text: &str| Event::Ime(ImeEvent::Preedit { text: text.into(), active_range_chars: None });
    let (_, out) = bench.full(vec![preedit("か")], &Marks::default());
    assert!(out.platform_output.ime.is_some_and(|ime| ime.cursor_rect.left() > 60.0), "it knows where to show its list");
    assert_eq!(bench.shown(), "a|b", "nothing is written yet");
    bench.send(vec![preedit(""), Event::Ime(ImeEvent::Commit("漢字".into()))]);
    assert_eq!(bench.shown(), "a漢字|b");
}

#[test]
fn up_and_down_remember_how_far_right_they_were() {
    let mut bench = Bench::new("a.txt", "abcdef|\nab\nabcdef\nx");
    bench.press(Key::ArrowDown);
    assert_eq!(bench.shown(), "abcdef\nab|\nabcdef\nx");
    bench.press(Key::ArrowDown);
    assert_eq!(bench.shown(), "abcdef\nab\nabcdef|\nx");
    bench.key(Key::ArrowUp, SHIFT);
    assert_eq!((bench.caret(), bench.text.selected().as_str()), (Place::new(1, 2), "\nabcdef"));
}

#[test]
fn up_from_the_first_line_goes_to_its_start_and_down_from_the_last_to_its_end() {
    let mut bench = Bench::new("a.txt", "ab|c");
    bench.press(Key::ArrowDown);
    assert_eq!(bench.shown(), "abc|");
    bench.press(Key::ArrowLeft);
    bench.press(Key::ArrowUp);
    assert_eq!(bench.shown(), "|abc");
}

#[test]
fn carets_are_added_above_and_below_and_escape_leaves_one() {
    let mut bench = Bench::new("a.txt", "abc\na\nab|c\nabc");
    bench.key(Key::ArrowUp, CTRL.plus(ALT));
    bench.key(Key::ArrowUp, CTRL.plus(ALT));
    bench.key(Key::ArrowDown, CTRL.plus(ALT));
    assert_eq!(bench.shown(), "ab|c\na|\nab|c\nab|c");
    bench.types("x");
    bench.press(Key::Escape);
    bench.types("y");
    assert_eq!(bench.shown(), "abxc\nax\nabxc\nabxy|c", "the typing goes on at the last one");
}

#[test]
fn the_mouse_places_carets_and_selects() {
    let mut bench = Bench::new("a.txt", "|one two\nthree");
    bench.click(1, 2, Modifiers::NONE);
    assert_eq!(bench.shown(), "one two\nth|ree");
    bench.wait();
    bench.click(0, 1, ALT);
    assert_eq!(bench.shown(), "o|ne two\nth|ree");
    bench.wait();
    bench.click(0, 3, Modifiers::NONE);
    bench.wait();
    bench.click(1, 1, SHIFT);
    assert_eq!(bench.shown(), "one[ two\nt|hree");
    bench.wait();
    bench.click(0, 5, Modifiers::NONE);
    bench.click(0, 5, Modifiers::NONE);
    assert_eq!(bench.shown(), "one [two|\nthree", "a double click takes the word");
    bench.click(0, 5, Modifiers::NONE);
    assert_eq!(bench.shown(), "[one two|\nthree", "a third one the line");
    bench.wait();
    bench.drag((1, 4), (0, 1));
    assert_eq!(bench.caret(), Place::new(0, 1));
    assert_eq!(bench.text.selected(), "ne two\nthre");
}

#[test]
fn what_is_selected_is_dragged_to_another_place() {
    let mut bench = Bench::new("a.txt", "[one| two");
    bench.drag((0, 1), (0, 7));
    assert_eq!(bench.shown(), " two[one|");
    bench.wait();
    bench.click(0, 5, Modifiers::NONE);
    assert_eq!(bench.shown(), " twoo|ne", "a click without a move only places the caret");
}

#[test]
fn ctrl_and_a_click_ask_for_a_definition_only_on_a_name() {
    let mut bench = Bench::new("a.rs", "|let foo = 12;");
    assert_eq!(bench.click(0, 5, CTRL).definition, Some(Place::new(0, 5)));
    bench.wait();
    assert_eq!(bench.click(0, 10, CTRL).definition, None, "a number is no name");
    bench.wait();
    assert_eq!(bench.click(0, 5, Modifiers::NONE).definition, None);
}

#[test]
fn the_left_edge_sets_breakpoints_and_folds() {
    let mut bench = Bench::new("a.rs", "|a {\n    b\n}\nc");
    let row = bench.sizes().0;
    let click = |bench: &mut Bench, x: f32, line: f32| {
        let at = pos2(x, row * (line + 0.5));
        bench.send(vec![Event::PointerMoved(at)]);
        bench.button(at, true, Modifiers::NONE);
        bench.button(at, false, Modifiers::NONE)
    };
    assert_eq!(click(&mut bench, 12.0, 3.0).breakpoint, Some(3));
    assert!(bench.text.pins().breakpoints.contains(&3));
    assert_eq!(click(&mut bench, 57.0, 0.0).breakpoint, None);
    assert!(bench.text.pins().folds.contains(&0));
    let seen = bench.rest();
    assert_eq!(seen.shown, 0..4);
    // Row 1 is the line of the closing brace now.
    assert_eq!(click(&mut bench, 12.0, 1.0).breakpoint, Some(2));
    assert_eq!(click(&mut bench, 12.0, 9.0).breakpoint, None, "nothing below the text");
}

#[test]
fn folded_lines_are_passed_by_and_open_when_the_caret_goes_into_them() {
    let mut bench = Bench::new("a.rs", "a| {\n    b\n    c\n}\nd");
    bench.text.pins_mut().folds.insert(0);
    bench.press(Key::ArrowDown);
    assert_eq!(bench.caret(), Place::new(3, 1));
    assert!(bench.text.pins().folds.contains(&0));
    bench.press(Key::Home);
    bench.press(Key::ArrowLeft);
    assert_eq!(bench.caret(), Place::new(2, 5));
    assert!(bench.text.pins().folds.is_empty());
}

#[test]
fn the_view_follows_the_caret_and_stays_when_lines_come_above_it() {
    let mut bench = Bench::of(long(400));
    bench.text.set_caret(Caret::at(Place::new(200, 0)));
    let seen = bench.rest();
    assert!(seen.shown.contains(&200) && seen.shown.start > 180, "{:?}", seen.shown);
    for _ in 0..30 {
        bench.press(Key::ArrowDown);
    }
    let seen = bench.rest();
    assert!(seen.shown.contains(&230), "{:?}", seen.shown);
    assert!(seen.caret.bottom() <= SIZE.y);
    for _ in 0..60 {
        bench.press(Key::ArrowUp);
    }
    let seen = bench.rest();
    assert!(seen.shown.contains(&170) && seen.caret.top() >= 0.0, "{:?}", seen.shown);
    wheel(&mut bench, -500.0);
    let there = bench.rest().shown;
    assert!(there.start > seen.shown.start, "the wheel scrolls: {there:?}");
    assert!(!there.contains(&170), "and the view does not go back to the caret");
}

#[test]
fn a_long_line_is_scrolled_sideways_or_goes_on_below() {
    let words = "word ".repeat(100);
    let mut bench = Bench::new("a.txt", &format!("|{words}\nb"));
    bench.press(Key::End);
    let seen = bench.rest();
    assert!(seen.caret.left() < SIZE.x && seen.caret.left() > SIZE.x / 2.0, "{:?}", seen.caret);
    bench.press(Key::Home);
    assert!(bench.rest().caret.left() < 80.0);
    bench.look.wrap = true;
    bench.rest();
    bench.press(Key::ArrowDown);
    assert!(bench.caret().line == 0 && bench.caret().column > 50, "down goes to the next row of the same line: {:?}", bench.caret());
    bench.press(Key::End);
    let row = bench.sizes().0;
    assert!(bench.rest().caret.top() > row * 3.0);
    bench.press(Key::ArrowDown);
    assert_eq!(bench.caret().line, 1);
}

#[test]
fn keys_it_has_no_use_for_are_left_and_the_others_are_not() {
    let mut bench = Bench::new("a.txt", "a|b");
    let down = |key, modifiers| vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }];
    bench.send(down(Key::S, CTRL));
    assert!(bench.screen.ctx.input_mut(|i| i.consume_key(CTRL, Key::S)));
    bench.send(down(Key::Delete, Modifiers::NONE));
    assert_eq!(bench.shown(), "a|");
    assert!(!bench.screen.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete)));
    assert!(kiln_controls::keyboard::is_taken(&bench.screen.ctx), "no other screen hears Delete while the user types");
}

#[test]
fn nothing_is_written_while_it_can_only_be_read() {
    let mut bench = Bench::new("a.rs", "one [two|\nx");
    bench.editor.read_only = true;
    bench.types("x");
    for key in [Key::Enter, Key::Backspace, Key::Tab] {
        bench.press(key);
    }
    bench.send(vec![Event::Paste("x".into()), Event::Cut]);
    bench.drag((0, 5), (0, 0));
    assert_eq!(bench.text.whole(), "one two\nx");
    bench.key(Key::A, CTRL);
    assert_eq!(bench.text.selected(), "one two\nx");
}

#[test]
fn a_pause_ends_a_step_of_the_undo() {
    let mut bench = Bench::new("a.txt", "|");
    bench.types("a");
    bench.types("b");
    assert_eq!(bench.text.unkept(), Some("Typing"));
    for _ in 0..70 {
        bench.send(vec![]);
    }
    assert_eq!(bench.text.past().done(), 1);
    bench.types("c");
    bench.key(Key::Z, CTRL);
    assert_eq!(bench.shown(), "ab|");
}

#[test]
fn the_find_bar_finds_replaces_and_goes_to_a_line() {
    let mut bench = Bench::new("a.txt", "|one two one\none");
    bench.key(Key::F, CTRL);
    bench.rest();
    bench.types("one");
    bench.press(Key::Enter);
    bench.rest();
    assert_eq!(bench.shown(), "[one| two one\none");
    bench.press(Key::Enter);
    assert_eq!(bench.shown(), "one two [one|\none");
    bench.key(Key::Enter, SHIFT);
    assert_eq!(bench.shown(), "[one| two one\none");
    bench.press(Key::F3);
    assert_eq!(bench.shown(), "one two [one|\none");
    bench.press(Key::Escape);
    bench.rest();
    assert!(bench.editor.find.is_none());
    bench.types("x");
    assert_eq!(bench.shown(), "one two x|\none", "the text has the keyboard again");
    bench.key(Key::G, CTRL);
    bench.rest();
    bench.types("2");
    bench.press(Key::Enter);
    bench.rest();
    assert_eq!(bench.shown(), "one two x\n|one");
    assert!(bench.editor.find.is_none());
}

#[test]
fn the_find_bar_hears_its_keys_while_the_user_types_in_it() {
    let mut bench = Bench::new("a.txt", "|one two");
    bench.key(Key::G, CTRL);
    bench.rest();
    bench.key(Key::F, CTRL);
    bench.rest();
    bench.types("two");
    bench.key(Key::H, CTRL);
    bench.rest();
    let bar = bench.editor.find.as_ref().unwrap();
    assert!(bar.replacing && bar.finder.query.text == "two", "{:?}", bar.finder.query);
}

#[test]
fn a_caret_is_added_on_the_next_line_also_below_a_long_one() {
    let words = "word ".repeat(100);
    let mut bench = Bench::new("a.txt", &format!("wo|{words}\nshort"));
    bench.look.wrap = true;
    bench.rest();
    bench.key(Key::ArrowDown, CTRL.plus(ALT));
    assert_eq!(common::carets(&bench.text).len(), 2);
    assert_eq!(bench.caret(), Place::new(1, 2));
}

#[test]
fn keys_do_nothing_while_an_input_method_puts_a_letter_together() {
    let mut bench = Bench::new("a.txt", "ab|");
    bench.send(vec![Event::Ime(ImeEvent::Preedit { text: "か".into(), active_range_chars: None })]);
    bench.press(Key::Backspace);
    assert_eq!(bench.shown(), "ab|");
}

#[test]
fn more_keys_delete_up_to_the_ends_of_a_line() {
    let after = |key, held| {
        let mut bench = Bench::new("a.txt", "  one two| three");
        bench.key(key, held);
        bench.shown()
    };
    let ctrl = CTRL.plus(Modifiers::CTRL);
    assert_eq!(after(Key::K, ctrl), "  one two|");
    assert_eq!(after(Key::U, ctrl), "| three");
    assert_eq!(after(Key::W, ctrl), "  one | three");
    assert_eq!(after(Key::Delete, SHIFT), "  one two|three");
}

#[test]
fn tab_and_escape_leave_code_that_can_only_be_read() {
    for key in [Key::Tab, Key::Escape] {
        for read_only in [false, true] {
            let mut bench = Bench::new("a.txt", "|a");
            bench.editor.read_only = read_only;
            bench.rest();
            bench.press(key);
            let seen = bench.rest();
            assert_eq!(seen.response.has_focus(), !read_only, "{key:?}, read only: {read_only}");
        }
    }
}

#[test]
fn the_caret_is_never_under_the_name_at_the_top() {
    let mut bench = Bench::of(long(400));
    bench.text.set_caret(Caret::at(Place::new(200, 0)));
    bench.rest();
    for _ in 0..60 {
        bench.press(Key::ArrowUp);
        assert!(bench.rest().caret.top() >= kiln_look::sizes::CONTROL - 1.0);
    }
}
