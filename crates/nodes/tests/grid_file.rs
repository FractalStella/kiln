//! Tests of `project.kgrid`.

use std::fs;

use kiln_nodes::board::{Board, Comment, Group, Standing};
use kiln_nodes::grid::{self, Grid};
use kiln_nodes::id::Id;
use kiln_project::project::Project;
use semver::Version;
use serde_json::{Map, Value, json};

fn project() -> (tempfile::TempDir, Project, Id) {
    let at = tempfile::tempdir().unwrap();
    let project = Project::create_in(at.path(), "Game").unwrap();
    let id = project.about.id.parse().expect("the id of a project has the form of any other");
    (at, project, id)
}

/// A canvas with a module, a drawing in it, and a comment.
fn full(id: Id) -> Board {
    let mut board = Grid::empty(id).board;
    let group = Id::random();
    board
        .groups
        .insert(group, Group { name: "Paint".into(), module: Some("paint".into()), home: Some([0, 0, 90, 90]), ..Group::default() });
    board.documents.insert(Id::random(), Standing { at: [5, -6], group: Some(group), ..Standing::default() });
    board.comments.insert(Id::random(), Comment { text: "Later".into(), ..Comment::default() });
    board
}

#[test]
fn a_canvas_opens_as_it_was_saved() {
    let (_at, project, id) = project();
    let file = grid::file_of(&project);
    let none = grid::read(&file, id).unwrap();
    assert!(none.board.items().next().is_none() && none.wrongs.is_empty());
    let (board, other) = (full(id), Map::from_iter([("of_a_newer_kiln".into(), json!([1]))]));
    grid::write(&project, &board, &other, &Version::new(1, 2, 3)).unwrap();
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("{\n  \"kiln\": \"grid\",\n  \"format\": 1,\n  \"kiln_version\": \"1.2.3\""), "{text}");
    let read = grid::read(&file, id).unwrap();
    assert_eq!((&read.board.groups, &read.board.documents, &read.board.comments), (&board.groups, &board.documents, &board.comments));
    assert_eq!(read.other, other);
    assert!(read.wrongs.is_empty() && read.mended.is_empty());
    let copy = Grid::from_document(id, &grid::to_document(&board, &other, &Version::new(1, 2, 3)).unwrap()).unwrap();
    assert_eq!((copy.board.groups, copy.other), (board.groups, other));
}

#[test]
fn a_damaged_canvas_opens_as_far_as_it_can_be_read() {
    let (_at, project, id) = project();
    let file = grid::file_of(&project);
    fs::write(&file, "{ \"groups\": [").unwrap();
    assert_eq!(grid::read(&file, id).unwrap().wrongs.len(), 1);
    let (good, bad) = (Id::random().to_string(), "not an id");
    fs::write(
        &file,
        json!({"kiln": "grid", "format": 1, "comments": [{"id": good, "text": "Here"}, {"id": bad}], "groups": 5}).to_string(),
    )
    .unwrap();
    let read = grid::read(&file, id).unwrap();
    assert_eq!((read.board.comments.len(), read.wrongs.len()), (1, 2));
    for file_of_others in
        [json!({"kiln": "grid", "format": 99}), json!({"kiln": "grid", "format": "2"}), json!({"kiln": "grid"}), json!({})]
    {
        fs::write(&file, file_of_others.to_string()).unwrap();
        assert!(grid::read(&file, id).is_err(), "{file_of_others} would be saved over");
    }
}

/// The text of a big canvas, as git gives it.
fn bytes(board: &Board, version: Version) -> Vec<u8> {
    grid::to_document(board, &Map::new(), &version).unwrap().entries.0.into_values().next().unwrap()
}

#[test]
fn two_people_on_the_big_canvas() {
    let base = full(Id::random());
    let (group, drawing) = (*base.groups.keys().next().unwrap(), *base.documents.keys().next().unwrap());
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    mine.documents.get_mut(&drawing).unwrap().at = [50, 60];
    theirs.comments.insert(Id::random(), Comment { text: "Theirs".into(), ..Comment::default() });
    let old = Version::new(1, 0, 0);
    let (merged, clashes, told) =
        grid::merge(&bytes(&base, old.clone()), &bytes(&mine, old.clone()), &bytes(&theirs, Version::new(1, 1, 0))).unwrap();
    assert!(clashes.is_empty() && told.is_empty(), "{clashes:?} {told:?}");
    let file: Map<String, Value> = serde_json::from_slice(&merged).unwrap();
    assert_eq!((&file["kiln"], &file["kiln_version"]), (&json!("grid"), &json!("1.1.0")));
    let (_at, project, _) = project();
    fs::write(grid::file_of(&project), &merged).unwrap();
    let read = grid::read(&grid::file_of(&project), base.id).unwrap();
    assert!(read.wrongs.is_empty());
    assert_eq!(read.board.documents[&drawing].at, [50, 60]);
    assert_eq!(read.board.comments.len(), 2);

    // Both gave the group another name: mine stays, and it is told.
    mine.groups.get_mut(&group).unwrap().name = "Drawings".into();
    theirs.groups.get_mut(&group).unwrap().name = "Pictures".into();
    let (merged, clashes, told) =
        grid::merge(&bytes(&base, old.clone()), &bytes(&mine, old.clone()), &bytes(&theirs, old.clone())).unwrap();
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(clashes, ["the name of Drawings on the big canvas"]);
    assert!(String::from_utf8(merged).unwrap().contains("Drawings"));
    // What one deleted and the other changed stays, and that is told.
    mine = base.clone();
    mine.documents.remove(&drawing);
    theirs = base.clone();
    theirs.documents.get_mut(&drawing).unwrap().at = [1, 2];
    let (_, clashes, told) = grid::merge(&bytes(&base, old.clone()), &bytes(&mine, old.clone()), &bytes(&theirs, old.clone())).unwrap();
    assert!(clashes.is_empty() && told.len() == 1, "{clashes:?} {told:?}");

    assert!(grid::merge(&bytes(&base, old.clone()), b"<<<<<<< mine", &bytes(&theirs, old)).is_none());
}
