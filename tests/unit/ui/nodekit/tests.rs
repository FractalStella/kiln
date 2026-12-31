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
fn a_digit_picks_from_the_add_card_and_other_letters_are_left_to_the_search() {
    let text = |t: &str| egui::Event::Text(t.into());
    let mut events = vec![text("3")];
    assert_eq!((canvas::typed_number(&mut events), events.len()), (Some(3), 0));
    let mut events = vec![text("0"), text("a")];
    assert_eq!((canvas::typed_number(&mut events), events.len()), (None, 2));
}

#[test]
fn the_wire_under_the_pointer_is_found_with_its_stretch() {
    let wire = |key: &str, y: f32| Wire { key: key.into(), a: pos2(0.0, y), b: pos2(200.0, y), stroke: Stroke::NONE, round: vec![] };
    let wires = [wire("a", 0.0), wire("b", 100.0)];
    let mut l = Layout::default();
    l.bends.insert("b".into(), vec![[100.0, 100.0]]);
    let (d, at, stretch) = nearest(&l, &wires, pos2(150.0, 98.0)).unwrap();
    assert!(d < 3.0);
    assert_eq!((at, stretch), (1, 1));
}

#[test]
fn a_wire_goes_round_the_card_in_its_way() {
    let (a, b) = (pos2(0.0, 50.0), pos2(600.0, 50.0));
    let card = Rect::from_min_max(pos2(200.0, 0.0), pos2(400.0, 80.0));
    assert!(behind(a, &[], b, &[card]).is_some());
    let bends = round(a, b, &[card]);
    assert_eq!(bends.len(), 2);
    assert!(behind(a, &bends, b, &[card]).is_none());
    assert!(bends.iter().all(|p| p[1] > card.bottom()), "under it is nearer: {bends:?}");
    // A card under the first closes that way.
    let below = Rect::from_min_max(pos2(200.0, 90.0), pos2(400.0, 900.0));
    let bends = round(a, b, &[card, below]);
    assert!(bends.iter().all(|p| p[1] < card.top()), "{bends:?}");
    assert!(round(a, b, &[Rect::from_min_max(pos2(200.0, 100.0), pos2(400.0, 200.0))]).is_empty());
}

#[test]
fn bending_a_wire_that_went_round_keeps_its_way() {
    let wires = [Wire { key: "a".into(), a: Pos2::ZERO, b: pos2(9.0, 0.0), stroke: Stroke::NONE, round: vec![[1.0, 2.0], [3.0, 4.0]] }];
    let mut layout = Layout::default();
    own_bends(&mut layout, "a", &wires).insert(1, [5.0, 6.0]);
    assert_eq!(layout.bends["a"], vec![[1.0, 2.0], [5.0, 6.0], [3.0, 4.0]]);
}

#[test]
fn a_large_graph_opens_at_its_first_card() {
    let area = vec2(800.0, 600.0);
    let all = Rect::from_min_size(Pos2::ZERO, vec2(4000.0, 3000.0));
    let first = Rect::from_min_size(pos2(0.0, 1500.0), vec2(200.0, 100.0));
    let scene = canvas::opening(all, area, first);
    assert_eq!(scene.size(), area);
    assert!(scene.contains_rect(first));
    assert_eq!(scene.center().y, first.center().y);
}

#[test]
fn the_map_needs_room() {
    assert!(canvas::map_place(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0)), 1.0).is_none());
    let area = Rect::from_min_size(Pos2::ZERO, vec2(2000.0, 1200.0));
    assert!(area.contains_rect(canvas::map_place(area, 0.5).unwrap()));
}

#[test]
fn groups_go_inside_groups() {
    let mut groups = vec![];
    group(&mut groups, &[1, 2].into());
    group(&mut groups, &[1, 2, 3].into());
    assert!(inside(&groups, 0, 1), "a group picked whole goes into the new one");
    group(&mut groups, &[3, 4].into());
    assert_eq!(groups[1].members, [1, 2], "one that had only some lets them go");
    assert_eq!(group(&mut groups, &[2, 1].into()), Some(0), "a group is not made twice");

    // A node let go in the inner group is in those round it too; let go outside, it is in none.
    let mut groups = vec![];
    group(&mut groups, &[1, 2].into());
    group(&mut groups, &[1, 2, 3].into());
    assert!(drop_into(&mut groups, &[4].into(), Some(0), false));
    assert!(groups.iter().all(|g| g.members.contains(&4)));
    assert!(drop_into(&mut groups, &[4].into(), Some(1), false));
    assert!(!groups[0].members.contains(&4) && groups[1].members.contains(&4));
    assert!(drop_into(&mut groups, &[4].into(), None, false));
    assert!(groups.iter().all(|g| !g.members.contains(&4)));
}

#[test]
fn a_group_made_empty_takes_things_and_stays_when_they_leave() {
    let mut groups = vec![];
    let k = add_empty(&mut groups, 1, [0, 0, 100, 100]);
    assert!(drop_into(&mut groups, &[1].into(), Some(k), false));
    assert_eq!(groups[0].things().collect::<Vec<_>>(), [1]);
    assert!(drop_into(&mut groups, &[1].into(), None, false));
    assert!(groups[0].is_empty());
}

#[test]
fn an_empty_group_goes_inside_another_and_out_again() {
    let mut groups = vec![];
    group(&mut groups, &[1, 2].into());
    let k = add_empty(&mut groups, 1, [0, 0, 100, 100]);
    let slot: BTreeSet<u32> = groups[k].members.iter().copied().collect();
    assert!(drop_into(&mut groups, &slot, Some(0), true));
    assert!(inside(&groups, k, 0));
    assert!(drop_into(&mut groups, &slot, None, true));
    assert!(!inside(&groups, k, 0) && groups.len() == 2);
    drop_into(&mut groups, &slot, Some(0), true);
    ungroup(&mut groups, k);
    assert_eq!(groups[0].members, [1, 2], "its slot goes with it");
}

#[test]
fn a_new_group_never_takes_the_name_of_another() {
    let mut groups = vec![];
    for n in 1..=3 {
        group(&mut groups, &[n].into());
    }
    groups.remove(0);
    group(&mut groups, &[4].into());
    let names: std::collections::BTreeSet<&str> = groups.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names.len(), groups.len(), "{names:?}");
}
