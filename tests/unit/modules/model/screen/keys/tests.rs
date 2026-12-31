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
    for id in UV_MENUS.iter().flat_map(|(_, lines)| named(lines)).chain(named(UV_ALIGN)) {
        assert!(list_of(Mode::Edit, id).is_some(), "{id}, which is no action");
    }
    for id in TEXTURE_MENUS.iter().flat_map(|(_, lines)| named(lines)) {
        assert!(TEXTURE.find(id).is_some(), "{id}, which is no action");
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
    for together in [lists(Mode::Object), lists(Mode::Edit), IN_FLAT, IN_TEXTURE, IN_SCULPT] {
        let actions = || together.iter().flat_map(|l| l.actions());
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
/// Those that begin with the mouse or select are done by the screen (`Modelling::run_flat`).
#[test]
fn every_action_of_the_uv_map_is_a_tool_or_done_by_the_screen() {
    let by_screen = ["uv_points", "uv_edges", "uv_faces", "uv_islands", "island_here", "overlapping", "outside", "project_view", "rip"];
    for a in UV.actions() {
        let is_tool = uv_tool(a.id, Pack::default(), true).is_some();
        assert!(is_tool != by_screen.contains(&a.id), "{}", a.id);
    }
}
