use super::super::bubble::{Bubble, Shape};
use super::super::panels::{Panel, Sheet as Page};
use super::super::{Depth, Effects, Look, Ring, Shadow};
use super::*;

const PAGE: Area = Area { x: 0, y: 0, w: 300, h: 200 };
const RED: Ink = [255, 0, 0, 255];
const BLUE: Ink = [0, 0, 255, 255];

fn block(words: &str) -> Block {
    let mut b = Block::new([40.0, 40.0], Look { size: 60.0, ..Look::default() });
    b.rewrite(words);
    b
}

fn drawn(t: &Lettering) -> Vec<[u8; 4]> {
    picture(t, PAGE, PAGE).chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect()
}

fn count(px: &[[u8; 4]], ink: Ink) -> usize {
    px.iter().filter(|p| **p == ink).count()
}

#[test]
fn letters_have_their_ink_and_their_outline() {
    let mut b = block("Hi");
    b.restyle(0..0, |s| s.look.ink = RED);
    let plain = drawn(&Lettering::of(b.clone()));
    assert!(count(&plain, RED) > 100);
    b.effects = Effects { rings: vec![Ring { ink: BLUE, width: 8.0 }], ..Effects::default() };
    let ringed = drawn(&Lettering::of(b));
    assert_eq!(count(&ringed, RED), count(&plain, RED), "the outline is behind the letters");
    assert!(count(&ringed, BLUE) > 100);
}

#[test]
fn hollow_letters_leave_the_middle_open() {
    let mut b = block("I");
    b.effects = Effects { fill: Fill::Hollow, rings: vec![Ring { ink: BLUE, width: 3.0 }], ..Effects::default() };
    let l = laid(&b);
    let px = drawn(&Lettering::of(b));
    let middle = (40.0 + l.size[0] / 2.0) as usize + 300 * (40.0 + l.lines[0].base / 1.6) as usize;
    assert_eq!(px[middle][3], 0);
    assert!(count(&px, BLUE) > 50);
}

#[test]
fn moving_a_block_moves_its_picture() {
    let mut b = block("Go");
    b.effects = Effects {
        shadow: Some(Shadow { ink: BLUE, at: [5.0, 5.0], blur: 4.0 }),
        depth: Some(Depth { ink: RED, angle: 45.0, length: 10.0 }),
        ..Effects::default()
    };
    let before = drawn(&Lettering::of(b.clone()));
    b.at = [57.0, 51.0];
    let after = drawn(&Lettering::of(b));
    for y in 0..180 {
        assert_eq!(before[y * 300..y * 300 + 280], after[(y + 11) * 300 + 17..(y + 11) * 300 + 297]);
    }
}

#[test]
fn the_area_holds_everything_drawn() {
    let mut b = block("Agy");
    b.effects = Effects {
        rings: vec![Ring { ink: BLUE, width: 6.0 }, Ring { ink: RED, width: 4.0 }],
        glow: Some(super::super::Glow { ink: RED, size: 10.0 }),
        shake: 100.0,
        rough: 50.0,
        ..Effects::default()
    };
    b.turn = 20.0;
    b.bubble = Some(Bubble::of(Shape::Shout));
    let t = Lettering::of(b);
    let a = area(&t, PAGE);
    for (i, p) in drawn(&t).iter().enumerate() {
        let (x, y) = ((i % 300) as i32, (i / 300) as i32);
        let inside = x >= a.x && y >= a.y && x < a.x + a.w && y < a.y + a.h;
        assert!(p[3] == 0 || inside, "{x} {y} {a:?}");
    }
}

/// Only the edge of a curve may differ, by a step the eye does not see: the rasterizer cuts curves where a picture ends.
#[test]
fn a_part_is_the_same_as_the_whole() {
    const STEP: u8 = 40;
    let mut b = block("Part");
    b.bubble = Some(Bubble::of(Shape::Cloud));
    b.at = [150.0, 100.0];
    let t = Lettering::of(b);
    let whole = drawn(&t);
    let part = Area { x: 60, y: 50, w: 90, h: 70 };
    let px = picture(&t, part, PAGE);
    let mut differ = 0;
    for (i, p) in px.chunks_exact(4).enumerate() {
        let q = whole[(50 + i / 90) * 300 + 60 + i % 90];
        differ += usize::from(p != q);
        assert!(p.iter().zip(q).all(|(a, b)| a.abs_diff(b) <= STEP), "{p:?} {q:?}");
    }
    assert!(differ < part.len() / 100, "{differ}");
}

#[test]
fn touching_bubbles_melt_into_one() {
    let bubble = |x: f32| {
        let mut b = block("oo");
        b.restyle(0..0, |s| s.look.size = 24.0);
        b.bubble = Some(Bubble { line: 4.0, ..Bubble::default() });
        b.at = [x, 100.0];
        b
    };
    let line = |px: &[[u8; 4]]| (0..300).filter(|x| px[100 * 300 + x] == [0, 0, 0, 255]).count();
    let mut one = Lettering::of(bubble(130.0));
    one.blocks[0].words.clear();
    one.blocks[0].mend();
    let alone = line(&drawn(&one));
    let mut two = one.clone();
    let mut other = two.blocks[0].clone();
    other.at[0] = 150.0;
    two.blocks.push(other);
    assert!(alone >= 6);
    assert_eq!(line(&drawn(&two)), alone, "no line where they meet");
}

#[test]
fn only_what_changed_is_drawn_again() {
    let mut a = block("one");
    a.at = [10.0, 10.0];
    let mut b = block("two");
    b.at = [10.0, 120.0];
    let old = Lettering { sheet: None, blocks: vec![a, b], stale: false };
    let mut new = old.clone();
    new.blocks[1].rewrite("too");
    let c = changed(&old, &new, PAGE);
    assert!(c.y > 90, "{c:?}");
    assert!(changed(&old, &old, PAGE).is_empty());
}

#[test]
fn panels_show_the_art_and_cover_the_rest() {
    let sheet = Page { panels: vec![Panel::rect([50.0, 50.0], [150.0, 150.0])], line: 4.0, ink: RED, ..Page::default() };
    let px = drawn(&Lettering { sheet: Some(sheet), blocks: vec![], stale: false });
    assert_eq!(px[100 * 300 + 100][3], 0);
    assert_eq!(px[100 * 300 + 50], RED);
    assert_eq!(px[10 * 300 + 10], [255; 4]);
}

#[test]
fn a_click_finds_the_block() {
    let mut b = block("two");
    b.at = [10.0, 120.0];
    let t = Lettering { sheet: None, blocks: vec![block("one"), b], stale: false };
    assert_eq!(block_at(&t, [50.0, 70.0]), Some(0));
    assert_eq!(block_at(&t, [20.0, 150.0]), Some(1));
    assert_eq!(block_at(&t, [290.0, 10.0]), None);
}
