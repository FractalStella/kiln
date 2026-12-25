use super::*;
use crate::test_support::rig::{bone, groups, places};

fn linked(tree: &[(&str, Option<Id>)]) -> Doc {
    let mut d = groups(tree);
    d.ext.src_keys = keys(&d).into_iter().collect();
    d
}
fn known(here: &Doc, file: &Doc) -> Vec<(Id, Id)> {
    let mut map: Vec<(Id, Id)> = here.known_nodes(file, &keys(file)).into_iter().collect();
    map.sort();
    map
}

#[test]
fn layers_with_one_name_have_their_own_keys() {
    let d = groups(&[("arm", None), ("hand", Some(0)), ("arm", None)]);
    let all: Vec<String> = keys(&d).into_iter().map(|k| k.1).collect();
    assert_eq!(all, ["/g:arm#0", "/g:arm#0/g:hand#0", "/g:arm#1"]);
}

#[test]
fn a_renamed_node_is_still_the_same_one() {
    let mut here = linked(&[("arm", None), ("head", None)]);
    here.nodes[0].name = "left arm".into();
    assert_eq!(known(&here, &groups(&[("head", None), ("arm", None)])), [(0, 1), (1, 0)]);
}

#[test]
fn a_node_deleted_here_does_not_take_the_place_of_another_with_its_name() {
    let mut here = linked(&[("arm", None), ("head", None)]);
    here.ext.src_keys.remove(&0);
    here.ext.src_skip.insert("/g:arm#0".into());
    here.nodes[0].name = "head".into();
    here.nodes[1].name = "arm".into();
    here.ext.src_keys.remove(&1);
    assert_eq!(known(&here, &groups(&[("arm", None), ("head", None)])), [(1, 0)]);
}

#[test]
fn a_larger_canvas_moves_only_what_has_no_parent() {
    let mut d = groups(&[("arm", None), ("hand", Some(0))]);
    recentre(&mut d, 120, 80);
    assert_eq!([d.nodes[0].xf.x, d.nodes[0].xf.y, d.nodes[1].xf.x], [-10.0, -10.0, 0.0]);
    assert_eq!((d.width, d.height), (120, 80));
}

#[test]
fn a_camera_that_follows_something_keeps_its_offset_on_a_larger_canvas() {
    let mut d = groups(&[("arm", None), ("camera", None)]);
    let follow = scene::Follow { target: Some(scene::FTarget::Node(0)), ..Default::default() };
    d.ext.scene.cameras.insert(1, scene::Cam { follow, ..Default::default() });
    recentre(&mut d, 120, 80);
    assert_eq!([d.nodes[0].xf.x, d.nodes[1].xf.x], [-10.0, 0.0]);
}

fn near(a: V2, b: V2) {
    assert!((a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3, "{a:?} is not {b:?}");
}

#[test]
fn a_moved_picture_takes_its_pivot_along() {
    let (pivot, by) = follow_pivot([0.5, 0.5], ([10.0, 10.0, 0.0, 0.0], [40, 20]), ([25.0, 4.0, 0.0, 0.0], [40, 20]), 1.0);
    near(pivot, [0.5, 0.5]);
    near(by, [15.0, 6.0]);
}

#[test]
fn a_picture_that_grew_keeps_its_pivot_where_it_was_put() {
    // The pivot was at (20, 15) on the canvas; the picture now starts further left and above, and is twice as large.
    let (pivot, by) = follow_pivot([0.25, 0.75], ([10.0, 10.0, 0.0, 0.0], [40, 20]), ([0.0, 0.0, 0.0, 0.0], [80, 40]), 1.0);
    near(pivot, [0.25, 0.625]);
    near(by, [0.0, 0.0]);
}

#[test]
fn a_file_saved_at_another_size_keeps_each_pivot_at_its_part_of_the_picture() {
    let (pivot, by) = follow_pivot([0.5, 0.5], ([10.0, 10.0, 0.0, 0.0], [40, 21]), ([20.0, 20.0, 0.0, 0.0], [80, 41]), 2.0);
    near(pivot, [0.5, 0.5]);
    near(by, [30.0, -20.0]);
}

#[test]
fn a_picture_that_stayed_the_same_on_a_larger_canvas_takes_its_pivot_along() {
    let (pivot, by) = follow_pivot([0.5, 0.5], ([10.0, 10.0, 0.0, 0.0], [40, 20]), ([60.0, 60.0, 0.0, 0.0], [40, 20]), 1.1);
    near(pivot, [0.5, 0.5]);
    near(by, [50.0, -50.0]);
}

#[test]
fn a_pinned_layer_moves_the_way_its_picture_did() {
    let mut d = groups(&[("hand", None)]);
    d.bones.push(Bone { rot: 90.0, ..bone(1, "arm", None, 30.0) });
    d.set_attach(&[0], Some(scene::Attach { bone: 1, ..Default::default() }));
    let was = places(&d)[0];
    let step = step_in_parent(&d.nodes[0].xf, [12.0, 5.0]);
    (d.nodes[0].xf.x, d.nodes[0].xf.y) = (d.nodes[0].xf.x + step[0], d.nodes[0].xf.y + step[1]);
    let is = places(&d)[0];
    near([is[4] - was[4], is[5] - was[5]], [12.0, 5.0]);
}

#[test]
fn a_new_layer_in_a_pinned_group_stands_where_the_file_has_it() {
    let mut d = groups(&[("arm", None)]);
    d.bones.push(Bone { rot: 90.0, ..bone(1, "arm", None, 30.0) });
    d.set_attach(&[0], Some(scene::Attach { bone: 1, ..Default::default() }));
    d.nodes[0].xf.rot += 20.0;
    let xf = d.xf_at(Some(0), [7.0, -4.0], &Xf::default());
    let id = d.add(Node { xf, ..Node::group("hand".into()) }, Some(0), Spot::Top);
    let is = places(&d)[id];
    near([is[4], is[5]], [7.0, -4.0]);
    near([is[0], is[1]], [1.0, 0.0]);
}
