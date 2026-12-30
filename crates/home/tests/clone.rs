//! Downloading a project from a git address.
mod common;

use common::window::Kiln;
use common::{SIZE, click, place, start, wait};
use egui::{Event, Key, Modifiers};
use kiln_git::run::Git;
use kiln_project::list::Projects;
use kiln_settings::folders::Folders;
use kiln_window::Request;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The folder that stands for the server `https://kiln.invalid/`. git reads nothing of the computer's own settings. A
/// repository whose name has a file `NAME.wait` there is not done before that file is gone, and with `NAME.fails` it fails then.
fn server() -> &'static Path {
    static SERVER: OnceLock<PathBuf> = OnceLock::new();
    SERVER.get_or_init(|| {
        let server = std::env::temp_dir().join(format!("kiln-home-server-{}", std::process::id()));
        let hooks = server.join("template/hooks");
        fs::create_dir_all(&hooks).unwrap();
        let slashed = server.to_str().unwrap().replace('\\', "/");
        let hook = hooks.join("post-checkout");
        let name = r#"$(basename "$(git config remote.origin.url)")"#;
        fs::write(&hook, format!("#!/bin/sh\nwhile [ -e \"{slashed}/{name}.wait\" ]; do sleep 0.05; done\n[ ! -e \"{slashed}/{name}.fails\" ]\n")).unwrap();
        #[cfg(unix)]
        fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let settings = format!(
            "[user]\nname = Ana\nemail = ana@x\n[init]\ndefaultBranch = main\ntemplateDir = {slashed}/template\n[url \"{slashed}/\"]\ninsteadOf = https://kiln.invalid/\n"
        );
        fs::write(server.join("settings"), settings).unwrap();
        // SAFETY: every test comes here first, and waits until this is done.
        unsafe {
            std::env::remove_var("GIT_CONFIG_COUNT");
            std::env::set_var("GIT_CONFIG_NOSYSTEM", "1");
            std::env::set_var("GIT_CONFIG_GLOBAL", server.join("settings"));
        }
        server
    })
}

/// Puts a repository with these files on the server.
fn publish(name: &str, files: &[(&str, &str)]) {
    let folder = server().join(name);
    fs::create_dir_all(&folder).unwrap();
    for (file, text) in files {
        fs::write(folder.join(file), text).unwrap();
    }
    for args in [&["init", "-q"][..], &["add", "."], &["commit", "-q", "-m", "All"]] {
        Git::at(&folder, args).bytes().unwrap();
    }
}

/// Home with the window open and this address in it. New projects go in `games`.
fn asked(at: &Path, address: &str) -> Kiln {
    server();
    let own = at.join("kiln");
    Projects::change(&Folders::inside(&own).state, |list| list.home = Some(at.join("games"))).unwrap();
    let mut kiln = start(&own, SIZE);
    click(&mut kiln, "Clone from Git…");
    (0..5).for_each(|_| kiln.step());
    kiln.harness.event(Event::Text(address.into()));
    (0..2).for_each(|_| kiln.step());
    kiln
}

/// Draws until this is so.
fn wait_until(kiln: &mut Kiln, is_so: impl Fn(&Kiln) -> bool) {
    for _ in 0..2000 {
        kiln.step();
        if is_so(kiln) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("it never came");
}

#[test]
fn a_repository_is_downloaded_and_opens_as_a_project() {
    let at = tempfile::tempdir().unwrap();
    publish("moss", &[("project.godot", "config_version=5\n\n[application]\n\nconfig/name=\"Moss garden\"\n")]);
    let mut kiln = asked(at.path(), "https://kiln.invalid/moss");
    let folder = at.path().join("games/moss");
    assert!(kiln.shows(&format!("Goes in {}", folder.display())) && kiln.shows("What git says shows here"));
    kiln.key(Modifiers::NONE, Key::Enter);
    kiln.until("the project", |kiln| kiln.project().is_some());
    let project = kiln.window().project().unwrap().clone();
    assert_eq!((&*project.about.name, &project.folder), ("Moss garden", &folder), "the name is the one of its game");
    assert!(folder.join(".git").is_dir() && !kiln.shows("Clone from Git"));
    assert_eq!(fs::read_dir(at.path().join("games")).unwrap().count(), 1, "nothing is left beside it");
}

#[test]
fn a_project_of_kiln_stays_the_one_it_is() {
    let at = tempfile::tempdir().unwrap();
    let made = kiln_project::project::Project::create(&server().join("fern"), "Fern").unwrap();
    publish("fern", &[]);
    let mut kiln = asked(at.path(), "https://kiln.invalid/fern");
    kiln.key(Modifiers::NONE, Key::Enter);
    kiln.until("the project", |kiln| kiln.project().is_some());
    assert_eq!(kiln.window().project().unwrap().about, made.about);
}

#[test]
fn an_address_that_cannot_be_used_says_why() {
    let at = tempfile::tempdir().unwrap();
    fs::create_dir_all(at.path().join("games/full")).unwrap();
    fs::write(at.path().join("games/full/notes.txt"), "mine").unwrap();
    for (address, why) in [
        ("http://kiln.invalid/a", "starts with https://"),
        ("moss", "starts with https://"),
        ("https://kiln.invalid/full", "is already there"),
    ] {
        let mut kiln = asked(at.path(), address);
        assert!(kiln.shows_part(why), "{address}");
        click(&mut kiln, "Clone");
        assert!(!kiln.shows_part("Downloading"));
    }
}

#[test]
fn a_failed_download_says_why_and_can_be_tried_again() {
    let at = tempfile::tempdir().unwrap();
    let mut kiln = asked(at.path(), "https://kiln.invalid/late");
    click(&mut kiln, "Clone");
    wait(&mut kiln, "The project could not be cloned.");
    assert_eq!(fs::read_dir(at.path().join("games")).unwrap().count(), 0);
    assert!(!kiln.shows_part(".work-"), "the folder it works in is nobody's business");
    publish("late", &[("a.txt", "a")]);
    click(&mut kiln, "Try again");
    kiln.until("the project", |kiln| kiln.project().is_some());
    assert_eq!(kiln.window().project().unwrap().about.name, "late");
}

#[test]
fn a_hidden_download_goes_on_and_opens_nothing_by_itself() {
    let at = tempfile::tempdir().unwrap();
    publish("slow", &[("a.txt", "a")]);
    let gate = server().join("slow.wait");
    fs::write(&gate, "").unwrap();
    let mut kiln = asked(at.path(), "https://kiln.invalid/slow");
    click(&mut kiln, "Clone");
    wait(&mut kiln, "Cloning into");
    click(&mut kiln, "Hide");
    kiln.step();
    assert!(!kiln.shows_part("Cloning into"));
    // The button shows it again.
    click(&mut kiln, "Show the download…");
    (0..5).for_each(|_| kiln.step());
    assert!(kiln.shows_part("Cloning into"));
    kiln.key(Modifiers::NONE, Key::Escape);
    let ctx = kiln.harness.ctx.clone();
    kiln.window().do_it(Request::Show("team"), &ctx);
    fs::remove_file(&gate).unwrap();
    let list = Folders::inside(&at.path().join("kiln")).state;
    kiln.until("the end", |_| !Projects::load(&list).unwrap().value.known.is_empty());
    assert!(kiln.said().contains("slow is downloaded") && kiln.window().project().is_none());
    assert_eq!(kiln.window().open.shown().unwrap().kind.id, "team");
    kiln.key(Modifiers::ALT, Key::Home);
    kiln.step();
    assert!(place(&kiln, "slow").is_positive() && kiln.shows("Clone from Git…"));
}

#[test]
fn a_hidden_download_that_fails_is_said() {
    let at = tempfile::tempdir().unwrap();
    publish("broken", &[("a.txt", "a")]);
    let gate = server().join("broken.wait");
    fs::write(&gate, "").unwrap();
    fs::write(server().join("broken.fails"), "").unwrap();
    let mut kiln = asked(at.path(), "https://kiln.invalid/broken");
    click(&mut kiln, "Clone");
    wait(&mut kiln, "Cloning into");
    kiln.key(Modifiers::NONE, Key::Escape);
    fs::remove_file(&gate).unwrap();
    wait_until(&mut kiln, |kiln| kiln.shows("Clone from Git…"));
    assert!(kiln.said().contains("could not be cloned"));
    click(&mut kiln, "Clone from Git…");
    wait(&mut kiln, "The project could not be cloned.");
}

#[test]
fn what_came_to_its_place_meanwhile_is_not_written_over() {
    let at = tempfile::tempdir().unwrap();
    publish("oak", &[("a.txt", "a")]);
    let mut kiln = asked(at.path(), "https://kiln.invalid/oak");
    // A file, not a folder, with the same name.
    fs::create_dir_all(at.path().join("games")).unwrap();
    fs::write(at.path().join("games/oak"), "mine").unwrap();
    click(&mut kiln, "Clone");
    kiln.step();
    assert!(kiln.shows_part("is already there") && !kiln.shows_part("Downloading"));
    assert_eq!(fs::read_to_string(at.path().join("games/oak")).unwrap(), "mine");
}

#[test]
fn an_empty_folder_is_not_in_the_way_and_a_damaged_project_is_not_kept() {
    let at = tempfile::tempdir().unwrap();
    publish("ivy", &[("project.kproject", "{ broken")]);
    fs::create_dir_all(at.path().join("games/ivy")).unwrap();
    let mut kiln = asked(at.path(), "https://kiln.invalid/ivy");
    click(&mut kiln, "Clone");
    wait(&mut kiln, "could not be opened as a project");
    assert_eq!(fs::read_dir(at.path().join("games/ivy")).unwrap().count(), 0);
    fs::remove_file(server().join("ivy/project.kproject")).unwrap();
    publish("ivy", &[("a.txt", "a")]);
    click(&mut kiln, "Try again");
    kiln.until("the project", |kiln| kiln.project().is_some());
}
