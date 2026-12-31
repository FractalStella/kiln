use super::*;
use std::collections::HashSet;

#[test]
fn every_brush_has_an_action_and_a_name_of_its_own() {
    let mut names = HashSet::new();
    for (does, id, tip) in Does::all() {
        assert!(!does.label().is_empty() && !tip.is_empty(), "{id}");
        assert!(names.insert(does.label()), "{id}");
    }
}
#[test]
fn every_action_for_all_of_the_clay_is_listed() {
    for id in FILTERS.iter().map(|f| f.0).chain(MASKS.iter().map(|m| m.0)) {
        assert!(!keys::label(&keys::SCULPT, id).is_empty(), "{id}");
    }
}
#[test]
fn each_brush_keeps_its_own_strength_and_all_share_the_size() {
    let mut s = Sculpting::default();
    s.sized(true, 0.2);
    s.sized(false, 9000.0);
    s.does = Does::Dab(Kind::Clay);
    assert_eq!((s.feel().strength, s.radius), (0.5, *RADII.end()));
    s.does = Does::Dab(Kind::Draw);
    assert_eq!(s.feel().strength, 0.2);
}
#[test]
fn a_stretched_object_has_the_size_of_its_middle_stretch() {
    let world = Mat4::from_scale(Vec3::new(2.0, 4.0, 1.0));
    assert!((size_of(world) - 2.0).abs() < 1e-5);
}
#[test]
fn the_short_strip_keeps_the_brushes_that_are_used_most() {
    let gone: Vec<Does> = strip::GO.concat();
    for does in [Does::Dab(Kind::Draw), Does::Dab(Kind::Smooth), Does::Pull(Pull::Grab), Does::Dab(Kind::Mask)] {
        assert!(!gone.contains(&does), "{}", does.label());
    }
    assert!(gone.iter().all(|does| Does::GROUPS.concat().iter().any(|(d, ..)| d == does)));
}
#[test]
fn the_hint_says_what_the_mouse_does_too() {
    let hint = keys::sculpt_hint();
    assert!(hint.contains("Ctrl+drag") && hint.contains("Shift+drag"), "{hint}");
}
