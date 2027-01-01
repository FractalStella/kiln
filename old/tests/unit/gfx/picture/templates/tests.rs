use super::super::adjust;
use super::*;
use crate::ui::nodekit::Setting;

const PICTURE: &[Carries] = &[Carries::Picture];

#[test]
fn every_ready_one_is_whole() {
    let ctx = egui::Context::default();
    let mut unknown = vec![];
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
        unknown.extend(ready().iter().map(|r| r.icon).filter(|i| !crate::theme::has_glyph(ui.painter(), i)));
    });
    assert!(unknown.is_empty(), "{unknown:?}");
    for r in ready() {
        let t = r.template();
        let mut l = Links::default();
        let new = l.put_template(t, [0, 0], 200);
        assert_eq!((l.nodes.len(), l.arrows.len()), (t.nodes.len(), t.arrows.len()), "{}", t.name);
        assert_eq!(l.groups[0].things().count(), new.len(), "{}", t.name);
        assert_eq!(ready().iter().filter(|o| o.template().name == t.name).count(), 1, "{}", t.name);
        for (id, dot) in t.takes(PICTURE) {
            l.join(Arrow { into: dot, ..Arrow::new(End::Canvas(1), End::Node(new[&id])) }).unwrap();
        }
        // Every node but those that draw by themselves gets a picture from one wire.
        let bare = |n: &&Node| !n.kind.takes().is_empty() && !l.arrows.iter().any(|a| a.to == End::Node(n.id));
        assert_eq!(l.nodes.iter().filter(bare).count(), 0, "{}", t.name);
        assert_eq!(t.gives(PICTURE).is_some(), t.name != "Check a drawing", "{}", t.name);
    }
}

#[test]
fn a_ready_one_draws_its_paper_as_large_as_the_picture() {
    let r = ready().iter().find(|r| r.template().name == "Painted on paper").unwrap();
    let t = r.sized(Some([640, 360]));
    let sizes = |t: &Template| t.nodes.iter().find(|n| n.kind == Kind::Generate).map(|n| (n.value(3), n.value(4)));
    assert_eq!(sizes(&t), Some((640.0, 360.0)));
    let filters = |t: &Template| t.nodes.iter().filter(|n| n.adjust.as_ref().is_some_and(|a| a.kind == adjust::Kind::Smooth)).count();
    assert_eq!((filters(&t), sizes(&r.sized(None))), (1, Some((1024.0, 1024.0))));
}

