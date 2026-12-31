//! Which keys an action has: its own, or those the user gave it.
mod common;

use common::*;
use egui::{Key, Modifiers};
use kiln_commands::fixed::{self, Fixed};
use kiln_commands::keys::{same, shown, shown_all};
use kiln_commands::{Action, ActionList, Keys};
use kiln_settings::folders::Folders;

fn has(keys: &Keys, list: &ActionList, id: &str) -> String {
    shown_all(&keys.all(list.id, list.get(id)))
}

#[test]
fn an_action_has_its_own_keys_until_the_user_gives_others() {
    let all = Keys::default();
    let (duplicate, delete) = (DRAW.get("duplicate"), DRAW.get("delete"));
    assert_eq!(has(&all, &DRAW, "delete"), "Delete / Backspace");
    all.give("draw", delete, Some(keys(CTRL, Key::X))).unwrap();
    assert_eq!(has(&all, &DRAW, "delete"), "Ctrl+X");
    assert!(all.is_changed("draw", delete) && !all.is_changed("draw", duplicate) && all.any_changed(&DRAW));
    all.give("draw", duplicate, None).unwrap();
    assert_eq!(has(&all, &DRAW, "duplicate"), "", "no keys is a choice too");
    all.put_back("draw", delete).unwrap();
    assert_eq!(has(&all, &DRAW, "delete"), "Delete / Backspace");
    all.put_all_back([DRAW.id]).unwrap();
    assert!(!all.any_changed(&DRAW));
}

#[test]
fn giving_an_action_its_own_keys_is_no_choice() {
    let all = Keys::default();
    all.give("draw", DRAW.get("duplicate"), Some(keys(Modifiers::CTRL, Key::D))).unwrap();
    all.give("draw", DRAW.get("grid"), None).unwrap();
    assert!(!all.any_changed(&DRAW));
    // One of two is: the other one is gone.
    all.give("draw", DRAW.get("delete"), Some(keys(NONE, Key::Delete))).unwrap();
    assert_eq!(has(&all, &DRAW, "delete"), "Delete");
}

#[test]
fn the_choices_are_there_the_next_time() {
    let folder = tempfile::tempdir().unwrap();
    let folders = Folders::inside(folder.path());
    let all = Keys::open(&folders).unwrap().value;
    let given = [
        ("duplicate", keys(CTRL.plus(Modifiers::ALT).plus(Modifiers::SHIFT), Key::T)),
        ("grid", keys(NONE, Key::OpenBracket)),
        ("bigger", keys(CTRL, Key::Plus)),
        ("play", keys(NONE, Key::Minus)),
    ];
    for (id, new) in &given {
        all.give("draw", DRAW.get(id), Some(*new)).unwrap();
    }
    all.give("draw", DRAW.get("delete"), None).unwrap();
    let again = Keys::open(&folders).unwrap().value;
    for (id, new) in &given {
        let now = again.all("draw", DRAW.get(id));
        assert!(now.len() == 1 && same(&now[0], new), "{id} has {now:?}");
    }
    assert!(again.all("draw", DRAW.get("delete")).is_empty());
}

#[test]
fn a_file_that_says_nonsense_changes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let folders = Folders::inside(folder.path());
    std::fs::create_dir_all(&folders.settings).unwrap();
    std::fs::write(
        folders.settings.join("shortcuts.json"),
        r#"{"draw":{"duplicate":{"keys":"Ctrl+Banana"},"delete":{"keys":"Hyper+D"},"gone":{"keys":"T"}}}"#,
    )
    .unwrap();
    let read = Keys::open(&folders).unwrap();
    assert!(read.damaged.is_none());
    let all = read.value;
    assert_eq!((has(&all, &DRAW, "duplicate"), has(&all, &DRAW, "delete")), ("Ctrl+D".to_owned(), "Delete / Backspace".to_owned()));
}

#[test]
fn two_actions_with_the_same_keys_are_told() {
    let all = Keys::default();
    let names = |id: &str, new| all.clashes(&DRAW, DRAW.get(id), &new).iter().map(|a| a.name).collect::<Vec<_>>();
    assert_eq!(names("grid", keys(CTRL, Key::D)), ["Duplicate"]);
    assert_eq!(names("duplicate", keys(CTRL, Key::D)), [""; 0], "not with itself");
    assert_eq!(names("wand", keys(NONE, Key::W)), [""; 0], "a key that is held is another matter");
}

#[test]
fn keys_are_shown_as_people_write_them() {
    let shows = |modifiers, key| shown(&keys(modifiers, key));
    assert_eq!(shows(CTRL.plus(Modifiers::SHIFT), Key::Z), "Ctrl+Shift+Z");
    assert_eq!(shows(NONE, Key::OpenBracket), "[");
    assert_eq!(shows(CTRL, Key::Quote), "Ctrl+'");
    assert_eq!(shows(CTRL, Key::Minus), "Ctrl+-");
    assert_eq!(shows(Modifiers::ALT, Key::ArrowLeft), "Alt+Left");
}

#[test]
fn kilns_own_keys_are_known_and_none_does_two_things() {
    assert_eq!(fixed::of(&keys(Modifiers::CTRL, Key::S)), Some(Fixed::Save));
    assert_eq!(fixed::of(&keys(CTRL.plus(Modifiers::SHIFT), Key::S)), Some(Fixed::SaveAs));
    assert_eq!(fixed::of(&keys(CTRL, Key::D)), None);
    let mut all: Vec<String> = fixed::everywhere().flat_map(Action::own_keys).map(|keys| shown(&keys)).collect();
    let count = all.len();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), count);
}

#[test]
fn a_fixed_key_is_taken_and_only_with_exactly_its_keys() {
    let mut screen = Screen::new();
    let shift = CTRL.plus(Modifiers::SHIFT);
    let both = screen.draw(down(shift, Key::S), |ui| (Fixed::Save.pressed(ui.ctx()), Fixed::SaveAs.pressed(ui.ctx())));
    assert_eq!(both, (false, true));
    let twice = screen.draw(down(CTRL, Key::S), |ui| (Fixed::Save.pressed(ui.ctx()), Fixed::Save.pressed(ui.ctx())));
    assert_eq!(twice, (true, false));
}

#[test]
fn a_menu_and_a_bar_show_the_keys_an_action_has_now() {
    let test = harness(SCREEN, (), |ui, ()| {
        DRAW.as_item(ui.ctx(), "grid").show(ui);
        DRAW.as_button(ui.ctx(), "duplicate").show(ui);
    });
    in_use(&test.ctx).give("draw", DRAW.get("grid"), Some(keys(CTRL, Key::G))).unwrap();
    assert_eq!((DRAW.keys(&test.ctx, "grid"), DRAW.keys(&test.ctx, "delete")), ("Ctrl+G".to_owned(), "Delete".to_owned()));
    use egui_kittest::kittest::Queryable;
    test.get_by_label("Pixel grid");
    test.get_by_label("Duplicate");
}
