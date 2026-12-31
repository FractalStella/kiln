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
    assert_eq!((p.live.get(5, 7), p.live.get(6, 7)), ([255, 0, 0, 255], [0, 0, 0, 255]));
    assert_eq!(p.open(Map::Rough).get(5, 7), [40, 40, 40, 255]);
    assert_eq!(p.at(), 1);
}
#[test]
fn a_fill_covers_the_texels_of_the_triangles_it_is_given() {
    let (sheet, mut p) = (sheet(), painting([0, 0, 0, 255]));
    let texels = sheet.texels_of(|t| t < 2);
    p.live.begin();
    Inks { colour: true, ..Inks::default() }.fill(&texels, [9, 9, 9], &mut p);
    p.end_stroke();
    // The first half of the square lies on the right of the picture.
    assert_eq!((p.live.get(90, 64), p.live.get(20, 64)), ([9, 9, 9, 255], [0, 0, 0, 255]));
}
