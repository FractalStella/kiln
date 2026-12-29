//! Tests of the canvas of nodes: a pretended graph, worked on with a mouse, a touchpad and keys.
mod module;

use egui::{Color32, Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use kiln_work::nodes::wire::{path, round};
use kiln_work::nodes::{Graph, Group, Layout, Link};
use module::common::seen::{fills, flat, texts};
use module::graph::{Desk, Nodes};
use module::*;

/// Three nodes in a row, the first two connected.
fn row(flow: bool) -> Desk {
    Desk::new(Nodes::new(&[(0.0, 0.0), (300.0, 0.0), (600.0, 0.0)], &[(1, 2)], flow))
}

fn near(a: Pos2, b: Pos2) -> bool {
    a.distance(b) < 0.1
}

/// A place on a card where nothing else is.
fn on(desk: &Desk, id: u32) -> Pos2 {
    desk.nodes.rect(id).min + vec2(100.0, 14.0)
}

#[test]
fn a_small_graph_opens_in_the_middle_and_a_large_one_at_its_first_card_both_at_full_size() {
    let desk = row(false);
    assert_eq!(desk.canvas.canvas.zoom(), 1.0);
    assert!(near(desk.on_screen(pos2(400.0, 40.0)), pos2(500.0, 350.0)));

    let places: Vec<(f32, f32)> = (0..100).map(|n| ((n / 10) as f32 * 400.0, (n % 10) as f32 * 300.0)).collect();
    let mut desk = Desk::new(Nodes::new(&places, &[], false));
    assert_eq!(desk.canvas.canvas.zoom(), 1.0);
    assert!(near(desk.on_screen(Pos2::ZERO), pos2(24.0, 24.0)));
    let (cards, _) = desk.canvas.drawn();
    assert!(cards < 20, "only what is in view is drawn: {cards}");
    // Read from the sixth card of the first column.
    let first = desk.nodes.rect(6);
    desk.canvas.reopen(Some(first));
    desk.rest();
    assert!(near(desk.on_screen(first.left_center()), pos2(24.0, 350.0)));
    // Fit shows it all, and only that zooms out.
    desk.canvas.canvas.fit();
    desk.rest();
    assert!(desk.canvas.canvas.zoom() < 0.4);
    assert_eq!(desk.canvas.drawn().0, 100);
}

#[test]
fn over_a_card_the_wheel_zooms_and_two_fingers_slide_too() {
    let mut desk = row(false);
    let at = on(&desk, 2);
    let screen = desk.on_screen(at);
    desk.frame(moved(screen));
    desk.frame(wheel(-1.0));
    desk.rest();
    let zoom = desk.canvas.canvas.zoom();
    assert!(zoom < 0.95 && near(desk.on_screen(at), screen), "{zoom}");
    desk.frame(fingers(vec2(30.0, 20.0)));
    desk.rest();
    assert!(near(desk.on_screen(at), screen + vec2(30.0, 20.0)) && desk.canvas.canvas.zoom() == zoom);
    desk.frame(pinch(0.9));
    assert!(desk.canvas.canvas.zoom() < zoom);
}

#[test]
fn space_and_the_middle_button_move_the_view_and_never_a_card() {
    for (space, which) in [(true, PointerButton::Primary), (false, PointerButton::Middle)] {
        // On a card, on a button in a card, on a socket and on the empty canvas.
        for place in [pos2(350.0, 14.0), pos2(400.0, 58.0), pos2(500.0, 40.0), pos2(550.0, 200.0)] {
            let mut desk = row(false);
            let nodes = desk.nodes.clone();
            let before = desk.on_screen(Pos2::ZERO);
            if space {
                desk.frame(moved(desk.on_screen(place)));
                desk.frame(key(Key::Space, true));
                desk.frame(vec![]);
            }
            desk.drag_with(which, place, place + vec2(60.0, 40.0));
            desk.frame(key(Key::Space, false));
            assert!(near(desk.on_screen(Pos2::ZERO), before + vec2(60.0, 40.0)), "{space} {place:?}");
            assert_eq!(desk.nodes, nodes, "{space} {place:?}");
            assert!(desk.steps.is_empty());
        }
    }
}

#[test]
fn a_drag_on_the_empty_canvas_moves_the_view() {
    let mut desk = row(false);
    let before = desk.on_screen(Pos2::ZERO);
    desk.drag(pos2(250.0, 200.0), pos2(290.0, 150.0));
    let went = desk.on_screen(Pos2::ZERO) - before;
    assert!((went - vec2(40.0, -50.0)).length() < 8.0, "{went:?}");
}

#[test]
fn a_whole_drag_of_a_card_is_one_step_that_ends_when_it_is_let_go() {
    let mut desk = row(false);
    let (from, to) = (on(&desk, 3), on(&desk, 3) + vec2(50.0, 120.0));
    let [a, b] = [from, to].map(|p| desk.on_screen(p));
    desk.frame(moved(a));
    desk.frame(left(a, true));
    let done = desk.frame(moved(b));
    assert!(done.changed && done.finished.is_none());
    desk.frame(vec![]);
    desk.frame(left(b, false));
    desk.rest();
    assert!(near(desk.nodes.at(3), pos2(650.0, 120.0)), "{:?}", desk.nodes.at(3));
    assert_eq!(desk.steps, ["Move node"]);
    assert_eq!(desk.canvas.picked, [3].into());
}

#[test]
fn a_drag_is_as_far_in_the_graph_when_it_is_zoomed_out() {
    let mut desk = row(false);
    desk.canvas.canvas.zoom_to(0.5);
    desk.rest();
    desk.drag(on(&desk, 3), on(&desk, 3) + vec2(200.0, 100.0));
    assert!(near(desk.nodes.at(3), pos2(800.0, 100.0)), "{:?}", desk.nodes.at(3));
}

#[test]
fn clicks_select_one_and_shift_or_ctrl_adds() {
    let mut desk = row(false);
    desk.click(on(&desk, 1));
    desk.click(on(&desk, 2));
    assert_eq!(desk.canvas.picked, [2].into());
    for modifiers in [Modifiers::SHIFT, Modifiers::COMMAND] {
        desk.holding(modifiers, |d| d.click(on(d, 3)));
        assert_eq!(desk.canvas.picked, [2, 3].into());
        desk.holding(modifiers, |d| d.click(on(d, 3)));
        assert_eq!(desk.canvas.picked, [2].into());
    }
    desk.holding(Modifiers::SHIFT, |d| d.click(on(d, 1)));
    desk.drag(on(&desk, 1), on(&desk, 1) + vec2(0.0, 100.0));
    assert!(near(desk.nodes.at(1), pos2(0.0, 100.0)) && near(desk.nodes.at(2), pos2(300.0, 100.0)), "both move");
    assert_eq!(desk.nodes.at(3), pos2(600.0, 0.0));
    desk.click(pos2(400.0, 300.0));
    assert!(desk.canvas.picked.is_empty(), "a click beside them selects nothing");
    desk.frame(vec![]);
    desk.holding(Modifiers::COMMAND, |d| d.key(Key::A));
    assert_eq!(desk.canvas.picked.len(), 3);
}

#[test]
fn a_box_with_shift_selects_what_it_touches() {
    let mut desk = row(false);
    let before = desk.on_screen(Pos2::ZERO);
    desk.holding(Modifiers::SHIFT, |d| d.drag(pos2(280.0, 150.0), pos2(650.0, 60.0)));
    assert_eq!(desk.canvas.picked, [2, 3].into());
    assert_eq!(desk.on_screen(Pos2::ZERO), before, "the view stays");
}

#[test]
fn a_wire_goes_from_an_output_to_an_input() {
    for flow in [false, true] {
        let mut desk = row(flow);
        desk.drag(desk.nodes.output(2), desk.nodes.input(3));
        assert_eq!((&desk.nodes.links, &desk.steps), (&vec![(1, 2), (2, 3)], &vec!["Connect nodes"]));
        desk.drag(desk.nodes.output(3), desk.nodes.input(3));
        assert_eq!(desk.refused.as_deref(), Some("A node cannot lead to itself"));
        // Let go on nothing.
        let links = desk.nodes.links.clone();
        desk.drag(desk.nodes.output(3), pos2(900.0, 200.0));
        desk.key(Key::Escape);
        assert_eq!((desk.nodes.links.len(), desk.nodes.list.len()), (links.len(), 3));
    }
}

#[test]
fn esc_drops_a_wire_on_the_way() {
    let mut desk = row(false);
    let [a, b] = [desk.nodes.output(2), desk.nodes.input(3)].map(|p| desk.on_screen(p));
    desk.frame(moved(a));
    desk.frame(left(a, true));
    desk.frame(moved(b));
    desk.frame(key(Key::Escape, true));
    desk.frame(left(b, false));
    assert_eq!(desk.nodes.links, [(1, 2)]);
}

#[test]
fn a_click_on_an_input_unplugs_and_a_drag_takes_the_wire_along() {
    let mut desk = row(false);
    desk.click(desk.nodes.input(2));
    assert!(desk.nodes.links.is_empty() && desk.steps == ["Unplug"]);
    let mut desk = row(false);
    desk.drag(desk.nodes.input(2), desk.nodes.input(3));
    assert_eq!((&desk.nodes.links[..], &desk.steps[..]), (&[(1, 3)][..], &["Connect nodes"][..]), "one step");
}

#[test]
fn in_a_flow_a_right_click_unplugs_and_the_whole_card_takes_a_wire() {
    let mut desk = row(true);
    desk.press(PointerButton::Secondary, desk.nodes.input(2));
    assert!(desk.nodes.links.is_empty());
    desk.drag(desk.nodes.output(1), on(&desk, 3));
    assert_eq!(desk.nodes.links, [(1, 3)]);
    desk.press(PointerButton::Secondary, desk.nodes.output(1));
    assert!(desk.nodes.links.is_empty());
    assert_eq!(desk.steps, ["Unplug", "Connect nodes", "Unplug"]);
}

#[test]
fn a_wire_dropped_on_nothing_asks_for_the_next_node() {
    let mut desk = row(true);
    desk.drag(desk.nodes.output(3), pos2(780.0, 250.0));
    desk.frame(vec![]);
    let (_, out) = desk.output(vec![]);
    let words: Vec<String> = texts(&flat(&out)).into_iter().map(|t| t.0).collect();
    assert!(["Add a node", "Numbers", "Divide", "Pictures", "Blur"].iter().all(|w| words.iter().any(|t| t == w)), "{words:?}");
    desk.frame(vec![Event::Text("bl".into())]);
    desk.key(Key::Enter);
    desk.rest();
    assert_eq!((desk.nodes.list.len(), desk.nodes.list[3].kind), (4, 2));
    assert!(near(desk.nodes.at(4), pos2(780.0, 236.0)), "where the wire was dropped: {:?}", desk.nodes.at(4));
    assert_eq!((desk.nodes.links.last(), &desk.canvas.picked), (Some(&(3, 4)), &[4].into()));
    assert_eq!(desk.steps, ["Add node"]);
}

#[test]
fn a_digit_picks_from_the_add_card() {
    let mut desk = row(true);
    desk.press(PointerButton::Secondary, pos2(450.0, 250.0));
    desk.rest();
    desk.frame(vec![Event::Text("2".into())]);
    assert_eq!((desk.nodes.list.len(), desk.nodes.list[3].kind), (4, 1));
    // A graph of values has no such keys: the digit is a search.
    let mut desk = row(false);
    desk.press(PointerButton::Secondary, pos2(450.0, 250.0));
    desk.rest();
    desk.frame(vec![Event::Text("2".into())]);
    assert_eq!(desk.nodes.list.len(), 3);
    desk.key(Key::Escape);
    let (_, out) = desk.output(vec![]);
    assert!(!texts(&flat(&out)).iter().any(|t| t.0 == "Add a node"));
}

#[test]
fn a_module_adds_nodes_from_outside() {
    let mut desk = row(false);
    desk.canvas.add_kind(1, None, Some((3, 0)));
    desk.frame(vec![]);
    desk.canvas.add_kind(1, None, None);
    desk.rest();
    assert_eq!((desk.nodes.list.len(), desk.nodes.links.last()), (5, Some(&(3, 4))));
    assert!(desk.nodes.at(4) != desk.nodes.at(5), "they do not hide each other");
    desk.canvas.add_kind(0, Some(pos2(5000.0, 0.0)), None);
    desk.rest();
    let screen = Rect::from_min_size(Pos2::ZERO, desk.screen.size);
    assert!(screen.contains(desk.on_screen(pos2(5100.0, 40.0))), "it is shown");
}

#[test]
fn delete_leaves_the_card_that_has_to_stay() {
    let mut desk = row(false);
    desk.nodes.layout.groups = vec![Group { name: "Two".into(), members: vec![2] }];
    desk.nodes.layout.bends.insert("1.0>2.0".into(), vec![[250.0, 90.0]]);
    desk.holding(Modifiers::COMMAND, |d| {
        let at = d.on_screen(pos2(400.0, 300.0));
        d.frame(moved(at));
        d.key(Key::A);
    });
    desk.key(Key::Delete);
    assert_eq!((desk.nodes.ids(), &desk.nodes.layout), (vec![1], &Layout::default()));
    assert_eq!(desk.steps, ["Delete nodes"]);
}

#[test]
fn a_group_is_made_named_moved_and_dissolved() {
    let mut desk = row(false);
    desk.click(on(&desk, 1));
    desk.holding(Modifiers::SHIFT, |d| d.click(on(d, 2)));
    desk.holding(Modifiers::COMMAND, |d| d.key(Key::G));
    desk.rest();
    desk.holding(Modifiers::COMMAND, |d| d.key(Key::A));
    desk.frame(vec![Event::Text("Sky".into())]);
    desk.key(Key::Enter);
    desk.rest();
    assert_eq!(desk.nodes.layout.groups, [Group { name: "Sky".into(), members: vec![1, 2] }]);
    let title = pos2(100.0, -28.0);
    desk.drag(title, title + vec2(0.0, 90.0));
    assert!(near(desk.nodes.at(1), pos2(0.0, 90.0)) && near(desk.nodes.at(2), pos2(300.0, 90.0)));
    desk.click(pos2(700.0, 300.0));
    desk.click(title + vec2(0.0, 90.0));
    assert_eq!(desk.canvas.picked, [1, 2].into());
    // Esc leaves the name.
    desk.rest();
    desk.double_click(title + vec2(0.0, 90.0));
    desk.rest();
    desk.frame(vec![Event::Text("Wrong".into())]);
    desk.key(Key::Escape);
    desk.rest();
    assert_eq!(desk.nodes.layout.groups[0].name, "Sky");
    assert_eq!(desk.steps, ["Group nodes", "Rename group", "Move group"]);
}

#[test]
fn a_node_is_in_one_group_only_and_names_are_not_used_twice() {
    let mut layout = Layout::default();
    assert_eq!(layout.group(&[].into()), None);
    assert_eq!(layout.group(&[1, 2, 3].into()), Some(0));
    assert_eq!(layout.group(&[3, 4].into()), Some(1));
    assert_eq!(layout.groups[0].members, [1, 2]);
    layout.forget(1);
    layout.forget(2);
    assert_eq!(layout.groups.len(), 1);
    assert_eq!(layout.groups[0].name, "Group 2");
    layout.group(&[7].into());
    assert_eq!(layout.groups[1].name, "Group 1");
}

#[test]
fn a_wire_of_values_is_bent_by_a_double_click_and_straightened_by_another() {
    let mut desk = row(false);
    let middle = desk.nodes.output(1).lerp(desk.nodes.input(2), 0.5);
    desk.double_click(middle);
    desk.rest();
    assert_eq!(desk.nodes.layout.bends["1.0>2.0"], [[250.0, 40.0]]);
    desk.drag(middle, pos2(250.0, 200.0));
    assert_eq!(desk.nodes.layout.bends["1.0>2.0"], [[250.0, 200.0]]);
    desk.rest();
    desk.double_click(pos2(250.0, 200.0));
    desk.rest();
    assert!(desk.nodes.layout.bends.is_empty());
    assert_eq!((&desk.steps[..], desk.nodes.links.len()), (&["Bend wire", "Bend wire", "Straighten wire"][..], 1));
}

#[test]
fn a_wire_of_a_flow_is_bent_by_a_drag_and_cut_by_a_double_click() {
    let mut desk = row(true);
    let middle = desk.nodes.output(1).lerp(desk.nodes.input(2), 0.5);
    desk.drag(middle, pos2(250.0, 200.0));
    assert_eq!(desk.nodes.layout.bends["1.0>2.0"], [[250.0, 200.0]]);
    assert_eq!(desk.steps, ["Bend wire"]);
    desk.rest();
    // Between the socket and the bend.
    let way = path(desk.nodes.output(1), &[[250.0, 200.0]], desk.nodes.input(2));
    desk.double_click(way[8]);
    desk.rest();
    assert!(desk.nodes.links.is_empty() && desk.nodes.layout.bends.is_empty(), "a cut wire leaves no bend");
}

#[test]
fn zoomed_out_only_names_are_left_and_they_can_be_read() {
    let mut desk = row(false);
    let sizes = |desk: &mut Desk| {
        let (_, out) = desk.output(vec![]);
        texts(&flat(&out)).into_iter().map(|t| (t.0, t.1.height())).collect::<Vec<_>>()
    };
    assert!(sizes(&mut desk).iter().any(|t| t.0 == "Press 1"));
    desk.canvas.canvas.zoom_to(0.4);
    desk.rest();
    let far = sizes(&mut desk);
    assert!(!far.iter().any(|t| t.0 == "Press 1"));
    let name = far.iter().find(|t| t.0 == "Node 1").unwrap();
    assert!(name.1 >= 10.0, "{name:?}");
}

#[test]
fn the_map_shows_every_card_and_leads_to_a_place() {
    let places: Vec<(f32, f32)> = (0..20).map(|n| (n as f32 * 300.0, 0.0)).collect();
    let mut desk = Desk::new(Nodes::new(&places, &[], false));
    // The far right of the map, which stands in the corner.
    let end = pos2(1000.0 - 12.0 - 6.0, 700.0 - 12.0 - 39.0);
    desk.frame(moved(end));
    desk.frame(left(end, true));
    desk.frame(left(end, false));
    desk.rest();
    let screen = Rect::from_min_size(Pos2::ZERO, desk.screen.size);
    assert!(screen.contains(desk.on_screen(desk.nodes.rect(20).center())));
    assert_eq!(desk.canvas.canvas.zoom(), 1.0);
    // A small panel has no room for it.
    let drawn = |size| {
        let mut desk = Desk::sized(Nodes::new(&places, &[], false), size);
        let (_, out) = desk.output(vec![]);
        fills(&flat(&out), kiln_look::colours::TEXT_MUTED).len()
    };
    assert_eq!((drawn(vec2(1000.0, 700.0)), drawn(vec2(400.0, 200.0))), (20, 0));
}

#[test]
fn what_is_in_a_card_works_and_a_double_click_opens_it() {
    let mut desk = row(false);
    desk.click(pos2(400.0, 58.0));
    assert_eq!((desk.nodes.pressed, &desk.steps[..]), (1, &["Change node"][..]));
    desk.rest();
    desk.double_click(on(&desk, 2));
    assert_eq!(desk.nodes.opened, [2]);
}

#[test]
fn the_node_that_runs_is_marked() {
    let mut desk = row(true);
    desk.nodes.playing = Some(2);
    let (_, out) = desk.output(vec![]);
    assert!(texts(&flat(&out)).iter().any(|t| t.0 == "Playing"));
}

#[test]
fn a_canvas_under_a_menu_or_window_hears_nothing() {
    let mut desk = row(false);
    let before = desk.on_screen(Pos2::ZERO);
    desk.press(PointerButton::Secondary, pos2(450.0, 250.0));
    desk.rest();
    let on_card = desk.on_screen(pos2(450.0, 250.0)) + vec2(40.0, 60.0);
    desk.frame(moved(on_card));
    desk.frame(wheel(3.0));
    desk.rest();
    assert_eq!((desk.on_screen(Pos2::ZERO), desk.canvas.canvas.zoom()), (before, 1.0));
}

#[test]
fn a_wire_goes_round_the_card_in_its_way_on_the_nearer_side() {
    let (a, b) = (pos2(0.0, 50.0), pos2(600.0, 50.0));
    let card = Rect::from_min_max(pos2(200.0, 0.0), pos2(400.0, 80.0));
    let bends = round(a, b, &[card]);
    assert!(bends.len() == 2 && bends.iter().all(|p| p[1] > card.bottom()), "{bends:?}");
    assert!(!path(a, &bends, b).iter().any(|p| card.contains(*p)));
    // A card under the first closes that way.
    let below = Rect::from_min_max(pos2(200.0, 90.0), pos2(400.0, 900.0));
    let bends = round(a, b, &[card, below]);
    assert!(bends.iter().all(|p| p[1] < card.top()), "{bends:?}");
    assert!(round(a, b, &[Rect::from_min_max(pos2(200.0, 100.0), pos2(400.0, 200.0))]).is_empty(), "its way is free");
    // From right to left as well.
    assert!(round(b, a, &[card])[0][0] > round(b, a, &[card])[1][0]);
}

#[test]
fn a_line_passes_through_its_bends_and_only_live_wires_keep_theirs() {
    let way = path(Pos2::ZERO, &[[50.0, 80.0]], pos2(200.0, 0.0));
    assert!(way.iter().any(|p| near(*p, pos2(50.0, 80.0))) && way[0] == Pos2::ZERO);
    let link = Link { from: 1, out: 0, to: 2, input: 3, hidden: false };
    let mut layout = Layout::default();
    layout.bends.insert(link.key(), vec![[1.0, 2.0]]);
    layout.bends.insert("9.0>2.3".into(), vec![[1.0, 2.0]]);
    layout.keep_links(&[link]);
    assert_eq!(layout.bends.keys().collect::<Vec<_>>(), ["1.0>2.3"]);
}

#[test]
fn a_selected_card_has_an_orange_edge() {
    let mut desk = row(false);
    desk.click(on(&desk, 2));
    let (_, out) = desk.output(vec![]);
    let edged = |s: &egui::Shape| matches!(s, egui::Shape::Rect(r) if r.stroke.color == kiln_look::colours::ACCENT && r.fill != Color32::TRANSPARENT);
    assert_eq!(flat(&out).iter().filter(|s| edged(s)).count(), 1);
}

/// The lines on the picture.
fn lines(desk: &mut Desk) -> Vec<Vec<Pos2>> {
    let line = |s: egui::Shape| if let egui::Shape::Path(p) = s { Some(p.points) } else { None };
    flat(&desk.output(vec![]).1).into_iter().filter_map(line).collect()
}

#[test]
fn a_straightened_wire_goes_round_the_cards_again() {
    let mut desk = Desk::new(Nodes::new(&[(0.0, 0.0), (300.0, 0.0), (600.0, 0.0)], &[(1, 3)], false));
    let before = lines(&mut desk);
    desk.nodes.layout.bends.insert("1.0>3.0".into(), vec![[400.0, 300.0]]);
    assert_ne!(lines(&mut desk), before);
    desk.nodes.layout.bends.clear();
    assert_eq!(lines(&mut desk), before);
}

#[test]
fn a_wire_ends_when_its_node_is_deleted_on_the_way() {
    let mut desk = row(false);
    let [a, b] = [desk.nodes.output(2), desk.nodes.input(3)].map(|p| desk.on_screen(p));
    desk.frame(moved(a));
    desk.frame(left(a, true));
    desk.frame(moved(b));
    desk.nodes.remove(2);
    desk.frame(vec![]);
    desk.frame(left(b, false));
    desk.rest();
    assert!(desk.nodes.links.is_empty() && desk.steps.is_empty(), "{:?}", desk.nodes.links);
}

#[test]
fn a_deleted_node_takes_the_bends_of_its_wires_along() {
    let mut layout = Layout::default();
    for wire in ["1.0>2.0", "2.1>3.0", "12.0>3.0", "3.2>12.2"] {
        layout.bends.insert(wire.into(), vec![[0.0, 0.0]]);
    }
    layout.forget(2);
    assert_eq!(layout.bends.keys().collect::<Vec<_>>(), ["12.0>3.0", "3.2>12.2"]);
}

#[test]
fn one_node_is_named_as_one() {
    let mut desk = row(false);
    desk.click(on(&desk, 2));
    desk.key(Key::Delete);
    assert_eq!(desk.steps, ["Delete node"]);
}

#[test]
fn a_place_asked_for_before_the_first_frame_is_shown() {
    let mut desk = row(false);
    desk.canvas = kiln_work::NodeCanvas::new();
    desk.canvas.canvas.go_to(pos2(5000.0, 3000.0));
    desk.rest();
    assert!(near(desk.on_screen(pos2(5000.0, 3000.0)), pos2(500.0, 350.0)), "{:?}", desk.on_screen(pos2(5000.0, 3000.0)));
}

#[test]
fn shift_a_adds_in_the_middle_when_the_pointer_is_elsewhere() {
    let mut desk = row(true);
    desk.frame(vec![Event::PointerGone]);
    desk.holding(Modifiers::SHIFT, |d| d.key(Key::A));
    desk.rest();
    desk.frame(vec![Event::Text("bl".into())]);
    desk.key(Key::Enter);
    desk.rest();
    assert_eq!(desk.nodes.list.len(), 4);
    let screen = Rect::from_min_size(Pos2::ZERO, desk.screen.size);
    assert!(screen.contains(desk.on_screen(desk.nodes.at(4))), "{:?}", desk.nodes.at(4));
}
