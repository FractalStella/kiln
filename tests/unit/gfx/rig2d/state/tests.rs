use super::*;

/// A rig of groups, each given by its parent and children.
fn groups(nodes: &[(Option<Id>, &[Id])], roots: &[Id]) -> State {
    State {
        nodes: nodes
            .iter()
            .map(|(parent, children)| NodeS {
                name: "group".into(),
                parent: *parent,
                hidden: false,
                xf: Xf::default(),
                children: Some(children.to_vec()),
                layer: None,
            })
            .collect(),
        roots: roots.to_vec(),
        bones: vec![],
        anims: vec![],
        next_id: 1,
        size: None,
        ext: Default::default(),
        fx: Default::default(),
    }
}

#[test]
fn a_rig_that_does_not_fit_together_is_an_error_not_a_crash() {
    assert!(check(&groups(&[(None, &[1]), (Some(0), &[])], &[0])).is_ok());
    for (what, rig) in [
        ("a child that is not there", groups(&[(None, &[7])], &[0])),
        ("a root that is not there", groups(&[(None, &[])], &[3])),
        ("a group in itself", groups(&[(Some(1), &[1]), (Some(0), &[0])], &[0])),
        ("parents in a circle", groups(&[(Some(1), &[]), (Some(0), &[])], &[])),
        ("a parent that is not there", groups(&[(Some(9), &[])], &[0])),
    ] {
        assert!(check(&rig).is_err(), "{what}");
    }
}

/// A rig of a deleted group (0) with a layer in it (1), and two groups that stay (2, with 3 in it).
fn with_a_deleted_group() -> State {
    let mut st = groups(&[(None, &[1]), (Some(0), &[]), (None, &[3]), (Some(2), &[])], &[2]);
    for (i, n) in st.nodes.iter_mut().enumerate() {
        n.name = format!("was {i}");
    }
    st
}
const PLACES: [Option<Id>; 4] = [None, None, Some(0), Some(1)];

#[test]
fn deleted_layers_are_left_out_and_the_rest_move_up() {
    let mut st = with_a_deleted_group();
    st.renumber(&Places(PLACES.to_vec()));
    assert_eq!(st.nodes.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["was 2", "was 3"]);
    assert_eq!((st.roots.clone(), st.nodes[0].children.clone(), st.nodes[1].parent), (vec![0], Some(vec![1]), Some(0)));
    assert!(check(&st).is_ok());
}

#[test]
fn everything_that_names_a_layer_follows_it_to_its_new_number() {
    use crate::gfx::rig2d::{
        masks::{MaskDef, Shape},
        rig::drive::{Binding, Interp, Switch},
    };
    let mut st = with_a_deleted_group();
    let mut anim = Anim::new(1, "walk");
    for i in [1, 3] {
        anim.nodes.insert(i, Track::default());
        anim.params.insert(format!("fx{i}.7:amount"), vec![]);
    }
    anim.params.insert("env:dir".into(), vec![]);
    st.anims.push(anim);
    let mask = |id, target, follow| MaskDef { follow, ..MaskDef::new(id, target, "mask", Shape::Polygon(vec![])) };
    st.ext.masks = vec![mask(1, 1, Follow::None), mask(2, 3, Follow::Node(2)), mask(3, 2, Follow::Node(1))];
    st.ext.src_keys = [(1, "Old arm".to_string()), (3, "Arm".to_string())].into();
    st.ext.locked = [0, 3].into();
    st.ext.filter_layer = Some(1);
    st.ext.scene.active_cam = Some(3);
    st.ext.rigx.switches.insert(2, Switch { states: vec![3], active: 0 });
    let bind = |prop| Binding { prop, interp: Interp::Linear, pts: vec![] };
    let mut drive = Drive::new(1, "Blink", false, 0.0, 0.0, 1.0);
    drive.anchor = Some(2);
    drive.binds = vec![bind(Prop::Visible(1)), bind(Prop::Visible(3)), bind(Prop::Effect("fx1.7:amount".into())), bind(Prop::Switch(2))];
    st.ext.rigx.drives.push(drive);

    st.renumber(&Places(PLACES.to_vec()));

    assert_eq!(st.anims[0].nodes.keys().collect::<Vec<_>>(), [&1]);
    let mut params: Vec<_> = st.anims[0].params.keys().map(String::as_str).collect();
    params.sort();
    assert_eq!(params, ["env:dir", "fx1.7:amount"]);
    assert_eq!(
        st.ext.masks.iter().map(|m| (m.id, m.target, m.follow)).collect::<Vec<_>>(),
        [(2, 1, Follow::Node(0)), (3, 0, Follow::None)]
    );
    assert_eq!((st.ext.locked.clone(), st.ext.filter_layer, st.ext.scene.active_cam), ([1].into(), None, Some(1)));
    assert_eq!(st.ext.rigx.switches[&0].states, [1]);
    let drive = &st.ext.rigx.drives[0];
    assert_eq!(drive.anchor, Some(0));
    assert_eq!(drive.binds.iter().map(|b| b.prop.clone()).collect::<Vec<_>>(), [Prop::Visible(1), Prop::Switch(0)]);
    // Sync must not bring the deleted layer back.
    assert_eq!((st.ext.src_keys.clone(), st.ext.src_skip.clone()), ([(1, "Arm".to_string())].into(), ["Old arm".to_string()].into()));
}
