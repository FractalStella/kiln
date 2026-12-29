//! The whole program, as a user meets it.
use egui::{Key, Modifiers, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use kiln_commands::{ActionList, fixed, keys};
use kiln_program::app::App;
use kiln_program::arguments::Arguments;
use kiln_program::modules;
use kiln_program::place::Follow;
use kiln_settings::folders::Folders;
use std::path::Path;

/// Starts Kiln in `folder` with these words after its name.
fn start(folder: &Path, words: &[&str]) -> Harness<'static, Option<App>> {
    let folders = Folders::inside(folder);
    let arguments = Arguments::read(words.iter().map(Into::into));
    let mut harness = Harness::builder().with_size(vec2(1300.0, 800.0)).with_step_dt(0.05).build_ui_state(
        move |ui, app: &mut Option<App>| {
            let begin = || App::new(ui.ctx(), folders.clone(), &arguments, Follow::open(&folders.state).ok(), None);
            app.get_or_insert_with(begin).show(ui, Some(0.004));
        },
        None,
    );
    harness.run_steps(4);
    harness
}

fn shows(kiln: &Harness<'static, Option<App>>, words: &str) -> bool {
    kiln.query_all_by_label_contains(words).next().is_some()
}

fn press(kiln: &mut Harness<'static, Option<App>>, modifiers: Modifiers, key: Key) {
    kiln.key_press_modifiers(modifiers, key);
    kiln.run_steps(4);
}

fn type_in(kiln: &mut Harness<'static, Option<App>>, words: &str) {
    kiln.event(egui::Event::Text(words.into()));
    kiln.run_steps(4);
}

#[test]
fn the_search_and_the_help_lead_to_the_controls_but_home_does_not() {
    let folder = tempfile::tempdir().unwrap();
    let mut kiln = start(folder.path(), &[]);
    assert!(shows(&kiln, "No module has moved here yet") && !shows(&kiln, "Controls"));
    press(&mut kiln, Modifiers::CTRL | Modifiers::COMMAND, Key::K);
    type_in(&mut kiln, "show the panels");
    press(&mut kiln, Modifiers::NONE, Key::Enter);
    let open = |kiln: &mut Harness<'static, Option<App>>| {
        let window = kiln.state_mut().as_mut().unwrap().window();
        window.open.shown().map(|opened| (opened.kind.id, opened.module.now("panels").on))
    };
    assert_eq!(open(&mut kiln), Some(("gallery", Some(true))));
    press(&mut kiln, Modifiers::ALT, Key::ArrowLeft);
    assert_eq!(open(&mut kiln), None);
    press(&mut kiln, Modifiers::NONE, Key::F1);
    kiln.get_by_label("About Controls").click();
    kiln.run_steps(4);
    kiln.get_by_label("Open Controls").click();
    kiln.run_steps(4);
    assert_eq!(open(&mut kiln).map(|(id, _)| id), Some("gallery"));
    assert!(!shows(&kiln, "Help and shortcuts") || kiln.query_by_label("About Controls").is_none());
}

#[test]
fn it_starts_in_a_module_and_says_what_it_does_not_have() {
    let folder = tempfile::tempdir().unwrap();
    let mut kiln = start(folder.path(), &["--module", "gallery"]);
    assert_eq!(kiln.state_mut().as_mut().unwrap().window().open.all().len(), 1);
    let other = tempfile::tempdir().unwrap();
    assert!(shows(&start(other.path(), &["--module", "paint"]), "There is no module paint"));
}

#[test]
fn the_timings_come_and_go_with_their_key() {
    let folder = tempfile::tempdir().unwrap();
    let mut kiln = start(folder.path(), &[]);
    let keys = Modifiers::CTRL | Modifiers::COMMAND | Modifiers::SHIFT;
    press(&mut kiln, keys, Key::D);
    assert!(shows(&kiln, "4.0 ms"));
    press(&mut kiln, keys, Key::D);
    assert!(!shows(&kiln, "4.0 ms"));
}

#[test]
fn a_finished_kiln_has_no_way_to_the_controls() {
    assert!(modules::all(false).iter().all(|kind| !modules::HIDDEN.contains(&kind.id)));
    assert!(modules::all(true).iter().any(|kind| kind.id == "gallery"));
}

/// What the user can rely on in every module.
#[test]
fn every_module_has_its_actions_and_no_two_want_the_same_key() {
    let mut ids = Vec::new();
    for kind in modules::all(true) {
        assert!(!ids.contains(&kind.id), "{} is there twice", kind.id);
        ids.push(kind.id);
        assert!(!kind.about.is_empty() && kind.actions.iter().any(|list| list.actions().next().is_some()), "{} has no actions", kind.id);
        for list in kind.actions {
            check(list);
        }
    }
}

fn check(list: &'static ActionList) {
    let mut taken = Vec::new();
    for action in list.actions() {
        for own in action.own_keys() {
            assert_eq!(fixed::of(&own), None, "{} in {} takes a key of Kiln", action.name, list.title);
            let other = taken.iter().find(|(keys, _)| keys::same(keys, &own)).map(|(_, name)| *name);
            assert_eq!(other, None, "{} in {} wants the same key", action.name, list.title);
            taken.push((own, action.name));
        }
    }
}
