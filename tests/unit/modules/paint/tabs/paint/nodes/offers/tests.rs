use super::*;
use crate::ui::menu;

fn all() -> impl Iterator<Item = &'static Offer> {
    GROUPS.iter().flat_map(|g| g.offers)
}

#[test]
fn everything_a_node_can_do_is_in_the_menu_once() {
    for k in Kind::all().filter(|k| !matches!(k, Kind::Filter | Kind::Correction)) {
        let rows = all().filter(|o| o.kind() == k).count();
        let wanted = match k.spec().sets.first() {
            Some(Set::Choice { of, .. }) if k.named_by_choice() => of.len(),
            _ => 1,
        };
        assert_eq!(rows, wanted, "{k:?}");
    }
    for a in adjust::FILTERS.into_iter().chain(adjust::CORRECTIONS) {
        // Index colours does the same and takes a palette.
        let wanted = usize::from(a != adjust::Kind::Quantize);
        assert_eq!(all().filter(|o| o.adjusts() == Some(a)).count(), wanted, "{}", a.name());
    }
    for o in all() {
        assert_eq!(all().filter(|other| other.name() == o.name()).count(), 1, "two rows are called {}", o.name());
    }
}

#[test]
fn a_new_node_is_what_its_row_said() {
    for o in all() {
        let mut n = Node::new(1, o.kind(), [0, 0], 100);
        o.set_up(&mut n, [1, 2, 3]);
        assert_eq!(n.label(), o.name());
        if let Some(a) = o.adjusts() {
            assert_eq!(n.adjust.as_ref().map(|n| n.kind), Some(a));
            let listed = if o.kind() == Kind::Correction { adjust::CORRECTIONS.contains(&a) } else { adjust::FILTERS.contains(&a) };
            assert!(listed, "{} is in the wrong kind of node", o.name());
        }
    }
}

#[test]
fn a_node_from_an_older_board_opens_under_its_new_name() {
    let read = |kind: &str, more: &str| {
        let json = format!(r#"{{"id":1,"kind":"{kind}","at":[0,0],"width":90{more}}}"#);
        serde_json::from_str::<Node>(&json).unwrap().label()
    };
    assert_eq!(read("clean_lines", ""), "Extract line art");
    assert_eq!(read("recolour", r#","values":[2.0]"#), "Palette swap");
    assert_eq!(read("filter", r#","adjust":{"kind":"smooth"}"#), "Oil paint");
    assert_eq!(read("correction", r#","adjust":{"kind":"gradient_map"}"#), "Gradient map");
}

#[test]
fn every_icon_is_drawn() {
    let ctx = egui::Context::default();
    let mut unknown = vec![];
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
        let icons = all().map(|o| o.icon()).chain(GROUPS.iter().map(|g| g.icon));
        unknown.extend(icons.filter(|i| !crate::theme::has_glyph(ui.painter(), i)));
    });
    assert!(unknown.is_empty(), "{unknown:?}");
}

/// Types into the menu, as a wire from a picture opens it; gives the row that Enter picks.
fn entered(words: &str) -> Option<&'static str> {
    use super::super::super::{dots::Carries, links::Way, node_menu};
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let enter = egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    let mut found = None;
    for events in [vec![], vec![], vec![egui::Event::Text(words.to_string())], vec![enter], vec![]] {
        let input = egui::RawInput { events, ..Default::default() };
        let _ = ctx.run_ui(input, |ui| {
            menu::at_point(ui.ctx(), egui::Id::unique("menu"), egui::pos2(10.0, 50.0), "Use this picture", |ui| {
                found = found.or(node_menu::rows(ui, Some((&[Carries::Picture], Way::Give))).map(Offer::name));
            });
        });
    }
    found
}

#[test]
fn the_search_finds_names_of_other_programs() {
    for (words, name) in [
        ("gradient map", "Gradient map"),
        ("blur", "Gaussian blur"),
        ("bloom", "Glow"),
        ("kuwahara", "Oil paint"),
        ("inpaint", "Fill holes"),
        ("displace", "Displacement map"),
        ("color balance", "Colour balance"),
        ("multiply", "Blend two pictures"),
        ("desaturate", "Hue, saturation, brightness"),
        ("quantize", "Index colours"),
        ("clouds", "Clouds"),
    ] {
        assert_eq!(entered(words), Some(name), "{words}");
    }
    assert_eq!(entered("nothing like it"), None);
}
