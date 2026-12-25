use super::*;
use crate::test_support::rig::groups;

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
