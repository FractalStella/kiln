use super::super::{Edit, LayerKind};
use super::*;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

fn at(px: &[u8], w: usize, x: usize, y: usize) -> [u8; 4] {
    let i = (y * w + x) * 4;
    [px[i], px[i + 1], px[i + 2], px[i + 3]]
}

#[test]
fn solid_fill_is_one_colour() {
    let px = paint(&Fill::solid(RED), 5, 3);
    assert_eq!(px.len(), 5 * 3 * 4);
    assert!(px.chunks(4).all(|c| c == &RED[..]));
}

#[test]
fn checker_alternates_cells() {
    let f = Fill { kind: Kind::Checker, ink: RED, paper: BLUE, cell: 2, at: [0, 0] };
    let px = paint(&f, 4, 4);
    assert_eq!(at(&px, 4, 0, 0), RED);
    assert_eq!(at(&px, 4, 2, 0), BLUE);
    assert_eq!(at(&px, 4, 0, 2), BLUE);
    assert_eq!(at(&px, 4, 2, 2), RED);
}

#[test]
fn stripes_and_grid_use_the_cell_size() {
    let s = paint(&Fill { kind: Kind::Stripes, ink: RED, paper: BLUE, cell: 2, at: [0, 0] }, 2, 4);
    assert_eq!(at(&s, 2, 0, 1), RED);
    assert_eq!(at(&s, 2, 0, 2), BLUE);
    let g = paint(&Fill { kind: Kind::Grid, ink: RED, paper: BLUE, cell: 10, at: [0, 0] }, 10, 10);
    assert_eq!(at(&g, 10, 0, 5), RED);
    assert_eq!(at(&g, 10, 5, 5), BLUE);
}

#[test]
fn settings_survive_json() {
    let f = Fill { kind: Kind::Dots, ink: RED, paper: BLUE, cell: 7, at: [0, 0] };
    assert_eq!(Fill::from_json(&f.json()), Some(f));
    assert_eq!(Fill::from_json(&serde_json::Value::Null), None);
}

#[test]
fn fill_layer_adds_and_rasterizes() {
    let mut live = PixBuf::new(4, 4, [0u8; 64].to_vec());
    let mut s = Stack::default();
    s.add_fill(&mut live, Fill::solid(RED));
    assert_eq!(s.list[s.active].fill, Some(Fill::solid(RED)));
    assert_eq!(&s.flat(&live)[0..4], &RED[..]);
    s.rasterize();
    assert!(s.list[s.active].fill.is_none());
    assert_eq!(s.list[s.active].kind(), LayerKind::Pixels);
    assert_eq!(s.why_not(Edit::Paint), None);
}

#[test]
fn refill_changes_pixels_and_ignores_plain_layers() {
    let mut live = PixBuf::new(4, 4, [0u8; 64].to_vec());
    let mut s = Stack::default();
    s.refill(&mut live, Fill::solid(BLUE), true);
    assert!(live.px.iter().all(|b| *b == 0));
    s.add_fill(&mut live, Fill::solid(RED));
    s.refill(&mut live, Fill::solid(BLUE), true);
    assert_eq!(&live.px[0..4], &BLUE[..]);
}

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

#[test]
fn a_moved_pattern_starts_where_its_first_cell_went() {
    let f = Fill { kind: Kind::Checker, ink: RED, paper: BLUE, cell: 2, at: [-1, 0] };
    let px = paint(&f, 4, 1);
    assert_eq!(at(&px, 4, 0, 0), RED, "the cell that started at -1 still covers x 0");
    assert_eq!(at(&px, 4, 1, 0), BLUE);
}
