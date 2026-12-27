use super::*;
use crate::{
    gfx::rig2d::{
        masks::{MaskDef, Shape},
        rig::scene::{Attach, Cam},
    },
    test_support::rig::{bone, groups, places},
};

#[test]
fn a_deleted_group_goes_with_what_is_in_it_and_all_that_points_at_it() {
    let mut d = groups(&[("arm", None), ("hand", Some(0)), ("head", None), ("camera", None), ("spare camera", None)]);
    let mut anim = Anim::new(1, "walk");
    (0..3).for_each(|i| drop(anim.nodes.insert(i, Track::default())));
    d.anims.push(anim);
    let mask = |id, target, follow| MaskDef { follow, ..MaskDef::new(id, target, "mask", Shape::Polygon(vec![])) };
    d.ext.masks = vec![mask(1, 1, Follow::None), mask(2, 2, Follow::Node(1))];
    d.ext.scene.cameras = [(3, Cam::default()), (4, Cam::default())].into();
    d.ext.scene.active_cam = Some(3);

    let gone = d.remove(&[0, 1, 3], &[]);

    assert_eq!((gone.items, d.roots.clone(), d.nodes.len()), (2, vec![2, 4], 5), "the numbers stay for the undo steps");
    assert_eq!(d.anims[0].nodes.keys().collect::<Vec<_>>(), [&2]);
    assert_eq!(d.ext.masks.iter().map(|m| (m.id, m.follow)).collect::<Vec<_>>(), [(2, Follow::None)]);
    assert_eq!(d.ext.scene.active_cam, Some(4));
}

#[test]
fn a_deleted_bone_takes_its_children_and_lets_go_of_what_is_pinned_to_them() {
    let mut d = groups(&[("hat", None)]);
    d.bones = vec![bone(1, "root", None, 0.0), bone(2, "arm", Some(1), 5.0), bone(3, "hand", Some(2), 5.0)];
    d.set_attach(&[0], Some(Attach { bone: 3, ..Default::default() }));
    let before = places(&d);
    let gone = d.remove(&[], &[2]);
    assert_eq!((gone.items, gone.bones, d.bones.len()), (1, vec![2, 3], 1));
    assert!(d.ext.scene.attach.is_empty());
    assert!(places(&d)[0].iter().zip(&before[0]).all(|(a, b)| (a - b).abs() < 1e-3), "it stays where it was");
}
