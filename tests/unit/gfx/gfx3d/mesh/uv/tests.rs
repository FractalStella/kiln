use super::{
    arrange::{LineUp, align},
    pack::Pack,
    project::Around,
    unwrap::Way,
    *,
};
use crate::gfx::gfx3d::mesh::{
    layers::{PINNED, SEAM},
    shapes::Shape,
    tests::cube,
};
use glam::Vec3;

fn all(m: &Mesh) -> BTreeSet<u32> {
    (0..m.face_count() as u32).collect()
}
fn unwrapped(m: &Mesh, lean: Option<f32>, way: Way) -> (Vec<Vec2>, usize) {
    let mut places = vec![Vec2::ZERO; m.corner_count()];
    let parts = m.unwrap(&mut places, &all(m), lean, way, &Pack::default());
    (places, parts)
}
/// The mean of a value for each face.
fn mean(values: &[f32]) -> f32 {
    values.iter().sum::<f32>() / values.len() as f32
}
fn cut(m: &mut Mesh, is_cut: impl Fn(Vec3, Vec3) -> bool) {
    let cuts: Vec<bool> = m.edges().iter().map(|(a, b)| is_cut(m.point(*a), m.point(*b))).collect();
    m.layer_mut(SEAM, "").copy_from_slice(&cuts);
}

#[test]
fn a_box_without_seams_becomes_six_squares() {
    let m = cube();
    let (places, parts) = unwrapped(&m, None, Way::Angles);
    let report = m.uv_report(&places);
    assert_eq!((parts, report.islands), (6, 6));
    assert!(report.overlapping.is_empty() && report.outside.is_empty(), "{report:?}");
    assert!(report.used > 0.6, "{}", report.used);
    assert!(m.uv_stretch(&places).iter().all(|s| *s < 0.01));
}
#[test]
fn seams_say_where_a_tube_opens() {
    let mut m = Shape::Cylinder { radius: 0.5, height: 2.0, sides: 24, filled: true }.mesh();
    // Around both lids, and once along the side.
    let start = m.point(0);
    let along = |p: Vec3| (p.x - start.x).abs() < 1e-4 && (p.z - start.z).abs() < 1e-4;
    cut(&mut m, |a, b| (a.y - b.y).abs() < 1e-4 && a.x.hypot(a.z) > 0.4 && b.x.hypot(b.z) > 0.4 || along(a) && along(b));
    for way in [Way::Angles, Way::Sizes] {
        let (places, parts) = unwrapped(&m, None, way);
        assert_eq!((parts, m.uv_islands(&places).len()), (3, 3), "{way:?}");
        let report = m.uv_report(&places);
        assert!(report.overlapping.is_empty() && report.outside.is_empty(), "{way:?}");
        assert!(m.uv_stretch(&places).iter().all(|s| *s < 0.02), "{way:?}: a tube lies flat as it is");
    }
}
#[test]
fn every_shape_unwraps_without_overlaps() {
    for shape in Shape::ALL {
        let m = shape.mesh();
        if m.face_count() == 0 {
            continue;
        }
        for (lean, way) in [(None, Way::Angles), (None, Way::Sizes), (Some(0.8), Way::Angles)] {
            let (places, _) = unwrapped(&m, lean, way);
            assert!(places.iter().all(|p| p.is_finite()), "{shape:?}");
            let report = m.uv_report(&places);
            assert!(report.outside.is_empty(), "{shape:?} {way:?}");
            // A face or two may touch at a cell's width.
            assert!(report.overlapping.len() * 50 <= m.face_count(), "{shape:?} {way:?}: {}", report.overlapping.len());
            assert!(mean(&m.uv_stretch(&places)) < 0.2, "{shape:?} {way:?}: {}", mean(&m.uv_stretch(&places)));
        }
    }
}
#[test]
fn pinned_corners_stay() {
    let mut m = Shape::Grid { size: 1.0, across: 4, deep: 4 }.mesh();
    let mut places: Vec<Vec2> = (0..m.corner_count()).map(|c| Vec2::splat(c as f32 * 0.001)).collect();
    let held = [0, m.corner_count() - 1];
    (places[held[0]], places[held[1]]) = (Vec2::new(2.0, 2.0), Vec2::new(3.0, 2.5));
    held.iter().for_each(|c| m.layer_mut(PINNED, "")[*c] = true);
    m.unwrap(&mut places, &all(&m), None, Way::Angles, &Pack::default());
    assert!(places[held[0]].abs_diff_eq(Vec2::new(2.0, 2.0), 1e-4) && places[held[1]].abs_diff_eq(Vec2::new(3.0, 2.5), 1e-4));
    assert!(m.uv_stretch(&places).iter().all(|s| *s < 0.02), "the rest follows");
}
#[test]
fn packing_leaves_the_space_asked_for() {
    let m = cube();
    let (mut places, _) = unwrapped(&m, None, Way::Angles);
    let how = Pack { margin: 0.05, turn: true };
    m.pack_uv(&mut places, &all(&m), &how, true);
    let islands = m.uv_islands(&places);
    let boxes: Vec<(Vec2, Vec2)> =
        islands.iter().map(|i| bounds(i.iter().flat_map(|f| m.corners(*f)).map(|c| places[c])).unwrap()).collect();
    for (i, a) in boxes.iter().enumerate() {
        assert!(a.0.min_element() > 0.049 && a.1.max_element() < 0.951, "{a:?}");
        for b in &boxes[i + 1..] {
            let apart = (b.0 - a.1).max(a.0 - b.1).max_element();
            assert!(apart > 0.045, "{apart}");
        }
    }
}
#[test]
fn projections_fill_the_sheet_and_mirror_nothing() {
    let m = Shape::Ball { radius: 1.0, sides: 16, rings: 8 }.mesh();
    let mut places = vec![Vec2::ZERO; m.corner_count()];
    for around in [Around::Box, Around::Cylinder, Around::Sphere] {
        m.project(&mut places, &all(&m), around);
        assert!(all(&m).iter().all(|f| m.uv_area(&places, *f) > -1e-6), "{around:?}");
        let (low, high) = bounds(places.iter().copied()).unwrap();
        assert!(low.y > -1e-4 && high.y < 1.0001 && high.y - low.y > 0.7, "{around:?} {low} {high}");
    }
    m.project_from(&mut places, &all(&m), |p| Vec2::new(p.x, p.y) * 40.0);
    let (low, high) = bounds(places).unwrap();
    assert!(low.abs_diff_eq(Vec2::ZERO, 1e-4) && high.abs_diff_eq(Vec2::ONE, 1e-4));
}
#[test]
fn quads_follow_the_first_in_even_rows() {
    let m = Shape::Grid { size: 1.0, across: 5, deep: 5 }.mesh();
    let mut places = vec![Vec2::ZERO; m.corner_count()];
    let square = [Vec2::ZERO, Vec2::X * 0.1, Vec2::splat(0.1), Vec2::Y * 0.1];
    m.corners(12).zip(square).for_each(|(c, p)| places[c] = p);
    assert_eq!(m.follow_quads(&mut places, &all(&m), 12), 25);
    assert_eq!(m.uv_islands(&places).len(), 1);
    assert!(all(&m).iter().all(|f| (m.uv_area(&places, *f) - 0.01).abs() < 1e-5));
}
#[test]
fn stitching_brings_an_island_back() {
    let m = Shape::Grid { size: 1.0, across: 2, deep: 1 }.mesh();
    let whole = m.uv_places(crate::gfx::gfx3d::mesh::shapes::FIRST_UV);
    let mut places = whole.clone();
    // The second face goes elsewhere, turned and smaller.
    m.corners(1).for_each(|c| places[c] = Vec2::from_angle(1.0).rotate(places[c]) * 0.5 + Vec2::splat(3.0));
    assert_eq!(m.uv_islands(&places).len(), 2);
    let middle = m.corners(0).filter(|c| m.face(1).contains(&m.corner_point(*c as u32))).map(|c| c as u32).collect();
    assert_eq!(m.stitch(&mut places, &middle), 1);
    assert!(places.iter().zip(&whole).all(|(a, b)| a.abs_diff_eq(*b, 1e-4)));
}
#[test]
fn a_bent_row_gets_straight() {
    let m = Shape::Grid { size: 1.0, across: 4, deep: 1 }.mesh();
    let mut places = m.uv_places(crate::gfx::gfx3d::mesh::shapes::FIRST_UV);
    let low = bounds(places.iter().copied()).unwrap().0.y;
    let row: BTreeSet<u32> = (0..places.len() as u32).filter(|c| places[*c as usize].y == low).collect();
    let straight = places.clone();
    row.iter()
        .for_each(|c| places[*c as usize].y -= (places[*c as usize].x * 3.0).sin() * places[*c as usize].x * (1.0 - places[*c as usize].x));
    assert_eq!(m.straighten(&mut places, &row), 1);
    assert!(places.iter().zip(&straight).all(|(a, b)| a.abs_diff_eq(*b, 1e-4)));
    align(&mut places, &row, 1, LineUp::Middle);
    assert!(row.iter().all(|c| (places[*c as usize].y - low).abs() < 1e-5));
}
#[test]
fn relaxing_undoes_a_dent_and_keeps_the_border() {
    let m = Shape::Grid { size: 1.0, across: 6, deep: 6 }.mesh();
    let whole = m.uv_places(crate::gfx::gfx3d::mesh::shapes::FIRST_UV);
    let mut places = whole.clone();
    let spots = m.uv_spots(&places);
    let inside = spots.corners.iter().find(|c| c.len() == 4).unwrap();
    inside.iter().for_each(|c| places[*c as usize] += Vec2::splat(0.1));
    m.relax_uv(&mut places, &(0..whole.len() as u32).collect(), 200);
    assert!(places.iter().zip(&whole).all(|(a, b)| a.abs_diff_eq(*b, 1e-3)));
}
#[test]
fn overlaps_and_mirrored_faces_are_found() {
    let m = Shape::Grid { size: 1.0, across: 2, deep: 1 }.mesh();
    let mut places = m.uv_places(crate::gfx::gfx3d::mesh::shapes::FIRST_UV);
    assert!(m.uv_report(&places).overlapping.is_empty());
    m.stack(&mut places, &[vec![0], vec![1]]);
    assert_eq!(m.uv_report(&places).overlapping, BTreeSet::from([0, 1]));
    places.iter_mut().for_each(|p| p.x = 2.0 - p.x);
    assert!(m.uv_area(&places, 0) * m.uv_area(&m.uv_places(crate::gfx::gfx3d::mesh::shapes::FIRST_UV), 0) < 0.0);
    assert_eq!(m.uv_report(&places).outside.len(), 2);
}
/// As with a tiling picture: every face takes the whole sheet, and the check still ends soon.
#[test]
fn many_faces_that_each_fill_the_sheet_are_checked_coarsely() {
    let m = Shape::Grid { size: 1.0, across: 100, deep: 100 }.mesh();
    let whole = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
    let mut places = vec![Vec2::ZERO; m.corner_count()];
    (0..m.face_count() as u32).flat_map(|f| m.corners(f).zip(whole)).for_each(|(c, at)| places[c] = at);
    let report = m.uv_report(&places);
    assert_eq!(report.overlapping.len(), m.face_count());
    assert!(report.used > 0.8, "{}", report.used);
}
#[test]
fn even_sizes_go_on_from_the_pins() {
    let mut m = Shape::Grid { size: 1.0, across: 6, deep: 1 }.mesh();
    let all: BTreeSet<u32> = (0..m.face_count() as u32).collect();
    let start = m.uv_places(crate::gfx::gfx3d::mesh::shapes::FIRST_UV);
    // Pinned half as far apart as they are wide: lengths and angles cannot both be right.
    let (low, high) = bounds(start.iter().copied()).unwrap();
    let ends = |p: Vec2| p.y == low.y && (p.x == low.x || p.x == high.x);
    let pins: Vec<usize> = (0..start.len()).filter(|c| ends(start[*c])).collect();
    let pinned = m.layer_mut(PINNED, "");
    pins.iter().for_each(|c| pinned[*c] = true);
    let lay = |way| {
        let mut places: Vec<Vec2> = start.iter().map(|p| if ends(*p) { *p * 0.5 } else { *p }).collect();
        m.unwrap(&mut places, &all, None, way, &pack::Pack::default());
        assert!(pins.iter().all(|c| places[*c].abs_diff_eq(start[*c] * 0.5, 1e-4)), "pins stay");
        places
    };
    assert_ne!(lay(unwrap::Way::Angles), lay(unwrap::Way::Sizes));
}
