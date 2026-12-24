use super::*;

#[test]
fn the_set_and_the_settings_start_docked_left_and_right() {
    let t = default_tree();
    assert!(t.docked(SET) && t.docked(SETTINGS));
    assert!(t.edge(Side::Left).is_some_and(|n| n.names() == [SET]));
    assert!(t.edge(Side::Right).is_some_and(|n| n.names() == [SETTINGS]));
}
