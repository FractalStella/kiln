use super::*;

const SPECS: [Spec; 4] = [
    Spec { id: "props", name: "Tool properties", icon: "gear", place: Place::RightInner, start_height: 200.0, has_settings: false },
    Spec { id: "colour", name: "Colour", icon: "paint", place: Place::RightEdge, start_height: 300.0, has_settings: true },
    Spec { id: "brushes", name: "Brushes", icon: "brush", place: Place::RightEdge, start_height: 220.0, has_settings: false },
    Spec { id: "layers", name: "Layers", icon: "layers", place: Place::RightEdge, start_height: 220.0, has_settings: true },
];

fn ids(layout: &Layout, place: Place) -> Vec<&str> {
    layout.shown_in(place).iter().map(|e| e.id.as_str()).collect()
}

#[test]
fn starting_layout_follows_the_specs() {
    let layout = Layout::starting(&SPECS);
    assert_eq!(ids(&layout, Place::RightEdge), ["colour", "brushes", "layers"]);
    assert_eq!(ids(&layout, Place::RightInner), ["props"]);
}

#[test]
fn up_and_down_stay_within_a_place() {
    let mut layout = Layout::starting(&SPECS);
    assert!(!layout.can_step("colour", true));
    assert!(!layout.can_step("props", false));
    layout.apply(Change::Down("colour".into()), &SPECS);
    assert_eq!(ids(&layout, Place::RightEdge), ["brushes", "colour", "layers"]);
    layout.apply(Change::Up("layers".into()), &SPECS);
    assert_eq!(ids(&layout, Place::RightEdge), ["brushes", "layers", "colour"]);
    // Nothing above the top dock: no change.
    layout.apply(Change::Up("brushes".into()), &SPECS);
    assert_eq!(ids(&layout, Place::RightEdge), ["brushes", "layers", "colour"]);
}

#[test]
fn up_and_down_skip_hidden_docks() {
    let mut layout = Layout::starting(&SPECS);
    layout.apply(Change::Show("brushes".into(), false), &SPECS);
    layout.apply(Change::Up("layers".into()), &SPECS);
    assert_eq!(ids(&layout, Place::RightEdge), ["layers", "colour"]);
}

#[test]
fn moving_lands_at_the_bottom_and_shows_the_dock() {
    let mut layout = Layout::starting(&SPECS);
    layout.apply(Change::Show("colour".into(), false), &SPECS);
    layout.apply(Change::MoveTo("colour".into(), Place::RightInner), &SPECS);
    assert_eq!(ids(&layout, Place::RightInner), ["props", "colour"]);
    layout.apply(Change::MoveTo("layers".into(), Place::Float), &SPECS);
    assert_eq!(ids(&layout, Place::Float), ["layers"]);
    assert_eq!(ids(&layout, Place::RightEdge), ["brushes"]);
}

#[test]
fn reset_and_fit() {
    let mut layout = Layout::starting(&SPECS);
    layout.apply(Change::MoveTo("props".into(), Place::LeftEdge), &SPECS);
    layout.apply(Change::Reset, &SPECS);
    assert_eq!(layout, Layout::starting(&SPECS));
    // A saved layout from an older Kiln: an unknown dock goes, a missing one comes in where its spec says.
    let mut old = Layout {
        docks: vec![
            Entry { id: "gone".into(), place: Place::LeftEdge, shown: true },
            Entry { id: "layers".into(), place: Place::LeftEdge, shown: false },
        ],
    };
    old.fit(&SPECS);
    assert!(old.entry("gone").is_none());
    assert_eq!(old.entry("layers").map(|e| (e.place, e.shown)), Some((Place::LeftEdge, false)));
    assert_eq!(ids(&old, Place::RightEdge), ["colour", "brushes"]);
}
