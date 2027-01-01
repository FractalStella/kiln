//! The whole program, as a user meets it.
use egui::{Key, Modifiers, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use kiln_backdrop::{Backdrop, Pick};
use kiln_commands::{ActionList, fixed, keys};
use kiln_look::see_through;
use kiln_preferences::about::About;
use kiln_program::app::{App, Trouble};
use kiln_program::arguments::Arguments;
use kiln_program::modules;
use kiln_program::place::Follow;
use kiln_program::program::PARTS;
use kiln_program::updates::Installed;
use kiln_settings::folders::Folders;
use kiln_updates::update;
use kiln_window::{Page, Request};
use std::path::Path;

/// Starts a beta in `folder` with these words after its name.
fn start(folder: &Path, words: &[&str]) -> Harness<'static, Option<App>> {
    start_as(folder, words, true)
}

fn start_as(folder: &Path, words: &[&str], is_beta: bool) -> Harness<'static, Option<App>> {
    let folders = Folders::inside(folder);
    let arguments = Arguments::read(words.iter().map(Into::into)).unwrap();
    let mut harness = Harness::builder().with_size(vec2(1300.0, 800.0)).with_step_dt(0.05).build_ui_state(
        move |ui, app: &mut Option<App>| {
            let begin = || App::new(ui.ctx(), folders.clone(), &arguments, is_beta, None).follows(Follow::open(&folders.state).ok());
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
    assert!(shows(&kiln, "Paint") && !shows(&kiln, "Controls"));
    press(&mut kiln, Modifiers::CTRL | Modifiers::COMMAND, Key::K);
    type_in(&mut kiln, "show the panels");
    press(&mut kiln, Modifiers::NONE, Key::Enter);
    let page = |kiln: &mut Harness<'static, Option<App>>| kiln.state_mut().as_mut().unwrap().window().page;
    assert_eq!(page(&mut kiln), Page::Screen("gallery"));
    press(&mut kiln, Modifiers::ALT, Key::Home);
    assert_eq!(page(&mut kiln), Page::Home);
    press(&mut kiln, Modifiers::NONE, Key::F1);
    kiln.get_by_label("About Controls").click();
    kiln.run_steps(4);
    kiln.get_by_label("Open Controls").click();
    kiln.run_steps(4);
    assert_eq!(page(&mut kiln), Page::Screen("gallery"));
    assert!(kiln.query_by_label("About Controls").is_none(), "the help closed");
}

#[test]
fn it_starts_in_a_module_and_says_what_it_does_not_have() {
    let folder = tempfile::tempdir().unwrap();
    let mut kiln = start(folder.path(), &["--module", "gallery"]);
    assert_eq!(kiln.state_mut().as_mut().unwrap().window().page, Page::Screen("gallery"));
    let other = tempfile::tempdir().unwrap();
    assert!(shows(&start(other.path(), &["--module", "forge"]), "There is no module forge"));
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
    assert!(modules::screens(false).iter().all(|screen| screen.id != "gallery"));
    assert!(modules::screens(true).iter().any(|screen| screen.id == "gallery"));
    let folder = tempfile::tempdir().unwrap();
    let mut kiln = start_as(folder.path(), &["--module", "gallery"], false);
    assert!(shows(&kiln, "There is no module gallery"));
    press(&mut kiln, Modifiers::CTRL | Modifiers::COMMAND, Key::K);
    type_in(&mut kiln, "controls");
    assert!(!shows(&kiln, "Controls"));
}

#[test]
fn the_gear_the_key_and_the_help_lead_to_the_settings() {
    let folder = tempfile::tempdir().unwrap();
    let mut kiln = start_as(folder.path(), &[], false);
    let page = |kiln: &mut Harness<'static, Option<App>>| kiln.state_mut().as_mut().unwrap().window().page;
    kiln.get_by_label("Settings").click();
    kiln.run_steps(4);
    assert!(page(&mut kiln) == Page::Screen("settings") && shows(&kiln, "Show wallpapers"));
    press(&mut kiln, Modifiers::ALT, Key::Home);
    assert_eq!(page(&mut kiln), Page::Home);
    press(&mut kiln, Modifiers::CTRL | Modifiers::COMMAND, Key::Comma);
    assert_eq!(page(&mut kiln), Page::Screen("settings"));
    press(&mut kiln, Modifiers::NONE, Key::F1);
    kiln.get_by_label("Change keys…").click();
    kiln.run_steps(6);
    assert!(page(&mut kiln) == Page::Screen("settings") && !shows(&kiln, "Show wallpapers"));
}

#[test]
fn everything_kiln_is_made_with_is_listed_with_its_licence() {
    let parts = About { name: "", version: "", is_beta: false, parts: PARTS }.parts().unwrap();
    let text = |name: &str| parts.iter().find(|part| part.name.starts_with(name)).unwrap_or_else(|| panic!("{name}")).text.clone();
    assert!(parts.iter().all(|part| !part.name.is_empty() && !part.licence.is_empty()));
    for font in ["Inter", "Chakra Petch and JetBrains Mono", "Kiln Icons"] {
        assert!(text(font).contains("SIL OPEN FONT LICENSE"), "{font}");
    }
    // The two that are repaired in vendor/ are still their authors' work.
    assert!(text("egui 0.").contains("github.com/emilk/egui") && text("eframe 0.").contains("github.com/emilk/egui"));
    let not_in_kiln = |name: &str| parts.iter().all(|part| !part.name.starts_with(name));
    assert!(not_in_kiln("kiln_") && not_in_kiln("egui_kittest"), "Kiln's own crates and those of the tests");
}

#[test]
fn what_went_wrong_before_the_window_is_a_message() {
    let folder = tempfile::tempdir().unwrap();
    let folders = Folders::inside(folder.path());
    let trouble = || Some(Trouble { words: "Kiln was not updated", why: "error 5".into() });
    let mut kiln = Harness::builder().build_ui_state(
        move |ui, app: &mut Option<App>| {
            app.get_or_insert_with(|| App::new(ui.ctx(), folders.clone(), &Arguments::default(), true, None).tells(trouble()))
                .show(ui, None);
        },
        None,
    );
    kiln.run_steps(4);
    assert!(shows(&kiln, "Kiln was not updated"));
}

#[test]
fn a_new_kiln_gives_its_sign_after_its_first_frame_is_on_the_screen() {
    let folder = tempfile::tempdir().unwrap();
    let folders = Folders::inside(folder.path());
    let note = folder.path().join(".kiln.exe-update/note.json");
    std::fs::create_dir_all(note.parent().unwrap()).unwrap();
    let words = serde_json::json!({"from": "0.1.0", "to": "0.2.0", "sha256": "", "settings": folders.settings, "trying": true});
    std::fs::write(&note, words.to_string()).unwrap();
    let kiln = update::Kiln {
        version: "0.2.0".parse().unwrap(),
        program: folder.path().join("kiln.exe"),
        tools: folders.tools.clone(),
        settings: folders.settings.clone(),
    };
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, folders, &Arguments::default(), true, Some(Installed { kiln, list: "http://127.0.0.1:1/".into() }));
    ctx.run_ui(egui::RawInput::default(), |ui| app.show(ui, None)).textures_delta.clear();
    assert!(note.exists(), "it can still break while it is painted");
    ctx.run_ui(egui::RawInput::default(), |ui| app.show(ui, None)).textures_delta.clear();
    assert!(!note.exists());
}

/// What the user can rely on in every module.
#[test]
fn no_two_actions_of_a_module_want_the_same_key() {
    let modules = modules::all().iter().map(|kind| (kind.id, kind.about, kind.actions));
    let screens = modules::screens(true).iter().map(|screen| (screen.id, screen.about, screen.actions));
    // The big canvas is beside them in the help.
    let mut ids = vec![kiln_window::board().id];
    kiln_window::board().lists.into_iter().for_each(check);
    for (id, about, lists) in modules.chain(screens) {
        assert!(!ids.contains(&id), "{id} is there twice");
        ids.push(id);
        assert!(!about.is_empty());
        lists.iter().copied().for_each(check);
    }
}

#[test]
fn paint_gets_an_empty_group_in_a_new_project() {
    let folder = tempfile::tempdir().unwrap();
    let moss = kiln_project::project::Project::create(&folder.path().join("Moss"), "Moss").unwrap();
    let mut kiln = start(folder.path(), &[]);
    let ctx = kiln.ctx.clone();
    let window = kiln.state_mut().as_mut().unwrap().window();
    window.do_it(Request::Project(Some(moss.folder)), &ctx);
    window.do_it(Request::Show("paint"), &ctx);
    for _ in 0..500 {
        kiln.run_steps(1);
        if shows(&kiln, "Nothing in Paint yet") {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("Paint never came");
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

#[test]
fn home_and_a_module_have_the_wallpaper_that_was_chosen_for_them() {
    let folder = tempfile::tempdir().unwrap();
    let mut kiln = start(folder.path(), &[]);
    Backdrop::of(&kiln.ctx)
        .change(|choices| {
            choices.picture = Some("deep_slate".into());
            choices.places.insert("settings".into(), Pick::Nothing);
        })
        .unwrap();
    let shows_one = |kiln: &mut Harness<'static, Option<App>>| {
        (0..200).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(5));
            kiln.run_steps(1);
            see_through::is_on(&kiln.ctx)
        })
    };
    assert!(shows_one(&mut kiln));
    press(&mut kiln, Modifiers::CTRL | Modifiers::COMMAND, Key::Comma);
    assert!(!see_through::is_on(&kiln.ctx));
    press(&mut kiln, Modifiers::ALT, Key::Home);
    assert!(shows_one(&mut kiln));
}
