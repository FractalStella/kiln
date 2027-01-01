//! Tests of the list of projects.

use std::fs;
use std::thread;

use kiln_project::list::{COLOURS, Projects};
use kiln_project::project::Project;

#[test]
fn projects_are_remembered_with_what_the_user_says_about_them() {
    let at = tempfile::tempdir().unwrap();
    let state = at.path().join("state");
    assert_eq!(Projects::load(&state).unwrap().value, Projects::default());
    let mut projects = ["beta", "Alpha", "gamma"].map(|name| Project::create_in(at.path(), name).unwrap());
    Projects::change(&state, |list| {
        projects.iter().for_each(|project| list.add(project));
        let gamma = list.find(&projects[2].folder).unwrap();
        (gamma.pinned, gamma.notes) = (true, "mine".into());
        list.last = Some(projects[2].folder.clone());
        list.latest = list.last.clone();
    })
    .unwrap();
    projects[2].change(|about| about.name = "Delta".into()).unwrap();
    let list = Projects::change(&state, |list| list.add(&projects[2])).unwrap().value;
    let shown: Vec<_> = list.sorted().into_iter().map(|known| (known.name.as_str(), known.colour, known.notes.as_str())).collect();
    assert_eq!(shown, [("Delta", COLOURS[2], "mine"), ("Alpha", COLOURS[1], ""), ("beta", COLOURS[0], "")]);
    assert_eq!(Projects::load(&state).unwrap().value, list);

    let list = Projects::change(&state, |list| list.forget(&projects[2].folder)).unwrap().value;
    assert_eq!((list.known.len(), list.last, list.latest), (2, None, None));
    assert!(projects[2].folder.exists());
}

#[test]
fn a_project_is_known_by_every_way_to_write_its_folder() {
    let at = tempfile::tempdir().unwrap();
    let project = Project::create_in(at.path(), "Game").unwrap();
    let mut list = Projects::default();
    list.add(&project);
    let other_way = Project::open(&at.path().join("Game").join("..").join("Game")).unwrap();
    list.add(&other_way);
    assert_eq!(list.known.len(), 1);
    fs::remove_dir_all(&project.folder).unwrap();
    assert!(list.find(&project.folder).is_some(), "it is found also when its folder is gone");
}

#[test]
fn new_projects_go_where_the_user_wants() {
    let mut list = Projects::default();
    assert!(list.home().unwrap().ends_with("Kiln"));
    list.home = Some("/games".into());
    assert_eq!(list.home(), Some("/games".into()));
}

#[test]
fn what_a_newer_kiln_wrote_stays() {
    let at = tempfile::tempdir().unwrap();
    let file = at.path().join("projects.json");
    fs::write(&file, r#"{"known": [{"folder": "/a", "name": "A", "newer": 1}], "newest": 2}"#).unwrap();
    Projects::change(at.path(), |list| list.known[0].pinned = true).unwrap();
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("\"newer\": 1") && text.contains("\"newest\": 2") && text.contains("\"pinned\": true"), "{text}");
    assert!(text.contains("\"update_game_on_save\": true"), "on for a project that says nothing of it: {text}");
}

#[test]
fn two_kilns_do_not_forget_each_others_projects() {
    let at = tempfile::tempdir().unwrap();
    let state = at.path().join("state");
    thread::scope(|threads| {
        for n in 0..8 {
            let (at, state) = (at.path(), &state);
            threads.spawn(move || {
                let project = Project::create_in(at, &format!("Game {n}")).unwrap();
                Projects::change(state, |list| list.add(&project)).unwrap();
            });
        }
    });
    assert_eq!(Projects::load(&state).unwrap().value.known.len(), 8);
}

#[test]
fn a_damaged_list_is_kept_aside() {
    let at = tempfile::tempdir().unwrap();
    let file = at.path().join("projects.json");
    for text in ["{half", "[]]"] {
        fs::write(&file, text).unwrap();
        let loaded = Projects::load(at.path()).unwrap();
        assert_eq!(loaded.value, Projects::default());
        assert_eq!(fs::read_to_string(loaded.damaged.unwrap()).unwrap(), text, "each one is kept");
        assert_eq!(Projects::load(at.path()).unwrap().damaged, None);
    }
    // It is there and cannot be opened: nothing takes its place.
    fs::create_dir(&file).unwrap();
    assert!(Projects::change(at.path(), |list| list.home = Some("x".into())).is_err() && file.is_dir());
}
