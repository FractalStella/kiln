use super::*;
use std::collections::HashSet;

fn named(lines: &[Line]) -> Vec<&'static str> {
    lines
        .iter()
        .flat_map(|line| match line {
            Do(id) => vec![*id],
            Sub(_, more) => named(more),
            Gap => vec![],
        })
        .collect()
}

#[test]
fn every_row_of_a_menu_is_an_action() {
    for mode in [Mode::Object, Mode::Edit] {
        for (menu, lines) in menus(mode) {
            for id in named(lines) {
                assert!(list_of(mode, id).is_some(), "{menu} has {id}, which is no action");
            }
        }
    }
    for id in [DELETE, MERGE].into_iter().flat_map(named) {
        assert!(mesh_tool(id, Vec3::ZERO).is_some(), "{id}");
    }
    for id in [APPLY, ORIGIN, ALIGN].into_iter().flat_map(named) {
        assert!(object_tool(id, Vec3::ZERO).is_some(), "{id}");
    }
}
#[test]
fn no_two_actions_that_answer_together_share_keys_or_a_name() {
    for mode in [Mode::Object, Mode::Edit] {
        let actions = || lists(mode).iter().flat_map(|l| l.actions());
        let mut names = HashSet::new();
        assert!(actions().all(|a| names.insert(a.id)), "{names:?}");
        let mut keys = HashSet::new();
        for a in actions() {
            for k in a.code_keys().into_iter().chain(a.also.iter().copied()) {
                assert!(keys.insert(format!("{k:?}")), "{} has the keys of another: {k:?}", a.id);
            }
        }
    }
}
#[test]
fn every_shape_can_be_added() {
    let shapes: Vec<_> = named(ADD).into_iter().filter_map(shape_of).collect();
    assert_eq!(shapes.len(), Shape::ALL.len());
}
