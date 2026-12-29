use super::*;

const PAGE: Area = Area { x: 0, y: 0, w: 40, h: 40 };

fn square() -> Path {
    closed(&[[10.0, 10.0], [20.0, 10.0], [20.0, 20.0], [10.0, 20.0]]).unwrap()
}

fn count(c: &Cover) -> usize {
    c.px.iter().filter(|v| **v > 127).count()
}

#[test]
fn a_path_covers_its_inside() {
    let c = Cover::of(&square(), PAGE);
    assert_eq!(count(&c), 100);
    assert_eq!(c.px[15 * 40 + 15], 255);
    // Seen through a window that starts elsewhere.
    let part = Cover::of(&square(), Area { x: 15, y: 15, w: 30, h: 30 });
    assert_eq!(count(&part), 25);
}

#[test]
fn it_goes_past_the_rasterizers_width() {
    let long = closed(&[[0.0, 0.0], [9000.0, 0.0], [9000.0, 2.0], [0.0, 2.0]]).unwrap();
    let c = Cover::of(&long, Area { x: 0, y: 0, w: 9000, h: 2 });
    assert!(c.px.iter().all(|v| *v > 250));
}

#[test]
fn a_moved_cover_loses_nothing() {
    let c = Cover::of(&square(), PAGE);
    assert_eq!(c.moved([3.0, -2.0]).px, Cover::of(&square().transform(Transform::from_translate(3.0, -2.0)).unwrap(), PAGE).px);
    let half = c.moved([0.5, 0.0]);
    assert_eq!((half.px[15 * 40 + 10], half.px[15 * 40 + 20]), (128, 128));
}

#[test]
fn a_sweep_covers_the_whole_way() {
    let c = Cover::of(&square(), PAGE).swept([12.0, 0.0]);
    assert_eq!(count(&c), 220);
}

#[test]
fn a_mapped_path_keeps_its_shape() {
    let c = Cover::of(&mapped(&square(), 2.0, |p, _| p).unwrap(), PAGE);
    assert_eq!(count(&c), 100);
}
