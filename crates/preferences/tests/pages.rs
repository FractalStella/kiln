//! The screen and its pages, used as a user does.
mod common;

use common::{WIDE, open, open_sized};
use egui::{Key, vec2};
use egui_kittest::kittest::{By, NodeT, Queryable};
use kiln_commands::Keys;
use kiln_look::Density;
use kiln_panels::Fit;
use kiln_preferences::{Interface, Page, SETTINGS};
use kiln_project::list::Projects;
use kiln_project::people::{Person, me, set_me};
use kiln_project::project::Project;
use kiln_window::{Request, zoom};

#[test]
fn every_page_has_a_place_in_the_list_and_an_action() {
    let ids: Vec<_> = Page::all().map(Page::id).collect();
    let actions: Vec<_> = SETTINGS.actions[0].actions().map(|action| action.id).collect();
    assert_eq!(ids, actions);
}

#[test]
fn a_search_finds_the_page_of_a_setting() {
    let hits = |typed: &str| Page::all().filter(|page| page.found(typed)).collect::<Vec<_>>();
    assert_eq!(hits("ligat"), [Page::Text]);
    assert_eq!(hits("Interface sc"), [Page::Text]);
    assert_eq!(hits("licen"), [Page::About]);
    assert_eq!(hits("import"), [Page::Yours]);
    assert_eq!(hits("disk"), [Page::Storage]);
    assert_eq!(hits("betas"), [Page::Updates]);
    assert_eq!(hits("").len(), Page::all().count());
    assert!(hits("zebra").is_empty());
}

#[test]
fn enter_in_the_search_opens_the_first_page_it_finds() {
    let folder = tempfile::tempdir().unwrap();
    let mut settings = open(&folder, Page::Text);
    settings.click("Search settings");
    settings.type_in("shortcuts");
    assert!(!settings.shows("Storage") && settings.is_on(Page::Text));
    settings.key(Key::Enter);
    assert!(settings.is_on(Page::Keys));
}

#[test]
fn nothing_is_cut_off_in_a_small_window() {
    let folder = tempfile::tempdir().unwrap();
    // Kiln's smallest window, and the same with the interface at 150%.
    for size in [vec2(1024.0, 700.0), vec2(1024.0 / 1.5, 700.0 / 1.5), vec2(500.0, 460.0)] {
        for page in Page::all() {
            let settings = open_sized(folder.path(), page, size);
            for node in settings.harness.query_all(By::new().predicate(|_| true)) {
                // What is scrolled out of view has no place.
                let Some(at) = node.accesskit_node().raw_bounds() else { continue };
                let name = node.accesskit_node().label().unwrap_or_default();
                assert!(at.x1 <= f64::from(size.x) + 1.0, "{page:?} at {size:?}: {name:?} ends at {}", at.x1);
            }
        }
    }
}

#[test]
fn a_narrow_window_has_the_pages_in_a_drop_down() {
    let folder = tempfile::tempdir().unwrap();
    let mut settings = open_sized(folder.path(), Page::Text, vec2(500.0, 460.0));
    assert!(settings.harness.query_by_label("Search settings").is_none());
    settings.click("Page");
    settings.click("Storage");
    assert!(settings.is_on(Page::Storage));
}

#[test]
fn choices_are_used_at_once_and_after_a_restart() {
    let folder = tempfile::tempdir().unwrap();
    let mut settings = open(&folder, Page::Text);
    settings.click("Compact");
    settings.click("Ligatures");
    settings.click("Panels and layout");
    settings.click(Fit::Strips.name());
    let wanted = Interface { density: Density::Compact, ligatures: false, fit: Fit::Strips, ..Interface::default() };
    assert_eq!(settings.preferences().interface(), wanted);
    let again = open(&folder, Page::Text);
    assert_eq!(again.preferences().interface(), wanted);
    let ctx = &again.harness.ctx;
    assert_eq!((Density::of(ctx), Fit::of(ctx)), (Density::Compact, Fit::Strips));
    assert!(again.harness.state().trouble.is_none());
}

#[test]
fn a_damaged_file_is_kept_and_the_user_is_told() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(folder.path().join("settings")).unwrap();
    std::fs::write(folder.path().join("settings/interface.json"), "{ not json").unwrap();
    let settings = open(&folder, Page::Text);
    assert_eq!(settings.preferences().interface(), Interface::default());
    let (_, kept) = settings.harness.state().trouble.clone().unwrap();
    assert_eq!(std::fs::read_to_string(kept).unwrap(), "{ not json");
}

#[test]
fn a_file_that_breaks_while_kiln_is_open_loses_no_choice() {
    let folder = tempfile::tempdir().unwrap();
    let mut settings = open(&folder, Page::Text);
    settings.click("Ligatures");
    std::fs::write(folder.path().join("settings/interface.json"), "{ not json").unwrap();
    settings.click("Large");
    let wanted = Interface { density: Density::Large, ligatures: false, ..Interface::default() };
    assert_eq!(open(&folder, Page::Text).preferences().interface(), wanted);
}

#[test]
fn a_choice_that_cannot_be_saved_does_not_change() {
    let folder = tempfile::tempdir().unwrap();
    let mut settings = open(&folder, Page::Text);
    // A folder in the place of the file.
    std::fs::create_dir_all(folder.path().join("settings/interface.json")).unwrap();
    settings.click("Large");
    settings.wait_said("This choice could not be saved");
    assert_eq!(settings.preferences().interface(), Interface::default());
}

#[test]
fn the_size_of_the_interface_changes_in_steps() {
    let folder = tempfile::tempdir().unwrap();
    let mut settings = open_sized(folder.path(), Page::Text, WIDE);
    settings.click("Interface size");
    settings.click("125%");
    assert_eq!(zoom::percent(&settings.harness.ctx), 125);
    zoom::set(&settings.harness.ctx, 400);
    settings.steps();
    assert_eq!(zoom::percent(&settings.harness.ctx), 150);
}

#[test]
fn the_help_leads_to_the_keys_of_a_module() {
    let folder = tempfile::tempdir().unwrap();
    let mut settings = open(&folder, Page::Text);
    settings.preferences().turn_to_keys(Some("board"));
    settings.steps();
    assert!(settings.is_on(Page::Keys) && settings.shows("Add a card") && !settings.shows("Pen"));
    settings.preferences().turn_to_keys(None);
    settings.steps();
    assert!(settings.shows("Add a card") && settings.shows("Pen"));
    // It asked once: another page can be shown again.
    settings.click("Storage");
    assert!(settings.is_on(Page::Storage));
}

#[test]
fn a_name_is_saved_while_it_is_typed_and_keeps_the_rest_of_the_person() {
    let folder = tempfile::tempdir().unwrap();
    let state = folder.path().join("state");
    let mut ada = Person::default();
    (ada.name, ada.github) = ("Ada".into(), "ada".into());
    set_me(&state, Some(&ada)).unwrap();
    let mut settings = open(&folder, Page::Computer);
    let saved = || me(&state).unwrap().value.unwrap();
    settings.click("Your name");
    settings.key(Key::End);
    settings.type_in(" ");
    settings.type_in("L.");
    // Leaving at once loses nothing.
    settings.click("Storage");
    assert_eq!((saved().name.as_str(), saved().github.as_str()), ("Ada L.", "ada"));
}

#[test]
fn without_a_name_git_is_offered() {
    let folder = tempfile::tempdir().unwrap();
    let mut settings = open(&folder, Page::Computer);
    settings.click("Use my git name");
    // Whatever git says on this computer: a name that is saved, or a word that there is none.
    settings.wait("an answer of git", |settings| {
        me(&settings.folders.state).unwrap().value.is_some() || settings.shows("Git has no name on this computer")
    });
}

#[test]
fn new_projects_go_in_the_folder_that_the_user_chose() {
    let folder = tempfile::tempdir().unwrap();
    let mut settings = open(&folder, Page::Computer);
    let state = settings.folders.state.clone();
    let home = || Projects::load(&state).unwrap().value.home;
    // One in a project is refused.
    let project = folder.path().join("Moss");
    Project::create(&project, "Moss").unwrap();
    *settings.files.lock().unwrap() = vec![project];
    let before = home();
    settings.click("Change…");
    settings.wait_said("This folder is in a project");
    assert_eq!(home(), before);
    // The answer counts also when another page shows by then.
    let games = folder.path().join("games");
    *settings.files.lock().unwrap() = vec![games.clone()];
    settings.click("Change…");
    settings.click("Storage");
    settings.wait("the folder", |_| home().as_ref() == Some(&games));
    settings.click("This computer");
    assert!(settings.shows(&games.display().to_string()));
    settings.click("Use the usual folder");
    assert_eq!(home(), None);
}

#[test]
fn the_licence_of_every_part_can_be_found_and_read() {
    let folder = tempfile::tempdir().unwrap();
    let mut settings = open(&folder, Page::About);
    assert!(settings.shows("Kiln Beta 1.2.3-beta.4") && settings.shows("The font of the text."));
    settings.click("Find a part or a licence");
    settings.type_in("apache");
    assert!(settings.shows("Draws the interface.") && settings.harness.query_by_label("Inter").is_none());
    settings.type_in("zebra");
    assert!(settings.shows("Nothing found"));
}

#[test]
fn an_import_changes_what_shows_and_can_be_undone() {
    let (from, to) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut other = open(&from, Page::Text);
    other.click("Large");
    std::fs::create_dir_all(other.folders.library.join("brushes")).unwrap();
    std::fs::write(other.folders.library.join("brushes/soft"), "a brush").unwrap();
    std::fs::write(other.folders.settings.join("shortcuts.json"), r#"{"draw": {"pen": {"keys": "Q"}}}"#).unwrap();
    let zip = from.path().join("mine.zip");
    other.click("Your settings");
    *other.files.lock().unwrap() = vec![zip.clone()];
    other.click("Export…");
    other.wait_said("Your settings are in mine.zip");

    let mut settings = open(&to, Page::Text);
    settings.click("Compact");
    settings.click("Your settings");
    *settings.files.lock().unwrap() = vec![zip];
    settings.click("Import…");
    settings.wait_for("1 replaces yours");
    assert_eq!(settings.preferences().interface().density, Density::Compact, "nothing changed before the yes");
    settings.click("Import");
    // It ends while another module is on the screen.
    settings.harness.state_mut().is_hidden = true;
    settings.wait_said("The settings were imported");
    assert_eq!(settings.harness.state().asked, [Request::LookAgain], "the window has settings too");
    settings.harness.state_mut().is_hidden = false;
    settings.steps();
    let ctx = settings.harness.ctx.clone();
    assert_eq!((settings.preferences().interface().density, Density::of(&ctx)), (Density::Large, Density::Large));
    assert!(Keys::of(&ctx).any_changed(settings.preferences().modules()[0].lists[0]));
    assert!(settings.folders.library.join("brushes/soft").is_file());
    settings.click("Undo import…");
    settings.click("Cancel");
    assert_eq!(settings.preferences().interface().density, Density::Large);
    settings.click("Undo import…");
    settings.click("Undo import");
    settings.wait_said("The import was undone");
    assert_eq!(Density::of(&ctx), Density::Compact);
    assert!(!settings.folders.library.join("brushes/soft").exists());
}

#[test]
fn a_file_that_is_no_export_changes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let mut settings = open(&folder, Page::Yours);
    let file = folder.path().join("cat.zip");
    std::fs::write(&file, "meow").unwrap();
    *settings.files.lock().unwrap() = vec![file];
    settings.click("Import…");
    settings.wait_said("cat.zip has no settings of Kiln");
    assert!(!settings.shows("Import settings") && !settings.folders.can_undo_import());
}

#[test]
fn the_user_chooses_whether_to_hear_of_betas() {
    let folder = tempfile::tempdir().unwrap();
    let mut settings = open(&folder, Page::Updates);
    let hears = |settings: &common::Settings| settings.preferences().hears_of_betas();
    assert!(hears(&settings) && settings.shows("You have 1.2.3-beta.4"), "a beta does by itself");
    settings.click("Finished");
    assert!(!hears(&settings));
    assert!(!hears(&open(&folder, Page::Updates)), "it is kept");
    settings.click("Betas too");
    assert!(hears(&settings));
    assert_eq!(settings.preferences().interface(), Interface::default(), "what a beta does by itself is no choice");
}
