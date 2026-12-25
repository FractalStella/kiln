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
