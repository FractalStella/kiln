use super::*;

#[test]
fn every_tool_has_a_badge_for_the_tool_bar() {
    for t in TOOLS {
        assert!(!tool_glyph(t).is_empty(), "{}", t.name());
        assert_ne!(tool_colour(t), theme::ACCENT, "{}: orange only marks what is current", t.name());
    }
}

#[test]
fn coach_hints_are_real_shortcuts() {
    for kind in [Kind::Model, Kind::Level] {
        for t in TOOLS {
            for mode in [Mode::Object, Mode::Vertex, Mode::Edge, Mode::Face] {
                for (keys, what) in coach_keys(kind, t, mode) {
                    assert!(theme::is_shortcut(keys), "{keys}");
                    assert!(!what.is_empty());
                }
            }
        }
    }
}

#[test]
fn the_model_coach_follows_the_mode() {
    let object: Vec<&str> = coach_keys(Kind::Model, Tool::Select, Mode::Object).iter().map(|k| k.1).collect();
    assert_eq!(object, ["move", "rotate", "scale", "edit"]);
    let face: Vec<&str> = coach_keys(Kind::Model, Tool::Select, Mode::Face).iter().map(|k| k.1).collect();
    assert_eq!(face, ["move", "extrude", "loop cut"]);
    assert_eq!(coach_keys(Kind::Level, Tool::Select, Mode::Object)[0], ("W", "move"));
    assert!(coach_keys(Kind::Model, Tool::Measure, Mode::Object).is_empty());
}

#[test]
fn the_grid_reads_in_metres_without_trailing_zeros() {
    assert_eq!(grid_label(0.25, true), "Grid 0.25 m");
    assert_eq!(grid_label(1.0, true), "Grid 1 m");
    assert_eq!(grid_label(0.5, false), "Snap off");
}

#[test]
fn the_look_tab_is_named_for_each_module() {
    assert_eq!(side_tabs(Kind::Model)[2].name, "Material");
    assert_eq!(side_tabs(Kind::Level)[2].name, "Texture");
    assert_eq!(side_tabs(Kind::Model).len(), SIDE_TABS.len());
}
