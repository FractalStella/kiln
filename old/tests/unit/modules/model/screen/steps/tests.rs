use super::*;

#[test]
fn every_modifier_on_offer_is_known_by_its_own_name() {
    let mut names = std::collections::BTreeSet::new();
    for o in OFFERS.iter().copied().flatten() {
        assert_eq!(offer(&(o.new)()).name, o.name);
        assert!(names.insert(o.name), "{} is there twice", o.name);
    }
}
#[test]
fn a_new_modifier_works_or_says_what_it_needs() {
    let mut doc = Doc::default();
    let cube = crate::gfx::gfx3d::mesh::shapes::Shape::Cube { size: 1.0 }.mesh();
    let id = doc.add_mesh("Cube", cube, vec![], None, Default::default());
    for o in OFFERS.iter().copied().flatten() {
        doc.object_mut(id).unwrap().steps = vec![Step::new((o.new)())];
        let troubles = doc.finished(id, crate::modules::model::doc::steps::Stage::Screen).unwrap().troubles;
        assert_eq!(!troubles.is_empty(), o.name == "Boolean", "{}: {troubles:?}", o.name);
    }
}
