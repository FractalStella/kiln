//! How a pen leans.
use kiln_system::pen::{Barrel, Lean, barrel, lean, lean_of};
use std::f32::consts::FRAC_PI_2;

fn near(one: f32, other: f32) -> bool {
    (one - other).abs() < 1e-3
}

#[test]
fn an_upright_pen_leans_to_no_side_and_a_flat_one_leans_all_the_way() {
    assert_eq!(lean_of(0.0, 0.0), Lean { tilt: 0.0, side: 0.0 });
    let right = lean_of(45.0, 0.0);
    assert!(near(right.tilt, 0.5) && near(right.side, 0.0), "{right:?}");
    assert!(near(lean_of(0.0, 60.0).side, FRAC_PI_2), "towards the user is down on the screen");
    assert!(near(lean_of(0.0, -60.0).side, -FRAC_PI_2));
    assert!(lean_of(90.0, 0.0).tilt > 0.99 && lean_of(500.0, 500.0).tilt <= 1.0);
}

#[test]
fn without_a_pen_there_is_no_lean() {
    assert_eq!(lean(), None);
    assert_eq!(barrel(), Barrel::default());
}
