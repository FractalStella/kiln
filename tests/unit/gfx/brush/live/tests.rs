use super::*;
use crate::gfx::brush::settings::CSP;
use crate::gfx::brush::settings::key;

const BLUE: [u8; 4] = [0, 25, 204, 255];
const YELLOW: [f32; 3] = [1.0, 0.9, 0.0];

#[test]
fn pigment_mixing_turns_yellow_over_blue_green() {
    let mut mixer = Mixer::default();
    let px = onto(BLUE, YELLOW, 0.5, 0, false, false, BlendSpace::Gamma, Some(&mut mixer));
    assert_eq!(px[3], 255);
    assert!(px[1] > px[0] && px[1] > px[2], "not green: {px:?}");
}

#[test]
fn digital_mixing_is_left_as_it_was() {
    let px = onto(BLUE, YELLOW, 0.5, 0, false, false, BlendSpace::Gamma, None);
    assert!(px[2] < 160 && px[0] > 100, "plain opacity blend: {px:?}");
}

#[test]
fn paint_over_nothing_goes_down_as_it_is() {
    let mut mixer = Mixer::default();
    let px = onto([0; 4], YELLOW, 0.5, 0, false, false, BlendSpace::Gamma, Some(&mut mixer));
    assert_eq!(&px[..3], &[255, 230, 0]);
    assert_eq!(px[3], 128);
}

#[test]
fn pigment_mixing_keeps_a_locked_alpha_and_other_blend_modes() {
    let mut mixer = Mixer::default();
    assert_eq!(onto([10, 20, 30, 77], YELLOW, 0.5, 0, false, true, BlendSpace::Gamma, Some(&mut mixer))[3], 77);
    let multiply = onto(BLUE, YELLOW, 1.0, 2, false, false, BlendSpace::Gamma, Some(&mut mixer));
    assert_eq!(multiply, onto(BLUE, YELLOW, 1.0, 2, false, false, BlendSpace::Gamma, None));
}

#[test]
fn only_paints_in_kiln_paint_mix_like_pigment() {
    let mut b = Brush::default();
    assert!(!pigment_mixing(KILN, &b));
    b.vals.set(key::MIXING, 1.0);
    assert!(pigment_mixing(KILN, &b));
    assert!(!pigment_mixing(CSP, &b));
}

#[test]
fn painting_presets_mix_like_pigment_and_pencils_and_inks_do_not() {
    let mixes = |n: &str| crate::gfx::brush::kiln::builtins().iter().find(|b| b.name == n).is_some_and(|b| pigment_mixing(KILN, b));
    for n in [
        "Paint brush",
        "Soft round",
        "Flat brush",
        "Airbrush",
        "Tilt shader",
        "Oil brush",
        "Acrylic brush",
        "Gouache",
        "Watercolour",
        "Blender",
        "Palette knife",
    ] {
        assert!(mixes(n), "{n}");
    }
    for n in ["Hard round", "Ink pen", "Soft pencil", "Marker", "Calligraphy pen"] {
        assert!(!mixes(n), "{n}");
    }
}

#[test]
fn the_pixel_grid_keeps_neighbours_apart_and_its_bounds() {
    let mut g = Grid::default();
    g.fit(130, 70);
    for (x, y) in [(0, 0), (63, 0), (64, 0), (129, 69), (5, 7)] {
        g.entry(x, y, || [x as u8, y as u8, 0, 255]).unwrap();
    }
    assert_eq!(g.get(5, 7).unwrap().base, [5, 7, 0, 255]);
    assert_eq!(g.get(64, 0).unwrap().base, [64, 0, 0, 255]);
    assert!(g.get(6, 7).is_none());
    assert!(g.entry(130, 0, || [0; 4]).is_none());
    assert_eq!(g.bounds, Some((0, 0, 129, 69)));
}

#[test]
fn a_round_tip_reaches_nothing_past_radius_plus_one() {
    let r = 20.0f32;
    for (dx, dy) in [(21.0, 0.0), (15.0, 15.0), (0.0, -21.5)] {
        assert_eq!(engine::tip_cover(dx, dy, r, 1.0, 0.0, 0.0), 0.0);
    }
}

struct BenchCanvas {
    w: i32,
    h: i32,
    px: Vec<u8>,
}
impl Canvas for BenchCanvas {
    fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }
    fn get(&self, x: i32, y: i32) -> [u8; 4] {
        let i = ((y * self.w + x) * 4) as usize;
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }
    fn put(&mut self, x: i32, y: i32, px: [u8; 4]) {
        let i = ((y * self.w + x) * 4) as usize;
        self.px[i..i + 4].copy_from_slice(&px);
    }
}

/// Times a pen stroke of every built-in brush, at its own size and at 120 px: milliseconds per pen event (a 120 Hz
/// pen sends one every 8 ms, so more than that lags). `cargo test --profile quick --lib stroke_speed -- --ignored --nocapture`
#[test]
#[ignore]
fn stroke_speed() {
    let only = std::env::var("KILN_BENCH_BRUSH").ok();
    let mut total = 0.0;
    for b in crate::gfx::brush::kiln::builtins() {
        if only.as_deref().is_some_and(|o| !b.name.contains(o)) {
            continue;
        }
        for size in [None, Some(120.0)] {
            let mut b = b.clone();
            if let Some(s) = size {
                b.vals.set(key::SIZE, s);
            }
            let mut c = BenchCanvas { w: 2048, h: 2048, px: vec![255; 2048 * 2048 * 4] };
            let t = std::time::Instant::now();
            let events = 300;
            let mut s = Stroke::new(&b, (200.0, 300.0), [200, 40, 20], [20, 40, 200], false, false, &Group::new());
            s.dab(&mut c, (200.0, 300.0), 0.6, None);
            for i in 1..=events {
                let f = i as f32;
                let at = (200.0 + f * 5.0, 300.0 + (f * 0.05).sin() * 200.0 + f * 2.0);
                s.move_to(&mut c, at, 0.4 + 0.4 * (f * 0.1).sin().abs(), None, true);
            }
            let moving = t.elapsed().as_secs_f64() * 1000.0;
            s.finish(&mut c, None);
            let all = t.elapsed().as_secs_f64() * 1000.0;
            total += all;
            println!(
                "{:>24} {:>5}px  {:>7.2} ms/event  finish {:>7.1} ms",
                b.name,
                b.vals.num(key::SIZE),
                moving / events as f64,
                all - moving
            );
        }
    }
    println!("total {total:.0} ms");
}

#[test]
fn softened_moves_a_pixel_towards_its_blur_by_the_amount() {
    let out = softened([0, 0, 0, 255], [1.0, 1.0, 1.0, 1.0], 0.5);
    assert_eq!(out, [128, 128, 128, 255]);
    assert_eq!(softened([10, 20, 30, 255], [0.0, 0.0, 0.0, 1.0], 0.0), [10, 20, 30, 255]);
}

fn builtin(id: &str) -> Brush {
    crate::gfx::brush::kiln::builtins().iter().find(|b| b.uuid == id).cloned().unwrap()
}

#[test]
fn dither_clone_and_heal_are_engine_brushes() {
    use crate::gfx::brush::kiln::{CLONE, DITHER, HEAL};
    assert_eq!(Paints::of(&builtin(DITHER)), Paints::Dither);
    assert_eq!(Paints::of(&builtin(CLONE)), Paints::Clone);
    assert_eq!(Paints::of(&builtin(HEAL)), Paints::Heal);
    assert_eq!(Paints::of(&crate::gfx::brush::kiln::default_brush()), Paints::Colour);
}

#[test]
fn dither_patterns_split_the_two_colours() {
    assert!(dither_main(0, 0.5, 0, 0) && !dither_main(0, 0.5, 1, 0));
    assert!(dither_main(2, 0.5, 5, 0) && !dither_main(2, 0.5, 5, 1));
    assert!(dither_main(3, 0.5, 0, 7) && !dither_main(3, 0.5, 1, 7));
    let share = (0..16).filter(|&i| dither_main(1, 0.25, i % 4, i / 4)).count();
    assert_eq!(share, 4);
}

#[test]
fn healing_moves_the_copy_to_the_colour_around_it() {
    let px = healed([100, 100, 100, 255], [0.6, 0.6, 0.6, 1.0], [0.4, 0.4, 0.4, 1.0]);
    assert_eq!(px, [151, 151, 151, 255]);
    assert_eq!(healed([100, 100, 100, 255], [0.6; 4], [0.0; 4]), [100, 100, 100, 255], "nothing to compare keeps the copy");
}

#[test]
fn a_clone_stroke_copies_the_picture_from_its_source() {
    let (w, h) = (64, 32);
    let mut px = vec![255u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w / 2 {
            let i = ((y * w + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&[200, 20, 20, 255]);
        }
    }
    let mut c = BenchCanvas { w, h, px };
    let mut b = builtin(crate::gfx::brush::kiln::CLONE);
    b.vals.set(key::HARDNESS, 100.0);
    let mut s = Stroke::new(&b, (48.0, 16.0), [0, 0, 255], [0, 0, 0], false, false, &Group::new());
    s.copy_from(Source { off: (-32, 0), all: None });
    s.dab(&mut c, (48.0, 16.0), 1.0, None);
    s.finish(&mut c, None);
    let got = c.get(48, 16);
    assert!(got[0] > 150 && got[1] < 120 && got[2] < 120, "the red half is copied, not the brush colour: {got:?}");
    assert_eq!(c.get(63, 0), [255; 4], "outside the tip nothing changes");
}

#[test]
fn linear_light_blends_saturated_colours_without_darkening() {
    let sum = |p: [u8; 4]| p[..3].iter().map(|&v| v as u32).sum::<u32>();
    let linear = onto(BLUE, YELLOW, 0.5, 0, false, false, BlendSpace::Linear, None);
    let gamma = onto(BLUE, YELLOW, 0.5, 0, false, false, BlendSpace::Gamma, None);
    assert!(sum(linear) > sum(gamma), "{linear:?} vs {gamma:?}");
    // Opaque paint lands as itself: 0.8 is exactly code 204 (YELLOW's 0.9 sits half way between two codes).
    assert_eq!(onto(BLUE, [1.0, 0.8, 0.0], 1.0, 0, false, false, BlendSpace::Linear, None)[..3], [255, 204, 0]);
}

/// Draws the same strokes with every built-in brush into one picture, to judge stroke quality by eye (edges, spacing,
/// curves from sparse pen events). Writes `KILN_SHEET` (a PNG path).
/// `KILN_SHEET=/tmp/sheet.png cargo test --profile quick --lib stroke_sheet -- --ignored`
#[test]
#[ignore]
fn stroke_sheet() {
    let Ok(path) = std::env::var("KILN_SHEET") else { return };
    let brushes = crate::gfx::brush::kiln::builtins();
    let (w, row) = (1500, 150);
    let h = row * brushes.len() as i32;
    let mut c = BenchCanvas { w, h, px: vec![255; (w * h * 4) as usize] };
    for (i, b) in brushes.iter().enumerate() {
        let y0 = (i as i32 * row) as f32 + row as f32 * 0.5;
        // Left: a wave sent as a mouse sends it at speed (about 30 px between events). Right: the same wave, finely.
        for (x0, step) in [(40.0f32, 30.0f32), (780.0, 2.0)] {
            let n = (660.0 / step) as i32;
            let at = |k: i32| {
                let t = k as f32 / n as f32;
                ((x0 + t * 660.0, y0 + (t * 9.0).sin() * 45.0), (t * std::f32::consts::PI).sin() * 0.9 + 0.1)
            };
            let mut s = Stroke::new(b, at(0).0, [30, 30, 40], [200, 60, 30], false, false, &Group::new());
            s.dab(&mut c, at(0).0, at(0).1, None);
            for k in 1..=n {
                let (p, pr) = at(k);
                s.move_to(&mut c, p, pr, None, k < n);
            }
            s.finish(&mut c, None);
        }
    }
    image::save_buffer(&path, &c.px, w as u32, h as u32, image::ExtendedColorType::Rgba8).unwrap();
}

fn pt(x: f32, y: f32) -> Pt {
    Pt { x, y, p: 1.0, tilt: 0.0, az: 0.0, speed: 0.0 }
}

#[test]
fn the_curve_between_pen_points_runs_through_them_and_bends_towards_the_next() {
    let (p0, p1, p2, p3) = (pt(0.0, 0.0), pt(10.0, 0.0), pt(20.0, 10.0), pt(20.0, 20.0));
    let at = |t| catmull_rom(p0, p1, p2, p3, t);
    let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3;
    assert!(near(at(0.0), (10.0, 0.0)) && near(at(1.0), (20.0, 10.0)));
    // Halfway it bulges past the straight line's midpoint (15, 5), towards the turn.
    let (x, y) = at(0.5);
    assert!(x - y > 10.0 - 1e-3 && x > 15.0);
    // Points on one line stay on it.
    let (_, y) = catmull_rom(pt(0.0, 0.0), pt(5.0, 0.0), pt(30.0, 0.0), pt(31.0, 0.0), 0.3);
    assert!(y.abs() < 1e-4);
}

#[test]
fn the_last_piece_waits_for_the_pen_to_lift_and_is_drawn_once() {
    let b = crate::gfx::brush::kiln::builtins().iter().find(|b| b.name == "Airbrush").cloned().unwrap();
    let draw = |finishes: usize| {
        let mut c = BenchCanvas { w: 200, h: 60, px: vec![255; 200 * 60 * 4] };
        let mut s = Stroke::new(&b, (20.0, 30.0), [0, 0, 0], [0, 0, 0], false, false, &Group::new());
        s.dab(&mut c, (20.0, 30.0), 1.0, None);
        s.move_to(&mut c, (90.0, 30.0), 1.0, None, false);
        s.move_to(&mut c, (180.0, 30.0), 1.0, None, false);
        let before = c.get(175, 30);
        for _ in 0..finishes {
            s.finish(&mut c, None);
        }
        (before, c.px)
    };
    let (waiting, once) = draw(1);
    assert_eq!(waiting, [255, 255, 255, 255], "the piece towards the newest point waits for the next one");
    assert_ne!(&once[(30 * 200 + 175) * 4..][..4], &[255, 255, 255, 255], "lifting the pen draws it");
    assert!(draw(2).1 == once, "a second finish draws nothing more");
}
