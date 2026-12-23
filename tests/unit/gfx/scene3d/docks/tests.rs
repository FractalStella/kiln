use super::*;

#[test]
fn every_tool_has_a_badge_for_the_tool_bar() {
    for t in TOOLS {
        assert!(!tool_glyph(t).is_empty(), "{}", t.name());
    }
}

#[test]
fn the_grid_reads_in_metres_without_trailing_zeros() {
    assert_eq!(grid_label(0.25), "Grid 0.25 m");
    assert_eq!(grid_label(1.0), "Grid 1 m");
}

#[test]
fn the_look_tab_is_named_for_each_module() {
    assert_eq!(side_tabs(Kind::Model)[2].name, "Material");
    assert_eq!(side_tabs(Kind::Level)[2].name, "Texture");
    assert_eq!(side_tabs(Kind::Model).len(), SIDE_TABS.len());
}
