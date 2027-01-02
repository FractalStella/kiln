//! Tests of the copies that a stroke is drawn as.

use kiln_layers::symmetry::{COUNTS, Kind, Symmetry, Turn};

const SIZE: [u32; 2] = [100, 60];

fn is_near(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01
}

/// Where the copies of a place are.
#[track_caller]
fn assert_copies(symmetry: Symmetry, at: (f32, f32), wanted: &[(f32, f32)]) {
    let found: Vec<_> = symmetry.copies(SIZE).iter().map(|turn| turn.place(at)).collect();
    assert_eq!(found.len(), wanted.len(), "{found:?}");
    assert!(found.iter().zip(wanted).all(|(a, b)| is_near(*a, *b)), "{found:?} and not {wanted:?}");
}

#[test]
fn a_mirror_copies_to_the_other_sides() {
    let usual = Symmetry::default();
    assert!(!usual.is_on());
    assert_copies(usual, (10.0, 20.0), &[(10.0, 20.0)]);
    let across = Symmetry { across: true, ..usual };
    assert!(across.is_on());
    assert_copies(across, (10.0, 20.0), &[(10.0, 20.0), (90.0, 20.0)]);
    assert_copies(Symmetry { down: true, ..usual }, (10.0, 20.0), &[(10.0, 20.0), (10.0, 40.0)]);
    assert_copies(Symmetry { down: true, ..across }, (10.0, 20.0), &[(10.0, 20.0), (90.0, 20.0), (10.0, 40.0), (90.0, 40.0)]);
    // Away from the middle, and with its line turned to lie level.
    assert_copies(Symmetry { middle: [0.2, 0.5], ..across }, (10.0, 20.0), &[(10.0, 20.0), (30.0, 20.0)]);
    assert_copies(Symmetry { angle: 90.0, ..across }, (10.0, 20.0), &[(10.0, 20.0), (10.0, 40.0)]);
}

#[test]
fn copies_go_round_the_middle() {
    let turned = Symmetry { kind: Kind::Turned, count: 4, ..Symmetry::default() };
    assert_copies(turned, (60.0, 30.0), &[(60.0, 30.0), (50.0, 40.0), (40.0, 30.0), (50.0, 20.0)]);
    let both = Symmetry { kind: Kind::Kaleidoscope, count: 2, ..Symmetry::default() };
    assert_copies(both, (60.0, 35.0), &[(60.0, 35.0), (40.0, 35.0), (40.0, 25.0), (60.0, 25.0)]);
    // A number that is out of bounds is brought back.
    for (count, wanted) in [(0, *COUNTS.start()), (1000, *COUNTS.end())] {
        assert_eq!(Symmetry { count, ..turned }.copies(SIZE).len(), wanted as usize);
    }
}

#[test]
fn a_copy_turns_directions_and_has_a_way_back() {
    let mirror = Symmetry { across: true, ..Symmetry::default() }.copies(SIZE)[1];
    assert!((mirror.direction(0.0).abs() - std::f32::consts::PI).abs() < 1e-4);
    assert_eq!(mirror.pixel([0, 7]), [99, 7]);
    assert!(mirror.is_straight() && Turn::NONE.is_straight());
    let slanted = Symmetry { kind: Kind::Kaleidoscope, count: 5, angle: 20.0, ..Symmetry::default() };
    for turn in slanted.copies(SIZE) {
        assert!(is_near(turn.back().place(turn.place((12.0, 45.0))), (12.0, 45.0)));
    }
    assert!(!slanted.copies(SIZE)[2].is_straight());
}

#[test]
fn its_handle_turns_it() {
    for (kind, across, down) in [(Kind::Mirror, true, false), (Kind::Mirror, false, true), (Kind::Turned, false, false)] {
        let mut symmetry = Symmetry { kind, across, down, ..Symmetry::default() };
        let (x, y) = symmetry.middle_on(SIZE);
        for angle in [0.0, 35.0, -120.0, 179.0] {
            symmetry.angle = angle;
            let handle = symmetry.handle();
            let found = symmetry.angle_towards(SIZE, (x + 20.0 * handle.cos(), y + 20.0 * handle.sin()));
            assert!((found - angle).abs() < 0.01, "{found} and not {angle}");
            // The handle is on one of its lines.
            let is_on_line = |line: &f32| ((line - handle) / std::f32::consts::TAU).fract().abs() < 1e-3;
            assert!(symmetry.lines().iter().any(is_on_line), "{:?} without {handle}", symmetry.lines());
        }
    }
}

#[test]
fn off_keeps_where_it_stood() {
    let mut symmetry = Symmetry { kind: Kind::Turned, angle: 12.0, middle: [0.1, 0.9], ..Symmetry::default() };
    symmetry.off();
    assert!(!symmetry.is_on() && symmetry.angle == 12.0 && symmetry.middle == [0.1, 0.9]);
}
