//! The page "Look", used as a user does.
mod common;

use common::{Settings, open_sized};
use egui::{Event, Key, Modifiers, PointerButton, Vec2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use kiln_backdrop::{Backdrop, Choices, HOME, Pattern, Pick};
use kiln_preferences::Page;
use std::path::Path;
use std::sync::Arc;

/// High enough for the whole page.
const HIGH: Vec2 = vec2(1100.0, 2400.0);

fn look(folder: &Path) -> (Settings, Arc<Backdrop>) {
    let settings = open_sized(folder, Page::Look, HIGH);
    let backdrop = Backdrop::of(&settings.harness.ctx);
    (settings, backdrop)
}

/// What the next start of Kiln reads.
fn saved(folder: &Path) -> Choices {
    look(folder).1.choices()
}

#[test]
fn a_wallpaper_is_picked_for_all_and_for_one_module() {
    let folder = tempfile::tempdir().unwrap();
    let (mut settings, backdrop) = look(folder.path());
    settings.click("Deep slate");
    assert_eq!((backdrop.at(HOME), backdrop.at("draw")), (Some("deep_slate".into()), None));
    settings.click("Wallpaper of Draw");
    // The list lies over the page, which has a tile with the same name.
    settings.harness.query_all_by_label("Ember glow").last().unwrap().click();
    settings.steps();
    assert_eq!(backdrop.pick("draw"), Pick::Picture("ember_glow".into()));
    assert_eq!(saved(folder.path()), backdrop.choices());
    settings.click("None");
    assert_eq!((backdrop.at(HOME), backdrop.at("draw")), (None, Some("ember_glow".into())));
    settings.click("Show wallpapers");
    assert_eq!(backdrop.at("draw"), None);
    settings.click("Deep slate");
    assert_eq!(backdrop.everywhere(), None, "what changes nothing is off");
}

#[test]
fn chance_starts_with_all_and_a_click_takes_one_out() {
    let folder = tempfile::tempdir().unwrap();
    let (mut settings, backdrop) = look(folder.path());
    let before = settings.harness.get_by_label("Ember by Fractal").rect();
    settings.click("Pick by chance");
    assert_eq!(settings.harness.get_by_label("Ember by Fractal").rect(), before, "no picture moves");
    assert_eq!(backdrop.pool().len(), 10);
    assert!(settings.shows("From 10"));
    settings.click("Deep slate");
    assert!(backdrop.pool().len() == 9 && !backdrop.pool().contains(&"deep_slate".into()));
    settings.click("Deep slate");
    assert_eq!(backdrop.pool().len(), 10);
    let had = backdrop.at("settings");
    settings.click("Pick new ones");
    assert_ne!(backdrop.at("settings"), had);
}

#[test]
fn a_strength_shows_while_it_is_dragged_and_is_saved_after() {
    let folder = tempfile::tempdir().unwrap();
    let (mut settings, backdrop) = look(folder.path());
    let bar = settings.harness.get_by_label("Strength of the wallpaper").rect();
    let press = |pressed, pos| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    let (from, to) = (bar.center(), bar.right_center() - vec2(2.0, 0.0));
    for event in [Event::PointerMoved(from), press(true, from), Event::PointerMoved(to)] {
        settings.harness.event(event);
        settings.steps();
    }
    let dragged = backdrop.choices().strength;
    assert!(dragged > 0.9, "{dragged}");
    assert_eq!(saved(folder.path()).strength, Choices::default().strength);
    settings.harness.event(press(false, to));
    settings.steps();
    assert_eq!(saved(folder.path()).strength, dragged);
}

#[test]
fn a_picture_of_the_user_is_added_and_removed() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("My cat.png");
    image::RgbImage::new(20, 10).save(&file).unwrap();
    let (mut settings, backdrop) = look(folder.path());
    settings.files.lock().unwrap().push(file);
    settings.click("Add pictures…");
    settings.wait("the picture", |settings| settings.harness.query_by_label("My cat").is_some());
    assert_eq!(backdrop.at(HOME), Some("own:My cat".into()), "what was just added shows");
    // With the keyboard, then with the mouse.
    settings.harness.get_by_label("My cat").focus();
    settings.steps();
    settings.key(Key::Delete);
    assert!(settings.shows("Remove My cat?"));
    settings.click("Cancel");
    settings.harness.get_by_label("My cat").click_secondary();
    settings.steps();
    settings.click("Remove…");
    assert!(settings.shows("Remove My cat?"));
    settings.click("Remove");
    settings.wait("no picture", |settings| settings.harness.query_by_label("My cat").is_none());
    assert_eq!(backdrop.at(HOME), None);
}

#[test]
fn a_pattern_is_picked_and_all_goes_back_after_a_question() {
    let folder = tempfile::tempdir().unwrap();
    let (mut settings, backdrop) = look(folder.path());
    let other = Pattern::ALL.into_iter().find(|one| *one != Choices::default().pattern).unwrap();
    settings.click(other.name());
    settings.click("Sparks");
    let changed = saved(folder.path());
    assert!(changed.pattern == other && changed.sparks != Choices::default().sparks);
    settings.click("Reset…");
    assert_eq!(backdrop.choices(), changed, "it asks first");
    settings.click("Reset");
    assert_eq!(saved(folder.path()), Choices::default());
}

#[test]
fn new_ones_by_chance_are_offered_only_where_chance_is_used() {
    let folder = tempfile::tempdir().unwrap();
    let (mut settings, backdrop) = look(folder.path());
    settings.click("Pick by chance");
    let is_off = |settings: &Settings| settings.harness.get_by_label("Pick new ones").accesskit_node().is_disabled();
    assert!(!is_off(&settings));
    let places = [HOME, "draw", "board"];
    backdrop.change(|choices| choices.places.extend(places.map(|place| (place.to_owned(), Pick::Nothing)))).unwrap();
    settings.steps();
    assert!(is_off(&settings));
}
