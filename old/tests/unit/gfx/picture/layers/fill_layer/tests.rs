use super::super::{Edit, LayerKind};
use super::*;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

fn text(x: f32, y: f32, size: f32) -> super::super::TextLayer {
    use crate::gfx::lettering::{Block, Lettering, Look};
    Lettering::of(Block::new([x, y], Look { size, ..Look::default() }))
}

#[test]
fn a_resize_or_crop_moves_and_scales_fill_and_text_settings() {
    let mut s = Stack::default();
    s.list[0].fill = Some(Fill::pattern(Kind::Checker, RED, BLUE));
    s.list[0].text = Some(text(10.0, 20.0, 30.0));
    s.reframe((2.0, 2.0), (-5, 0));
    let (f, t) = (s.list[0].fill.unwrap(), s.list[0].text.clone().unwrap());
    assert_eq!((f.at, f.cell), ([-5, 0], CELL * 2));
    assert_eq!((t.blocks[0].at, t.blocks[0].size()), ([15.0, 40.0], 60.0));
}

