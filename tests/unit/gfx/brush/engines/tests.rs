use super::*;

#[test]
fn hatch_lines_repeat_and_leave_gaps() {
    let h = Hatch { dirs: [(0.0, 1.0), (1.0, 0.0)], gap: 0.5, thick: 0.25, cross: false };
    // Horizontal lines (angle 0): across is y; r = 10 gives a gap of 10 px with 2.5 px lines.
    assert!(h.at(3.0, 0.0, 10.0) > 0.9);
    assert!(h.at(3.0, 5.0, 10.0) < 0.1);
    assert!((h.at(3.0, 10.0, 10.0) - h.at(3.0, 0.0, 10.0)).abs() < 1e-3);
}

#[test]
fn cross_hatch_adds_the_second_set() {
    let one = Hatch { dirs: [(0.0, 1.0), (1.0, 0.0)], gap: 0.5, thick: 0.25, cross: false };
    let two = Hatch { cross: true, ..one };
    assert!(one.at(0.0, 5.0, 10.0) < 0.1);
    assert!(two.at(0.0, 5.0, 10.0) > 0.9);
}

#[test]
fn grid_dot_is_solid_in_the_middle_of_its_cell() {
    let g = Grid { cells: 4.0, dot: 0.5, jitter: 0.0, rand_op: 0.0 };
    // r = 20 and 4 dots across: cells of 10 px, dots 5 px wide at cell middles.
    assert!(g.at(5.0, 5.0, 20.0) > 0.99);
    assert!(g.at(10.0, 10.0, 20.0) < 0.01);
}

#[test]
fn normal_colour_faces_out_with_no_lean() {
    let c = normal_colour(false, 0.0, 1.0, 0.0, 0.0);
    assert!((c[0] - 0.5).abs() < 1e-4 && (c[1] - 0.5).abs() < 1e-4 && (c[2] - 1.0).abs() < 1e-4);
    // Leaning right along the stroke raises red.
    assert!(normal_colour(false, 1.0, 0.0, 0.0, 0.0)[0] > 0.99);
}

#[test]
fn curve_lines_join_near_stamps_only() {
    let c = CurveLines { width: 2.0, reach: 1.0, history: 4, opacity: 0.5 };
    let base = Dab {
        x: 0.0,
        y: 0.0,
        r: 1.0,
        alpha: 1.0,
        cap: 1.0,
        angle: 0.0,
        round: 1.0,
        fx: false,
        fy: false,
        col: [0.0; 3],
        col2: [1.0; 3],
        g: (0.0, 0.0),
        turn: 0.0,
        depth: 0.0,
        stroke: 0,
        dual: false,
        hard: 1.0,
        seed: 0,
        back: (0.0, 0.0),
        sharp: 0.0,
        soft: 0.0,
        frame: 0,
    };
    let mut out = vec![];
    c.lines(&[(0.0, 0.0), (500.0, 0.0)], (10.0, 0.0), 20.0, &base, &mut out);
    assert!(!out.is_empty());
    assert!(out.iter().all(|d| d.x <= 10.0 + 1e-3));
}

#[test]
fn paint_thickness_keeps_the_colour_and_moves_the_lightness() {
    let s = Smudge { amount: 1.0, soften: 0.0, dull: false, radius: 0.0, light: true };
    let out = s.blend([0.4, 0.2, 0.0, 1.0], [1.0, 1.0, 1.0, 1.0], 0.2);
    // Brighter, but red stays twice green.
    assert!(out[0] > 0.4 && (out[0] / out[1] - 2.0).abs() < 1e-3);
}

#[test]
fn every_filter_name_has_a_paint_filter() {
    // Paint's mapping (filter_brush.rs KINDS) is checked there; the names and the count must not drift.
    assert_eq!(FILTER_NAMES.len(), 15);
    assert_eq!(DEFORMS.len(), COLOUR + 1);
}

#[test]
fn dulling_blend_is_the_plain_move_without_thickness() {
    let s = Smudge { amount: 1.0, soften: 0.0, dull: true, radius: 0.0, light: false };
    assert_eq!(s.blend([0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0, 1.0], 0.5), [0.5, 0.5, 0.5, 1.0]);
}

#[test]
fn smudge_reach_follows_radius_or_soften() {
    let s = Smudge { amount: 1.0, soften: 1.0, dull: false, radius: 0.0, light: false };
    assert!((s.reach(10.0) - 3.5).abs() < 1e-4);
    assert!((Smudge { radius: 1.0, ..s }.reach(10.0) - 6.0).abs() < 1e-4);
}
