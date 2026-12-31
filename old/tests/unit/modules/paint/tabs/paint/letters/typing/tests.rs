use super::*;
use crate::gfx::lettering::layout::laid;

fn block(words: &str) -> Block {
    let mut b = Block::new([0.0; 2], Look::default());
    b.rewrite(words);
    b
}

#[test]
fn bytes_and_letters_go_both_ways() {
    let words = "aé語b";
    for n in 0..=4 {
        assert_eq!(chars(words, byte(words, n)), n);
    }
    assert_eq!(byte(words, 99), words.len());
}

#[test]
fn a_double_click_marks_the_word() {
    let words = "one two, three";
    assert_eq!(word(words, 5), 4..7);
    assert_eq!(word(words, 7), 7..8);
    assert_eq!(word(words, 14), 9..14);
    assert_eq!(word("", 0), 0..0);
}

#[test]
fn arrows_go_over_the_lines() {
    let b = block("long line\nab\nanother");
    let l = laid(&b);
    let mut goal = None;
    let down = step(&l, &b.words, 8, &mut goal, Key::ArrowDown).unwrap();
    assert_eq!(down, 12, "the short line's end");
    let on = step(&l, &b.words, down, &mut goal, Key::ArrowDown).unwrap();
    assert!(on > 17, "back out to where it set off from, not {on}");
    assert_eq!(step(&l, &b.words, 3, &mut None, Key::ArrowUp), Some(0));
    assert_eq!(step(&l, &b.words, 4, &mut None, Key::End), Some(9));
    assert_eq!(step(&l, &b.words, 4, &mut None, Key::ArrowLeft), None, "the field knows that one");
}

#[test]
fn in_columns_the_arrows_are_turned() {
    let mut b = block("ab\ncd");
    b.column = true;
    let l = laid(&b);
    assert_eq!(step(&l, &b.words, 0, &mut None, Key::ArrowDown), Some(1));
    assert_eq!(step(&l, &b.words, 1, &mut None, Key::ArrowLeft), Some(4), "the next column is on the left");
    assert_eq!(step(&l, &b.words, 1, &mut None, Key::ArrowUp), Some(0));
}
