use super::*;
use crate::gfx::gfx3d::mesh::{layers::*, tests::*};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Another object: where it stands, and its mesh.
struct Beside(Mat4, Mesh);
impl Others<u32> for Beside {
    fn place(&self, id: u32) -> Option<Mat4> {
        (id == 7).then_some(self.0)
    }
    fn body(&self, id: u32) -> Option<(Mesh, Vec<i32>)> {
        (id == 7).then(|| (self.1.clone(), vec![3]))
    }
}
fn alone() -> Beside {
    Beside(Mat4::IDENTITY, Mesh::default())
}
fn apply(m: &Mesh, modifier: Modifier<u32>) -> Mesh {
    let out = modifier.apply(m, &alone()).unwrap();
    assert_eq!(out.faults(), Vec::<String>::new());
    out
}
fn size(m: &Mesh) -> Vec3 {
    let (low, high) = m.bounds().unwrap();
    high - low
}
fn volume(m: &Mesh) -> f32 {
    let fan = |f: u32| {
        let p: Vec<Vec3> = m.face(f).iter().map(|p| m.point(*p)).collect();
        (1..p.len() - 1).map(|i| p[0].dot(p[i].cross(p[i + 1])) / 6.0).sum::<f32>()
    };
    (0..m.face_count() as u32).map(fan).sum()
}
const HALF: Modifier<u32> = Modifier::Mirror { axes: [true, false, false], about: None, merge: Some(0.001) };

#[test]
fn a_mirrored_half_joins_in_the_middle_and_looks_out() {
    let open = cube().placed(Mat4::from_translation(Vec3::ONE - cube().bounds().unwrap().1));
    let shift = -open.bounds().unwrap().0.x;
    let half = open.placed(Mat4::from_translation(Vec3::X * shift));
    let face = (0..6).find(|f| half.face_normal(*f).x < -0.9).unwrap();
    let mut draft = crate::gfx::gfx3d::mesh::draft::Draft::new(&half);
    draft.remove_face(face);
    let half = draft.finish().mesh;
    let whole = apply(&half, HALF);
    closed(&whole);
    assert_eq!(sizes(&whole), (12, 20, 10));
    assert!(volume(&whole) > 0.0);
    let apart = apply(&half, Modifier::Mirror { axes: [true, false, false], about: None, merge: None });
    assert_eq!(apart.points().len(), 16);
}
#[test]
fn a_mirror_can_stand_at_another_object() {
    let m = grid(1, 1);
    let about = Modifier::Mirror { axes: [true, false, false], about: Some(7), merge: None };
    let out = about.apply(&m, &Beside(Mat4::from_translation(Vec3::X * 5.0), Mesh::default())).unwrap();
    assert!((out.bounds().unwrap().1.x - (10.0 - m.bounds().unwrap().0.x)).abs() < 1e-5);
    let gone = Modifier::Mirror { axes: [true, false, false], about: Some(8), merge: None };
    assert_eq!(gone.apply(&m, &alone()).unwrap_err(), Trouble::NoObject);
}
#[test]
fn copies_stand_in_a_row_and_join() {
    let row = Row::Line { sizes: [1.0, 0.0, 0.0], distance: [0.0; 3] };
    let out = apply(&grid(1, 1), Modifier::Array { count: 3, row, about: None, merge: Some(0.001) });
    assert_eq!(sizes(&out), sizes(&grid(3, 1)));
    let one = apply(&grid(1, 1), Modifier::Array { count: 0, row, about: None, merge: None });
    assert_eq!(sizes(&one), sizes(&grid(1, 1)), "never none");
}
#[test]
fn copies_around_an_axis_are_spread_evenly() {
    let block = cube().placed(Mat4::from_translation(Vec3::X * 10.0));
    let around = |turn| Row::Around { axis: Axis::Y, turn };
    let ring = apply(&block, Modifier::Array { count: 4, row: around(TAU), about: None, merge: None });
    let (low, high) = ring.bounds().unwrap();
    assert!((low.x + high.x).abs() < 1e-4 && (low.z + high.z).abs() < 1e-4, "{low} {high}");
    let half = apply(&block, Modifier::Array { count: 3, row: around(PI), about: None, merge: None });
    assert!((size(&half).x - size(&ring).x).abs() < 1e-4, "the last one stands at the end of the turn");
}
#[test]
fn a_bevel_takes_only_what_folds_enough() {
    let bevel = |on| Modifier::Bevel { width: 0.1, segments: 1, shape: 0.5, clamp: true, on };
    let round = apply(&cube(), bevel(BevelOn::Angle(0.5)));
    closed(&round);
    assert_eq!(round.face_count(), 6 + 12 + 8);
    assert_eq!(sizes(&apply(&cube(), bevel(BevelOn::Angle(2.0)))), sizes(&cube()));
    assert_eq!(sizes(&apply(&cube(), bevel(BevelOn::Weight))), sizes(&cube()));
    let mut one = cube();
    one.layer_mut(BEVEL, "")[0] = 0.5;
    assert_eq!(apply(&one, bevel(BevelOn::Weight)).face_count(), 7);
}
#[test]
fn subdivision_rounds_a_cube_and_keeps_creases() {
    let level = |m: &Mesh, levels| apply(m, Modifier::Subdivision { levels });
    let one = level(&cube(), 1);
    closed(&one);
    assert_eq!(sizes(&one), (26, 48, 24));
    assert!(volume(&one) < volume(&cube()) * 0.8 && volume(&one) > 0.0);
    assert_eq!(level(&cube(), 3).face_count(), 6 * 64);
    let mut hard = cube();
    hard.layer_mut(CREASE, "").fill(1.0);
    assert!((volume(&level(&hard, 2)) - volume(&cube())).abs() < 1e-4, "edges, corners and flat faces stay");
}
#[test]
fn subdivision_keeps_corners_of_a_sheet_and_its_picture() {
    let mut sheet = grid(1, 1);
    let at: Vec<[f32; 2]> = sheet.face(0).iter().map(|p| [sheet.point(*p).x, sheet.point(*p).z]).collect();
    sheet.layer_mut(UV, "").copy_from_slice(&at);
    let out = apply(&sheet, Modifier::Subdivision { levels: 1 });
    let uv = out.layer(UV, "").unwrap();
    let middle = (0..out.corner_count()).filter(|c| uv[*c] == [0.5, 0.5]).count();
    assert_eq!(middle, 4, "the four faces meet in the middle of the picture");
}
#[test]
fn a_sheet_gets_a_thickness() {
    let thick = |side, rim| Modifier::Solidify { thickness: 0.2, side, even: true, rim };
    let sheet = grid(2, 1);
    let out = apply(&sheet, thick(-1.0, true));
    closed(&out);
    assert_eq!(out.face_count(), 2 * 2 + 6);
    assert!((volume(&out) - 0.4).abs() < 1e-5, "{}", volume(&out));
    assert_eq!(apply(&sheet, thick(0.0, false)).face_count(), 4);
    let shell = apply(&cube(), thick(1.0, true));
    assert!((size(&shell) - size(&cube()) - Vec3::splat(0.4)).abs().max_element() < 1e-4, "walls are as thick as asked");
    let wrong_way = Modifier::Solidify { thickness: -0.2, side: -1.0, even: true, rim: true };
    assert!(volume(&apply(&sheet, wrong_way)) > 0.0, "looks out all the same");
}
#[test]
fn deforming_leaves_the_near_end_alone() {
    let tower = apply(
        &cube().placed(Mat4::from_translation(-cube().bounds().unwrap().0)),
        Modifier::Array { count: 10, row: Row::Line { sizes: [0.0, 1.0, 0.0], distance: [0.0; 3] }, about: None, merge: Some(0.001) },
    );
    let (height, wide) = (size(&tower).y, size(&tower).x);
    for how in [Bend::Twist, Bend::Taper, Bend::Bend] {
        let out = apply(&tower, Modifier::Deform { how, axis: Axis::Y, amount: FRAC_PI_2, from: 0.0, to: 1.0 });
        for (old, new) in tower.points().iter().zip(out.points()).filter(|(old, _)| old.y == 0.0) {
            assert!(old.distance(*new) < 1e-4, "{how:?} {old} {new}");
        }
        let top = tower.points().iter().position(|p| *p == Vec3::new(0.0, height, 0.0)).unwrap();
        let radius = height / FRAC_PI_2;
        let to = if how == Bend::Bend { Vec3::new(0.0, radius, radius) } else { Vec3::Y * height };
        assert!(out.points()[top].distance(to) < 1e-3, "{how:?} {}", out.points()[top]);
    }
    let taper = apply(&tower, Modifier::Deform { how: Bend::Taper, axis: Axis::Y, amount: 1.0, from: 0.0, to: 0.5 });
    assert!((size(&taper).x - wide * 2.0).abs() < 1e-4);
}
#[test]
fn a_slip_on_a_slider_is_refused() {
    let row = Row::Line { sizes: [1.0, 0.0, 0.0], distance: [0.0; 3] };
    for modifier in [Modifier::Subdivision { levels: 40 }, Modifier::Array { count: u32::MAX, row, about: None, merge: None }] {
        assert_eq!(modifier.apply(&cube(), &alone()).unwrap_err(), Trouble::TooBig);
    }
}
#[test]
fn nothing_breaks_on_an_empty_mesh() {
    let row = Row::Line { sizes: [1.0, 0.0, 0.0], distance: [0.0; 3] };
    let on = BevelOn::Angle(0.5);
    let empty = Mesh::new::<&[u32]>(vec![], &[], []).0;
    for modifier in [
        HALF,
        Modifier::Array { count: 3, row, about: None, merge: Some(0.1) },
        Modifier::Bevel { width: 0.1, segments: 2, shape: 0.5, clamp: true, on },
        Modifier::Subdivision { levels: 2 },
        Modifier::Solidify { thickness: 0.1, side: 0.0, even: true, rim: true },
        Modifier::Triangulate,
        Modifier::Weld { distance: 0.1 },
        Modifier::Smooth { share: 0.5, times: 3 },
        Modifier::Deform { how: Bend::Bend, axis: Axis::Z, amount: 1.0, from: 0.0, to: 1.0 },
    ] {
        assert_eq!(sizes(&apply(&empty, modifier)), (0, 0, 0));
    }
}

fn boolean(m: &Mesh, op: BoolOp, by: &Mesh, place: Mat4) -> Result<Mesh, Trouble> {
    let out = Modifier::Boolean { op, with: Some(7) }.apply(m, &Beside(place, by.clone()))?;
    assert_eq!(out.faults(), Vec::<String>::new());
    Ok(out)
}
/// A cube of one metre, its middle at the origin.
fn block(size: Vec3) -> Mesh {
    let (low, high) = cube().bounds().unwrap();
    cube().placed(Mat4::from_scale(size / (high - low)) * Mat4::from_translation(-(low + high) / 2.0))
}
#[test]
fn a_corner_cut_out_leaves_whole_sides() {
    let place = Mat4::from_translation(Vec3::splat(0.5));
    for (op, size, faces) in [(BoolOp::Subtract, 1.0 - 0.125, 9), (BoolOp::Union, 2.0 - 0.125, 12), (BoolOp::Intersect, 0.125, 6)] {
        let out = boolean(&block(Vec3::ONE), op, &block(Vec3::ONE), place).unwrap();
        closed(&out);
        assert!((volume(&out) - size).abs() < 1e-5, "{op:?} {}", volume(&out));
        assert_eq!(out.face_count(), faces, "{op:?}");
    }
}
#[test]
fn a_hole_goes_right_through() {
    let bore = block(Vec3::new(0.5, 3.0, 0.5));
    let mut block = block(Vec3::ONE);
    block.layer_mut(SHARP, "").fill(true);
    let out = boolean(&block, BoolOp::Subtract, &bore, Mat4::from_rotation_y(0.3)).unwrap();
    closed(&out);
    assert!((volume(&out) - 0.75).abs() < 1e-4, "{}", volume(&out));
    assert!(out.face_count() <= 4 + 4 + 2 * 4, "{}: a side with a hole is a few faces, not slivers", out.face_count());
    assert_eq!(out.points().len(), 16);
    assert_eq!(out.layer(SHARP, "").unwrap().iter().filter(|s| **s).count(), 12, "the old edges are still sharp");
    let slots = out.layer(MATERIAL, "").unwrap();
    assert_eq!(slots.iter().filter(|s| **s == 3).count(), 4, "the hole has the material of what cut it");
}
#[test]
fn round_things_cut_cleanly() {
    let ball = apply(&block(Vec3::ONE), Modifier::Subdivision { levels: 3 });
    for turn in [0.0, 0.2, 0.7853981] {
        let place = Mat4::from_translation(Vec3::new(0.5, 0.3, 0.0)) * Mat4::from_rotation_x(turn);
        let [cut, all, shared] = [BoolOp::Subtract, BoolOp::Union, BoolOp::Intersect].map(|op| {
            let out = boolean(&block(Vec3::ONE), op, &ball, place).unwrap();
            closed(&out);
            volume(&out)
        });
        assert!((cut + shared - 1.0).abs() < 1e-3, "{turn}: {cut} {shared}");
        assert!((all - cut - volume(&ball)).abs() < 1e-3, "{turn}: {all}");
    }
}
#[test]
fn a_boolean_with_nothing_shared() {
    let (block, far) = (block(Vec3::ONE), Mat4::from_translation(Vec3::X * 9.0));
    assert_eq!(sizes(&boolean(&block, BoolOp::Subtract, &block, far).unwrap()), sizes(&block));
    assert_eq!(boolean(&block, BoolOp::Union, &block, far).unwrap().face_count(), 12);
    assert_eq!(sizes(&boolean(&block, BoolOp::Intersect, &block, far).unwrap()), (0, 0, 0));
    assert_eq!(boolean(&block, BoolOp::Subtract, &grid(1, 1), far).unwrap_err(), Trouble::OpenOther);
    assert_eq!(boolean(&grid(1, 1), BoolOp::Union, &block, far).unwrap_err(), Trouble::Open);
}
#[test]
fn odd_places_leave_no_gaps() {
    // The last one has a ball whose points almost touch a side: the two used to disagree about where they meet.
    for i in (0..40u32).chain([198]) {
        let share = |k: u32| ((i * 7919 + k * 104_729) % 1000) as f32 / 1000.0;
        let by = match i % 5 {
            0 => block(Vec3::new(0.3, 2.0, 0.4)),
            _ => apply(&block(Vec3::ONE), Modifier::Subdivision { levels: 1 + i % 4 }),
        };
        let turn = if i % 3 == 0 { Mat4::IDENTITY } else { Mat4::from_rotation_x(share(4)) * Mat4::from_rotation_z(share(5)) };
        let place = Mat4::from_translation(Vec3::new(share(1), share(2), share(3)) - 0.5) * turn;
        for op in [BoolOp::Subtract, BoolOp::Union, BoolOp::Intersect] {
            let out = boolean(&block(Vec3::ONE), op, &by, place).unwrap();
            // Every side of a face has one that runs the other way. A solid may touch itself along an edge, with four.
            let mut runs = std::collections::HashMap::new();
            for (a, b) in (0..out.face_count() as u32).flat_map(|f| {
                let points = out.face(f);
                points.iter().zip(points.iter().cycle().skip(1))
            }) {
                *runs.entry((*a.min(b), *a.max(b))).or_insert(0) += if a < b { 1 } else { -1 };
            }
            assert!(runs.values().all(|n| *n == 0), "{i} {op:?}");
        }
    }
}
#[test]
fn loose_parts_of_the_cutter_are_left_behind() {
    let with_edge = Mesh::joined(
        &[(&block(Vec3::ONE), Mat4::IDENTITY), (&crate::gfx::gfx3d::mesh::shapes::Shape::Edge { length: 1.0 }.mesh(), Mat4::IDENTITY)],
        |_, s| s,
    );
    let place = Mat4::from_translation(Vec3::splat(0.5));
    let cut = |by: &Mesh| sizes(&boolean(&block(Vec3::ONE), BoolOp::Subtract, by, place).unwrap());
    assert_eq!(cut(&with_edge), cut(&block(Vec3::ONE)));
}
