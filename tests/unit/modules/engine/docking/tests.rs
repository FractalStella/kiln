use super::*;

#[test]
fn layouts_round_trip() {
    let mut layout: Layout = Layout::default();
    layout.set(Dock::Traits, Mode::Floating);
    layout.set(Dock::Shelf, Mode::Hidden);
    layout.salt = 3;
    layout.sizes = [0.0, 310.0, 222.0];
    assert_eq!(Layout::from_json(&layout.to_json()), layout);
    assert_eq!(Layout::from_json(&Value::Null), Layout::default());
}

#[test]
fn sides_round_trip_and_old_layouts_keep_the_classic_sides() {
    let mut layout: Layout = Layout::default();
    layout.set_side(Dock::Shelf, Side::Left);
    layout.set_side(Dock::Parts, Side::Bottom);
    assert_eq!(Layout::from_json(&layout.to_json()), layout);
    let old: Value = json!({"parts": "docked", "traits": "floating", "shelf": "docked", "salt": 2});
    let loaded: Layout = Layout::from_json(&old);
    assert_eq!((loaded.parts_side, loaded.traits_side, loaded.shelf_side), (Side::Left, Side::Right, Side::Bottom));
}

#[test]
fn dropping_near_an_edge_docks_there_and_the_middle_floats() {
    let area: Rect = Rect::from_min_size(pos2(100.0, 50.0), vec2(1000.0, 700.0));
    assert_eq!(zone_at(area, pos2(120.0, 300.0)), Zone::Dock(Side::Left));
    assert_eq!(zone_at(area, pos2(1090.0, 300.0)), Zone::Dock(Side::Right));
    assert_eq!(zone_at(area, pos2(600.0, 740.0)), Zone::Dock(Side::Bottom));
    assert_eq!(zone_at(area, pos2(600.0, 300.0)), Zone::Float);
    assert_eq!(zone_at(area, pos2(120.0, 740.0)), Zone::Dock(Side::Left));
}

#[test]
fn modes_are_set_per_dock() {
    let mut layout: Layout = Layout::default();
    layout.set(Dock::Parts, Mode::Hidden);
    assert_eq!(layout.mode(Dock::Parts), Mode::Hidden);
    assert_eq!(layout.mode(Dock::Traits), Mode::Docked);
}

#[test]
fn torn_off_panels_keep_their_mode_by_name() {
    assert_eq!(Mode::from_name(Mode::Window.name()), Mode::Window);
    assert_eq!(Mode::from_name("nonsense"), Mode::Docked);
}
