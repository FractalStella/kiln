//! Tests of drawing rulers, of the layers they are on, and of guides.

mod common;

use common::picture;
use kiln_layers::guides::Guides;
use kiln_layers::rulers::{Kind, Ruler, Rulers, Track};
use kiln_layers::{Edit, Kind as LayerKind, Layer, Layers, Made, Pixels, Place};

const SIZE: [u32; 2] = [100, 60];

fn is_near(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() < 0.05 && (a.1 - b.1).abs() < 0.05
}

fn ruler(kind: Kind, points: &[(f32, f32)]) -> Ruler {
    Ruler { kind, points: points.to_vec() }
}

fn with_rulers(name: &str, list: Vec<Ruler>) -> Layer {
    Layer::new(name, LayerKind::Rulers(Rulers { list, ..Rulers::default() }))
}

#[test]
fn a_stroke_follows_the_nearest_line() {
    let list = [ruler(Kind::Line, &[(10.0, 10.0), (90.0, 10.0)]), ruler(Kind::Line, &[(10.0, 50.0), (20.0, 50.0)])];
    let (mut track, at) = Track::begin(list.iter(), (30.0, 46.0), 10.0).unwrap();
    assert!(is_near(at, (30.0, 50.0)), "{at:?}");
    // The line goes on past its ends, and the hand can go far from it.
    assert!(is_near(track.follow((95.0, 5.0), 3.0), (95.0, 50.0)));
    assert!(Track::begin(list.iter(), (30.0, 30.0), 10.0).is_none(), "both are too far");
}

#[test]
fn a_curve_runs_through_its_points_and_an_ellipse_round_its_middle() {
    let curve = ruler(Kind::Curve, &[(10.0, 50.0), (50.0, 20.0), (90.0, 50.0)]);
    let outline = curve.outline();
    for point in &curve.points {
        assert!(outline.iter().any(|at| is_near(*at, *point)), "{point:?}");
    }
    let circle = ruler(Kind::Ellipse, &[(50.0, 30.0), (70.0, 30.0), (50.0, 50.0)]);
    assert!(circle.outline().iter().all(|(x, y)| ((x - 50.0).hypot(y - 30.0) - 20.0).abs() < 0.01));
    let (mut track, _) = Track::begin([&circle].into_iter(), (72.0, 30.0), 5.0).unwrap();
    assert!(is_near(track.follow((50.0, 90.0), 3.0), (50.0, 50.0)));
}

#[test]
fn in_a_perspective_the_hand_picks_the_way() {
    let one = Ruler::new(Kind::Perspective, SIZE, 1);
    let to = one.points[0];
    let begin = (10.0, 50.0);
    let track = || Track::begin([&one].into_iter(), begin, 5.0).unwrap().0;
    let mut towards = track();
    assert_eq!(towards.follow((11.0, 49.5), 4.0), begin, "it waits until the way is clear");
    let (x, y) = towards.follow((30.0, 34.0), 4.0);
    let off = (x - begin.0) * (to.1 - begin.1) - (y - begin.1) * (to.0 - begin.0);
    assert!(off.abs() < 0.1, "({x}, {y}) is not on the way to {to:?}");
    // Level and upright are its other ways, and it stays on the one that it took.
    let mut level = track();
    assert!(is_near(level.follow((30.0, 51.0), 4.0), (30.0, 50.0)));
    assert!(is_near(level.follow((30.0, 10.0), 4.0), (30.0, 50.0)));
    assert!(is_near(track().follow((11.0, 20.0), 4.0), (10.0, 20.0)));
    assert!(one.horizon().is_some() && one.outline().is_empty());
}

#[test]
fn a_new_ruler_has_the_points_of_its_kind() {
    for (kind, key, [least, most]) in Kind::ALL {
        assert_eq!(Kind::from_key(key), Some(kind));
        for points in least..=most {
            assert_eq!(Ruler::new(kind, SIZE, points).points.len(), points, "{key}");
        }
    }
}

#[test]
fn a_change_of_rulers_goes_to_the_layer_in_use() {
    let mut layers = Layers::blank(SIZE, [255; 4]);
    let paint = layers.list()[1].id;
    let line = || Ruler::new(Kind::Line, SIZE, 2);
    // Without any, they get a layer.
    let first = layers.change_rulers(Some(paint), |rulers| rulers.list.push(line()));
    assert_eq!(layers.list().len(), 3);
    assert_eq!(layers.list()[2].id, first);
    let second = layers.add(with_rulers("More", vec![line(), line()]), Place::Above, first).unwrap();
    assert_eq!(layers.rulers().count(), 3);
    assert_eq!(layers.rulers_in_use(Some(paint)).unwrap().0, second, "the topmost");
    assert_eq!(layers.rulers_in_use(Some(first)).unwrap().0, first, "the current one");
    layers.get_mut(second).unwrap().shown = false;
    assert_eq!(layers.rulers().count(), 1);
    assert_eq!(layers.change_rulers(Some(paint), |_| {}), first);
    // When none show, hidden ones come back.
    layers.get_mut(first).unwrap().shown = false;
    assert_eq!(layers.copies(None).len(), 1);
    let back = layers.change_rulers(None, |rulers| rulers.symmetry.across = true);
    assert!(layers.get(back).unwrap().shown && layers.copies(None).len() == 2);
}

#[test]
fn rulers_are_in_no_picture() {
    let mut layers = Layers::blank(SIZE, [9, 8, 7, 255]);
    let (ground, top) = (layers.list()[0].id, layers.list()[1].id);
    // A layer that is cut by the one below it looks past them.
    layers.get_mut(top).unwrap().clipped = true;
    *layers.get_mut(top).unwrap().paint().unwrap() = Pixels::filled(SIZE, [1, 2, 3, 255]);
    let plain = picture(&layers);
    let rulers = layers.add(with_rulers("Rulers", vec![]), Place::Above, ground).unwrap();
    assert!(picture(&layers) == plain);
    assert!(layers.why_not(Edit::Paint, rulers, false).is_some());
    assert!(layers.get(rulers).unwrap().pixels().is_none());
}

#[test]
fn the_nearest_guide_is_found() {
    let guides = Guides { upright: vec![10.0, 40.0], level: vec![12.0] };
    assert_eq!(guides.near((38.0, 30.0), 5.0), Some((true, 1)));
    assert_eq!(guides.near((13.0, 11.0), 5.0), Some((false, 0)));
    assert_eq!(guides.near((25.0, 30.0), 5.0), None);
    assert!(Guides::default().is_empty() && !guides.is_empty());
}

#[test]
fn rulers_stay_when_a_folder_becomes_a_layer_and_are_no_layer_to_merge_with() {
    let mut layers = Layers::blank(SIZE, [255; 4]);
    let (ground, top) = (layers.list()[0].id, layers.list()[1].id);
    let rulers = layers.add(with_rulers("Rulers", vec![Ruler::new(Kind::Line, SIZE, 2)]), Place::Above, ground).unwrap();
    assert_eq!(layers.below(top), Ok(ground), "past the rulers");
    assert!(layers.below(rulers).is_err());
    let folder = layers.group(&[rulers, top]).unwrap();
    let (new, gone) = layers.folder_to_layer(&mut Made::default(), folder).unwrap();
    let names: Vec<_> = layers.list().iter().map(|layer| layer.id).collect();
    assert_eq!(names, [ground, new, rulers]);
    assert_eq!((layers.get(rulers).unwrap().folder, layers.rulers().count()), (None, 1));
    assert!(gone.layers().all(|layer| layer.id != rulers), "it would come back twice");
}
