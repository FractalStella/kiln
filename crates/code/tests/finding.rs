//! Find and replace, brackets that belong together, and folds.
mod common;

use common::{shown, text};
use kiln_code::find::{Finder, Query};
use kiln_code::letters::Place;
use kiln_code::text::{Caret, Text};

fn find(words: &str) -> Finder {
    let mut finder = Finder::default();
    finder.query.text = words.into();
    finder
}
fn count(finder: &mut Finder, words: &str, set: impl Fn(&mut Query)) -> usize {
    set(&mut finder.query);
    finder.hits(&text("a.rs", words)).len()
}

#[test]
fn a_search_minds_case_words_and_patterns_when_asked() {
    let words = "Foo foo foobar\nf.o";
    assert_eq!(count(&mut find("foo"), words, |_| ()), 3);
    assert_eq!(count(&mut find("foo"), words, |q| q.case = true), 2);
    assert_eq!(count(&mut find("foo"), words, |q| q.word = true), 2);
    assert_eq!(count(&mut find("f.o"), words, |_| ()), 1);
    assert_eq!(count(&mut find("f.o"), words, |q| q.pattern = true), 4);
    assert_eq!(count(&mut find("^f"), words, |q| q.pattern = true), 2, "^ is the start of each line");
    assert_eq!(count(&mut find("x*"), words, |q| q.pattern = true), 0, "a match of nothing is none");
    let mut bad = find("(");
    bad.query.pattern = true;
    assert!(bad.is_bad(&text("a.rs", words)) && bad.hits(&text("a.rs", words)).is_empty());
    assert!(!find("(").is_bad(&text("a.rs", words)));
}

#[test]
fn matches_are_counted_in_letters_and_can_go_over_lines() {
    let mut finder = find("é\nb");
    assert_eq!(finder.hits(&text("a.rs", "漢\né\nb")), [(Place::new(1, 0), Place::new(2, 1))]);
}

#[test]
fn a_part_of_a_letter_is_no_match() {
    let mut t = text("a.rs", "|e\u{301} e e\u{301}");
    let mut finder = find("e");
    assert_eq!(finder.hits(&t), [(Place::new(0, 3), Place::new(0, 4))]);
    finder.query.with = "x".into();
    assert_eq!(finder.replace_all(&mut t), 1);
    assert_eq!(t.whole(), "e\u{301} x e\u{301}");
}

#[test]
fn two_texts_do_not_share_what_was_found() {
    let mut finder = find("a");
    assert_eq!(finder.hits(&text("a.rs", "a a")).len(), 2);
    assert_eq!(finder.hits(&text("a.rs", "b a")).len(), 1);
}

#[test]
fn steps_go_round() {
    let mut t = text("a.rs", "|a b a b a");
    let mut finder = find("a");
    let mut seen = vec![];
    for back in [false, false, false, false, true, true] {
        assert!(finder.step(&mut t, back));
        seen.push(t.main().first().column);
    }
    assert_eq!(seen, [0, 4, 8, 0, 8, 4]);
    assert!(!find("z").step(&mut t, false));
}

#[test]
fn replacing_one_goes_on_and_all_is_one_step() {
    let mut t = text("a.rs", "|one two one\none");
    let mut finder = find("one");
    finder.query.with = "1".into();
    finder.step(&mut t, false);
    assert!(finder.replace(&mut t));
    assert_eq!(shown(&t), "1 two [one|\none");
    assert_eq!(finder.replace_all(&mut t), 2);
    assert_eq!(t.whole(), "1 two 1\n1");
    assert_eq!(t.past().undo_name(), Some("Replace all"));
    t.undo();
    assert_eq!(t.whole(), "1 two one\none");
    let mut swap = find(r"(\w+) (\w+)");
    (swap.query.pattern, swap.query.with) = (true, "$2 $1".into());
    swap.replace_all(&mut t);
    assert_eq!(t.whole(), "two 1 one\none");
    let mut dollar = find("two");
    dollar.query.with = "$1".into();
    dollar.replace_all(&mut t);
    assert_eq!(t.whole(), "$1 1 one\none", "without a pattern, $1 is only words");
}

#[test]
fn a_colon_asks_for_a_line() {
    assert_eq!(find(":12").query.line(), Some(11));
    assert_eq!(find(":0").query.line(), Some(0));
    assert_eq!(find("12").query.line(), None);
    assert!(find(":").query.is_line() && find(":").query.line().is_none());
}

#[test]
fn brackets_find_each_other_past_texts_and_comments() {
    let t = text("a.rs", "f(\")\", /* ) */ g[1]\n)");
    let pair = |line, column| t.pair_at(Place::new(line, column)).map(|(a, b)| ((a.line, a.column), (b.line, b.column)));
    assert_eq!(pair(0, 1), Some(((0, 1), (1, 0))));
    assert_eq!(pair(1, 1), Some(((1, 0), (0, 1))), "also when the caret stands behind it");
    assert_eq!(pair(0, 3), None, "not inside a text");
    assert_eq!(pair(0, 5), None);
    assert_eq!(text("a.rs", "((|)").pair_at(Place::new(0, 0)), None);
}

#[test]
fn a_fold_hides_its_block_and_leaves_the_closing_brace() {
    let t = text("a.cs", "class A\n{\n    int b()\n    {\n        c;\n\n        d;\n    }\n}\ne");
    assert_eq!(t.block_end(0, 4), Some(7));
    assert_eq!(t.block_end(2, 4), Some(6));
    assert_eq!(t.block_end(4, 4), None);
    assert_eq!(t.block_end(5, 4), None);
    assert_eq!(t.block_end(9, 4), None);
    assert!(text("a.gd", "func a():\n\tpass|").can_fold(0, 4));
}

#[test]
fn folds_stay_folded_when_typing_above_them() {
    let mut t: Text = text("a.rs", "|x\na {\n    b\n}\nc {\n    d {\n        e\n    }\n}");
    t.pins_mut().folds.extend([1, 4, 5]);
    assert_eq!(t.hidden(4), [2..3, 5..8]);
    t.enter(&Default::default());
    t.type_text("y");
    assert_eq!(t.hidden(4), [3..4, 6..9]);
    t.unfold(7, 4);
    assert_eq!((t.hidden(4).len(), t.hidden(4)[0].clone()), (1, 3..4), "both folds that hid the line are open");
    t.set_caret(Caret::at(Place::default()));
    t.delete_lines();
    assert_eq!((t.hidden(4).len(), t.hidden(4)[0].clone()), (1, 2..3));
}
