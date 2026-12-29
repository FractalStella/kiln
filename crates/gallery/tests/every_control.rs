//! What holds for every control, tried on the gallery, which has them all.
#[path = "../../controls/tests/common/mod.rs"]
mod common;

use common::{Screen, harness, seen};
use egui::accesskit::Role;
use egui::{Event, Rect, Vec2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use kiln_gallery::{Gallery, Page};
use kiln_look::Density;
use kiln_look::sizes::text;
use kiln_project::project::Project;

/// High enough to have the whole page in sight.
const SHEET: Vec2 = vec2(1360.0, 3600.0);
const DENSITIES: [Density; 3] = [Density::Compact, Density::Comfortable, Density::Large];

/// The search for faults finds them, or the test below says nothing.
#[test]
fn faults_in_text_are_found() {
    let mut screen = Screen::new();
    let font = egui::FontId::proportional;
    let (_, out) = screen.output(vec![], |ui| {
        let paint = |x: f32, words: &str, size: f32| {
            ui.painter().text(egui::pos2(x, 50.0), egui::Align2::LEFT_CENTER, words, font(size), kiln_look::colours::TEXT)
        };
        paint(20.0, "One name", 12.0);
        paint(30.0, "Another", 12.0);
        paint(200.0, "tiny", 6.0);
        let narrow = ui.painter().with_clip_rect(Rect::from_min_size(egui::pos2(300.0, 40.0), vec2(30.0, 20.0)));
        narrow.text(egui::pos2(300.0, 50.0), egui::Align2::LEFT_CENTER, "Far too long", font(12.0), kiln_look::colours::TEXT);
    });
    assert_eq!((seen::overlaps(&out).len(), seen::small(&out, text::SMALL).len(), seen::cut_off(&out).len()), (1, 1, 1));
}

/// What a user can work.
const WORKS: &[Role] = &[
    Role::Button,
    Role::CheckBox,
    Role::RadioButton,
    Role::Slider,
    Role::SpinButton,
    Role::TextInput,
    Role::MultilineTextInput,
    Role::PasswordInput,
    Role::ComboBox,
    Role::Link,
    Role::ColorWell,
];

#[test]
fn no_text_is_cut_off_small_or_on_another_in_any_density() {
    let mut wrong = Vec::new();
    for density in DENSITIES {
        for width in [330.0, 700.0, SHEET.x] {
            let mut screen = Screen::sized(vec2(width, 9000.0));
            let mut page = Gallery::default();
            density.apply(&screen.ctx);
            screen.settle(|ui| page.show(ui));
            let (_, out) = screen.output(vec![], |ui| page.show(ui));
            assert!(seen::texts(&seen::flat(&out)).len() > 80, "the page is drawn");
            for fault in [seen::overlaps(&out), seen::cut_off(&out), seen::small(&out, text::SMALL)].concat() {
                wrong.push(format!("{density:?}, {width} wide: {fault}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The pages of panels, work areas, code and the window, in a window of every size a user may have.
#[test]
fn no_text_of_the_other_pages_is_cut_off_or_on_another_in_any_density() {
    let nodes = || {
        let mut page = Gallery::on(Page::Work);
        page.work.show_nodes();
        page
    };
    let code = || {
        let mut page = Gallery::on(Page::Code);
        // Long lines go on below: otherwise they are cut where the view ends, as they should.
        page.code.look.wrap = true;
        page
    };
    let pages: [(&str, &dyn Fn() -> Gallery); 5] = [
        ("Panels", &|| Gallery::on(Page::Panels)),
        ("Canvas", &|| Gallery::on(Page::Work)),
        ("Nodes", &nodes),
        ("Code", &code),
        ("Keys", &|| Gallery::on(Page::Window)),
    ];
    let mut wrong = Vec::new();
    for density in DENSITIES {
        for size in [vec2(400.0, 400.0), vec2(800.0, 600.0), vec2(1360.0, 900.0), vec2(2200.0, 1300.0)] {
            for (name, page) in pages {
                let (mut screen, mut page) = (Screen::sized(size), page());
                density.apply(&screen.ctx);
                screen.settle(|ui| page.show(ui));
                let (_, out) = screen.output(vec![], |ui| page.show(ui));
                assert!(seen::texts(&seen::flat(&out)).len() > 12, "the page is drawn");
                for fault in [seen::overlaps(&out), seen::cut_off(&out), seen::small(&out, text::SMALL)].concat() {
                    wrong.push(format!("{name}, {density:?}, {size:?}: {fault}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn tab_hides_the_panels_and_shows_them_again() {
    let mut harness = harness(vec2(1360.0, 900.0), Gallery::on(Page::Panels), |ui, page: &mut Gallery| page.show(ui));
    for shown in [false, true] {
        harness.key_press(egui::Key::Tab);
        harness.run_steps(3);
        assert_eq!(harness.state().panels.panels.in_sight("layers"), shown);
    }
}

#[test]
fn everything_on_the_other_pages_has_a_name() {
    for (page, least) in [(Page::Panels, 40), (Page::Work, 40), (Page::Code, 25), (Page::Window, 25)] {
        all_named(page, least);
    }
}

fn all_named(page: Page, least: usize) {
    let harness = harness(vec2(1360.0, 900.0), Gallery::on(page), |ui, page: &mut Gallery| page.show(ui));
    let works = |node: &egui_kittest::Node<'_>| WORKS.contains(&node.accesskit_node().role()) || node.accesskit_node().role() == Role::Tab;
    let nodes: Vec<_> = harness.root().children_recursive().filter(works).collect();
    assert!(nodes.len() > least, "{} controls", nodes.len());
    let nameless = nodes.iter().filter(|node| node.accesskit_node().label().is_none_or(|name| name.trim().is_empty()));
    assert_eq!(nameless.map(|node| format!("{:?} at {:?}", node.accesskit_node().role(), node.rect())).collect::<Vec<_>>(), [""; 0]);
}

#[test]
fn everything_that_works_has_a_name() {
    let harness = harness(SHEET, Gallery::default(), |ui, page: &mut Gallery| page.show(ui));
    let nodes: Vec<_> = harness.root().children_recursive().filter(|node| WORKS.contains(&node.accesskit_node().role())).collect();
    assert!(nodes.len() > 70, "{} controls", nodes.len());
    let nameless: Vec<_> = nodes
        .iter()
        .filter(|node| node.accesskit_node().label().is_none_or(|name| name.trim().is_empty()))
        .map(|node| format!("{:?} at {:?}", node.accesskit_node().role(), node.rect()))
        .collect();
    assert!(nameless.is_empty(), "{}", nameless.join("\n"));
}

/// Where every control stands.
fn places(harness: &egui_kittest::Harness<'_, Gallery>) -> Vec<(String, Rect)> {
    let works = |role| WORKS.contains(&role);
    let place = |node: egui_kittest::Node<'_>| (node.accesskit_node().label().unwrap_or_default(), node.rect());
    harness.root().children_recursive().filter(|node| works(node.accesskit_node().role())).map(place).collect()
}

/// Everything still stands where it was. More may show up, such as the lock of a row under the pointer.
fn assert_still(harness: &egui_kittest::Harness<'_, Gallery>, still: &[(String, Rect)], doing: &str) {
    let now = places(harness);
    let moved: Vec<_> = still.iter().filter(|place| !now.contains(place)).collect();
    assert!(
        moved.is_empty(),
        "{doing} moved {moved:?} now {:?}",
        now.iter().filter(|place| moved.iter().any(|was| was.0 == place.0)).collect::<Vec<_>>()
    );
}

#[test]
fn nothing_moves_under_the_pointer() {
    let mut harness = harness(SHEET, Gallery::default(), |ui, page: &mut Gallery| page.show(ui));
    let still = places(&harness);
    for (name, place) in &still {
        harness.hover_at(place.center());
        harness.run_steps(2);
        assert_still(&harness, &still, &format!("pointing at {name}"));
        harness.event(common::button(place.center(), true));
        harness.run_steps(1);
        assert_still(&harness, &still, &format!("pressing {name}"));
        // Let go elsewhere, so nothing is clicked.
        harness.hover_at(egui::pos2(1.0, 1.0));
        harness.event(common::button(egui::pos2(1.0, 1.0), false));
        harness.run_steps(1);
        *harness.state_mut() = Gallery::default();
        // A number keeps the width of the widest value it had, and letting go up there was a long drag.
        harness.ctx.data_mut(|data| data.clear());
        harness.run_steps(3);
    }
}

#[test]
fn tab_reaches_the_controls_and_space_works_them() {
    let mut harness = harness(SHEET, Gallery::default(), |ui, page: &mut Gallery| page.show(ui));
    let mut reached = std::collections::HashSet::new();
    for _ in 0..200 {
        harness.key_press(egui::Key::Tab);
        harness.run_steps(2);
        let focused = |node: &egui_kittest::Node<'_>| node.accesskit_node().is_focused();
        let Some(name) = harness.root().children_recursive().find(focused).map(|node| node.accesskit_node().label().unwrap_or_default())
        else {
            continue;
        };
        if name == "Import" && !reached.contains(&name) {
            harness.key_press(egui::Key::Space);
            harness.run_steps(2);
            assert_eq!(harness.state().pressed, "Import", "Space presses the button");
        }
        reached.insert(name);
    }
    for name in ["Import", "Undo", "Edit", "Size", "Copies", "Snap to the grid", "Left", "Name", "Blend", "Colour", "Due", "Add a layer"] {
        assert!(reached.contains(name), "Tab never came to {name}: {reached:?}");
    }
}

#[test]
fn an_event_of_every_kind_leaves_the_page_whole() {
    let mut screen = Screen::sized(SHEET);
    let mut page = Gallery::default();
    screen.settle(|ui| page.show(ui));
    for events in [vec![Event::PointerGone], vec![Event::WindowFocused(false)], vec![Event::Copy], vec![Event::Paste("words".into())]] {
        screen.draw(events, |ui| page.show(ui));
    }
    assert_eq!(page.text("Name", ""), "Forest", "nothing was pasted without the keyboard");
}

/// What the page keeps shut until it is asked for opens too.
#[test]
fn what_is_shut_opens_from_the_page() {
    let openers = [
        ("Edit", "Duplicate"),
        ("Open a card", "Strength"),
        ("Open at the pointer", "Duplicate"),
        ("Ask a name", "Rename the canvas"),
        ("Ask before deleting", "Delete a canvas"),
        ("Ask with more answers", "Save first"),
        ("Open a window", "Apply"),
    ];
    let files = [("Export a picture", "Project folder"), ("Export a folder", "Save here"), ("Open the first card", "Close this card")];
    let all = openers.map(|(opener, inside)| (Page::Controls, opener, inside)).into_iter();
    for (page, opener, inside) in all.chain(files.map(|(opener, inside)| (Page::Window, opener, inside))) {
        let folder = tempfile::tempdir().unwrap();
        let mut gallery = Gallery::on(page);
        gallery.window.files.project = Some(Project::create(folder.path(), "Moss").unwrap());
        let mut harness = harness(SHEET, gallery, |ui, page: &mut Gallery| page.show(ui));
        assert!(harness.query_all_by_label(inside).next().is_none(), "{inside} shows before {opener} is pressed");
        let at = harness.get_by_label(opener).rect().center();
        harness.hover_at(at);
        harness.run_steps(1);
        for pressed in [true, false] {
            harness.event(common::button(at, pressed));
            harness.run_steps(1);
        }
        harness.run_steps(5);
        assert!(harness.query_all_by_label(inside).next().is_some(), "{opener} did not show {inside}");
    }
}

/// One undo for all work areas: what a click changed comes back.
#[test]
fn the_work_areas_share_one_undo() {
    let mut harness = harness(vec2(1360.0, 900.0), Gallery::on(Page::Work), |ui, page: &mut Gallery| page.show(ui));
    let start = harness.state().work.desk.paper.clone();
    // The history names some steps like their buttons.
    let click = |harness: &mut egui_kittest::Harness<'_, Gallery>, name: &str| {
        harness.get_all_by_label(name).next().unwrap().click();
        harness.run_steps(3);
    };
    for name in ["Flip the gradient", "Loop", "Set a key"] {
        click(&mut harness, name);
    }
    let changed = harness.state().work.desk.paper.clone();
    for name in ["Undo: Set a key", "Undo: Change the clip", "Undo: Change the gradient"] {
        click(&mut harness, name);
    }
    assert!(harness.state().work.desk.paper == start);
    click(&mut harness, "Redo: Change the gradient");
    click(&mut harness, "Redo: Change the clip");
    click(&mut harness, "Redo: Set a key");
    assert!(harness.state().work.desk.paper == changed);
}
