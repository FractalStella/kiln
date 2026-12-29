use super::*;
use crate::gfx::lettering::Look;

fn block(words: &str) -> Block {
    let mut b = Block::new([0.0; 2], Look { size: 20.0, ..Look::default() });
    b.rewrite(words);
    b
}

#[test]
fn lines_break_at_words() {
    let mut b = block("one two three four five");
    b.fit = Fit::Width(90.0);
    let l = laid(&b);
    assert!(l.lines.len() > 1);
    assert!(l.size[0] <= 90.5, "{:?}", l.size);
    for line in &l.lines[1..] {
        assert!(b.words[..line.range.start].ends_with(' '), "{:?}", line.range);
    }
}

#[test]
fn a_long_word_is_cut_rather_than_lost() {
    let mut b = block("incomprehensibilities");
    b.fit = Fit::Width(60.0);
    let l = laid(&b);
    assert!(l.lines.len() > 1);
    assert_eq!(l.lines.last().map(|l| l.range.end), Some(b.words.len()));
}

#[test]
fn a_bubbles_lines_are_longest_in_the_middle() {
    let mut b = block("the quick brown fox jumps over the lazy dog and runs far away from here");
    b.fit = Fit::Bubble;
    let l = laid(&b);
    assert!(l.lines.len() > 2);
    let most = l.widths.iter().copied().fold(0.0, f32::max);
    assert!(l.widths[0] < most || l.widths[l.widths.len() - 1] < most);
}

#[test]
fn a_click_finds_the_caret_it_shows() {
    let l = laid(&block("ab cd\nef"));
    for at in [0, 1, 3, 5, 6, 8] {
        let [a, b] = l.caret(at);
        assert_eq!(l.hit([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]), at);
    }
}

#[test]
fn columns_go_down_and_to_the_left() {
    let mut b = block("ab\ncd");
    b.column = true;
    let l = laid(&b);
    let (first, second) = (l.caret(0), l.caret(3));
    assert!(second[0][0] < first[0][0], "{first:?} {second:?}");
    assert!(l.caret(1)[0][1] > first[0][1]);
}

#[test]
fn an_empty_block_has_a_caret() {
    let l = laid(&block(""));
    let [a, b] = l.caret(0);
    assert!((b[1] - a[1]).abs() > 10.0, "{a:?} {b:?}");
}

#[test]
fn a_point_goes_out_and_back() {
    let mut b = block("hello");
    (b.at, b.turn) = ([40.0, 30.0], 33.0);
    let l = laid(&b);
    let place = Place::of(&b, &l);
    let p = place.back(place.flat([7.0, 9.0]));
    assert!((p[0] - 7.0).abs() < 0.01 && (p[1] - 9.0).abs() < 0.01);
}

#[test]
fn turning_keeps_the_middle() {
    let mut b = block("hello there");
    b.at = [100.0, 100.0];
    let middle = |b: &Block| {
        let l = laid(b);
        Place::of(b, &l).flat([l.size[0] / 2.0, l.size[1] / 2.0])
    };
    let before = middle(&b);
    in_place(&mut b, |b| b.turn = 90.0);
    let after = middle(&b);
    assert!((before[0] - after[0]).abs() < 0.01 && (before[1] - after[1]).abs() < 0.01);
}
