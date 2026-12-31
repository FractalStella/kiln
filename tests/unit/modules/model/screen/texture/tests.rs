use super::*;

#[test]
fn a_triangle_holds_what_lies_in_it_whichever_way_it_turns() {
    let t = [Vec2::ZERO, Vec2::X, Vec2::Y];
    for t in [t, [t[2], t[1], t[0]]] {
        assert!(holds(t, Vec2::splat(0.25)));
        assert!(!holds(t, Vec2::splat(0.75)));
    }
    assert!(!holds([Vec2::NAN; 3], Vec2::splat(0.25)));
}
#[test]
fn every_tool_of_the_strip_is_an_action() {
    for (_, id, tip) in Does::all() {
        assert!(!tip.is_empty(), "{id}");
        assert!(keys::TEXTURE.find(id).is_some(), "{id}");
    }
}
#[test]
fn a_stroke_lays_down_what_is_ticked() {
    let mut t = Texturing::default();
    assert_eq!((t.inks().colour, t.inks().greys, t.inks().erase), (true, [None; 3], false));
    t.lays[1] = Lays { on: true, value: 1.0 };
    (t.lays_colour, t.does) = (false, Does::Erase);
    assert_eq!((t.inks().colour, t.inks().greys, t.inks().erase), (false, [None, Some(255), None], true));
}
#[test]
fn the_width_of_a_brush_keeps_to_its_range_and_is_each_tools_own() {
    let mut t = Texturing::default();
    t.set_width(1e6);
    assert_eq!(t.width(), *WIDTHS.end());
    t.does = Does::Erase;
    assert!(t.width() < *WIDTHS.end());
    t.does = Does::Fill;
    t.set_width(5.0);
    assert_eq!(t.width(), 0.0);
}
#[test]
fn a_part_in_another_repeat_of_the_sheet_is_found_too() {
    let far = [Vec2::ZERO, Vec2::X, Vec2::Y].map(|p| p + Vec2::new(-2.0, 3.0));
    assert!(repeats(far, Vec2::splat(0.25)) && !repeats(far, Vec2::splat(0.75)));
}
#[test]
fn what_is_copied_is_found_on_a_sheet_that_repeats() {
    let places = [Vec2::NAN, Vec2::new(5.0, 5.0), Vec2::new(-28.0, 74.0)];
    assert_eq!(clone::nearest(&places, Vec2::new(100.0, 10.0), Vec2::new(128.0, 64.0)), Some(2));
    assert_eq!(clone::nearest(&places[..1], Vec2::ZERO, Vec2::splat(64.0)), None);
}
#[test]
fn every_tool_with_a_brush_takes_its_own() {
    let t = Texturing::default();
    for (does, id, _) in Does::all() {
        if let Some(k) = does.brush() {
            assert!(does.takes(&t.brushes[k]), "{id}");
        }
    }
    assert!(!Does::Paint.takes(&t.brushes[3]) && !Does::Clone.takes(&t.brushes[0]));
}
