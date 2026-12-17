use super::*;

fn inner(w: f32) -> Rect {
    Rect::from_min_size(pos2(8.0, 0.0), vec2(w, 34.0))
}

#[test]
fn the_centre_slot_sits_in_the_middle_when_it_fits() {
    let (l, c, r) = place(inner(1000.0), (200.0, 300.0, 150.0)).unwrap();
    assert_eq!(l, 8.0);
    assert_eq!(c, Some(8.0 + 500.0 - 150.0));
    assert_eq!(r, 1008.0 - 150.0);
}

#[test]
fn a_wide_left_slot_pushes_the_centre_right_but_never_onto_the_right_slot() {
    let (_, c, r) = place(inner(1000.0), (500.0, 300.0, 150.0)).unwrap();
    let c = c.unwrap();
    assert!(c >= 8.0 + 500.0 + size::GAP_L - 0.01);
    assert!(c + 300.0 <= r - size::GAP_L + 0.01);
}

#[test]
fn slots_that_do_not_fit_wrap_instead_of_overlapping() {
    assert_eq!(place(inner(600.0), (300.0, 200.0, 150.0)), None);
    assert!(place(inner(600.0), (300.0, -1.0, 150.0)).is_some());
}

#[test]
fn empty_slots_take_no_gap() {
    let (_, c, _) = place(inner(400.0), (0.0, 400.0, 0.0)).unwrap();
    assert_eq!(c, Some(8.0));
}

#[test]
fn a_slot_not_measured_yet_still_gets_a_place() {
    let (_, c, _) = place(inner(1000.0), (200.0, 0.0, 150.0)).unwrap();
    assert!(c.is_some());
    let (_, none, _) = place(inner(1000.0), (200.0, -1.0, 150.0)).unwrap();
    assert_eq!(none, None);
}

#[test]
fn a_dragged_rail_holds_whole_columns_from_one_to_three() {
    // `super::*` is theme::bars.
    for c in 1..=RAIL_MAX_COLUMNS {
        assert_eq!(rail_columns_for(rail_w(c)), c, "a rail {c} columns wide stays {c}");
    }
    assert_eq!(rail_columns_for(4.0), 1, "the narrowest rail is one vertical line of buttons");
    assert_eq!(rail_columns_for(2000.0), RAIL_MAX_COLUMNS);
}
