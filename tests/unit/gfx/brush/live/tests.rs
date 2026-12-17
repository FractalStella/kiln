use super::*;
use crate::gfx::brush::settings::CSP;

const BLUE: [u8; 4] = [0, 25, 204, 255];
const YELLOW: [f32; 3] = [1.0, 0.9, 0.0];

#[test]
fn pigment_mixing_turns_yellow_over_blue_green() {
    let mut mixer = Mixer::default();
    let px = onto(BLUE, YELLOW, 0.5, 0, false, false, Some(&mut mixer));
    assert_eq!(px[3], 255);
    assert!(px[1] > px[0] && px[1] > px[2], "not green: {px:?}");
}

#[test]
fn digital_mixing_is_left_as_it_was() {
    let px = onto(BLUE, YELLOW, 0.5, 0, false, false, None);
    assert!(px[2] < 160 && px[0] > 100, "plain opacity blend: {px:?}");
}

#[test]
fn paint_over_nothing_goes_down_as_it_is() {
    let mut mixer = Mixer::default();
    let px = onto([0; 4], YELLOW, 0.5, 0, false, false, Some(&mut mixer));
    assert_eq!(&px[..3], &[255, 230, 0]);
    assert_eq!(px[3], 128);
}

#[test]
fn pigment_mixing_keeps_a_locked_alpha_and_other_blend_modes() {
    let mut mixer = Mixer::default();
    assert_eq!(onto([10, 20, 30, 77], YELLOW, 0.5, 0, false, true, Some(&mut mixer))[3], 77);
    let multiply = onto(BLUE, YELLOW, 1.0, 2, false, false, Some(&mut mixer));
    assert_eq!(multiply, onto(BLUE, YELLOW, 1.0, 2, false, false, None));
}

#[test]
fn only_paints_in_kiln_paint_mix_like_pigment() {
    let mut b = Brush::default();
    assert!(!pigment_mixing(KILN, &b));
    b.vals.set("mixing", 1.0);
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
                b.vals.set("size", s);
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
                b.vals.num("size"),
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
