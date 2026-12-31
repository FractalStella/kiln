use super::super::layers::Stack;
use super::super::soft::{Group, Stroke};
use super::*;
use crate::gfx::brush::kiln::Soft;
use crate::gfx::gfx3d::camera::{Cam, ViewName};
use crate::gfx::gfx3d::cast::Tri;
use glam::{Mat4, Vec3};

const VIEW: (i32, i32) = (200, 200);
const SIZE: i32 = 128;

/// A square seen from the front, its left half on the right of the picture and its right half on the left.
fn sheet() -> Sheet {
    let half = |x: f32, u: f32| {
        let at = |i: f32, j: f32| (Vec3::new(x + i, j * 2.0 - 1.0, 0.0), Vec2::new(u + i * 0.375, 1.0 - j));
        [[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)], [(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)]].map(|t| {
            let c = t.map(|(i, j)| at(i, j));
            Tri { at: c.map(|c| c.0), uv: c.map(|c| c.1) }
        })
    };
    Sheet::new([half(-1.0, 0.5625), half(0.0, 0.0625)].concat(), (SIZE, SIZE))
}

fn look(sheet: &Sheet, turned: Mat4) -> Look {
    let cam = Cam { view: ViewName::Front, target: Vec3::ZERO, ortho: 1.0, ..Cam::default() };
    Look::new(sheet, &[], &cam, VIEW, turned)
}

fn painting(colour: [u8; 4]) -> Painting {
    let (stack, live) = Stack::with_background(SIZE, SIZE, colour.repeat((SIZE * SIZE) as usize));
    Painting::new(stack, live)
}

/// Draws a level line over the view, in several moves, and lays each on the painting.
fn line(looks: &[Look], sheet: &Sheet, p: &mut Painting, inks: &Inks, (from, to): (f32, f32)) {
    let brush = Soft { size: 30.0, hardness: 1.0, opacity: 0.5, steady: 0.0, pressure_size: false, ..Soft::default() }.brush("test");
    let mut coat = Coat::new(VIEW);
    let mut s = Stroke::new(&brush, (from, 100.0), [255, 0, 0], [0; 3], false, false, &Group::new());
    s.blend_in(p.stack.blend);
    s.dab(&mut coat.over, (from, 100.0), 1.0, None);
    for k in 1..=10 {
        s.move_to(&mut coat.over, (from + (to - from) * k as f32 / 10.0, 100.0), 1.0, None, false);
        coat.lay(looks, sheet, p, inks);
    }
    s.finish(&mut coat.over, None);
    coat.lay(looks, sheet, p, inks);
    p.end_stroke();
}

/// The strength of the paint on row 64 at the picture's `x`.
fn at(p: &Painting, x: i32) -> u8 {
    p.live.get(x, 64)[3]
}

#[test]
fn a_stroke_is_as_strong_on_both_sides_of_a_seam_and_never_passes_its_opacity() {
    let sheet = sheet();
    let looks = [look(&sheet, Mat4::IDENTITY)];
    let mut p = painting([0; 4]);
    line(&looks, &sheet, &mut p, &Inks { colour: true, ..Inks::default() }, (30.0, 170.0));
    // The seam in the middle of the square: the right edge of its left half, the left edge of its right half.
    for x in [8, 9, 20, 100, 118, 119] {
        assert!((126..=129).contains(&at(&p, x)), "{x}: {}", at(&p, x));
        assert_eq!(p.live.get(x, 64)[..3], [255, 0, 0]);
    }
    assert!(at(&p, 7) > 120, "a little past the island");
    assert_eq!(p.live.get(20, 20), [0; 4]);
    assert!(p.undo());
    assert_eq!(at(&p, 20), 0);
}

#[test]
fn one_stroke_lays_down_colour_and_maps_and_an_eraser_takes_them_away() {
    let sheet = sheet();
    let looks = [look(&sheet, Mat4::IDENTITY)];
    let mut p = painting([0; 4]);
    let inks = Inks { colour: true, greys: [Some(40), None, Some(255)], erase: false };
    line(&looks, &sheet, &mut p, &inks, (30.0, 170.0));
    let rough = p.open(Map::Rough).get(20, 64);
    assert_eq!((&rough[..3], rough[3]), (&[40u8, 40, 40][..], at(&p, 20)));
    assert!(p.has(Map::Bumps) && !p.has(Map::Metal));
    line(&looks, &sheet, &mut p, &Inks { erase: true, ..inks }, (30.0, 170.0));
    assert!((62..=66).contains(&at(&p, 20)), "{}", at(&p, 20));
    assert!((62..=66).contains(&p.open(Map::Rough).get(20, 64)[3]));
}

#[test]
fn symmetry_paints_both_sides_alike() {
    let sheet = sheet();
    let looks = [look(&sheet, Mat4::IDENTITY), look(&sheet, Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)))];
    let mut p = painting([0; 4]);
    line(&looks, &sheet, &mut p, &Inks { colour: true, ..Inks::default() }, (120.0, 170.0));
    // 30 texels from the middle on each side.
    let (right, left) = (at(&p, 8 + 24), at(&p, 119 - 24));
    assert!(right > 120 && right.abs_diff(left) <= 1, "{right} {left}");
}

#[test]
fn a_line_drawn_again_elsewhere_leaves_nothing_behind_with_symmetry() {
    let sheet = sheet();
    let looks = [look(&sheet, Mat4::IDENTITY), look(&sheet, Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)))];
    let mut p = painting([0; 4]);
    let mut coat = Coat::new(VIEW);
    for row in [60, 140] {
        coat.over.revert();
        for x in 120..180 {
            for y in row - 5..row + 5 {
                coat.over.put(x, y, [255, 0, 0, 255]);
            }
        }
        coat.lay(&looks, &sheet, &mut p, &Inks { colour: true, ..Inks::default() });
    }
    let row = |y: i32| (0..SIZE).filter(|x| p.live.get(*x, y)[3] > 0).count();
    assert_eq!(row(60 * SIZE / 200), 0);
    assert!(row(140 * SIZE / 200) > 50);
}

#[test]
fn a_stroke_with_nothing_on_the_model_or_on_a_locked_layer_is_no_step() {
    let sheet = sheet();
    let looks = [look(&sheet, Mat4::IDENTITY)];
    let inks = Inks { colour: true, greys: [Some(40), None, None], erase: false };
    let mut p = painting([9, 9, 9, 255]);
    p.stack.track(true);
    let mut coat = Coat::new(VIEW);
    // Over the model, but with nothing in it.
    coat.over.dirty = Some(super::super::buf::Rect::new(50, 50, 50, 50));
    coat.lay(&looks, &sheet, &mut p, &inks);
    p.end_stroke();
    assert!(!p.has(Map::Rough) && p.stack.steps().0.is_empty());
    let k = p.stack.active;
    p.stack.list[k].lock_pixels = true;
    line(&looks, &sheet, &mut p, &inks, (30.0, 170.0));
    assert_eq!((at(&p, 20), p.has(Map::Rough)), (0, false));
}

#[test]
fn a_stroke_on_the_flat_picture_is_laid_pixel_for_pixel() {
    let mut p = painting([0, 0, 0, 255]);
    let mut coat = Coat::new((SIZE, SIZE));
    coat.over.put(5, 7, [255, 0, 0, 255]);
    let inks = Inks { colour: true, greys: [Some(40), None, None], erase: false };
    coat.lay_flat(&mut p, &inks);
    p.end_stroke();
    assert_eq!((p.live.get(5, 7), p.live.get(6, 7)), ([255, 0, 0, 255], [0; 4]));
    assert_eq!(p.open(Map::Rough).get(5, 7), [40, 40, 40, 255]);
    assert_eq!(p.at(), 1);
}
#[test]
fn a_stroke_on_the_flat_picture_keeps_to_the_texels_it_is_given() {
    let mut p = painting([0, 0, 0, 255]);
    let mut own = vec![false; (SIZE * SIZE) as usize];
    own[(7 * SIZE + 5) as usize] = true;
    let mut coat = Coat::new((SIZE, SIZE)).within(Some(Arc::new(own)));
    (5..8).for_each(|x| coat.over.put(x, 7, [255, 0, 0, 255]));
    coat.lay_flat(&mut p, &Inks { colour: true, greys: [None; 3], erase: false });
    assert_eq!((p.live.get(5, 7), p.live.get(6, 7)), ([255, 0, 0, 255], [0; 4]));
}
#[test]
fn a_fill_covers_the_texels_of_the_triangles_it_is_given() {
    let (sheet, mut p) = (sheet(), painting([0, 0, 0, 255]));
    let texels = sheet.texels_of(|t| t < 2);
    p.live.begin();
    Inks { colour: true, ..Inks::default() }.fill(&texels, [9, 9, 9], &mut p);
    p.end_stroke();
    // The first half of the square lies on the right of the picture.
    assert_eq!((p.live.get(90, 64), p.live.get(20, 64)), ([9, 9, 9, 255], [0; 4]));
}

#[test]
fn smudging_moves_the_paint_over_the_seam_and_leaves_the_rest_as_it_was() {
    let sheet = sheet();
    let look = look(&sheet, Mat4::IDENTITY);
    // Red on the left of the view, blue on the right, with a grain finer than the view shows.
    let grain = |x: i32, y: i32| 200 + ((x + y) % 2) as u8 * 20;
    let px = (0..SIZE * SIZE).flat_map(|i| {
        let (x, y) = (i % SIZE, i / SIZE);
        if x > SIZE / 2 { [grain(x, y), 0, 0, 255] } else { [0, 0, grain(x, y), 255] }
    });
    let mut p = Painting::new(Stack::default(), PixBuf::new(SIZE, SIZE, px.collect()));
    let was = p.live.px.clone();
    let mut coat = Coat::on_paint(VIEW, &look.places(&sheet), &p);
    let mut brush = crate::gfx::brush::kiln::find(crate::gfx::brush::kiln::SMUDGE).unwrap().clone();
    brush.vals.set(crate::gfx::brush::settings::key::SIZE, 30.0);
    assert!(Stroke::works_on_paint(&brush));
    let mut s = Stroke::new(&brush, (80.0, 100.0), [0; 3], [0; 3], false, false, &Group::new());
    s.dab(&mut coat.over, (80.0, 100.0), 1.0, None);
    for k in 1..=10 {
        s.move_to(&mut coat.over, (80.0 + 4.0 * k as f32, 100.0), 1.0, None, false);
        Coat::lay_sides(&mut [(&mut coat, &look)], &sheet, &mut p);
    }
    p.end_stroke();
    // The right half of the view begins at an eighth of the picture's left part.
    let seam = (SIZE as f32 * 0.0625) as i32 + 2;
    assert!(p.live.get(seam, SIZE / 2)[0] > 60, "red came over the seam: {:?}", p.live.get(seam, SIZE / 2));
    let at = |px: &[u8], x: i32, y: i32| px[((y * SIZE + x) * 4) as usize..][..4].to_vec();
    for x in 0..SIZE {
        assert_eq!(at(&p.live.px, x, 20), at(&was, x, 20), "what the brush did not reach");
    }
    assert!(p.live.px.chunks(4).all(|c| c[3] >= 254), "nothing got see-through");
}

#[test]
fn softening_the_edge_of_the_model_takes_up_nothing_see_through() {
    let sheet = sheet();
    // Half as large as the view, so the brush goes past its edge.
    let look = look(&sheet, Mat4::from_scale(Vec3::splat(0.5)));
    let mut p = Painting::new(Stack::default(), PixBuf::new(SIZE, SIZE, [90, 60, 30, 255].repeat((SIZE * SIZE) as usize)));
    let mut coat = Coat::on_paint(VIEW, &look.places(&sheet), &p);
    let mut brush = crate::gfx::brush::kiln::find(crate::gfx::brush::kiln::BLUR).unwrap().clone();
    brush.vals.set(crate::gfx::brush::settings::key::SIZE, 40.0);
    let mut s = Stroke::new(&brush, (50.0, 60.0), [0; 3], [0; 3], false, false, &Group::new());
    s.dab(&mut coat.over, (50.0, 60.0), 1.0, None);
    s.move_to(&mut coat.over, (50.0, 140.0), 1.0, None, false);
    s.finish(&mut coat.over, None);
    Coat::lay_sides(&mut [(&mut coat, &look)], &sheet, &mut p);
    for c in p.live.px.chunks(4) {
        assert!(c[0].abs_diff(90) <= 1 && c[1].abs_diff(60) <= 1 && c[2].abs_diff(30) <= 1 && c[3] >= 254, "{c:?}");
    }
}
#[test]
fn a_side_that_changes_nothing_leaves_what_the_other_did() {
    let sheet = sheet();
    let looks = [look(&sheet, Mat4::IDENTITY), look(&sheet, Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)))];
    let mut p = painting([0; 4]);
    p.live.px = vec![100; (SIZE * SIZE * 4) as usize];
    let mut coats = looks.each_ref().map(|l| Coat::on_paint(VIEW, &l.places(&sheet), &p));
    let area = Rect::new(80, 80, 40, 40);
    for (x, y) in (80..120).flat_map(|y| (80..120).map(move |x| (x, y))) {
        coats[0].over.put(x, y, [200, 0, 0, 255]);
    }
    coats[1].over.dirty = Some(area);
    let [a, b] = &mut coats;
    Coat::lay_sides(&mut [(a, &looks[0]), (b, &looks[1])], &sheet, &mut p);
    assert_eq!(p.live.get(9, 64), [200, 0, 0, 255]);
}
#[test]
fn a_change_goes_on_paint_of_another_strength() {
    // From half see-through grey to a full one, on a texel that was full already.
    let change = [64.0, 64.0, 64.0, 127.0];
    assert_eq!(changed([128, 128, 128, 255], change, false), [128, 128, 128, 255]);
    // Under alpha lock the plain colour changes, however faint it is.
    assert_eq!(changed([10, 10, 10, 20], [50.0, 0.0, 250.0, 0.0], true), [60, 10, 255, 20]);
}
#[test]
fn a_blend_gives_each_texel_its_own_colour_from_what_was_there() {
    let mut p = painting([0, 0, 0, 255]);
    p.live.px = [0, 0, 0, 255].repeat((SIZE * SIZE) as usize);
    p.live.begin();
    let spots = [(0, Vec2::new(0.0, 0.0)), (1, Vec2::new(1.0, 0.0))];
    let inks = Inks { colour: true, ..Inks::default() };
    // Twice, as a drag does: the second starts from what was there before.
    for colour in [[9, 9, 9, 255], [200, 0, 0, 255]] {
        inks.blend(&spots, |at| if at.x > 0.5 { colour } else { [0; 4] }, &mut p);
    }
    assert_eq!((p.live.get(0, 0), p.live.get(1, 0)), ([0, 0, 0, 255], [200, 0, 0, 255]));
}

#[test]
fn a_layer_made_from_a_coat_alone_has_nothing_of_before() {
    let sheet = sheet();
    let mut p = painting([0; 4]);
    let inks = |greys| Inks { colour: true, greys, erase: false };
    let from = Mat4::from_translation(Vec3::ZERO);
    let square = |c: [u8; 4]| {
        let mut coat = Coat::new((8, 8));
        (0..64).for_each(|i| coat.over.put(i % 8, i / 8, c));
        coat
    };
    let look = Look::flat(&sheet, from, Vec2::splat(0.25), 0.1, (8, 8), Mat4::IDENTITY);
    let painted = |p: &Painting| p.live.px.chunks(4).filter(|c| c[3] > 0).count();
    square([255, 0, 0, 255]).lay_alone(Some((&[look], &sheet)), &mut p, &inks([Some(90), None, None]));
    p.end_stroke();
    let first = painted(&p);
    assert!(first > 0 && p.live.px.chunks(4).all(|c| c[3] == 0 || c[0] > 250));
    // Half as big, green, and without the grey: the old square is gone from the colour and from the map.
    let look = Look::flat(&sheet, from, Vec2::splat(0.125), 0.1, (8, 8), Mat4::IDENTITY);
    square([0, 255, 0, 255]).lay_alone(Some((&[look], &sheet)), &mut p, &inks([None; 3]));
    p.end_stroke();
    let second = painted(&p);
    assert!(second > 0 && second * 3 < first, "{second} of {first}");
    assert!(p.live.px.chunks(4).all(|c| c[3] == 0 || c[1] > 250));
    assert!(p.is_open(Map::ALL[0]) && p.open(Map::ALL[0]).px.chunks(4).all(|c| c[3] == 0));
}
