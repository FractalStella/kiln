use super::*;
use crate::{
    gfx::rig2d::rig::{Ease, Key, scene::Attach},
    test_support::rig::{bone, groups, places},
};

#[track_caller]
fn same_places(a: &[Aff], b: &[Aff]) {
    for (i, (a, b)) in a.iter().zip(b).enumerate() {
        assert!(a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3), "node {i} moved: {a:?} and {b:?}");
    }
}
fn turned() -> Doc {
    let mut d = groups(&[("arm", None), ("hand", Some(0)), ("ring", Some(1)), ("head", None)]);
    d.nodes[0].xf = Xf { x: 10.0, y: 5.0, rot: 30.0, sx: 2.0, sy: 2.0, alpha: 0.5 };
    d.nodes[1].xf = Xf { x: 4.0, rot: 15.0, ..Default::default() };
    d.nodes[3].xf.x = -7.0;
    d
}

#[test]
fn top_level_drops_descendants() {
    let parent = |i: usize| match i {
        2 => Some(1),
        3 => Some(2),
        _ => None,
    };
    assert_eq!(top_level(&[1, 2, 3, 4], parent), vec![1, 4]);
    assert_eq!(top_level(&[3, 4], parent), vec![3, 4]);
    assert_eq!(top_level(&[], parent), Vec::<usize>::new());
}

#[test]
fn a_node_goes_to_the_spot_asked_for() {
    let mut d = groups(&[("a", None), ("b", None)]);
    let low = d.add(Node::group("low".into()), None, Spot::Bottom);
    let mid = d.add(Node::group("mid".into()), None, Spot::Above(0));
    let under = d.add(Node::group("under".into()), None, Spot::Below(1));
    assert_eq!(d.roots, [low, 0, mid, under, 1]);
    assert_eq!(d.paint_order(), [low, 0, mid, under, 1]);
    d.step(low, 1);
    d.step(1, 1);
    assert_eq!(d.roots, [0, low, mid, under, 1], "the one on top stays there");
}

#[test]
fn moving_grouping_and_ungrouping_leave_the_picture_as_it_is() {
    let mut d = turned();
    let before = places(&d);
    assert!(d.place(1, Some(3), Spot::Top));
    same_places(&places(&d), &before);
    assert!(!d.place(3, Some(2), Spot::Top), "a group does not go into itself");
    let g = d.group(&[3, 0, 2]);
    assert_eq!(d.nodes[g].parent, None);
    assert_eq!(d.neighbours(Some(g)), [0, 3], "what is inside another chosen one goes with it");
    same_places(&places(&d)[..4], &before);
    let gone = d.ungroup(g).unwrap();
    assert_eq!((gone.nodes, d.roots.clone(), d.is_live(g)), (vec![0, 3], vec![0, 3], false));
    same_places(&places(&d)[..4], &before);
}

#[test]
fn a_group_of_one_turns_around_it_and_its_keys_follow() {
    let mut d = turned();
    let mut walk = Anim::new(1, "walk");
    walk.nodes.entry(3).or_default().x = vec![Key::new(0.0, -7.0, Ease::Linear), Key::new(1.0, 3.0, Ease::Linear)];
    d.anims.push(walk);
    let at = |d: &Doc, t: f32| d.eval_pose(Some(&d.anims[0]), t).nodes[3].world;
    let before = [at(&d, 0.0), at(&d, 1.0)];
    let g = d.group(&[3]);
    assert_eq!((d.nodes[g].xf.x, d.nodes[3].xf.x), (-7.0, 0.0));
    same_places(&[at(&d, 0.0), at(&d, 1.0)], &before);
    assert!(d.anims[0].nodes[&3].rot.is_empty(), "nothing gets keys it did not have");
}

#[test]
fn what_a_group_fades_and_hides_goes_into_its_nodes() {
    let mut d = turned();
    d.nodes[0].hidden = true;
    d.ungroup(0);
    assert_eq!((d.nodes[1].hidden, d.nodes[1].xf.alpha), (true, 0.5));
}

#[test]
fn a_pinned_node_stays_on_its_bone_when_reordered_and_is_let_go_in_another_group() {
    let mut d = turned();
    d.bones.push(bone(1, "root", None, 40.0));
    d.set_attach(&[3], Some(Attach { bone: 1, ..Default::default() }));
    let before = places(&d);
    d.place(3, None, Spot::Below(0));
    same_places(&places(&d), &before);
    assert!(d.ext.scene.attach.contains_key(&3));
    d.place(3, Some(0), Spot::Top);
    same_places(&places(&d), &before);
    assert!(d.ext.scene.attach.is_empty());
}

#[test]
fn a_swap_set_holds_the_node_and_its_neighbours_and_shows_the_node() {
    let mut d = groups(&[("a", None), ("b", None), ("c", None)]);
    let (id, n) = d.add_switch(Some(1), true);
    assert_eq!((n, d.roots.clone()), (3, vec![id]));
    assert_eq!((d.ext.rigx.switches[&id].states.clone(), d.ext.rigx.switches[&id].active), (vec![0, 1, 2], 1));
    let (one, n) = d.add_switch(Some(1), false);
    assert_eq!((n, d.neighbours(Some(id)).to_vec()), (1, vec![0, one, 2]));
}

#[test]
fn what_a_pinned_group_held_stays_on_its_bone() {
    let mut d = turned();
    d.bones.push(bone(1, "root", None, 40.0));
    d.set_attach(&[0], Some(Attach { bone: 1, ..Default::default() }));
    let before = places(&d);
    d.ungroup(0);
    same_places(&places(&d)[1..], &before[1..]);
    assert_eq!(d.attach_of(1).map(|a| a.bone), Some(1));
    d.bones[0].x += 25.0;
    assert!((places(&d)[1][4] - before[1][4] - 25.0).abs() < 1e-3, "it goes along with the bone");
}

#[test]
fn a_node_is_pinned_through_its_group_and_through_the_bones_above() {
    let mut d = turned();
    d.bones.extend([bone(1, "root", None, 40.0), bone(2, "hand", Some(1), 10.0), bone(3, "other", None, 0.0)]);
    d.set_attach(&[0], Some(Attach { bone: 2, ..Default::default() }));
    assert!(d.is_pinned_to(2, &[1]) && d.is_pinned_to(0, &[2]));
    assert!(!d.is_pinned_to(2, &[3]) && !d.is_pinned_to(3, &[1, 2]));
    d.set_attach(&[1], Some(Attach { bone: 3, ..Default::default() }));
    assert!(d.is_pinned_to(2, &[3]) && !d.is_pinned_to(2, &[1]), "the nearest pin counts");
}
