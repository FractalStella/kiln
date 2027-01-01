//! The big canvas, worked with a pretended mouse on a pretended project.
mod module;

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Vec2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use kiln_nodes::board::{Board, Item, Place};
use kiln_nodes::id::Id;
use kiln_nodes::logic::REROUTE;
use kiln_nodes::wires::Wire;
use kiln_work::board::Thing;
use module::common::harness;
use module::project::{Line, Project, SIZE};
use std::collections::BTreeMap;

const SCREEN: Vec2 = vec2(1200.0, 800.0);

struct Desk<'a>(Harness<'a, Project>);

impl Desk<'_> {
    fn new(project: Project) -> Self {
        Desk(harness(SCREEN, project, |ui, project: &mut Project| project.show(ui)))
    }
    fn project(&mut self) -> &mut Project {
        self.0.state_mut()
    }
    fn at(&self, place: Place) -> Rect {
        self.0.state().view.place_of(place).expect("it is on the board")
    }
    /// The name above a canvas.
    fn name(&self, canvas: Place) -> Pos2 {
        self.at(canvas).left_top() + vec2(14.0, -12.0)
    }
    /// The title of a node.
    fn head(&self, node: Place) -> Pos2 {
        let at = self.at(node);
        at.center_top() + vec2(0.0, at.width() * 0.05)
    }
    fn steps(&mut self, count: usize) {
        self.0.run_steps(count);
    }
    fn button(&mut self, button: PointerButton, at: Pos2, pressed: bool, modifiers: Modifiers) {
        self.0.event(Event::PointerButton { pos: at, button, pressed, modifiers });
        self.steps(1);
    }
    fn move_to(&mut self, at: Pos2) {
        self.0.event(Event::PointerMoved(at));
        self.steps(2);
    }
    /// Presses, and goes on to each of these places.
    fn hold(&mut self, way: &[Pos2]) {
        self.move_to(way[0]);
        self.button(PointerButton::Primary, way[0], true, Modifiers::NONE);
        for at in &way[1..] {
            self.move_to(*at);
        }
    }
    fn let_go(&mut self, at: Pos2) {
        self.button(PointerButton::Primary, at, false, Modifiers::NONE);
        self.steps(3);
    }
    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.hold(&[from, from + (to - from) * 0.5, to]);
        self.let_go(to);
    }
    fn click_with(&mut self, button: PointerButton, at: Pos2, modifiers: Modifiers) {
        // Long enough after the last one not to be a double click.
        self.steps(12);
        self.move_to(at);
        self.0.event(Event::ModifiersChanged(modifiers));
        self.button(button, at, true, modifiers);
        self.button(button, at, false, modifiers);
        self.0.event(Event::ModifiersChanged(Modifiers::NONE));
        self.steps(3);
    }
    fn click(&mut self, at: Pos2) {
        self.click_with(PointerButton::Primary, at, Modifiers::NONE);
    }
    fn double_click(&mut self, at: Pos2) {
        self.steps(12);
        self.move_to(at);
        for pressed in [true, false, true, false] {
            self.button(PointerButton::Primary, at, pressed, Modifiers::NONE);
        }
        self.steps(3);
    }
    fn key(&mut self, modifiers: Modifiers, key: Key) {
        self.0.key_press_modifiers(modifiers, key);
        self.steps(3);
    }
    fn type_in(&mut self, words: &str) {
        self.0.event(Event::Text(words.into()));
        self.steps(2);
        self.key(Modifiers::NONE, Key::Enter);
    }
    fn press(&mut self, name: &str) {
        let at = self.0.get_all_by_label(name).next().expect(name).rect().center();
        self.click(at);
    }
    fn has(&self, name: &str) -> bool {
        self.0.query_all_by_label(name).next().is_some()
    }
    fn wires(&mut self) -> Vec<Wire> {
        self.project().change(|whole| whole.wires())
    }
    fn joined(&mut self, from: Place, to: Place) -> bool {
        self.wires().iter().any(|wire| wire.from.place == from && wire.to.place == to)
    }
    fn board(&self) -> &Board {
        let project = self.0.state();
        &project.boards[&project.pictures]
    }
    fn undo(&mut self) {
        let done = self.project().done();
        self.project().go_to(done - 1);
        self.steps(3);
    }
}

/// All that undo has to bring back.
fn seen(project: &Project) -> String {
    let boards = project.boards.values().map(|board| (&board.canvases, &board.nodes, &board.comments, &board.groups));
    let papers: BTreeMap<_, _> = project.papers.iter().map(|(place, paper)| (place, (&paper.drawn, &paper.layers))).collect();
    format!("{:?} {papers:?}", boards.collect::<Vec<_>>())
}

fn slope() -> Vec<Vec<Pos2>> {
    vec![vec![pos2(10.0, 10.0), pos2(300.0, 180.0)]]
}

/// Two canvases and a node, none joined.
fn three() -> (Desk<'static>, [Place; 3]) {
    let mut project = Project::empty();
    let places = [project.picture("Forest", [0, 0], slope()), project.picture("Lake", [700, 0], slope()), project.node("fade", [400, 300])];
    (Desk::new(project), places)
}

fn right(at: Rect) -> Pos2 {
    at.right_center()
}

#[test]
fn a_click_on_a_canvas_goes_in_and_its_tool_works_at_once() {
    let (mut desk, [forest, lake, _]) = three();
    let at = desk.at(forest).center();
    desk.drag(at, at + vec2(40.0, 10.0));
    assert_eq!((desk.project().view.open(), desk.project().view.works_in()), (Some(forest), Some(forest)));
    let drawn: &[Line] = &desk.project().papers[&forest].drawn.0;
    assert_eq!(drawn.len(), 2, "the first press draws already");
    assert!((drawn[1].points[0] - (SIZE * 0.5).to_pos2()).length() < 2.0, "where the pointer was: {:?}", drawn[1].points[0]);
    desk.click(desk.at(lake).center());
    assert_eq!(desk.project().view.open(), Some(lake));
    assert_eq!(desk.project().steps.past().done(), 0, "nothing changed on the board");
}

#[test]
fn undo_is_about_the_drawing_or_the_board() {
    let (mut desk, [forest, _, fade]) = three();
    let before = seen(desk.project());
    let at = desk.at(forest).center();
    desk.drag(at, at + vec2(40.0, 10.0));
    let head = desk.head(fade);
    desk.drag(head, head + vec2(30.0, 20.0));
    assert_eq!(desk.project().view.works_in(), None, "the node was used last");
    desk.undo();
    assert_eq!(desk.project().papers[&forest].drawn.0.len(), 2, "the drawing stays");
    desk.click_with(PointerButton::Secondary, desk.at(forest).center(), Modifiers::NONE);
    assert_eq!(desk.project().view.works_in(), Some(forest));
    desk.undo();
    assert_eq!(seen(desk.project()), before);
}

#[test]
fn a_name_and_a_title_move_all_that_is_picked_as_one_step() {
    let (mut desk, [forest, lake, fade]) = three();
    let before = seen(desk.project());
    desk.click(desk.name(forest));
    desk.click_with(PointerButton::Primary, desk.head(fade), Modifiers::SHIFT);
    assert_eq!(desk.project().view.picked, [Thing::Item(forest), Thing::Item(fade)].into());
    let was = [forest, lake, fade].map(|place| desk.at(place));
    let by = vec2(60.0, 90.0);
    let name = desk.name(forest);
    desk.drag(name, name + by);
    let now = [forest, lake, fade].map(|place| desk.at(place));
    for (n, by) in [by, Vec2::ZERO, by].into_iter().enumerate() {
        assert!((now[n].min - was[n].min - by).length() < 2.0, "{n}: {:?} became {:?}", was[n], now[n]);
    }
    assert_eq!(desk.project().steps.past().done(), 1);
    desk.undo();
    assert_eq!(seen(desk.project()), before);
}

#[test]
fn escape_puts_back_what_is_dragged() {
    let (mut desk, [forest, ..]) = three();
    let (before, name) = (seen(desk.project()), desk.name(forest));
    desk.hold(&[name, name + vec2(50.0, 50.0)]);
    desk.key(Modifiers::NONE, Key::Escape);
    desk.let_go(name + vec2(50.0, 50.0));
    assert_eq!(seen(desk.project()), before);
    assert_eq!(desk.project().steps.past().done(), 0);
}

#[test]
fn a_box_picks_nodes_that_it_touches_and_canvases_that_are_all_in_it() {
    let (mut desk, [forest, lake, fade]) = three();
    let all = [forest, lake, fade].map(|place| desk.at(place)).into_iter().reduce(Rect::union).unwrap().expand(20.0);
    // Over the node, and the lower half of the first canvas.
    desk.drag(pos2(all.left(), desk.at(forest).center().y), desk.at(fade).center());
    assert_eq!(desk.project().view.picked, [Thing::Item(fade)].into());
    desk.drag(all.min, all.max);
    assert_eq!(desk.project().view.picked.len(), 3);
    desk.click(all.left_bottom());
    assert!(desk.project().view.picked.is_empty());
}

#[test]
fn space_and_the_middle_button_move_the_view_and_nothing_else() {
    let (mut desk, [forest, ..]) = three();
    let (before, was) = (seen(desk.project()), desk.at(forest));
    let (from, by) = (was.center(), vec2(40.0, 30.0));
    desk.move_to(from);
    desk.button(PointerButton::Middle, from, true, Modifiers::NONE);
    desk.move_to(from + by);
    desk.button(PointerButton::Middle, from + by, false, Modifiers::NONE);
    assert!((desk.at(forest).min - was.min - by).length() < 2.0);
    desk.0.key_down(Key::Space);
    desk.steps(2);
    desk.drag(from + by, from);
    desk.0.key_up(Key::Space);
    desk.steps(2);
    assert!((desk.at(forest).min - was.min).length() < 2.0);
    assert_eq!(seen(desk.project()), before, "nothing was drawn or moved");
}

#[test]
fn ctrl_g_makes_a_group_and_asks_its_name() {
    let (mut desk, [forest, _, fade]) = three();
    desk.click(desk.name(forest));
    desk.click_with(PointerButton::Primary, desk.head(fade), Modifiers::SHIFT);
    desk.key(Modifiers::COMMAND, Key::G);
    desk.type_in("Studies");
    let groups: Vec<_> = desk.board().groups.iter().collect();
    assert_eq!((groups.len(), groups[0].1.name.as_str()), (1, "Studies"));
    let id = *groups[0].0;
    assert_eq!(desk.board().all_in(id).len(), 2);
    desk.key(Modifiers::COMMAND | Modifiers::SHIFT, Key::G);
    assert!(desk.board().groups.is_empty());
    assert_eq!(desk.project().view.picked.len(), 2, "what was in it is picked");
}

/// A group round the first canvas and the node, closed or not.
fn grouped(closed: bool) -> (Desk<'static>, [Place; 3], Id) {
    let mut project = Project::empty();
    let places = [project.picture("Forest", [0, 0], slope()), project.picture("Lake", [700, 0], slope()), project.node("fade", [0, 300])];
    let document = project.pictures;
    let items = [places[0].item, places[2].item];
    let (id, _) = project
        .change(|whole| whole.group(document, &items, &[], kiln_nodes::board::Group { name: "Studies".into(), ..Default::default() }))
        .expect("both are of one document");
    if closed {
        project.view.closed.insert((document, id));
    }
    (Desk::new(project), places, id)
}

#[test]
fn what_is_dropped_on_a_group_goes_in_and_what_is_dragged_out_leaves() {
    let (mut desk, [forest, lake, _], id) = grouped(false);
    let name = desk.name(lake);
    desk.drag(name, desk.at(forest).right_bottom() + vec2(0.0, 10.0));
    assert_eq!(desk.board().group_of(lake.item), Some(id));
    let name = desk.name(lake);
    desk.drag(name, name + vec2(450.0, 0.0));
    assert_eq!(desk.board().group_of(lake.item), None);
}

#[test]
fn a_closed_group_opens_by_a_double_click_and_what_is_dropped_on_it_goes_in() {
    let (mut desk, [forest, lake, fade], id) = grouped(true);
    assert_eq!(desk.at(forest), desk.at(fade), "both are where the box is");
    let name = desk.name(lake);
    desk.drag(name, desk.at(forest).center());
    assert_eq!(desk.board().group_of(lake.item), Some(id));
    assert_eq!(desk.board().all_in(id).len(), 3);
    let at = desk.at(forest);
    desk.double_click(at.center_top() + vec2(20.0, 8.0));
    assert!(desk.project().view.closed.is_empty());
    assert!(!desk.at(forest).intersects(desk.at(lake)), "it went beside what was there");
}

#[test]
fn a_wire_joins_what_it_is_let_go_on() {
    let (mut desk, [forest, lake, fade]) = three();
    desk.drag(right(desk.at(forest)), desk.at(fade).center());
    assert!(desk.joined(forest, fade));
    desk.drag(right(desk.at(forest)), desk.at(lake).center());
    assert!(desk.joined(forest, lake));
    assert_eq!(desk.project().steps.past().done(), 2);
    desk.undo();
    assert!(!desk.joined(forest, lake));
}

#[test]
fn a_wire_that_would_feed_itself_says_why_and_changes_nothing() {
    let (mut desk, [forest, lake, _]) = three();
    desk.drag(right(desk.at(forest)), desk.at(lake).center());
    let before = seen(desk.project());
    desk.drag(right(desk.at(lake)), desk.at(forest).center());
    assert_eq!(seen(desk.project()), before);
    assert!(desk.has("This would feed itself: cut a wire of the loop first"));
}

#[test]
fn a_shape_takes_no_picture() {
    let mut project = Project::empty();
    let forest = project.picture("Forest", [0, 0], slope());
    let star = project.shape("Star", [500, 0], slope());
    let mut desk = Desk::new(project);
    desk.drag(right(desk.at(forest)), desk.at(star).center());
    assert!(!desk.joined(forest, star) && desk.has("No picture goes in here"));
    desk.drag(right(desk.at(star)), desk.at(forest).center());
    assert!(desk.joined(star, forest), "a picture can be made of a shape");
}

#[test]
fn a_wire_taken_off_its_dot_is_cut_or_moved() {
    let (mut desk, [forest, lake, fade]) = three();
    desk.project().join(forest, fade, "picture");
    desk.steps(3);
    let dot = |desk: &Desk| {
        let at = desk.0.get_by_label("Picture into Fade").rect();
        at.center()
    };
    desk.drag(dot(&desk), desk.at(lake).center());
    assert!(desk.joined(forest, lake) && !desk.joined(forest, fade), "it went to the other");
    desk.undo();
    assert!(desk.joined(forest, fade));
    desk.drag(dot(&desk), desk.at(fade).center_bottom() + vec2(0.0, 60.0));
    assert!(desk.wires().is_empty());
}

#[test]
fn a_wire_let_go_on_nothing_opens_the_menu_and_joins_what_is_added() {
    let (mut desk, [forest, ..]) = three();
    let at = desk.at(forest).center_bottom() + vec2(0.0, 120.0);
    desk.drag(right(desk.at(forest)), at);
    assert!(desk.has("Flip") && !desk.has("Comment"), "only what takes a picture");
    desk.press("Flip");
    let (id, node) = desk.board().nodes.iter().find(|(_, node)| node.kind == "flip").map(|(id, node)| (*id, node.clone())).unwrap();
    assert!(node.takes.contains_key("picture"));
    assert_eq!(desk.project().view.picked, [Thing::Item(Place::node(forest.document, id))].into());
    assert_eq!(desk.project().steps.past().done(), 1, "adding and joining are one step");
}

#[test]
fn the_view_goes_along_with_a_wire_at_the_edge_faster_near_it() {
    let went = |far: f32| {
        let (mut desk, [forest, ..]) = three();
        let was = desk.at(forest).left();
        desk.hold(&[right(desk.at(forest)), pos2(SCREEN.x - 200.0, 600.0)]);
        assert!((desk.at(forest).left() - was).abs() < 1.0, "not in the middle");
        desk.move_to(pos2(SCREEN.x - far, 600.0));
        desk.steps(10);
        was - desk.at(forest).left()
    };
    let (slow, fast) = (went(35.0), went(5.0));
    assert!(slow > 1.0 && fast > 2.0 * slow, "{slow} and {fast}");
}

#[test]
fn a_node_dropped_on_a_wire_goes_in_it() {
    let (mut desk, [forest, lake, fade]) = three();
    desk.project().join(forest, lake, "layer");
    desk.steps(3);
    let middle = right(desk.at(forest)) + (desk.at(lake).left_center() - right(desk.at(forest))) * 0.5;
    let head = desk.head(fade);
    desk.drag(head, middle + (head - desk.at(fade).center()));
    assert!(desk.joined(forest, fade) && desk.joined(fade, lake) && !desk.joined(forest, lake));
    desk.undo();
    assert!(desk.joined(forest, lake), "one step");
}

#[test]
fn a_double_click_on_a_wire_puts_a_reroute_in_it() {
    let (mut desk, [forest, lake, _]) = three();
    desk.project().join(forest, lake, "layer");
    desk.steps(3);
    let (a, b) = (right(desk.at(forest)), desk.at(lake).left_center());
    desk.double_click(a + (b - a) * 0.5);
    assert_eq!(desk.board().nodes.values().filter(|node| node.kind == REROUTE).count(), 1);
    assert!(!desk.joined(forest, lake) && desk.wires().len() == 2);
}

#[test]
fn a_canvas_in_use_is_not_deleted_and_its_user_is_shown() {
    let (mut desk, [forest, lake, _]) = three();
    desk.project().join(forest, lake, "layer");
    desk.steps(3);
    desk.click(desk.name(forest));
    desk.key(Modifiers::NONE, Key::Delete);
    assert!(desk.board().has(forest.item));
    assert!(desk.has("Used by Lake: cut the wire there first"));
    desk.press("Go there");
    assert_eq!(desk.project().view.picked, [Thing::Item(lake)].into());
    desk.key(Modifiers::NONE, Key::Delete);
    assert!(!desk.board().has(lake.item), "nothing uses this one");
    desk.undo();
    assert!(desk.joined(forest, lake), "it comes back with its wire");
}

#[test]
fn full_screen_comes_back_to_the_same_place() {
    let (mut desk, [forest, ..]) = three();
    desk.click(desk.at(forest).center());
    let was = desk.at(forest);
    desk.press("Full screen");
    assert_eq!(desk.project().view.full_screen(), Some(forest));
    assert_eq!(desk.project().asked, [forest], "only this one is drawn");
    let zoom = desk.project().view.canvas().zoom();
    assert!(zoom > 2.0, "it fills the room: {zoom}");
    desk.project().view.canvas().zoom_to(5.0);
    desk.press("Back to the board");
    assert_eq!(desk.project().view.full_screen(), None);
    assert!((desk.at(forest).min - was.min).length() < 1.0 && (desk.at(forest).width() - was.width()).abs() < 1.0);
}

#[test]
fn in_focus_nothing_else_feels_the_pointer_until_the_button_is_pressed() {
    let (mut desk, [forest, lake, fade]) = three();
    desk.click(desk.at(forest).center());
    desk.press("Focus");
    let before = seen(desk.project());
    let (other, head) = (desk.at(lake).center(), desk.head(fade));
    desk.click(other);
    desk.drag(head, head + vec2(40.0, 40.0));
    desk.click_with(PointerButton::Secondary, head, Modifiers::NONE);
    desk.drag(desk.name(forest), desk.name(forest) + vec2(40.0, 40.0));
    desk.key(Modifiers::NONE, Key::Delete);
    assert_eq!(seen(desk.project()), before);
    assert_eq!((desk.project().view.open(), desk.project().view.focus()), (Some(forest), Some(forest)));
    let at = desk.at(forest).center();
    desk.drag(at, at + vec2(20.0, 20.0));
    assert_ne!(seen(desk.project()), before, "its own tool works");
    let width = desk.at(forest).width();
    desk.0.event(Event::Zoom(1.5));
    desk.steps(3);
    assert!(desk.at(forest).width() > 1.3 * width, "it still zooms");
    desk.press("Focus");
    assert_eq!(desk.project().view.focus(), None);
}

#[test]
fn a_key_leaves_focus_and_full_screen_also_when_the_canvas_is_far_away() {
    let (mut desk, [forest, ..]) = three();
    desk.project().view.focus_on(Some(forest));
    desk.project().view.canvas().go_to(pos2(5000.0, 5000.0));
    desk.steps(3);
    let screen = Rect::from_min_size(Pos2::ZERO, SCREEN);
    assert!(!desk.at(forest).intersects(screen));
    assert!(screen.contains_rect(desk.0.get_by_label("Focus").rect()), "the button stays in sight");
    desk.key(Modifiers::SHIFT, Key::Escape);
    assert_eq!(desk.project().view.focus(), None);
    desk.project().view.show_full_screen(Some(forest));
    desk.steps(2);
    desk.key(Modifiers::SHIFT, Key::Escape);
    assert_eq!(desk.project().view.full_screen(), None);
}

/// A slider of a node does not count as work in the canvas that was drawn in before.
#[test]
fn undo_is_about_the_board_after_a_setting() {
    let mut project = Project::empty();
    let (forest, fade) = (project.picture("Forest", [0, 0], slope()), project.node("fade", [400, 0]));
    let mut desk = Desk::new(project);
    let at = desk.at(forest).center();
    desk.drag(at, at + vec2(40.0, 10.0));
    let slider = desk.0.get_by_role(Role::Slider).rect();
    desk.drag(slider.center(), slider.right_center() - vec2(4.0, 0.0));
    assert_eq!(desk.project().view.works_in(), None);
    desk.undo();
    assert!(desk.board().nodes[&fade.item.id()].settings.is_empty());
    assert_eq!(desk.project().papers[&forest].drawn.0.len(), 2);
}

#[test]
fn the_only_thing_in_a_group_can_leave_it() {
    let (mut desk, [forest, _, fade], id) = grouped(false);
    let document = forest.document;
    drop(desk.project().change(|whole| whole.put_in(document, &[fade.item], &[], None)).unwrap());
    desk.steps(3);
    let name = desk.name(forest);
    desk.drag(name, name + vec2(450.0, 100.0));
    assert_eq!(desk.board().group_of(forest.item), None);
    assert!(!desk.board().all_in(id).contains(&forest.item));
}

#[test]
fn an_empty_board_offers_to_add_something() {
    let mut desk = Desk::new(Project::empty());
    desk.press("Add");
    assert!(desk.has("Comment") && desk.has("Flip"));
}

/// Dragging a slider is one step, and undo in the middle of it takes back only that.
#[test]
fn a_setting_changes_in_one_step() {
    let (mut desk, [.., fade]) = three();
    let id = fade.item.id();
    desk.project().view.picked = [Thing::Item(fade)].into();
    desk.project().view.show_picked();
    desk.steps(4);
    let slider = desk.0.get_by_role(Role::Slider).rect();
    desk.hold(&[slider.left_center() + vec2(5.0, 0.0), slider.center(), slider.right_center() - vec2(8.0, 0.0)]);
    assert_eq!(desk.project().view.unkept(), Some("Change strength"));
    desk.let_go(slider.right_center() - vec2(8.0, 0.0));
    assert!(desk.board().nodes[&id].settings["strength"].as_f64().unwrap() > 80.0);
    assert_eq!(desk.project().steps.past().done(), 1);
    desk.undo();
    assert!(desk.board().nodes[&id].settings.is_empty());
}

#[test]
fn a_comment_is_added_once_something_is_typed() {
    let (mut desk, [forest, ..]) = three();
    let at = desk.at(forest).center_bottom() + vec2(0.0, 150.0);
    for words in ["", "For the fair"] {
        desk.click_with(PointerButton::Secondary, at, Modifiers::NONE);
        desk.press("Comment");
        desk.0.event(Event::Text(words.into()));
        desk.steps(2);
        desk.click(pos2(10.0, 10.0));
    }
    let comments: Vec<_> = desk.board().comments.values().map(|comment| comment.text.clone()).collect();
    assert_eq!(comments, ["For the fair"]);
}

#[test]
fn nodes_are_copied_and_templates_put_down_again() {
    let (mut desk, _, id) = grouped(false);
    let document = desk.project().pictures;
    desk.project().view.picked = [Thing::Group(document, id)].into();
    desk.steps(1);
    desk.move_to(pos2(SCREEN.x - 20.0, SCREEN.y - 200.0));
    desk.key(Modifiers::COMMAND, Key::D);
    assert_eq!((desk.board().nodes.len(), desk.board().canvases.len()), (2, 2), "a canvas is copied by its module");
    let template = desk.project().change(|whole| whole.template(document, id)).unwrap();
    desk.project().view.templates.push((Default::default(), template));
    desk.key(Modifiers::SHIFT, Key::A);
    // The groups on the board have the same name: the row of the menu is the last one drawn.
    let row = desk.0.get_all_by_label("Studies").last().unwrap().rect().center();
    desk.click(row);
    assert_eq!((desk.board().nodes.len(), desk.board().groups.len()), (3, 2));
}

/// A large project: only what is in sight is drawn.
#[test]
fn what_is_out_of_sight_is_not_drawn() {
    let mut project = Project::empty();
    project.fill(500);
    let mut desk = Desk::new(project);
    assert!(desk.project().asked.len() > 490, "all are in sight at first");
    let first = *desk.project().papers.keys().next().unwrap();
    desk.project().view.picked = [Thing::Item(first)].into();
    desk.project().view.show_picked();
    desk.steps(3);
    let screen = Rect::from_min_size(Pos2::ZERO, SCREEN);
    let drawn = desk.project().asked.clone();
    assert!(!drawn.is_empty() && drawn.len() < 20, "{} drawn", drawn.len());
    assert!(drawn.iter().all(|place| desk.at(*place).expand(30.0).intersects(screen)));
}

#[test]
fn everything_has_a_name() {
    let desk = Desk::new(Project::start());
    let works = [Role::Button, Role::Slider, Role::CheckBox, Role::ComboBox, Role::ColorWell, Role::TextInput];
    let nodes: Vec<_> = desk.0.root().children_recursive().filter(|node| works.contains(&node.accesskit_node().role())).collect();
    assert!(nodes.len() > 25, "{} controls", nodes.len());
    let nameless = nodes.iter().filter(|node| node.accesskit_node().label().is_none_or(|name| name.trim().is_empty()));
    assert_eq!(nameless.map(|node| format!("{:?}", node.rect())).collect::<Vec<_>>(), [""; 0]);
}

#[test]
fn what_is_gone_is_let_go_of() {
    let (mut desk, [forest, ..]) = three();
    desk.click(desk.at(forest).center());
    desk.press("Full screen");
    drop(desk.project().change(|whole| whole.remove(&[forest])).unwrap());
    desk.steps(3);
    let view = &desk.project().view;
    assert_eq!((view.open(), view.full_screen(), view.focus()), (None, None, None));
    assert!(!desk.board().has(Item::Canvas(forest.item.id())));
}
