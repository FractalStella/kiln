//! The big canvas of a whole project: each module is a group on it, and its drawings stand in that group.
mod module;

use egui::{Color32, Key, Modifiers, PointerButton, pos2, vec2};
use kiln_look::Icon;
use kiln_nodes::board::{Board, Canvas, Group, Item, Place, Standing};
use kiln_nodes::id::Id;
use kiln_nodes::kind::Kinds;
use kiln_work::board::{Offer, Thing};
use module::desk::{Desk, SCREEN};
use module::project::Project;
use std::sync::Arc;

/// A project with two drawings in the group "Draw" and one in "Shapes".
struct Three {
    desk: Desk<'static>,
    grid: Id,
    draw: Id,
    shapes: Id,
    /// Two canvases of the first drawing, the one of the second, and the one of Shapes.
    places: [Place; 4],
}

fn three() -> Three {
    let mut project = Project::empty();
    let (grid, first, second) = (Id::random(), project.pictures, Id::random());
    let kinds = project.boards[&first].kinds.clone();
    project.boards.insert(second, Board::new(second, kinds));
    project.boards.insert(grid, Board::new(grid, Arc::new(Kinds::new(&[], &[]))));
    let (front, back) = (project.picture("Front", [0, 0], vec![]), project.picture("Back", [0, 280], vec![]));
    project.pictures = second;
    let moss = project.picture("Moss", [0, 0], vec![]);
    project.pictures = first;
    let star = project.shape("Star", [0, 0], vec![]);
    let group = |key: &str, home| Group { name: key.into(), module: Some(key.into()), home: Some(home), ..Group::default() };
    let mut add = |key, home| project.change(|whole| whole.group(grid, &[], &[], group(key, home))).expect("nothing is in it").0;
    let (draw, shapes) = (add("draw", [0, 0, 900, 700]), add("shapes", [1300, 0, 500, 400]));
    for (document, at, group) in [(first, [40, 60], draw), (second, [500, 60], draw), (project.shapes, [1340, 60], shapes)] {
        drop(project.change(|whole| whole.add_document(grid, document, Standing { at, group: Some(group), ..Standing::default() })));
    }
    project.view.project = Some(grid);
    Three { desk: Desk::new(project), grid, draw, shapes, places: [front, back, moss, star] }
}

impl Three {
    fn standing(&mut self, place: Place) -> Standing {
        let grid = self.grid;
        self.desk.project().boards[&grid].documents[&place.document].clone()
    }
    fn canvas(&mut self, place: Place) -> Canvas {
        self.desk.project().boards[&place.document].canvases[&place.item.id()].clone()
    }
}

#[test]
fn a_drawing_moves_as_a_whole_when_all_of_it_is_dragged() {
    let mut three = three();
    let [front, _, moss, _] = three.places;
    let (stood, canvas) = (three.standing(moss), three.canvas(moss));
    let name = three.desk.name(moss);
    three.desk.drag(name, name + vec2(0.0, 60.0));
    assert!(three.standing(moss).at[1] > stood.at[1]);
    assert_eq!(three.canvas(moss).at, canvas.at, "nothing changed in its own file");
    // Of a drawing with more in it, only what is dragged moves.
    let (stood, canvas) = (three.standing(front), three.canvas(front));
    let name = three.desk.name(front);
    three.desk.drag(name, name + vec2(0.0, -20.0));
    assert_eq!(three.standing(front), stood);
    assert_ne!(three.canvas(front).at, canvas.at);
    three.desk.undo();
    assert_eq!(three.canvas(front).at, canvas.at);
    three.desk.undo();
    assert_eq!(three.standing(moss).at[0], 500);
    assert_eq!(three.standing(moss).at[1], 60);
}

#[test]
fn a_drawing_stays_with_its_module() {
    let mut three = three();
    let [_, _, moss, star] = three.places;
    let (draw, name, onto) = (three.draw, three.desk.name(moss), three.desk.at(star).center());
    three.desk.drag(name, onto);
    let group = three.standing(moss).group;
    assert!(group.is_none() || group == Some(draw), "it is never in the group of another module");
}

#[test]
fn what_is_in_two_drawings_can_be_in_one_group() {
    let mut three = three();
    let [front, back, moss, _] = three.places;
    three.desk.click(three.desk.name(front));
    for place in [back, moss] {
        three.desk.click_with(PointerButton::Primary, three.desk.name(place), Modifiers::SHIFT);
    }
    three.desk.key(Modifiers::COMMAND, Key::G);
    three.desk.type_in("Studies");
    let (grid, draw) = (three.grid, three.draw);
    let board = &three.desk.project().boards[&grid];
    let (id, group) = board.groups.iter().find(|(_, group)| group.name == "Studies").expect("the group is on the project's own board");
    assert_eq!(group.group, Some(draw), "it is inside the group of the module");
    let inside: Vec<Item> = board.items_in(*id).collect();
    assert!(inside.len() == 2 && [front, moss].iter().all(|place| inside.contains(&Item::Document(place.document))));
}

#[test]
fn a_closed_module_hides_what_is_in_it() {
    let mut three = three();
    let [front, _, moss, star] = three.places;
    assert_ne!(three.desk.at(front), three.desk.at(moss));
    let (grid, draw) = (three.grid, three.draw);
    three.desk.project().view.closed.insert((grid, draw));
    three.desk.steps(3);
    assert_eq!(three.desk.at(front), three.desk.at(moss), "both are where the small box is");
    assert!(!three.desk.project().asked.contains(&front) && three.desk.project().asked.contains(&star));
}

#[test]
fn a_press_tells_which_module_it_was_in() {
    let mut three = three();
    let [front, _, _, star] = three.places;
    for (place, module) in [(front, "draw"), (star, "shapes"), (front, "draw")] {
        three.desk.click(three.desk.at(place).center());
        assert_eq!(three.desk.project().module.as_deref(), Some(module));
    }
}

#[test]
fn the_add_menu_has_what_the_program_offers() {
    let mut three = three();
    let offer = |heading, name: &str| Offer { heading, name: name.into(), icon: Icon::Plus, colour: Color32::WHITE, tip: String::new() };
    three.desk.project().view.offers = vec![offer("Modules", "Rig"), offer("Draw", "New drawing")];
    three.desk.project().view.open_add();
    three.desk.steps(3);
    assert!(three.desk.has("Rig"));
    three.desk.press("New drawing");
    assert_eq!(three.desk.project().offered.iter().map(|offered| offered.offer).collect::<Vec<_>>(), [1]);
    assert!(!three.desk.has("Rig"), "the menu is closed");
}

#[test]
fn a_module_that_another_uses_is_not_deleted() {
    let mut three = three();
    let [front, _, _, star] = three.places;
    three.desk.project().join(star, front, "layer");
    let (grid, shapes, draw) = (three.grid, three.shapes, three.draw);
    three.desk.project().view.picked = [Thing::Group(grid, draw)].into();
    three.desk.steps(2);
    assert_eq!(three.desk.project().view.off("ungroup"), Some("This is the group of a module"));
    let mut delete = |group| {
        three.desk.project().view.picked = [Thing::Group(grid, group)].into();
        three.desk.project().view.run("delete");
        three.desk.steps(4);
        three.desk.project().boards[&grid].groups.contains_key(&group)
    };
    assert!(delete(shapes), "a picture of Draw has a layer from it");
    assert!(!delete(draw));
    assert!(!delete(shapes), "nothing uses it any more");
    three.desk.undo();
    three.desk.undo();
    assert_eq!(three.desk.project().boards.len(), 4);
    assert!(three.desk.joined(star, front));
}

#[test]
fn actions_work_by_their_names_and_say_why_when_they_cannot() {
    let mut three = three();
    let front = three.places[0];
    assert_eq!(three.desk.project().view.off("delete"), Some("Select something first"));
    assert_eq!(three.desk.project().view.off("full_screen"), Some("Click in a canvas first"));
    three.desk.project().view.run("select_all");
    three.desk.steps(3);
    assert!(three.places.iter().all(|place| three.desk.project().view.picked.contains(&Thing::Item(*place))));
    assert_eq!(three.desk.project().view.off("delete"), None);
    three.desk.project().view.go_into(Some(front));
    three.desk.steps(2);
    three.desk.project().view.run("full_screen");
    three.desk.steps(3);
    assert_eq!(three.desk.project().view.full_screen(), Some(front));
    three.desk.project().view.run("back");
    three.desk.steps(3);
    assert_eq!(three.desk.project().view.full_screen(), None);
}

#[test]
fn what_is_shown_first_is_all_of_the_project() {
    let three = three();
    let screen = egui::Rect::from_min_size(pos2(0.0, 0.0), SCREEN);
    assert!(three.places.iter().all(|place| screen.contains_rect(three.desk.at(*place))));
}

/// [`three`], with names for the drawings as files have them.
fn named() -> Three {
    let mut three = three();
    for (place, name) in [(three.places[0], "Hero"), (three.places[2], "Moss")] {
        drop(three.desk.project().change(|whole| whole.rename_document(place.document, name)));
    }
    three.desk.steps(3);
    three
}

#[test]
fn a_drawing_with_several_canvases_has_a_frame_that_moves_all_of_it() {
    let mut three = named();
    let [front, back, moss, _] = three.places;
    assert!(three.desk.has("Name of Hero") && three.desk.has("Name of Front") && three.desk.has("Name of Back"));
    assert!(three.desk.has("Name of Moss") && !three.desk.has("Name of Canvas"), "one with a single canvas has one name");
    let (stood, other, canvas) = (three.standing(front), three.standing(moss), three.canvas(front));
    let name = three.desk.place_of("Name of Hero");
    three.desk.drag(name, name + vec2(0.0, -30.0));
    let all = [front, back].map(Thing::Item);
    assert!(all.iter().all(|thing| three.desk.project().view.picked.contains(thing)));
    assert!(three.standing(front).at[1] < stood.at[1]);
    assert_eq!((three.standing(moss), three.canvas(front).at), (other, canvas.at), "nothing else moved");
    three.desk.undo();
    assert_eq!(three.standing(front), stood);
}

#[test]
fn a_double_click_on_the_name_of_a_drawing_renames_it_and_not_its_canvases() {
    let mut three = named();
    let front = three.places[0];
    let name = three.desk.place_of("Name of Hero");
    three.desk.double_click(name);
    three.desk.key(Modifiers::COMMAND, Key::A);
    three.desk.type_in("Knight");
    assert_eq!(three.desk.project().boards[&front.document].name, "Knight");
    assert_eq!(three.canvas(front).name, "Front");
    three.desk.undo();
    assert!(three.desk.has("Name of Hero"));
}

#[test]
fn the_group_goes_round_the_frame_of_a_drawing_and_a_closed_one_hides_it() {
    let mut three = named();
    let (grid, draw) = (three.grid, three.draw);
    three.desk.drag(three.desk.place_of("Name of Hero"), three.desk.place_of("Name of Hero") + vec2(0.0, -120.0));
    let (own, group) = (three.desk.place_of("Name of Hero"), three.desk.place_of("draw"));
    assert!(group.y < own.y && own.y - group.y < 60.0, "the group grew up to it: {group:?} {own:?}");
    three.desk.project().view.closed.insert((grid, draw));
    three.desk.steps(3);
    assert!(!three.desk.has("Name of Hero"));
}

#[test]
fn f2_renames_the_drawing_of_which_all_is_picked() {
    let mut three = named();
    let front = three.places[0];
    three.desk.click(three.desk.place_of("Name of Hero"));
    three.desk.project().view.run("rename");
    three.desk.steps(3);
    three.desk.key(Modifiers::COMMAND, Key::A);
    three.desk.type_in("Knight");
    assert_eq!(three.desk.project().boards[&front.document].name, "Knight");
    // With one more thing there is no telling what to rename.
    three.desk.click_with(PointerButton::Primary, three.desk.name(three.places[2]), Modifiers::SHIFT);
    assert!(three.desk.project().view.off("rename").is_some());
}
