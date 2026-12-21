use crate::gfx::brush::engine::{Buf, Look, Pics, Pt, compose, paint, plan_strokes};
use crate::gfx::brush::kiln::builtins;
use crate::gfx::brush::model::Brush;
use crate::gfx::brush::settings::{KILN, key};

fn builtin(name: &str) -> Brush {
    builtins().iter().find(|b| b.name == name).cloned().unwrap_or_else(|| panic!("no built-in brush {name}"))
}

const LOOK: Look = Look { main: [0.0, 0.0, 0.0], second: [1.0, 1.0, 1.0], bg: 0 };

/// A closed square, 40 px a side, drawn from (20, 20).
fn square() -> Vec<Pt> {
    let corners = [(20.0, 20.0), (60.0, 20.0), (60.0, 60.0), (20.0, 60.0), (20.0, 20.0)];
    let mut pts = vec![];
    for w in corners.windows(2) {
        for i in 0..20 {
            let t = i as f32 / 20.0;
            pts.push(Pt { x: w[0].0 + (w[1].0 - w[0].0) * t, y: w[0].1 + (w[1].1 - w[0].1) * t, p: 0.8, speed: 0.3, ..Pt::default() });
        }
    }
    pts
}

fn painted(b: &Brush, strokes: &[Vec<Pt>]) -> Vec<u8> {
    let dabs = plan_strokes(KILN, b, 80.0, 80.0, 1.0, &LOOK, strokes);
    let pics = Pics::of(b);
    let mut buf = Buf::new(80, 80);
    for d in &dabs {
        paint(KILN, b, &pics, &mut buf, d);
    }
    compose(KILN, b, std::slice::from_ref(&buf), &LOOK, &[true], 1.0)
}

fn dark(px: &[u8], x: usize, y: usize) -> bool {
    px[(y * 80 + x) * 4] < 128
}

#[test]
fn shape_fill_fills_the_middle_of_a_drawn_square() {
    let px = painted(&builtin("Shape fill"), &[square()]);
    assert!(dark(&px, 40, 40), "the middle is filled");
    assert!(!dark(&px, 70, 70), "outside stays empty");
}

#[test]
fn particles_and_sketch_draw_and_repeat_the_same_stroke() {
    for name in ["Particle swarm", "Sketch lines"] {
        let b = builtin(name);
        let once = plan_strokes(KILN, &b, 80.0, 80.0, 1.0, &LOOK, &[square()]);
        let again = plan_strokes(KILN, &b, 80.0, 80.0, 1.0, &LOOK, &[square()]);
        assert!(!once[0].is_empty(), "{name} draws");
        let xy = |v: &Vec<crate::gfx::brush::engine::Dab>| v.iter().map(|d| (d.x, d.y)).collect::<Vec<_>>();
        assert_eq!(xy(&once[0]), xy(&again[0]), "{name} draws the same stroke the same way");
    }
}

#[test]
fn sketch_joins_go_back_over_earlier_points() {
    let mut b = builtin("Sketch lines");
    b.vals.set(key::SKETCH_DENSITY, 100.0);
    let path_only = {
        let mut p = b.clone();
        p.vals.set(key::SKETCH_DENSITY, 0.0);
        plan_strokes(KILN, &p, 80.0, 80.0, 1.0, &LOOK, &[square()])[0].len()
    };
    let with_joins = plan_strokes(KILN, &b, 80.0, 80.0, 1.0, &LOOK, &[square()])[0].len();
    assert!(with_joins > path_only);
}

#[test]
fn dry_hairs_stop_laying_paint() {
    let mut b = builtin("Streaky bristles");
    b.vals.set(key::BRISTLE_SOAK, 0.0);
    b.vals.set(key::BRISTLE_PICKUP, 0.0);
    b.vals.set(key::BRISTLE_DRY, 100.0);
    let long: Vec<Pt> = (0..400).map(|i| Pt { x: 5.0 + i as f32 * 0.5, y: 40.0, p: 0.8, ..Pt::default() }).collect();
    let dabs = plan_strokes(KILN, &b, 220.0, 80.0, 1.0, &LOOK, &[long]);
    let near_start = dabs[0].iter().filter(|d| d.x < 30.0).count();
    let near_end = dabs[0].iter().filter(|d| d.x > 180.0).count();
    assert!(near_end < near_start, "the hairs run dry along the stroke");
}

#[test]
fn soaked_hairs_take_the_canvas_colour() {
    let mut b = builtin("Streaky bristles");
    b.vals.set(key::BRISTLE_DRY, 0.0);
    b.vals.set(key::BRISTLE_SOAK, 1.0);
    // Background 0 is the light preview paper: soaked hairs carry it, not the black brush colour.
    let line: Vec<Pt> = (0..40).map(|i| Pt { x: 20.0 + i as f32, y: 40.0, p: 0.8, ..Pt::default() }).collect();
    let dabs = plan_strokes(KILN, &b, 80.0, 80.0, 1.0, &LOOK, &[line]);
    let bright = dabs[0].iter().map(|d| d.col.iter().sum::<f32>()).sum::<f32>() / dabs[0].len().max(1) as f32;
    assert!(bright > 0.3, "soaked hairs are not the black brush colour");
}
