use super::*;
use crate::gfx::lettering::layout::laid;
use crate::gfx::lettering::{Block, Look};

const SHAPES: [Shape; 8] =
    [Shape::Oval, Shape::Round, Shape::Caption, Shape::Cloud, Shape::Shout, Shape::Flash, Shape::Wavy, Shape::Electric];

#[test]
fn every_shape_holds_its_words() {
    let mut b = Block::new([0.0; 2], Look::default());
    b.rewrite("Hello there,\nstranger");
    let l = laid(&b);
    for shape in SHAPES {
        let bubble = Bubble::of(shape);
        let half = bubble.half(&l, b.size());
        assert!(half[0] >= l.size[0] / 2.0 && half[1] >= l.size[1] / 2.0, "{shape:?}");
        let parts = bubble.paths(&l, b.size(), [200.0, 200.0]);
        let r = parts.inside[0].bounds();
        assert!(r.width() >= l.size[0] && r.height() >= l.size[1], "{shape:?}");
        assert!(parts.line.is_some());
    }
}

#[test]
fn a_tail_reaches_its_tip() {
    let l = laid(&Block::new([0.0; 2], Look::default()));
    let mut b = Bubble::default();
    b.tails.push(Tail { tip: [0.0, 300.0], ..Tail::default() });
    let parts = b.paths(&l, 48.0, [0.0; 2]);
    let low = parts.inside.iter().map(|p| p.bounds().bottom()).fold(0.0, f32::max);
    assert!((low - 300.0).abs() < 3.0, "{low}");
}
