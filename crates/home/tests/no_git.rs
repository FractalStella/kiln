//! Making a project on a computer without git. It is alone in its file: the program to use is one for the whole process.
mod common;

use common::{SIZE, click, start};
use egui::{Event, Key, Modifiers};
use kiln_project::list::Projects;
use kiln_settings::folders::Folders;

#[test]
fn a_project_is_made_and_kiln_says_that_git_does_not_keep_its_history() {
    let at = tempfile::tempdir().unwrap();
    kiln_git::run::use_program(at.path().join("no git"));
    let own = at.path().join("kiln");
    Projects::change(&Folders::inside(&own).state, |list| list.home = Some(at.path().into())).unwrap();
    let mut kiln = start(&own, SIZE);
    click(&mut kiln, "New project…");
    (0..5).for_each(|_| kiln.step());
    kiln.harness.event(Event::Text("Moss".into()));
    kiln.step();
    kiln.key(Modifiers::NONE, Key::Enter);
    kiln.until("the project", |kiln| kiln.project().is_some());
    assert!(kiln.said().contains("git could not start keeping its history"));
    assert!(at.path().join("Moss/project.kproject").is_file());
}
