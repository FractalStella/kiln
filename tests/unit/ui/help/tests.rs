use super::*;
use crate::ui::key_list::Runs;
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

static LIST: KeyList = KeyList::new(
    "help_window_test",
    "Tiles",
    Runs::InTab,
    &[
        ("Edit", &[Action::new("fill", "Fill the room").keys(Modifiers::NONE, Key::G)]),
        ("Mouse", &[Action::gesture("pan", "Pan", "Middle drag")]),
    ],
);

fn pages() -> Vec<Page> {
    vec![Page { id: "tiles", title: "Tiles", lists: vec![&LIST], tabs: vec![Tab { id: "tiles", title: "Tiles", blurb: "Lay out rooms" }] }]
}

#[test]
fn every_key_kiln_keeps_has_a_row() {
    for (.., what) in keymap::RESERVED {
        assert!(EVERYWHERE.iter().any(|(name, _)| name == what), "{what} is missing");
    }
    for (what, _) in EVERYWHERE {
        assert!(keymap::reserved_label(what).is_some(), "{what} is no reserved key");
    }
}

#[test]
fn a_search_finds_words_keys_and_groups() {
    let fill = LIST.find("fill").unwrap();
    assert!(fits(&LIST, "Edit", fill, "room fill"));
    assert!(fits(&LIST, "Edit", fill, "edit"));
    assert!(fits(&LIST, "Edit", fill, ""));
    assert!(!fits(&LIST, "Edit", fill, "fill wall"));
    assert!(fits(&LIST, "Mouse", LIST.find("pan").unwrap(), "middle"));
}

thread_local! {
    /// What the window last asked for.
    static AFTER: std::cell::Cell<Option<After>> = const { std::cell::Cell::new(None) };
}

fn window() -> Harness<'static> {
    let mut help = HelpWindow::default();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1024.0, 700.0))
        .with_context_setup(|ctx| theme::apply(ctx))
        .allow_missing_glyphs()
        .build_ui(move |ui| {
            let after = help.show(ui.ctx(), &pages(), Some("tiles"));
            if after != After::Stay {
                AFTER.with(|a| a.set(Some(after)));
            }
        });
    h.run_steps(4);
    h
}

#[test]
fn a_topic_opens_beside_the_list() {
    let mut h = window();
    let first = &topics::of("tiles")[0];
    assert!(h.query_by_label(first.text).is_none());
    h.get_by_label(first.title).click();
    h.run_steps(3);
    assert!(h.query_by_label(first.text).is_some());
    assert!(h.query_by_label("Pan").is_none(), "the shortcuts page is left");
}

#[test]
fn a_search_finds_topics_of_every_page() {
    let page = pages();
    let all = entries(&[&page[0]]);
    let hits = |needle: &str| all.iter().filter(|e| found(e, needle)).count();
    assert!(hits("erases with any tool") > 0, "a fact in a topic");
    assert!(hits("crash") > 0, "a topic about Kiln");
    assert!(hits("lay out rooms") > 0, "the tab's line");
    assert_eq!(hits("zebra"), 0);
}

#[test]
fn keys_are_shown_and_a_button_leads_to_where_they_change() {
    let mut h = window();
    assert!(h.query_by_label("Pan").is_some());
    assert!(h.query_by_label("Fill the room").is_some());
    assert!(h.query_by_label("Keys of Fill the room").is_none(), "keys are changed in Settings only");
    h.get_by_label("Change keys…").click();
    h.run_steps(3);
    assert_eq!(AFTER.with(|a| a.get()), Some(After::ChangeKeys(Some("tiles"))));
}
