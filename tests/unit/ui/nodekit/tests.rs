use super::*;

#[test]
fn grouping_moves_nodes_out_of_their_old_group() {
    let mut l = Layout::default();
    l.group(&BTreeSet::from([1, 2]));
    l.group(&BTreeSet::from([2, 3]));
    assert_eq!(l.groups.len(), 2);
    assert_eq!(l.groups[0].members, vec![1]);
    assert_eq!(l.groups[1].members, vec![2, 3]);
    assert!(l.group(&BTreeSet::new()).is_none());
}

#[test]
fn deleting_a_node_drops_its_groups_and_bends() {
    let mut l = Layout::default();
    l.group(&BTreeSet::from([7]));
    l.bends.insert(link_key(7, 0, 8, 1), vec![[1.0, 2.0]]);
    l.bends.insert(link_key(3, 0, 7, 0), vec![[1.0, 2.0]]);
    l.bends.insert(link_key(3, 0, 8, 0), vec![[1.0, 2.0]]);
    l.forget(7);
    assert!(l.groups.is_empty());
    assert_eq!(l.bends.keys().cloned().collect::<Vec<_>>(), vec![link_key(3, 0, 8, 0)]);
    l.keep_links(&BTreeSet::new());
    assert!(l.bends.is_empty());
}

#[test]
fn a_bent_line_passes_through_its_bend_points() {
    let pts = path(pos2(0.0, 0.0), &[[100.0, 50.0]], pos2(200.0, 0.0));
    assert!(pts.iter().any(|p| p.distance(pos2(100.0, 50.0)) < 0.01));
    assert_eq!(pts.first(), Some(&pos2(0.0, 0.0)));
    assert_eq!(pts.last(), Some(&pos2(200.0, 0.0)));
}

#[test]
fn picks_toggle_and_move_together() {
    let mut p = Picks::default();
    p.click(1, false);
    p.click(2, true);
    assert_eq!(p.moving(1), vec![1, 2]);
    p.click(2, true);
    assert_eq!(p.moving(1), vec![1]);
    assert_eq!(p.moving(5), vec![5]);
}

#[test]
fn a_graph_opens_at_full_size_and_only_fit_zooms_out() {
    let area = vec2(800.0, 600.0);
    let small = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 200.0));
    assert_eq!(canvas::frame(small, area, false), Rect::from_center_size(small.center(), area));
    let big = Rect::from_min_size(pos2(0.0, 0.0), vec2(3000.0, 200.0));
    assert_eq!(canvas::frame(big, area, false).size(), area);
    assert!(canvas::frame(big, area, true).contains_rect(big));
}

#[test]
fn a_graph_with_a_home_opens_there_when_it_is_too_large() {
    let area = vec2(800.0, 600.0);
    let home = Rect::from_min_size(pos2(40.0, 1000.0), vec2(200.0, 60.0));
    let small = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 200.0));
    assert_eq!(canvas::frame_home(small, area, home), Rect::from_center_size(small.center(), area));
    let big = Rect::from_min_size(pos2(0.0, 0.0), vec2(3000.0, 2000.0));
    let seen = canvas::frame_home(big, area, home);
    assert_eq!(seen.size(), area);
    assert!(seen.contains_rect(home));
    let top = Rect::from_min_size(pos2(40.0, 0.0), vec2(200.0, 60.0));
    assert!(canvas::frame_home(big, area, top).top() >= -40.0, "no empty canvas above the graph");
}

#[test]
fn a_digit_picks_from_the_add_card_and_other_letters_are_left_to_the_search() {
    let text = |t: &str| egui::Event::Text(t.into());
    let mut events = vec![text("3")];
    assert_eq!((canvas::typed_number(&mut events), events.len()), (Some(3), 0));
    let mut events = vec![text("0"), text("a")];
    assert_eq!((canvas::typed_number(&mut events), events.len()), (None, 2));
}

#[test]
fn the_wire_under_the_pointer_is_found_with_its_stretch() {
    let wire = |key: &str, y: f32| Wire { key: key.into(), a: pos2(0.0, y), b: pos2(200.0, y), stroke: Stroke::NONE };
    let wires = [wire("a", 0.0), wire("b", 100.0)];
    let mut l = Layout::default();
    l.bends.insert("b".into(), vec![[100.0, 100.0]]);
    let (d, at, stretch) = nearest(&l, &wires, pos2(150.0, 98.0)).unwrap();
    assert!(d < 3.0);
    assert_eq!((at, stretch), (1, 1));
}
