use super::super::adjust;
use super::*;
use crate::ui::nodekit::Setting;

const PICTURE: &[Carries] = &[Carries::Picture];

/// Canvas 7 feeds a blur and a blend, the blur goes into the blend, and the blend into canvas 8 as a layer.
fn board() -> (Links, [u32; 2]) {
    let mut l = Links::default();
    let blur = l.add_node(Kind::Filter, [100, 900], 200);
    let blend = l.add_node(Kind::Blend, [400, 700], 200);
    l.node_mut(blend).unwrap().set(1, 45.0);
    l.node_mut(blur).unwrap().adjust.as_mut().unwrap().params.blur_px = 9.0;
    l.connect(End::Canvas(7), End::Node(blur)).unwrap();
    l.join(Arrow { into: Dot::Slot(1), ..Arrow::new(End::Node(blur), End::Node(blend)) }).unwrap();
    l.connect(End::Canvas(7), End::Node(blend)).unwrap();
    l.join(Arrow { into: Dot::Layer(3), ..Arrow::new(End::Node(blend), End::Canvas(8)) }).unwrap();
    l.groups.push(NodeGroup { name: "Haze".into(), members: vec![blur, blend, 7 | CANVAS], colour: Some(2), ..Default::default() });
    (l, [blur, blend])
}

fn haze() -> Template {
    let (l, _) = board();
    let t = Template::of(&l, &l.groups[0]).unwrap();
    serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap()
}

#[test]
fn a_group_comes_back_with_its_settings_and_wires() {
    let (mut l, [blur, blend]) = board();
    let t = haze();
    let new = l.put_template(&t, [1000, 2000], 100);
    let (a, b) = (l.node(new[&blur]).unwrap(), l.node(new[&blend]).unwrap());
    assert_eq!((a.at, b.at, a.width), ([1000, 2100], [1150, 2000], 100), "in the same places, at half the size");
    assert_eq!((a.adjust.as_ref().unwrap().params.blur_px, b.value(1)), (9.0, 45.0));
    let wired: Vec<&Arrow> = l.arrows.iter().filter(|w| w.to == End::Node(b.id)).collect();
    assert_eq!(wired, [&Arrow { into: Dot::Slot(1), ..Arrow::new(End::Node(a.id), End::Node(b.id)) }], "only what is inside is wired");
    let g = l.groups.last().unwrap();
    assert_eq!((g.name.as_str(), g.members.clone()), ("Haze 2", vec![a.id, b.id]), "no canvas in it");
}

#[test]
fn one_wire_feeds_all_the_dots_that_picture_went_to() {
    let t = haze();
    let (_, [blur, blend]) = board();
    assert_eq!(t.takes(PICTURE), [(blur, Dot::Main), (blend, Dot::Main)]);
    assert_eq!(t.gives(PICTURE), Some((blend, Dot::Main)));
    assert_eq!(t.takes(&[Carries::Mask]), [(blur, Dot::Slot(1))], "else the first dot that is free");
    assert!(t.takes(&[Carries::Frames]).is_empty());
    assert_eq!(t.gives(&[Carries::Colours]), None);
}

#[test]
fn a_template_keeps_the_settings_its_box_shows() {
    let (mut l, [blur, blend]) = board();
    let named = |node| Shown { node, set: Setting::Named("Radius".into()) };
    let nth = |node| Shown { node, set: Setting::Nth(1) };
    l.groups[0].shown = vec![nth(blend), named(99), named(blur)];
    let t = Template::of(&l, &l.groups[0]).unwrap();
    let t: Template = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
    let new = l.put_template(&t, [0, 0], 100);
    assert_eq!(l.groups.last().unwrap().shown, [nth(new[&blend]), named(new[&blur])]);
}

#[test]
fn undoing_a_second_one_leaves_the_first() {
    let mut l = Links::default();
    l.put_template(&haze(), [0, 0], 200);
    let first = l.clone();
    l.put_template(&haze(), [0, 0], 200);
    let (before, _) = first.change(&l).unwrap();
    l.put(&before, |_| true);
    assert_eq!((l.nodes.len(), l.groups.clone()), (2, first.groups));
}

#[test]
fn a_group_without_nodes_is_no_template() {
    let mut l = Links::default();
    let k = l.add_empty_group([0, 0, 10, 10]);
    assert!(Template::of(&l, &l.groups[k]).is_none());
}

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

#[test]
fn a_template_is_saved_once_by_its_name() {
    let dir = std::env::temp_dir().join(format!("kiln_node_templates_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let named = |name: &str| Template { name: name.into(), ..haze() };
    for name in ["Haze", "a/b", "a?b", "haze"] {
        save_in(&dir, &named(name)).unwrap();
    }
    std::fs::write(dir.join("newer.json"), r#"{"version": 99, "name": "Newer"}"#).unwrap();
    std::fs::write(dir.join("broken.json"), "{").unwrap();
    let names: Vec<String> = list_in(&dir).into_iter().map(|(_, t)| t.name).collect();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(names, ["a/b", "a?b", "haze"], "the one of the same name was replaced");
}
