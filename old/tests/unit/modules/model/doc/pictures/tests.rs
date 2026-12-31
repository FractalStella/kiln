use super::*;

/// A file with a picture of two by one points: red, and half see-through green.
pub(in crate::modules::model::doc) fn file() -> Vec<u8> {
    crate::imgfmt::png(2, 1, &[255, 0, 0, 255, 0, 255, 0, 128], image::ExtendedColorType::Rgba8).unwrap()
}

#[test]
fn a_picture_stands_behind_the_model_and_looks_at_the_eye() {
    let mut doc = Doc::default();
    for (shows, eye) in [(Shows::Front, Vec3::Z), (Shows::Side, Vec3::X), (Shows::Top, Vec3::Y)] {
        let id = doc.add_picture("Van", file(), shows).unwrap();
        let world = doc.world(id);
        assert!(world.transform_vector3(Vec3::Z).distance(eye) < 1e-5, "{shows:?}");
        assert!(world.transform_point3(Vec3::Y * HEIGHT / 2.0).dot(eye) < 0.0, "{shows:?}");
        assert!(doc.object(id).unwrap().locked);
        let (low, high) = doc.picture(doc.picture_of(id).unwrap()).unwrap().body.mesh.bounds().unwrap();
        assert_eq!(high - low, Vec3::new(4.0, 2.0, 0.0), "as wide as the picture says");
    }
    let before = doc.clone();
    assert!(doc.add_picture("Text", b"no picture".to_vec(), Shows::Front).is_none());
    assert!(doc == before, "that is no change to undo");
}
#[test]
fn strength_can_go_down_and_up_again() {
    let mut picture = Picture::read(1, file(), 1.0).unwrap();
    let alphas = |p: &Picture| [p.drawn.rgba[3], p.drawn.rgba[7]];
    picture.set_strength(0.0);
    assert_eq!(alphas(&picture), [0, 0]);
    let rev = picture.drawn.rev;
    picture.set_strength(0.5);
    assert_eq!(alphas(&picture), [128, 64]);
    assert_ne!(picture.drawn.rev, rev, "it is drawn anew");
}
#[test]
fn a_picture_goes_with_the_last_object_that_shows_it() {
    let mut doc = Doc::default();
    let id = doc.add_picture("Van", file(), Shows::Front).unwrap();
    let copy = doc.duplicate(&[id], false)[0].1;
    doc.remove(&[id]);
    assert_eq!(doc.pictures().count(), 1);
    doc.remove(&[copy]);
    assert_eq!(doc.pictures().count(), 0);
}
