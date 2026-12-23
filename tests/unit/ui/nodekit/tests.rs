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
