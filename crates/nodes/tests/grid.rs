//! Tests of the board of a project, on which the boards of its documents stand.

mod common;

use common::{Project, picture_kinds};
use kiln_nodes::board::{Board, Comment, Group, Item, Place, Standing};
use kiln_nodes::id::Id;
use kiln_nodes::merge::merge;
use kiln_nodes::save::{read, reads_back, write};
use kiln_nodes::wires::Refused;
use serde_json::{Map, Value, json};

/// A project whose two documents stand in the groups of their modules. Gives the project's own id and both groups.
fn on_a_grid() -> (Project, Id, [Id; 2]) {
    let mut project = Project::new();
    let grid = Id::random();
    project.boards.insert(grid, Board::new(grid, picture_kinds()));
    let of = |module: &str| Group { name: module.into(), module: Some(module.into()), home: Some([0, 0, 400, 300]), ..Group::default() };
    let (pictures, shapes) = (project.pictures, project.shapes);
    let groups = ["pictures", "shapes"].map(|module| project.whole().group(grid, &[], &[], of(module)).unwrap().0);
    for (document, group) in [pictures, shapes].into_iter().zip(groups) {
        drop(project.whole().add_document(grid, document, Standing { at: [10, 20], group: Some(group), ..Standing::default() }));
    }
    (project, grid, groups)
}

#[test]
fn a_document_goes_and_comes_back_with_its_whole_board() {
    let (mut project, grid, _) = on_a_grid();
    let document = project.pictures;
    let (front, blur) = (project.picture("Front"), project.node("blur"));
    project.join(front, blur, "picture");
    project.there_and_back(|whole| whole.remove(&[Place::document(grid, document)]).unwrap());
    assert!(!project.boards.contains_key(&document) && !project.boards[&grid].has(Item::Document(document)));
}

#[test]
fn a_document_goes_when_all_on_its_board_is_deleted() {
    let (mut project, grid, _) = on_a_grid();
    let document = project.pictures;
    let (front, back) = (project.picture("Front"), project.picture("Back"));
    let change = project.whole().remove(&[front]).unwrap();
    assert!(project.boards[&grid].has(Item::Document(document)) && !change.documents().contains(&grid));
    let change = project.whole().remove(&[back]).unwrap();
    assert!(!project.boards.contains_key(&document) && !project.boards[&grid].has(Item::Document(document)));
    assert_eq!(change.documents(), [grid, document].into());
}

#[test]
fn a_document_that_another_uses_stays() {
    let (mut project, grid, _) = on_a_grid();
    let (hero, house) = (project.shape("Hero"), project.picture("House"));
    project.join(hero, house, "layer");
    let document = Place::document(grid, project.shapes);
    assert!(matches!(project.whole().remove(&[document]), Err(Refused::InUse { users, .. }) if users == [house]));
    drop(project.whole().remove(&[document, house]).unwrap());
    assert!(!project.boards.contains_key(&project.shapes));
}

#[test]
fn a_document_stays_in_the_group_of_its_module() {
    let (mut project, grid, [pictures, shapes]) = on_a_grid();
    let item = Item::Document(project.pictures);
    assert_eq!(project.whole().put_in(grid, &[item], &[], Some(shapes)).err(), Some(Refused::OtherModule));
    let (inner, _) = project.whole().group(grid, &[item], &[], Group::default()).unwrap();
    assert_eq!(project.boards[&grid].groups[&inner].group, Some(pictures));
    drop(project.whole().put_in(grid, &[item], &[], None).unwrap());
    assert_eq!(project.boards[&grid].group_of(item), Some(pictures));
    let both = [item, Item::Document(project.shapes)];
    let before = project.boards[&grid].groups.len();
    assert_eq!(project.whole().group(grid, &both, &[], Group::default()).err(), Some(Refused::OtherModule));
    assert_eq!(project.boards[&grid].groups.len(), before);
}

#[test]
fn the_group_of_a_module_stands_by_itself() {
    let (mut project, grid, [pictures, shapes]) = on_a_grid();
    assert_eq!(project.whole().put_in(grid, &[], &[pictures], Some(shapes)).err(), Some(Refused::ModuleGroup));
    assert!(project.whole().ungroup(grid, &[pictures]).is_empty());
    assert!(project.whole().remove_group(grid, pictures).is_empty(), "a document is in it");
    let pictures = project.pictures;
    drop(project.whole().remove(&[Place::document(grid, pictures)]).unwrap());
    assert!(project.boards[&grid].groups.contains_key(&pictures), "an empty one stays");
    project.there_and_back(|whole| whole.remove_group(grid, pictures));
}

#[test]
fn the_board_of_a_project_reads_back() {
    let (mut project, grid, _) = on_a_grid();
    drop(project.whole().add_comment(grid, Comment { text: "Later".into(), ..Comment::default() }));
    let board = &project.boards[&grid];
    let file = write(board);
    assert!(reads_back(board, &file));
    assert_eq!(file["documents"][0]["at"], json!([10, 20]));
}

#[test]
fn a_module_that_two_people_added_has_one_group() {
    let id = Id::random;
    let file = |group: Id, document: Id| -> Map<String, Value> {
        let file = json!({
            "groups": [{"id": group.to_string(), "name": "Paint", "module": "paint", "home": [0, 0, 9, 9]}],
            "documents": [{"id": document.to_string(), "group": group.to_string()}],
        });
        file.as_object().unwrap().clone()
    };
    let (mine, theirs) = (file(id(), id()), file(id(), id()));
    let merged = merge(&Map::new(), &mine, &theirs);
    assert!(merged.clashes.is_empty());
    let found = read(id(), picture_kinds(), &merged.file);
    assert!(found.wrongs.is_empty() && found.mended.len() == 1, "{:?} {:?}", found.wrongs, found.mended);
    assert_eq!((found.board.groups.len(), found.board.documents.len()), (1, 2));
    let group = found.board.module_group("paint");
    assert!(group.is_some() && found.board.documents.values().all(|standing| standing.group == group));
}

#[test]
fn two_people_who_open_the_same_drawing_first_are_not_asked_about_its_group() {
    let document = Id::random();
    let file = |group: Id, newer: &str| -> Map<String, Value> {
        let file = json!({
            "groups": [{"id": group.to_string(), "name": "Paint", "module": "paint", newer: 1}],
            "documents": [{"id": document.to_string(), "group": group.to_string()}],
        });
        file.as_object().unwrap().clone()
    };
    let merged = merge(&Map::new(), &file(Id::random(), "of_mine"), &file(Id::random(), "of_theirs"));
    assert!(merged.clashes.is_empty(), "{:?}", merged.clashes);
    let found = read(Id::random(), picture_kinds(), &merged.file);
    let group = found.board.module_group("paint").unwrap();
    assert_eq!((found.board.groups.len(), found.board.documents[&document].group), (1, Some(group)));
    let other = &found.board.groups[&group].other;
    assert!(other.contains_key("of_mine") && other.contains_key("of_theirs"), "{other:?}");
}
