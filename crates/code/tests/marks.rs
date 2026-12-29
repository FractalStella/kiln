//! What a module gives the editor: mistakes, exact colours, names, notes, and the lists of suggestions.
mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::bench::{Bench, SIZE, hands::Screen, hands::seen};
use egui::{Color32, Event, Id, Key, Modifiers, Shape, pos2};
use kiln_base::spelling::Dictionary;
use kiln_code::Marks;
use kiln_code::letters::Place;
use kiln_code::marks::{Exact, Mistake, Name, Severity, name_over};
use kiln_code::spelling::unknown_words;
use kiln_code::suggest::{self, Is, Pick, Suggestion};
use kiln_code::tips::{Tip, TipKind};
use kiln_look::colours::{DANGER, INFO, WARNING};
use kiln_look::kinds::Change;

fn mistake(line: usize, from: usize, to: usize, severity: Severity, message: &str) -> Mistake {
    Mistake { from: Place::new(line, from), to: Place::new(line, to), severity, message: message.into() }
}
/// What is drawn with these marks, once everything stands still.
fn shapes(bench: &mut Bench, marks: &Marks, events: Vec<Event>) -> Vec<Shape> {
    bench.full(events, marks);
    bench.full(vec![], marks);
    seen::flat(&bench.full(vec![], marks).1)
}
fn words(shapes: &[Shape]) -> Vec<String> {
    seen::texts(shapes).into_iter().map(|(words, _)| words).collect()
}
fn waves(shapes: &[Shape], colour: Color32) -> usize {
    let is_wave = |shape: &&Shape| matches!(shape, Shape::Path(path) if path.points.len() > 3 && path.stroke.color == egui::epaint::ColorMode::Solid(colour));
    shapes.iter().filter(is_wave).count()
}
/// The colour of the letter at a column of the line that says `words`.
fn colour_of(shapes: &[Shape], words: &str, column: usize) -> Color32 {
    let line = shapes.iter().find_map(|shape| match shape {
        Shape::Text(text) if text.galley.text() == words => Some(text.galley.clone()),
        _ => None,
    });
    let line = line.expect("the line is drawn");
    line.job
        .sections
        .iter()
        .find(|part| part.byte_range.start.0 <= column && column < part.byte_range.end.0)
        .expect("a colour")
        .format
        .color
}

#[test]
fn mistakes_are_underlined_and_written_beside_their_line_but_not_where_the_user_types() {
    let mut bench = Bench::new("a.rs", "let a|\nlet b\nlet c");
    let mistakes = [
        mistake(0, 4, 5, Severity::Error, "typed now"),
        mistake(1, 4, 5, Severity::Warning, "a warning"),
        mistake(1, 4, 5, Severity::Error, "an error\nwith more"),
        mistake(2, 0, 5, Severity::Unused, "does nothing"),
    ];
    let marks = Marks { mistakes: &mistakes, ..Default::default() };
    let drawn = shapes(&mut bench, &marks, vec![]);
    let texts = words(&drawn);
    assert!(texts.contains(&"an error".into()) && !texts.contains(&"a warning".into()), "the worst of a line: {texts:?}");
    assert!(!texts.contains(&"typed now".into()) && !texts.contains(&"does nothing".into()));
    assert_eq!((waves(&drawn, DANGER), waves(&drawn, WARNING)), (2, 1));
    assert_ne!(colour_of(&drawn, "let c", 4), colour_of(&drawn, "let b", 4), "unused code is weaker");
    bench.look.messages = false;
    assert!(!words(&shapes(&mut bench, &marks, vec![])).contains(&"an error".into()));
}

#[test]
fn a_mistake_over_several_lines_is_underlined_on_each() {
    let mut bench = Bench::new("a.rs", "|one\ntwo\nthree");
    let mistakes = [Mistake { to: Place::new(2, 2), ..mistake(0, 1, 0, Severity::Error, "all of it") }];
    let drawn = shapes(&mut bench, &Marks { mistakes: &mistakes, ..Default::default() }, vec![]);
    assert_eq!(waves(&drawn, DANGER), 3);
}

#[test]
fn a_tooltip_tells_the_mistake_and_the_help_under_the_pointer() {
    let mut bench = Bench::new("a.rs", "|let abc = 1;");
    let mistakes = [mistake(0, 4, 7, Severity::Error, "wrong name")];
    let tips = [Tip::new(TipKind::Code, "abc: int")];
    let marks = Marks { mistakes: &mistakes, tips: &tips, ..Default::default() };
    let on = bench.point(0, 5);
    let (seen, _) = bench.full(vec![Event::PointerMoved(on)], &marks);
    assert_eq!(seen.hover, Some(Place::new(0, 5)));
    let texts = words(&shapes(&mut bench, &marks, vec![]));
    assert!(texts.contains(&"wrong name".into()) && texts.contains(&"abc: int".into()), "{texts:?}");
    let off = pos2(600.0, on.y);
    let (seen, _) = bench.full(vec![Event::PointerMoved(off)], &marks);
    assert_eq!(seen.hover, None, "no word stands there");
}

#[test]
fn exact_colours_are_used_only_for_the_text_they_were_made_for() {
    let mut bench = Bench::new("a.rs", "|let abc");
    let lines = BTreeMap::from([(0, vec![(4..7, Color32::RED)])]);
    let exact = Exact { version: bench.text.version(), lines };
    let marks = Marks { exact: Some(&exact), ..Default::default() };
    let drawn = shapes(&mut bench, &marks, vec![]);
    assert_eq!(colour_of(&drawn, "let abc", 5), Color32::RED);
    let drawn = shapes(&mut bench, &marks, vec![Event::Text("x".into())]);
    assert_ne!(colour_of(&drawn, "xlet abc", 5), Color32::RED);
}

#[test]
fn the_name_of_the_function_stays_at_the_top() {
    let body = "\n    x".repeat(60);
    let mut bench = Bench::new("a.rs", &format!("|top\nfn long() {{{body}\n}}\nfn b() {{\n}}"));
    let names = [("long", 1), ("b", 63)].map(|(name, line)| Name { line, name: name.into(), colour: INFO });
    let marks = Marks { names: &names, ..Default::default() };
    assert!(!words(&shapes(&mut bench, &marks, vec![])).contains(&"long".into()));
    for _ in 0..40 {
        bench.press(Key::ArrowDown);
    }
    assert!(words(&shapes(&mut bench, &marks, vec![])).contains(&"long".into()));
    assert_eq!(name_over(&names, &bench.text, 30, 4).map(|name| name.line), Some(1));
    assert!(name_over(&names, &bench.text, 62, 4).is_none() && name_over(&names, &bench.text, 1, 4).is_none());
}

#[test]
fn notes_changes_and_the_running_line_are_drawn_with_the_text() {
    let mut bench = Bench::new("a.rs", "|one\ntwo\nthree");
    let changed = BTreeMap::from([(0, Change::Added), (1, Change::Changed), (2, Change::Removed)]);
    let notes = BTreeMap::from([(1, ("You, today".to_owned(), INFO))]);
    let conditional = BTreeSet::from([1]);
    bench.text.pins_mut().breakpoints.extend([0, 1]);
    let marks =
        Marks { changed: Some(&changed), notes: Some(&notes), conditional: Some(&conditional), running: Some(2), ..Default::default() };
    let drawn = shapes(&mut bench, &marks, vec![]);
    assert!(words(&drawn).contains(&"You, today".into()));
    let dot = |colour: Color32| drawn.iter().filter(|shape| matches!(shape, Shape::Circle(dot) if dot.fill == colour)).count();
    assert_eq!((dot(DANGER), dot(WARNING)), (1, 1), "a breakpoint that only stops at times has its own colour");
    assert_eq!(seen::fills(&drawn, Change::Added.colour()).len(), 1);
    assert_eq!(seen::fills(&drawn, Change::Changed.colour()).len(), 1);
}

#[test]
fn a_click_on_the_map_goes_there() {
    let lines: Vec<String> = (0..2000).map(|n| format!("line {n}")).collect();
    let mut bench = Bench::new("a.rs", &format!("|{}", lines.join("\n")));
    let at = pos2(SIZE.x - 30.0, SIZE.y / 2.0);
    bench.send(vec![Event::PointerMoved(at)]);
    bench.button(at, true, Modifiers::NONE);
    bench.button(at, false, Modifiers::NONE);
    let seen = bench.rest();
    assert!(seen.shown.contains(&1000), "{:?}", seen.shown);
}

#[test]
fn unknown_words_are_found_in_comments_and_texts_only() {
    let folder = std::env::temp_dir().join(format!("kiln_code_words_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("words.txt");
    std::fs::write(&file, "the\nlittle\nhouse\ndon't\n").unwrap();
    let dictionary = Dictionary::load(&file).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    let unknown = |line: &str| -> Vec<String> {
        let text = common::text("a.rs", line);
        let found = unknown_words(text.line(0), &text.tokens(0), text.language(), &dictionary);
        found.into_iter().map(|word| line.chars().skip(word.start).take(word.len()).collect()).collect()
    };
    assert_eq!(unknown("hous = 1; // the litle house"), ["litle"]);
    assert_eq!(unknown("f(\"the hous\")"), ["hous"]);
    assert_eq!(unknown("// 'hous' don't the hous."), ["hous", "hous"], "quotes and a full stop are not a part of it");
    assert!(unknown("// ab myName my_name path/file a.bcd call(x) %sname \\nhouse x1y").is_empty());
}

fn rows(count: usize) -> Vec<Suggestion> {
    (0..count).map(|n| Suggestion { is: Is::Function, name: format!("name{n}"), detail: format!("about {n}") }).collect()
}

#[test]
fn the_keys_choose_in_an_open_list_before_the_editor_hears_them() {
    let mut screen = Screen::new();
    let editor = Id::unique("editor");
    let mut chosen = 0;
    let mut press = |key, chosen: &mut usize, rows| {
        let mut left = false;
        let pick = screen.draw(common::bench::hands::press(key), |ui| {
            ui.interact(egui::Rect::EVERYTHING, editor, egui::Sense::click()).request_focus();
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    editor,
                    egui::EventFilter { tab: true, vertical_arrows: true, horizontal_arrows: true, escape: true },
                )
            });
            let pick = suggest::keys(ui.ctx(), editor, chosen, rows);
            left = ui.input(|i| i.key_pressed(key));
            pick
        });
        (pick, left)
    };
    assert_eq!((press(Key::ArrowDown, &mut chosen, 3), chosen), ((None, false), 1));
    press(Key::ArrowUp, &mut chosen, 3);
    assert_eq!((press(Key::ArrowUp, &mut chosen, 3), chosen), ((None, false), 2), "round to the last");
    assert_eq!(press(Key::Enter, &mut chosen, 3), (Some(Pick::Take(2)), false));
    assert_eq!(press(Key::Tab, &mut chosen, 1), (Some(Pick::Take(0)), false), "the list got shorter");
    assert_eq!(press(Key::Escape, &mut chosen, 3), (Some(Pick::Close), false));
    assert_eq!(press(Key::Enter, &mut chosen, 0), (None, true), "a closed list hears nothing");
    let elsewhere = screen.draw(common::bench::hands::press(Key::Enter), |ui| suggest::keys(ui.ctx(), Id::unique("other"), &mut chosen, 3));
    assert_eq!(elsewhere, None, "the find bar has the keyboard");
}

#[test]
fn a_long_list_shows_ten_rows_around_the_chosen_one_and_its_detail() {
    let mut screen = Screen::new();
    for (chosen, first) in [(0, 0), (12, 7), (29, 20)] {
        let drawn = screen.shapes(|ui| _ = suggest::list(ui.ctx(), Id::unique("list"), pos2(100.0, 50.0), &rows(30), chosen));
        let texts = words(&drawn);
        let names: Vec<_> = texts.iter().filter(|words| words.starts_with("name")).collect();
        assert_eq!(names.len(), 10);
        assert_eq!(*names[0], format!("name{first}"));
        assert!(texts.contains(&format!("about {chosen}")));
    }
    let drawn = screen.shapes(|ui| suggest::call(ui.ctx(), Id::unique("call"), pos2(100.0, 50.0), ("f(", "a", ", b)")));
    assert!(seen::texts(&drawn).iter().all(|(_, at)| at.bottom() <= 50.0), "above the caret");
}

#[test]
fn a_long_detail_and_a_long_tip_wrap() {
    let mut screen = Screen::new();
    let mut long = rows(2);
    long[0].detail = "many words ".repeat(40);
    let drawn = screen.shapes(|ui| _ = suggest::list(ui.ctx(), Id::unique("list"), pos2(100.0, 50.0), &long, 0));
    assert!(seen::texts(&drawn).iter().all(|(_, at)| at.width() < 400.0));
    let mut bench = Bench::new("a.rs", "|let abc = 1;");
    let tips = [Tip::new(TipKind::Text, "many words ".repeat(40))];
    let on = bench.point(0, 5);
    let drawn = shapes(&mut bench, &Marks { tips: &tips, ..Default::default() }, vec![Event::PointerMoved(on)]);
    let tip = seen::texts(&drawn).into_iter().find(|(words, _)| words.starts_with("many")).unwrap();
    assert!(tip.1.width() <= 420.0 && tip.1.height() > 20.0, "{:?}", tip.1);
}

#[test]
fn taking_a_function_gives_it_the_brackets_it_lacks() {
    assert_eq!(suggest::completed("print(", None), ("print()".into(), 6));
    assert_eq!(suggest::completed("print(", Some('(')), ("print".into(), 5));
    assert_eq!(suggest::completed("print(", Some('x')), ("print(".into(), 6));
    assert_eq!(suggest::completed("speed", None), ("speed".into(), 5));
}

#[test]
fn prose_is_checked_in_markdown_but_not_its_code() {
    let folder = std::env::temp_dir().join(format!("kiln_code_prose_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("words.txt"), "house\n").unwrap();
    let dictionary = Dictionary::load(&folder.join("words.txt")).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    let count = |line: &str| {
        let text = common::text("a.md", line);
        unknown_words(text.line(0), &text.tokens(0), text.language(), &dictionary).len()
    };
    assert_eq!((count("# hous"), count("a hous"), count("the `hous` house"), count("```hous")), (1, 1, 1, 0));
}
