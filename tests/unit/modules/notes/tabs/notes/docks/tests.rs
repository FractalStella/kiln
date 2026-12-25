use super::*;
use crate::modules::notes::tabs::notes::Note;

#[test]
fn every_panel_has_one_place() {
    let t = default_tree();
    for (panel, ..) in PANELS {
        assert!(t.shown(panel), "{panel}");
    }
    assert_eq!(t.edge(Side::Left).unwrap().names(), [NOTES, TAGS]);
    assert_eq!(t.edge(Side::Right).unwrap().names(), [LINKS, OUTLINE, PROPERTIES]);
}

#[test]
fn a_layout_saved_before_the_outline_gets_it_behind_links() {
    let ctx = egui::Context::default();
    let mut old = default_tree();
    old.take(OUTLINE);
    host::write(&ctx, actions::TAB, &old);
    adopt_outline(&ctx);
    let now = host::read(&ctx, actions::TAB, default_tree);
    assert!(now.shown(OUTLINE));
    assert!(now.fronts().iter().any(|p| p == LINKS) && !now.fronts().iter().any(|p| p == OUTLINE));
}

#[test]
fn a_hidden_panel_comes_back_beside_its_neighbour() {
    let ctx = egui::Context::default();
    let now = || host::read(&ctx, actions::TAB, default_tree);
    for (panel, ..) in PANELS {
        HOST.put_away(&ctx, default_tree, panel);
        assert!(!now().shown(panel), "{panel}");
        bring(&ctx, panel);
    }
    assert_eq!(now().edge(Side::Left).unwrap().names().len(), 2);
    // The two tabs may come back in either order.
    let right = now().edge(Side::Right).unwrap().names();
    assert_eq!(right.len(), 3);
    assert_eq!(right.last().map(String::as_str), Some(PROPERTIES));
}

#[test]
fn every_panel_draws_with_and_without_notes() {
    let ctx = egui::Context::default();
    ctx.set_fonts(theme::fonts(true));
    theme::apply(&ctx);
    let mut empty = Notes::fresh();
    let mut full = Notes::fresh();
    full.doc.notes.push(Note {
        title: "Mira".into(),
        folder: "Cast".into(),
        text: "[[Theo]] #main".into(),
        pinned: true,
        ..Default::default()
    });
    full.doc.notes.push(Note {
        title: "Theo".into(),
        folder: "Cast".into(),
        text: "about [[Mira]]".into(),
        pinned: false,
        ..Default::default()
    });
    full.search = "mira".into();
    for notes in [&mut empty, &mut full] {
        for (panel, ..) in PANELS {
            let _ = ctx.run_ui(egui::RawInput::default(), |ui| notes.body(ui, panel));
        }
    }
    assert_eq!(full.doc.notes.len(), 2);
}
