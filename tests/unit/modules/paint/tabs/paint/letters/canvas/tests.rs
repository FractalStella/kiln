use super::*;
use crate::gfx::lettering::bubble::Bubble;

fn block() -> Block {
    let mut b = Block::new([100.0, 100.0], Look { size: 20.0, ..Look::default() });
    b.rewrite("some words to break");
    b
}

#[test]
fn a_pulled_side_breaks_the_lines_and_keeps_the_other_side() {
    for (turn, align) in [(0.0, Align::Left), (0.0, Align::Right), (90.0, Align::Centre)] {
        let mut b = block();
        (b.turn, b.align) = (turn, align);
        let fixed = corner(&b, &laid(&b), [-1.0, 0.0]);
        let edge = corner(&b, &laid(&b), [1.0, 0.0]);
        let new = pulled(&b, [1.0, 0.0], [(fixed[0] + edge[0]) / 2.0, (fixed[1] + edge[1]) / 2.0]);
        assert!(matches!(new.fit, Fit::Width(_)));
        assert!(laid(&new).lines.len() > 1);
        let now = corner(&new, &laid(&new), [-1.0, 0.0]);
        // The frame grew downwards, so only the way along the line counts.
        let along = usize::from(turn != 0.0);
        assert!((now[along] - fixed[along]).abs() <= 1.0, "{turn} {align:?}: {now:?} {fixed:?}");
    }
}

#[test]
fn a_pulled_bubble_gets_wider() {
    let mut b = block();
    b.bubble = Some(Bubble::default());
    let half = frame(&b, &laid(&b)).1;
    let new = pulled(&b, [1.0, 0.0], [b.at[0] + half[0] * 2.0, b.at[1]]);
    assert!((frame(&new, &laid(&new)).1[0] - half[0] * 2.0).abs() < 0.1);
}

#[test]
fn a_press_on_bent_words_finds_the_letter() {
    let mut b = block();
    (b.warp, b.bend) = (Warp::Arc, 80.0);
    let l = laid(&b);
    let place = Place::of(&b, &l);
    let s = &l.stops[8];
    let line = &l.lines[s.line];
    let p = place.out(l.point(s.line, s.along, (line.down - line.up) / 2.0));
    assert_eq!(caret_at(&b, &l, p), s.at);
}
